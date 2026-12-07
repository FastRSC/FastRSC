//! The sign-in on disk (the launcher's `MachineStore`, docs/launcher.md §5.1): one site's session token and the machine's
//! label, in a properties file only its owner can read.

use crate::props::Props;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub site: String,
    pub token: String,
    pub label: String,
}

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

    pub fn clear(&self) -> Result<(), String> {
        match std::fs::remove_file(&self.file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(crate::files::message(&e, &self.file)),
        }
    }
}
