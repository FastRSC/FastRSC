//! The window's command line:
//!
//! ```text
//! FastRSC [--site <url>] [--release <url>] [--trust-key <base64 Ed25519 public key>] [--home <dir>]
//!     [--client-java <java>] [--hidden] [--shots <dir>] [--quit-after-shots]
//! ```
//!
//! `--site` the website; `--release` the folder the release's manifest is read from; `--trust-key` one more release key,
//! taken only for a release on loopback; `--home` one folder for the token, the settings and the clients in place of the
//! system's; `--client-java` the Java the clients run on in place of the release's runtime; `--hidden` the start in the
//! tray, the window not shown until asked for (start at login, `login`); `--shots` each screen's snapshot written there,
//! for the comparison workflow. Alone, `--version` prints the version, and `--login-item-check` registers the app as a
//! login item and unregisters it, saying each step's outcome (macOS, for `verify-update app`).

use std::path::PathBuf;

pub const SITE: &str = "https://fastrsc.spud.best";
/// The latest release's files (docs/launcher.md §6.1).
pub const RELEASE: &str = "https://github.com/FastRSC/FastRSC/releases/latest/download/";

pub const USAGE: &str =
    "usage: [--site <url>] [--release <url>] [--trust-key <key>] [--home <dir>] [--client-java <java>] [--hidden]";

#[derive(Clone, Debug)]
pub struct Options {
    pub site: String,
    pub release: String,
    pub trusted: Vec<Vec<u8>>,
    pub home: Option<PathBuf>,
    pub client_java: Option<PathBuf>,
    pub shots: Option<PathBuf>,
    pub quit_after_shots: bool,
    pub hidden: bool,
    /// The arguments as given, which a restart starts the window with again.
    pub args: Vec<String>,
}

fn host(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit_once('@').map(|a| a.1).unwrap_or(authority);
    let h = if authority.starts_with('[') {
        authority.split_inclusive(']').next()?.to_string()
    } else {
        authority.split(':').next()?.to_string()
    };
    if h.is_empty() { None } else { Some((scheme.to_lowercase(), h.to_lowercase())) }
}

pub fn loopback(url: &str) -> bool {
    host(url).is_some_and(|(_, h)| matches!(h.as_str(), "localhost" | "127.0.0.1" | "[::1]" | "::1"))
}

/// `args` without `--hidden`: a start the user sees the window of.
pub fn shown_args(args: &[String]) -> Vec<String> {
    args.iter().filter(|a| *a != fastrsc_cli::login_item::HIDDEN).cloned().collect()
}

pub fn parse(args: &[String]) -> Result<Options, String> {
    use base64::Engine;
    let mut o = Options {
        site: SITE.into(),
        release: RELEASE.into(),
        trusted: fastrsc_cli::release::trusted_keys(),
        home: None,
        client_java: None,
        shots: None,
        quit_after_shots: false,
        hidden: false,
        args: args.to_vec(),
    };
    let mut extra = None;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--quit-after-shots" => o.quit_after_shots = true,
            "--hidden" => o.hidden = true,
            _ => {}
        }
        if a == "--quit-after-shots" || a == "--hidden" {
            i += 1;
            continue;
        }
        let v = args.get(i + 1).cloned().ok_or(USAGE)?;
        match a {
            "--site" => o.site = v,
            "--release" => o.release = if v.ends_with('/') { v } else { format!("{}/", v) },
            "--trust-key" => {
                extra = Some(base64::engine::general_purpose::STANDARD.decode(&v).map_err(|e| format!("--trust-key: {}", e))?)
            }
            "--home" => o.home = Some(PathBuf::from(v)),
            "--client-java" => o.client_java = Some(PathBuf::from(v)),
            "--shots" => o.shots = Some(PathBuf::from(v)),
            _ => return Err(format!("unknown option {}", a)),
        }
        i += 2;
    }
    match host(&o.site) {
        Some((s, _)) if s == "https" || s == "http" => {
            if s == "http" && !loopback(&o.site) {
                return Err(format!("a site that is not on this machine is reached over https: {}", o.site));
            }
        }
        _ => return Err(format!("--site is an http(s) URL: {}", o.site)),
    }
    match host(&o.release) {
        Some((s, _)) if s == "https" || s == "http" && loopback(&o.release) => {}
        _ => return Err(format!("--release is an https URL, or http on this machine: {}", o.release)),
    }
    if let Some(k) = extra {
        if !loopback(&o.release) {
            return Err("--trust-key is taken only for a release on this machine".into());
        }
        if k.len() != 32 {
            return Err("--trust-key is a 32-byte Ed25519 public key in base64".into());
        }
        o.trusted.push(k);
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(a: &[&str]) -> Result<Options, String> {
        parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_options_are_checked_as_the_java_window_checked_them() {
        let o = p(&[]).unwrap();
        assert_eq!(o.site, SITE);
        assert_eq!(o.release, RELEASE);
        assert_eq!(p(&["--release", "http://127.0.0.1:9/r"]).unwrap().release, "http://127.0.0.1:9/r/");
        assert!(p(&["--site", "http://example.com"]).unwrap_err().contains("over https"));
        assert!(p(&["--site", "ftp://example.com"]).unwrap_err().contains("--site is an http(s) URL"));
        assert!(p(&["--release", "http://example.com/"]).unwrap_err().contains("--release is an https URL"));
        let key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        assert!(p(&["--trust-key", key]).unwrap_err().contains("only for a release on this machine"));
        let o = p(&["--release", "http://[::1]:8/", "--trust-key", key]).unwrap();
        assert_eq!(o.trusted.len(), fastrsc_cli::release::trusted_keys().len() + 1);
        assert!(p(&["--release", "http://localhost:8/", "--trust-key", "AAAA"]).unwrap_err().contains("32-byte"));
        assert_eq!(p(&["--home"]).unwrap_err(), USAGE);
        assert_eq!(p(&["--nope", "x"]).unwrap_err(), "unknown option --nope");
        assert!(p(&["--quit-after-shots", "--shots", "/tmp/s"]).unwrap().quit_after_shots);
        assert!(!p(&[]).unwrap().hidden);
        let o = p(&["--hidden", "--home", "/tmp/h"]).unwrap();
        assert!(o.hidden);
        assert_eq!(shown_args(&o.args), vec!["--home", "/tmp/h"]);
    }
}
