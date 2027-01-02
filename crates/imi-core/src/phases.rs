//! The pipeline's phases, one module per phase.
//!
//! Each module exposes a `run` that executes that phase end to end, plus
//! the helpers only that phase uses. Anything two or more phases need
//! lives in the crate-internal `common` module instead.
//!
//! [`crate::run_with`] is what calls the eight in order; [`crate::run`]
//! and [`crate::run_with_cancel`] are thin wrappers that supply a silent
//! sink and a throwaway cancellation flag.
//!
//! # Driving the phases yourself
//!
//! All eight `run` functions are public, so a caller that wants to stop
//! between phases or substitute its own step can call them directly.
//! Each phase's return value is what the next one takes:
//!
//! | phase | takes | returns |
//! | --- | --- | --- |
//! | 0 | `&Config` | `Result<Target>` |
//! | 1 | `&Target` | `Result<TargetDevts>` |
//! | 2 | `Target` (consumed), `&TargetDevts` | `Result<Session>` |
//! | 3 | `Session` (consumed) | `Result<ArmedSession>` |
//! | 4 | `&mut ArmedSession` | `Result<FlashOutcome>` |
//! | 5 | `&mut ArmedSession`, `&Config`, `FlashOutcome` | `Result<()>` |
//! | 6 | `ArmedSession` (consumed) | `Target` |
//! | 7 | `&Target` | `Result<()>` |
//!
//! Every phase also takes the event sink, and Phases 3, 4, 5 and 7 the
//! cancellation flag. Phase 2 pairs the claimed device with its `Target`
//! in a [`Session`], so no later phase takes a guard and a `Target`
//! separately and the two cannot describe different devices. Phase 3
//! arms the guard, which is why it consumes the `Session` and returns an
//! [`ArmedSession`]; Phases 4 and 5 borrow that. Phase 6 consumes it,
//! releasing the claim, and hands the `Target` back for Phase 7.
//!
//! Phase 6 is the only phase that cannot fail: releasing the claim is a
//! drop, and a `BLKRRPART` that does not take is a warning rather than
//! an error. A caller sequencing by hand writes `?` on every phase but
//! that one:
//!
//! ```no_run
//! use std::path::PathBuf;
//! use std::sync::atomic::AtomicBool;
//!
//! use imi_core::Events as _;
//! use imi_core::phases::{phase_0, phase_1, phase_2, phase_3, phase_4, phase_5, phase_6, phase_7};
//!
//! fn flash() -> imi_core::Result<()> {
//!     let mut config = imi_core::Config::new(PathBuf::from("image.iso"), PathBuf::from("/dev/sdX"));
//!     // `()` is the silent sink, and a sink refuses to confirm unless told.
//!     config.yes = true;
//!     let cancel = AtomicBool::new(false);
//!     let events = &mut ();
//!
//!     let target = phase_0::run(&config, events)?;
//!     let devts = phase_1::run(&target, events)?;
//!     let session = phase_2::run(target, &devts, events)?;
//!     let mut armed = phase_3::run(session, &cancel, events)?;
//!     let outcome = phase_4::run(&mut armed, config.throttle, &cancel, events)?;
//!     phase_5::run(&mut armed, &config, outcome, &cancel, events)?;
//!     let flashed = phase_6::run(armed, events);
//!     phase_7::run(&flashed, &cancel, events)?;
//!     // Not a phase: see below.
//!     events.finished(flashed.device_path());
//!     Ok(())
//! }
//! ```
//!
//! One step is easy to miss because it is not a phase.
//! [`crate::run_with`] ends with `events.finished(...)` on the device path,
//! which is what emits the "you can now safely remove" line. A caller
//! sequencing the phases by hand gets no such line unless it makes that
//! call itself — and on this tool, the absence of a success message is
//! not a cosmetic difference: it is the only positive signal that the
//! device is safe to unplug.
//!
//! [`Session`]: crate::Session
//! [`ArmedSession`]: crate::ArmedSession

pub mod phase_0;
pub mod phase_1;
pub mod phase_2;
pub mod phase_3;
pub mod phase_4;
pub mod phase_5;
pub mod phase_6;
pub mod phase_7;
