//! The display connectors (HDMI, DisplayPort, eDP) as the kernel lists them in
//! `/sys/class/drm`, every second, stored only when one changes. Pure sysfs: no compositor, no
//! GPU vendor tools, so it looks the same on Intel, AMD and NVIDIA, and never wakes a sleeping GPU.
//!
//! It exists to catch a monitor that stops getting a picture: the row says when the connector
//! lost its sink (`connected` → `disconnected`, EDID gone) and what else the machine was doing then.
//!
//! - `read.rs`: one `Port` per connector, from its `status`, `enabled`, `edid` and `modes` files.
//! - `poller.rs`: noticing a change.
//! - `store.rs`: `DisplayChange` and its SQL.

mod poller;
mod read;
mod store;

pub(crate) use read::{DRM, read_ports};

use super::poll;
use crate::sources::supervise;
use poller::DisplayPoller;

pub fn start() {
    let mut displays = DisplayPoller::resume();
    supervise("displays", move || poll(&mut displays));
}
