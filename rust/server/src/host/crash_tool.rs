//! `fastrsc.server.ops.CrashTool`: the crash reports of a world ([`super::crash_reports`]), from the command line:
//! `crash-tool list <crash_dir>` lists them oldest first, with their size and what failed; `show <report>` prints
//! one, or `show <crash_dir> last` the newest.

use super::crash_reports;
use std::io::Write;
use std::path::{Path, PathBuf};

/// CrashTool.java:24-59: the exit status.
pub fn run(args: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let io = |e: std::io::Error| e.to_string();
    if args.len() >= 2 && args[0] == "list" {
        let all = crash_reports::list(Path::new(&args[1])).map_err(io)?;
        for b in &all {
            let name = b.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            writeln!(out, "{name}  {} B  {}", grouped(b.bytes), why(&b.path).map_err(io)?).map_err(io)?;
        }
        writeln!(out, "{} reports", all.len()).map_err(io)?;
        return Ok(0);
    }
    if args.len() >= 2 && args[0] == "show" {
        let mut p = PathBuf::from(&args[1]);
        if args.len() == 3 && args[2] == "last" {
            let all = crash_reports::list(&p).map_err(io)?;
            let Some(last) = all.last() else {
                writeln!(out, "no reports in {}", p.display()).map_err(io)?;
                return Ok(1);
            };
            p = last.path.clone();
        }
        if !p.join("crash.txt").is_file() {
            writeln!(out, "not a crash report: {}", p.display()).map_err(io)?;
            return Ok(1);
        }
        for f in ["crash.txt", "state.txt", "inbound.txt"] {
            let file = p.join(f);
            writeln!(out, "==== {}", file.display()).map_err(io)?;
            if file.is_file() {
                out.write_all(&std::fs::read(&file).map_err(io)?).map_err(io)?;
            }
        }
        return Ok(0);
    }
    writeln!(out, "usage: CrashTool list <crash_dir> | show <report> | show <crash_dir> last").map_err(io)?;
    Ok(2)
}

/// `%,d` in an English locale.
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// The report's `why:` line, or nothing.
fn why(report: &Path) -> std::io::Result<String> {
    let crash = report.join("crash.txt");
    if !crash.is_file() {
        return Ok(String::new());
    }
    let text = std::fs::read_to_string(crash)?;
    Ok(fastrsc_java::string::lines(&text).into_iter().find_map(|l| l.strip_prefix("why: ")).unwrap_or("").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_as_java_formats_it() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }
}
