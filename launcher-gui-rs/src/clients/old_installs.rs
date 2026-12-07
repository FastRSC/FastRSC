//! The installs beside the one a release names removed (docs/launcher.md §6.6): a client's
//! other versions in `clients/<id>/`, a runtime's other builds in `runtimes/`. Only a folder the installer
//! finished (its marker in it) is removed, and none that a running program was started from; anything else there is left
//! as it is.

use super::install::{self, MARKER};
use fastrsc_cli::files;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

/// The name an install is given while it is being removed; one left by a removal that failed goes at the next.
pub const REMOVING: &str = ".removing-";

/// The installs beside `current` whose names `ours` accepts removed, but for those `in_use` holds: each renamed first,
/// so one whose files are open (which Windows refuses to rename) stays whole. A name starting with a dot (an install
/// being made) is never one. The ones removed.
pub fn remove(
    current: &Path,
    ours: &dyn Fn(&str) -> bool,
    in_use: &dyn Fn(&Path) -> bool,
) -> std::io::Result<Vec<PathBuf>> {
    let current = files::normalized(current);
    let parent = current.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(&parent)?.map(|e| e.map(|e| e.path())).collect::<Result<_, _>>()?;
    entries.sort();
    let mut removed = Vec::new();
    for p in entries {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dir = std::fs::symlink_metadata(&p).map(|m| m.is_dir()).unwrap_or(false);
        if name.starts_with(REMOVING) && dir {
            let _ = install::delete(&p);
            continue;
        }
        let finished = std::fs::symlink_metadata(p.join(MARKER)).map(|m| m.is_file()).unwrap_or(false);
        if name.starts_with('.') || p == current || !ours(&name) || !dir || !finished || in_use(&p) {
            continue;
        }
        let doomed = parent.join(format!("{}{}", REMOVING, name));
        if std::fs::rename(&p, &doomed).is_err() {
            continue;
        }
        // What is left keeps its name, and the next removal tries again.
        let _ = install::delete(&doomed);
        removed.push(p);
    }
    Ok(removed)
}

/// Whether a process this one can see, itself among them, was started from a folder: its program or one of its
/// arguments (a jar's path, a `-D` naming a folder) lies inside it. The processes are read once, at the first question.
#[derive(Default)]
pub struct Running {
    seen: OnceCell<Vec<String>>,
}

impl Running {
    pub fn new() -> Running {
        Running::default()
    }

    pub fn test(&self, dir: &Path) -> bool {
        let seen = self.seen.get_or_init(processes);
        let mut forms = vec![files::normalized(dir).display().to_string()];
        if let Ok(real) = std::fs::canonicalize(dir) {
            forms.push(real.display().to_string());
        }
        seen.iter().any(|s| forms.iter().any(|f| inside(s, f)))
    }
}

/// Whether `text` names `dir` or a path inside it.
pub fn inside(text: &str, dir: &str) -> bool {
    if dir.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(i) = text[from..].find(dir) {
        let end = from + i + dir.len();
        if end == text.len() || matches!(text.as_bytes()[end], b'/' | b'\\') {
            return true;
        }
        from += i + text[from + i..].chars().next().map(char::len_utf8).unwrap_or(1);
    }
    false
}

/// Each process's program and arguments, this one's among them.
fn processes() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(me) = std::env::current_exe() {
        out.push(me.display().to_string());
    }
    out.extend(std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()));
    out.extend(others());
    out
}

/// Linux's: each process's executable and its arguments, as `/proc` shows them to this user.
#[cfg(target_os = "linux")]
fn others() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(d) = std::fs::read_dir("/proc") else { return out };
    for e in d.flatten() {
        let p = e.path();
        if !e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(exe) = std::fs::read_link(p.join("exe")) {
            out.push(exe.display().to_string());
        }
        if let Ok(cmdline) = std::fs::read(p.join("cmdline")) {
            out.extend(
                cmdline
                    .split(|b| *b == 0)
                    .skip(1)
                    .filter(|a| !a.is_empty())
                    .map(|a| String::from_utf8_lossy(a).into_owned()),
            );
        }
    }
    out
}

/// macOS's: each process's command line, as `ps` prints it.
#[cfg(target_os = "macos")]
fn others() -> Vec<String> {
    match std::process::Command::new("/bin/ps").args(["-axww", "-o", "command="]).output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect(),
        Err(_) => Vec::new(),
    }
}

/// Windows': each process's program; a folder with a file open in it is kept by Windows' refusal to rename it.
#[cfg(windows)]
fn others() -> Vec<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                if !h.is_null() {
                    let mut buf = vec![0u16; 32768];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0 {
                        out.push(String::from_utf16_lossy(&buf[..len as usize]));
                    }
                    CloseHandle(h);
                }
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    out
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn others() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "fastrsc-gui-test-{}-{}-{}",
            name,
            std::process::id(),
            files::random_u64()
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn install(at: &Path) -> PathBuf {
        fs::create_dir_all(at.join("bin")).unwrap();
        fs::write(at.join("bin/java"), "a program").unwrap();
        fs::write(at.join(MARKER), "ab\n").unwrap();
        at.to_path_buf()
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut n: Vec<String> =
            fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        n.sort();
        n
    }

    fn build(n: &str) -> bool {
        n.len() == 19
            && n.starts_with("jdk-27-")
            && n[7..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }

    #[test]
    fn a_runtimes_other_builds_go_and_everything_else_stays() {
        let dir = temp("old-runtimes");
        let runtimes = dir.join("runtimes");
        let current = install(&runtimes.join("jdk-27-452cf99722c5"));
        install(&runtimes.join("jdk-27-f0677bf83569"));
        install(&runtimes.join("jdk-27-eb9de85c5566"));
        let running = install(&runtimes.join("jdk-27-321984e16b69"));
        install(&runtimes.join("jdk-28-0123456789ab"));
        install(&runtimes.join(".install123"));
        fs::create_dir_all(runtimes.join("jdk-27-aaaaaaaaaaaa")).unwrap();
        fs::create_dir_all(runtimes.join("notes")).unwrap();
        fs::write(runtimes.join("jdk-27-bbbbbbbbbbbb"), "a file").unwrap();
        fs::create_dir_all(runtimes.join(format!("{}jdk-27-cccccccccccc/lib", REMOVING))).unwrap();

        let removed = remove(&current, &build, &|p| p == running).unwrap();

        assert_eq!(removed, vec![runtimes.join("jdk-27-eb9de85c5566"), runtimes.join("jdk-27-f0677bf83569")]);
        assert_eq!(
            names(&runtimes),
            vec![
                ".install123",
                "jdk-27-321984e16b69",
                "jdk-27-452cf99722c5",
                "jdk-27-aaaaaaaaaaaa",
                "jdk-27-bbbbbbbbbbbb",
                "jdk-28-0123456789ab",
                "notes"
            ],
            "the current, the running one, another runtime's, one being made, one never finished, and what is not an \
             install stay; a removal left half done goes"
        );
        assert!(current.join("bin/java").is_file());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_clients_other_versions_go_but_not_another_clients() {
        let dir = temp("old-clients");
        let clients = dir.join("clients");
        let current = install(&clients.join("apos/v0.2.0"));
        install(&clients.join("apos/v0.1.3"));
        install(&clients.join("apos/v0.1.4"));
        install(&clients.join("idlersc/v0.1.4"));

        remove(&current, &|_| true, &|_| false).unwrap();

        assert_eq!(names(&clients.join("apos")), vec!["v0.2.0"]);
        assert_eq!(names(&clients.join("idlersc")), vec!["v0.1.4"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_a_running_program_was_started_from_is_in_use() {
        let dir = temp("old-running");
        let used = install(&dir.join("clients/java/v0.1.4"));
        let unused = install(&dir.join("clients/java/v0.1.3"));
        let sibling = install(&dir.join("clients/java/v0.1.4x"));
        let jar = used.join("Open_RSC_Client.jar").display().to_string();
        let mut p = std::process::Command::new("sh")
            .args(["-c", "sleep 60; exit 0", &jar])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !Running::new().test(&used) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let running = Running::new();
        assert!(running.test(&used), "an argument inside it");
        assert!(!running.test(&unused));
        assert!(!running.test(&sibling), "a name it starts with is not a folder it is in");
        let own = std::env::current_exe().unwrap();
        assert!(Running::new().test(own.parent().unwrap()), "this process's own program");
        let _ = p.kill();
        let _ = p.wait();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_path_is_inside_a_folder_only_at_a_separator() {
        assert!(inside("/d/runtimes/jdk-27-a/bin/java", "/d/runtimes/jdk-27-a"));
        assert!(inside("-Dx=C:\\d\\clients\\java\\v1\\a.jar", "C:\\d\\clients\\java\\v1"));
        assert!(inside("/d/clients/java/v1", "/d/clients/java/v1"));
        assert!(!inside("/d/clients/java/v10/a.jar", "/d/clients/java/v1"));
        assert!(inside("/d/clients/java/v10/a.jar /d/clients/java/v1/b.jar", "/d/clients/java/v1"), "a later mention");
    }
}
