//! One custom client playing a little: what an end-to-end run puts behind a launcher's tunnel or on a world's own port.
//!
//! `play_one <data root> <realm conf> <host> <port> <name> <password> <rsa exponent> <rsa modulus> [steps]`: logs in
//! as the name (`fastrsc-cli connection <realm> <character>` prints the rest for a tunnel; `- -` for the key is the
//! data root's, a world's own port's) with the custom client's version and
//! the limitations of the realm's conf, waits to be placed, walks `steps` tiles (4 unless given) east and back, each walk
//! seen placed where it led, then logs out. Each event is a line on
//! standard output; it exits 0 when the walks were seen and the logout answered, 1 otherwise.

use fastrsc_load::view::View;
use fastrsc_load::wire;
use fastrsc_server::login::skill_table::SkillTable;
use num_bigint::BigUint;
use std::io::{BufReader, BufWriter, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 8 {
        eprintln!(
            "usage: play_one <data root> <realm conf> <host> <port> <name> <password> <rsa exponent> <rsa modulus> [steps]"
        );
        std::process::exit(2);
    }
    let number = |s: &str| s.parse::<BigUint>().unwrap_or_else(|_| panic!("not a number: {s}"));
    let steps: i32 = a.get(8).map_or(4, |s| s.parse().expect("steps"));
    let root = std::path::Path::new(&a[0]);
    let config = fastrsc_load::bench::config(root, &a[1]).expect("the realm's conf");
    let image = fastrsc_world::WorldImage::build(root, &config).expect("the realm's world");
    let limits = wire::limitations(&image.definitions, SkillTable::of(&config).count());
    let (exponent, modulus) = if a[6] == "-" {
        let keys = fastrsc_prelogin::rsa::RsaKeys::load(root).expect("the data root's key");
        (keys.exponent.clone(), keys.modulus.clone())
    } else {
        (number(&a[6]), number(&a[7]))
    };
    let login = Login { name: &a[4], password: &a[5], exponent, modulus, version: CLIENT_VERSION, limits };
    match play(&a[2], a[3].parse().expect("port"), &login, steps) {
        Ok(()) => println!("done"),
        Err(e) => {
            println!("failed: {e}");
            std::process::exit(1);
        }
    }
}

/// The custom client's version, whose login carries the password in an RSA block (Config.java:21 of the client).
const CLIENT_VERSION: i32 = 10010;

struct Login<'a> {
    name: &'a str,
    password: &'a str,
    exponent: BigUint,
    modulus: BigUint,
    version: i32,
    limits: Vec<u8>,
}

fn play(host: &str, port: u16, l: &Login, steps: i32) -> Result<(), String> {
    let socket = TcpStream::connect((host, port)).map_err(|e| format!("connect: {e}"))?;
    socket.set_nodelay(true).map_err(|e| e.to_string())?;
    socket.set_read_timeout(Some(Duration::from_secs(30))).map_err(|e| e.to_string())?;
    let mut input = BufReader::new(socket.try_clone().map_err(|e| e.to_string())?);
    let mut out = BufWriter::new(socket);
    let mut session = [0u8; 4];
    input.read_exact(&mut session).map_err(|e| format!("session bytes: {e}"))?;
    out.write_all(&wire::login(l.name, l.password, l.version, &l.exponent, &l.modulus, &l.limits))
        .map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())?;
    let mut code = [0u8; 1];
    input.read_exact(&mut code).map_err(|e| format!("login answer: {e}"))?;
    println!("login answered {}", code[0]);
    if code[0] & 0x40 == 0 {
        return Err(format!("login refused, code {}", code[0]));
    }
    let mut view = View::new(Arc::new(vec![false; 1 << 16]), false);
    let mut frame = Frames { input: &mut input, buf: vec![0u8; 1 << 16] };
    let start = until(&mut frame, &mut view, Duration::from_secs(30), |v| v.placed && v.x > 0)?;
    println!("placed at {},{} (tick {})", start.0, start.1, view.tick);
    for (dx, label) in [(steps, "east"), (0, "back")] {
        let (x, y) = (start.0 + dx, start.1);
        out.write_all(&wire::frame(wire::WALK, &wire::walk_to(x, y))).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
        let at = until(&mut frame, &mut view, Duration::from_secs(30), |v| v.x == x && v.y == y)?;
        println!("walked {label} to {},{} (tick {})", at.0, at.1, view.tick);
    }
    out.write_all(&wire::frame(wire::LOGOUT, &[])).map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())?;
    // The server answers a logout with its logout frame (opcode 4), then closes.
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        match frame.next() {
            Ok(Some((4, _))) => {
                println!("logged out");
                return Ok(());
            }
            Ok(Some((op, len))) => view.frame(op, &frame.buf, 0, len),
            Ok(None) => return Err("closed before the logout".to_string()),
            Err(e) => return Err(format!("read: {e}")),
        }
    }
    Err("no logout answer".to_string())
}

struct Frames<'a> {
    input: &'a mut BufReader<TcpStream>,
    buf: Vec<u8>,
}

impl Frames<'_> {
    /// The next frame's opcode and payload length, its payload in `buf`; none once the connection closed.
    fn next(&mut self) -> std::io::Result<Option<(i32, usize)>> {
        let mut head = [0u8; 3];
        match self.input.read_exact(&mut head) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        let length = usize::from(u16::from_be_bytes([head[0], head[1]]));
        let payload = length.saturating_sub(3);
        self.input.read_exact(&mut self.buf[..payload])?;
        Ok(Some((i32::from(head[2]), payload)))
    }
}

/// Frames into the view until `done` holds of it; the player's tile then.
fn until(
    f: &mut Frames,
    view: &mut View,
    within: Duration,
    done: impl Fn(&View) -> bool,
) -> Result<(i32, i32), String> {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        match f.next() {
            Ok(Some((op, len))) => view.frame(op, &f.buf, 0, len),
            Ok(None) => return Err("the connection closed".to_string()),
            Err(e) => return Err(format!("read: {e}")),
        }
        if done(view) {
            return Ok((view.x, view.y));
        }
    }
    Err(format!("timed out at {},{}", view.x, view.y))
}
