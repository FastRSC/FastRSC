//! The wire proof's two ends, by the client's login name.
//!
//! The server speaks first: four session bytes, which the client reads and drops, then the client's login frame.
//!
//! `wire_tap record <listen port> <server port> <dir>`: a proxy that forwards each client's connection to the server
//! and writes what each side sent, `<name>.<n>.c2s` and `<name>.<n>.s2c` for the name's n-th connection.
//!
//! `wire_tap serve <listen port> <recordings> <out> <seconds>`: a stand-in server that sends four zero session bytes,
//! reads the login, answers each name's first connection with the rest of the recorded server bytes of its first
//! connection, all at once, keeps it open for the given seconds and writes what the client sent as `<out>/<name>.c2s`;
//! any later connection is closed at once.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The name in a login frame: u16 length, opcode 0, byte 0, the client version, the name to a line feed.
fn name_of(frame: &[u8]) -> String {
    let body = frame.get(8..).unwrap_or(&[]);
    let end = body.iter().position(|&b| b == b'\n').unwrap_or(body.len());
    body[..end].iter().map(|&b| char::from(b)).collect()
}

/// The login frame.
fn read_login(s: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    let mut head = [0u8; 2];
    s.read_exact(&mut head)?;
    let mut frame = head.to_vec();
    frame.resize(2 + usize::from(u16::from_be_bytes(head)), 0);
    s.read_exact(&mut frame[2..])?;
    Ok(frame)
}

fn pump(mut from: TcpStream, mut to: TcpStream, log: Arc<Mutex<Vec<u8>>>) {
    let mut buf = [0u8; 65536];
    while let Ok(n) = from.read(&mut buf) {
        if n == 0 || to.write_all(&buf[..n]).is_err() {
            break;
        }
        log.lock().unwrap().extend_from_slice(&buf[..n]);
    }
    let _ = to.shutdown(Shutdown::Write);
}

fn record(listen: u16, server: u16, dir: PathBuf) {
    std::fs::create_dir_all(&dir).unwrap();
    let seen: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
    for client in TcpListener::bind(("127.0.0.1", listen)).unwrap().incoming() {
        let Ok(client) = client else { continue };
        let (dir, seen) = (dir.clone(), seen.clone());
        std::thread::spawn(move || {
            let Ok(upstream) = TcpStream::connect(("127.0.0.1", server)) else { return };
            let c2s: Arc<Mutex<Vec<u8>>> = Arc::default();
            let s2c: Arc<Mutex<Vec<u8>>> = Arc::default();
            let up = {
                let (a, b, log) = (client.try_clone().unwrap(), upstream.try_clone().unwrap(), c2s.clone());
                std::thread::spawn(move || pump(a, b, log))
            };
            pump(upstream, client, s2c.clone());
            up.join().unwrap();
            let name = name_of(&c2s.lock().unwrap());
            let n = {
                let mut s = seen.lock().unwrap();
                let n = s.entry(name.clone()).or_insert(0);
                *n += 1;
                *n - 1
            };
            std::fs::write(dir.join(format!("{name}.{n}.c2s")), &*c2s.lock().unwrap()).unwrap();
            std::fs::write(dir.join(format!("{name}.{n}.s2c")), &*s2c.lock().unwrap()).unwrap();
        });
    }
}

fn serve(listen: u16, recordings: PathBuf, out: PathBuf, seconds: u64) {
    std::fs::create_dir_all(&out).unwrap();
    let served: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
    for client in TcpListener::bind(("127.0.0.1", listen)).unwrap().incoming() {
        let Ok(mut client) = client else { continue };
        let (recordings, out, served) = (recordings.clone(), out.clone(), served.clone());
        std::thread::spawn(move || {
            let at = Instant::now();
            if client.write_all(&[0; 4]).is_err() {
                return;
            }
            let Ok(login) = read_login(&mut client) else { return };
            let name = name_of(&login);
            let first = {
                let mut s = served.lock().unwrap();
                let n = s.entry(name.clone()).or_insert(0);
                *n += 1;
                *n == 1
            };
            let Ok(s2c) = std::fs::read(recordings.join(format!("{name}.0.s2c"))) else { return };
            if !first {
                return;
            }
            client.write_all(&s2c[4.min(s2c.len())..]).unwrap();
            let mut c2s = login;
            let mut buf = [0u8; 65536];
            loop {
                let left = Duration::from_secs(seconds).saturating_sub(at.elapsed());
                if left.is_zero() {
                    break;
                }
                client.set_read_timeout(Some(left)).unwrap();
                match client.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => c2s.extend_from_slice(&buf[..n]),
                    Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                        break;
                    }
                    Err(_) => break,
                }
            }
            std::fs::write(out.join(format!("{name}.c2s")), &c2s).unwrap();
        });
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let port = |s: &str| s.parse::<u16>().expect("a port");
    match a.first().map(String::as_str) {
        Some("record") => record(port(&a[1]), port(&a[2]), PathBuf::from(&a[3])),
        Some("serve") => serve(port(&a[1]), PathBuf::from(&a[2]), PathBuf::from(&a[3]), a[4].parse().expect("seconds")),
        _ => {
            eprintln!(
                "wire_tap record <listen port> <server port> <dir> | serve <listen port> <recordings> <out> <seconds>"
            );
            std::process::exit(2);
        }
    }
}
