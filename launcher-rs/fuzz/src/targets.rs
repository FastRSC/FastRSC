//! The fuzz targets' bodies: each takes bytes nobody vouches for, as the launcher meets them, and returns; a panic is a
//! crash. `fuzz_targets/` runs them under cargo-fuzz, and `tests/fuzz_seeds.rs` runs each over its seeds on the pinned
//! Rust.

use fastrsc_cli::botlink::link::{self, Receiver};
use fastrsc_cli::botlink::wire::{self, Out};
use fastrsc_cli::characters::Characters;
use fastrsc_cli::http::Url;
use fastrsc_cli::json::{self, Value};
use fastrsc_cli::prelogin::channel_frames::{self, Outbound};
use fastrsc_cli::prelogin::frame_reader::{FrameReader, Framing};
use fastrsc_cli::prelogin::isaac::Isaac;
use fastrsc_cli::prelogin::rsa::RsaKeys;
use fastrsc_cli::prelogin::{client_command, families, login};
use fastrsc_cli::release::{self, Seen};
use fastrsc_cli::site::{self, Character, Me, Realm, World, WorldLink};
use fastrsc_cli::tunnel::directory::Directory;
use fastrsc_cli::tunnel::{self, http_api, world_command};
use std::sync::{Arc, Mutex, OnceLock};

/// Every version a family takes, and some that none does.
pub const VERSIONS: [i32; 24] = [
    38, 39, 40, 69, 115, 140, 177, 196, 197, 198, 199, 200, 201, 202, 203, 233, 234, 235, 10001, 10010, 10069, 19999,
    0, 204,
];

fn version(b: u8) -> i32 {
    VERSIONS[b as usize % VERSIONS.len()]
}

/// `b` cut in pieces of 1 to 300 bytes drawn from `seed`; whole for seed 0.
fn pieces(b: &[u8], seed: u8) -> Vec<&[u8]> {
    if seed == 0 {
        return vec![b];
    }
    let mut out = Vec::new();
    let mut x = seed as u32;
    let mut at = 0;
    while at < b.len() {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let n = std::cmp::min(1 + (x >> 16) as usize % 300, b.len() - at);
        out.push(&b[at..at + n]);
        at += n;
    }
    out
}

/// Four ISAAC keys from the first 16 bytes, and the rest.
fn keys(b: &[u8]) -> ([i32; 4], &[u8]) {
    let mut k = [0i32; 4];
    let n = std::cmp::min(16, b.len());
    for (i, c) in b[..n].chunks(4).enumerate() {
        let mut four = [0u8; 4];
        four[..c.len()].copy_from_slice(c);
        k[i] = i32::from_be_bytes(four);
    }
    (k, &b[n..])
}

fn rsa() -> &'static RsaKeys {
    static K: OnceLock<RsaKeys> = OnceLock::new();
    K.get_or_init(tunnel::launcher_keys)
}

/// The framing a family's login installs on its reader, as the session installs it.
fn install(r: &mut FrameReader, version: i32, keys: &[i32; 4], checked: bool) {
    match families::framing(version) {
        Some(Framing::Isaac) => r.authentic(Isaac::new(keys), if checked { families::check(version) } else { None }),
        Some(Framing::Custom) | None => {}
        Some(f) => r.plain(f),
    }
}

/// A client's bytes on a realm's port: cut as a connection's (its family installed after the first frame, as a login
/// installs it), as a family's from the start, or as a custom client's; then, for a family without a cipher, each frame
/// read encoded for its channel and read back the same.
pub fn frame_reader(data: &[u8]) {
    if data.len() < 3 {
        return;
    }
    let (mode, version, seed) = (data[0], version(data[1]), data[2]);
    let (k, rest) = keys(&data[3..]);
    let checked = mode & 8 == 0;
    let mut r = FrameReader::new();
    match mode % 3 {
        0 => {}
        1 if families::framing(version) == Some(Framing::Custom) => r.mark_custom(),
        1 => install(&mut r, version, &k, checked),
        _ => r.mark_custom(),
    }
    let mut fed = 0usize;
    let mut wire = 0usize;
    let mut first = mode % 3 == 0;
    let mut frames = Vec::new();
    for p in pieces(rest, seed) {
        fed += p.len();
        r.feed(p, &mut |rd, f| {
            wire += f.wire_bytes;
            if first {
                first = false;
                install(rd, version, &k, checked);
            } else {
                frames.push((f.opcode, f.payload, f.head));
            }
        });
        assert!(wire <= fed, "{} wire bytes of {} fed", wire, fed);
        if r.broken() || r.stalled() {
            return;
        }
    }
    let framing = match mode % 3 {
        1 => families::framing(version),
        2 => Some(Framing::Custom),
        _ => None,
    };
    if !matches!(framing, Some(Framing::Clear) | Some(Framing::U16) | Some(Framing::Custom)) {
        return;
    }
    let mut encoded = Vec::new();
    for (op, payload, head) in &frames {
        encoded.extend_from_slice(&channel_frames::encode(*op, payload, *head));
    }
    let mut again = FrameReader::new();
    if framing == Some(Framing::Custom) {
        again.mark_custom();
    } else {
        install(&mut again, version, &k, checked);
    }
    let mut back = Vec::new();
    again.feed(&encoded, &mut |_, f| back.push((f.opcode, f.payload, f.head)));
    assert_eq!(back, frames, "the frames read, encoded and read again");
}

/// The world's bytes for a client of a family, cut whole, ciphered, its configs frame given the launcher's key, a
/// launcher message injected and a partial frame dropped between them.
pub fn channel_frames(data: &[u8]) {
    if data.len() < 3 {
        return;
    }
    let (mode, version, seed) = (data[0], version(data[1]), data[2]);
    let (k, rest) = keys(&data[3..]);
    let framing = families::framing(version).unwrap_or(Framing::Custom);
    let cipher = if framing == Framing::Isaac && mode & 1 != 0 { Some(Isaac::new(&k)) } else { None };
    let key = if mode & 2 != 0 { Some((rsa().exponent.clone(), rsa().modulus.clone())) } else { None };
    let mut o = Outbound::new(framing, cipher, key);
    for (i, p) in pieces(rest, seed).into_iter().enumerate() {
        let _ = o.feed(p, &mut |f| assert!(!f.is_empty()));
        if mode & 4 != 0 && i % 3 == 1 {
            let text: String = p.iter().take(80).map(|b| (b & 0x7F) as char).collect();
            if let Some(m) = client_command::server_message(version, &text) {
                o.inject(&m, &mut |f| assert!(!f.is_empty()));
            }
        }
        if mode & 8 != 0 && i % 5 == 4 {
            o.discard_partial();
        }
    }
    let _ = channel_frames::with_key(rest, &rsa().exponent, &rsa().modulus);
}

/// A login packet of each family, its RSA block taken as the plain block it would decrypt to or decrypted with the
/// launcher's key; and the session's own order, newest family first.
pub fn login(data: &[u8]) {
    if data.len() < 3 {
        return;
    }
    let rest = &data[3..];
    let length = if data[2] < 200 { rest.len() as i32 + 1 } else { data[2] as i32 - 200 + 25 };
    let plain = |b: &[u8]| -> Result<Vec<u8>, String> {
        if b.is_empty() { Err("Zero length BigInteger".into()) } else { Ok(b.to_vec()) }
    };
    let real = |b: &[u8]| rsa().decrypt(b);
    let decrypt: login::Decrypt = if data[1] & 1 != 0 { &real } else { &plain };
    let session = if data[1] & 2 != 0 { -1 } else { 0x1234_5678 };
    match data[0] % 8 {
        0 => drop(login::rev235(rest, length, decrypt)),
        1 => drop(login::rev203(rest, length, decrypt)),
        2 => drop(login::rev177(rest, length, decrypt, session)),
        3 => drop(login::rev69(rest, length)),
        4 => drop(login::custom(rest, decrypt)),
        5 => drop(login::custom_pre_login(data[1] as i32, rest, length)),
        6 => drop(rsa().decrypt(rest)),
        _ => {
            let r: Result<(), String> = (|| {
                if login::rev235(rest, length, decrypt)?.is_some() {
                    return Ok(());
                }
                if login::rev203(rest, length, decrypt)?.is_some() {
                    return Ok(());
                }
                if login::rev177(rest, length, decrypt, session)?.is_some() {
                    return Ok(());
                }
                login::rev69(rest, length)?;
                Ok(())
            })();
            drop(r);
        }
    }
}

/// A frame a client sends after its login, read for a command, a `::world` answered; and a game message the launcher
/// writes, cut as one whole frame by its family's reader of the world's bytes.
pub fn client_command(data: &[u8]) {
    if data.len() < 2 {
        return;
    }
    let version = version(data[0]);
    let payload = &data[2..];
    if let Some(line) = client_command::command(version, data[1] as i32, payload) {
        if world_command::is(&line) {
            let b = backend();
            let _ = world_command::answer(&line, "Wren", "kimchi", 1, "default", &b.directory, &b.characters);
        }
    }
    let text: String = payload.iter().take(512).map(|b| (b & 0x7F) as char).collect();
    if let Some(m) = client_command::server_message(version, &text) {
        let framing = families::framing(version).expect("a family's version");
        let mut o = Outbound::new(framing, None, None);
        let mut cut = Vec::new();
        o.feed(&m, &mut |f| cut.push(f)).expect("a game message");
        assert_eq!(cut, vec![m], "a game message cut whole");
    }
}

/// The server's bytes on a bot link: raw, or frames built from (head, length, bytes) triples; after a WELCOME that grants
/// zstd or not, the rest compressed as the server compresses it, or raw into the decoder. Each channel's bytes go to a
/// family's `Outbound`.
pub fn botlink(data: &[u8]) {
    if data.len() < 4 {
        return;
    }
    let (mode, seed, split, version) = (data[0], data[1], data[2] as usize * 4, version(data[3]));
    let body = &data[4..];
    let structured = mode & 4 != 0;
    let build = |b: &[u8]| if structured { frames(b) } else { b.to_vec() };
    let granted = mode & 2 != 0;
    let mut stream = Vec::new();
    if mode & 1 != 0 {
        stream.extend_from_slice(&welcome(granted));
    }
    let (plain, tail) = body.split_at(std::cmp::min(split, body.len()));
    stream.extend_from_slice(&build(plain));
    let tail = build(tail);
    if granted && mode & 8 == 0 {
        stream.extend_from_slice(&zstd_stream(&tail));
    } else {
        stream.extend_from_slice(&tail);
    }
    let framing = families::framing(version).unwrap_or(Framing::Custom);
    let out = Mutex::new(Outbound::new(framing, None, Some((rsa().exponent.clone(), rsa().modulus.clone()))));
    let receiver: Receiver = Arc::new(move |b: &[u8]| out.lock().expect("outbound").feed(b, &mut |_| {}));
    let offered = mode & 16 == 0;
    let _ = link::feed_detached(&pieces(&stream, seed), offered, &[0, 1, 2], Some(receiver));
}

/// Frames of (head, length, bytes) triples, the length cut to what is left.
fn frames(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 2 <= b.len() {
        let head = b[at] as u64;
        let n = std::cmp::min(b[at + 1] as usize, b.len() - at - 2);
        out.extend_from_slice(&wire::frame(head, &b[at + 2..at + 2 + n]));
        at += 2 + n;
    }
    out
}

fn welcome(zstd: bool) -> Vec<u8> {
    Out::new()
        .uv(wire::PROTOCOL as u64)
        .uv(if zstd { wire::ZSTD } else { 0 })
        .str("kimchi")
        .uv(1)
        .uv(1)
        .uv(64)
        .uv(65536)
        .uv(4)
        .uv(5)
        .uv(30)
        .bytes(&[0, 12, 19, b'1', b'\n', b'2', b'\n', b'3', b'\n', 0, 0, 0])
        .control(wire::WELCOME)
}

/// `b` as the server's zstd stream carries it: flushed, never ended.
fn zstd_stream(b: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = zstd::stream::write::Encoder::new(Vec::new(), 1).expect("an encoder");
    e.write_all(b).expect("in memory");
    e.flush().expect("in memory");
    e.get_ref().clone()
}

/// An HTTP request on a realm's port (the control port reads its requests the same way), answered against a stand-in
/// directory and characters' files.
pub fn http_api(data: &[u8]) {
    let _ = tunnel::port::http(&data[..std::cmp::min(8, data.len())]);
    let b = backend();
    let mut src = http_api::Slice(data, 0);
    let r = ready(http_api::serve(b, "kimchi", &mut src));
    if let Ok(r) = r {
        let _ = http_api::bytes(&r);
    }
}

/// A future that never waits, run to its end.
fn ready<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(v) => v,
        std::task::Poll::Pending => panic!("a read of bytes in hand waited"),
    }
}

/// JSON as the website sends it: read, written and read again, and each of the website's answers read from it; a URL.
pub fn json(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    if let Ok(v) = json::parse(&text) {
        let _ = json::parse(&json::write(&v));
        let _ = json::pretty(&v);
        let _ = site::parse_worlds(&v);
        if let Value::Map(o) = &v {
            let _ = site::parse_realms(o);
            let _ = site::parse_me(o);
        }
    }
    if let Ok(u) = Url::parse(&text) {
        let _ = u.origin();
        let _ = u.to_string();
        let _ = u.resolve(&text);
        let _ = u.host_name();
    }
}

/// A release's manifest, its signature and the record of the newest release taken.
pub fn release(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    if let Ok(o) = json::object(&text) {
        let _ = release::parse(&o);
    }
    let _ = Seen::parse(&text);
    let (manifest, signature) = text.split_once('\u{0}').unwrap_or((&text, ""));
    let _ = release::verify(manifest.as_bytes(), signature, &release::trusted_keys(), &Seen::none());
    let (a, b) = text.split_once(' ').unwrap_or((&text, ""));
    let _ = release::newer(Some(a), Some(b));
    let _ = release::dotted(a);
    let _ = release::plain_name(a);
    let _ = release::relative(a);
    let _ = release::parse_long(a);
}

pub struct Backend {
    pub directory: Arc<Directory>,
    pub characters: Characters,
}

impl http_api::Backend for Backend {
    fn token_matches(&self, offered: &str) -> bool {
        offered == "t"
    }
    fn directory(&self) -> Arc<Directory> {
        self.directory.clone()
    }
    fn characters(&self) -> &Characters {
        &self.characters
    }
}

/// Two realms of a world each, a user with a character in each, their files in a folder of the temporary directory's.
pub fn backend() -> &'static Backend {
    static B: OnceLock<Backend> = OnceLock::new();
    B.get_or_init(|| {
        let realm = |key: &str, authentic| Realm { key: key.into(), label: key.into(), authentic, tick_ms: Some(640) };
        let world = |n, realm: &str, full| World {
            world: n,
            realm: realm.into(),
            name: n.to_string(),
            live: true,
            players: 3,
            full,
        };
        let character = |realm: &str| Character {
            account: "Wren".into(),
            realm: realm.into(),
            combat_level: 3,
            total_level: 32,
            online: None,
        };
        let link = |n, realm: &str| WorldLink { world: n, realm: realm.into(), link: "tcp://127.0.0.1:9".into() };
        let directory = Arc::new(Directory {
            realms: vec![realm("kimchi", false), realm("radium", true)],
            worlds: vec![world(1, "kimchi", false), world(2, "radium", true)],
            me: Some(Me {
                user: "Wren".into(),
                user_label: "wren".into(),
                session_label: "pc".into(),
                characters: vec![character("kimchi"), character("radium")],
                worlds: vec![link(1, "kimchi"), link(2, "radium")],
            }),
        });
        let folder = folder();
        let characters = Characters::new(&folder);
        for r in ["kimchi", "radium"] {
            characters.ensure(r, &["Wren".to_string()]).expect("the characters' files");
        }
        Backend { directory, characters }
    })
}

/// The stand-in characters' folder: `fastrsc-fuzz-<pid>` in the temporary directory.
pub fn folder() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("fastrsc-fuzz-{}", std::process::id()))
}
