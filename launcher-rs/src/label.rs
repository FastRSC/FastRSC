//! What this machine is called in its user's list of sessions (the launcher's `MachineLabel`, docs/launcher.md §4.3).

pub const MAX: usize = 64;

/// This machine's label, `headless` for the headless commands.
pub fn current(headless: bool) -> String {
    of(&crate::platform::os_name(), crate::platform::host_name().as_deref(), headless)
}

pub fn of(os_name: &str, host: Option<&str>, headless: bool) -> String {
    on(format!("{} launcher{}", system(os_name), if headless { " (headless)" } else { "" }), host)
}

/// The label of a session the bot engine signs in itself (docs/self-hosted-bots.md §8.2): `<system> bot engine on
/// <host>`.
pub fn engine() -> String {
    engine_of(&crate::platform::os_name(), crate::platform::host_name().as_deref())
}

pub fn engine_of(os_name: &str, host: Option<&str>) -> String {
    on(format!("{} bot engine", system(os_name)), host)
}

/// `label` on the host, as much of its name as fits.
fn on(label: String, host: Option<&str>) -> String {
    let max = MAX as i64 - format!("{} on ", label).encode_utf16().count() as i64;
    match clean(host, max) {
        Some(n) => format!("{} on {}", label, n),
        None => label,
    }
}

fn system(os_name: &str) -> String {
    let kept: String = os_name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').collect();
    let name = crate::jstr::strip(&kept).to_string();
    let os = name.to_lowercase();
    if os.starts_with("windows") {
        "Windows".into()
    } else if os.starts_with("mac") {
        "macOS".into()
    } else if os.starts_with("linux") {
        "Linux".into()
    } else if name.is_empty() {
        "Java".into()
    } else {
        crate::jstr::strip(&name.chars().take(32).collect::<String>()).to_string()
    }
}

fn spacing(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || ('\u{1C}'..='\u{1F}').contains(&c)
}

/// `raw` as a label shows it: its first line, its printable characters, each run of spaces one, stripped, at most `max`
/// UTF-16 units, a surrogate pair never split; None for nothing left or a machine not named.
pub fn clean(raw: Option<&str>, max: i64) -> Option<String> {
    let raw = raw?;
    let stripped = crate::jstr::strip(raw);
    let first = stripped.split(['\n', '\r']).next().unwrap_or("");
    let mut b = String::new();
    for c in first.chars() {
        if spacing(c) {
            if !b.is_empty() && !b.ends_with(' ') {
                b.push(' ');
            }
        } else if printable(c) {
            b.push(c);
        }
    }
    let mut s = crate::jstr::strip(&b).to_string();
    let units: Vec<u16> = s.encode_utf16().collect();
    if max >= 0 && units.len() as i64 > max {
        let max = max as usize;
        let end = if max > 0 && (0xD800..0xDC00).contains(&units[max - 1]) { max - 1 } else { max };
        s = crate::jstr::strip(&String::from_utf16_lossy(&units[..end])).to_string();
    }
    let lower = s.to_lowercase();
    if s.is_empty() || lower == "localhost" || lower == "localhost.localdomain" || lower == "(none)" {
        None
    } else {
        Some(s)
    }
}

/// Not a control, format, separator, private-use or unassigned character.
fn printable(c: char) -> bool {
    let u = c as u32;
    if c.is_control() {
        return false;
    }
    if matches!(u, 0x2028 | 0x2029) {
        return false;
    }
    let format = matches!(u,
        0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x890..=0x891 | 0x8E2 | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E
        | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB | 0x110BD | 0x110CD | 0x13430..=0x1343F
        | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F);
    let private = matches!(u, 0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x100000..=0x10FFFD);
    let unassigned = matches!(u, 0xFDD0..=0xFDEF) || (u & 0xFFFE) == 0xFFFE || (0x40000..=0xDFFFF).contains(&u);
    !format && !private && !unassigned
}
