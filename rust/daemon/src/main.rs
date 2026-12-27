//! The game server. With a data root and a conf it is a live world ([`live`]). With no argument it is a replay
//! target: asked over standard input and output by the replay harness
//! (`rrec verify --target process:fastrsc-server`), it boots one world at a time on a game thread of its own and
//! runs its ticks when asked.

#![forbid(unsafe_code)]

mod live;

use fastrsc_daemon::content;
use fastrsc_daemon::embedded::{Embedded, Environment, Store};
use fastrsc_replay_control::{BootError, Call, Capabilities, Description, Target, serve_stdio};
use fastrsc_server::host::sha256;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

#[derive(Default)]
struct Daemon {
    /// What `INIT` gave: where the data is, the calendar the recording was made under and the store.
    environment: Option<Environment>,
    running: Option<Embedded>,
}

impl Daemon {
    fn running(&mut self) -> Result<&mut Embedded, String> {
        self.running.as_mut().ok_or_else(|| "no server runs".to_string())
    }
}

fn port_of(client_port: i32) -> Result<u16, String> {
    u16::try_from(client_port).map_err(|_| format!("no client port {client_port}"))
}

impl Target for Daemon {
    fn describe(&mut self) -> Description {
        let identity = std::env::current_exe()
            .and_then(std::fs::read)
            .map(|bytes| sha256::digest(&bytes).to_vec())
            .unwrap_or_else(|_| vec![0; 32]);
        Description { identity, needs_postgres: true }
    }

    /// `data_root` and `log_dir` as `Embedded.init` takes them; `zone`, the IANA zone the world's calendar reads in;
    /// `store_host` and `store_user`, the Postgres server each world started here makes its scratch database on.
    fn init(&mut self, environment: &BTreeMap<String, String>) -> Result<Capabilities, BootError> {
        let (Some(data_root), Some(log_dir)) = (environment.get("data_root"), environment.get("log_dir")) else {
            return Err(BootError::Failed("init names no data_root or no log_dir".to_string()));
        };
        let (data_root, log_dir) = (Path::new(data_root), Path::new(log_dir));
        match &mut self.environment {
            Some(e) => e.again(data_root, log_dir).map_err(BootError::Failed)?,
            None => self.environment = Some(Environment::init(data_root, log_dir).map_err(BootError::Failed)?),
        }
        let e = self.environment.as_mut().expect("initialised");
        e.zone = environment.get("zone").cloned();
        e.store = environment
            .get("store_host")
            .map(|host| Store::at(host, environment.get("store_user").map(String::as_str)));
        Ok(Capabilities { saved: environment.contains_key("store_host"), fences: false, log_file: true })
    }

    fn start(&mut self, conf: &str, overrides: &BTreeMap<String, String>) -> Result<(), BootError> {
        let Some(environment) = &self.environment else {
            return Err(BootError::Failed("init(dataRoot, logDir) first".to_string()));
        };
        if self.running.is_some() {
            return Err(BootError::Failed("a server runs already".to_string()));
        }
        self.running = Some(Embedded::start(environment, conf, overrides).map_err(BootError::Failed)?);
        Ok(())
    }

    fn port(&mut self) -> Call<i32> {
        Ok(i32::from(self.running()?.port()))
    }

    fn host_exclusive(&mut self, on: bool) -> Call<()> {
        self.running()?.host_exclusive(on);
        Ok(())
    }

    fn tick_once(&mut self, timeout_ms: i64) -> Call<bool> {
        self.running()?.tick_once(timeout_ms)
    }

    fn await_accepted(&mut self, client_port: i32, timeout_ms: i64) -> Call<i32> {
        let port = port_of(client_port)?;
        self.running()?.await_accepted(port, timeout_ms)
    }

    /// The transport hands a connection's accept to the world before it answers for it.
    fn await_accepts_queued(&mut self, _timeout_ms: i64) -> Call<()> {
        self.running()?;
        Ok(())
    }

    fn wrote_on(&mut self, client_port: i32, total_bytes: i64) -> Call<()> {
        let port = port_of(client_port)?;
        self.running()?.wrote_on(port, total_bytes)
    }

    fn closed_on(&mut self, client_port: i32) -> Call<()> {
        let port = port_of(client_port)?;
        self.running()?.closed_on(port)
    }

    fn init_digest(&mut self) -> Call<()> {
        self.running()?.init_digest();
        Ok(())
    }

    fn digest(&mut self) -> Call<Vec<u8>> {
        self.running()?.digest()
    }

    fn dump(&mut self) -> Call<String> {
        self.running()?.dump()
    }

    fn seed(&mut self, seed: i64) -> Call<()> {
        self.running()?.seed(seed)
    }

    fn saved(&mut self) -> Call<Vec<u8>> {
        self.running()?.saved()
    }

    fn fences(&mut self, client_port: i32) -> Call<[i64; 3]> {
        let port = port_of(client_port)?;
        self.running()?.fences(port)
    }

    fn log_file(&mut self) -> Call<String> {
        Ok(self.running()?.log_file())
    }

    fn link_open(&mut self) -> Call<i32> {
        self.running()?.link_open()
    }

    fn link_write(&mut self, ordinal: i32, bytes: &[u8]) -> Call<()> {
        self.running()?.link_write(ordinal, bytes)
    }

    fn link_read(&mut self, ordinal: i32) -> Call<Option<Vec<u8>>> {
        self.running()?.link_read(ordinal)
    }

    fn link_close(&mut self, ordinal: i32) -> Call<()> {
        self.running()?.link_close(ordinal)
    }

    fn link_fences(&mut self, ordinal: i32) -> Call<[i64; 3]> {
        self.running()?.link_fences(ordinal)
    }

    fn link_token(&mut self, username: &str, token: &str) -> Call<bool> {
        self.running()?.link_token(username, token)
    }

    fn stop(&mut self) -> Call<()> {
        if let Some(r) = self.running.take() {
            r.stop();
        }
        Ok(())
    }
}

fn main() -> ExitCode {
    fastrsc_daemon::allocator::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(line) = fastrsc_daemon::cpu::refusal() {
        eprintln!("{line}");
        return ExitCode::from(2);
    }
    if args.is_empty() { serve_stdio(Daemon::default()) } else { live::main(&args) }
}
