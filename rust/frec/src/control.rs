//! The process's control socket: a Unix socket, its owner's alone (0600), that takes a command a connection (one line,
//! words split on white space) and answers with text, then closes. The first line of an answer that failed is
//! `error: <why>`. `fastrsc-ctl` is its client.
//!
//! The commands of this crate are answered here (stacks, a CPU sample, a recorder's dump, the threads); the rest go to
//! the process's handler, which knows its worlds.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// The process's own commands: what it is asked, where the answer goes; false for a command it does not know.
pub type Handler = Arc<dyn Fn(&[&str], &mut dyn Write) -> Result<bool, String> + Send + Sync>;

/// The commands this crate answers, for `help`.
pub const COMMANDS: &str = "\
stacks                       every thread's stack, symbolized
sample [SECONDS] [HZ]        every thread's CPU sampled (10 s at 99 Hz), as folded stacks
sample-trace [SECONDS] [HZ]  the same, recorded, then dumped: the dump's path (fastrsc-frec perf/folded read it)
frec dump [SECONDS]          the recorder's last SECONDS (60) and its detail rings, to a file: its path
frec status                  the recorder's settings and repository
threads                      each thread's id, name, state and CPU
";

/// Listens on `path` (a socket left there by an earlier process replaced), a thread a connection.
pub fn serve(path: &Path, handler: Handler) -> Result<PathBuf, String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if UnixStream::connect(path).is_ok() {
        return Err(format!("{}: another process answers there", path.display()));
    }
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path).map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    std::thread::Builder::new()
        .name("control socket".to_string())
        .spawn(move || {
            for c in listener.incoming().flatten() {
                let h = handler.clone();
                let _ = std::thread::Builder::new().name("control".to_string()).spawn(move || answer(c, &h));
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(path.to_path_buf())
}

fn answer(c: UnixStream, handler: &Handler) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(10)));
    let mut line = String::new();
    if BufReader::new(&c).take(64 * 1024).read_line(&mut line).is_err() {
        return;
    }
    let words: Vec<&str> = line.split_ascii_whitespace().collect();
    let mut out = std::io::BufWriter::new(&c);
    let mut body: Vec<u8> = Vec::new();
    let answered = match own(&words, &mut body) {
        Ok(true) => Ok(()),
        Ok(false) => match handler(&words, &mut body) {
            Ok(true) => Ok(()),
            Ok(false) => Err(format!("no command {:?}: `help` lists them", words.join(" "))),
            Err(e) => Err(e),
        },
        Err(e) => Err(e),
    };
    match answered {
        Ok(()) => {
            let _ = out.write_all(&body);
        }
        Err(e) => {
            let _ = writeln!(out, "error: {e}");
        }
    }
    let _ = out.flush();
}

fn number<T: std::str::FromStr>(w: Option<&&str>, default: T, what: &str) -> Result<T, String> {
    w.map_or(Ok(default), |v| v.parse().map_err(|_| format!("{what}: not a number: {v}")))
}

fn own(words: &[&str], out: &mut dyn Write) -> Result<bool, String> {
    let w = |e: std::io::Error| e.to_string();
    match words {
        ["stacks"] => {
            let stacks = crate::stacks::capture(Duration::from_secs(2));
            let mut s = crate::symbols::Symbolizer::of_process();
            out.write_all(crate::stacks::print(&stacks, &mut s).as_bytes()).map_err(w)?;
        }
        ["sample", rest @ ..] => {
            let (secs, hz) = (number(rest.first(), 10.0, "seconds")?, number(rest.get(1), 99, "hz")?);
            if !(0.1..=300.0).contains(&secs) || !(1..=1000).contains(&hz) {
                return Err("seconds 0.1 to 300, hz 1 to 1000".to_string());
            }
            let sampled = crate::stacks::sample(secs, hz);
            let mut s = crate::symbols::Symbolizer::of_process();
            out.write_all(crate::stacks::folded(&sampled, &mut s).as_bytes()).map_err(w)?;
        }
        ["sample-trace", rest @ ..] => {
            if !crate::recorder::enabled() {
                return Err("the recorder is off: `sample` answers without it".to_string());
            }
            let (secs, hz) = (number(rest.first(), 10.0, "seconds")?, number(rest.get(1), 99, "hz")?);
            if !(0.1..=300.0).contains(&secs) || !(1..=1000).contains(&hz) {
                return Err("seconds 0.1 to 300, hz 1 to 1000".to_string());
            }
            let sampled = crate::stacks::sample(secs, hz);
            let d = crate::recorder::dump_named("sample")?;
            writeln!(out, "{}\t{} bytes\t{} samples", d.path.display(), d.bytes, sampled.stacks.len()).map_err(w)?;
        }
        ["frec", "dump", rest @ ..] => {
            let secs: u64 = number(rest.first(), 60, "seconds")?;
            let d = crate::recorder::dump_named_for("ctl", Duration::from_secs(secs))?;
            writeln!(out, "{}\t{} bytes", d.path.display(), d.bytes).map_err(w)?;
        }
        ["frec", "status"] => match crate::recorder::settings() {
            Some(s) => {
                writeln!(out, "dir\t{}", s.dir.display()).map_err(w)?;
                writeln!(out, "max_age_hours\t{}", s.max_age.as_secs() / 3600).map_err(w)?;
                writeln!(out, "max_size_mb\t{}", s.max_bytes >> 20).map_err(w)?;
                writeln!(out, "world_detail_mb\t{}", s.world_detail_bytes >> 20).map_err(w)?;
                let files = crate::read::files(std::slice::from_ref(&s.dir));
                let bytes: u64 = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
                writeln!(out, "repository\t{} files\t{} bytes", files.len(), bytes).map_err(w)?;
            }
            None => writeln!(out, "the recorder is off").map_err(w)?,
        },
        ["threads"] => {
            for tid in crate::stacks::tids() {
                let d = crate::stacks::describe(tid);
                writeln!(out, "{}\t{}\t{}\t{:.3}", d.tid, d.state, d.name, d.cpu_ns as f64 / 1e9).map_err(w)?;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// A command sent to the socket at `path`, its answer read whole; an answer that failed is the error.
pub fn request(path: &Path, command: &str, timeout: Duration) -> Result<String, String> {
    let mut c = UnixStream::connect(path).map_err(|e| format!("{}: {e}", path.display()))?;
    c.set_read_timeout(Some(timeout)).map_err(|e| e.to_string())?;
    writeln!(c, "{command}").map_err(|e| e.to_string())?;
    let mut answer = String::new();
    c.read_to_string(&mut answer).map_err(|e| format!("{}: {e}", path.display()))?;
    match answer.strip_prefix("error: ") {
        Some(e) => Err(e.trim_end().to_string()),
        None => Ok(answer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_answered_by_the_crate_or_the_handler_and_an_unknown_one_fails() {
        let dir = std::env::temp_dir().join(format!("frec-control-{}", std::process::id()));
        let path = dir.join("ctl.sock");
        let handler: Handler = Arc::new(|words: &[&str], out: &mut dyn Write| match words {
            ["status"] => {
                writeln!(out, "worlds 1").map_err(|e| e.to_string())?;
                Ok(true)
            }
            _ => Ok(false),
        });
        serve(&path, handler.clone()).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(request(&path, "status", Duration::from_secs(5)).unwrap(), "worlds 1\n");
        let threads = request(&path, "threads", Duration::from_secs(5)).unwrap();
        assert!(threads.contains("control socket"), "{threads}");
        let e = request(&path, "nothing here", Duration::from_secs(5)).unwrap_err();
        assert!(e.starts_with("no command \"nothing here\""), "{e}");
        assert!(serve(&path, handler).unwrap_err().contains("another process answers there"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
