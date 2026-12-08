//! The signed release manifest (the launcher's `Release`, docs/launcher.md §6.2, §6.3): `release.json`, and
//! `release.json.sig` holding an Ed25519 signature of its exact bytes by a key the launcher trusts.

use crate::json::{self, Map};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const FILE: &str = "release.json";
pub const SIGNATURE: &str = "release.json.sig";
pub const SIGNATURE_HEAD: &str = "fastrsc-release 1";
pub const MAX_BYTES: u64 = 1 << 20;

/// The release key; its private half is the workstation's alone.
pub const TRUSTED: &[&str] = &["sdVf2pYy625FOBhJ6JymF6AX3WLhbxSWIKo5farqd2M="];

#[derive(Clone, Debug, PartialEq)]
pub struct Artifact {
    pub os: String,
    pub arch: String,
    pub tag: String,
    pub asset: String,
    pub sha256: String,
    pub size: i64,
}

impl Artifact {
    pub fn fits(&self, os: &str, arch: &str) -> bool {
        (self.os == "any" || self.os == os) && (self.arch == "any" || self.arch == arch)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Runtime {
    pub id: String,
    pub artifact: Artifact,
    pub java: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Launcher {
    pub version: String,
    /// A file of the launcher's own beside its packages and natives; none for a launcher that is only those.
    pub artifact: Option<Artifact>,
    pub runtime: Option<String>,
    /// The native `fastrsc-cli` builds of that version, one per system that has one.
    pub natives: Vec<Artifact>,
    /// The packages that update whole (docs/launcher.md §6.9), one per kind and system.
    pub packages: Vec<Package>,
}

/// A package of the launcher that updates whole: `macos-app`, a zip of `FastRSC.app`;
/// `windows-installer`; or `program`, the window alone (Linux, Windows).
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub kind: String,
    pub artifact: Artifact,
}

pub const MACOS_APP: &str = "macos-app";
pub const WINDOWS_INSTALLER: &str = "windows-installer";
pub const PROGRAM: &str = "program";

impl Launcher {
    /// The package of `kind` for `os` and `arch`.
    pub fn package_for(&self, kind: &str, os: &str, arch: &str) -> Option<&Package> {
        self.packages.iter().find(|p| p.kind == kind && p.artifact.fits(os, arch))
    }
}

/// A client: its id, name, version, the runtime it runs on (None for a native build), its jar or executable (`main`),
/// the realms it plays, and its artifacts. One with a `folder` runs in that folder of the realm's and keeps its user's
/// files there; `by_hand`, one the user runs from there; `examples`, the install's folder of its stock scripts' sources;
/// `scripts`, the folder of the user's own scripts; `accounts`, the form of its account files.
#[derive(Clone, Debug, PartialEq)]
pub struct Client {
    pub id: String,
    pub name: String,
    pub version: String,
    pub runtime: Option<String>,
    pub main: String,
    pub folder: Option<String>,
    pub accounts: Option<String>,
    pub realms: Vec<String>,
    pub artifacts: Vec<Artifact>,
    pub by_hand: bool,
    pub examples: Option<String>,
    pub scripts: Option<String>,
}

impl Client {
    /// Its artifact for `os` and `arch`, the first that fits.
    pub fn artifact(&self, os: &str, arch: &str) -> Option<&Artifact> {
        self.artifacts.iter().find(|a| a.fits(os, arch))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub format: i64,
    pub serial: i64,
    pub tag: String,
    pub launcher: Option<Launcher>,
    pub runtimes: Vec<Runtime>,
    pub clients: Vec<Client>,
}

impl Release {
    /// The runtime `id` for `os` and `arch`, the first that fits.
    pub fn runtime(&self, id: &str, os: &str, arch: &str) -> Option<&Runtime> {
        self.runtimes.iter().find(|r| r.id == id && r.artifact.fits(os, arch))
    }
}

/// The newest release this launcher has taken: its serial and its manifest's SHA-256.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub serial: i64,
    pub sha256: String,
}

impl Seen {
    pub fn none() -> Seen {
        Seen { serial: 0, sha256: String::new() }
    }

    fn unreadable(file: &Path) -> String {
        format!("The record of the newest release taken ({}) cannot be read, so no update is taken", file.display())
    }

    /// The record at `file`; none where there is none, refused where there is one that does not read.
    pub fn read(file: &Path) -> Result<Seen, String> {
        if !file.exists() {
            return Ok(Seen::none());
        }
        let b = std::fs::read(file)
            .map_err(|e| format!("{}: {}", Seen::unreadable(file), crate::files::message(&e, file)))?;
        if !b.is_ascii() {
            return Err(format!("{}: Input length = 1", Seen::unreadable(file)));
        }
        Seen::parse(&String::from_utf8_lossy(&b)).map_err(|m| match m {
            Some(m) => format!("{}: {}", Seen::unreadable(file), m),
            None => Seen::unreadable(file),
        })
    }

    /// The record's text read; Err(Some) with a number's refusal, Err(None) for a text of no record's shape.
    pub fn parse(text: &str) -> Result<Seen, Option<String>> {
        let lines = split_r(crate::jstr::strip(text));
        if lines.len() == 2 && lines[0].starts_with("serial ") && lines[1].starts_with("sha256 ") {
            let n = crate::jstr::strip(&lines[0][7..]);
            let serial = parse_long(n).ok_or_else(|| Some(format!("For input string: \"{}\"", n)))?;
            let sha = crate::jstr::strip(&lines[1][7..]);
            if serial >= 0 && is_sha(sha) {
                return Ok(Seen { serial, sha256: sha.to_string() });
            }
        }
        Err(None)
    }

    /// The record of `manifest`, release `r`.
    pub fn of(r: &Release, manifest: &[u8]) -> Seen {
        Seen { serial: r.serial, sha256: hex(&Sha256::digest(manifest)) }
    }

    /// This record written to `file` whole or not at all, unless the record there, read under a lock, is of a higher
    /// serial.
    pub fn write(&self, file: &Path) -> Result<(), String> {
        let dir = crate::files::absolute(file).parent().map(Path::to_path_buf).unwrap_or_default();
        let r = (|| -> Result<(), String> {
            std::fs::create_dir_all(&dir).map_err(|e| crate::files::message(&e, &dir))?;
            let lock_path =
                dir.join(format!("{}.lock", file.file_name().map(|f| f.to_string_lossy()).unwrap_or_default()));
            let lock = std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(&lock_path)
                .map_err(|e| crate::files::message(&e, &lock_path))?;
            lock.lock().map_err(|e| crate::files::message(&e, &lock_path))?;
            let r = self.write_locked(file, &dir);
            let _ = lock.unlock();
            r
        })();
        r
    }

    fn write_locked(&self, file: &Path, dir: &Path) -> Result<(), String> {
        if Seen::read(file)?.serial > self.serial {
            return Ok(());
        }
        use std::io::Write;
        let (tmp, mut f) = crate::files::temp_file(dir, ".seen", ".tmp").map_err(|e| crate::files::message(&e, dir))?;
        let r = (|| -> std::io::Result<()> {
            f.write_all(format!("serial {}\nsha256 {}\n", self.serial, self.sha256).as_bytes())?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&tmp, file)
        })();
        let _ = std::fs::remove_file(&tmp);
        r.map_err(|e| crate::files::message(&e, file))?;
        #[cfg(unix)]
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    }
}

/// `split("\\R")` after `strip`: Java's line breaks.
fn split_r(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if matches!(c, '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            if c == '\r' && it.peek() == Some(&'\n') {
                it.next();
            }
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    while out.len() > 1 && out.last().map(|l| l.is_empty()).unwrap_or(false) {
        out.pop();
    }
    out
}

/// `Long.parseLong`.
pub fn parse_long(s: &str) -> Option<i64> {
    if s.is_empty() || s == "+" || s == "-" {
        return None;
    }
    s.parse::<i64>().ok()
}

fn is_sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        s.push_str(&format!("{:02x}", x));
    }
    s
}

/// A tag or an asset's name: `[A-Za-z0-9][A-Za-z0-9_.+-]{0,127}`.
pub fn plain_name(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 128
        && b[0].is_ascii_alphanumeric()
        && b[1..].iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'+' | b'-'))
}

/// `[0-9]+(\.[0-9]+){0,3}`.
pub fn dotted(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() <= 4 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn name(value: String, what: &str) -> Result<String, String> {
    if !plain_name(&value) {
        return Err(format!("{} is not a plain name: {}", what, value));
    }
    Ok(value)
}

/// A path inside a folder: plain names joined by `/`.
pub fn relative(path: &str) -> Result<String, String> {
    for part in path.split('/') {
        if !plain_name(part) {
            return Err(format!("not a path inside the install's folder: {}", path));
        }
    }
    Ok(path.to_string())
}

/// The first 8 bytes of a raw public key's SHA-256, in hexadecimal.
pub fn key_id(raw: &[u8]) -> String {
    hex(&Sha256::digest(raw)[..8])
}

fn verify_signature(raw: &[u8], message: &[u8], sig: &[u8]) -> bool {
    let Ok(k) = <[u8; 32]>::try_from(raw) else { return false };
    let Ok(key) = ed25519_dalek::VerifyingKey::from_bytes(&k) else { return false };
    let Ok(s) = ed25519_dalek::Signature::from_slice(sig) else { return false };
    key.verify_strict(message, &s).is_ok()
}

/// `manifest` read once `signature` proves it signed by one of `trusted`; refused otherwise, for a serial under
/// `seen`'s, and for one equal to it but not that manifest.
pub fn verify(manifest: &[u8], signature: &str, trusted: &[Vec<u8>], seen: &Seen) -> Result<Release, String> {
    use base64::Engine;
    let lines = split_r(crate::jstr::strip(signature));
    if lines.len() != 3 || lines[0] != SIGNATURE_HEAD || !lines[1].starts_with("key ") {
        return Err("the release's signature is not one".into());
    }
    let key = crate::jstr::strip(&lines[1][4..]);
    let sig = base64::engine::general_purpose::STANDARD
        .decode(crate::jstr::strip(&lines[2]))
        .map_err(|_| "the release's signature is not one".to_string())?;
    if !trusted.iter().any(|k| key_id(k) == key && verify_signature(k, manifest, &sig)) {
        return Err("the release is not signed by a key this launcher trusts".into());
    }
    let r = json::object(&String::from_utf8_lossy(manifest))
        .and_then(|o| parse(&o))
        .map_err(|e| format!("the release is signed but unreadable: {}", e))?;
    if r.format != 1 {
        return Err(format!("the release is of format {}: this launcher reads 1; download it again", r.format));
    }
    if r.serial < seen.serial {
        return Err(format!("the release is older ({}) than one seen before ({})", r.serial, seen.serial));
    }
    if r.serial == seen.serial && !seen.sha256.is_empty() && hex(&Sha256::digest(manifest)) != seen.sha256 {
        return Err(format!("the release {} is not the one of that serial seen before", r.serial));
    }
    Ok(r)
}

pub fn parse(o: &Map) -> Result<Release, String> {
    let tag = o.string("tag")?;
    if !plain_name(&tag) {
        return Err(format!("the release's tag is not a plain name: {}", tag));
    }
    let mut runtimes = Vec::new();
    for r in o.maps("runtimes")? {
        runtimes.push(Runtime {
            id: name(r.string("id")?, "a runtime's id")?,
            artifact: artifact(r, &tag)?,
            java: relative(&r.string("java")?)?,
        });
    }
    let mut clients = Vec::new();
    for c in o.maps("clients")? {
        let mut artifacts = Vec::new();
        for a in c.maps("artifacts")? {
            artifacts.push(artifact(a, &tag)?);
        }
        let id = c.string("id")?;
        let version = c.string("version")?;
        if !client_id(&id) || !client_version(&version) {
            return Err(format!("a client's id or version is not a plain name: {} {}", id, version));
        }
        let runtime = c.string_or("runtime", None);
        let folder = c.string_or("folder", None);
        let name_ = c.string("name")?;
        let runtime = match runtime {
            Some(r) => Some(name(r, "a client's runtime")?),
            None => None,
        };
        let main = relative(&c.string("main")?)?;
        let realms = c.strings("realms")?;
        let folder = match folder {
            Some(f) => Some(name(f, "a client's folder")?),
            None => None,
        };
        let by_hand = folder.is_some() && c.is_true("byHand");
        let mut examples = None;
        let mut scripts = None;
        if folder.is_some() {
            if !matches!(c.get("examples"), None | Some(json::Value::Null)) {
                examples = Some(relative(&c.string("examples")?)?);
            }
            if !matches!(c.get("scripts"), None | Some(json::Value::Null)) {
                scripts = Some(relative(&c.string("scripts")?)?);
            }
        }
        let accounts = if folder.is_some() { c.string_or("accounts", None) } else { None };
        clients.push(Client {
            id,
            name: name_,
            version,
            runtime,
            main,
            folder,
            accounts,
            realms,
            artifacts,
            by_hand,
            examples,
            scripts,
        });
    }
    let mut launcher = None;
    if !matches!(o.get("launcher"), None | Some(json::Value::Null)) {
        let l = o.map("launcher")?;
        let version = l.string("version")?;
        if !dotted(&version) {
            return Err(format!("the launcher's version is not a dotted number: {}", version));
        }
        let runtime = l.string_or("runtime", None);
        let mut natives: Vec<Artifact> = Vec::new();
        for n in l.maps("natives")? {
            let a = artifact(n, &tag)?;
            if a.os == "any" || a.arch == "any" || natives.iter().any(|b| b.fits(&a.os, &a.arch)) {
                return Err(format!("a native launcher is one per system: {}", a.asset));
            }
            natives.push(a);
        }
        let mut packages: Vec<Package> = Vec::new();
        for n in l.maps("packages")? {
            let p = Package { kind: name(n.string("kind")?, "a package's kind")?, artifact: artifact(n, &tag)? };
            if p.artifact.os == "any"
                || p.artifact.arch == "any"
                || packages.iter().any(|q| q.kind == p.kind && q.artifact.fits(&p.artifact.os, &p.artifact.arch))
            {
                return Err(format!("a package is one per kind and system: {}", p.artifact.asset));
            }
            packages.push(p);
        }
        let artifact = if matches!(l.get("asset"), None | Some(json::Value::Null)) { None } else { Some(artifact(l, &tag)?) };
        let runtime = match runtime {
            Some(r) => Some(name(r, "the launcher's runtime")?),
            None => None,
        };
        launcher = Some(Launcher { version, artifact, runtime, natives, packages });
    }
    Ok(Release { format: o.number("format")?, serial: o.number("serial")?, tag, launcher, runtimes, clients })
}

fn client_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 32
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b[1..].iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

fn client_version(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b[0].is_ascii_alphanumeric()
        && b[1..].iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'+' | b'-'))
}

fn artifact(a: &Map, tag: &str) -> Result<Artifact, String> {
    let asset = a.string("asset")?;
    let sha = a.string("sha256")?;
    if !is_sha(&sha) {
        return Err(format!("an artifact's sha256 is not one: {}", sha));
    }
    if !plain_name(&asset) {
        return Err(format!("an artifact's asset is not a file name: {}", asset));
    }
    Ok(Artifact {
        os: a.string_or("os", Some("any")).expect("default"),
        arch: a.string_or("arch", Some("any")).expect("default"),
        tag: tag.to_string(),
        asset,
        sha256: sha,
        size: a.number("size")?,
    })
}

/// Whether dotted version `a` is newer than `b`; a version that is not one is never newer.
pub fn newer(a: Option<&str>, b: Option<&str>) -> bool {
    let x = a.and_then(parts);
    let y = b.and_then(parts);
    let Some(x) = x else { return false };
    let Some(y) = y else { return true };
    for i in 0..std::cmp::max(x.len(), y.len()) {
        let p = x.get(i).copied().unwrap_or(0);
        let q = y.get(i).copied().unwrap_or(0);
        if p != q {
            return p > q;
        }
    }
    false
}

fn parts(v: &str) -> Option<Vec<i64>> {
    if !dotted(v) {
        return None;
    }
    let mut out = Vec::new();
    for p in v.split('.') {
        // Integer.parseInt: a part past an int throws, which no release's version has.
        out.push(p.parse::<i32>().ok()? as i64);
    }
    Some(out)
}

/// Whether `v` is a release's version: dotted numbers.
pub fn is_release(v: &str) -> bool {
    parts(v).is_some()
}

pub fn trusted_keys() -> Vec<Vec<u8>> {
    use base64::Engine;
    TRUSTED.iter().map(|k| base64::engine::general_purpose::STANDARD.decode(k).expect("a trusted key")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = "0000000000000000000000000000000000000000000000000000000000000001";

    fn manifest(packages: &str) -> String {
        format!(
            "{{\"format\":1,\"serial\":1,\"tag\":\"v1.2.3\",\"launcher\":{{\"version\":\"1.2.3\",\"asset\":\"fastrsc-launcher.jar\",\
             \"sha256\":\"{S}\",\"size\":1,\"runtime\":null,\"packages\":[{packages}]}},\"runtimes\":[],\"clients\":[]}}"
        )
    }

    fn package(kind: &str, os: &str, arch: &str, asset: &str) -> String {
        format!(
            "{{\"kind\":\"{kind}\",\"os\":\"{os}\",\"arch\":\"{arch}\",\"asset\":\"{asset}\",\"sha256\":\"{S}\",\"size\":3}}"
        )
    }

    #[test]
    fn the_packages_that_update_whole_are_one_per_kind_and_system() {
        let arm = package(MACOS_APP, "macos", "arm64", "fastrsc-launcher-macos-arm64.zip");
        let x64 = package(MACOS_APP, "macos", "x64", "fastrsc-launcher-macos-x64.zip");
        let win = package(WINDOWS_INSTALLER, "windows", "x64", "fastrsc-launcher-windows-x64.exe");
        let program = package(PROGRAM, "windows", "x64", "fastrsc-launcher-windows-x64.zip");
        let r = parse(&json::object(&manifest(&[arm.clone(), x64, win, program].join(","))).unwrap()).unwrap();
        let l = r.launcher.unwrap();
        assert_eq!(l.packages.len(), 4);
        assert_eq!(
            l.package_for(PROGRAM, "windows", "x64").unwrap().artifact.asset,
            "fastrsc-launcher-windows-x64.zip",
            "the window alone beside the installer of the same system"
        );
        assert_eq!(l.package_for(MACOS_APP, "macos", "x64").unwrap().artifact.asset, "fastrsc-launcher-macos-x64.zip");
        assert_eq!(l.package_for(WINDOWS_INSTALLER, "windows", "x64").unwrap().artifact.tag, "v1.2.3");
        assert!(l.package_for(WINDOWS_INSTALLER, "windows", "arm64").is_none());
        assert!(
            parse(&json::object(&manifest(&[arm.clone(), arm.clone()].join(","))).unwrap()).is_err(),
            "two of a kind"
        );
        assert!(
            parse(&json::object(&manifest(&package(MACOS_APP, "any", "x64", "a.zip"))).unwrap()).is_err(),
            "any system"
        );
        let none = manifest("").replace(",\"packages\":[]", "");
        assert!(parse(&json::object(&none).unwrap()).unwrap().launcher.unwrap().packages.is_empty());
    }

    #[test]
    fn a_clients_artifacts_realms_and_folder_parts_are_read_and_looked_up_by_system() {
        let m = format!(
            "{{\"format\":1,\"serial\":1,\"tag\":\"v1\",\"runtimes\":[\
             {{\"id\":\"jdk-27\",\"os\":\"linux\",\"arch\":\"x64\",\"asset\":\"rt-linux.zip\",\"sha256\":\"{S}\",\"size\":5,\"java\":\"bin/java\"}},\
             {{\"id\":\"jdk-27\",\"os\":\"windows\",\"arch\":\"x64\",\"asset\":\"rt-windows.zip\",\"sha256\":\"{S}\",\"size\":5,\"java\":\"bin/javaw.exe\"}}],\
             \"clients\":[\
             {{\"id\":\"plutonium\",\"name\":\"Plutonium\",\"version\":\"v1\",\"main\":\"plutonium\",\"realms\":[\"kimchi\",\"radium\"],\
             \"folder\":\"Plutonium\",\"byHand\":true,\"examples\":\"scripts\",\"scripts\":\"scripts\",\"accounts\":\"plutonium\",\"artifacts\":[\
             {{\"os\":\"linux\",\"arch\":\"x64\",\"asset\":\"p-linux.zip\",\"sha256\":\"{S}\",\"size\":9}},\
             {{\"os\":\"macos\",\"asset\":\"p-macos.zip\",\"sha256\":\"{S}\",\"size\":9}}]}},\
             {{\"id\":\"java\",\"name\":\"Java client\",\"version\":\"v1\",\"runtime\":\"jdk-27\",\"main\":\"c.jar\",\
             \"byHand\":true,\"examples\":\"x\",\"artifacts\":[{{\"asset\":\"c.zip\",\"sha256\":\"{S}\",\"size\":9}}]}}]}}"
        );
        let r = parse(&json::object(&m).unwrap()).unwrap();
        let p = &r.clients[0];
        assert_eq!(p.realms, vec!["kimchi".to_string(), "radium".to_string()]);
        assert!(p.by_hand);
        assert_eq!((p.examples.as_deref(), p.scripts.as_deref()), (Some("scripts"), Some("scripts")));
        assert_eq!(p.artifact("linux", "x64").unwrap().asset, "p-linux.zip");
        assert_eq!(p.artifact("macos", "arm64").unwrap().asset, "p-macos.zip", "any arch");
        assert!(p.artifact("windows", "x64").is_none());
        let j = &r.clients[1];
        assert!(!j.by_hand && j.examples.is_none() && j.realms.is_empty(), "no folder: no folder's parts");
        assert_eq!(j.artifact("windows", "arm64").unwrap().tag, "v1");
        assert_eq!(r.runtime("jdk-27", "windows", "x64").unwrap().java, "bin/javaw.exe");
        assert!(r.runtime("jdk-27", "macos", "x64").is_none());
        assert!(r.runtime("jdk-28", "linux", "x64").is_none());
    }
}
