//! Start at login (docs/launcher.md §6.10): the entry each system starts the window from at the user's login, with
//! `--hidden`, built and read back here; the window's `login` writes it. An XDG autostart entry on Linux, a LaunchAgent
//! on macOS, the `Run` key's value on Windows; inside the Flatpak the Background portal writes the entry. An entry naming
//! a program that is gone (the app moved) is pointed at the program that finds it at its start.

use std::path::{Path, PathBuf};

/// The entry's name: the desktop's id for the launcher.
pub const ID: &str = crate::package::FLATPAK_ID;
/// The window's option to start in the tray.
pub const HIDDEN: &str = "--hidden";
/// Windows' key of the programs started at the user's login, under `HKEY_CURRENT_USER`, and the launcher's value in it.
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_NAME: &str = "FastRSC";
/// Where Task Manager's Startup apps keeps a `Run` value turned off, by the same name.
pub const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// The Flatpak's command (`tools/launcher/flatpak`), which the portal's entry runs.
pub const FLATPAK_COMMAND: &str = "fastrsc-launcher";

/// `$XDG_CONFIG_HOME`, else `~/.config`.
pub fn config_home(env: &dyn Fn(&str) -> Option<String>, home: &Path) -> PathBuf {
    env("XDG_CONFIG_HOME")
        .filter(|c| !crate::jstr::is_blank(c) && Path::new(c).is_absolute())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
}

/// The XDG autostart entry, in the config home's `autostart/`; the portal writes the Flatpak's by the same name.
pub fn autostart_file(config_home: &Path) -> PathBuf {
    config_home.join("autostart").join(format!("{}.desktop", ID))
}

/// The LaunchAgent, in `~/Library/LaunchAgents`.
pub fn launch_agent_file(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents").join(format!("{}.plist", ID))
}

/// One argument of a desktop entry's `Exec`, quoted: `"`, `` ` ``, `$` and `\` escaped by a backslash, `%` doubled.
fn exec_arg(a: &str) -> String {
    let mut s = String::from("\"");
    for c in a.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                s.push('\\');
                s.push(c);
            }
            '%' => s.push_str("%%"),
            _ => s.push(c),
        }
    }
    s.push('"');
    s
}

/// A desktop entry's string value escaped: `\`, newline, tab and carriage return.
fn escape_value(v: &str) -> String {
    let mut s = String::new();
    for c in v.chars() {
        match c {
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\t' => s.push_str("\\t"),
            '\r' => s.push_str("\\r"),
            _ => s.push(c),
        }
    }
    s
}

fn unescape_value(v: &str) -> String {
    let mut s = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            s.push(c);
            continue;
        }
        match it.next() {
            Some('s') => s.push(' '),
            Some('n') => s.push('\n'),
            Some('t') => s.push('\t'),
            Some('r') => s.push('\r'),
            Some(o) => s.push(o),
            None => s.push('\\'),
        }
    }
    s
}

/// The XDG autostart entry that starts `program` in the tray.
pub fn desktop_entry(program: &Path) -> String {
    let exec = format!("{} {}", exec_arg(&program.to_string_lossy()), HIDDEN);
    format!(
        "[Desktop Entry]\nType=Application\nName=FastRSC\nExec={}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        escape_value(&exec)
    )
}

/// The arguments of an `Exec` value, unescaped and unquoted; `%%` is `%`.
fn exec_args(exec: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    let mut quoted = false;
    let mut it = exec.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.get_or_insert_with(String::new);
            }
            '\\' if quoted => {
                if let Some(n) = it.next() {
                    cur.get_or_insert_with(String::new).push(n);
                }
            }
            '%' if it.peek() == Some(&'%') => {
                it.next();
                cur.get_or_insert_with(String::new).push('%');
            }
            c if c.is_whitespace() && !quoted => {
                if let Some(a) = cur.take() {
                    out.push(a);
                }
            }
            c => cur.get_or_insert_with(String::new).push(c),
        }
    }
    out.extend(cur);
    out
}

/// The program an autostart entry starts at login; None where it starts nothing: no `Exec`, or turned off (`Hidden`,
/// GNOME's `X-GNOME-Autostart-enabled`).
pub fn desktop_entry_program(text: &str) -> Option<PathBuf> {
    let mut group = false;
    let mut exec = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            group = line == "[Desktop Entry]";
            continue;
        }
        if !group {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = unescape_value(v.trim());
        match k.trim() {
            "Exec" => exec = Some(v),
            "Hidden" if v == "true" => return None,
            "X-GNOME-Autostart-enabled" if v == "false" => return None,
            _ => {}
        }
    }
    exec_args(&exec?).into_iter().next().map(PathBuf::from)
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn unxml(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The LaunchAgent that starts `program` in the tray at login, in the user's graphical session. Its processes outlive
/// it: the launcher's successor after an update, and the clients it starts.
pub fn launch_agent(program: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{}</string>
		<string>{}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>AbandonProcessGroup</key>
	<true/>
	<key>LimitLoadToSessionType</key>
	<string>Aqua</string>
	<key>ProcessType</key>
	<string>Interactive</string>
</dict>
</plist>
"#,
        ID,
        xml(&program.to_string_lossy()),
        HIDDEN
    )
}

/// The program a LaunchAgent starts: its `ProgramArguments`' first; None for none, or one turned off (`Disabled`).
pub fn launch_agent_program(text: &str) -> Option<PathBuf> {
    fn after<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
        s.trim_start().strip_prefix(tag)
    }
    if let Some(at) = text.find("<key>Disabled</key>") {
        if after(&text[at + "<key>Disabled</key>".len()..], "<true/>").is_some() {
            return None;
        }
    }
    let at = text.find("<key>ProgramArguments</key>")? + "<key>ProgramArguments</key>".len();
    let first = after(after(&text[at..], "<array>")?, "<string>")?;
    Some(PathBuf::from(unxml(&first[..first.find("</string>")?])))
}

/// The `Run` key's value that starts `program` in the tray.
pub fn run_value(program: &Path) -> String {
    format!("\"{}\" {}", program.to_string_lossy(), HIDDEN)
}

/// The program a `Run` value starts: the quoted path, or the value up to its first space.
pub fn run_value_program(v: &str) -> Option<PathBuf> {
    let v = v.trim();
    let p = match v.strip_prefix('"') {
        Some(r) => &r[..r.find('"')?],
        None => v.split(' ').next()?,
    };
    (!p.is_empty()).then(|| PathBuf::from(p))
}

/// Whether Task Manager leaves a `Run` value on, from its `StartupApproved` value: none, or a first byte that is even.
pub fn approved(v: Option<&[u8]>) -> bool {
    v.and_then(|b| b.first()).is_none_or(|b| b & 1 == 0)
}

/// A macOS app run where it was downloaded, quarantined: the system runs it from a random read-only copy
/// (`/private/var/folders/…/AppTranslocation/…`), which is gone after it ends.
pub fn translocated(program: &Path) -> bool {
    program.components().any(|c| c.as_os_str() == "AppTranslocation")
}

/// Two programs the same: their paths canonical where they exist, without case on Windows.
pub fn same_program(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let c = std::fs::canonicalize(p).unwrap_or_else(|_| crate::files::normalized(p));
        let s = c.to_string_lossy().into_owned();
        let s = s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s);
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    norm(a) == norm(b)
}

/// What the start does with an entry it finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Left as it is: this program's, or another copy's that is still there.
    Keep,
    /// Pointed at this program: the one it names is gone.
    Point,
    /// Removed: the one it names is gone, and this one cannot be pointed at.
    Remove,
}

/// What the start does with an entry naming `entry`, run from `own`; `exists` says whether a program is there.
pub fn fix(entry: &Path, own: &Path, exists: &dyn Fn(&Path) -> bool) -> Fix {
    if same_program(entry, own) || exists(entry) {
        Fix::Keep
    } else if translocated(own) {
        Fix::Remove
    } else {
        Fix::Point
    }
}

/// The entry kept in a file: the XDG autostart entry or the LaunchAgent.
#[derive(Clone, Debug, PartialEq)]
pub enum FileEntry {
    Autostart(PathBuf),
    LaunchAgent(PathBuf),
}

impl FileEntry {
    pub fn file(&self) -> &Path {
        match self {
            FileEntry::Autostart(f) | FileEntry::LaunchAgent(f) => f,
        }
    }

    fn text(&self, program: &Path) -> String {
        match self {
            FileEntry::Autostart(_) => desktop_entry(program),
            FileEntry::LaunchAgent(_) => launch_agent(program),
        }
    }

    /// The program the entry starts at login; None where there is no entry, or it starts nothing.
    pub fn program(&self) -> Option<PathBuf> {
        let text = std::fs::read_to_string(self.file()).ok()?;
        match self {
            FileEntry::Autostart(_) => desktop_entry_program(&text),
            FileEntry::LaunchAgent(_) => launch_agent_program(&text),
        }
    }

    /// Whether the entry starts `own` at login.
    pub fn starts(&self, own: &Path) -> bool {
        self.program().is_some_and(|p| same_program(&p, own))
    }

    /// The entry written to start `program`.
    pub fn write(&self, program: &Path) -> Result<(), String> {
        let f = self.file();
        crate::files::replace(f, self.text(program).as_bytes(), &format!(".{}", ID), false)
            .map_err(|e| crate::files::message(&e, f))
    }

    /// The entry removed; none is no failure.
    pub fn remove(&self) -> Result<(), String> {
        match std::fs::remove_file(self.file()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(crate::files::message(&e, self.file())),
            _ => Ok(()),
        }
    }

    /// The start's check, from `own`: an entry naming a program that is gone pointed at `own`, or removed.
    pub fn check(&self, own: &Path) -> Result<Fix, String> {
        let Some(p) = self.program() else { return Ok(Fix::Keep) };
        let f = fix(&p, own, &|p| p.exists());
        match f {
            Fix::Keep => {}
            Fix::Point => self.write(own)?,
            Fix::Remove => self.remove()?,
        }
        Ok(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fastrsc-login-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_entries_are_where_each_system_reads_them() {
        let home = Path::new("/var/ann");
        assert_eq!(config_home(&|_| None, home), Path::new("/var/ann/.config"));
        assert_eq!(config_home(&|_| Some("/x/cfg".into()), home), Path::new("/x/cfg"));
        assert_eq!(config_home(&|_| Some("rel".into()), home), Path::new("/var/ann/.config"));
        assert_eq!(
            autostart_file(Path::new("/var/ann/.config")),
            Path::new("/var/ann/.config/autostart/io.github.fastrsc.Launcher.desktop")
        );
        assert_eq!(
            launch_agent_file(Path::new("/Users/ann")),
            Path::new("/Users/ann/Library/LaunchAgents/io.github.fastrsc.Launcher.plist")
        );
    }

    #[test]
    fn the_desktop_entry_starts_the_program_hidden_whatever_its_path() {
        assert_eq!(
            desktop_entry(Path::new("/opt/fast rsc/FastRSC")),
            "[Desktop Entry]\nType=Application\nName=FastRSC\nExec=\"/opt/fast rsc/FastRSC\" --hidden\nTerminal=false\n\
             X-GNOME-Autostart-enabled=true\n"
        );
        // A backslash is four in the file: the quoting's escape, then the string's.
        let odd = Path::new("/opt/a\\b/\"q\" $HOME `x` 100%/F\tR");
        let e = desktop_entry(odd);
        assert!(e.contains(r#"Exec="/opt/a\\\\b/\\"q\\" \\$HOME \\`x\\` 100%%/F\tR" --hidden"#), "{}", e);
        assert_eq!(desktop_entry_program(&e).as_deref(), Some(odd));
        assert_eq!(
            desktop_entry_program(&desktop_entry(Path::new("/p/FastRSC"))).as_deref(),
            Some(Path::new("/p/FastRSC"))
        );
    }

    #[test]
    fn a_desktop_entry_turned_off_starts_nothing() {
        let e = desktop_entry(Path::new("/p/FastRSC"));
        assert_eq!(desktop_entry_program(&format!("{}Hidden=true\n", e)), None);
        assert_eq!(desktop_entry_program(&e.replace("enabled=true", "enabled=false")), None);
        assert_eq!(desktop_entry_program("[Desktop Entry]\nName=FastRSC\n"), None);
        assert_eq!(desktop_entry_program("[Other]\nExec=/p/x\n"), None);
        // The portal's entry for the Flatpak.
        let portal = "[Desktop Entry]\nType=Application\nName=io.github.fastrsc.Launcher\n\
                      Exec=flatpak run --command=fastrsc-launcher io.github.fastrsc.Launcher --hidden\nX-Flatpak=io.github.fastrsc.Launcher\n";
        assert_eq!(desktop_entry_program(portal).as_deref(), Some(Path::new("flatpak")));
        assert_eq!(
            desktop_entry_program("[Desktop Entry]\nExec=/usr/bin/x %U\n").as_deref(),
            Some(Path::new("/usr/bin/x"))
        );
    }

    #[test]
    fn the_launch_agent_runs_the_apps_program_hidden_and_outlives_nothing_it_starts() {
        let p = Path::new("/Users/ann/Apps & Games/<Fast>RSC.app/Contents/MacOS/FastRSC");
        let a = launch_agent(p);
        assert!(a.contains("<string>/Users/ann/Apps &amp; Games/&lt;Fast&gt;RSC.app/Contents/MacOS/FastRSC</string>"));
        assert!(a.contains("<key>Label</key>\n\t<string>io.github.fastrsc.Launcher</string>"));
        assert!(a.contains("\t\t<string>--hidden</string>"));
        assert!(a.contains("<key>RunAtLoad</key>\n\t<true/>"));
        assert!(a.contains("<key>AbandonProcessGroup</key>\n\t<true/>"));
        assert_eq!(launch_agent_program(&a).as_deref(), Some(p));
        let off = a.replace("<key>RunAtLoad</key>", "<key>Disabled</key>\n\t<true/>\n\t<key>RunAtLoad</key>");
        assert_eq!(launch_agent_program(&off), None);
        assert_eq!(launch_agent_program("<plist><dict><key>Label</key><string>x</string></dict></plist>"), None);
    }

    #[test]
    fn the_run_value_quotes_the_program() {
        let p = Path::new(r"C:\Users\Ann Lee\AppData\Local\fastrsc-launcher\FastRSC.exe");
        let v = run_value(p);
        assert_eq!(v, r#""C:\Users\Ann Lee\AppData\Local\fastrsc-launcher\FastRSC.exe" --hidden"#);
        assert_eq!(run_value_program(&v).as_deref(), Some(p));
        assert_eq!(run_value_program(r"C:\x\FastRSC.exe --hidden").as_deref(), Some(Path::new(r"C:\x\FastRSC.exe")));
        assert_eq!(run_value_program(r#""C:\x"#), None);
        assert_eq!(run_value_program(""), None);
        assert!(approved(None));
        assert!(approved(Some(&[2, 0, 0, 0])));
        assert!(approved(Some(&[6, 0])));
        assert!(!approved(Some(&[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8])));
        assert!(approved(Some(&[])));
    }

    #[test]
    fn an_entry_naming_a_program_that_is_gone_follows_this_one() {
        let d = temp("fix");
        let own = d.join("Applications/FastRSC.app/Contents/MacOS/FastRSC");
        let other = d.join("Downloads/FastRSC.app/Contents/MacOS/FastRSC");
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, "").unwrap();
        assert_eq!(fix(&own, &own, &|p| p.exists()), Fix::Keep);
        assert_eq!(fix(&other, &own, &|p| p.exists()), Fix::Point, "the app moved");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::write(&other, "").unwrap();
        assert_eq!(fix(&other, &own, &|p| p.exists()), Fix::Keep, "another copy's");
        let moved = Path::new("/private/var/folders/x/T/AppTranslocation/0A1B/d/FastRSC.app/Contents/MacOS/FastRSC");
        assert!(translocated(moved));
        assert!(!translocated(&own));
        assert_eq!(fix(&d.join("gone"), moved, &|p| p.exists()), Fix::Remove);
        assert_eq!(fix(&other, moved, &|p| p.exists()), Fix::Keep);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_start_points_a_stale_entry_at_itself() {
        let d = temp("check");
        let own = d.join("new/FastRSC");
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, "").unwrap();
        for e in [FileEntry::Autostart(autostart_file(&d.join("cfg"))), FileEntry::LaunchAgent(launch_agent_file(&d))] {
            assert_eq!(e.program(), None);
            assert!(!e.starts(&own));
            assert_eq!(e.check(&own), Ok(Fix::Keep), "no entry, none made");
            assert!(!e.file().exists());
            e.write(&d.join("old/FastRSC")).unwrap();
            assert_eq!(e.check(&own), Ok(Fix::Point));
            assert!(e.starts(&own), "{:?}", e.program());
            assert_eq!(e.check(&own), Ok(Fix::Keep));
            e.remove().unwrap();
            e.remove().unwrap();
            assert!(!e.file().exists());
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
