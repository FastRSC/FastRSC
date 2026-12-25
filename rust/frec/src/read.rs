//! A recording read back: the chunks of any number of files (repository files, dumps, a fatal signal's rings, or a
//! repository's directory), their events stamped in wall time, in order, each once.

use crate::chunk::{self, Chunk};
use crate::ring;
use crate::schema::{self, Described};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// Wall time, nanoseconds since the epoch.
    pub real_ns: i64,
    pub pid: u32,
    pub tid: i32,
    pub thread: String,
    pub kind: u16,
    pub fields: Vec<i64>,
}

#[derive(Default)]
pub struct Recording {
    pub events: Vec<Event>,
    /// Each kind as the newest chunk names it, this build's table for kinds none names.
    pub kinds: BTreeMap<u16, Described>,
    /// The newest chunk's loaded objects (crate::symbols).
    pub modules: String,
    /// Each thread's name and class, by process and thread id.
    pub threads: BTreeMap<(u32, i32), (String, String)>,
    /// Words the rings lost before the recorder copied them.
    pub lost: u64,
    pub chunks: usize,
}

impl Recording {
    pub fn kind_name(&self, id: u16) -> String {
        self.kinds.get(&id).map_or_else(|| format!("kind{id}"), |k| k.name.clone())
    }

    pub fn field_names(&self, id: u16) -> Vec<String> {
        self.kinds.get(&id).map_or_else(Vec::new, |k| k.fields.clone())
    }
}

/// The files `paths` name: a directory stands for its `.frec` files and its `dumps`' are left out.
pub fn files(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            let mut in_dir: Vec<PathBuf> = std::fs::read_dir(p)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|f| f.extension().is_some_and(|e| e == "frec"))
                .collect();
            in_dir.sort();
            out.extend(in_dir);
        } else {
            out.push(p.clone());
        }
    }
    out
}

pub fn open(paths: &[PathBuf]) -> Result<Recording, String> {
    let mut chunks = Vec::new();
    for f in files(paths) {
        let file = std::fs::File::open(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        chunks.extend(chunk::read(std::io::BufReader::new(file)).map_err(|e| format!("{}: {e}", f.display()))?);
    }
    Ok(of_chunks(&chunks))
}

pub fn open_one(path: &Path) -> Result<Recording, String> {
    open(&[path.to_path_buf()])
}

pub fn of_chunks(chunks: &[Chunk]) -> Recording {
    let mut r = Recording { chunks: chunks.len(), ..Recording::default() };
    for k in schema::parse(&schema::text()).unwrap_or_default() {
        r.kinds.insert(k.id, k);
    }
    let mut seen: HashSet<(u32, i32, u64, u16)> = HashSet::new();
    let mut newest = i64::MIN;
    for c in chunks {
        if c.calibration.real_ns >= newest {
            newest = c.calibration.real_ns;
            for k in schema::parse(&c.schema).unwrap_or_default() {
                r.kinds.insert(k.id, k);
            }
            r.modules = c.modules.clone();
        }
        for t in &c.threads {
            r.threads.insert((c.pid, t.tid), (t.name.clone(), t.class.clone()));
            r.lost += t.lost * u64::from(!t.detail);
            for (kind, stamp, fields) in ring::events(&t.words) {
                if !seen.insert((c.pid, t.tid, stamp, kind)) {
                    continue;
                }
                r.events.push(Event {
                    real_ns: c.calibration.real_of(stamp),
                    pid: c.pid,
                    tid: t.tid,
                    thread: t.name.clone(),
                    kind,
                    fields: fields.iter().map(|&w| w as i64).collect(),
                });
            }
        }
    }
    r.events.sort_by_key(|e| (e.real_ns, e.pid, e.tid));
    r
}

/// A [`schema::TEXT`] event's text.
pub fn text_of(e: &Event) -> String {
    let n = e.fields.first().copied().unwrap_or(0).max(0) as usize;
    let mut b: Vec<u8> = e.fields.iter().skip(1).flat_map(|w| w.to_le_bytes()).collect();
    b.truncate(n);
    String::from_utf8_lossy(&b).into_owned()
}

/// Wall time as `yyyy-MM-ddTHH:mm:ss.SSSSSSZ`.
pub fn instant(real_ns: i64) -> String {
    let secs = real_ns.div_euclid(1_000_000_000);
    let micros = real_ns.rem_euclid(1_000_000_000) / 1000;
    let (y, m, d) = crate::recorder::civil(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{micros:06}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// `yyyy-MM-ddTHH:mm:ss[.fff][Z]`, or epoch milliseconds, as wall nanoseconds.
pub fn parse_instant(s: &str) -> Result<i64, String> {
    if let Ok(ms) = s.parse::<i64>() {
        return Ok(ms * 1_000_000);
    }
    let bad = || format!("not an instant: {s}");
    let s = s.trim_end_matches('Z');
    let (date, time) = s.split_once('T').ok_or_else(bad)?;
    let d: Vec<i64> = date.split('-').map(|v| v.parse().map_err(|_| bad())).collect::<Result<_, _>>()?;
    let (hms, frac) = time.split_once('.').unwrap_or((time, ""));
    let t: Vec<i64> = hms.split(':').map(|v| v.parse().map_err(|_| bad())).collect::<Result<_, _>>()?;
    if d.len() != 3 || t.len() != 3 {
        return Err(bad());
    }
    let days = days_from_civil(d[0], d[1], d[2]);
    let mut nanos = 0i64;
    for (i, c) in frac.chars().take(9).enumerate() {
        nanos += i64::from(c.to_digit(10).ok_or_else(bad)?) * 10i64.pow(8 - i as u32);
    }
    Ok((days * 86_400 + t[0] * 3600 + t[1] * 60 + t[2]) * 1_000_000_000 + nanos)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_instant_reads_back_as_printed() {
        let ns = 1_766_670_000_123_456_000;
        assert_eq!(instant(ns), "2025-12-25T13:40:00.123456Z");
        assert_eq!(parse_instant(&instant(ns)).unwrap(), ns);
        assert_eq!(parse_instant("1766670000123").unwrap(), 1_766_670_000_123_000_000);
    }
}
