//! bot-lang-compile: a script compiled for a hosted bot, as the website asks before it keeps one (docs/hosted-engine.md
//! §12.2). The standard input is `{"files": {path: text}, "entry": path, "api": {path: version}}`; the standard output
//! is `{"ir": text, "interests": n, "files": [path, ...]}`, the program's IR as the engine loads it, what it cares about
//! (bot_lang's `interest`) and the files its code is in, the entry's first; or `{"errors": [[file, at, end, message],
//! ...]}`, each error at its code in UTF-16 units, as the lab's compiler marks them. A request that does not read exits
//! 2.
//!
//! A file `api` names an earlier bot API version of is migrated to the current one first, as the lab's page migrates
//! the files it keeps (`migrate::migrate`, §12.4); a file it does not name is of the current one. Every answer has
//! `"api": API_VERSION` and `"migrated": {path: text}`, each file whose text a migration changed. A file a migration
//! cannot rewrite is left as it is: where the program's code is in one, or the program does not compile, the answer has
//! `"stuck": [[file, version, at, end, message], ...]`, each the version it stays at, and no program. With no `entry`
//! the files are migrated alone: `"stuck"` is then the list, empty or not.
//!
//! A user writes the script, so the compile is bounded whatever it holds:
//! - the request at most `INPUT_MOST` bytes and each file at most `script::FILE_MOST`, past which an error answers it;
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
use bot_lang_compile::script::answer;
use serde_json::{Value, json};

/// The most bytes of a request: a user's files (docs/hosted-engine.md §12.1, 2 MiB) escaped as JSON, with room.
const INPUT_MOST: usize = 8 << 20;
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
        let Some(r) = request(&input) else {
            eprintln!(
                "bot-lang-compile: the request is {{\"files\": {{path: text}}, \"entry\": path, \"api\": {{path: version}}}}"
            );
            return ExitCode::from(2);
        };
        drop(input);
        let compile = std::thread::Builder::new().stack_size(STACK).spawn(move || answer(r.files, r.entry, r.api));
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

/// A request: the files, the entry to compile from (none to migrate alone), and each file's API version named.
struct Request {
    files: Files,
    entry: Option<String>,
    api: Vec<(String, u32)>,
}

fn request(input: &[u8]) -> Option<Request> {
    let v: Value = serde_json::from_slice(input).ok()?;
    let mut files = Files::new();
    for (k, t) in v.get("files")?.as_object()? {
        files.insert(k.clone(), t.as_str()?.to_owned());
    }
    let entry = match v.get("entry") {
        None => None,
        Some(e) => Some(e.as_str()?.to_owned()),
    };
    let mut api = Vec::new();
    if let Some(a) = v.get("api") {
        for (k, n) in a.as_object()? {
            api.push((k.clone(), u32::try_from(n.as_u64()?).ok()?));
        }
    }
    Some(Request { files, entry, api })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_reads_its_files_entry_and_versions_alone() {
        assert!(request(b"{\"files\":{\"a.ts\":\"x\"},\"entry\":\"a.ts\"}").is_some());
        assert!(request(b"{\"files\":{\"a.ts\":\"x\"}}").is_some_and(|r| r.entry.is_none()));
        let r = request(b"{\"files\":{\"a.ts\":\"x\"},\"entry\":\"a.ts\",\"api\":{\"a.ts\":3}}");
        assert_eq!(r.map(|r| r.api), Some(vec![("a.ts".to_owned(), 3)]));
        assert!(request(b"{\"files\":{\"a.ts\":1},\"entry\":\"a.ts\"}").is_none());
        assert!(request(b"{\"files\":{},\"api\":{\"a.ts\":-1}}").is_none());
        assert!(request(b"[]").is_none());
    }
}
