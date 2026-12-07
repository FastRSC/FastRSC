//! One window a data folder: the first start listens on loopback and names its port and a secret in an instance file;
//! a later start asks it to show itself and ends. A stand-in for launcher-rs's shared single-instance code.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub enum Start {
    /// This start is the window; `show` runs on the listener's thread at each later start.
    First(Listening),
    /// Another window was asked to show itself.
    Shown,
}

pub struct Listening {
    file: PathBuf,
    listener: TcpListener,
    secret: String,
}

fn file(data: &Path) -> PathBuf {
    data.join("window.instance")
}

/// The window already running for `data` asked to show itself, else this start made the instance.
pub fn claim(data: &Path) -> Start {
    let f = file(data);
    if let Ok(text) = std::fs::read_to_string(&f) {
        let mut words = text.split_whitespace();
        if let (Some(port), Some(secret)) = (words.next().and_then(|p| p.parse::<u16>().ok()), words.next()) {
            if ask(port, secret) {
                return Start::Shown;
            }
        }
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a loopback port");
    let mut b = [0u8; 16];
    fastrsc_cli::files::random_bytes(&mut b);
    let secret: String = b.iter().map(|x| format!("{:02x}", x)).collect();
    let port = listener.local_addr().expect("its address").port();
    let _ = std::fs::create_dir_all(data);
    let _ = fastrsc_cli::files::replace(&f, format!("{} {}\n", port, secret).as_bytes(), ".instance", true);
    Start::First(Listening { file: f, listener, secret })
}

fn ask(port: u16, secret: &str) -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_secs(1))
    else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    if writeln!(s, "show {}", secret).is_err() {
        return false;
    }
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).is_ok() && line.trim() == "ok"
}

impl Listening {
    /// `show` called for each later start, on a thread of its own.
    pub fn serve(self, show: impl Fn() + Send + 'static) {
        std::thread::Builder::new()
            .name("instance".into())
            .spawn(move || {
                for s in self.listener.incoming() {
                    let Ok(s) = s else { continue };
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut line = String::new();
                    let mut r = BufReader::new(&s);
                    if r.read_line(&mut line).is_ok() && line.trim() == format!("show {}", self.secret) {
                        let _ = (&s).write_all(b"ok\n");
                        show();
                    }
                }
            })
            .expect("a thread");
    }

    pub fn path(&self) -> &Path {
        &self.file
    }
}

/// The instance file removed at the window's end.
pub fn release(path: &Path) {
    let _ = std::fs::remove_file(path);
}
