//! The raw key/value pairs of upstream's `.conf` files, read with the rules of `util/YMLReader.java`. Files are read
//! in order into one map, so the first file to set a key keeps it, except where noted below.
//!
//! Per line (`YMLReader.java:29-82`):
//!
//! - A line with a `#` is skipped when splitting it on `#` leaves fewer than two parts (`String.split` drops trailing
//!   empty strings, so `"a: b #"` is skipped whole), or when its first `#` comes before its first `:`. Otherwise the
//!   line becomes its first `#`-separated part that holds a `:`.
//! - The line is split on `:` (trailing empty parts dropped again) and each part trimmed.
//! - Two parts: a key and its value. A value of `null` in any case always replaces; any other value is kept only if
//!   the key is not set yet.
//! - Three parts: the key and `part1:part2`, always replacing (`db_host: localhost:3306`).
//! - One part, or four and more (a URL with a port), sets nothing.

use std::collections::BTreeMap;
use std::path::Path;

use fastrsc_java::string;

use super::ConfigException;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ConfSettings {
    values: BTreeMap<String, String>,
}

/// The settings a server started from a directory with a conf file reads, and the file it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    pub settings: ConfSettings,
    pub config_file: String,
}

impl ConfSettings {
    pub fn new(values: BTreeMap<String, String>) -> ConfSettings {
        ConfSettings { values }
    }

    pub fn empty() -> ConfSettings {
        ConfSettings::default()
    }

    pub fn values(&self) -> &BTreeMap<String, String> {
        &self.values
    }

    /// These settings with `file`'s lines read on top. A file that is not UTF-8 is unreadable, as a missing one is.
    pub fn read(&self, file: &Path) -> std::io::Result<ConfSettings> {
        let mut settings = self.values.clone();
        let text = String::from_utf8(std::fs::read(file)?)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        for line in string::lines(&text) {
            read_line(&mut settings, line);
        }
        Ok(ConfSettings { values: settings })
    }

    /// These settings with `overrides` replacing whatever they name, as the reference's embedded boot lays them over
    /// the files.
    pub fn r#override(&self, overrides: &BTreeMap<String, String>) -> ConfSettings {
        let mut settings = self.values.clone();
        settings.extend(overrides.iter().map(|(k, v)| (k.clone(), v.clone())));
        ConfSettings { values: settings }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// What `ServerConfiguration.initConfig` reads from the working directory `dir`: `connections.conf`, then
    /// `local.conf` when it exists instead of `conf_file` (`ServerConfiguration.java:764-780`). Neither readable
    /// leaves the defaults, named `"Default values"`.
    pub fn for_server(dir: &Path, conf_file: &str) -> Result<Loaded, ConfigException> {
        // ServerConfiguration.java:381-383 terminates the server.
        let settings = ConfSettings::empty()
            .read(&dir.join("connections.conf"))
            .map_err(|_| ConfigException::new("Properties file connections.conf not found, terminating server."))?;
        for name in ["local.conf", conf_file] {
            // Unreadable, missing or not UTF-8: the next file is tried (ServerConfiguration.java:766-779).
            if let Ok(read) = settings.read(&dir.join(name)) {
                return Ok(Loaded { settings: read, config_file: name.to_string() });
            }
        }
        Ok(Loaded { settings, config_file: "Default values".to_string() })
    }
}

pub(crate) fn read_line(settings: &mut BTreeMap<String, String>, line: &str) {
    let mut line = line;
    if line.contains('#') {
        if string::split(line, '#').len() < 2 {
            return;
        }
        let index_of = |c: char| line.find(c).map_or(-1, |i| i as i64);
        if index_of('#') < index_of(':') {
            return;
        }
        if let Some(part) = string::split(line, '#').into_iter().find(|part| part.contains(':')) {
            line = part;
        }
    }
    let elems: Vec<&str> = string::split(line, ':').into_iter().map(string::trim).collect();
    match elems.len() {
        2 => {
            if string::equals_ignore_case(elems[1], "null") || !settings.contains_key(elems[0]) {
                settings.insert(elems[0].to_string(), elems[1].to_string());
            }
        }
        3 => {
            settings.insert(elems[0].to_string(), format!("{}:{}", elems[1], elems[2]));
        }
        _ => {}
    }
}
