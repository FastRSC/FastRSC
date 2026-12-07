//! Where the launcher keeps things on this machine (the launcher's `Places`, docs/launcher.md §5.1).

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Places {
    pub config: PathBuf,
    pub data: PathBuf,
    pub folders: PathBuf,
    pub os: String,
    pub arch: String,
}

pub const README_FILE: &str = "README.md";
pub const LAUNCHER_FILE: &str = "launcher.json";

impl Places {
    pub fn of(
        env: &dyn Fn(&str) -> Option<String>,
        os: &str,
        arch: &str,
        user_home: &Path,
        home: Option<&Path>,
    ) -> Places {
        if let Some(h) = home {
            return Places {
                config: h.join("config"),
                data: h.join("data"),
                folders: h.join("FastRSC"),
                os: os.into(),
                arch: arch.into(),
            };
        }
        let folders = user_home.join("FastRSC");
        match os {
            "windows" => {
                let roaming = env("APPDATA").map(PathBuf::from).unwrap_or_else(|| user_home.join("AppData/Roaming"));
                let local = env("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| user_home.join("AppData/Local"));
                Places {
                    config: roaming.join("fastrsc"),
                    data: local.join("fastrsc"),
                    folders,
                    os: os.into(),
                    arch: arch.into(),
                }
            }
            "macos" => {
                let support = user_home.join("Library/Application Support/fastrsc");
                Places { config: support.clone(), data: support, folders, os: os.into(), arch: arch.into() }
            }
            _ => {
                let config = env("XDG_CONFIG_HOME")
                    .filter(|c| !crate::jstr::is_blank(c))
                    .map(PathBuf::from)
                    .unwrap_or_else(|| user_home.join(".config"));
                let data = env("XDG_DATA_HOME")
                    .filter(|c| !crate::jstr::is_blank(c))
                    .map(PathBuf::from)
                    .unwrap_or_else(|| user_home.join(".local/share"));
                Places {
                    config: config.join("fastrsc"),
                    data: data.join("fastrsc"),
                    folders,
                    os: os.into(),
                    arch: arch.into(),
                }
            }
        }
    }

    pub fn current(home: Option<&Path>) -> Places {
        Places::of(
            &|k| std::env::var(k).ok(),
            crate::platform::os(),
            crate::platform::arch(),
            &crate::platform::home_dir(),
            home,
        )
    }

    pub fn machine_file(&self) -> PathBuf {
        self.config.join("launcher.properties")
    }
    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.properties")
    }
    pub fn clients(&self) -> PathBuf {
        self.data.join("clients")
    }
    pub fn release_file(&self) -> PathBuf {
        self.data.join("release.json")
    }
    pub fn seen_file(&self) -> PathBuf {
        self.data.join("release.seen")
    }
}

/// The name of `realm`'s folder, the same on every system (`Places.realmFolder`).
pub fn realm_folder(realm: &str) -> String {
    let replaced: String = realm
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' || c == '.' || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let name = replaced.trim_matches(|c| c == '.' || c == ' ');
    let name = if name.is_empty() { String::new() } else { crate::jstr::capitalize(name) };
    if name.is_empty() || reserved(&name) { format!("_{}", name) } else { name }
}

/// `(?i)(con|prn|aux|nul|com[0-9]|lpt[0-9])(\..*)?|README\.md|launcher\.json`, the whole name.
fn reserved(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower == README_FILE.to_ascii_lowercase() || lower == LAUNCHER_FILE.to_ascii_lowercase() {
        return true;
    }
    let stem = match lower.find('.') {
        Some(i) => &lower[..i],
        None => lower.as_str(),
    };
    matches!(stem, "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.as_bytes()[3].is_ascii_digit())
}
