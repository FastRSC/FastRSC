//! The lines the launcher keeps in each client's folder (the launcher's `ClientConfigs`): here the machine token as every
//! account's password, which `token --regenerate` rewrites. Each is one line of the client's own file; every other byte
//! is the user's.

use crate::characters::glob;
use crate::jstr;
use crate::release::Release;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Properties,
    Toml,
    Ini,
}

pub fn toml(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The token as the password of every account file of `form` in `folder`.
pub fn token(form: Option<&str>, folder: &Path, token: &str) -> Result<(), String> {
    let Some(form) = form else { return Ok(()) };
    if !folder.is_dir() {
        return Ok(());
    }
    match form {
        "idlersc" | "apos" | "plutonium" => {
            let dir = folder.join("accounts");
            if !dir.is_dir() {
                return Ok(());
            }
            let ext = if form == "plutonium" { ".toml" } else { ".properties" };
            for f in glob(&dir, ext).map_err(|e| crate::files::message(&e, &dir))? {
                match form {
                    "idlersc" => set(&f, None, "account-password", token, Style::Properties)?,
                    "apos" => set(&f, None, "password", token, Style::Properties)?,
                    _ => set(&f, Some("account"), "pass", &toml(token), Style::Toml)?,
                }
            }
        }
        "rsc-c" => {
            let o = folder.join("options.ini");
            if o.is_file() {
                set(&o, None, "password", token, Style::Ini)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// The token in every client's account files of `release`'s, in their folders in each realm's folder under `folders`.
pub fn token_everywhere(release: Option<&Release>, folders: &Path, t: &str) -> Result<(), String> {
    let Some(release) = release else { return Ok(()) };
    if !folders.is_dir() {
        return Ok(());
    }
    for e in std::fs::read_dir(folders).map_err(|e| crate::files::message(&e, folders))? {
        let e = e.map_err(|e| crate::files::message(&e, folders))?;
        let realm = e.path();
        if !realm.is_dir() {
            continue;
        }
        for c in &release.clients {
            if let Some(folder) = &c.folder {
                token(c.accounts.as_deref(), &realm.join(folder), t)?;
            }
        }
    }
    Ok(())
}

/// `key`'s line in `file` (under `[section]` for a TOML file) made `value`, every other byte kept.
pub fn set(file: &Path, section: Option<&str>, key: &str, value: &str, style: Style) -> Result<(), String> {
    if value.contains('\n') || value.contains('\r') {
        return Err("a setting's value holds a line break".into());
    }
    let before = if file.is_file() {
        Some(crate::files::read_string(file).map_err(|e| crate::files::message(&e, file))?)
    } else {
        None
    };
    let text = set_text(before.as_deref(), section, key, value, style);
    write_private(file, &text)
}

/// The text of a file after `set`.
pub fn set_text(before: Option<&str>, section: Option<&str>, key: &str, value: &str, style: Style) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ends: Vec<String> = Vec::new();
    if let Some(t) = before {
        split(t, &mut lines, &mut ends);
    }
    let eol = ends.iter().find(|e| !e.is_empty()).cloned().unwrap_or_else(|| "\n".into());
    let line = if style == Style::Properties { format!("{}={}", key, value) } else { format!("{} = {}", key, value) };
    let mut in_section: Option<String> = None;
    let mut section_end: i64 = if section.is_none() { lines.len() as i64 } else { -1 };
    let mut done = false;
    for i in 0..lines.len() {
        let l = jstr::strip(&lines[i]).to_string();
        if style == Style::Toml && l.starts_with('[') {
            if section.is_some() && section == in_section.as_deref() && section_end < 0 {
                section_end = i as i64;
            }
            in_section = Some(section_name(&l));
            continue;
        }
        if l.starts_with('#') || l.starts_with(';') || l.starts_with('!') {
            continue;
        }
        let eq = if style == Style::Properties { l.find(['=', ':']) } else { l.find('=') };
        let Some(eq) = eq else { continue };
        if eq == 0 || jstr::lower_root(jstr::strip(&l[..eq])) != jstr::lower_root(key) {
            continue;
        }
        if style == Style::Toml && section != in_section.as_deref() {
            continue;
        }
        if !done {
            lines[i] = line.clone();
            done = true;
        }
    }
    if !done {
        if section.is_some() && section_end < 0 && section != in_section.as_deref() {
            if let Some(last) = lines.last() {
                if !jstr::is_blank(last) {
                    let n = lines.len();
                    add(&mut lines, &mut ends, n, String::new(), &eol);
                }
            }
            let n = lines.len();
            add(&mut lines, &mut ends, n, format!("[{}]", section.expect("section")), &eol);
            let n = lines.len();
            add(&mut lines, &mut ends, n, line, &eol);
        } else {
            let mut at = if section_end < 0 { lines.len() } else { section_end as usize };
            while section.is_some() && at > 0 && jstr::is_blank(&lines[at - 1]) {
                at -= 1;
            }
            add(&mut lines, &mut ends, at, line, &eol);
        }
    }
    let mut text = String::new();
    for i in 0..lines.len() {
        text.push_str(&lines[i]);
        text.push_str(&ends[i]);
    }
    text
}

/// `l.replaceAll("^\\[+|\\]+.*$", "").strip()`.
fn section_name(l: &str) -> String {
    let s = l.trim_start_matches('[');
    let s = match s.find(']') {
        Some(i) if !s[i..].contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']) => &s[..i],
        _ => s,
    };
    jstr::strip(s).to_string()
}

fn split(text: &str, lines: &mut Vec<String>, ends: &mut Vec<String>) {
    let mut start = 0;
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'\n' || c == b'\r' {
            let end = if c == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' { i + 2 } else { i + 1 };
            lines.push(text[start..i].to_string());
            ends.push(text[i..end].to_string());
            start = end;
            i = end;
            continue;
        }
        i += 1;
    }
    if start < text.len() {
        lines.push(text[start..].to_string());
        ends.push(String::new());
    }
}

fn add(lines: &mut Vec<String>, ends: &mut Vec<String>, at: usize, text: String, eol: &str) {
    if at > 0 && ends[at - 1].is_empty() {
        ends[at - 1] = eol.to_string();
    }
    lines.insert(at, text);
    ends.insert(at, eol.to_string());
}

/// `text` over `file` at once, only its owner reading it where the system has modes.
pub fn write_private(file: &Path, text: &str) -> Result<(), String> {
    crate::files::replace(file, text.as_bytes(), ".fastrsc", false).map_err(|e| crate::files::message(&e, file))
}
