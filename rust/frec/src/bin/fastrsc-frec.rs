//! fastrsc-frec: a flight recording read. Each command takes files or directories (a repository, a dump, a fatal
//! signal's `.frec`), and these options where they apply:
//!
//!   --from T, --to T   only events in [T, T): an instant `2026-12-25T13:40:00Z` or epoch milliseconds
//!   --last S           only the last S seconds the recording holds
//!   --kind K           only events of kind K (repeatable): tick, mark, packet, …
//!   --thread NAME      only the thread NAME (a world's game thread is named for its server)
//!   --binary PATH      symbolize against PATH, the build that wrote the recording, where it moved or was replaced
//!   -o PATH            write to PATH, not to standard output
//!
//! Commands:
//!   summary FILES      the span, events by kind, each world's tick times
//!   print FILES        an event a line
//!   ticks FILES        each world's ticks as the tick trace's TSV; with --out DIR, a file `<world>.tsv` each
//!   trace FILES        a Chrome trace: open it in ui.perfetto.dev or profiler.firefox.com
//!   perf FILES         the CPU samples as `perf script` text: profiler.firefox.com's import
//!   folded FILES       the CPU samples as folded stacks, for flamegraph.pl or speedscope
//!   fatal REPORT       a fatal signal's report (`fatal-<pid>.txt`) with its stack symbolized

use fastrsc_frec::export::{self, Filter};
use fastrsc_frec::read;
use fastrsc_frec::symbols::{self, Symbolizer};
use std::path::PathBuf;
use std::process::ExitCode;

struct Args {
    command: String,
    files: Vec<PathBuf>,
    filter: Filter,
    last: Option<f64>,
    binary: Option<PathBuf>,
    out: Option<PathBuf>,
    out_dir: Option<PathBuf>,
}

fn parse() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let command = it.next().ok_or("a command: summary, print, ticks, trace, perf, folded or fatal")?;
    let mut a =
        Args { command, files: vec![], filter: Filter::default(), last: None, binary: None, out: None, out_dir: None };
    while let Some(x) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{x} takes a value"));
        match x.as_str() {
            "--from" => a.filter.from_ns = Some(read::parse_instant(&value()?)?),
            "--to" => a.filter.to_ns = Some(read::parse_instant(&value()?)?),
            "--last" => a.last = Some(value()?.parse().map_err(|_| "--last takes seconds")?),
            "--kind" => a.filter.kinds.push(value()?),
            "--thread" => a.filter.thread = Some(value()?),
            "--binary" => a.binary = Some(PathBuf::from(value()?)),
            "-o" => a.out = Some(PathBuf::from(value()?)),
            "--out" => a.out_dir = Some(PathBuf::from(value()?)),
            s if s.starts_with('-') => return Err(format!("no option {s}")),
            f => a.files.push(PathBuf::from(f)),
        }
    }
    if a.files.is_empty() {
        return Err("no files".to_string());
    }
    Ok(a)
}

fn write(out: &Option<PathBuf>, text: &str) -> Result<(), String> {
    match out {
        Some(p) => std::fs::write(p, text).map_err(|e| format!("{}: {e}", p.display())),
        None => {
            use std::io::Write;
            let mut o = std::io::stdout().lock();
            // A closed pipe (`| head`) ends the output, not in an error.
            let _ = o.write_all(text.as_bytes());
            Ok(())
        }
    }
}

fn symbolizer(modules: &str, binary: &Option<PathBuf>) -> Symbolizer {
    let s = Symbolizer::new(symbols::parse_modules(modules));
    match binary {
        Some(b) => s.with_binary(b.clone()),
        None => s,
    }
}

fn run() -> Result<(), String> {
    let mut a = parse()?;
    if a.command == "fatal" {
        let text = std::fs::read_to_string(&a.files[0]).map_err(|e| format!("{}: {e}", a.files[0].display()))?;
        let exe = text.lines().find_map(|l| l.strip_prefix("exe: ")).unwrap_or("");
        let bias = text
            .lines()
            .find_map(|l| l.strip_prefix("bias: 0x"))
            .and_then(|b| u64::from_str_radix(b, 16).ok())
            .unwrap_or(0);
        // The rings' file beside the report lists every loaded object; without it, the executable alone.
        let rings = a.files[0].with_extension("frec");
        let modules = read::open_one(&rings).map(|r| symbols::parse_modules(&r.modules)).unwrap_or_default();
        let modules = if modules.is_empty() {
            vec![symbols::Module {
                path: PathBuf::from(exe),
                bias,
                ranges: vec![(bias, u64::MAX)],
                build_id: String::new(),
            }]
        } else {
            modules
        };
        let mut s = Symbolizer::new(modules);
        if let Some(b) = &a.binary {
            s = s.with_binary(b.clone());
        }
        return write(&a.out, &export::fatal(&text, &mut s));
    }
    let r = read::open(&a.files)?;
    if let (Some(last), Some(end)) = (a.last, r.events.last()) {
        a.filter.from_ns = Some(end.real_ns - (last * 1e9) as i64);
    }
    match a.command.as_str() {
        "summary" => write(&a.out, &export::summary(&r)),
        "print" => write(&a.out, &export::print(&r, &a.filter)),
        "ticks" => {
            let worlds = export::ticks(&r, &a.filter);
            match &a.out_dir {
                Some(dir) => {
                    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                    for (world, tsv) in worlds {
                        let p = dir.join(format!("{world}.tsv"));
                        std::fs::write(&p, tsv).map_err(|e| format!("{}: {e}", p.display()))?;
                    }
                    Ok(())
                }
                None if worlds.len() <= 1 => {
                    write(&a.out, worlds.values().next().map_or(&export::TICK_COLUMNS.join("\t"), |t| t))
                }
                None => Err(format!("{} worlds: name one with --thread, or a directory with --out", worlds.len())),
            }
        }
        "trace" => write(&a.out, &export::chrome_trace(&r, &a.filter)),
        "perf" => write(&a.out, &export::perf_script(&r, &a.filter, &mut symbolizer(&r.modules, &a.binary))),
        "folded" => write(&a.out, &export::folded(&r, &a.filter, &mut symbolizer(&r.modules, &a.binary))),
        c => Err(format!("no command {c}")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fastrsc-frec: {e}");
            ExitCode::FAILURE
        }
    }
}
