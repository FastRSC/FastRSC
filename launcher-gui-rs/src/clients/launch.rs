//! A client started (docs/launcher-tunnel.md §8): its jar on a Java runtime, or its
//! executable, in its folder of the user's (`folder`). It finds the realm's port on this machine and the machine token,
//! its password, in its own files (`configs`), or the token's file by `FASTRSC_TOKEN_FILE`; the website's session token
//! never leaves the launcher.

use super::configs::{self, Setup};
use super::install::{self, sha256};
use super::resolve;
use fastrsc_cli::files;
use fastrsc_cli::release::Client;
use std::path::{Path, PathBuf};

/// The environment variable that names the character a client was started for: the Java client and IdleRSC fill their
/// username box with it and start their Worlds choice from its file (`GET /worlds?character=`).
pub const CHARACTER: &str = "FASTRSC_CHARACTER";

/// The environment variable, `1`, that has a client log in as the `CHARACTER` once, at its start, set by Play alone: the
/// clients then never log in again on their own, so a logout or a dropped connection leaves the login screen. A client
/// started by hand, or from its run script, is not given it.
pub const AUTOLOGIN: &str = "FASTRSC_AUTOLOGIN";

/// The system property that tells a Java client the folder of its user's own files.
pub const FOLDER_PROPERTY: &str = "fastrsc.folder";

/// The folder of a client's own folder that holds its stock scripts' sources.
pub const EXAMPLES: &str = "examples";

/// What `examples` last laid out: a `<sha256> <path>` line a file.
pub const EXAMPLES_MARKER: &str = ".fastrsc-examples";

/// The folder of game data a client of each form reads from its working folder, by its form (`accounts`): the Java
/// client's and IdleRSC's `Cache`, rsc-c's `cache`.
pub fn data(accounts: Option<&str>) -> Option<&'static str> {
    match accounts? {
        "java" | "idlersc" => Some("Cache"),
        "rsc-c" => Some("cache"),
        _ => None,
    }
}

fn io(e: std::io::Error, p: &Path) -> String {
    files::message(&e, p)
}

fn shown(p: &Path) -> String {
    p.display().to_string()
}

/// What a Java client with no runtime for this system says.
pub fn no_runtime(client: &Client) -> String {
    format!("{} has no runtime for this system.", client.name)
}

/// The command that starts `client` installed in `dir`, on `java` for a jar, told its user's `folder` (None for none).
/// An executable `main` names its Windows build without `.exe`, so one name serves every system.
pub fn command(client: &Client, dir: &Path, java: Option<&Path>, folder: Option<&Path>) -> Result<Vec<String>, String> {
    let main = resolve(dir, &client.main);
    if client.main.ends_with(".jar") {
        let java = java.ok_or_else(|| no_runtime(client))?;
        let mut cmd = vec![shown(java)];
        if let Some(f) = folder {
            cmd.push(format!("-D{}={}", FOLDER_PROPERTY, shown(f)));
        }
        cmd.push("-jar".into());
        cmd.push(shown(&main));
        return Ok(cmd);
    }
    let exe = resolve(dir, &format!("{}.exe", client.main));
    Ok(vec![shown(if !main.is_file() && exe.is_file() { &exe } else { &main })])
}

/// The arguments that start `client` for `character`'s account file in `folder`, past the account selector it shows at
/// its start: IdleRSC's `--auto-start --account <file>` and APOS's `--username=<file>`. None for a client of no selector
/// or a character of no file there, as APOS stops at once on a `--username` that names none.
pub fn played(client: &Client, folder: Option<&Path>, character: Option<&str>) -> Result<Vec<String>, String> {
    let (Some(character), Some(folder), Some(accounts)) = (character, folder, client.accounts.as_deref()) else {
        return Ok(Vec::new());
    };
    Ok(match accounts {
        "idlersc" => match configs::account_file(folder, character, ".properties")? {
            Some(a) => vec!["--auto-start".into(), "--account".into(), a],
            None => Vec::new(),
        },
        "apos" => match configs::account_file(folder, character, ".properties")? {
            Some(a) => vec![format!("--username={}", a)],
            None => Vec::new(),
        },
        _ => Vec::new(),
    })
}

/// The script in a client's own folder that runs it: `run-<id>.cmd` on Windows, else `run-<id>.sh`.
pub fn run_script(client: &Client, windows: bool) -> String {
    format!("run-{}{}", client.id, if windows { ".cmd" } else { ".sh" })
}

/// The folder of the user's own files of `client`, installed in `dir` and run on `java` (a jar's), made if it is not
/// there: `<folders>/<folder>`, `folders` a realm's, so that the sessions of a realm share it and those of two never do;
/// with the script that runs the install from it (`run_script`), the script's own folder its user's; the game data a
/// client reads from its working folder, laid out as the examples are; its account files and settings (`configs`), the
/// token as every password and the realm's port as the server; and its stock scripts' sources in `examples/`. Nothing
/// else in it is touched, so a copy of it elsewhere runs as its own.
pub fn folder(
    client: &Client,
    dir: &Path,
    java: Option<&Path>,
    folders: &Path,
    setup: Option<&Setup>,
    windows: bool,
) -> Result<PathBuf, String> {
    let name = client.folder.as_deref().ok_or_else(|| format!("{} has no folder.", client.name))?;
    let folder = folders.join(name);
    std::fs::create_dir_all(&folder).map_err(|e| io(e, &folder))?;
    if let Some(d) = data(client.accounts.as_deref()) {
        examples(&dir.join(d), &folder.join(d))?;
    }
    if let Some(s) = setup {
        configs::write(client.accounts.as_deref(), &folder, dir, s)?;
    }
    if let Some(e) = &client.examples {
        examples(&resolve(dir, e), &folder.join(EXAMPLES))?;
    }
    if let Some(s) = &client.scripts {
        let scripts = resolve(&folder, s);
        std::fs::create_dir_all(&scripts).map_err(|e| io(e, &scripts))?;
    }
    let script = folder.join(run_script(client, windows));
    std::fs::write(&script, script_text(client, dir, java, windows)?).map_err(|e| io(e, &script))?;
    if !windows {
        install::executable(&script)?;
    }
    Ok(folder)
}

/// The text of `run_script`.
pub fn script_text(client: &Client, dir: &Path, java: Option<&Path>, windows: bool) -> Result<String, String> {
    let jar = client.main.ends_with(".jar");
    let program = command(client, dir, java, None)?;
    let header = format!(
        "Written by the FastRSC launcher at each Play: runs {} as installed, its own files this folder's; a copy of the \
         folder elsewhere runs as its own.",
        client.name
    );
    let mut b;
    if windows {
        b = format!("@rem {}\r\n@cd /d \"%~dp0\"\r\n@\"{}\"", header, program[0]);
        if jar {
            b.push_str(&format!(" \"-D{}=%~dp0.\"", FOLDER_PROPERTY));
        }
        for arg in &program[1..] {
            b.push_str(&format!(" \"{}\"", arg));
        }
        b.push_str(" %*\r\n");
    } else {
        b = format!("#!/bin/sh\n# {}\n", header);
        if java.is_some() {
            b.push_str(GNOME_SESSION_UNSET);
        }
        b.push_str(&format!("dir=$(cd \"$(dirname \"$0\")\" && pwd) || exit 1\ncd \"$dir\" && exec {}", shell(&program[0])));
        if jar {
            b.push_str(&format!(" \"-D{}=$dir\"", FOLDER_PROPERTY));
        }
        for arg in &program[1..] {
            b.push(' ');
            b.push_str(&shell(arg));
        }
        b.push_str(" \"$@\"\n");
    }
    Ok(b)
}

fn shell(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}

/// The regular files under `from`, by their paths inside it joined by `/`, and their SHA-256s.
fn listed(from: &Path) -> Result<Vec<(String, String)>, String> {
    fn walk(at: &Path, rel: &str, out: &mut Vec<(String, String)>) -> Result<(), String> {
        let mut list: Vec<_> = std::fs::read_dir(at).map_err(|e| io(e, at))?.flatten().collect();
        list.sort_by_key(|e| e.file_name());
        for e in list {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let r = if rel.is_empty() { name } else { format!("{}/{}", rel, name) };
            let dir = std::fs::symlink_metadata(&p).map(|m| m.is_dir()).unwrap_or(false);
            if dir {
                walk(&p, &r, out)?;
            } else if p.is_file() {
                out.push((r, sha256(&p).map_err(|e| io(e, &p))?));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    if from.is_dir() {
        walk(from, "", &mut out)?;
    }
    out.sort_by(|a, b| fastrsc_cli::jstr::compare_java(&a.0, &b.0));
    Ok(out)
}

/// The files of `from` laid out in `to`, as the release has them, without undoing the user's work: a file there that
/// the last layout wrote and the user has not changed since is replaced, or deleted where the release has dropped it; a
/// file the user changed or added is kept, and one the user changed is not replaced. What was laid out is kept in
/// `EXAMPLES_MARKER`, so a layout as the last one is found at once.
pub fn examples(from: &Path, to: &Path) -> Result<(), String> {
    let now = listed(from)?;
    let marker = to.join(EXAMPLES_MARKER);
    let mut was: Vec<(String, String)> = Vec::new();
    if marker.is_file() {
        for line in files::read_lines(&marker).map_err(|e| io(e, &marker))? {
            if let Some((sha, path)) = line.split_once(' ') {
                match was.iter_mut().find(|(p, _)| p == path) {
                    Some(e) => e.1 = sha.to_string(),
                    None => was.push((path.to_string(), sha.to_string())),
                }
            }
        }
    }
    let was_of = |p: &str| was.iter().find(|(q, _)| q == p).map(|(_, s)| s.as_str());
    if now.len() == was.len() && now.iter().all(|(p, s)| was_of(p) == Some(s.as_str())) {
        return Ok(());
    }
    std::fs::create_dir_all(to).map_err(|e| io(e, to))?;
    let root = files::normalized(to);
    for (path, sha) in &was {
        let f = files::normalized(&resolve(to, path));
        if !now.iter().any(|(p, _)| p == path)
            && f.starts_with(&root)
            && f.is_file()
            && sha256(&f).map_err(|e| io(e, &f))? == *sha
        {
            std::fs::remove_file(&f).map_err(|e| io(e, &f))?;
        }
    }
    for (path, sha) in &now {
        let f = files::normalized(&resolve(to, path));
        if !f.starts_with(&root) {
            continue;
        }
        if f.exists() {
            let has = sha256(&f).map_err(|e| io(e, &f))?;
            if has == *sha || Some(has.as_str()) != was_of(path) {
                continue;
            }
        }
        if let Some(parent) = f.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io(e, parent))?;
        }
        if std::fs::symlink_metadata(&f).is_ok() {
            std::fs::remove_file(&f).map_err(|e| io(e, &f))?;
        }
        let source = resolve(from, path);
        std::fs::copy(&source, &f).map_err(|e| io(e, &f))?;
    }
    let mut b = String::new();
    for (path, sha) in &now {
        b.push_str(&format!("{} {}\n", sha, path));
    }
    std::fs::write(&marker, b).map_err(|e| io(e, &marker))
}

/// `client` installed in `dir` started in `workdir`, detached, nothing on its input: told its user's `folder` (None for
/// none), the machine token's file and the `character` played (`CHARACTER`, `played`), to log in as at once
/// (`AUTOLOGIN`), its output appended to `log`. Its process id.
#[allow(clippy::too_many_arguments)]
/// The variable that makes JDK 27's Swing take the desktop for GNOME, and the program it then asks for GNOME Shell's
/// version.
pub const GNOME_SESSION: &str = "GNOME_DESKTOP_SESSION_ID";
pub const GNOME_SHELL: &str = "/usr/bin/gnome-shell";

/// `drops_gnome_session` in a Java client's run script.
pub const GNOME_SESSION_UNSET: &str = "# Java's GTK look takes a desktop that says GNOME for GNOME Shell (Cinnamon is not).\n\
     [ -x /usr/bin/gnome-shell ] || unset GNOME_DESKTOP_SESSION_ID\n";

/// Whether a Java client's environment goes without `GNOME_SESSION`: on Linux, where it is set and there is no GNOME
/// Shell (Cinnamon sets it, `this-is-deprecated`). JDK 27 takes such a desktop for GNOME (UNIXToolkit.java:111-121),
/// and its GTK look then unboxes the shell's version, null without `gnome-shell` (GTKLookAndFeel.java:1472-1473): the
/// client ends with a NullPointerException before its window opens.
pub fn drops_gnome_session(linux: bool, set: bool, shell: bool) -> bool {
    linux && set && !shell
}

pub fn start(
    client: &Client,
    dir: &Path,
    workdir: &Path,
    java: Option<&Path>,
    folder: Option<&Path>,
    token_file: &Path,
    character: Option<&str>,
    log: &Path,
) -> Result<u32, String> {
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent).map_err(|e| io(e, parent))?;
    }
    let mut cmd = command(client, dir, java, folder)?;
    cmd.extend(played(client, Some(folder.unwrap_or(workdir)), character)?);
    let out = std::fs::OpenOptions::new().create(true).append(true).open(log).map_err(|e| io(e, log))?;
    let err = out.try_clone().map_err(|e| io(e, log))?;
    let mut b = std::process::Command::new(&cmd[0]);
    b.args(&cmd[1..])
        .current_dir(workdir)
        .stdin(std::process::Stdio::null())
        .stdout(out)
        .stderr(err)
        .env(fastrsc_cli::token::ENV, files::absolute(token_file));
    if let Some(c) = character {
        b.env(CHARACTER, c).env(AUTOLOGIN, "1");
    }
    if java.is_some()
        && drops_gnome_session(
            cfg!(target_os = "linux"),
            std::env::var_os(GNOME_SESSION).is_some(),
            Path::new(GNOME_SHELL).exists(),
        )
    {
        b.env_remove(GNOME_SESSION);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        b.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        b.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = b
        .spawn()
        .map_err(|e| format!("Cannot run program \"{}\" (in directory \"{}\"): {}", cmd[0], workdir.display(), e))?;
    let pid = child.id();
    std::thread::Builder::new()
        .name("client-reaper".into())
        .spawn(move || {
            let _ = child.wait();
        })
        .map_err(|e| e.to_string())?;
    Ok(pid)
}
