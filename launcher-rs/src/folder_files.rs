//! The two files the launcher owns in `~/FastRSC` (the launcher's `FolderFiles`): the readme, the same on every machine,
//! and `launcher.json`, this machine's values the readme refers to.

use crate::json::{Map, Value};
use crate::places;
use crate::prelogin::rsa::RsaKeys;
use std::path::Path;

pub const README: &[u8] = include_bytes!("../../launcher/src/main/resources/fastrsc/launcher/folder-readme.md");

/// The host every client connects to.
pub const HOST: &str = "127.0.0.1";

#[derive(Clone, Debug)]
pub struct Realm {
    pub key: String,
    pub authentic: bool,
    pub port: i64,
    pub listening: bool,
}

/// The values file's text.
pub fn values(version: &str, folders: &Path, token_file: &Path, rsa: &RsaKeys, realms: &[Realm]) -> String {
    let mut list = Vec::new();
    for r in realms {
        let key = crate::jstr::lower_root(&r.key);
        list.push(Value::Map(
            Map::new()
                .with("key", key.as_str())
                .with("name", crate::jstr::capitalize(&key))
                .with("folder", places::realm_folder(&key))
                .with("port", r.port)
                .with("listening", r.listening)
                .with("api", format!("http://{}:{}", HOST, r.port))
                .with("authentic_clients", r.authentic),
        ));
    }
    let o = Map::new()
        .with(
            "_written_by",
            format!(
                "the FastRSC launcher, at each start and whenever a value changes: edits are replaced. {} beside it says what each value is.",
                places::README_FILE
            ),
        )
        .with("launcher_version", version)
        .with("folder", crate::files::normalized(folders).display().to_string())
        .with("token_file", crate::files::normalized(token_file).display().to_string())
        .with("host", HOST)
        .with("rsa_exponent", rsa.exponent.to_string())
        .with("rsa_modulus", rsa.modulus.to_string())
        .with("realms", Value::List(list));
    crate::json::pretty(&Value::Map(o)) + "\n"
}

/// `b` written over `f` unless it holds that already: whether it was.
pub fn write_changed(f: &Path, b: &[u8]) -> Result<bool, String> {
    if f.is_file() {
        if let Ok(was) = std::fs::read(f) {
            if was == b {
                return Ok(false);
            }
        }
    }
    crate::files::replace(f, b, ".launcher", false).map_err(|e| crate::files::message(&e, f))?;
    Ok(true)
}
