//! One look at every connector under `/sys/class/drm` (`card0-HDMI-A-1`, `card1-eDP-1`, …).

use std::fs;
use std::path::Path;

pub(crate) const DRM: &str = "/sys/class/drm";

/// What the kernel says about one connector right now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Port {
    /// The sysfs directory name, `card0-HDMI-A-1`.
    pub name: String,
    /// `connected`, `disconnected` or `unknown`.
    pub status: String,
    /// `enabled` when a display pipe is driving it, else `disabled`.
    pub enabled: String,
    /// Size of the monitor's EDID; 0 means the monitor is not answering.
    pub edid_bytes: i64,
    /// FNV-1a of the EDID, to tell one monitor from another; None without an EDID.
    pub edid_hash: Option<String>,
    /// The first (preferred) mode the connector offers, `2560x1440`.
    pub mode: Option<String>,
}

/// Every connector under `root`, sorted by name. A connector that cannot be read is left out.
pub(crate) fn read_ports(root: &Path) -> Vec<Port> {
    let Ok(dir) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut ports: Vec<Port> = dir
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            // `card0` itself and `renderD128` have no dash-separated connector part
            name.starts_with("card").then_some(())?;
            name.contains('-').then_some(())?;
            let path = e.path();
            let status = text(&path.join("status"))?;
            let edid = fs::read(path.join("edid")).unwrap_or_default();
            Some(Port {
                name,
                status,
                enabled: text(&path.join("enabled")).unwrap_or_else(|| "unknown".into()),
                edid_bytes: edid.len() as i64,
                edid_hash: (!edid.is_empty()).then(|| fnv1a(&edid)),
                mode: text_first_line(&path.join("modes")),
            })
        })
        .collect();
    ports.sort_by(|a, b| a.name.cmp(&b.name));
    ports
}

fn text(path: &Path) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_string())
}

fn text_first_line(path: &Path) -> Option<String> {
    let s = fs::read_to_string(path).ok()?;
    let line = s.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// A hash that is the same on every run, unlike `DefaultHasher`, so a restart sees no change.
fn fnv1a(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connector(root: &Path, name: &str, status: &str, edid: &[u8], modes: &str) {
        let d = root.join(name);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("status"), format!("{status}\n")).unwrap();
        fs::write(d.join("enabled"), "enabled\n").unwrap();
        fs::write(d.join("edid"), edid).unwrap();
        fs::write(d.join("modes"), modes).unwrap();
    }

    #[test]
    fn a_connected_port_has_its_edid_and_a_dead_one_has_none() {
        let root = std::env::temp_dir().join(format!("bb_drm_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        connector(
            &root,
            "card0-HDMI-A-1",
            "connected",
            &[1, 2, 3],
            "2560x1440\n1920x1080\n",
        );
        connector(&root, "card0-DP-5", "disconnected", &[], "");
        fs::create_dir_all(root.join("card0")).unwrap(); // not a connector
        fs::create_dir_all(root.join("renderD128")).unwrap();

        let ports = read_ports(&root);
        let names: Vec<_> = ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["card0-DP-5", "card0-HDMI-A-1"]);
        let hdmi = &ports[1];
        assert_eq!(
            (hdmi.edid_bytes, hdmi.mode.as_deref()),
            (3, Some("2560x1440"))
        );
        assert!(hdmi.edid_hash.is_some());
        let dp = &ports[0];
        assert_eq!(
            (dp.edid_bytes, dp.edid_hash.clone(), dp.mode.clone()),
            (0, None, None)
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_hash_is_stable_and_tells_monitors_apart() {
        assert_eq!(fnv1a(b"abc"), fnv1a(b"abc"));
        assert_ne!(fnv1a(b"abc"), fnv1a(b"abd"));
    }
}
