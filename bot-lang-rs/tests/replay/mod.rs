//! The corpus the lab's TypeScript host recorded, and hosts that answer as the lab's did: `Replay` checks each call against the
//! recording before it answers; `Quick` answers from answers decoded beforehand, for the benchmarks.

#![allow(dead_code)]

use bot_lang::api::{Command, CompareOp, DEF_KINDS, MAX_DEPTH, MAX_PUT, Name, def_kind};
use bot_lang::{Cx, Host, Machine, Made, MarkKind, Outcome, Program, Vals, Value};
use serde_json::value::RawValue;
use serde_json::{Value as Json, json};
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

/// The corpus, read once a process. Its recordings stay text until each is asked for: all of them read at once are
/// some 7 GB of values, one at a time a few hundred MB.
pub struct Corpus {
    pub programs: Json,
    pub vectors: Json,
    recordings: Vec<&'static RawValue>,
}

impl Corpus {
    /// Each recording, read as it is reached.
    pub fn recordings(&self) -> impl Iterator<Item = Json> + '_ {
        self.recordings.iter().map(|r| serde_json::from_str(r.get()).expect("a recording's JSON"))
    }

    /// The corpus's file written again, each recording `changed` gives (by its place) in place of its own; the
    /// programs and vectors as they are.
    pub fn rewrite(&self, changed: &HashMap<usize, String>) {
        use std::io::Write;
        let mut json = String::new();
        flate2::read::GzDecoder::new(std::fs::File::open(PATH).expect("the corpus"))
            .read_to_string(&mut json)
            .expect("the corpus, gunzipped");
        let top: HashMap<&str, &RawValue> = serde_json::from_str(&json).expect("the corpus's JSON");
        let mut out = String::with_capacity(json.len());
        out += "{\"programs\":";
        out += top["programs"].get();
        out += ",\"recordings\":[";
        for (i, r) in self.recordings.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out += changed.get(&i).map_or(r.get(), String::as_str);
        }
        out += "],\"vectors\":";
        out += top["vectors"].get();
        out.push('}');
        let file = std::fs::File::create(PATH).expect("the corpus, written");
        let mut gz = flate2::write::GzEncoder::new(file, flate2::Compression::best());
        gz.write_all(out.as_bytes()).expect("the corpus, written");
        gz.finish().expect("the corpus, written");
    }
}

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus.json.gz");

pub fn corpus() -> &'static Corpus {
    static CORPUS: OnceLock<Corpus> = OnceLock::new();
    CORPUS.get_or_init(|| {
        let file = std::fs::File::open(PATH).unwrap_or_else(|e| panic!("{PATH}: {e}"));
        let mut json = String::new();
        flate2::read::GzDecoder::new(file).read_to_string(&mut json).expect("the corpus, gunzipped");
        let json: &'static str = json.leak();
        let mut top: HashMap<&str, &'static RawValue> = serde_json::from_str(json).expect("the corpus's JSON");
        let mut part = |k: &str| top.remove(k).unwrap_or_else(|| panic!("the corpus has no {k}"));
        let programs = serde_json::from_str(part("programs").get()).expect("the corpus's programs");
        let vectors = serde_json::from_str(part("vectors").get()).expect("the corpus's vectors");
        let recordings = serde_json::from_str(part("recordings").get()).expect("the corpus's recordings");
        Corpus { programs, vectors, recordings }
    })
}

pub fn program(corpus: &Corpus, name: &str) -> Program {
    let ir = |n: &str| corpus.programs[n].as_str().unwrap_or_else(|| panic!("no program {n}")).to_owned();
    Program::load(&ir(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A packet, as the recording has it: an index into the host's packets.
pub type Packet = u32;

/// A number as the corpus writes it.
pub fn num(x: f64) -> Json {
    if x.is_nan() || x.is_infinite() || (x == 0.0 && x.is_sign_negative()) {
        let s = if x.is_nan() {
            "NaN"
        } else if x.is_infinite() {
            if x > 0.0 { "Infinity" } else { "-Infinity" }
        } else {
            "-0"
        };
        return json!({ "n": s });
    }
    if x.fract() == 0.0 && (0.0..18_446_744_073_709_551_616.0).contains(&x) {
        return json!(x as u64);
    }
    if x.fract() == 0.0 && (-9_223_372_036_854_775_808.0..0.0).contains(&x) {
        return json!(x as i64);
    }
    json!(x)
}

pub fn num_of(j: &Json) -> f64 {
    match j {
        Json::Number(n) => n.as_f64().expect("a number"),
        _ => match j["n"].as_str() {
            Some("NaN") => f64::NAN,
            Some("Infinity") => f64::INFINITY,
            Some("-Infinity") => f64::NEG_INFINITY,
            Some("-0") => -0.0,
            _ => panic!("not a number: {j}"),
        },
    }
}

/// What both hosts share: the kinds of handle by name, and the packets made.
#[derive(Default)]
pub struct Book {
    pub kinds: Vec<String>,
    pub packets: Vec<Json>,
}

impl Book {
    pub fn kind(&mut self, name: &str) -> u8 {
        match self.kinds.iter().position(|k| k == name) {
            Some(i) => i as u8,
            None => {
                self.kinds.push(name.to_owned());
                (self.kinds.len() - 1) as u8
            }
        }
    }

    /// A value as the corpus writes it: a Set as the list of its keys, a Map as
    /// the list of its `[key, value]` lists, undefined past `MAX_DEPTH` lists deep or `MAX_PUT` values.
    pub fn enc(&self, vals: &Vals<Packet>, v: &Value<Packet>) -> Json {
        let mut left = MAX_PUT;
        self.enc_in(vals, v, 0, &mut left)
    }

    fn enc_in(&self, vals: &Vals<Packet>, v: &Value<Packet>, deep: u8, left: &mut u32) -> Json {
        if *left == 0 || deep > MAX_DEPTH {
            return json!({"u": 1});
        }
        *left -= 1;
        match v {
            Value::Undef => json!({"u": 1}),
            Value::Null => Json::Null,
            Value::Bool(b) => json!(b),
            Value::Num(n) => num(*n),
            Value::Tick(t, _) => json!({"t": num(*t)}),
            Value::Handle { kind, id, .. } => {
                let k = &self.kinds[*kind as usize];
                json!({"h": k, "of": {"kind": k, "id": *id as i64}})
            }
            Value::Def { kind, id } => json!({"d": DEF_KINDS[*kind as usize], "id": id}),
            _ => {
                if let Some(s) = vals.str(v) {
                    return json!(s);
                }
                if let Some((cmd, p)) = vals.cmd(v) {
                    return json!({"c": cmd.as_str(), "p": self.packets[*p as usize]});
                }
                if let Some(fields) = vals.fields(v) {
                    return Json::Object(
                        fields.iter().map(|(k, x)| (k.clone(), self.enc_in(vals, x, deep + 1, left))).collect(),
                    );
                }
                if let Some((map, items)) = vals.entries(v) {
                    let step = if map { 2 } else { 1 };
                    return Json::Array(
                        items
                            .chunks(step)
                            .map(|e| {
                                let mut e = e.iter().map(|x| self.enc_in(vals, x, deep + 1, left));
                                if map { Json::Array(e.collect()) } else { e.next().expect("a key") }
                            })
                            .collect(),
                    );
                }
                let n = vals.len(v).expect("a list");
                Json::Array((0..n).map(|i| self.enc_in(vals, &vals.item(v, i), deep + 1, left)).collect())
            }
        }
    }

    pub fn encs(&self, vals: &Vals<Packet>, args: Option<&[Value<Packet>]>) -> Json {
        match args {
            None => Json::Null,
            Some(a) => Json::Array(a.iter().map(|v| self.enc(vals, v)).collect()),
        }
    }

    /// A recorded answer, made a value of the tick's.
    pub fn dec(&mut self, cx: &mut Cx<Packet>, j: &Json) -> Value<Packet> {
        match j {
            Json::Null => Value::Null,
            Json::Bool(b) => Value::Bool(*b),
            Json::Number(_) => Value::Num(num_of(j)),
            Json::String(s) => cx.text(s),
            Json::Array(items) => {
                let vs: Vec<_> = items.iter().map(|x| self.dec(cx, x)).collect();
                let start = cx.list_start();
                for v in vs {
                    cx.push_item(v);
                }
                cx.list_from(start)
            }
            Json::Object(o) => {
                if o.contains_key("u") {
                    Value::Undef
                } else if o.contains_key("n") {
                    Value::Num(num_of(j))
                } else if let Some(t) = o.get("t") {
                    Value::tick(num_of(t))
                } else if let Some(h) = o.get("h").and_then(|h| h.as_str()) {
                    let kind = self.kind(h);
                    cx.handle(kind, j["of"]["id"].as_i64().expect("a handle's id") as u64)
                } else if o.contains_key("d") {
                    let (kind, id) = def_of(j);
                    Value::Def { kind, id }
                } else {
                    panic!("an answer: {j}")
                }
            }
        }
    }
}

/// A def as the corpus writes it: `{"d": kind, "id": id}`.
pub fn def_of(j: &Json) -> (u8, i32) {
    let kind = j["d"].as_str().expect("a def's kind");
    let kind = def_kind(kind).unwrap_or_else(|| panic!("no def kind {kind}"));
    (kind, j["id"].as_i64().expect("a def's id") as i32)
}

/// A host that answers each call as the recording does, after checking the call is the one recorded.
pub struct Replay<'c> {
    pub book: Book,
    pub calls: &'c [Json],
    pub pos: usize,
    pub at: String,
    /// For the corpus's regeneration (tests/equivalence.rs): each call answered by the first recorded the same not
    /// answered yet, past others that are no commands, and a recorded read not asked passed over where the tick was
    /// answered the same before. `order` and `dropped` say what the tick came to.
    pub rewrite: bool,
    /// Where `rewrite`: the entries answered, each a call and what the host charged and faulted before it, as asked.
    pub order: Vec<usize>,
    /// Where `rewrite`: the reads recorded and not asked, and what the host charged before them.
    pub dropped: Vec<usize>,
    used: Vec<bool>,
}

pub fn kind_of(c: &Json) -> Option<&str> {
    c.get(0).and_then(|k| k.as_str())
}

fn host_part(c: &Json) -> bool {
    matches!(kind_of(c), Some("charge" | "fault"))
}

impl<'c> Replay<'c> {
    pub fn new() -> Self {
        Replay {
            book: Book::default(),
            calls: &[],
            pos: 0,
            at: String::new(),
            rewrite: false,
            order: Vec::new(),
            dropped: Vec::new(),
            used: Vec::new(),
        }
    }

    pub fn set(&mut self, calls: &'c [Json], at: String) {
        self.calls = calls;
        self.pos = 0;
        self.at = at;
        self.order.clear();
        self.dropped.clear();
        self.used.clear();
        self.used.resize(calls.len(), false);
    }

    /// Every call recorded made; a name the trace's words asked (`shown`) left for a run without the trace.
    pub fn done(&mut self) {
        if self.rewrite {
            return self.done_rewriting();
        }
        self.past_shown();
        assert_eq!(self.pos, self.calls.len(), "{}: {} of {} host calls made", self.at, self.pos, self.calls.len());
    }

    fn done_rewriting(&mut self) {
        let mut k = 0;
        while k < self.calls.len() {
            if self.used[k] || kind_of(&self.calls[k]) == Some("shown") {
                k += 1;
                continue;
            }
            let mut q = k;
            while q < self.calls.len() && host_part(&self.calls[q]) {
                q += 1;
            }
            let c = self.calls.get(q).unwrap_or_else(|| panic!("{}: entry {k} not taken", self.at));
            let charged_only = self.calls[k..q].iter().all(|c| kind_of(c) == Some("charge"));
            let asked_before = (0..self.calls.len()).any(|u| self.used[u] && self.calls[u] == *c);
            assert!(
                kind_of(c) != Some("command") && charged_only && asked_before && !self.used[q],
                "{}: call {q} not made: {c}",
                self.at
            );
            self.dropped.extend(k..=q);
            k = q + 1;
        }
    }

    /// Past the names the trace's words asked, which a run without the trace does not ask.
    fn past_shown(&mut self) {
        while self.calls.get(self.pos).and_then(|c| c.get(0)).and_then(|k| k.as_str()) == Some("shown") {
            self.pos += 1;
        }
    }

    /// Where `rewrite`: the first call recorded as `call` not answered yet, past others that are no commands; what
    /// the host charged and faulted before it charged to `cx` and faulted; the answer.
    fn take(&mut self, cx: &mut Cx<Packet>, call: Json) -> &'c Json {
        let found = (0..self.calls.len())
            .filter(|&k| !self.used[k] && !host_part(&self.calls[k]))
            .take_while(|&k| {
                let c = self.calls[k].as_array().expect("a call");
                c[..c.len() - 1] == *call.as_array().expect("a call") || kind_of(&self.calls[k]) != Some("command")
            })
            .find(|&k| {
                let c = self.calls[k].as_array().expect("a call");
                c[..c.len() - 1] == *call.as_array().expect("a call")
            });
        let Some(k) = found else { panic!("{}: call not recorded: {call}", self.at) };
        let mut g = k;
        while g > 0 && !self.used[g - 1] && host_part(&self.calls[g - 1]) {
            g -= 1;
        }
        for h in g..k {
            match self.calls[h].as_array().expect("an entry").as_slice() {
                [_, Json::String(m)] if kind_of(&self.calls[h]) == Some("fault") => cx.fault(m),
                [_, n] => cx.charge(n.as_u64().expect("units") as u32),
                _ => unreachable!("a charge or a fault"),
            }
        }
        for h in g..=k {
            self.used[h] = true;
            self.order.push(h);
        }
        self.calls[k].as_array().expect("a call").last().expect("an answer")
    }

    /// The next call recorded, checked against `call`, the answer cut: the answer. What the host charged and faulted
    /// as it answered, recorded before it, is charged to `cx` and faulted.
    fn next(&mut self, cx: &mut Cx<Packet>, call: Json) -> &'c Json {
        if self.rewrite {
            return self.take(cx, call);
        }
        if call.get(0).and_then(|k| k.as_str()) != Some("shown") {
            self.past_shown();
        }
        while let Some(c) = self.calls.get(self.pos).and_then(|c| c.as_array()) {
            match c.as_slice() {
                [Json::String(k), n] if k == "charge" => cx.charge(n.as_u64().expect("units") as u32),
                [Json::String(k), Json::String(m)] if k == "fault" => cx.fault(m),
                _ => break,
            }
            self.pos += 1;
        }
        let Some(want) = self.calls.get(self.pos) else {
            panic!("{}: call {} not recorded: {call}", self.at, self.pos);
        };
        let want = want.as_array().expect("a call");
        let (answer, asked) = want.split_last().expect("a call");
        assert_eq!(&call, &Json::Array(asked.to_vec()), "{}: call {}", self.at, self.pos);
        self.pos += 1;
        answer
    }
}

impl Host for Replay<'_> {
    type Packet = Packet;

    fn kind_name(&self, kind: u8) -> &str {
        &self.book.kinds[kind as usize]
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, cx: &mut Cx<Packet>, name: Name, args: Option<&[Value<Packet>]>) -> Value<Packet> {
        let call = json!(["bot", name.as_str(), self.book.encs(&cx.vals(), args)]);
        let a = self.next(cx, call);
        self.book.dec(cx, a)
    }

    fn member(
        &mut self,
        cx: &mut Cx<Packet>,
        kind: u8,
        id: u64,
        name: Name,
        args: Option<&[Value<Packet>]>,
    ) -> Value<Packet> {
        let k = &self.book.kinds[kind as usize];
        let on = json!({"h": k, "of": {"kind": k, "id": id as i64}});
        let call = json!(["member", on, name.as_str(), self.book.encs(&cx.vals(), args)]);
        let a = self.next(cx, call);
        self.book.dec(cx, a)
    }

    fn command(&mut self, cx: &mut Cx<Packet>, cmd: Command, args: &[Value<Packet>]) -> Made<Packet> {
        let call = json!(["command", cmd.as_str(), self.book.encs(&cx.vals(), Some(args))]);
        let a = self.next(cx, call);
        if let Some(c) = a.get("warn").and_then(|c| c.as_str()) {
            return Made::Warn(cx.text(c));
        }
        if let Some(c) = a.get("fault").and_then(|c| c.as_str()) {
            return Made::Fault(cx.text(c));
        }
        let packet = a["p"].clone();
        let idle = packet["k"] == "idle";
        self.book.packets.push(packet);
        let why = cx.text(a["why"].as_str().expect("a why"));
        Made::Packet { packet: (self.book.packets.len() - 1) as u32, why, idle }
    }

    fn compare(
        &mut self,
        cx: &mut Cx<Packet>,
        on: Option<(u8, u64)>,
        name: Name,
        args: &[Value<Packet>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        let on = on.map_or(Json::Null, |(kind, id)| {
            let k = &self.book.kinds[kind as usize];
            json!({"h": k, "of": {"kind": k, "id": id as i64}})
        });
        let call = json!(["compare", on, name.as_str(), self.book.encs(&cx.vals(), Some(args)), op.as_str(), num(rhs)]);
        self.next(cx, call).as_bool()
    }

    fn def(&mut self, cx: &mut Cx<Packet>, kind: u8, id: i32, name: Name) -> Value<Packet> {
        let d = self.book.enc(&cx.vals(), &Value::Def { kind, id });
        let a = self.next(cx, json!(["def", d, name.as_str()]));
        self.book.dec(cx, a)
    }

    fn lookup(
        &mut self,
        cx: &mut Cx<Packet>,
        kind: u8,
        by_name: bool,
        key: &Value<Packet>,
    ) -> Result<Value<Packet>, Value<Packet>> {
        let by = if by_name { "name" } else { "id" };
        let call = json!(["lookup", DEF_KINDS[kind as usize], by, self.book.enc(&cx.vals(), key)]);
        let a = self.next(cx, call);
        match a.get("err").and_then(|e| e.as_str()) {
            Some(e) => Err(cx.text(e)),
            None => Ok(self.book.dec(cx, a)),
        }
    }

    fn lacks(&mut self, cx: &mut Cx<Packet>, v: &Value<Packet>) -> Option<Value<Packet>> {
        let call = json!(["lacks", self.book.enc(&cx.vals(), v)]);
        let a = self.next(cx, call);
        a.as_str().map(|s| cx.text(s))
    }

    fn shown(&mut self, cx: &mut Cx<Packet>, v: &Value<Packet>) -> Option<String> {
        let call = json!(["shown", self.book.enc(&cx.vals(), v)]);
        self.next(cx, call).as_str().map(str::to_owned)
    }
}

/// A tick's result as the corpus holds it.
pub fn enc_outcome(book: &Book, o: &Outcome<Packet>, trace: bool) -> Json {
    let site = |s: &bot_lang::Site| [json!(s.at), json!(s.end), json!(s.file)];
    let sent: Vec<Json> = o
        .sent()
        .iter()
        .map(|x| {
            let [a, e, l] = site(&x.site);
            json!([book.packets[x.packet as usize], x.cmd.as_str(), o.text(x.why), a, e, l])
        })
        .collect();
    let marks: Vec<Json> = o
        .marks()
        .iter()
        .map(|m| {
            let [a, e, l] = site(&m.site);
            match m.kind {
                MarkKind::If { holds, parts } => json!(["if", a, e, l, holds, parts]),
                MarkKind::Test { holds } => json!(["test", a, e, l, holds]),
                MarkKind::Loop { n } => json!(["loop", a, e, l, n]),
                MarkKind::Case { value } => json!(["case", a, e, l, o.text(value)]),
                MarkKind::Ran => json!(["ran", a, e, l]),
                MarkKind::Said { text } => json!(["said", a, e, l, o.text(text)]),
                MarkKind::Step { fun, state, why, source } => {
                    json!(["step", a, e, l, o.name(fun), state.as_str(), o.text(why), source])
                }
            }
        })
        .collect();
    let chain: Vec<Json> = o
        .chain()
        .iter()
        .map(|c| {
            let [a, e, l] = site(&c.site);
            json!([o.name(c.fun), c.f.map_or(-1, i64::from), a, e, l])
        })
        .collect();
    let error = o.error().map_or(Json::Null, |e| {
        let [a, en, l] = site(&e.site);
        json!([e.message, a, en, l])
    });
    let by: serde_json::Map<String, Json> =
        o.by().into_iter().map(|(name, work)| (name.to_owned(), json!(work))).collect();
    let mut j = json!({
        // A tick past its limit is undone, as a run's trace tells it (trace.rs `put_outcome`): it wrote nothing.
        "sent": sent, "chain": chain, "wrote": o.wrote && !o.over, "error": error, "work": o.work, "host": o.host, "by": by,
    });
    if trace {
        j["marks"] = Json::Array(marks);
    }
    j
}

/// A bot's variables as the corpus writes them: the `let`s, or the constants.
pub fn enc_state(book: &Book, m: &Machine<Packet>, p: &Program, bot: &bot_lang::Bot<Packet>, mutable: bool) -> Json {
    let vals = m.vals(p);
    let mut o = serde_json::Map::new();
    for ((name, g), v) in p.globals().zip(bot.globals()) {
        if g.mutable == mutable {
            o.insert(format!("{}#{name}", p.file(g.file)), book.enc(&vals, v));
        }
    }
    Json::Object(o)
}

/// An answer decoded beforehand.
#[derive(Clone)]
pub enum Answer {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Tick(f64),
    Text(String),
    List(Vec<Answer>),
    Handle(u8, u64),
    Def(u8, i32),
    Packet {
        packet: u32,
        why: String,
        idle: bool,
    },
    Warn(String),
    Fault(String),
    Tested(Option<bool>),
    /// Why a lookup found no one def.
    NoDef(String),
    /// Why the realm cannot use an argument; None when it can.
    Lacks(Option<String>),
}

/// A host that answers from answers decoded beforehand, unchecked: what the benchmarks run against, so they measure
/// the runtime and not the recording.
pub struct Quick<'a> {
    pub kinds: &'a [String],
    pub answers: &'a [Answer],
    pub pos: usize,
}

impl Quick<'_> {
    fn make(&self, cx: &mut Cx<Packet>, a: &Answer) -> Value<Packet> {
        match a {
            Answer::Undef => Value::Undef,
            Answer::Null => Value::Null,
            Answer::Bool(b) => Value::Bool(*b),
            Answer::Num(n) => Value::Num(*n),
            Answer::Tick(t) => Value::tick(*t),
            Answer::Text(s) => cx.text(s),
            Answer::Handle(k, id) => cx.handle(*k, *id),
            Answer::Def(kind, id) => Value::Def { kind: *kind, id: *id },
            Answer::List(items) => {
                let start = cx.list_start();
                for x in items {
                    let v = self.make(cx, x);
                    cx.push_item(v);
                }
                cx.list_from(start)
            }
            _ => panic!("not a value"),
        }
    }

    #[inline]
    fn next(&mut self) -> &Answer {
        self.pos += 1;
        &self.answers[self.pos - 1]
    }
}

impl Host for Quick<'_> {
    type Packet = Packet;

    fn kind_name(&self, kind: u8) -> &str {
        &self.kinds[kind as usize]
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, cx: &mut Cx<Packet>, _: Name, _: Option<&[Value<Packet>]>) -> Value<Packet> {
        self.pos += 1;
        self.make(cx, &self.answers[self.pos - 1])
    }

    fn member(&mut self, cx: &mut Cx<Packet>, _: u8, _: u64, _: Name, _: Option<&[Value<Packet>]>) -> Value<Packet> {
        self.pos += 1;
        self.make(cx, &self.answers[self.pos - 1])
    }

    fn command(&mut self, cx: &mut Cx<Packet>, _: Command, _: &[Value<Packet>]) -> Made<Packet> {
        match self.next() {
            Answer::Packet { packet, why, idle } => {
                let (packet, idle) = (*packet, *idle);
                let why = cx.text(why);
                Made::Packet { packet, why, idle }
            }
            Answer::Warn(c) => Made::Warn(cx.text(c)),
            Answer::Fault(c) => Made::Fault(cx.text(c)),
            _ => panic!("not a command's answer"),
        }
    }

    fn def(&mut self, cx: &mut Cx<Packet>, _: u8, _: i32, _: Name) -> Value<Packet> {
        self.pos += 1;
        self.make(cx, &self.answers[self.pos - 1])
    }

    fn lookup(
        &mut self,
        cx: &mut Cx<Packet>,
        _: u8,
        _: bool,
        _: &Value<Packet>,
    ) -> Result<Value<Packet>, Value<Packet>> {
        match self.next() {
            Answer::NoDef(e) => {
                let e = e.clone();
                Err(cx.text(&e))
            }
            a => {
                let a = a.clone();
                Ok(self.make(cx, &a))
            }
        }
    }

    fn lacks(&mut self, cx: &mut Cx<Packet>, _: &Value<Packet>) -> Option<Value<Packet>> {
        match self.next() {
            Answer::Lacks(why) => why.clone().map(|w| cx.text(&w)),
            _ => panic!("not a lack's answer"),
        }
    }

    fn compare(
        &mut self,
        _: &mut Cx<Packet>,
        _: Option<(u8, u64)>,
        _: Name,
        _: &[Value<Packet>],
        _: CompareOp,
        _: f64,
    ) -> Option<bool> {
        match self.next() {
            Answer::Tested(t) => *t,
            _ => panic!("not a test's answer"),
        }
    }
}

/// A recording's ticks as `Quick` answers them: per tick, where its answers start in the one list.
pub struct Decoded {
    pub kinds: Vec<String>,
    pub start: Vec<Answer>,
    pub answers: Vec<Answer>,
    pub ticks: Vec<usize>,
}

pub fn decode(rec: &Json) -> Decoded {
    let mut kinds: Vec<String> = Vec::new();
    let mut packets = 0u32;
    let mut one = |c: &Json, kinds: &mut Vec<String>| -> Answer {
        let c = c.as_array().expect("a call");
        let a = c.last().expect("an answer");
        match c[0].as_str() {
            Some("command") => {
                if let Some(t) = a.get("warn").and_then(|t| t.as_str()) {
                    return Answer::Warn(t.to_owned());
                }
                if let Some(t) = a.get("fault").and_then(|t| t.as_str()) {
                    return Answer::Fault(t.to_owned());
                }
                packets += 1;
                Answer::Packet {
                    packet: packets - 1,
                    why: a["why"].as_str().unwrap_or("").to_owned(),
                    idle: a["p"]["k"] == "idle",
                }
            }
            Some("compare") => Answer::Tested(a.as_bool()),
            Some("lacks") => Answer::Lacks(a.as_str().map(str::to_owned)),
            Some("lookup") => match a.get("err").and_then(|e| e.as_str()) {
                Some(e) => Answer::NoDef(e.to_owned()),
                None => value(a, kinds),
            },
            _ => value(a, kinds),
        }
    };
    fn value(j: &Json, kinds: &mut Vec<String>) -> Answer {
        match j {
            Json::Null => Answer::Null,
            Json::Bool(b) => Answer::Bool(*b),
            Json::Number(_) => Answer::Num(num_of(j)),
            Json::String(s) => Answer::Text(s.clone()),
            Json::Array(items) => Answer::List(items.iter().map(|x| value(x, kinds)).collect()),
            Json::Object(o) if o.contains_key("u") => Answer::Undef,
            Json::Object(o) if o.contains_key("n") => Answer::Num(num_of(j)),
            Json::Object(o) if o.contains_key("t") => Answer::Tick(num_of(&o["t"])),
            Json::Object(o) if o.contains_key("d") => {
                let (kind, id) = def_of(j);
                Answer::Def(kind, id)
            }
            _ => {
                let h = j["h"].as_str().expect("a handle");
                let k = kinds.iter().position(|k| k == h).unwrap_or_else(|| {
                    kinds.push(h.to_owned());
                    kinds.len() - 1
                });
                Answer::Handle(k as u8, j["of"]["id"].as_i64().expect("an id") as u64)
            }
        }
    }
    // What the host charged and faulted is left out, and the names the trace's words asked: the answers alone.
    let call = |c: &&Json| {
        !matches!(c.as_array().and_then(|c| c.first()).and_then(|k| k.as_str()), Some("charge" | "fault" | "shown"))
    };
    let start =
        rec["start"]["calls"].as_array().expect("calls").iter().filter(call).map(|c| one(c, &mut kinds)).collect();
    let mut answers = Vec::new();
    let mut ticks = Vec::new();
    for t in rec["ticks"].as_array().expect("ticks") {
        ticks.push(answers.len());
        for c in t["calls"].as_array().expect("calls").iter().filter(call) {
            answers.push(one(c, &mut kinds));
        }
    }
    ticks.push(answers.len());
    Decoded { kinds, start, answers, ticks }
}
