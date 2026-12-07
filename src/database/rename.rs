//! Desklog was called Blackbox up to 0.3.0. The first start after the rename moves the old
//! recording into the new folder, so an upgrade keeps its history instead of starting empty.

use std::path::Path;

/// Moves `~/.local/share/blackbox/blackbox.db` (and its `-wal` and `-shm`) to
/// `~/.local/share/desklog/desklog.db`, once: when the new database does not exist yet.
/// `db` is the database the recorder is about to open: a database kept elsewhere (`DESKLOG_DB`
/// pointing somewhere else) leaves the old recording alone. Whether `DESKLOG_DB` is set does not
/// matter, only where it points: the service sets it to the default path.
/// Returns whether it moved anything. Must run before anything opens the database.
pub fn move_blackbox_data(home: &Path, db: &str) -> std::io::Result<bool> {
    let old = home.join(".local/share/blackbox");
    let new = home.join(".local/share/desklog");
    if Path::new(db) != new.join("desklog.db")
        || new.join("desklog.db").exists()
        || !old.join("blackbox.db").exists()
    {
        return Ok(false);
    }
    std::fs::create_dir_all(&new)?;
    std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    // The main file goes last: if this stops half way, `desklog.db` is still missing and the
    // next start finishes the job, instead of opening the database without its WAL.
    for suffix in ["-wal", "-shm", ""] {
        let from = old.join(format!("blackbox.db{suffix}"));
        if from.exists() {
            std::fs::rename(from, new.join(format!("desklog.db{suffix}")))?;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::move_blackbox_data;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// The database the recorder opens by default under `home`.
    fn default_db(home: &Path) -> String {
        home.join(".local/share/desklog/desklog.db")
            .display()
            .to_string()
    }

    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("dl_test_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join(".local/share/blackbox")).unwrap();
        home
    }

    #[test]
    fn moves_the_database_and_its_wal_once() {
        let home = home("move");
        let old = home.join(".local/share/blackbox");
        for (file, text) in [("blackbox.db", "db"), ("blackbox.db-wal", "wal")] {
            fs::write(old.join(file), text).unwrap();
        }

        assert!(move_blackbox_data(&home, &default_db(&home)).unwrap());
        let new = home.join(".local/share/desklog");
        assert_eq!(fs::read_to_string(new.join("desklog.db")).unwrap(), "db");
        assert_eq!(
            fs::read_to_string(new.join("desklog.db-wal")).unwrap(),
            "wal"
        );
        assert!(!old.join("blackbox.db").exists());
        assert!(
            !move_blackbox_data(&home, &default_db(&home)).unwrap(),
            "a second start moves nothing"
        );
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn never_overwrites_an_existing_desklog_database() {
        let home = home("keep");
        fs::write(home.join(".local/share/blackbox/blackbox.db"), "old").unwrap();
        let new = home.join(".local/share/desklog");
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("desklog.db"), "new").unwrap();

        assert!(!move_blackbox_data(&home, &default_db(&home)).unwrap());
        assert_eq!(fs::read_to_string(new.join("desklog.db")).unwrap(), "new");
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_database_kept_elsewhere_leaves_the_old_one_alone() {
        let home = home("elsewhere");
        let old = home.join(".local/share/blackbox/blackbox.db");
        fs::write(&old, "old").unwrap();

        let elsewhere = home.join("test.db").display().to_string();
        assert!(!move_blackbox_data(&home, &elsewhere).unwrap());
        assert!(old.exists());
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn nothing_to_do_on_a_fresh_install() {
        let home = home("fresh");
        assert!(!move_blackbox_data(&home, &default_db(&home)).unwrap());
        assert!(!home.join(".local/share/desklog").exists());
        fs::remove_dir_all(&home).unwrap();
    }
}
