//! `world_wire` against the map renderer's own `WorldWire`: tests/vectors/WorldWireVectors.java wrote streams of
//! frames, each frame's inputs, the bytes Java wrote and what Java's `Decoder`, following the stream, read from them
//! (or its `Malformed` message), and Java's deflated frames, bytes deflated and frames broken on purpose. Here each
//! frame is written again and compared byte for byte, Java's bytes are read by one `Decoder` a stream and what it read
//! is compared line for line, and a deflated frame, whose bytes are this deflater's, must be packed where Java's was
//! and inflate to the frame.

use fastrsc_map::world_wire::{
    self, Bubble, CacheValue, Cell, Changes, Chat, Decoder, Frame, Held, Keys, Memory, PlayerDetails, Projectile,
    QuestStage, Row, Skill, TickTime, Worn,
};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

const VECTORS: &str = include_str!("vectors/world-wire.txt");

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect()
}

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".to_string();
    }
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// A string from its UTF-8 in hex, `-` empty, `~` none.
fn text(s: &str) -> Option<String> {
    match s {
        "~" => None,
        _ => Some(String::from_utf8(unhex(s)).expect("UTF-8")),
    }
}

fn text_hex(s: Option<&str>) -> String {
    match s {
        None => "~".to_string(),
        Some(s) => hex(s.as_bytes()),
    }
}

fn num(s: &str) -> i64 {
    s.parse().unwrap_or_else(|_| panic!("a number: {s}"))
}

fn longs(s: &str) -> Vec<i64> {
    if s == "-" { Vec::new() } else { s.split(',').map(num).collect() }
}

fn longs_text(v: &[i64]) -> String {
    if v.is_empty() {
        return "-".to_string();
    }
    v.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn cell(s: &str) -> Cell {
    if s == "~" {
        Cell::Null
    } else if let Some(h) = s.strip_prefix('s') {
        Cell::str(&String::from_utf8(unhex(if h.is_empty() { "-" } else { h })).expect("UTF-8"))
    } else {
        Cell::Long(num(s))
    }
}

fn cells(s: &str) -> Vec<Cell> {
    if s == "-" { Vec::new() } else { s.split(',').map(cell).collect() }
}

fn cell_text(c: &Cell) -> String {
    match c {
        Cell::Null => "~".to_string(),
        Cell::Long(n) => n.to_string(),
        Cell::Str(s) => format!("s{}", if s.is_empty() { String::new() } else { hex(s.as_bytes()) }),
    }
}

fn cells_text(row: &[Cell]) -> String {
    if row.is_empty() {
        return "-".to_string();
    }
    row.iter().map(cell_text).collect::<Vec<_>>().join(",")
}

fn chat_text(c: &Chat) -> String {
    format!(
        "{} {} {} {} {} {} {} {} {}",
        c.kind,
        text_hex(Some(&c.from)),
        c.index,
        text_hex(c.to.as_deref()),
        text_hex(Some(&c.text)),
        c.seq,
        c.at,
        u8::from(c.distant),
        longs_text(&c.heard)
    )
}

fn parse_chat(f: &[&str]) -> Chat {
    Chat {
        kind: f[0].to_string(),
        from: text(f[1]).expect("from"),
        index: num(f[2]),
        to: text(f[3]),
        text: text(f[4]).expect("text"),
        seq: num(f[5]),
        at: num(f[6]),
        distant: f[7] == "1",
        heard: longs(f[8]),
    }
}

fn list<T>(s: &str, item: impl Fn(&[i64]) -> T) -> Option<Vec<T>> {
    match s {
        "~" => None,
        "-" => Some(Vec::new()),
        _ => Some(s.split(',').map(|e| item(&e.split(':').map(num).collect::<Vec<_>>())).collect()),
    }
}

fn held_text(h: &Option<Vec<Held>>) -> String {
    list_text(h, |h| format!("{}:{}:{}", h.id, h.amount, h.bits))
}

fn list_text<T>(v: &Option<Vec<T>>, item: impl Fn(&T) -> String) -> String {
    match v {
        None => "~".to_string(),
        Some(v) if v.is_empty() => "-".to_string(),
        Some(v) => v.iter().map(item).collect::<Vec<_>>().join(","),
    }
}

fn detail_lines(out: &mut Vec<String>, prefix: &str, p: &PlayerDetails) {
    out.push(format!("{prefix}dp {} {}", p.key, text_hex(p.name.as_deref())));
    out.push(format!("{prefix}inv {}", held_text(&p.inventory)));
    out.push(format!("{prefix}bank {}", held_text(&p.bank)));
    out.push(format!("{prefix}skills {}", list_text(&p.skills, |k| format!("{}:{}:{}", k.current, k.max, k.xp))));
    out.push(format!("{prefix}quests {}", list_text(&p.quests, |q| format!("{}:{}", q.id, q.stage))));
    let cache = match &p.cache {
        None => "~".to_string(),
        Some(c) if c.is_empty() => "-".to_string(),
        Some(c) => c
            .iter()
            .map(|(k, v)| {
                let v = match v {
                    CacheValue::Int(v) => format!("int:{v}"),
                    CacheValue::Str(v) => format!("string:{}", text_hex(Some(v))),
                    CacheValue::Bool(v) => format!("boolean:{v}"),
                    CacheValue::Long(v) => format!("long:{v}"),
                };
                format!("{}:{v}", text_hex(Some(k)))
            })
            .collect::<Vec<_>>()
            .join(" "),
    };
    out.push(format!("{prefix}cache {cache}"));
    out.push(format!("{prefix}fatigue {}", p.fatigue.map_or("~".to_string(), |f| f.to_string())));
    out.push(format!(
        "{prefix}equip {}",
        list_text(&p.equipment, |w| format!("{}:{}:{}:{}", w.slot, w.id, w.amount, w.bits))
    ));
}

/// What `d` read from `b`, as the generator's `dump` and `decode` write it.
fn decode(d: &mut Decoder, b: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let f = match d.decode(b) {
        Ok(f) => f,
        Err(e) => {
            out.push(match e.format() {
                Some(f) => format!("! unknown {f} {e}"),
                None => format!("! {e}"),
            });
            return out;
        }
    };
    match f {
        Frame::Hello(h) => out.push(format!(
            "| hello {} {} {} {} {}",
            h.world,
            text_hex(h.realm.as_deref()),
            text_hex(h.name.as_deref()),
            h.interval,
            h.tick_ms
        )),
        Frame::Tick(t) => {
            let sizes: Vec<String> = d.sizes().iter().map(i32::to_string).collect();
            out.push(format!("| tick {} {} {}", t.tick, u8::from(t.full), sizes.join(",")));
            let names: Vec<&str> = t.classes.iter().map(|(c, _)| *c).collect();
            out.push(format!("| classes {}", names.join(",")));
            for (cls, c) in &t.classes {
                for u in &c.u {
                    out.push(format!("| u {cls} {}", cells_text(u)));
                }
                for p in &c.p {
                    out.push(format!("| p {cls} {}", cells_text(p)));
                }
                if !c.r.is_empty() {
                    out.push(format!("| r {cls} {}", longs_text(&c.r)));
                }
            }
            for c in &t.chat {
                out.push(format!("| chat {}", chat_text(c)));
            }
            for b in &t.bubbles {
                out.push(format!("| bubble {} {} {} {} {} {}", b.x, b.z, b.kind, b.flags, b.about_x, b.about_z));
            }
            for p in &t.projectiles {
                out.push(format!(
                    "| shot {} {} {} {} {}",
                    u8::from(p.from_npc),
                    p.from,
                    u8::from(p.to_npc),
                    p.to,
                    p.type_
                ));
            }
            for x in &t.ticks {
                out.push(format!("| time {} {} {} {} {}", x.tick, x.micros, x.late_micros, x.allocated_kib, x.players));
            }
            for m in &t.memory {
                out.push(format!(
                    "| mem {} {} {} {} {} {}",
                    m.tick, m.used_kib, m.committed_kib, m.collections, m.paused_ms, m.last_pause_ms
                ));
            }
        }
        Frame::Details(x) => {
            out.push(format!("| details {} {}", x.tick, x.players.len()));
            for p in &x.players {
                detail_lines(&mut out, "| ", p);
            }
        }
    }
    out
}

fn state(d: &Decoder) -> Vec<String> {
    let mut out = Vec::new();
    for cls in world_wire::CLASSES {
        out.push(format!("| keys {cls} {}", longs_text(d.keys(cls).as_slice())));
        for (key, row) in d.rows(cls).iter() {
            out.push(format!("| row {cls} {key} {}", cells_text(row)));
        }
    }
    out
}

/// Inflates a raw-deflated stream with flate2's own inflater.
fn inflated(b: &[u8]) -> Vec<u8> {
    let mut d = flate2::Decompress::new(false);
    let mut out = Vec::with_capacity(b.len() * 8 + 64);
    loop {
        let before = d.total_in() as usize;
        out.reserve(out.len() + 1024);
        let status = d.decompress_vec(&b[before..], &mut out, flate2::FlushDecompress::None).expect("inflates");
        if status == flate2::Status::StreamEnd {
            return out;
        }
    }
}

/// Java's deflated `z` of `frame` against ours: packed where Java's was, and then of `frame`; else `frame` itself.
fn check_deflated(at: &str, frame: &[u8], z: &[u8]) {
    let ours = world_wire::deflated(frame);
    assert_eq!(hex(&ours), hex(z), "{at}: Java's deflated frame, {} bytes into {}", frame.len(), z.len());
    if z != frame {
        assert_eq!(hex(&inflated(&ours[1..])), hex(frame), "{at}: it inflates to the frame");
    }
}

/// One stream's items' lines, one after another.
struct Lines<'a> {
    lines: std::iter::Peekable<std::iter::Enumerate<std::str::Lines<'a>>>,
}

impl<'a> Lines<'a> {
    fn next(&mut self) -> Option<(usize, &'a str)> {
        self.lines.next().map(|(i, l)| (i + 1, l))
    }

    fn peek(&mut self) -> Option<&'a str> {
        self.lines.peek().map(|(_, l)| *l)
    }

    /// The `=` line's bytes.
    fn bytes(&mut self) -> Vec<u8> {
        let (n, l) = self.next().expect("a = line");
        unhex(l.strip_prefix("= ").unwrap_or_else(|| panic!("line {n}: no bytes: {l}")))
    }

    /// The `|` and `!` lines that follow.
    fn results(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        while let Some(l) = self.peek() {
            if !l.starts_with("| ") && !l.starts_with("! ") {
                break;
            }
            out.push(self.next().expect("a line").1.to_string());
        }
        out
    }

    /// The body lines of an item, up to its `=`.
    fn body(&mut self) -> Vec<&'a str> {
        let mut out = Vec::new();
        while let Some(l) = self.peek() {
            if l.starts_with("= ") {
                break;
            }
            out.push(self.next().expect("a line").1);
        }
        out
    }
}

fn compare(at: &str, want: &[String], got: &[String]) {
    if want != got {
        let mut msg = String::new();
        for i in 0..want.len().max(got.len()) {
            let w = want.get(i).map_or("", String::as_str);
            let g = got.get(i).map_or("", String::as_str);
            let _ = writeln!(msg, "{} want {w}\n  got  {g}", if w == g { " " } else { "*" });
        }
        panic!("{at}: the decoder read otherwise:\n{msg}");
    }
}

#[allow(clippy::large_enum_variant)]
enum Op {
    Gone(i64),
    Full(i64, Row),
    Patch(i64, Row, Row),
}

fn ops<'c>(classes: &'c mut [(&'static str, Keys, Vec<Op>)], at: &str) -> &'c mut Vec<Op> {
    classes.last_mut().map(|c| &mut c.2).unwrap_or_else(|| panic!("{at}: an op before its class"))
}

/// A tick frame's inputs, rebuilt; `sent` the rows the reader holds, as the generator's simulation keeps them, made
/// the rows it holds after the frame.
fn tick(at: &str, head: &[&str], body: &[&str], sent: &mut [BTreeMap<i64, Arc<Row>>; 5]) -> Vec<u8> {
    let tick = num(head[1]);
    let full = head[2] == "1";
    let speakers = head[3] == "1";
    let mut classes: Vec<(&'static str, Keys, Vec<Op>)> = Vec::new();
    let mut chat = Vec::new();
    let mut bubbles = Vec::new();
    let mut shots = Vec::new();
    let mut ticks = Vec::new();
    let mut memory = Vec::new();
    for l in body {
        let f: Vec<&str> = l.split(' ').collect();
        match f[0] {
            "cls" => {
                let cls = world_wire::CLASSES.iter().find(|c| **c == f[1]).expect("a class");
                classes.push((cls, Keys::of(longs(f[2])), Vec::new()));
            }
            "gone" => ops(&mut classes, at).push(Op::Gone(num(f[1]))),
            "full" => ops(&mut classes, at).push(Op::Full(num(f[1]), Row::of(&cells(f[2])))),
            "patch" => ops(&mut classes, at).push(Op::Patch(num(f[1]), Row::of(&cells(f[2])), Row::of(&cells(f[3])))),
            "chat" => chat.push(parse_chat(&f[1..])),
            "bubble" => bubbles.push(Bubble {
                x: num(f[1]),
                z: num(f[2]),
                kind: num(f[3]),
                flags: num(f[4]),
                about_x: num(f[5]),
                about_z: num(f[6]),
            }),
            "shot" => shots.push(Projectile {
                from_npc: f[1] == "1",
                from: num(f[2]),
                to_npc: f[3] == "1",
                to: num(f[4]),
                type_: num(f[5]),
            }),
            "time" => ticks.push(TickTime {
                tick: num(f[1]),
                micros: num(f[2]),
                late_micros: num(f[3]),
                allocated_kib: num(f[4]),
                players: num(f[5]),
            }),
            "mem" => memory.push(Memory {
                tick: num(f[1]),
                used_kib: num(f[2]),
                committed_kib: num(f[3]),
                collections: num(f[4]),
                paused_ms: num(f[5]),
                last_pause_ms: num(f[6]),
            }),
            _ => panic!("{at}: a line of a tick: {l}"),
        }
    }
    let mut changes = Vec::new();
    for (cls, held, ops) in &classes {
        let mut c = Changes::new(held.clone());
        for op in ops {
            match op {
                Op::Gone(k) => c.gone(*k),
                Op::Full(k, row) => c.full(*k, Arc::new(row.clone())),
                Op::Patch(k, was, now) => c.patch(*k, Arc::new(was.clone()), Arc::new(now.clone())),
            }
        }
        changes.push((*cls, c));
    }
    for (ci, cls) in world_wire::CLASSES.iter().enumerate() {
        if full {
            sent[ci].clear();
        }
        if let Some((_, _, ops)) = classes.iter().find(|(c, _, _)| c == cls) {
            for op in ops {
                match op {
                    Op::Gone(k) => {
                        sent[ci].remove(k);
                    }
                    Op::Full(k, row) | Op::Patch(k, _, row) => {
                        sent[ci].insert(*k, Arc::new(row.clone()));
                    }
                }
            }
        }
    }
    let players = sent[0].clone();
    let fun: &world_wire::Speakers<'_> = &|key: i64| players.get(&key).cloned();
    let b = world_wire::tick(
        tick,
        full,
        &changes,
        &chat,
        if speakers { Some(fun) } else { None },
        &bubbles,
        &shots,
        &ticks,
        &memory,
    );
    for (cls, c) in &changes {
        let after = c.after();
        let want: Keys =
            Keys::of(sent[world_wire::CLASSES.iter().position(|x| x == cls).expect("a class")].keys().copied());
        assert_eq!(after, want, "{at}: {cls}'s keys after the frame");
    }
    b
}

fn details(at: &str, head: &[&str], body: &[&str]) -> Vec<u8> {
    let tick = num(head[1]);
    let mut players: Vec<PlayerDetails> = Vec::new();
    for l in body {
        let (what, rest) = l.split_once(' ').unwrap_or_else(|| panic!("{at}: {l}"));
        if what == "dp" {
            let (key, name) = rest.split_once(' ').expect("a key and a name");
            players.push(PlayerDetails { key: num(key), name: text(name), ..PlayerDetails::default() });
            continue;
        }
        let p = players.last_mut().expect("a player");
        match what {
            "inv" => p.inventory = list(rest, |v| Held { id: v[0], amount: v[1], bits: v[2] }),
            "bank" => p.bank = list(rest, |v| Held { id: v[0], amount: v[1], bits: v[2] }),
            "skills" => p.skills = list(rest, |v| Skill { current: v[0], max: v[1], xp: v[2] }),
            "quests" => p.quests = list(rest, |v| QuestStage { id: v[0], stage: v[1] }),
            "fatigue" => p.fatigue = if rest == "~" { None } else { Some(num(rest)) },
            "equip" => p.equipment = list(rest, |v| Worn { slot: v[0], id: v[1], amount: v[2], bits: v[3] }),
            "cache" => {
                p.cache = match rest {
                    "~" => None,
                    "-" => Some(Vec::new()),
                    _ => Some(
                        rest.split(' ')
                            .map(|e| {
                                let mut f = e.splitn(3, ':');
                                let key = text(f.next().expect("a key")).expect("a key");
                                let kind = f.next().expect("a kind");
                                let v = f.next().expect("a value");
                                let value = match kind {
                                    "int" => CacheValue::Int(v.parse().expect("an int")),
                                    "string" => CacheValue::Str(text(v).expect("a string")),
                                    "boolean" => CacheValue::Bool(v == "true"),
                                    _ => CacheValue::Long(num(v)),
                                };
                                (key, value)
                            })
                            .collect(),
                    ),
                }
            }
            _ => panic!("{at}: a line of details: {l}"),
        }
    }
    world_wire::details(tick, &players)
}

#[test]
fn world_wire_matches_java() {
    let mut lines = Lines { lines: VECTORS.lines().enumerate().peekable() };
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut decoder = Decoder::new();
    let mut sent: [BTreeMap<i64, Arc<Row>>; 5] = Default::default();
    let mut last: Vec<u8> = Vec::new();
    let mut stream = String::new();
    while let Some((n, line)) = lines.next() {
        if line.starts_with('#') {
            continue;
        }
        let head: Vec<&str> = line.split(' ').collect();
        let at = format!("line {n} (stream {stream}, {})", head[0]);
        *counts.entry(head[0]).or_default() += 1;
        match head[0] {
            "stream" => {
                stream = line["stream ".len()..].to_string();
                decoder = Decoder::new();
                sent = Default::default();
            }
            "end" => {}
            "hello" => {
                let b = world_wire::hello(
                    num(head[1]) as i32,
                    text(head[2]).as_deref(),
                    text(head[3]).as_deref(),
                    num(head[4]) as i32,
                    num(head[5]) as i32,
                );
                let want = lines.bytes();
                assert_eq!(hex(&b), hex(&want), "{at}: the bytes");
                compare(&at, &lines.results(), &decode(&mut decoder, &want));
                last = want;
            }
            "tick" => {
                let body = lines.body();
                for (ci, cls) in world_wire::CLASSES.iter().enumerate() {
                    let held: Option<&&str> = body.iter().find(|l| l.starts_with(&format!("cls {cls} ")));
                    if let (Some(l), false) = (held, head[2] == "1") {
                        let held = Keys::of(longs(l.rsplit(' ').next().expect("keys")));
                        assert_eq!(&held, decoder.keys(cls), "{at}: {cls}'s keys the reader holds");
                        assert_eq!(held.as_slice(), sent[ci].keys().copied().collect::<Vec<_>>(), "{at}: {cls}'s rows");
                    }
                }
                let b = tick(&at, &head, &body, &mut sent);
                let want = lines.bytes();
                assert_eq!(hex(&b), hex(&want), "{at}: the bytes");
                compare(&at, &lines.results(), &decode(&mut decoder, &want));
                last = want;
            }
            "details" => {
                let body = lines.body();
                let b = details(&at, &head, &body);
                let want = lines.bytes();
                assert_eq!(hex(&b), hex(&want), "{at}: the bytes");
                compare(&at, &lines.results(), &decode(&mut decoder, &want));
                last = want;
            }
            "deflate" => {
                let z = lines.bytes();
                check_deflated(&at, &last, &z);
                compare(&at, &lines.results(), &decode(&mut decoder, &z));
            }
            "squeeze" => {
                let frame = unhex(head[1]);
                let z = lines.bytes();
                check_deflated(&at, &frame, &z);
            }
            "raw" => {
                let b = unhex(head[1]);
                compare(&at, &lines.results(), &decode(&mut decoder, &b));
            }
            "state" => compare(&at, &lines.results(), &state(&decoder)),
            _ => panic!("{at}: an item of no kind: {line}"),
        }
    }
    assert!(counts.get("tick").copied().unwrap_or(0) > 500, "{counts:?}");
    assert!(counts.get("raw").copied().unwrap_or(0) > 500, "{counts:?}");
}

#[test]
fn keys_with_and_rank() {
    let k = Keys::of([5, 1, 9]);
    assert_eq!(k.as_slice(), [1, 5, 9]);
    assert_eq!(k.rank(9), Some(2));
    assert_eq!(k.rank(4), None);
    assert_eq!(k.with(&[5], &[0, 9, 12]).as_slice(), [0, 1, 9, 12]);
}

#[test]
#[should_panic(expected = "a key twice: 3")]
fn keys_twice() {
    Keys::of([3, 3]);
}

#[test]
#[should_panic(expected = "a key the reader does not hold: 7")]
fn a_patch_of_a_key_not_held() {
    let mut c = Changes::new(Keys::empty());
    c.gone(7);
    world_wire::section(&mut world_wire::Buf::new(16), &c, 0);
}

/// tests/vectors/WorldWireFailureVectors.java's frames, each a negative varint followed by a later rule the frame also
/// breaks, or a later rule alone: the writer answers what Java threw first, as its `toString`, and never panics.
mod failures {
    use super::*;

    const FAILURES: &str = include_str!("vectors/world-wire-failures.txt");
    const W: usize = 22;

    fn row(key: i64, name: &str) -> Vec<Cell> {
        let mut r = vec![Cell::Null; W];
        r[0] = Cell::Long(key);
        r[1] = Cell::Long(0);
        r[world_wire::X] = Cell::Long(120);
        r[world_wire::Z] = Cell::Long(650);
        r[world_wire::NAME] = Cell::str(name);
        r
    }

    fn with(mut r: Vec<Cell>, col: usize, v: Cell) -> Vec<Cell> {
        r[col] = v;
        r
    }

    fn arc(r: Vec<Cell>) -> Arc<Row> {
        Arc::new(Row::of(&r))
    }

    fn chat(kind: &str, text: &str, seq: i64, at: i64, heard: Vec<i64>) -> Chat {
        Chat {
            kind: kind.to_string(),
            from: "Al".to_string(),
            index: 1,
            to: None,
            text: text.to_string(),
            seq,
            at,
            distant: false,
            heard,
        }
    }

    fn tick(classes: &[(&str, Changes)], chat: &[Chat], ticks: &[TickTime]) -> Result<Vec<u8>, String> {
        world_wire::try_tick(9, false, classes, chat, None, &[], &[], ticks, &[])
    }

    fn run(name: &str) -> Result<Vec<u8>, String> {
        let s = |v: &str| Cell::str(v);
        match name {
            "negative-place-then-unheld-patch" => {
                let mut c = Changes::new(Keys::of([1]));
                c.full(2, arc(with(row(2, "Bo"), world_wire::X, Cell::Long(-5))));
                c.patch(7, arc(row(7, "Cy")), arc(with(row(7, "Cy"), world_wire::X, Cell::Long(121))));
                tick(&[("players", c)], &[], &[])
            }
            "negative-flags-then-bad-worn" => {
                let mut c = Changes::default();
                c.full(1, arc(with(row(1, "Al"), world_wire::FLAGS, Cell::Long(-1))));
                c.full(2, arc(with(row(2, "Bo"), world_wire::WORN, s("junk"))));
                tick(&[("players", c)], &[], &[])
            }
            "negative-id-then-unknown-chat-kind" => {
                let mut c = Changes::default();
                c.full(1, arc(with(row(1, "Al"), world_wire::ID, Cell::Long(-1))));
                tick(&[("npcs", c)], &[chat("shout", "hi", 0, 0, vec![])], &[])
            }
            "negative-time-then-unheld-gone" => {
                let mut c = Changes::default();
                c.gone(44);
                let t = TickTime { tick: 12, micros: 1, late_micros: 1, allocated_kib: -1, players: -1 };
                tick(&[("objects", c)], &[], &[t])
            }
            "negative-patch-then-row-without-place" => {
                let mut c = Changes::new(Keys::of([1, 2]));
                c.full(3, arc(with(row(3, "Cy"), world_wire::Z, Cell::Long(-9))));
                let gone = with(with(row(2, "Bo"), world_wire::X, Cell::Null), world_wire::Z, Cell::Null);
                c.patch(2, arc(row(2, "Bo")), arc(gone));
                tick(&[("players", c)], &[], &[])
            }
            "bad-worn" => {
                let mut c = Changes::default();
                c.full(1, arc(with(row(1, "Al"), world_wire::WORN, s("junk"))));
                tick(&[("players", c)], &[], &[])
            }
            "worn-not-a-number" => {
                let mut c = Changes::default();
                c.full(1, arc(with(row(1, "Al"), world_wire::WORN, s("1:x:2"))));
                tick(&[("players", c)], &[], &[])
            }
            "row-without-place" => {
                let mut c = Changes::new(Keys::of([2]));
                c.patch(2, arc(row(2, "Bo")), arc(with(row(2, "Bo"), world_wire::X, Cell::Null)));
                tick(&[("players", c)], &[], &[])
            }
            "unheld-gone" => {
                let mut c = Changes::default();
                c.gone(5);
                tick(&[("ground", c)], &[], &[])
            }
            "chat-read-apart" => {
                tick(&[], &[chat("public", "a", 3, 100, vec![]), chat("public", "b", 4, 101, vec![])], &[])
            }
            "chat-heard-out-of-order" => tick(&[], &[chat("public", "a", 3, 100, vec![5, 4])], &[]),
            "negative-interval-hello" => world_wire::try_hello(1, Some("r"), Some("W1"), -3, 640),
            "fine" => {
                let mut c = Changes::default();
                c.full(1, arc(row(1, "Al")));
                tick(&[("players", c)], &[], &[])
            }
            other => panic!("no case {other}"),
        }
    }

    #[test]
    fn each_frame_fails_with_what_java_threw_first() {
        let mut cases = 0;
        for line in FAILURES.lines() {
            let (name, threw) = line.split_once('\t').expect("a case and what Java threw");
            let got = run(name);
            match threw {
                "-" => assert!(got.is_ok(), "{name}: {got:?}"),
                _ => assert_eq!(got.err().as_deref(), Some(threw), "{name}"),
            }
            cases += 1;
        }
        assert_eq!(cases, 13);
    }
}
