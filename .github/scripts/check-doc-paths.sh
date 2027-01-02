#!/usr/bin/env bash
# Fail when a file the contributor or agent docs name is not in the tree.
#
# Agents follow these documents literally, so a path that no longer
# exists sends one to run a script that is not there. Checked: every
# `.agents/`, `.github/` or `crates/` path the files below mention.
# Skipped: globs, which name a pattern rather than a file, and
# `.agents/tools/`, which is gitignored local tooling by design.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

docs=(AGENTS.md CONTRIBUTING.md README.md justfile flake.nix .agents/docs/*.md)
missing=0
while IFS= read -r path; do
    case "$path" in
        *'*'* | .agents/tools | .agents/tools/*) continue ;;
    esac
    if [ ! -e "$path" ]; then
        echo "missing: $path (named in $(grep -lF -- "$path" "${docs[@]}" | paste -sd, -))"
        missing=1
    fi
done < <(grep -ohE '(\.agents|\.github|crates)/[A-Za-z0-9_./*-]+' "${docs[@]}" |
    sed -E 's/[.,:;]+$//' | sort -u)

if [ "$missing" -ne 0 ]; then
    echo "Fix the reference, or restore the file it names." >&2
    exit 1
fi
echo "every path named in ${docs[*]} exists"
