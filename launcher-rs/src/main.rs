//! `fastrsc-cli`: the headless launcher (docs/launcher-tunnel.md §10, docs/launcher.md §6.8, §11.1).
//!
//! ```text
//! fastrsc-cli [<command>] [--site <url>] [--release <url>] [--trust-key <base64 Ed25519 public key>] [--home <dir>]
//!     [--client-java <java>] [--bind <address>]
//! ```

use fastrsc_cli::headless::{self, Headless};
use fastrsc_cli::places::Places;
use fastrsc_cli::site::SiteApi;
use fastrsc_cli::token::{self, MachineToken};
use fastrsc_cli::{label, release, signals, updater};
use std::net::IpAddr;
use std::sync::Arc;

const SITE: &str = "https://fastrsc.spud.best";
const RELEASE: &str = "https://github.com/FastRSC/FastRSC/releases/latest/download/";
const VALUED: [&str; 6] = ["--site", "--release", "--trust-key", "--home", "--client-java", "--bind"];
const BIND_ENV: &str = "FASTRSC_BIND";
const NO_UPDATE_ENV: &str = "FASTRSC_NO_UPDATE";

struct Options {
    site: String,
    release: String,
    trusted: Vec<Vec<u8>>,
    home: Option<std::path::PathBuf>,
    bind: IpAddr,
    update: bool,
}

/// A URL as `URI.create` takes it, its scheme and host.
fn scheme_host(u: &str) -> (Option<String>, Option<String>) {
    match fastrsc_cli::http::Url::parse(u) {
        Ok(p) => (Some(p.scheme), Some(p.host.to_ascii_lowercase())),
        Err(_) => (u.split_once(':').map(|(s, _)| s.to_ascii_lowercase()), None),
    }
}

fn loopback(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1")
}

fn options(args: &[String]) -> Result<Options, String> {
    use base64::Engine;
    let mut site = SITE.to_string();
    let mut rel = RELEASE.to_string();
    let mut trusted = release::trusted_keys();
    let mut extra: Option<Vec<u8>> = None;
    let mut home = None;
    let mut bind = std::env::var(BIND_ENV).unwrap_or_default();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if i + 1 >= args.len() {
            return Err("usage: [<command>] [--site <url>] [--release <url>] [--trust-key <key>] [--home <dir>] [--client-java <java>] [--bind <address>]".into());
        }
        i += 1;
        let v = args[i].clone();
        match a.as_str() {
            "--site" => site = v,
            "--release" => rel = if v.ends_with('/') { v } else { format!("{}/", v) },
            "--trust-key" => {
                extra = Some(
                    base64::engine::general_purpose::STANDARD
                        .decode(&v)
                        .map_err(|e| format!("Illegal base64 character: {}", e))?,
                )
            }
            "--home" => home = Some(std::path::PathBuf::from(v)),
            "--client-java" => {}
            "--bind" => bind = v,
            _ => return Err(format!("unknown option {}", a)),
        }
        i += 1;
    }
    let (scheme, host) = scheme_host(&site);
    if !matches!(scheme.as_deref(), Some("https") | Some("http")) || host.is_none() {
        return Err(format!("--site is an http(s) URL: {}", site));
    }
    if scheme.as_deref() == Some("http") && !loopback(host.as_deref().unwrap_or("")) {
        return Err(format!("a site that is not on this machine is reached over https: {}", site));
    }
    let (rs, rh) = scheme_host(&rel);
    if !matches!(rs.as_deref(), Some("https") | Some("http"))
        || rh.is_none()
        || rs.as_deref() == Some("http") && !loopback(rh.as_deref().unwrap_or(""))
    {
        return Err(format!("--release is an https URL, or http on this machine: {}", rel));
    }
    if let Some(k) = extra {
        if !loopback(rh.as_deref().unwrap_or("")) {
            return Err("--trust-key is taken only for a release on this machine".into());
        }
        if k.len() != 32 {
            return Err("--trust-key is a 32-byte Ed25519 public key in base64".into());
        }
        trusted.push(k);
    }
    let b = fastrsc_cli::jstr::strip(&bind).to_string();
    let address = if fastrsc_cli::jstr::is_blank(&bind) {
        IpAddr::from([127, 0, 0, 1])
    } else {
        b.trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<IpAddr>()
            .map_err(|_| format!("--bind is an IP address (127.0.0.1, 0.0.0.0, ::): {}", bind))?
    };
    Ok(Options {
        site,
        release: rel,
        trusted,
        home,
        bind: address,
        update: std::env::var(NO_UPDATE_ENV).unwrap_or_default().is_empty(),
    })
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Before the machine token is read, which makes one where there is none.
    if args == ["--version"] || args == ["version"] {
        fastrsc_cli::say(&fastrsc_cli::version_line());
        return;
    }
    // No command, or options alone, is `tunnel`.
    if args.first().is_none_or(|a| a.starts_with("--")) {
        args.insert(0, "tunnel".into());
    }
    if !headless::COMMANDS.contains(&args[0].as_str()) {
        fastrsc_cli::warn(headless::USAGE);
        std::process::exit(2);
    }
    let command = args[0].clone();
    let mut words = Vec::new();
    let mut opts = Vec::new();
    let mut i = 1;
    while i < args.len() {
        if VALUED.contains(&args[i].as_str()) {
            opts.push(args[i].clone());
            if i + 1 < args.len() {
                i += 1;
                opts.push(args[i].clone());
            }
        } else {
            words.push(args[i].clone());
        }
        i += 1;
    }
    let o = match options(&opts) {
        Ok(o) => o,
        Err(m) => {
            fastrsc_cli::warn(&m);
            std::process::exit(2);
        }
    };
    let places = Places::current(o.home.as_deref());
    let token = match MachineToken::load(&token::file(std::env::var(token::ENV).ok(), &places.folders)) {
        Ok(t) => Arc::new(t),
        Err(m) => {
            fastrsc_cli::warn(&format!("The machine token cannot be read or written: {}", m));
            std::process::exit(1);
        }
    };
    if !o.update && command == "tunnel" && !words.iter().any(|w| w == "--no-update") {
        words.push("--no-update".into());
    }
    // The window's child (`tunnel --control`) carries the window's label, and ends with it.
    let control = command == "tunnel" && words.iter().any(|w| w == "--control");
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    let status = rt.block_on(async {
        signals::install();
        if let Ok(p) = updater::own_program() {
            updater::delete_old(&p);
        }
        if control {
            updater::watch_parent();
        } else {
            updater::end_with_parent();
        }
        let h = Headless {
            api: Arc::new(SiteApi::new(&o.site, &o.release, Some(label::current(!control)))),
            places,
            trusted: o.trusted,
            token,
            label: label::current(!control),
            version: fastrsc_cli::VERSION.to_string(),
            bind: o.bind,
            args: args.clone(),
        };
        h.run(&command, &words).await
    });
    rt.shutdown_timeout(std::time::Duration::from_millis(100));
    std::process::exit(status);
}
