//! `fastrsc-release`: making and signing a release (docs/launcher.md §6.4), on the workstation that holds the private
//! key; the Java launcher's `ReleaseTool`, natively: the same commands, output, files and exit codes, and beyond it a
//! release's launcher of no file of its own (no jar). In no release (tools/launcher/cli-build builds `fastrsc-cli`
//! alone).
//!
//! ```text
//! fastrsc-release keygen <private key file>
//! fastrsc-release public <private key file>
//! fastrsc-release spec <release-assets.txt> <dir> <tag> [--catalog <release-catalog.json>]
//! fastrsc-release publish <private key file> <spec.json> <dir> (--serial <n> | --previous <release.json>)
//! fastrsc-release sign <private key file> <release.json>
//! ```
//!
//! `keygen` writes a new Ed25519 key (PKCS#8, owner-only) and prints its public half. `spec` prints the spec of release
//! `tag` whose assets are in `dir`, from the release catalog: `--catalog`, else the tree's
//! (`tools/launcher/release-catalog.json` of the checkout this was built from). `publish`
//! writes `release.json` and its signature into `dir` from a spec, its files copied in beside them; `sign` signs a
//! manifest made elsewhere. A refusal prints the line the JVM prints for ReleaseTool's exception and exits 1; a command
//! line that is none prints the usage and exits 2. Nothing prints the private key.

mod jar;

use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use fastrsc_cli::json::{self, Map, Value};
use fastrsc_cli::release::{self, plain_name};
use fastrsc_cli::{files, jstr, say, warn};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const CATALOG: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/launcher/release-catalog.json");

/// The DER of an Ed25519 private key (RFC 8410, PKCS#8 v1) before its 32-byte seed: what the JDK writes.
const PKCS8_HEAD: [u8; 16] =
    [0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20];

/// An exception as ReleaseTool throws it: its class and message.
pub struct Thrown {
    class: &'static str,
    message: String,
}

type R<T> = Result<T, Thrown>;

pub fn thrown(class: &'static str, message: impl Into<String>) -> Thrown {
    Thrown { class, message: message.into() }
}

fn argument(message: impl Into<String>) -> Thrown {
    thrown("java.lang.IllegalArgumentException", message)
}

/// An I/O failure on `p` as `java.nio.file` reports it.
pub fn io(e: &io::Error, p: &str) -> Thrown {
    match e.kind() {
        io::ErrorKind::NotFound => thrown("java.nio.file.NoSuchFileException", p),
        io::ErrorKind::AlreadyExists => thrown("java.nio.file.FileAlreadyExistsException", p),
        io::ErrorKind::PermissionDenied => thrown("java.nio.file.AccessDeniedException", p),
        io::ErrorKind::InvalidData => thrown("java.nio.charset.MalformedInputException", "Input length = 1"),
        _ => {
            let m = e.to_string();
            let m = m.split(" (os error").next().unwrap_or(&m).to_string();
            thrown("java.nio.file.FileSystemException", format!("{}: {}", p, m))
        }
    }
}

/// `Path.of(s).toString()`: no doubled or trailing separator.
fn java_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '/' && out.ends_with('/') {
            continue;
        }
        out.push(c);
    }
    if out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

/// `Path.of(dir).resolve(name).toString()`.
fn resolve(dir: &str, name: &str) -> String {
    Path::new(dir).join(name).display().to_string()
}

/// `Path.of(file).resolveSibling(name).toString()`.
fn sibling(file: &str, name: &str) -> String {
    Path::new(file).parent().unwrap_or(Path::new("")).join(name).display().to_string()
}

fn usage() -> i32 {
    warn(
        "usage: fastrsc-release keygen <key> | public <key> | spec <release-assets.txt> <dir> <tag> [--catalog <release-catalog.json>]\
         \x20| publish <key> <spec.json> <dir> (--serial <n> | --previous <release.json>) | sign <key> <release.json>",
    );
    2
}

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match a.as_slice() {
        ["keygen", key] => keygen(&java_path(key)).map(|p| say(&b64(&p))).map(|_| 0),
        ["public", key] => read_key(&java_path(key)).map(|k| say(&b64(k.verifying_key().as_bytes()))).map(|_| 0),
        ["sign", key, manifest] => {
            let m = java_path(manifest);
            sign(&java_path(key), &m).map(|serial| {
                say(&format!("release {} signed: {}", serial, sibling(&m, release::SIGNATURE)));
                0
            })
        }
        ["spec", assets, dir, tag] => spec(&java_path(assets), &java_path(dir), tag, CATALOG),
        ["spec", assets, dir, tag, "--catalog", catalog] => spec(&java_path(assets), &java_path(dir), tag, catalog),
        ["publish", key, spec, dir, option @ ("--serial" | "--previous"), value] => {
            let serial = if *option == "--serial" {
                release::parse_long(value).ok_or_else(|| {
                    thrown("java.lang.NumberFormatException", format!("For input string: \"{}\"", value))
                })
            } else {
                after(&java_path(value))
            };
            let dir = java_path(dir);
            serial.and_then(|serial| {
                publish(&java_path(key), &java_path(spec), &dir, serial)?;
                say(&format!("release {} written to {}", serial, resolve(&dir, release::FILE)));
                Ok(0)
            })
        }
        _ => Ok(usage()),
    };
    std::process::exit(match r {
        Ok(code) => code,
        Err(t) => {
            warn(&format!("Exception in thread \"main\" {}: {}", t.class, t.message));
            1
        }
    });
}

fn spec(assets: &str, dir: &str, tag: &str, catalog: &str) -> R<i32> {
    let text = std::fs::read(catalog).map_err(|e| io(&e, catalog))?;
    let catalog = json::object(&String::from_utf8_lossy(&text)).map_err(argument)?;
    say(&json::write(&Value::Map(spec_of(assets, dir, tag, &catalog)?)));
    Ok(0)
}

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

// ---- keys ----

/// A new key at `file`, which must not exist; its raw public key.
fn keygen(file: &str) -> R<[u8; 32]> {
    let mut seed = [0u8; 32];
    files::random_bytes(&mut seed);
    let key = SigningKey::from_bytes(&seed);
    if let Some(parent) = files::absolute(Path::new(file)).parent() {
        std::fs::create_dir_all(parent).map_err(|e| io(&e, &parent.display().to_string()))?;
    }
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(file).map_err(|e| io(&e, file))?;
    fastrsc_cli::platform::owner_only(Path::new(file), false).map_err(|e| io(&e, file))?;
    let mut der = PKCS8_HEAD.to_vec();
    der.extend_from_slice(&seed);
    f.write_all(&der).map_err(|e| io(&e, file))?;
    Ok(key.verifying_key().to_bytes())
}

/// The key in `file`, as keygen writes it (the JDK's encoding of an Ed25519 private key); any other refused.
fn read_key(file: &str) -> R<SigningKey> {
    let der = std::fs::read(file).map_err(|e| io(&e, file))?;
    if der.len() != 48 || der[..16] != PKCS8_HEAD {
        return Err(thrown(
            "java.security.spec.InvalidKeySpecException",
            "java.security.InvalidKeyException: Unable to decode key",
        ));
    }
    let seed: [u8; 32] = der[16..].try_into().expect("32 bytes");
    Ok(SigningKey::from_bytes(&seed))
}

/// The signature file's text for `message` signed by `key`.
fn signature_file(key: &SigningKey, message: &[u8]) -> String {
    let sig = key.sign(message).to_bytes();
    format!("{}\nkey {}\n{}\n", release::SIGNATURE_HEAD, release::key_id(key.verifying_key().as_bytes()), b64(&sig))
}

/// The manifest `manifest`, its exact bytes, signed into `release.json.sig` beside it once it reads as a release; its
/// serial.
fn sign(key: &str, manifest: &str) -> R<i64> {
    let bytes = std::fs::read(manifest).map_err(|e| io(&e, manifest))?;
    if bytes.len() as u64 > release::MAX_BYTES {
        return Err(argument(format!("{} is larger than the launcher reads", manifest)));
    }
    let r = json::object(&String::from_utf8_lossy(&bytes)).and_then(|o| release::parse(&o)).map_err(argument)?;
    let text = signature_file(&read_key(key)?, &bytes);
    let dir = files::absolute(Path::new(manifest)).parent().map(Path::to_path_buf).unwrap_or_default();
    let target = sibling(manifest, release::SIGNATURE);
    let tmp = temp(&dir, ".release")?;
    write(&tmp, text.as_bytes())?;
    rename(&tmp, Path::new(&target), &target)?;
    Ok(r.serial)
}

fn temp(dir: &Path, prefix: &str) -> R<PathBuf> {
    files::temp_file(dir, prefix, ".tmp").map(|(p, _)| p).map_err(|e| io(&e, &dir.display().to_string()))
}

fn write(p: &Path, bytes: &[u8]) -> R<()> {
    std::fs::write(p, bytes).map_err(|e| io(&e, &p.display().to_string()))
}

fn rename(from: &Path, to: &Path, shown: &str) -> R<()> {
    std::fs::rename(from, to).map_err(|e| io(&e, &format!("{} -> {}", from.display(), shown)))
}

// ---- spec ----

/// The spec of release `tag` whose files are in `dir`, by their asset names: the catalog's launcher, runtimes and
/// clients, each file's system from `assets` (a name, its os and its arch a line, `#` comments), the launcher's version
/// from its jar's manifest, each client's the tag. A catalog's launcher of no `asset` (the native one, no jar) is a
/// launcher of no file, its version the tag's without its `v`, its runtime only where the catalog names one.
fn spec_of(assets: &str, dir: &str, tag: &str, catalog: &Map) -> R<Map> {
    if !plain_name(tag) {
        return Err(argument(format!("a tag is a plain name: {}", tag)));
    }
    let mut listed: HashMap<String, (String, String)> = HashMap::new();
    for line in files::read_lines(Path::new(assets)).map_err(|e| io(&e, assets))? {
        let f: Vec<&str> =
            jstr::strip(&line).split([' ', '\t', '\n', '\u{0B}', '\u{0C}', '\r']).filter(|t| !t.is_empty()).collect();
        if !jstr::is_blank(&line) && !line.starts_with('#') && f.len() >= 3 {
            listed.insert(f[0].to_string(), (f[1].to_string(), f[2].to_string()));
        }
    }
    let file = |name: &str| -> R<Map> {
        let Some((os, arch)) = listed.get(name) else {
            return Err(argument(format!("{} is not in the asset list", name)));
        };
        if !Path::new(dir).join(name).is_file() {
            return Err(argument(format!("{} is not in {}", name, dir)));
        }
        Ok(Map::new().with("os", os.as_str()).with("arch", arch.as_str()).with("file", name))
    };
    let mut out = Map::new().with("tag", tag);
    let l = catalog.map("launcher").map_err(argument)?;
    let mut launcher;
    if present(l, "asset") {
        let asset = l.string("asset").map_err(argument)?;
        launcher = file(&asset)?;
        let version = jar::implementation_version(&Path::new(dir).join(&asset), &resolve(dir, &asset))?
            .ok_or_else(|| argument(format!("{} names no Implementation-Version", asset)))?;
        launcher.put("version", version.into());
        launcher.put("runtime", raw(l, "runtime"));
    } else {
        launcher = Map::new().with("version", tag.strip_prefix('v').unwrap_or(tag));
        if present(l, "runtime") {
            launcher.put("runtime", raw(l, "runtime"));
        }
    }
    let mut natives = Vec::new();
    for asset in l.strings("natives").map_err(argument)? {
        natives.push(Value::Map(file(&asset)?));
    }
    launcher.put("natives", natives.into());
    let mut packages = Vec::new();
    for p in l.maps("packages").map_err(argument)? {
        let mut o = file(&p.string("asset").map_err(argument)?)?;
        o.put("kind", p.string("kind").map_err(argument)?.into());
        packages.push(Value::Map(o));
    }
    launcher.put("packages", packages.into());
    out.put("launcher", launcher.into());
    let mut runtimes = Vec::new();
    for r in catalog.maps("runtimes").map_err(argument)? {
        let mut o = file(&r.string("asset").map_err(argument)?)?;
        o.put("id", r.string("id").map_err(argument)?.into());
        o.put("java", r.string("java").map_err(argument)?.into());
        runtimes.push(Value::Map(o));
    }
    out.put("runtimes", runtimes.into());
    let mut clients = Vec::new();
    for c in catalog.maps("clients").map_err(argument)? {
        let mut o = Map::new()
            .with("id", c.string("id").map_err(argument)?)
            .with("name", c.string("name").map_err(argument)?)
            .with("version", tag);
        o.put("runtime", raw(c, "runtime"));
        o.put("main", c.string("main").map_err(argument)?.into());
        o.put("realms", strings(c, "realms")?);
        optional(c, &mut o)?;
        let mut artifacts = Vec::new();
        for asset in c.strings("assets").map_err(argument)? {
            artifacts.push(Value::Map(file(&asset)?));
        }
        o.put("artifacts", artifacts.into());
        clients.push(Value::Map(o));
    }
    out.put("clients", clients.into());
    Ok(out)
}

/// `m.get(k)`, a missing value null.
fn raw(m: &Map, k: &str) -> Value {
    m.get(k).cloned().unwrap_or(Value::Null)
}

fn strings(m: &Map, k: &str) -> R<Value> {
    Ok(Value::List(m.strings(k).map_err(argument)?.into_iter().map(Value::Str).collect()))
}

fn present(m: &Map, k: &str) -> bool {
    !matches!(m.get(k), None | Some(Value::Null))
}

/// A client's optional fields, copied from `c` to `o`: `folder`, `byHand` when true, `examples`, `scripts` and
/// `accounts`.
fn optional(c: &Map, o: &mut Map) -> R<()> {
    if present(c, "folder") {
        o.put("folder", c.string("folder").map_err(argument)?.into());
    }
    if c.is_true("byHand") {
        o.put("byHand", true.into());
    }
    for k in ["examples", "scripts", "accounts"] {
        if present(c, k) {
            o.put(k, c.string(k).map_err(argument)?.into());
        }
    }
    Ok(())
}

// ---- publish ----

/// The serial after the release `previous`'s manifest, which must read as one.
fn after(previous: &str) -> R<i64> {
    let text = files::read_string(Path::new(previous)).map_err(|e| io(&e, previous))?;
    let r = json::object(&text).and_then(|o| release::parse(&o)).map_err(argument)?;
    Ok(r.serial.wrapping_add(1))
}

/// `spec` published into `downloads` as release `serial` (1 or more), signed with `key`. A spec's launcher of no `file`
/// is a manifest's launcher of none: its version, its runtime only where the spec names one, its natives and packages.
fn publish(key: &str, spec: &str, downloads: &str, serial: i64) -> R<()> {
    if serial < 1 {
        return Err(argument(format!("a release's serial is 1 or more: {}", serial)));
    }
    let s = json::object(&files::read_string(Path::new(spec)).map_err(|e| io(&e, spec))?).map_err(argument)?;
    let base = files::absolute(Path::new(spec)).parent().map(Path::to_path_buf).unwrap_or_default();
    let objects = Path::new(downloads);
    std::fs::create_dir_all(objects).map_err(|e| io(&e, downloads))?;
    let mut names: HashMap<String, String> = HashMap::new();
    let mut m = Map::new().with("format", 1i64).with("serial", serial).with("tag", s.string("tag").map_err(argument)?);
    if present(&s, "launcher") {
        let l = s.map("launcher").map_err(argument)?;
        let mut out = Map::new().with("version", l.string("version").map_err(argument)?);
        if present(l, "file") {
            append(&mut out, object(l, &base, objects, &mut names)?);
            out.put("runtime", raw(l, "runtime"));
        } else if present(l, "runtime") {
            out.put("runtime", raw(l, "runtime"));
        }
        let mut natives = Vec::new();
        for n in l.maps("natives").map_err(argument)? {
            natives.push(Value::Map(object(n, &base, objects, &mut names)?));
        }
        if !natives.is_empty() {
            out.put("natives", natives.into());
        }
        let mut packages = Vec::new();
        for p in l.maps("packages").map_err(argument)? {
            let mut o = Map::new().with("kind", p.string("kind").map_err(argument)?);
            append(&mut o, object(p, &base, objects, &mut names)?);
            packages.push(Value::Map(o));
        }
        if !packages.is_empty() {
            out.put("packages", packages.into());
        }
        m.put("launcher", out.into());
    }
    let mut runtimes = Vec::new();
    for r in s.maps("runtimes").map_err(argument)? {
        let mut out = Map::new().with("id", r.string("id").map_err(argument)?);
        append(&mut out, object(r, &base, objects, &mut names)?);
        out.put("java", r.string("java").map_err(argument)?.into());
        runtimes.push(Value::Map(out));
    }
    m.put("runtimes", runtimes.into());
    let mut clients = Vec::new();
    for c in s.maps("clients").map_err(argument)? {
        let mut out = Map::new();
        for k in ["id", "name", "version"] {
            out.put(k, c.string(k).map_err(argument)?.into());
        }
        out.put("runtime", raw(c, "runtime"));
        out.put("main", c.string("main").map_err(argument)?.into());
        out.put("realms", strings(c, "realms")?);
        optional(c, &mut out)?;
        let mut artifacts = Vec::new();
        for a in c.maps("artifacts").map_err(argument)? {
            artifacts.push(Value::Map(object(a, &base, objects, &mut names)?));
        }
        out.put("artifacts", artifacts.into());
        clients.push(Value::Map(out));
    }
    m.put("clients", clients.into());
    let manifest = format!("{}\n", json::write(&Value::Map(m)));
    json::object(&manifest).and_then(|o| release::parse(&o)).map_err(argument)?;
    let text = signature_file(&read_key(key)?, manifest.as_bytes());
    let tmp_manifest = temp(objects, ".release")?;
    let tmp_sig = temp(objects, ".release")?;
    write(&tmp_manifest, manifest.as_bytes())?;
    write(&tmp_sig, text.as_bytes())?;
    let live = resolve(downloads, release::FILE);
    rename(&tmp_manifest, Path::new(&live), &live)?;
    let sig = resolve(downloads, release::SIGNATURE);
    rename(&tmp_sig, Path::new(&sig), &sig)
}

fn append(to: &mut Map, from: Map) {
    for (k, v) in from.0 {
        to.put(&k, v);
    }
}

/// An artifact of the spec copied into `dir` under its own name, which no other file of the release may hold (`names`:
/// each name taken so far, by its SHA-256): its os, arch, asset, sha256 and size, and the spec's `provenance` of it, an
/// object, as it is (tools/release gives walker.zip's, the one file no workflow builds).
fn object(a: &Map, base: &Path, dir: &Path, names: &mut HashMap<String, String>) -> R<Map> {
    let file = base.join(a.string("file").map_err(argument)?);
    let shown = file.display().to_string();
    let bytes = std::fs::read(&file).map_err(|e| io(&e, &shown))?;
    let sha = release::hex(&Sha256::digest(&bytes));
    let name = file.components().next_back().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
    if names.get(&name).is_some_and(|taken| *taken != sha) {
        return Err(argument(format!("{}: two files of the release have that name", name)));
    }
    names.insert(name.clone(), sha.clone());
    let to = dir.join(&name);
    if !to.exists() || !same_file(&file, &to) {
        let tmp = temp(dir, ".object")?;
        write(&tmp, &bytes)?;
        rename(&tmp, &to, &to.display().to_string())?;
    }
    let mut o = Map::new()
        .with("os", a.string_or("os", Some("any")).expect("a default"))
        .with("arch", a.string_or("arch", Some("any")).expect("a default"))
        .with("asset", name)
        .with("sha256", sha)
        .with("size", bytes.len() as i64);
    if present(a, "provenance") {
        o.put("provenance", Value::Map(a.map("provenance").map_err(argument)?.clone()));
    }
    Ok(o)
}

/// `Files.isSameFile`.
fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(a), std::fs::metadata(b)) {
            (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
            (Ok(x), Ok(y)) => x == y,
            _ => false,
        }
    }
}
