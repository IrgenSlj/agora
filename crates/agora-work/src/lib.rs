//! Sums over how the work goes. The readers in `agora-source` hand over records of sessions,
//! local checks and CI runs; this crate turns them into rows. It also holds the rules of
//! `agora practice`. Pure functions only: no files and no network (see "The session side" in
//! the architecture).

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod health;
pub mod measured;
pub mod practice;
pub mod runs;
pub mod sessions;
pub mod speed;
pub mod spend;
pub mod sweep;
