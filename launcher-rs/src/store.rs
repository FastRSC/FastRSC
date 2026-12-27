//! The sign-in on disk (the launcher's `MachineStore`, docs/launcher.md §5.1): one site's session token and the machine's
//! label, in a properties file only its owner can read. The launcher and the bot engine share it, and `signin.lock`
//! beside it (`signin`, docs/self-hosted-bots.md §8.2).

use crate::props::Props;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub site: String,
    pub token: String,
    pub label: String,
}

/// The lock a process holds while it shows a device code, beside the store.
pub const LOCK_FILE: &str = "signin.lock";

/// How often `watch` looks at the file.
pub const WATCH: std::time::Duration = std::time::Duration::from_millis(500);

pub struct MachineStore {
    file: PathBuf,
}

impl MachineStore {
    pub fn new(file: &Path) -> MachineStore {
        MachineStore { file: file.to_path_buf() }
    }

    /// The machine signed in to `site`; None for none, or one of another site.
    pub fn load(&self, site: &str) -> Result<Option<Machine>, String> {
        if !self.file.is_file() {
            return Ok(None);
        }
        let text = crate::files::read_string(&self.file).map_err(|e| crate::files::message(&e, &self.file))?;
        let p = Props::load(&text)?;
        let (Some(s), Some(token)) = (p.get("site"), p.get("token")) else { return Ok(None) };
        if s != site || token.is_empty() {
            return Ok(None);
        }
        Ok(Some(Machine { site: s.into(), token: token.into(), label: p.get("label").unwrap_or("").into() }))
    }

    pub fn save(&self, m: &Machine) -> Result<(), String> {
        let dir = self.file.parent().map(Path::to_path_buf).unwrap_or_default();
        let r = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(&dir)?;
            crate::platform::owner_only(&dir, true)?;
            let mut p = Props::new();
            p.set("site", &m.site);
            p.set("token", &m.token);
            p.set("label", &m.label);
            let text = p.store(
                "fastrsc launcher: this machine's sign-in. Keep it private.",
                &crate::props::java_date_now(),
                crate::EOL,
            );
            crate::files::replace(&self.file, text.as_bytes(), ".launcher", true)
        })();
        r.map_err(|e| crate::files::message(&e, &self.file))
    }

    /// The sign-in cleared if it still holds `token`: one another process wrote since is kept.
    pub fn forget(&self, token: &str) -> Result<(), String> {
        let text = match crate::files::read_string(&self.file) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(crate::files::message(&e, &self.file)),
        };
        if Props::load(&text)?.get("token") == Some(token) { self.clear() } else { Ok(()) }
    }

    /// `signin.lock` beside the store, held until the file is dropped; None while another process holds it.
    pub fn try_lock_sign_in(&self) -> Result<Option<std::fs::File>, String> {
        let dir = self.file.parent().map(Path::to_path_buf).unwrap_or_default();
        let lock_file = dir.join(LOCK_FILE);
        let r = (|| -> std::io::Result<std::fs::File> {
            std::fs::create_dir_all(&dir)?;
            crate::platform::owner_only(&dir, true)?;
            std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&lock_file)
        })();
        let f = r.map_err(|e| crate::files::message(&e, &lock_file))?;
        match f.try_lock() {
            Ok(()) => Ok(Some(f)),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(e)) => Err(crate::files::message(&e, &lock_file)),
        }
    }

    /// What the file is now, by its modification time and length; None while there is none. A change of it is a
    /// change of the sign-in, which a process holding it reads again (`watch`).
    pub fn stamp(&self) -> Option<(std::time::SystemTime, u64)> {
        let m = std::fs::metadata(&self.file).ok()?;
        Some((m.modified().ok()?, m.len()))
    }

    /// Returns once the file is other than `since` (`stamp`): written, replaced or removed. It is looked at each
    /// `WATCH`.
    pub async fn watch(&self, since: Option<(std::time::SystemTime, u64)>) -> Option<(std::time::SystemTime, u64)> {
        loop {
            let now = self.stamp();
            if now != since {
                return now;
            }
            tokio::time::sleep(WATCH).await;
        }
    }

    pub fn clear(&self) -> Result<(), String> {
        match std::fs::remove_file(&self.file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(crate::files::message(&e, &self.file)),
        }
    }
}
