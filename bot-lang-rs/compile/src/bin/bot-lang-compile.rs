//! bot-lang-compile: a script compiled for a hosted bot, as the website asks before it keeps one (docs/hosted-engine.md
//! §12.2). The standard input is `{"files": {path: text}, "entry": path}`; the standard output is `{"ir": text,
//! "interests": n, "files": [path, ...]}`, the program's IR as the engine loads it, what it cares about (bot_lang's
//! `interest`) and the files its code is in, the entry's first; or `{"errors": [[file, at, end, message], ...]}`, each
//! error at its code in UTF-16 units, as the lab's compiler marks them. A request that does not read exits 2.
//!
//! A user writes the script, so the compile is bounded whatever it holds:
//! - the request at most `INPUT_MOST` bytes and each file at most `FILE_MOST`, past which an error answers it;
//! - its heap at most `--memory-mib` MiB (`MEMORY_MIB` unless given), counted at each allocation, the parser's arena's
//!   chunks among them: past it the process exits `EXIT_MEMORY` at once, having written nothing; behind that its address
//!   space is held to the heap, the compile's stack and `SLACK` (RLIMIT_AS), and its CPU time to `--cpu-seconds`
//!   (RLIMIT_CPU), none unless given;
//! - the compile runs on a thread of `STACK` bytes, which the parser's recursion through a file of `FILE_MOST` bytes
//!   nested at each one fits in; the passes after the parse go no deeper than the syntax tree's bound (`DEPTH_MOST`).

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

use bot_lang_compile::Files;
use serde_json::{Value, json};

/// The most bytes of a request: a user's files (docs/hosted-engine.md §12.1, 2 MiB) escaped as JSON, with room.
const INPUT_MOST: usize = 8 << 20;
/// The most bytes of a file, as a user's file is held to.
const FILE_MOST: usize = 128 << 10;
/// The heap a compile is given unless `--memory-mib` says.
const MEMORY_MIB: usize = 512;
/// The compile's thread's stack.
const STACK: usize = 256 << 20;
/// The address space beyond the heap and the compile's stack: the program, the main thread's stack, the allocator's
/// reserves.
const SLACK: usize = 512 << 20;
/// The exit of a compile past its memory.
const EXIT_MEMORY: i32 = 3;

/// The heap in use, and the most it may be.
static USED: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(usize::MAX);

/// The system's allocator, each allocation counted against `MOST`.
struct Counted;

fn take(n: usize) {
    let before = USED.fetch_add(n, Ordering::Relaxed);
    if before.saturating_add(n) > MOST.load(Ordering::Relaxed) {
        over();
    }
}

/// Past its memory: the process ends at once, allocating nothing more.
fn over() -> ! {
    let say = b"bot-lang-compile: the compile needs more memory than it is given\n";
    // SAFETY: write(2) of a static buffer, and _exit(2), which runs nothing of the process's.
    unsafe {
        libc::write(2, say.as_ptr().cast(), say.len());
        libc::_exit(EXIT_MEMORY)
    }
}

// SAFETY: each call is System's, the count beside it.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        take(l.size());
        unsafe { System.alloc(l) }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        take(l.size());
        unsafe { System.alloc_zeroed(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        USED.fetch_sub(l.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        if new > l.size() {
            take(new - l.size());
        }
        let q = unsafe { System.realloc(p, l, new) };
        if new < l.size() && !q.is_null() {
            USED.fetch_sub(l.size() - new, Ordering::Relaxed);
        }
        q
    }
}

#[global_allocator]
static ALLOC: Counted = Counted;

/// `--memory-mib` and `--cpu-seconds`.
fn limits() -> Option<(usize, Option<u64>)> {
    let (mut memory, mut cpu) = (MEMORY_MIB, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let n: u64 = args.next()?.parse().ok().filter(|&n| n > 0)?;
        match a.as_str() {
            "--memory-mib" => memory = usize::try_from(n).ok()?,
            "--cpu-seconds" => cpu = Some(n),
            _ => return None,
        }
    }
    Some((memory, cpu))
}

fn rlimit(resource: libc::__rlimit_resource_t, most: u64) -> bool {
    let r = libc::rlimit { rlim_cur: most, rlim_max: most };
    // SAFETY: setrlimit(2) of the process's own limit.
    unsafe { libc::setrlimit(resource, &r) == 0 }
}

fn main() -> ExitCode {
    let Some((memory_mib, cpu)) = limits() else {
        eprintln!("bot-lang-compile: the arguments are [--memory-mib N] [--cpu-seconds N]");
        return ExitCode::from(2);
    };
    let memory = memory_mib.saturating_mul(1 << 20);
    let space = memory.saturating_add(STACK).saturating_add(SLACK) as u64;
    if !rlimit(libc::RLIMIT_AS, space) || cpu.is_some_and(|s| !rlimit(libc::RLIMIT_CPU, s)) {
        eprintln!("bot-lang-compile: its limits were not set: {}", std::io::Error::last_os_error());
        return ExitCode::from(2);
    }
    MOST.store(memory, Ordering::Relaxed);
    let mut input = Vec::new();
    if let Err(e) = std::io::stdin().take(INPUT_MOST as u64 + 1).read_to_end(&mut input) {
        eprintln!("bot-lang-compile: the standard input: {e}");
        return ExitCode::from(2);
    }
    let out = if input.len() > INPUT_MOST {
        json!({"errors": [["", 0, 0, format!("The files are more than {INPUT_MOST} bytes.")]]})
    } else {
        let Some((files, entry)) = request(&input) else {
            eprintln!("bot-lang-compile: the request is {{\"files\": {{path: text}}, \"entry\": path}}");
            return ExitCode::from(2);
        };
        drop(input);
        let compile = std::thread::Builder::new().stack_size(STACK).spawn(move || answer(&files, &entry));
        match compile.map(|t| t.join()) {
            Ok(Ok(out)) => out,
            Ok(Err(_)) => return ExitCode::from(2),
            Err(e) => {
                eprintln!("bot-lang-compile: the compile's thread: {e}");
                return ExitCode::from(2);
            }
        }
    };
    let mut stdout = std::io::stdout().lock();
    if stdout.write_all(out.to_string().as_bytes()).and_then(|()| stdout.flush()).is_err() {
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}

fn request(input: &[u8]) -> Option<(Files, String)> {
    let v: Value = serde_json::from_slice(input).ok()?;
    let mut files = Files::new();
    for (k, t) in v.get("files")?.as_object()? {
        files.insert(k.clone(), t.as_str()?.to_owned());
    }
    Some((files, v.get("entry")?.as_str()?.to_owned()))
}

fn answer(files: &Files, entry: &str) -> Value {
    if let Some((path, _)) = files.iter().find(|(_, t)| t.len() > FILE_MOST) {
        return json!({"errors": [[path, 0, 0, format!("The file is more than {FILE_MOST} bytes.")]]});
    }
    let compiled = match bot_lang_compile::compile(files, entry) {
        Ok(c) => c,
        Err(es) => {
            return json!({"errors": es.iter().map(|e| json!([e.file, e.at, e.end, e.message])).collect::<Vec<_>>()});
        }
    };
    let ir = compiled.ir_json();
    let program = match bot_lang::Program::load(&ir) {
        Ok(p) => p,
        Err(e) => return json!({"errors": [[entry, 0, 0, format!("the compiled program does not load: {e}")]]}),
    };
    let used: Vec<Value> = serde_json::from_str::<Value>(&ir)
        .ok()
        .and_then(|v| v.get("files").and_then(Value::as_array).cloned())
        .unwrap_or_default();
    json!({"ir": ir, "interests": program.interests(), "files": used})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_gives_its_ir_interests_and_files_and_a_broken_one_its_errors() {
        let mut files = Files::new();
        files.insert("lib/walk.ts".into(), "export function home(): Action { return bot.walk(120, 650); }\n".into());
        files.insert(
            "main.ts".into(),
            "import { home } from \"./lib/walk\";\nexport const scriptConfig: ScriptConfig = {};\n\
             export function onTick(): Action { return bot.npcs().length > 0 ? idle() : home(); }\n"
                .into(),
        );
        let a = answer(&files, "main.ts");
        assert!(a["ir"].as_str().is_some_and(|ir| bot_lang::Program::load(ir).is_ok()), "{a}");
        assert_eq!(a["files"], json!(["main.ts", "lib/walk.ts"]));
        assert_eq!(a["interests"].as_u64(), Some(u64::from(bot_lang::interest::NPCS)));
        files.insert("main.ts".into(), "export function onTick(): Action { return nope(); }\n".into());
        let e = answer(&files, "main.ts");
        assert!(e["errors"].as_array().is_some_and(|es| !es.is_empty() && es[0][0] == "main.ts"), "{e}");
    }

    fn one(src: &str) -> Value {
        let mut files = Files::new();
        files.insert(
            "main.ts".into(),
            format!("export const scriptConfig: ScriptConfig = {{}};\nexport function onTick(): Action {{ return idle(); }}\n{src}"),
        );
        // On a stack as the compile's, in a test's build.
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || answer(&files, "main.ts"))
            .expect("a thread")
            .join()
            .expect("an answer")
    }

    fn refused(a: &Value) -> &str {
        a["errors"][0][3].as_str().unwrap_or_else(|| panic!("not refused: {a}"))
    }

    #[test]
    fn code_nested_past_the_bound_is_refused_in_its_words_and_brackets_in_text_count_nothing() {
        for deep in [
            format!("const v = {}1{};", "[".repeat(50_000), "]".repeat(50_000)),
            format!("const v = {}1{};", "(".repeat(300), ")".repeat(300)),
            format!("const v = {}1;", "!".repeat(20_000)),
            format!("const v = {}1;", "1+".repeat(20_000)),
            format!("const v = {}1;", "1?1:".repeat(5_000)),
            format!("const v = `{}1{}`;", "${`".repeat(300), "`}".repeat(300)),
        ] {
            assert!(refused(&one(&deep)).contains("nested more than 256 deep"), "{}", &deep[..40]);
        }
        let quoted = format!(
            "const s = \"{}\"; const t = '{}'; // {}\n/* {} */",
            "(".repeat(400),
            "[".repeat(400),
            "{".repeat(400),
            "(".repeat(400)
        );
        assert!(one(&quoted)["ir"].is_string(), "brackets in strings and comments are text");
        let fine = format!("const v = {}1{};", "[".repeat(40), "]".repeat(40));
        assert!(one(&fine)["ir"].is_string());
        let big = format!("const v = \"{}\";", "x".repeat(FILE_MOST));
        assert!(refused(&one(&big)).contains("more than 131072 bytes"));
    }

    #[test]
    fn a_request_reads_its_files_and_entry_alone() {
        assert!(request(b"{\"files\":{\"a.ts\":\"x\"},\"entry\":\"a.ts\"}").is_some());
        assert!(request(b"{\"files\":{\"a.ts\":1},\"entry\":\"a.ts\"}").is_none());
        assert!(request(b"[]").is_none());
    }
}
