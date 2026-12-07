use super::read::Port;
use crate::database::{Record, Severity, index, ts_text};
use rusqlite::{Connection, params};

/// A connector's state changed, or it was seen for the first time (`from` is None).
pub struct DisplayChange {
    pub ts: i64,
    pub from: Option<Port>,
    pub to: Port,
}

impl DisplayChange {
    /// A monitor that was answering and stopped is the event worth a warning.
    fn lost_its_monitor(&self) -> bool {
        matches!(&self.from, Some(f) if f.status == "connected") && self.to.status != "connected"
    }

    fn summary(&self) -> String {
        let name = &self.to.name;
        match &self.from {
            None => format!("{name}: {} (EDID {} B)", self.to.status, self.to.edid_bytes),
            Some(f) if f.status != self.to.status => {
                format!(
                    "{name}: {} → {} (EDID {} → {} B)",
                    f.status, self.to.status, f.edid_bytes, self.to.edid_bytes
                )
            }
            Some(f) => format!(
                "{name}: still {}, changed (enabled {} → {}, EDID {} → {} B)",
                self.to.status, f.enabled, self.to.enabled, f.edid_bytes, self.to.edid_bytes
            ),
        }
    }
}

impl Record for DisplayChange {
    fn store(&self, c: &Connection) -> rusqlite::Result<()> {
        let ts = ts_text(self.ts);
        let p = &self.to;
        c.execute(
            "INSERT INTO displays (ts, connector, status, enabled, edid_bytes, edid_hash, mode)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                ts,
                p.name,
                p.status,
                p.enabled,
                p.edid_bytes,
                p.edid_hash,
                p.mode
            ],
        )?;
        let severity = if self.lost_its_monitor() {
            Severity::Warning
        } else {
            Severity::Info
        };
        index(c, "displays", &ts, Some((severity, &self.summary())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::{count, open};

    fn port(status: &str, edid: i64) -> Port {
        Port {
            name: "card0-HDMI-A-1".into(),
            status: status.into(),
            enabled: "enabled".into(),
            edid_bytes: edid,
            edid_hash: None,
            mode: None,
        }
    }

    #[test]
    fn losing_a_monitor_is_a_warning_with_both_states() {
        let c = open(":memory:");
        DisplayChange {
            ts: 1,
            from: Some(port("connected", 256)),
            to: port("disconnected", 0),
        }
        .store(&c)
        .unwrap();
        assert_eq!(
            count(
                &c,
                "SELECT COUNT(*) FROM displays WHERE status = 'disconnected'"
            ),
            1
        );
        let (sev, summary): (String, String) = c
            .query_row(
                "SELECT severity, summary FROM messages WHERE source = 'displays'",
                [],
                |r| Ok((r.get::<_, String>(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            summary,
            "card0-HDMI-A-1: connected → disconnected (EDID 256 → 0 B)"
        );
        assert_eq!(sev.to_lowercase(), "warning");
    }

    #[test]
    fn plugging_in_is_only_info() {
        let c = open(":memory:");
        DisplayChange {
            ts: 1,
            from: Some(port("disconnected", 0)),
            to: port("connected", 256),
        }
        .store(&c)
        .unwrap();
        assert_eq!(
            count(
                &c,
                "SELECT COUNT(*) FROM messages WHERE source = 'displays' AND severity != 'warning'"
            ),
            1
        );
    }
}
