//! Sources read on a timer: what they read only changes slowly, or only changes at all while
//! something runs, so a look every few seconds costs less than following it.
//!
//! - `sampler/`: `/proc`, `/sys` (hwmon, RAPL, battery) and `nvidia-smi`, every 10 s.
//! - `packages/`: the pacman, apt, zypper and dnf histories, every 30 s.
//! - `profiles/`: the power profiles (power-profiles-daemon, tccd), every 10 s, stored on change.
//! - `displays/`: the monitors the kernel sees in `/sys/class/drm`, every second, stored on change.
//! - `spike/`: the CPU package temperature every second; what was running when it jumps.
//!
//! The loop is here, once; each source says only how often and what one look does (the Strategy
//! pattern).

pub mod displays;
pub mod packages;
pub mod profiles;
pub mod sampler;
pub mod spike;

use std::time::Duration;

/// What a polled source supplies to the loop.
pub trait Poller {
    fn every(&self) -> Duration;
    /// One look: read what is new and hand its records to `database::write`.
    fn poll(&mut self);
}

/// Polls forever: a look at once, then one every `every()`.
pub fn poll(p: &mut impl Poller) {
    loop {
        p.poll();
        std::thread::sleep(p.every());
    }
}
