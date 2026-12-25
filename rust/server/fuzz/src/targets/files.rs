//! A data root's and an operator's files: the confs (as `.conf` lines and as a server config), properties, the
//! definitions' XML and JSON, the archives (gzip, bzip2, deflate, zip, a jag archive); and the regex engine, which
//! the chat filter's staff-kept words and the confs' patterns compile on.

use fastrsc_java::properties::Properties;
use fastrsc_java::regex::Pattern;
use fastrsc_world::config::{ConfSettings, ConfigParser};
use fastrsc_world::io::{bzip2, gzip, inflate_all, zip::ZipFile};
use fastrsc_world::map::{JagArchive, Reader};
use fastrsc_world::{org_json, xml};
use std::path::PathBuf;
use std::sync::OnceLock;

/// A directory of this process's own for the files a reader takes by path.
fn scratch() -> &'static PathBuf {
    static D: OnceLock<PathBuf> = OnceLock::new();
    D.get_or_init(|| {
        let d = std::env::temp_dir().join(format!("fastrsc-fuzz-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("a scratch directory");
        d
    })
}

/// One of the readers, picked by the first byte, of the rest.
pub fn data_files(data: &[u8]) {
    if data.is_empty() {
        return;
    }
    let rest = &data[1..];
    let text = || String::from_utf8_lossy(rest).into_owned();
    match data[0] % 10 {
        0 => {
            if let Ok(p) = Properties::load(&text()) {
                let _ = p.string_property_names();
            }
        }
        1 => drop(xml::parse(rest)),
        2 => {
            if let Ok(o) = org_json::JSONObject::parse(&text()) {
                for name in o.get_names().unwrap_or_default() {
                    let _ = (o.get_int(name), o.get_long(name), o.get_string(name), o.get_boolean(name));
                    let _ = (o.get_json_array(name), o.get_json_object(name));
                }
            }
        }
        3 => drop(gzip::read(rest)),
        4 => {
            let mut dest = vec![0u8; usize::from(data[0] >> 4) * 4096 + 64];
            let _ = bzip2::read(rest, &mut dest);
        }
        5 => drop(inflate_all(rest)),
        6 => {
            if let Ok(z) = ZipFile::open(rest.to_vec()) {
                for name in z.names() {
                    let _ = z.read(&name, 1 << 20);
                }
            }
        }
        7 => {
            let file = scratch().join("archive.jag");
            if std::fs::write(&file, rest).is_ok()
                && let Ok(Some(mut a)) = JagArchive::open(&file, data[0] & 16 != 0)
            {
                for name in ["landscape", "maps", "string.dat", "index.dat"] {
                    if let Ok(Some(mut r)) = a.unpack(name) {
                        while r.read_unsigned_byte().is_ok() {}
                    }
                }
            }
            let mut r = Reader::new(rest.to_vec());
            while r.read_byte().is_ok() {}
        }
        _ => {
            let file = scratch().join("fuzz.conf");
            if std::fs::write(&file, rest).is_ok()
                && let Ok(settings) = ConfSettings::default().read(&file)
            {
                drop(ConfigParser::parse(&settings, scratch(), "fuzz.conf"));
            }
        }
    }
}

/// The longest text [`java_regex`] matches. A backtracking match, the JDK's as this one, takes time exponential in
/// the text for a pattern of nested quantifiers: past a few dozen characters any such pattern is a timeout, and no
/// finding. The server's own patterns over a player's text are fixed ones, linear in it; a pattern of the operator's
/// (a word filter's) is the operator's.
const MOST_TEXT: usize = 20;

/// A pattern and a text, split at the first `0xFF`: compiled, matched, found, replaced and split as Java's
/// `java.util.regex` does each, on the text and its UTF-16.
pub fn java_regex(data: &[u8]) {
    let parts = super::fields(data, 2);
    let pattern = String::from_utf8_lossy(parts[0]);
    let text: String =
        String::from_utf8_lossy(parts.get(1).copied().unwrap_or_default()).chars().take(MOST_TEXT).collect();
    let Ok(p) = Pattern::compile(&pattern) else { return };
    let _ = p.group_count();
    let _ = p.matches(&text);
    let _ = p.replace_all(&text, "*$0*");
    let _ = p.replace_first(&text, "x");
    let _ = p.split(&text, -1);
    let units: Vec<u16> = text.encode_utf16().collect();
    let _ = p.replace_all_utf16(&units, &[42]);
    let mut m = p.matcher(&text);
    let mut n = 0;
    while let Ok(true) = m.find() {
        n += 1;
        if n > 4096 {
            break;
        }
    }
}
