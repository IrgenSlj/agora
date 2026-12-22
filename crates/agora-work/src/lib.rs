//! Sums over how the work goes. The readers in `agora-source` hand over records of sessions,
//! local checks and CI runs; this crate turns them into rows. Pure functions only: no files,
//! no network, and nothing here enters a log (see "The session side" in the architecture).
#![forbid(unsafe_code)]

pub mod speed;
