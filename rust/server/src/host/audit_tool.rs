//! `fastrsc.server.audit.AuditTool`: reads a world's audit log ([`crate::audit::audit_log`]):
//! `audit-tool <dir> <world's name> [--from <time>] [--to <time>] <command>`, a time an ISO instant or epoch ms. The
//! commands:
//! - `trace <character> <item>`: the character's hand-overs of the item, each walked back to where the item came from
//!   and forward to where it went, pair by pair;
//! - `cluster <number>`: the hand-overs of a cluster flagged when the store split it, each member's save answers
//!   since, and what to take back or give back if they never settled;
//! - `conserve <item>`: what the funnels made and used up of the item, what was passed between characters and what
//!   was left to the world, and the passes stored for one side only;
//! - `check <character>`, or `check all`: the changes logged between each two committed saves of the character in
//!   one session against the change in what was saved, each answer matched to its own save by run, pass and
//!   cluster; a logout's save ends a session, as does a save answered `session-lost`, since what the character is
//!   stored with may change before it logs in again (on another world, or by an operator). It needs the world to log
//!   movements.
//!
//! A line counts as stored only if a later committed save of its character, in the same run of the world, covers
//! its save pass; after a death the rest are void, and in a run still going they are pending.
//!
//! A broken gzip member's line names why as the inflater says it; flate2's words are not the JDK zlib's.

use super::audit_writer::{self, held_of, member, trailer};
use crate::audit::audit_log::{BANK, EQUIPMENT, INVENTORY, weight};
use crate::ops::instant;
use fastrsc_java::map::HashMap as JavaHashMap;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

/// One line of the log. `run` counts the boots before it; `seq` is its place in the whole reading.
#[derive(Clone, Default)]
struct Line {
    kind: u8,
    ms: i64,
    pass: i64,
    run: i32,
    seq: usize,
    who: i64,
    name: Option<String>,
    container: u8,
    item: i32,
    noted: bool,
    amount: i64,
    cause: String,
    pair: i64,
    flag: String,
    cluster: i64,
    other: i64,
    /// `T`: the save's kind; `A`: the store's answer.
    what: String,
    members: String,
    reason: String,
    sum: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Stored,
    Pending,
    Void,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Stored => "stored",
            State::Pending => "pending",
            State::Void => "void",
        }
    }
}

struct Tool<'a> {
    lines: Vec<Line>,
    /// By run and character, the highest save pass committed.
    committed: HashMap<i64, i64>,
    names: JavaHashMap<i64, String>,
    runs: i32,
    from: i64,
    to: i64,
    out: &'a mut dyn Write,
}

macro_rules! say {
    ($t:expr, $($arg:tt)*) => {
        writeln!($t.out, $($arg)*)?
    };
}

/// The command line; 0, or 2 for one it cannot read.
pub fn run(args: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let mut rest: Vec<String> = Vec::new();
    let mut from = i64::MIN;
    let mut to = i64::MAX;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--from" && i + 1 < args.len() {
            i += 1;
            from = time(&args[i])?;
        } else if args[i] == "--to" && i + 1 < args.len() {
            i += 1;
            to = time(&args[i])?;
        } else {
            rest.push(args[i].clone());
        }
        i += 1;
    }
    let io = |e: std::io::Error| e.to_string();
    if rest.len() < 3 {
        writeln!(
            out,
            "AuditTool <dir> <world's name> [--from <time>] [--to <time>] trace <character> <item> | cluster <number> | \
             conserve <item> | check <character or all>"
        )
        .map_err(io)?;
        return Ok(2);
    }
    let mut t =
        Tool { lines: Vec::new(), committed: HashMap::new(), names: JavaHashMap::new(), runs: 0, from, to, out };
    let stem = fastrsc_java::string::to_lower_case(fastrsc_java::string::trim(&rest[1])).replace(' ', "_");
    t.read(Path::new(&rest[0]), &stem).map_err(io)?;
    let int = |s: &str| fastrsc_java::number::parse_int(s, 10).map_err(|e| e.to_string());
    let long = |s: &str| fastrsc_java::number::parse_long(s, 10).map_err(|e| e.to_string());
    match (rest[2].as_str(), rest.len()) {
        ("trace", 5) => t.trace(&rest[3], int(&rest[4])?).map_err(io)?,
        ("cluster", 4) => t.cluster(long(&rest[3])?).map_err(io)?,
        ("conserve", 4) => t.conserve(int(&rest[3])?).map_err(io)?,
        ("check", 4) => t.check(&rest[3]).map_err(io)?,
        _ => {
            writeln!(t.out, "not a command: {}", rest[2..].join(" ")).map_err(io)?;
            return Ok(2);
        }
    }
    Ok(0)
}

fn time(s: &str) -> Result<i64, String> {
    if all_digits(s) { fastrsc_java::number::parse_long(s, 10).map_err(|e| e.to_string()) } else { instant::parse(s) }
}

/// `s.chars().allMatch(Character::isDigit)`: every UTF-16 unit a digit of any script, none for the empty string.
fn all_digits(s: &str) -> bool {
    s.chars().all(|c| c as u32 <= 0xFFFF && fastrsc_java::character::is_digit(c as u32))
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A `.gz` as read: its whole members' CRC-32s and lengths in order, and its length.
struct Gz {
    members: Vec<(u32, u32)>,
    length: usize,
}

impl Tool<'_> {
    // ---- reading ----

    /// Every file of the world in `dir`, in hour order, a compressed one before the plain one of its hour. Lines
    /// before `from` are left out; those after `to` are kept, since a save after the range may cover a line in it.
    fn read(&mut self, dir: &Path, stem: &str) -> std::io::Result<()> {
        let prefix = format!("{stem}-");
        let mut files: Vec<PathBuf> = Vec::new();
        for e in std::fs::read_dir(dir)? {
            let p = e?.path();
            let n = file_name(&p);
            if n.starts_with(&prefix)
                && n[prefix.len()..].contains(".audit")
                && (n.ends_with(".audit") || n.ends_with(".audit.gz"))
            {
                files.push(p);
            }
        }
        files.sort_by(|a, b| {
            let (na, nb) = (file_name(a), file_name(b));
            fastrsc_java::string::compare_to(&na.replace(".gz", ""), &nb.replace(".gz", ""))
                .cmp(&0)
                .then_with(|| (!na.ends_with(".gz")).cmp(&!nb.ends_with(".gz")))
        });
        let mut read: HashMap<PathBuf, Gz> = HashMap::new();
        for p in files {
            if file_name(&p).ends_with(".gz") {
                let gz = self.read_gz(&p, 0)?;
                read.insert(p, gz);
                continue;
            }
            let gz = audit_writer::gz(&p);
            let before = read.get(&gz);
            let members = before.map(|g| g.members.clone()).unwrap_or_default();
            let length = before.map_or(0, |g| g.length);
            match self.read_plain(&p, &members) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    // Compressed since it was listed: its hour is in the .gz, as far as it was not read before. An
                    // append writes the old .gz's bytes first, so those read are where the new ones start.
                    if gz.exists() {
                        self.read_gz(&gz, length)?;
                    }
                }
                other => other?,
            }
        }
        Ok(())
    }

    /// A plain hour's lines, past those its `.gz` already holds: a death between the `.gz`'s rename and the file's
    /// delete, or a reading between the two, leaves both.
    fn read_plain(&mut self, p: &Path, gz_members: &[(u32, u32)]) -> std::io::Result<()> {
        let held = held_of(gz_members, p)?;
        let b = std::fs::read(p)?;
        let b = &b[(held as usize).min(b.len())..];
        // BufferedReader.readLine: a line ends at \n, \r or \r\n.
        let mut start = 0;
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'\n' || b[i] == b'\r' {
                self.taken(&b[start..i]);
                if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                start = i + 1;
            }
            i += 1;
        }
        if start < b.len() {
            self.taken(&b[start..]);
        }
        Ok(())
    }

    fn taken(&mut self, line: &[u8]) {
        if let Some(l) = parse(&latin1(line)) {
            self.take(l);
        }
    }

    /// A compressed hour's members in order, each checked against its trailer. A member cut short or corrupt is
    /// reported on a line of its own starting `BROKEN`, its complete lines kept as far as they are the log's own, and
    /// the reading goes on at the next whole member after it. Read from byte `from`; the whole members after the last
    /// broken one are the members returned.
    fn read_gz(&mut self, p: &Path, from: usize) -> std::io::Result<Gz> {
        let b = std::fs::read(p)?;
        let mut whole: Vec<(u32, u32)> = Vec::new();
        let mut at = from;
        while at < b.len() {
            let m = member(&b, at, b.len());
            if m.why.is_none() {
                let data = m.data.expect("a whole member's bytes");
                self.lines_of(&data, data.len());
                at = m.end;
                whole.push(trailer(&b, at));
                continue;
            }
            let mut next: Option<usize> = None;
            let mut after = None;
            let mut i = at + 1;
            while i + 2 < b.len() && next.is_none() {
                if b[i] == 0x1f && b[i + 1] == 0x8b && b[i + 2] == 8 {
                    let a = member(&b, i, b.len());
                    let whole_one = a.why.is_none();
                    after = Some(a);
                    if whole_one {
                        next = Some(i);
                    }
                }
                i += 1;
            }
            // Decoded again up to the next whole member: read on into it, the broken one's back-references copy its
            // own lines into what looks like clean text.
            let m = member(&b, at, next.unwrap_or(b.len()));
            let clean = m.data.as_deref().map_or(0, clean);
            // A copy cut short and then made again whole, as an append killed and retried left it, is read once.
            let again = next.is_some()
                && clean > 0
                && after
                    .as_ref()
                    .and_then(|a| a.data.as_ref())
                    .is_some_and(|d| d.len() >= clean && m.data.as_ref().is_some_and(|md| md[..clean] == d[..clean]));
            let kept = match &m.data {
                Some(data) if !again => self.lines_of(data, clean),
                _ => 0,
            };
            say!(
                self,
                "BROKEN {}: the gzip member at byte {at} is {}; {}{}",
                p.display(),
                m.why.as_deref().unwrap_or(""),
                if again {
                    format!("the member after it starts with its {clean} clean bytes, read there")
                } else {
                    format!("{kept} complete line(s) of it read")
                },
                match next {
                    None => ", and nothing after it".to_string(),
                    Some(n) => format!(", reading on at byte {n}"),
                }
            );
            whole.clear();
            match next {
                None => return Ok(Gz { members: whole, length: b.len() }),
                Some(n) => at = n,
            }
        }
        Ok(Gz { members: whole, length: b.len() })
    }

    /// The lines in `data`'s first `n` bytes taken; how many there were.
    fn lines_of(&mut self, data: &[u8], n: usize) -> usize {
        let mut count = 0;
        let mut start = 0;
        for i in 0..=n {
            if i == n || data[i] == b'\n' {
                if i > start {
                    count += 1;
                    self.taken(&data[start..i]);
                }
                start = i + 1;
            }
        }
        count
    }

    fn take(&mut self, mut l: Line) {
        if l.kind == b'B' {
            self.runs += 1;
        }
        if l.ms < self.from {
            return;
        }
        l.run = self.runs;
        l.seq = self.lines.len();
        if let Some(name) = &l.name {
            self.names.put(l.who, name.clone());
        }
        if l.kind == b'A' && l.what == "committed" {
            let k = key(l.run, l.who);
            let pass = self.committed.get(&k).map_or(l.pass, |p| (*p).max(l.pass));
            self.committed.insert(k, pass);
        }
        self.lines.push(l);
    }

    fn state(&self, l: &Line) -> State {
        if let Some(pass) = self.committed.get(&key(l.run, l.who))
            && *pass >= l.pass
        {
            return State::Stored;
        }
        if l.run == self.runs { State::Pending } else { State::Void }
    }

    fn in_range(&self, l: &Line) -> bool {
        l.ms <= self.to
    }

    /// The character `who` names: its id, else the id of the name it is ignoring case; -1 for none.
    fn character(&self, who: &str) -> std::io::Result<i64> {
        if all_digits(who) {
            return fastrsc_java::number::parse_long(who, 10).map_err(|e| std::io::Error::other(e.to_string()));
        }
        for (id, name) in self.names.iter() {
            if fastrsc_java::string::equals_ignore_case(name, who) {
                return Ok(*id);
            }
        }
        Ok(-1)
    }

    fn name(&self, who: i64) -> String {
        match self.names.get(&who) {
            None => format!("#{who}"),
            Some(n) => format!("{n} (#{who})"),
        }
    }

    fn show(&self, l: &Line) -> String {
        format!(
            "{} pass {} {} {}{} of {}{} {} pair {} [{}]",
            instant::to_string(l.ms),
            l.pass,
            self.name(l.who),
            if l.amount > 0 { "+" } else { "" },
            l.amount,
            l.item,
            if l.noted { " noted" } else { "" },
            l.cause,
            l.pair,
            self.state(l).name()
        )
    }

    // ---- trace ----

    fn trace(&mut self, who: &str, item: i32) -> std::io::Result<()> {
        let id = self.character(who)?;
        let mut pairs: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_who: HashMap<i64, Vec<usize>> = HashMap::new();
        for l in &self.lines {
            if l.kind == b'H' && l.item == item {
                pairs.entry(pair_key(l)).or_default().push(l.seq);
                by_who.entry(l.who).or_default().push(l.seq);
            }
        }
        say!(self, "trace of item {item} for {}", self.name(id));
        let own = by_who.get(&id).cloned().unwrap_or_default();
        let mut shown = 0;
        for l in own {
            if !self.in_range(&self.lines[l]) {
                continue;
            }
            shown += 1;
            say!(self, "{}", self.show(&self.lines[l]));
            let mut seen: HashSet<usize> = HashSet::new();
            seen.insert(l);
            if self.lines[l].amount > 0 {
                self.back(l, &pairs, &by_who, &mut seen, 1)?;
            } else {
                self.forward(l, &pairs, &by_who, &mut seen, 1)?;
            }
        }
        if shown == 0 {
            say!(self, "no hand-over of it in the range");
        }
        Ok(())
    }

    /// Where what `got` received came from: the givers of its pair, and what each of them received before.
    fn back(
        &mut self,
        got: usize,
        pairs: &HashMap<String, Vec<usize>>,
        by_who: &HashMap<i64, Vec<usize>>,
        seen: &mut HashSet<usize>,
        depth: usize,
    ) -> std::io::Result<()> {
        let mut any = false;
        for &gave in &pairs[&pair_key(&self.lines[got])] {
            if self.lines[gave].amount >= 0 || self.lines[gave].who == self.lines[got].who || !seen.insert(gave) {
                continue;
            }
            any = true;
            say!(self, "{}from {}", "  ".repeat(depth), self.show(&self.lines[gave]));
            let mut before = None;
            for &l in &by_who[&self.lines[gave].who] {
                if l < gave && self.lines[l].amount > 0 {
                    before = Some(l);
                }
            }
            if let Some(before) = before
                && depth < 32
                && seen.insert(before)
            {
                say!(self, "{}which had {}", "  ".repeat(depth + 1), self.show(&self.lines[before]));
                self.back(before, pairs, by_who, seen, depth + 2)?;
            }
        }
        if !any {
            say!(self, "{}from the world, or from before the range", "  ".repeat(depth));
        }
        Ok(())
    }

    /// Where what `gave` gave went: the takers of its pair, and what each of them gave next.
    fn forward(
        &mut self,
        gave: usize,
        pairs: &HashMap<String, Vec<usize>>,
        by_who: &HashMap<i64, Vec<usize>>,
        seen: &mut HashSet<usize>,
        depth: usize,
    ) -> std::io::Result<()> {
        let mut any = false;
        for &got in &pairs[&pair_key(&self.lines[gave])] {
            if self.lines[got].amount <= 0 || self.lines[got].who == self.lines[gave].who || !seen.insert(got) {
                continue;
            }
            any = true;
            say!(self, "{}to {}", "  ".repeat(depth), self.show(&self.lines[got]));
            for &l in &by_who[&self.lines[got].who] {
                if l > got && self.lines[l].amount < 0 && depth < 32 && seen.insert(l) {
                    say!(self, "{}which then {}", "  ".repeat(depth + 1), self.show(&self.lines[l]));
                    self.forward(l, pairs, by_who, seen, depth + 2)?;
                    break;
                }
            }
        }
        if !any {
            say!(self, "{}to the world: nobody else took it", "  ".repeat(depth));
        }
        Ok(())
    }

    // ---- cluster ----

    fn cluster(&mut self, number: i64) -> std::io::Result<()> {
        let mut members: Vec<i64> = Vec::new();
        let mut first: Option<usize> = None;
        let mut flagged: Vec<usize> = Vec::new();
        for i in 0..self.lines.len() {
            let l = &self.lines[i];
            if l.cluster != number {
                continue;
            }
            if l.kind == b'T' {
                first.get_or_insert(l.seq);
                for m in fastrsc_java::string::split(&l.members, ',') {
                    if m.is_empty() {
                        continue;
                    }
                    let m =
                        fastrsc_java::number::parse_long(m, 10).map_err(|e| std::io::Error::other(e.to_string()))?;
                    if !members.contains(&m) {
                        members.push(m);
                    }
                }
            } else if l.kind == b'F' {
                flagged.push(i);
            } else if l.kind == b'C' {
                say!(self, "cluster {number} was split: committed {}, refused {}", l.members, l.reason);
            }
        }
        if first.is_none() && flagged.is_empty() {
            say!(self, "no cluster {number} in the range");
            return Ok(());
        }
        let named: Vec<String> = members.iter().map(|m| self.name(*m)).collect();
        say!(self, "cluster {number}: {}", named.join(", "));
        say!(self, "save answers since:");
        let first = first.map_or(-1, |f| f as i64);
        for &m in &members {
            let mut answers: Vec<(String, i32)> = Vec::new();
            let mut last = "none".to_string();
            for l in &self.lines {
                if l.kind == b'A' && l.who == m && l.seq as i64 > first {
                    match answers.iter_mut().find(|(k, _)| *k == l.what) {
                        Some((_, n)) => *n += 1,
                        None => answers.push((l.what.clone(), 1)),
                    }
                    last = format!(
                        "{}{} at {}",
                        l.what,
                        if l.reason.is_empty() { String::new() } else { format!(" ({})", l.reason) },
                        instant::to_string(l.ms)
                    );
                }
            }
            let shown: Vec<String> = answers.iter().map(|(k, n)| format!("{k}={n}")).collect();
            say!(self, "  {}: {{{}}}, last {last}", self.name(m), shown.join(", "));
        }
        say!(self, "flagged hand-overs:");
        let mut open = 0;
        for &fi in &flagged {
            let f = &self.lines[fi];
            let mut settled = false;
            for l in &self.lines {
                settled |= l.kind == b'A'
                    && l.who == f.who
                    && l.run == f.run
                    && l.seq > f.seq
                    && l.what == "committed"
                    && l.pass >= f.pass;
            }
            let dead = f.run != self.runs;
            say!(
                self,
                "  {}: {} with {}{}",
                f.flag,
                self.show(f).replace(&format!(" [{}]", self.state(f).name()), ""),
                self.name(f.other),
                if settled {
                    " [settled: its save went through]"
                } else if dead {
                    " [never settled: the world died]"
                } else {
                    " [open]"
                }
            );
            if !settled {
                open += 1;
                let n = f.amount.wrapping_abs();
                let what = format!("{n} of {}{}", f.item, if f.noted { " noted" } else { "" });
                let when = if dead { "" } else { "if the world dies before it settles: " };
                if f.flag == "possible-duplicate" {
                    say!(
                        self,
                        "    {when}take {what} back from {}, or from {}: both are stored with it",
                        self.name(f.other),
                        self.name(f.who)
                    );
                } else {
                    say!(
                        self,
                        "    {when}give {what} back to {}, or to {}: neither is stored with it",
                        self.name(f.who),
                        self.name(f.other)
                    );
                }
            }
        }
        say!(self, "{} flagged, {open} not settled", flagged.len());
        Ok(())
    }

    // ---- conserve ----

    fn conserve(&mut self, item: i32) -> std::io::Result<()> {
        let mut by_cause: BTreeMap<Utf16Key, [i64; 2]> = BTreeMap::new();
        let mut moved: i64 = 0;
        let mut handed: i64 = 0;
        let mut movements = false;
        let mut pairs: Vec<(String, Vec<usize>)> = Vec::new();
        let mut pair_at: HashMap<String, usize> = HashMap::new();
        for l in &self.lines {
            if l.item != item || !self.in_range(l) {
                continue;
            }
            if l.kind == b'M' {
                movements = true;
                moved = moved.wrapping_add(l.amount);
                let t = by_cause.entry(Utf16Key(l.cause.clone())).or_insert([0, 0]);
                let t = &mut t[if l.amount > 0 { 0 } else { 1 }];
                *t = t.wrapping_add(l.amount);
            } else if l.kind == b'H' {
                handed = handed.wrapping_add(l.amount);
                let k = pair_key(l);
                let at = *pair_at.entry(k.clone()).or_insert_with(|| {
                    pairs.push((k, Vec::new()));
                    pairs.len() - 1
                });
                pairs[at].1.push(l.seq);
            }
        }
        say!(
            self,
            "item {item}{}{}",
            if self.from == i64::MIN { String::new() } else { format!(" from {}", instant::to_string(self.from)) },
            if self.to == i64::MAX { String::new() } else { format!(" to {}", instant::to_string(self.to)) }
        );
        if movements {
            say!(self, "at the funnels, by cause (in, out):");
            for (cause, t) in &by_cause {
                say!(self, "  {}: +{} {}", cause.0, t[0], t[1]);
            }
            say!(self, "made less used up, the hand-overs taken out: {}", moved.wrapping_sub(handed));
        } else {
            say!(self, "no movement lines: what was made and used up is not logged (audit_movements)");
        }
        let (mut passed, mut to_world, mut from_world, mut in_stored, mut out_stored) = (0i64, 0i64, 0i64, 0i64, 0i64);
        let mut duplicates: Vec<String> = Vec::new();
        let mut losses: Vec<String> = Vec::new();
        let mut pending: Vec<String> = Vec::new();
        for (key, members) in &pairs {
            let (mut gave, mut got, mut gave_stored, mut got_stored) = (0i64, 0i64, 0i64, 0i64);
            let mut open = false;
            for &i in members {
                let l = &self.lines[i];
                let s = self.state(l);
                open |= s == State::Pending;
                // Java's long arithmetic, which wraps.
                if l.amount < 0 {
                    gave = gave.wrapping_sub(l.amount);
                    gave_stored =
                        gave_stored.wrapping_add(if s == State::Stored { l.amount.wrapping_neg() } else { 0 });
                } else {
                    got = got.wrapping_add(l.amount);
                    got_stored = got_stored.wrapping_add(if s == State::Stored { l.amount } else { 0 });
                }
            }
            let between = gave.min(got);
            passed = passed.wrapping_add(between);
            to_world = to_world.wrapping_add(gave.wrapping_sub(between));
            from_world = from_world.wrapping_add(got.wrapping_sub(between));
            let r#in = got_stored.min(between);
            // What the givers are stored without, of what was taken: the part left to the world is taken off first.
            let out_of = 0i64.max(between.min(gave_stored.wrapping_sub(gave.wrapping_sub(between))));
            in_stored = in_stored.wrapping_add(r#in);
            out_stored = out_stored.wrapping_add(out_of);
            if r#in != out_of {
                let mut line = format!("  pair {}: in stored {}, out stored {}", &key[1..], r#in, out_of);
                for &i in members {
                    line.push_str("\n    ");
                    line.push_str(&self.show(&self.lines[i]));
                }
                if open {
                    pending.push(line);
                } else if r#in > out_of {
                    duplicates.push(line);
                } else {
                    losses.push(line);
                }
            }
        }
        say!(self, "passed between characters: {passed}");
        say!(self, "left to the world (dropped or sold and not taken): {to_world}");
        if from_world != 0 {
            say!(self, "taken under a pair above what its givers gave: {from_world}");
        }
        say!(self, "in from characters, stored: {in_stored}");
        say!(self, "out to characters, stored: {out_stored}");
        say!(self, "duplicates (stored for the taker, not for the giver): {}", duplicates.len());
        for d in &duplicates {
            say!(self, "{d}");
        }
        say!(
            self,
            "losses, or what the world kept when it died (stored for the giver, not for the taker): {}",
            losses.len()
        );
        for l in &losses {
            say!(self, "{l}");
        }
        say!(self, "not settled yet in the run still going: {}", pending.len());
        for p in &pending {
            say!(self, "{p}");
        }
        Ok(())
    }

    // ---- check ----

    fn check(&mut self, who: &str) -> std::io::Result<()> {
        if who != "all" {
            let id = self.character(who)?;
            self.check_one(id, true)?;
            return Ok(());
        }
        let mut wrong = 0;
        let ids: BTreeSet<i64> = self.names.keys().copied().collect();
        for id in ids {
            wrong += self.check_one(id, false)?;
        }
        say!(self, "{} characters, {wrong} spans that the logged changes do not explain", self.names.len());
        Ok(())
    }

    /// The spans of the character's that do not add up, each printed; with `summary`, its count of spans too.
    fn check_one(&mut self, id: i64, summary: bool) -> std::io::Result<i32> {
        // By save, its run, pass and cluster, as its answer names it: the save's sum, and the changes logged before
        // its taking, which are the ones it covers. A pass number starts over at each boot, and an auction house
        // operation's answer, whose rows' line carries no sum, comes at a pass of its own that a save's may share.
        let mut sums: HashMap<(i32, i64, i64), String> = HashMap::new();
        let mut taken: HashMap<(i32, i64, i64), (i64, i64)> = HashMap::new();
        let mut kinds: HashMap<(i32, i64, i64), String> = HashMap::new();
        // A logout's committed save ends the session, and so does a save refused as its session lost: until the
        // next login another world, a hop's, or an operator may change what the character is stored with, which no
        // line of this log shows.
        let mut logged_out = false;
        let (mut any, mut have) = (false, false);
        let (mut moved, mut count) = (0i64, 0i64);
        let (mut saved, mut saved_moved, mut saved_count) = (0i64, 0i64, 0i64);
        let mut run = -1;
        let mut since = 0i64;
        let (mut spans, mut wrong) = (0, 0);
        let name = self.name(id);
        for l in &self.lines {
            if l.who != id {
                continue;
            }
            if l.kind == b'M' {
                any = true;
                moved = moved.wrapping_add(l.amount.wrapping_mul(weight(l.container, l.item, l.noted)));
                count += 1;
            } else if l.kind == b'T' && !l.sum.is_empty() {
                let k = (l.run, l.pass, l.cluster);
                sums.insert(k, l.sum.clone());
                taken.insert(k, (moved, count));
                kinds.insert(k, l.what.clone());
            } else if l.kind == b'A' && l.what == "committed" && sums.contains_key(&(l.run, l.pass, l.cluster)) {
                let k = (l.run, l.pass, l.cluster);
                let now = u64::from_str_radix(&sums[&k], 16).map_err(std::io::Error::other)? as i64;
                let at = taken[&k];
                if have && run == l.run && !logged_out && self.in_range(l) {
                    spans += 1;
                    let diff = now.wrapping_sub(saved).wrapping_sub(at.0.wrapping_sub(saved_moved));
                    if diff != 0 {
                        wrong += 1;
                        // Printed as found: a later save's sum that is no number ends the reading after it.
                        writeln!(
                            self.out,
                            "{name} from {} to {} (pass {}): the {} changes logged do not add up to the change in what \
                             was saved{}",
                            instant::to_string(since),
                            instant::to_string(l.ms),
                            l.pass,
                            at.1 - saved_count,
                            guess(diff)
                        )?;
                    }
                }
                have = true;
                logged_out = kinds.get(&k).is_some_and(|w| w == "logout");
                run = l.run;
                saved = now;
                saved_moved = at.0;
                saved_count = at.1;
                since = l.ms;
            } else if l.kind == b'A' && l.what == "session-lost" {
                // The world holds the session no more, so the session ends here as at a logout's save.
                logged_out = true;
            }
        }
        if !summary {
            return Ok(wrong);
        }
        if !any && spans == 0 {
            say!(
                self,
                "no movement lines of {}: the world does not log them (audit_movements), or it is not in the range",
                self.name(id)
            );
            return Ok(wrong);
        }
        say!(
            self,
            "{}: {spans} spans between committed saves, {wrong} that the logged changes do not explain",
            self.name(id)
        );
        Ok(wrong)
    }
}

/// A key ordered as `String.compareTo` orders it.
#[derive(PartialEq, Eq)]
struct Utf16Key(String);

impl PartialOrd for Utf16Key {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Utf16Key {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        fastrsc_java::string::compare_to(&self.0, &other.0).cmp(&0)
    }
}

fn key(run: i32, who: i64) -> i64 {
    (i64::from(run) << 40) ^ who
}

/// An auction's pairs are the auction house's ids, every other pair the world's own numbers.
fn pair_key(l: &Line) -> String {
    format!("{}{}", if l.cause.starts_with("auction") { "a" } else { "p" }, l.pair)
}

/// How many of `data`'s first bytes are whole lines of plain ASCII text, the only bytes the log writes.
fn clean(data: &[u8]) -> usize {
    let mut line_start = 0;
    for (i, &c) in data.iter().enumerate() {
        if c == b'\n' {
            line_start = i + 1;
        } else if c != b'\t' && !(0x20..=0x7e).contains(&c) {
            break;
        }
    }
    line_start
}

/// A line as its columns have it; none for one cut short or not a line of the log.
fn parse(s: &str) -> Option<Line> {
    let c: Vec<&str> = s.split('\t').collect();
    if c.len() < 5 || c[0].chars().count() != 1 {
        return None;
    }
    let long = |v: &str| fastrsc_java::number::parse_long(v, 10).ok();
    let mut l = Line { kind: c[0].chars().next()? as u32 as u8, ..Line::default() };
    if c[0].chars().next()? as u32 > 0xff {
        return None;
    }
    l.ms = long(c[1])?;
    l.pass = long(c[2])?;
    match l.kind {
        b'H' | b'M' | b'F' => {
            if c.len() < if l.kind == b'F' { 15 } else { 12 } {
                return None;
            }
            l.who = long(c[4])?;
            l.name = Some(c[5].to_string());
            l.container = c[6].chars().next()? as u32 as u8;
            l.item = fastrsc_java::number::parse_int(c[7], 10).ok()?;
            l.noted = c[8] == "1";
            l.amount = long(c[9])?;
            l.cause = c[10].to_string();
            l.pair = long(c[11])?;
            if l.kind == b'F' {
                l.flag = c[12].to_string();
                l.cluster = long(c[13])?;
                l.other = long(c[14])?;
            }
        }
        b'T' => {
            if c.len() < 10 {
                return None;
            }
            l.who = long(c[4])?;
            l.name = Some(c[5].to_string());
            l.what = c[6].to_string();
            l.cluster = long(c[7])?;
            l.members = c[8].to_string();
            l.sum = c[9].to_string();
        }
        b'A' => {
            if c.len() < 9 {
                return None;
            }
            l.who = long(c[4])?;
            l.name = Some(c[5].to_string());
            l.what = c[6].to_string();
            l.cluster = long(c[7])?;
            l.reason = c[8].to_string();
        }
        b'C' => {
            if c.len() < 8 {
                return None;
            }
            l.cluster = long(c[4])?;
            l.what = c[5].to_string();
            l.members = c[6].to_string();
            l.reason = c[7].to_string();
        }
        b'B' | b'Z' => {}
        _ => return None,
    }
    Some(l)
}

/// The one item whose amount alone explains `diff`, if there is one with an amount an int holds.
fn guess(diff: i64) -> String {
    for container in [INVENTORY, BANK, EQUIPMENT] {
        for item in 0..8192 {
            for noted in [false, true] {
                let amount = diff.wrapping_mul(inverse(weight(container, item, noted)));
                if amount != 0 && amount.wrapping_abs() <= i64::from(i32::MAX) {
                    return format!(
                        ": {}{amount} of item {item}{} in {} was not logged",
                        if amount > 0 { "+" } else { "" },
                        if noted { " noted" } else { "" },
                        match container {
                            INVENTORY => "the inventory",
                            BANK => "the bank",
                            _ => "the equipment",
                        }
                    );
                }
            }
        }
    }
    ": more than one item's worth was not logged".to_string()
}

/// The inverse of an odd number modulo 2^64.
fn inverse(odd: i64) -> i64 {
    let mut x = odd;
    for _ in 0..6 {
        x = x.wrapping_mul(2i64.wrapping_sub(odd.wrapping_mul(x)));
    }
    x
}
