//! Live structural checks of the candidate list, on whatever this host has.
//!
//! The unit tests pin the policy against synthetic inputs; this file pins
//! the *wrapper* against the real `/sys` — needing no root, since the
//! attributes it reads are world-readable — with assertions that hold on
//! any host: a CI runner with zero candidates passes vacuously through
//! the per-candidate loop but still exercises the enumeration itself.

#![expect(
    clippy::tests_outside_test_module,
    reason = "integration-test crate: it has no cfg(test) module by design"
)]
// The workspace denies unused crate dependencies per binary; an
// integration test that exercises one corner still links them all.
use bzip2 as _;
use flate2 as _;
use nix as _;
use xz2 as _;
use zstd as _;

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};
use std::path::Path;

use imi_core::candidate_devices;

/// Every returned candidate is structurally sound on the real tree.
#[test]
#[cfg_attr(miri, ignore)]
fn live_candidates_are_structurally_sound() {
    let list = candidate_devices().expect("enumeration must succeed on a Linux host");
    for c in &list {
        assert!(c.size_bytes() > 0, "{}: media-less devices are filtered", c.kname());
        assert!(
            c.path().to_str().is_some_and(|p| p == format!("/dev/{}", c.kname())),
            "path and kname must agree: {c:?}"
        );
        assert!(
            !c.kname().starts_with("loop") && !c.kname().starts_with("zram"),
            "virtual devices must never appear: {c:?}"
        );
        assert!(
            Path::new("/sys/block").join(c.kname()).exists(),
            "{}: a candidate must exist in /sys/block",
            c.kname()
        );
    }
    // Removable-first ordering holds as a property of the whole list.
    let first_fixed = list.iter().position(|c| !c.removable());
    if let Some(i) = first_fixed {
        assert!(
            list[i..].iter().all(|c| !c.removable()),
            "no removable device may follow a fixed one: {list:?}"
        );
    }
}

/// No candidate is a disk the root filesystem lives on.
///
/// The root's source is resolved to whole disks the way the kernel
/// records the stack: the source node's devt, then `/sys/dev/block/M:N`
/// followed down through `slaves/` to the disks underneath. This test
/// used to search the source path for each candidate's name instead,
/// which checks nothing on an encrypted or LVM root — the source is then
/// `/dev/mapper/...` and names no disk — and that is exactly the host
/// shape the picker got wrong (it consulted the disk's own holders and
/// not its partitions').
///
/// Where `/` is an overlay or tmpfs (containers), there is no disk
/// under it and the test holds vacuously.
#[test]
#[cfg_attr(miri, ignore)]
fn no_candidate_is_a_disk_under_the_root_filesystem() {
    let list = candidate_devices().expect("enumeration must succeed");
    let under_root = root_disks();
    for c in &list {
        assert!(
            !under_root.contains(c.kname()),
            "{} carries the root filesystem (disks under /: {under_root:?}) and must not be \
             offered: {c:?}",
            c.kname()
        );
    }
}

/// The whole disks the root filesystem is stored on, through any stack.
fn root_disks() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Ok(info) = fs::read_to_string("/proc/self/mountinfo") else { return out };
    // The last mount at `/` is the one this namespace sees.
    let Some(line) = info.lines().rfind(|l| l.split(' ').nth(4) == Some("/")) else {
        return out;
    };
    let field3 = line.split(' ').nth(2).unwrap_or_default().to_owned();
    let source = line.split(" - ").nth(1).and_then(|t| t.split(' ').nth(1)).unwrap_or_default();
    // btrfs reports an anonymous `0:NN` in field 3; the source node's
    // own devt is the real one whenever the source is a block device.
    let devt = fs::metadata(source)
        .ok()
        .filter(|m| m.file_type().is_block_device())
        .map_or(field3, |m| format!("{}:{}", libc::major(m.rdev()), libc::minor(m.rdev())));
    collect_disks(&Path::new("/sys/dev/block").join(devt), &mut out);
    out
}

/// Walk `slaves/` to the bottom of a stack, recording the whole disk of
/// every leaf: itself, or its parent directory if it is a partition.
fn collect_disks(node: &Path, out: &mut BTreeSet<String>) {
    let Ok(real) = fs::canonicalize(node) else { return };
    let slaves: Vec<_> =
        fs::read_dir(real.join("slaves")).into_iter().flatten().flatten().collect();
    if slaves.is_empty() {
        let disk =
            if real.join("partition").exists() { real.parent() } else { Some(real.as_path()) };
        if let Some(name) = disk.and_then(Path::file_name).and_then(|n| n.to_str()) {
            out.insert(name.to_owned());
        }
    } else {
        for slave in slaves {
            collect_disks(&Path::new("/sys/class/block").join(slave.file_name()), out);
        }
    }
}
