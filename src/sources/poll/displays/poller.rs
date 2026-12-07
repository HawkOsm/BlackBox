use super::read::{DRM, Port, read_ports};
use super::store::DisplayChange;
use crate::database;
use crate::sources::poll::Poller;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

pub(super) struct DisplayPoller {
    /// The state last stored for each connector. Kept in memory after start-up: a change just
    /// sent may still be on its way to the database.
    last: HashMap<String, Port>,
}

impl DisplayPoller {
    /// Starts from the last stored state of each connector, so a restart does not store it again.
    pub(super) fn resume() -> Self {
        let last = database::read(|c| {
            let mut q = c
                .prepare(
                    "SELECT connector, status, enabled, edid_bytes, edid_hash, mode FROM displays
                     WHERE display_id IN (SELECT MAX(display_id) FROM displays GROUP BY connector)",
                )
                .ok()?;
            let rows = q
                .query_map([], |r| {
                    Ok(Port {
                        name: r.get(0)?,
                        status: r.get(1)?,
                        enabled: r.get(2)?,
                        edid_bytes: r.get(3)?,
                        edid_hash: r.get(4)?,
                        mode: r.get(5)?,
                    })
                })
                .ok()?;
            Some(rows.filter_map(|p| p.ok()).collect::<Vec<_>>())
        })
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.name.clone(), p))
        .collect();
        DisplayPoller { last }
    }
}

/// The connectors in `now` that differ from `last`, each with what it was before (None the first
/// time it is seen). `last` is brought up to date. A connector that vanishes is left alone: a GPU
/// that is unbound is not a monitor that was unplugged.
fn changes(last: &mut HashMap<String, Port>, now: Vec<Port>) -> Vec<(Option<Port>, Port)> {
    let mut out = Vec::new();
    for port in now {
        if last.get(&port.name) == Some(&port) {
            continue;
        }
        let from = last.insert(port.name.clone(), port.clone());
        out.push((from, port));
    }
    out
}

impl Poller for DisplayPoller {
    fn every(&self) -> Duration {
        Duration::from_secs(1)
    }

    fn poll(&mut self) {
        for (from, to) in changes(&mut self.last, read_ports(Path::new(DRM))) {
            database::write(DisplayChange {
                ts: database::now(),
                from,
                to,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(status: &str, edid: i64) -> Port {
        Port {
            name: "card0-HDMI-A-1".into(),
            status: status.into(),
            enabled: "enabled".into(),
            edid_bytes: edid,
            edid_hash: (edid > 0).then(|| "aa".into()),
            mode: Some("2560x1440".into()),
        }
    }

    #[test]
    fn only_a_change_is_reported_and_a_flap_is_two_changes() {
        let mut last = HashMap::new();
        let first = changes(&mut last, vec![port("connected", 256)]);
        assert_eq!(first.len(), 1);
        assert!(first[0].0.is_none());

        assert!(changes(&mut last, vec![port("connected", 256)]).is_empty());

        let drop = changes(&mut last, vec![port("disconnected", 0)]);
        assert_eq!(drop[0].0.as_ref().unwrap().status, "connected");
        let back = changes(&mut last, vec![port("connected", 256)]);
        assert_eq!(back[0].0.as_ref().unwrap().status, "disconnected");
    }

    #[test]
    fn a_connector_that_disappears_is_not_a_change() {
        let mut last = HashMap::new();
        changes(&mut last, vec![port("connected", 256)]);
        assert!(changes(&mut last, vec![]).is_empty());
    }
}
