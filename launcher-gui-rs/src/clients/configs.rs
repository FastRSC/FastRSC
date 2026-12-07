//! The lines the launcher keeps in each client's folder (docs/launcher-tunnel.md §8): the
//! machine token as every account's password and the realm's port on this machine as the server,
//! each one line of the client's own file; every other line, and every file it does not name, is the user's.
//!
//! | Client (`accounts`) | The token | The server |
//! |---|---|---|
//! | `idlersc` | `accounts/<name>.properties` `account-password=` | `Cache/ip.txt`, `Cache/port.txt`; the account files' `account-server-*` lines |
//! | `apos` | `accounts/<name>.properties` `password=` | `bot.properties` `host=`, `port=` |
//! | `plutonium` | `accounts/<name>.toml` `pass =` | `settings.toml` `[server] address =`; the key in the install's `data/RSA.json` |
//! | `rsc-c` | `options.ini` `password =` | `worlds.cfg`, one world: the port and the launcher's key; `options.ini` `last_world = 0` |
//! | `java` | none: it reads `FASTRSC_TOKEN_FILE` | `Cache/ip.txt`, `Cache/port.txt` |
//!
//! Plutonium runs each account file whose `enabled = true`: a file made has it for the character played alone, and a
//! Play sets it in the played character's file, the line alone.

use fastrsc_cli::characters::{self, glob};
use fastrsc_cli::client_configs::{self as lines, Style};
use fastrsc_cli::files;
use fastrsc_cli::tunnel::directory::Directory;
use num_bigint::BigUint;
use std::path::{Path, PathBuf};

pub const HOST: &str = "127.0.0.1";

/// What a client's folder in a realm's is made for: the token, the realm's port, the user's characters in that realm,
/// the one played (None for none), and the launcher's login key.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub token: String,
    pub port: u16,
    pub characters: Vec<String>,
    pub played: Option<String>,
    pub rsa_exponent: BigUint,
    pub rsa_modulus: BigUint,
}

impl Setup {
    /// A folder in `realm`'s, made for its characters in `d`, with the launcher's key.
    pub fn of(d: &Directory, realm: &str, token: &str, port: u16, played: Option<&str>) -> Setup {
        let keys = fastrsc_cli::tunnel::launcher_keys();
        Setup {
            token: token.to_string(),
            port,
            characters: d.character_names(Some(realm)),
            played: played.map(str::to_string),
            rsa_exponent: keys.exponent,
            rsa_modulus: keys.modulus,
        }
    }

    /// `String.valueOf(played)`: what a Plutonium file's name is compared with.
    fn played_text(&self) -> &str {
        self.played.as_deref().unwrap_or("null")
    }
}

fn io(e: std::io::Error, p: &Path) -> String {
    files::message(&e, p)
}

/// The account files and settings of `form` in `folder`, made where missing and their lines set; `install` the
/// client's install, where Plutonium reads its key.
pub fn write(form: Option<&str>, folder: &Path, install: &Path, s: &Setup) -> Result<(), String> {
    let Some(form) = form else { return Ok(()) };
    match form {
        "idlersc" => {
            for name in &s.characters {
                if let Some(f) = account(folder, name, ".properties", &format!("account-name={}\n", name))? {
                    lines::set(&f, None, "account-password", &s.token, Style::Properties)?;
                    lines::set(&f, None, "account-server-option-address", "custom", Style::Properties)?;
                    lines::set(&f, None, "account-server-custom-address", HOST, Style::Properties)?;
                    lines::set(&f, None, "account-server-option-port", "custom", Style::Properties)?;
                    lines::set(&f, None, "account-server-custom-port", &s.port.to_string(), Style::Properties)?;
                }
            }
            cache(folder, s.port)?;
        }
        "apos" => {
            for name in &s.characters {
                if let Some(f) = account(folder, name, ".properties", &format!("username={}\n", name))? {
                    lines::set(&f, None, "password", &s.token, Style::Properties)?;
                }
            }
            let bot = folder.join("bot.properties");
            lines::set(&bot, None, "host", HOST, Style::Properties)?;
            lines::set(&bot, None, "port", &s.port.to_string(), Style::Properties)?;
        }
        "plutonium" => {
            for name in &s.characters {
                let played = fastrsc_cli::jstr::eq_ignore_case(name, s.played_text());
                // skip_tutorial.py is a script Plutonium ships that needs no settings: a character on Tutorial Island
                // picks a look and skips it, any other stops at once.
                let text = format!(
                    "# Plutonium runs every account enabled here, each its [script] of scripts/.\n[account]\nuser = \"{}\"\n\
                     pass = \"\"\nautologin = true\nenabled = {}\ndebug = true\n\n[script]\nname = \"skip_tutorial.py\"\n",
                    name, played
                );
                if let Some(f) = account(folder, name, ".toml", &text)? {
                    lines::set(&f, Some("account"), "pass", &lines::toml(&s.token), Style::Toml)?;
                    // Play adds the character played to the accounts Plutonium runs, and takes none away.
                    if played {
                        lines::set(&f, Some("account"), "enabled", "true", Style::Toml)?;
                    }
                }
            }
            let settings = folder.join("settings.toml");
            let stock = install.join("settings.toml");
            if !settings.exists() && stock.is_file() {
                std::fs::copy(&stock, &settings).map_err(|e| io(e, &settings))?;
            }
            lines::set(
                &settings,
                Some("server"),
                "address",
                &lines::toml(&format!("{}:{}", HOST, s.port)),
                Style::Toml,
            )?;
            let data = install.join("data");
            if data.is_dir() {
                lines::write_private(
                    &data.join("RSA.json"),
                    &format!("{{\"Exponent\":\"{}\",\"Modulus\":\"{}\"}}\n", s.rsa_exponent, s.rsa_modulus),
                )?;
            }
        }
        "rsc-c" => {
            let options = folder.join("options.ini");
            lines::set(&options, None, "password", &s.token, Style::Ini)?;
            if let Some(p) = &s.played {
                lines::set(&options, None, "username", p, Style::Ini)?;
            }
            lines::set(&options, None, "last_world", "0", Style::Ini)?;
            lines::write_private(
                &folder.join("worlds.cfg"),
                &format!("FastRSC {} {} {} {}\n", HOST, s.port, rsc_hex(&s.rsa_exponent), rsc_hex(&s.rsa_modulus)),
            )?;
        }
        "java" => cache(folder, s.port)?,
        _ => {}
    }
    lines::token(Some(form), folder, &s.token)
}

/// A key's number in hexadecimal as rsc-c reads it: whole 32-bit words, zeros before
/// (`clients/rsc-c/src/lib/rsa/rsa-tiny.c`'s `rsa_hex_fits` refuses any other length).
pub fn rsc_hex(n: &BigUint) -> String {
    let hex = n.to_str_radix(16);
    format!("{}{}", "0".repeat((8 - hex.len() % 8) % 8), hex)
}

/// The Java client's server, which IdleRSC reads as well: `Cache/ip.txt` and `Cache/port.txt`.
fn cache(folder: &Path, port: u16) -> Result<(), String> {
    let cache = folder.join("Cache");
    std::fs::create_dir_all(&cache).map_err(|e| io(e, &cache))?;
    let ip = cache.join("ip.txt");
    std::fs::write(&ip, format!("{}\n", HOST)).map_err(|e| io(e, &ip))?;
    let p = cache.join("port.txt");
    std::fs::write(&p, format!("{}\n", port)).map_err(|e| io(e, &p))
}

/// The name of `name`'s account file in `folder`'s `accounts`, without its `ext`, as the folder has it: the file of that
/// name whatever its case; None for none.
pub fn account_file(folder: &Path, name: &str, ext: &str) -> Result<Option<String>, String> {
    let dir = folder.join("accounts");
    if !characters::nameable(name) || !dir.is_dir() {
        return Ok(None);
    }
    if dir.join(format!("{}{}", name, ext)).is_file() {
        return Ok(Some(name.to_string()));
    }
    for f in glob(&dir, ext).map_err(|e| io(e, &dir))? {
        let file = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = &file[..file.len() - ext.len()];
        if fastrsc_cli::jstr::eq_ignore_case(stem, name) && f.is_file() {
            return Ok(Some(stem.to_string()));
        }
    }
    Ok(None)
}

/// `accounts/<name><ext>`, written with `text` when missing; None for a name no file takes.
fn account(folder: &Path, name: &str, ext: &str, text: &str) -> Result<Option<PathBuf>, String> {
    if !characters::nameable(name) {
        return Ok(None);
    }
    let dir = folder.join("accounts");
    std::fs::create_dir_all(&dir).map_err(|e| io(e, &dir))?;
    let file = dir.join(format!("{}{}", name, ext));
    if !file.exists() {
        lines::write_private(
            &file,
            &format!(
                "# Written by the FastRSC launcher for you to edit; it keeps the password and the server lines.\n{}",
                text
            ),
        )?;
    }
    Ok(Some(file))
}
