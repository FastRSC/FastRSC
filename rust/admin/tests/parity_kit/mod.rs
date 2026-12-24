//! What the admin parity tests share: the Java side run on the server's jar, every table's rows and the statements
//! each side sent, read as rust/backbone/tests/store_rest_parity.rs reads them, and the masking of the values each
//! side draws at random (tokens, session ids, codes, handles, bcrypt hashes) and of the database's clock, so the two
//! runs compare line by line.

#![allow(dead_code)]

use fastrsc_backbone::database::Database;
use fastrsc_backbone::rows;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::Command;

/// The deployment's jar, which holds the server's and the website exports' (`Accounts`' constructor names a PGP key):
/// `FASTRSC_DEPLOYMENT_JAR`, else the `fastrsc-deployment.jar` beside the server's.
pub fn deployment_jar(server: &Path) -> std::path::PathBuf {
    std::env::var("FASTRSC_DEPLOYMENT_JAR")
        .map_or_else(|_| server.with_file_name("fastrsc-deployment.jar"), std::path::PathBuf::from)
}

/// Runs `source` (a file of tests/parity) on `jar` with `args`; its standard output.
pub fn java_side(java: &Path, jar: &Path, source: &str, args: &[&str]) -> Result<String, String> {
    let path = format!("{}/tests/parity/{source}", env!("CARGO_MANIFEST_DIR"));
    let ran = Command::new(java)
        .arg("-Duser.timezone=UTC")
        .arg("-cp")
        .arg(jar)
        .arg(&path)
        .args(args)
        .output()
        .map_err(|e| format!("java did not start: {e}"))?;
    let out = String::from_utf8_lossy(&ran.stdout).into_owned();
    if ran.status.success() {
        Ok(out)
    } else {
        Err(format!("{source} {args:?} failed:\n{out}\n{}", String::from_utf8_lossy(&ran.stderr)))
    }
}

/// Every table's rows, each line `table<TAB>row`, after a line naming the table's columns.
pub fn rows_of(db: &Database, without: &[(&str, &str)]) -> Vec<String> {
    let mut out = Vec::new();
    for table in rows::tables_text(db, without).expect("the rows read") {
        out.push(format!("{} ({})", table.name, table.columns.join(",")));
        out.extend(table.lines.into_iter().map(|l| format!("{}\t{l}", table.name)));
    }
    out
}

/// The first line that differs between `java` and `rust`, as text for a failure.
pub fn first_difference(what: &str, java: &[String], rust: &[String]) -> Option<String> {
    for i in 0..java.len().max(rust.len()) {
        let (j, r) = (java.get(i), rust.get(i));
        if j != r {
            return Some(format!(
                "{what}: line {} of {} (java) and {} (rust) differs:\n  java: {}\n  rust: {}",
                i + 1,
                java.len(),
                rust.len(),
                j.map_or("<end>", |s| s.as_str()),
                r.map_or("<end>", |s| s.as_str())
            ));
        }
    }
    None
}

// ---- the statements ----

/// A statement the server logged: the connection's application name, the text, and its parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    pub application: String,
    pub text: String,
    pub parameters: Vec<String>,
}

/// A logged parameter's text as either driver's sending reads back: a boolean, a number and an array's elements
/// each in one form, whichever of the text and the binary format carried it.
fn canonical(value: &str) -> String {
    if value.starts_with('{') && value.ends_with('}') {
        return format!(
            "{{{}}}",
            elements(&value[1..value.len() - 1]).iter().map(|e| canonical(e)).collect::<Vec<_>>().join(",")
        );
    }
    match value {
        "TRUE" | "true" | "t" | "1" => return "t|1".to_string(),
        "FALSE" | "false" | "f" | "0" => return "f|0".to_string(),
        _ => {}
    }
    if value.contains('.')
        && let Ok(number) = value.parse::<f64>()
    {
        return format!("{number}");
    }
    value.to_string()
}

/// An array literal's elements, their quotes taken off: the JDBC driver quotes where the server's own text does not.
fn elements(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut element = String::new();
    let mut any = false;
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                any = true;
                while let Some(quoted) = chars.next() {
                    match quoted {
                        '\\' => element.extend(chars.next()),
                        '"' => break,
                        other => element.push(other),
                    }
                }
            }
            ',' => {
                out.push(std::mem::take(&mut element));
                any = false;
            }
            other => {
                any = true;
                element.push(other);
            }
        }
    }
    if any || !out.is_empty() {
        out.push(element);
    }
    out
}

/// `Parameters: $1 = 'a', $2 = NULL` as each parameter's canonical text.
fn parameters(detail: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = detail;
    while let Some(at) = rest.find(" = ") {
        rest = &rest[at + 3..];
        if let Some(quoted) = rest.strip_prefix('\'') {
            let mut value = String::new();
            let mut chars = quoted.char_indices();
            let mut end = quoted.len();
            while let Some((i, ch)) = chars.next() {
                if ch == '\'' {
                    if quoted[i + 1..].starts_with('\'') {
                        value.push('\'');
                        chars.next();
                    } else {
                        end = i + 1;
                        break;
                    }
                } else {
                    value.push(ch);
                }
            }
            out.push(canonical(&value));
            rest = &quoted[end..];
        } else {
            out.push("NULL".to_string());
        }
    }
    out
}

/// The statements the server logged on `database`, in order.
pub fn statements(log: &str, database: &str) -> Vec<Statement> {
    let mut records: Vec<(String, String, String)> = Vec::new();
    for line in log.lines() {
        let fields: Vec<&str> = line.splitn(5, '|').collect();
        if fields.len() == 5 && fields[0].is_empty() && fields[1].chars().all(|c| c.is_ascii_digit()) {
            records.push((fields[2].to_string(), fields[3].to_string(), fields[4].trim_start().to_string()));
        } else if let Some(last) = records.last_mut() {
            last.2.push('\n');
            last.2.push_str(line.trim_start_matches('\t'));
        }
    }
    let mut out: Vec<Statement> = Vec::new();
    for (db, application, message) in records {
        if db != database {
            continue;
        }
        if let Some(statement) = message.strip_prefix("LOG:  ") {
            let text = if let Some(simple) = statement.strip_prefix("statement: ") {
                simple
            } else if let Some(executed) = statement.strip_prefix("execute ") {
                executed.split_once(": ").map_or("", |named| named.1)
            } else {
                continue;
            };
            out.push(Statement { application, text: text.to_string(), parameters: Vec::new() });
        } else if let Some(detail) = message.strip_prefix("DETAIL:  ")
            && let Some(bound) = detail.strip_prefix("Parameters: ").or_else(|| detail.strip_prefix("parameters: "))
            && let Some(last) = out.last_mut()
        {
            last.parameters = parameters(bound);
        }
    }
    out
}

/// The statements the drivers and their pools send themselves at a connection's start and when one is lent, and the
/// test's own connection's: none of them compared.
pub fn ours(s: &Statement) -> bool {
    !s.text.is_empty()
        && s.text != "SHOW TRANSACTION ISOLATION LEVEL"
        && !s.text.starts_with("SET extra_float_digits")
        && !s.text.starts_with("SET application_name")
        && s.application != "fastrsc test"
}

// ---- the masks ----

/// The values one run drew at random, each to stand in as `<r1>`, `<r2>`… in the order they were drawn, as the
/// text itself, its SHA-256 (how a token is kept) and its UTF-8 bytes (in a message's body), in hexadecimal.
pub struct Masks {
    forms: Vec<(String, String)>,
}

impl Masks {
    /// The random values among `answers`' words, then `more` (read from the database: user and session handles), in
    /// order: a 43-character base64url token or code, a 32-character hexadecimal session id or handle, a 20-character
    /// alphanumeric login token, an 8-letter user code.
    pub fn of(answers: &[String], more: &[String]) -> Masks {
        let mut values: Vec<String> = Vec::new();
        for line in answers {
            for word in line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')) {
                if random(word) && !values.iter().any(|v| v == word) {
                    values.push(word.to_string());
                }
            }
        }
        for v in more {
            let kept_digest = values.iter().any(|known| hex(&Sha256::digest(known.as_bytes())) == *v);
            if !values.contains(v) && !kept_digest {
                values.push(v.clone());
            }
        }
        let mut forms = Vec::new();
        for (i, v) in values.iter().enumerate() {
            let at = format!("<r{}>", i + 1);
            let digest = Sha256::digest(v.as_bytes());
            forms.push((hex(&digest), format!("{at}#sha256")));
            // `MapSession.key`: a session id's key on the bus, base64url of its digest's first 12 bytes.
            let key = base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, &digest[..12]);
            forms.push((hex(key.as_bytes()), format!("{at}#key-bytes")));
            forms.push((key, format!("{at}#key")));
            forms.push((hex(v.as_bytes()), format!("{at}#bytes")));
            if v.len() == 9 && v.as_bytes()[4] == b'-' {
                let plain = v.replace('-', "");
                forms.push((hex(plain.as_bytes()), format!("{at}#plain-bytes")));
                forms.push((plain, format!("{at}#plain")));
            }
            forms.push((v.clone(), at));
        }
        forms.sort_by_key(|f| std::cmp::Reverse(f.0.len()));
        Masks { forms }
    }

    /// `s` with every random value's forms and every bcrypt hash masked, and the database's clock's milliseconds.
    pub fn apply(&self, s: &str) -> String {
        let mut out = s.to_string();
        for (form, at) in &self.forms {
            if out.contains(form.as_str()) {
                out = out.replace(form.as_str(), at);
            }
        }
        db_clock(&rescoped(&bcrypt(&out)))
    }

    /// Each line masked, then sorted again where `sort` (a table's rows, which the database sorted by the random values).
    pub fn lines(&self, lines: &[String], sort: bool) -> Vec<String> {
        let mut out: Vec<String> = lines.iter().map(|l| self.apply(l)).collect();
        if sort {
            out.sort();
        }
        out
    }

    pub fn statements(&self, all: &[Statement]) -> Vec<Statement> {
        all.iter()
            .map(|s| Statement {
                application: s.application.clone(),
                text: self.apply(&s.text),
                parameters: s.parameters.iter().map(|p| self.apply(p)).collect(),
            })
            .collect()
    }
}

/// The random values only the statements carry, in their order: those [`Masks::of`] finds in answers (a session id,
/// a device's user code), and a 64-character digest (`\x` and its hexadecimal) of a token no answer shows.
pub fn harvest(statements: &[Statement]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in statements {
        for p in &s.parameters {
            let word = p.strip_prefix("\\x").unwrap_or(p);
            let hexadecimal = word.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c));
            let shaped = random(word) || (word.len() == 64 && hexadecimal);
            if shaped && !out.iter().any(|v| v == word) {
                out.push(word.to_string());
            }
        }
    }
    out
}

fn random(word: &str) -> bool {
    let b64 = |w: &str| w.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-');
    let mixed = |w: &str| w.bytes().any(|c| c.is_ascii_digit()) || w.bytes().any(|c| c.is_ascii_uppercase());
    match word.len() {
        43 => b64(word),
        32 => word.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) && word.bytes().any(|c| c != b'0'),
        20 => word.bytes().all(|c| c.is_ascii_alphanumeric()) && mixed(word),
        8 => {
            word.bytes().all(|c| b"BCDFGHJKLMNPQRSTVWXZ".contains(&c)) && !word.bytes().all(|c| c == word.as_bytes()[0])
        }
        // A device's user code as shown: two groups of four, a hyphen between.
        9 => word.as_bytes()[4] == b'-' && random(&word.replace('-', "")),
        _ => false,
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `$2a$10$` and 53 characters of bcrypt's base64 as `<bcrypt>`.
fn bcrypt(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find("$2") {
        let tail = &rest[at..];
        let shaped = tail.len() >= 60
            && matches!(tail.as_bytes()[2], b'a' | b'b' | b'y')
            && tail.as_bytes()[3] == b'$'
            && tail[4..6].bytes().all(|c| c.is_ascii_digit())
            && tail.as_bytes()[6] == b'$'
            && tail[7..60].bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'/');
        if shaped {
            out.push_str(&rest[..at]);
            out.push_str("<bcrypt>");
            rest = &tail[60..];
        } else {
            out.push_str(&rest[..at + 2]);
            rest = &tail[2..];
        }
    }
    out.push_str(rest);
    out
}

/// A 13-digit number from 1 700 000 000 000 to 1 950 000 000 000, the database's clock in milliseconds (the scripts'
/// own clock reads 2 000 000 000 000 on), as `<db clock>`.
/// A map session's rescope on the bus (`MapSession`, its key, `ended` false, then its time) with its time as
/// `<wall clock>`: AccountRows.java:642 stamps it with the system's clock, not the injected one.
fn rescoped(s: &str) -> String {
    let marker = "#key-bytes00";
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find(marker) {
        let end = at + marker.len();
        out.push_str(&rest[..end]);
        rest = &rest[end..];
        let ms = rest.get(..16).and_then(|h| i64::from_str_radix(h, 16).ok());
        if ms.is_some_and(|ms| (1_700_000_000_000..1_950_000_000_000).contains(&ms)) {
            out.push_str("<wall clock>");
            rest = &rest[16..];
        }
    }
    out.push_str(rest);
    out
}

fn db_clock(s: &str) -> String {
    let mut out = String::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() && (i == 0 || !b[i - 1].is_ascii_digit()) {
            let mut j = i;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let n: Option<u64> = s[i..j].parse().ok();
            if j - i == 13 && n.is_some_and(|n| (1_700_000_000_000..1_950_000_000_000).contains(&n)) {
                out.push_str("<db clock>");
            } else {
                out.push_str(&s[i..j]);
            }
            i = j;
        } else {
            let c = s[i..].chars().next().expect("a character");
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}
