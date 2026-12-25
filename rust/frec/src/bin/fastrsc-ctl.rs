//! fastrsc-ctl: a command to the game process through its control socket, the answer printed.
//!
//!   fastrsc-ctl [--socket PATH] [--timeout SECONDS] COMMAND…
//!
//! The socket is `$FASTRSC_CONTROL`, else `$RUNTIME_DIRECTORY/control.sock` (the unit's `RuntimeDirectory`), else
//! `/run/fastrsc/control.sock`. `fastrsc-ctl help` lists the commands. A command that failed prints its reason and
//! exits 1; a socket nobody answers on exits 2.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1).peekable();
    let mut socket = std::env::var_os("FASTRSC_CONTROL").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("RUNTIME_DIRECTORY")
            .map_or_else(|| PathBuf::from("/run/fastrsc"), PathBuf::from)
            .join("control.sock")
    });
    let mut timeout = 600.0;
    let mut words = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--socket" if words.is_empty() => socket = args.next().map(PathBuf::from).unwrap_or(socket),
            "--timeout" if words.is_empty() => timeout = args.next().and_then(|t| t.parse().ok()).unwrap_or(timeout),
            _ => words.push(a),
        }
    }
    if words.is_empty() {
        words.push("help".to_string());
    }
    let command = words.join(" ");
    if std::os::unix::net::UnixStream::connect(&socket).is_err() {
        eprintln!("fastrsc-ctl: nothing answers on {}", socket.display());
        return ExitCode::from(2);
    }
    match fastrsc_frec::control::request(&socket, &command, Duration::from_secs_f64(timeout)) {
        Ok(answer) => {
            use std::io::Write;
            let _ = std::io::stdout().write_all(answer.as_bytes());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("fastrsc-ctl: {e}");
            ExitCode::FAILURE
        }
    }
}
