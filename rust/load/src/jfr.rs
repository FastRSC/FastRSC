//! A JDK Flight Recorder file reader: every event of a `.jfr` file, in file order, with the values the JDK's consumer
//! API gives for them (`jdk.jfr.consumer.RecordingFile.readEvent` and `RecordedObject`'s getters).
//!
//! It decodes as the JDK 27 consumer does: chunk by chunk, each chunk's metadata event declaring the types, its
//! checkpoint events filling the constant pools, resolved before the chunk's events are read. Where the JDK behaves
//! oddly the reader follows it; the comments cite the JDK's `jdk.jfr` sources.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::rc::Rc;

const HEADER_SIZE: u64 = 68;
const BLOCK: u64 = 1 << 20;
/// Nesting past this is refused as bad data, where the JDK recurses until its stack overflows.
const MAX_DEPTH: u32 = 512;

fn bad(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// Every event of the file, in file order, to `f`. A file the JDK cannot read is `InvalidData`.
pub fn read_events(path: &Path, f: impl FnMut(&Event)) -> io::Result<()> {
    Recording::open(path)?.for_each_event(f)
}

/// The file, read through a window of it.
struct Input {
    file: File,
    len: u64,
    buf: Vec<u8>,
    start: u64,
    pos: u64,
}

impl Input {
    fn open(path: &Path) -> io::Result<Input> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Ok(Input { file, len, buf: Vec::new(), start: 0, pos: 0 })
    }

    fn seek(&mut self, pos: i64) -> io::Result<()> {
        self.pos = u64::try_from(pos).map_err(|_| bad(format!("Trying to read at {pos}")))?;
        Ok(())
    }

    fn fill(&mut self) -> io::Result<()> {
        if self.pos >= self.len {
            return Err(bad(format!("Trying to read at {}, but file is only {} bytes.", self.pos, self.len)));
        }
        let n = (self.len - self.pos).min(BLOCK) as usize;
        self.buf.resize(n, 0);
        self.file.seek(SeekFrom::Start(self.pos))?;
        self.file.read_exact(&mut self.buf)?;
        self.start = self.pos;
        Ok(())
    }

    fn index(&self) -> Option<usize> {
        let i = self.pos.checked_sub(self.start)?;
        (i < self.buf.len() as u64).then_some(i as usize)
    }

    fn u8(&mut self) -> io::Result<u8> {
        let i = match self.index() {
            Some(i) => i,
            None => {
                self.fill()?;
                0
            }
        };
        self.pos += 1;
        Ok(self.buf[i])
    }

    fn raw<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut b = [0; N];
        for x in &mut b {
            *x = self.u8()?;
        }
        Ok(b)
    }

    fn raw_i64(&mut self) -> io::Result<i64> {
        Ok(i64::from_be_bytes(self.raw()?))
    }

    /// `RecordingInput.readLong`: 7 bits a byte, low first, for up to 8 bytes, then a 9th byte whole.
    fn varint(&mut self) -> io::Result<i64> {
        if let Some(i) = self.index()
            && self.buf.len() - i >= 9
        {
            let b = &self.buf[i..i + 9];
            let mut ret = 0i64;
            for (k, &x) in b[..8].iter().enumerate() {
                ret |= i64::from(x & 0x7f) << (7 * k);
                if x & 0x80 == 0 {
                    self.pos += k as u64 + 1;
                    return Ok(ret);
                }
            }
            self.pos += 9;
            return Ok(ret | (i64::from(b[8]) << 56));
        }
        let mut ret = 0i64;
        for k in 0..8 {
            let x = self.u8()?;
            ret |= i64::from(x & 0x7f) << (7 * k);
            if x & 0x80 == 0 {
                return Ok(ret);
            }
        }
        Ok(ret | (i64::from(self.u8()?) << 56))
    }

    fn int(&mut self) -> io::Result<i32> {
        Ok(self.varint()? as i32)
    }

    /// `RecordingInput.require`, for a count that is not negative.
    fn require(&self, n: i32) -> io::Result<usize> {
        let n = usize::try_from(n).map_err(|_| bad(format!("Negative size {n}")))?;
        if self.pos + n as u64 > self.len {
            return Err(bad(format!("Size {n} exceeds available data")));
        }
        Ok(n)
    }

    fn bytes(&mut self, n: usize) -> io::Result<Vec<u8>> {
        let mut out = Vec::with_capacity(n);
        while out.len() < n {
            let i = match self.index() {
                Some(i) => i,
                None => {
                    self.fill()?;
                    0
                }
            };
            let take = (n - out.len()).min(self.buf.len() - i);
            out.extend_from_slice(&self.buf[i..i + take]);
            self.pos += take as u64;
        }
        Ok(out)
    }
}

/// `TimeConverter`: the first chunk's, for every chunk of the file (ChunkParser.java:133).
#[derive(Clone, Copy, Debug)]
struct TimeConverter {
    start_ticks: i64,
    start_nanos: i64,
    divisor: f64,
}

impl TimeConverter {
    fn timestamp(&self, ticks: i64) -> i64 {
        self.start_nanos.wrapping_add((ticks.wrapping_sub(self.start_ticks) as f64 / self.divisor) as i64)
    }

    fn timespan(&self, ticks: i64) -> i64 {
        (ticks as f64 / self.divisor) as i64
    }
}

/// The types `ObjectFactory.create` makes typed objects of, by their constant pools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Thread,
    Frame,
    Method,
    ThreadGroup,
    StackTrace,
    ClassLoader,
    Class,
}

impl Kind {
    fn of(type_name: &str) -> Option<Kind> {
        let short = type_name.strip_prefix("jdk.types.").or_else(|| type_name.strip_prefix("com.oracle.jfr.types."));
        match (type_name, short) {
            ("java.lang.Thread", _) => Some(Kind::Thread),
            ("java.lang.Class", _) => Some(Kind::Class),
            (_, Some("StackFrame")) => Some(Kind::Frame),
            (_, Some("Method")) => Some(Kind::Method),
            (_, Some("ThreadGroup")) => Some(Kind::ThreadGroup),
            (_, Some("StackTrace")) => Some(Kind::StackTrace),
            (_, Some("ClassLoader")) => Some(Kind::ClassLoader),
            _ => None,
        }
    }
}

/// A chunk's metadata: its types, in declaration order.
struct Metadata {
    id: i64,
    types: Vec<TypeDesc>,
    by_id: HashMap<i64, usize>,
}

struct TypeDesc {
    id: i64,
    name: Rc<str>,
    /// `ValueDescriptor.getTypeName` of a field of this type: a simple type's is its field's.
    value_name: Rc<str>,
    simple: bool,
    event: bool,
    kind: Option<Kind>,
    fields: Vec<FieldDesc>,
}

struct FieldDesc {
    name: Rc<str>,
    ty: usize,
    array: bool,
    constant_pool: bool,
    /// `@Timespan`'s value, when the field has one.
    timespan: Option<Option<Rc<str>>>,
    unsigned: bool,
}

impl Metadata {
    /// `ValueDescriptor.getFields`: none for a simple type.
    fn children(&self, f: &FieldDesc) -> &[FieldDesc] {
        let t = &self.types[f.ty];
        if t.simple { &[] } else { &t.fields }
    }

    fn type_name(&self, f: &FieldDesc) -> &str {
        &self.types[f.ty].value_name
    }
}

/// An element of the metadata event's tree.
struct Element {
    name: Rc<str>,
    attributes: Vec<(Rc<str>, Rc<str>)>,
    children: Vec<Element>,
}

impl Element {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(n, _)| &**n == name).map(|(_, v)| &**v)
    }

    fn long(&self, name: &str, default: Option<i64>) -> io::Result<i64> {
        match (self.attribute(name), default) {
            (Some(text), _) => text.parse().map_err(|_| bad(format!("Bad number {text} for {name}"))),
            (None, Some(d)) => Ok(d),
            (None, None) => Err(bad(format!("Missing attribute {name} on {}", self.name))),
        }
    }

    fn elements<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |e| &*e.name == name)
    }
}

/// Whether each of a `StringParser`'s charset parsers has decoded a string yet: until one has, a string of the length
/// it starts at decodes to null (StringParser.java:62, 75, 113, 121).
#[derive(Clone, Copy, Default)]
struct StrState {
    utf8: bool,
    latin1: bool,
    chars: bool,
}

/// `StringParser.parse`: encoding 0 null, 1 empty, 2 a constant pool key, 3 UTF-8, 4 chars, 5 Latin-1.
fn read_string(
    input: &mut Input,
    state: &mut StrState,
    skip: bool,
    constant: impl FnOnce(i64) -> io::Result<Value>,
) -> io::Result<Value> {
    let encoding = input.u8()?;
    match encoding {
        2 => {
            let key = input.varint()?;
            if skip { Ok(Value::Null) } else { constant(key) }
        }
        0 => Ok(Value::Null),
        1 => Ok(Value::Str(Rc::from(""))),
        3 | 5 => {
            let size = input.int()?;
            let n = input.require(size)?;
            let bytes = input.bytes(n)?;
            let decoded = if encoding == 3 { &mut state.utf8 } else { &mut state.latin1 };
            if skip || (n == 0 && !*decoded) {
                return Ok(Value::Null);
            }
            *decoded = true;
            let s = if encoding == 3 { java_utf8(&bytes) } else { bytes.iter().map(|&b| char::from(b)).collect() };
            Ok(Value::Str(Rc::from(s)))
        }
        4 => {
            let size = input.int()?;
            if size == -1 && (skip || !state.chars) {
                return Ok(Value::Null);
            }
            let n = input.require(size)?;
            let mut chars = Vec::with_capacity(n);
            for _ in 0..n {
                chars.push(input.varint()? as u16);
            }
            if skip {
                return Ok(Value::Null);
            }
            state.chars = true;
            Ok(Value::Str(Rc::from(String::from_utf16_lossy(&chars))))
        }
        _ => Err(bad(format!("Unknown string encoding {}", encoding as i8))),
    }
}

/// `new String(bytes, UTF_8)`: malformed input replaced as the JDK's decoder does (String.java's `decodeUTF8_UTF16`),
/// which differs from Rust's lossy decoding in how many replacement characters a malformed sequence gives.
fn java_utf8(b: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(b) {
        return s.to_owned();
    }
    const REPL: u16 = 0xfffd;
    let s = |i: usize| i32::from(b[i] as i8);
    let not_cont = |x: i32| (x & 0xc0) != 0x80;
    let sl = b.len();
    let mut out: Vec<u16> = Vec::with_capacity(sl);
    let mut sp = 0;
    while sp < sl {
        let b1 = s(sp);
        sp += 1;
        if b1 >= 0 {
            out.push(b1 as u16);
        } else if (b1 >> 5) == -2 && (b1 & 0x1e) != 0 {
            if sp < sl {
                let b2 = s(sp);
                sp += 1;
                if not_cont(b2) {
                    out.push(REPL);
                    sp -= 1;
                } else {
                    out.push((((b1 & 0x1f) << 6) | (b2 & 0x3f)) as u16);
                }
                continue;
            }
            out.push(REPL);
            break;
        } else if (b1 >> 4) == -2 {
            let over = |b1: i32, b2: i32| b1 == -32 && (b2 & 0xe0) == 0x80;
            if sp + 1 < sl {
                let (b2, b3) = (s(sp), s(sp + 1));
                sp += 2;
                if over(b1, b2) || not_cont(b2) || not_cont(b3) {
                    out.push(REPL);
                    sp -= 3;
                    sp += if over(s(sp), s(sp + 1)) || not_cont(s(sp + 1)) { 1 } else { 2 };
                } else {
                    let c = (((b1 & 0x0f) << 12) | ((b2 & 0x3f) << 6) | (b3 & 0x3f)) as u16;
                    out.push(if (0xd800..=0xdfff).contains(&c) { REPL } else { c });
                }
                continue;
            }
            if sp < sl && (over(b1, s(sp)) || not_cont(s(sp))) {
                out.push(REPL);
                continue;
            }
            out.push(REPL);
            break;
        } else if (b1 >> 3) == -2 {
            let bad_second = |b1: i32, b2: i32| {
                b1 > 0xf4 || (b1 == 0xf0 && !(0x90..=0xbf).contains(&b2)) || (b1 == 0xf4 && (b2 & 0xf0) != 0x80)
            };
            if sp + 2 < sl {
                let (b2, b3, b4) = (s(sp), s(sp + 1), s(sp + 2));
                sp += 3;
                let uc = ((b1 & 0x07) << 18) | ((b2 & 0x3f) << 12) | ((b3 & 0x3f) << 6) | (b4 & 0x3f);
                if not_cont(b2) || not_cont(b3) || not_cont(b4) || !(0x10000..=0x10ffff).contains(&uc) {
                    out.push(REPL);
                    sp -= 4;
                    let (c1, c2) = (s(sp) & 0xff, s(sp + 1) & 0xff);
                    sp += if bad_second(c1, c2) || not_cont(c2) {
                        1
                    } else if not_cont(s(sp + 2)) {
                        2
                    } else {
                        3
                    };
                } else {
                    let u = (uc - 0x10000) as u32;
                    out.push(0xd800 | (u >> 10) as u16);
                    out.push(0xdc00 | (u & 0x3ff) as u16);
                }
                continue;
            }
            let b1 = b1 & 0xff;
            if b1 > 0xf4 || (sp < sl && (bad_second(b1, s(sp) & 0xff) || not_cont(s(sp)))) {
                out.push(REPL);
                continue;
            }
            sp += 1;
            out.push(REPL);
            if sp < sl && not_cont(s(sp)) {
                continue;
            }
            break;
        } else {
            out.push(REPL);
        }
    }
    String::from_utf16_lossy(&out)
}

/// `MetadataReader`: the metadata event's string table and element tree, then its classes.
fn read_metadata(input: &mut Input, id: i64) -> io::Result<Metadata> {
    let size = input.int()?;
    let n = input.require(size)?;
    let mut state = StrState::default();
    let mut pool = Vec::with_capacity(n);
    for _ in 0..n {
        pool.push(match read_string(input, &mut state, false, |_| Err(bad("Constant pool string in metadata")))? {
            Value::Str(s) => Some(s),
            _ => None,
        });
    }
    let root = read_element(input, &pool, 0)?;
    let metadata = root.elements("metadata").next().ok_or_else(|| bad("No metadata element"))?;
    let classes: Vec<&Element> = metadata.elements("class").collect();
    let mut types = Vec::with_capacity(classes.len());
    let mut by_id = HashMap::new();
    for c in &classes {
        let name: Rc<str> = c.attribute("name").ok_or_else(|| bad("Class without a name"))?.into();
        let event = c.attribute("superType") == Some("jdk.jfr.Event");
        let tid = c.long("id", Some(-1))?;
        by_id.insert(tid, types.len());
        types.push(TypeDesc {
            id: tid,
            kind: Kind::of(&name),
            value_name: name.clone(),
            name,
            // MetadataReader.java:254: present, whatever its value.
            simple: c.attribute("simpleType").is_some(),
            event,
            fields: Vec::new(),
        });
    }
    let type_of = |e: &Element| -> io::Result<usize> {
        let tid = e.long("class", None)?;
        by_id.get(&tid).copied().ok_or_else(|| bad(format!("Type '{tid}' is not defined")))
    };
    for c in &classes {
        let t = by_id[&c.long("id", Some(-1))?];
        for s in c.elements("setting") {
            type_of(s)?;
            if !types[t].event {
                return Err(bad(format!("Setting on {}, which is not an event type", types[t].name)));
            }
        }
        for f in c.elements("field") {
            let name = f.attribute("name").ok_or_else(|| bad("Field without a name"))?.into();
            let ty = type_of(f)?;
            let array = f.long("dimension", Some(0))? > 0;
            let constant_pool = f.attribute("constantPool").is_some();
            types[t].fields.push(FieldDesc { name, ty, array, constant_pool, timespan: None, unsigned: false });
        }
    }
    for c in &classes {
        let t = by_id[&c.long("id", Some(-1))?];
        for a in c.elements("annotation").chain(c.elements("setting").flat_map(|s| s.elements("annotation"))) {
            type_of(a)?;
        }
        for (index, f) in c.elements("field").enumerate() {
            let mut timespan = None;
            let mut unsigned = false;
            for a in f.elements("annotation") {
                match &*types[type_of(a)?].name {
                    "jdk.jfr.Timespan" if timespan.is_none() => timespan = Some(a.attribute("value").map(Rc::from)),
                    "jdk.jfr.Unsigned" => unsigned = true,
                    _ => {}
                }
            }
            let field = types[t].fields.get_mut(index).ok_or_else(|| bad("Annotated field out of range"))?;
            field.timespan = timespan;
            field.unsigned = unsigned;
        }
    }
    let region = root.elements("region").next().ok_or_else(|| bad("No region element"))?;
    region.long("gmtOffset", Some(1))?;
    region.long("dst", Some(0))?;
    for i in 0..types.len() {
        let mut j = i;
        for _ in 0..types.len() {
            match types[j].fields.first() {
                Some(f) if types[j].simple => j = f.ty,
                _ => break,
            }
        }
        types[i].value_name = types[j].name.clone();
    }
    Ok(Metadata { id, types, by_id })
}

fn read_element(input: &mut Input, pool: &[Option<Rc<str>>], depth: u32) -> io::Result<Element> {
    if depth > MAX_DEPTH {
        return Err(bad("Metadata nests too deeply"));
    }
    let string = |input: &mut Input| -> io::Result<&Option<Rc<str>>> {
        let i = input.int()?;
        usize::try_from(i).ok().and_then(|i| pool.get(i)).ok_or_else(|| bad(format!("Bad metadata string {i}")))
    };
    let name = string(input)?.clone().ok_or_else(|| bad("Null element name"))?;
    let mut attributes = Vec::new();
    for _ in 0..input.int()?.max(0) {
        let key = string(input)?.clone().ok_or_else(|| bad("Null attribute name"))?;
        // MetadataDescriptor.java:118: a null value is stored as String.valueOf(null).
        let value = string(input)?.clone().unwrap_or_else(|| Rc::from("null"));
        attributes.push((key, value));
    }
    let mut children = Vec::new();
    for _ in 0..input.int()?.max(0) {
        children.push(read_element(input, pool, depth + 1)?);
    }
    Ok(Element { name, attributes, children })
}

/// A value as the JDK holds it: a boxed primitive, a string, an `Object[]` (an array, or a struct's fields), a typed
/// object made by `ObjectFactory`, or, while a chunk's constant pools fill, a reference into one.
#[derive(Clone, Debug, Default)]
enum Value {
    #[default]
    Null,
    Bool(bool),
    Byte(i8),
    Short(i16),
    Char(u16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Str(Rc<str>),
    Array(Rc<[Value]>),
    Struct(Rc<[Value]>),
    Obj(Rc<Obj>),
    Ref(i64, i64),
}

/// A `RecordedThread`, `RecordedMethod` and the like: a struct of a constant pool whose type has a factory, with the
/// fields of the type its pool was made for.
#[derive(Debug)]
struct Obj {
    md: Rc<Metadata>,
    ty: usize,
    kind: Kind,
    id: i64,
    values: Rc<[Value]>,
}

impl std::fmt::Debug for Metadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Metadata({})", self.id)
    }
}

#[derive(Clone, Default)]
struct Entry {
    value: Value,
    started: bool,
    finished: bool,
}

/// `ConstantLookup`: a type's pool in this chunk and the one before.
struct Lookup {
    md: Rc<Metadata>,
    ty: usize,
    previous: HashMap<i64, Entry>,
    current: HashMap<i64, Entry>,
}

fn ensure_lookup(lookups: &mut HashMap<i64, Lookup>, md: &Rc<Metadata>, ty: usize) {
    lookups.entry(md.types[ty].id).or_insert_with(|| Lookup {
        md: md.clone(),
        ty,
        previous: HashMap::new(),
        current: HashMap::new(),
    });
}

/// A parser of `ParserFactory`.
#[derive(Clone)]
enum P {
    Bool,
    Byte,
    Short,
    Char,
    Int,
    Long,
    Float,
    Double,
    Str {
        lookup: i64,
    },
    Array(Box<P>),
    Composite(usize),
    /// `ConstantValueParser`.
    Constant {
        lookup: i64,
    },
    /// `EventValueConstantParser`, with its own last key and value.
    EventConstant {
        lookup: i64,
        cache: usize,
    },
}

struct EventParser {
    ty: usize,
    has_duration: bool,
    fields: Vec<P>,
}

/// The parsers of one metadata: kept while the following chunks' metadata has the same id (ChunkParser.java:135).
struct Parsers {
    md: Rc<Metadata>,
    composites: Vec<Vec<P>>,
    by_type: HashMap<i64, P>,
    events: HashMap<i64, EventParser>,
    caches: usize,
}

/// The parsers' mutable state.
struct ParseState {
    strings: StrState,
    /// Each `EventValueConstantParser`'s last key and value (ParserFactory.java:323-339): kept across chunks.
    caches: Vec<(i64, Value)>,
}

impl ParseState {
    fn new(caches: usize) -> ParseState {
        ParseState { strings: StrState::default(), caches: vec![(-1, Value::Int(0)); caches] }
    }
}

struct Builder<'a> {
    md: &'a Rc<Metadata>,
    lookups: &'a mut HashMap<i64, Lookup>,
    composites: Vec<Vec<P>>,
    by_type: HashMap<i64, P>,
    caches: usize,
}

impl Builder<'_> {
    /// `ParserFactory.createParser`.
    fn field(&mut self, f: &FieldDesc, event: bool) -> io::Result<P> {
        let p = self.value(f.ty, f.constant_pool, event)?;
        Ok(if f.array { P::Array(Box::new(p)) } else { p })
    }

    fn value(&mut self, ty: usize, constant_pool: bool, event: bool) -> io::Result<P> {
        let md = self.md;
        let t = &md.types[ty];
        if constant_pool {
            ensure_lookup(self.lookups, md, ty);
            if event {
                self.caches += 1;
                return Ok(P::EventConstant { lookup: t.id, cache: self.caches - 1 });
            }
            return Ok(P::Constant { lookup: t.id });
        }
        if let Some(p) = self.by_type.get(&t.id) {
            return Ok(p.clone());
        }
        if !t.simple && !t.fields.is_empty() {
            return self.composite(ty, event);
        }
        let p = match &*t.name {
            "boolean" => P::Bool,
            "byte" => P::Byte,
            "short" => P::Short,
            "char" => P::Char,
            "int" => P::Int,
            "long" => P::Long,
            "float" => P::Float,
            "double" => P::Double,
            "java.lang.String" => {
                ensure_lookup(self.lookups, md, ty);
                P::Str { lookup: t.id }
            }
            other => return Err(bad(format!("Unknown primitive type {other}"))),
        };
        Ok(self.by_type.entry(t.id).or_insert(p).clone())
    }

    fn composite(&mut self, ty: usize, event: bool) -> io::Result<P> {
        let md = self.md;
        let idx = self.composites.len();
        self.composites.push(Vec::new());
        self.by_type.entry(md.types[ty].id).or_insert(P::Composite(idx));
        let mut parsers = Vec::with_capacity(md.types[ty].fields.len());
        for f in &md.types[ty].fields {
            parsers.push(self.field(f, event)?);
        }
        self.composites[idx] = parsers;
        Ok(P::Composite(idx))
    }
}

/// `new ParserFactory(...)`: a composite parser for every type with fields, a simple type reduced to its field's
/// parser (ParserFactory.java:62), then the event types' parsers.
fn build_parsers(md: Rc<Metadata>, lookups: &mut HashMap<i64, Lookup>) -> io::Result<Parsers> {
    let mut b = Builder { md: &md, lookups, composites: Vec::new(), by_type: HashMap::new(), caches: 0 };
    let current = |ty: usize| md.by_id.get(&md.types[ty].id) == Some(&ty);
    for (ty, t) in md.types.iter().enumerate() {
        if !t.fields.is_empty() && current(ty) {
            let idx = b.composites.len();
            b.composite(ty, false)?;
            if t.simple {
                let first = b.composites[idx][0].clone();
                b.by_type.insert(t.id, first);
            }
        }
    }
    let mut events = HashMap::new();
    for (ty, t) in md.types.iter().enumerate() {
        if t.event && current(ty) {
            let mut fields = Vec::with_capacity(t.fields.len());
            for f in &t.fields {
                fields.push(b.field(f, true)?);
            }
            let has_duration = t.fields.iter().any(|f| &*f.name == "duration");
            let start = if has_duration { 2 } else { 1 };
            if fields.len() < start {
                return Err(bad(format!("Event type {} lacks its start time", t.name)));
            }
            events.insert(t.id, EventParser { ty, has_duration, fields: fields.split_off(start) });
        }
    }
    let Builder { composites, by_type, caches, .. } = b;
    Ok(Parsers { md, composites, by_type, events, caches })
}

struct Ctx<'a> {
    parsers: &'a Parsers,
    lookups: &'a HashMap<i64, Lookup>,
    /// Filling a pool: constant pool keys become references, resolved once the chunk's pools are all read.
    pool: bool,
    /// `Parser.skip`: read past the value.
    skip: bool,
}

impl Ctx<'_> {
    /// A key into a pool: a reference while pools fill, else the pool's resolved value or null.
    fn constant(&self, lookup: i64, key: i64) -> Value {
        if self.pool {
            return Value::Ref(lookup, key);
        }
        self.lookups.get(&lookup).and_then(|l| l.current.get(&key)).map(|e| e.value.clone()).unwrap_or_default()
    }

    fn parse(&self, st: &mut ParseState, input: &mut Input, p: &P, depth: u32) -> io::Result<Value> {
        if depth > MAX_DEPTH {
            return Err(bad("Values nest too deeply"));
        }
        Ok(match p {
            P::Bool => Value::Bool(input.u8()? != 0),
            P::Byte => Value::Byte(input.u8()? as i8),
            P::Short => Value::Short(input.varint()? as i16),
            P::Char => Value::Char(input.varint()? as u16),
            P::Int => Value::Int(input.int()?),
            P::Long => Value::Long(input.varint()?),
            P::Float => Value::Float(f32::from_bits(u32::from_be_bytes(input.raw()?))),
            P::Double => Value::Double(f64::from_bits(u64::from_be_bytes(input.raw()?))),
            P::Str { lookup } => read_string(input, &mut st.strings, self.skip, |key| Ok(self.constant(*lookup, key)))?,
            P::Array(element) => {
                let size = input.int()?;
                let n = input.require(size)?;
                let mut values = Vec::with_capacity(n);
                for _ in 0..n {
                    values.push(self.parse(st, input, element, depth + 1)?);
                }
                Value::Array(values.into())
            }
            P::Composite(idx) => {
                let fields = &self.parsers.composites[*idx];
                let mut values = Vec::with_capacity(fields.len());
                for f in fields {
                    values.push(self.parse(st, input, f, depth + 1)?);
                }
                Value::Struct(values.into())
            }
            P::Constant { lookup } => {
                let key = input.varint()?;
                self.constant(*lookup, key)
            }
            P::EventConstant { lookup, cache } => {
                let key = input.varint()?;
                if self.pool {
                    return Ok(Value::Ref(*lookup, key));
                }
                let c = &mut st.caches[*cache];
                if c.0 != key {
                    *c = (key, self.constant(*lookup, key));
                }
                c.1.clone()
            }
        })
    }
}

/// `ConstantMap.get` while a chunk's pools resolve (ConstantMap.java:63): a reference back into a value being
/// resolved is null.
fn resolve_entry(lookups: &mut HashMap<i64, Lookup>, tid: i64, key: i64, depth: u32) -> io::Result<Value> {
    let (raw, md, ty) = {
        let Some(l) = lookups.get_mut(&tid) else { return Ok(Value::Null) };
        let Some(e) = l.current.get_mut(&key) else { return Ok(Value::Null) };
        if matches!(e.value, Value::Null) {
            return Ok(Value::Null);
        }
        if e.finished {
            return Ok(e.value.clone());
        }
        if e.started {
            return Ok(Value::Null);
        }
        e.started = true;
        (e.value.clone(), l.md.clone(), l.ty)
    };
    let resolved = resolve_value(lookups, raw, depth + 1)?;
    let value = match (md.types[ty].kind, resolved) {
        (Some(kind), Value::Struct(values) | Value::Array(values)) => {
            Value::Obj(Rc::new(Obj { md, ty, kind, id: key, values }))
        }
        (Some(_), Value::Null) => Value::Null,
        (Some(_), _) => return Err(bad("Object factory must have struct type")),
        (None, v) => v,
    };
    if let Some(e) = lookups.get_mut(&tid).and_then(|l| l.current.get_mut(&key)) {
        e.finished = true;
        e.value = value.clone();
    }
    Ok(value)
}

fn resolve_value(lookups: &mut HashMap<i64, Lookup>, v: Value, depth: u32) -> io::Result<Value> {
    if depth > MAX_DEPTH {
        return Err(bad("Constant pool references nest too deeply"));
    }
    let all = |lookups: &mut HashMap<i64, Lookup>, values: Rc<[Value]>| -> io::Result<Rc<[Value]>> {
        let mut out = Vec::with_capacity(values.len());
        for x in values.iter() {
            out.push(resolve_value(lookups, x.clone(), depth + 1)?);
        }
        Ok(out.into())
    };
    Ok(match v {
        Value::Ref(tid, key) => resolve_entry(lookups, tid, key, depth + 1)?,
        Value::Array(values) => Value::Array(all(lookups, values)?),
        Value::Struct(values) => Value::Struct(all(lookups, values)?),
        v => v,
    })
}

struct Header {
    chunk_size: i64,
    constant_pool: i64,
    metadata: i64,
    start_nanos: i64,
    start_ticks: i64,
    ticks_per_second: i64,
    finished: bool,
}

/// A recording file, read as `RecordingFile` reads it.
pub struct Recording {
    input: Input,
    parsers: Option<Rc<Parsers>>,
    state: ParseState,
    lookups: HashMap<i64, Lookup>,
    time: Option<TimeConverter>,
}

impl Recording {
    pub fn open(path: &Path) -> io::Result<Recording> {
        let input = Input::open(path)?;
        if input.len < 8 {
            return Err(bad(format!("Not a valid Flight Recorder file. File length is only {} bytes.", input.len)));
        }
        Ok(Recording { input, parsers: None, state: ParseState::new(0), lookups: HashMap::new(), time: None })
    }

    /// Every event of the file, in file order, to `f`.
    pub fn for_each_event(mut self, mut f: impl FnMut(&Event)) -> io::Result<()> {
        let mut start = 0u64;
        loop {
            let h = self.header(start)?;
            self.metadata(start, &h)?;
            let time = *self.time.get_or_insert(TimeConverter {
                start_ticks: h.start_ticks,
                start_nanos: h.start_nanos,
                divisor: h.ticks_per_second as f64 / 1_000_000_000f64,
            });
            for l in self.lookups.values_mut() {
                l.previous = std::mem::take(&mut l.current);
            }
            self.fill_pools(start, &h)?;
            self.resolve_pools()?;
            let end = start + h.chunk_size as u64;
            self.input.pos = start + HEADER_SIZE;
            self.events(end, time, &mut f)?;
            if !h.finished {
                return Err(bad("Recording file is stuck in locked stream state."));
            }
            // ChunkHeader.java:206: the last chunk ends where the file does.
            if self.input.len == end {
                return Ok(());
            }
            start = end;
        }
    }

    fn header(&mut self, start: u64) -> io::Result<Header> {
        if self.input.len < HEADER_SIZE {
            return Err(bad("Not a complete Chunk header"));
        }
        let input = &mut self.input;
        input.pos = start;
        if &input.raw::<4>()? != b"FLR\0" {
            return Err(bad("Not a Flight Recorder file"));
        }
        let major = i16::from_be_bytes(input.raw()?);
        let minor = i16::from_be_bytes(input.raw()?);
        if major != 1 && major != 2 {
            return Err(bad(format!(
                "File version {major}.{minor}. Only Flight Recorder files of version 1.x and 2.x can be read by this JDK."
            )));
        }
        let chunk_size = input.raw_i64()?;
        let constant_pool = input.raw_i64()?;
        let metadata = input.raw_i64()?;
        let start_nanos = input.raw_i64()?;
        input.raw_i64()?;
        let start_ticks = input.raw_i64()?;
        let ticks_per_second = input.raw_i64()?;
        let file_state = input.u8()?;
        if file_state == 255 {
            return Err(bad("Recording file is stuck in locked stream state."));
        }
        let finished = file_state == 0;
        if metadata == 0 {
            return Err(bad(if finished {
                "No metadata event found in finished chunk."
            } else {
                "Recording file is stuck in locked stream state."
            }));
        }
        if chunk_size < HEADER_SIZE as i64 {
            return Err(bad(format!("Chunk size {chunk_size}")));
        }
        Ok(Header { chunk_size, constant_pool, metadata, start_nanos, start_ticks, ticks_per_second, finished })
    }

    /// `ChunkHeader.readMetadata`: the same metadata id as the chunk before keeps its types and parsers.
    fn metadata(&mut self, start: u64, h: &Header) -> io::Result<()> {
        self.input.seek((start as i64).wrapping_add(h.metadata))?;
        self.input.int()?;
        let tid = self.input.varint()?;
        if tid != 0 {
            return Err(bad(format!("Expected metadata event. Type id={tid}, should have been 0")));
        }
        self.input.varint()?;
        self.input.varint()?;
        let id = self.input.varint()?;
        if self.parsers.as_ref().is_some_and(|p| p.md.id == id) {
            return Ok(());
        }
        let md = Rc::new(read_metadata(&mut self.input, id)?);
        let parsers = build_parsers(md, &mut self.lookups)?;
        self.state = ParseState::new(parsers.caches);
        self.parsers = Some(Rc::new(parsers));
        Ok(())
    }

    fn current_parsers(&self) -> io::Result<Rc<Parsers>> {
        self.parsers.clone().ok_or_else(|| bad("No metadata"))
    }

    /// `ChunkParser.fillConstantPools`: the checkpoint events from the header's, each linked to the one before by its
    /// delta. A key the chunk before held keeps that chunk's value (ChunkParser.java:366).
    fn fill_pools(&mut self, start: u64, h: &Header) -> io::Result<()> {
        let parsers = self.current_parsers()?;
        let md = &parsers.md;
        let mut this = h.constant_pool.wrapping_add(start as i64);
        let mut delta = -1i64;
        let mut seen = HashSet::new();
        while this != 0 && delta != 0 {
            if !seen.insert(this) {
                return Err(bad("Checkpoint events loop"));
            }
            self.input.seek(this)?;
            let last = this;
            let size = self.input.varint()?;
            let tid = self.input.varint()?;
            if tid != 1 {
                return Err(bad(format!(
                    "Expected check point event (id = 1) at position {last}, but found type id = {tid}"
                )));
            }
            self.input.varint()?;
            self.input.varint()?;
            delta = self.input.varint()?;
            this = this.wrapping_add(delta);
            self.input.u8()?;
            let pools = self.input.int()?;
            for _ in 0..pools.max(0) {
                let id = self.input.varint()?;
                if !self.lookups.contains_key(&id) {
                    let ty = *md.by_id.get(&id).ok_or_else(|| {
                        bad(format!("Error parsing constant pool type unknown({id}) at check point {last}"))
                    })?;
                    ensure_lookup(&mut self.lookups, md, ty);
                }
                let p = parsers
                    .by_type
                    .get(&id)
                    .ok_or_else(|| bad(format!("Could not find constant pool type with id = {id}")))?;
                let count = self.input.int()?;
                if count == 0 {
                    return Err(bad(format!("Pool {id} must contain at least one element")));
                }
                for _ in 0..count.max(0) {
                    let key = self.input.varint()?;
                    let lookup = &self.lookups[&id];
                    let previous =
                        lookup.previous.get(&key).map(|e| e.value.clone()).filter(|v| !matches!(v, Value::Null));
                    let ctx = Ctx { parsers: &parsers, lookups: &self.lookups, pool: true, skip: previous.is_some() };
                    let parsed = ctx.parse(&mut self.state, &mut self.input, p, 0)?;
                    let Some(lookup) = self.lookups.get_mut(&id) else { continue };
                    match previous {
                        Some(value) => {
                            let e = lookup.current.entry(key).or_default();
                            e.value = value;
                            e.finished = true;
                        }
                        None => {
                            lookup.current.insert(key, Entry { value: parsed, started: false, finished: false });
                        }
                    }
                }
            }
            if self.input.pos as i64 != last.wrapping_add(size) {
                return Err(bad("Size of check point event doesn't match content"));
            }
        }
        Ok(())
    }

    fn resolve_pools(&mut self) -> io::Result<()> {
        let keys: Vec<(i64, i64)> =
            self.lookups.iter().flat_map(|(&t, l)| l.current.keys().map(move |&k| (t, k))).collect();
        for (t, k) in keys {
            resolve_entry(&mut self.lookups, t, k, 0)?;
        }
        Ok(())
    }

    /// `ChunkParser.readEvent`: each event by its size, those of an event type parsed, the rest skipped.
    fn events(&mut self, end: u64, time: TimeConverter, f: &mut impl FnMut(&Event)) -> io::Result<()> {
        let parsers = self.current_parsers()?;
        let mut event = Event {
            md: parsers.md.clone(),
            ty: 0,
            has_duration: false,
            start_ticks: 0,
            end_ticks: 0,
            head: [Value::Null, Value::Null],
            values: Vec::new(),
            time,
        };
        while self.input.pos < end {
            let pos = self.input.pos;
            let size = self.input.varint()?;
            if size <= 0 {
                return Err(bad("Event can't have zero size"));
            }
            let tid = self.input.varint()?;
            if let Some(ep) = parsers.events.get(&tid) {
                let start_ticks = self.input.varint()?;
                let end_ticks =
                    if ep.has_duration { start_ticks.wrapping_add(self.input.varint()?) } else { start_ticks };
                event.values.clear();
                let ctx = Ctx { parsers: &parsers, lookups: &self.lookups, pool: false, skip: false };
                for p in &ep.fields {
                    let v = ctx.parse(&mut self.state, &mut self.input, p, 0)?;
                    event.values.push(v);
                }
                event.ty = ep.ty;
                event.has_duration = ep.has_duration;
                event.start_ticks = start_ticks;
                event.end_ticks = end_ticks;
                event.head = [Value::Long(start_ticks), Value::Long(end_ticks.wrapping_sub(start_ticks))];
                f(&event);
            }
            self.input.pos = pos + size as u64;
            if self.input.pos > self.input.len {
                return Err(bad(format!("Event at {pos} runs past the end of the file")));
            }
        }
        Ok(())
    }
}

/// An event, as a `RecordedEvent`.
pub struct Event {
    md: Rc<Metadata>,
    ty: usize,
    has_duration: bool,
    start_ticks: i64,
    end_ticks: i64,
    /// `RecordedEvent.objectAt` of the start time and duration fields: the ticks as read.
    head: [Value; 2],
    values: Vec<Value>,
    time: TimeConverter,
}

/// A field of an event's type.
#[derive(Clone, Copy, Debug)]
pub struct Field<'a> {
    pub name: &'a str,
    /// `ValueDescriptor.getTypeName`.
    pub type_name: &'a str,
    pub array: bool,
    /// `@Timespan`'s unit; `"null"` for one without a value.
    pub timespan: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
    /// `getId()`: the thread's constant pool key.
    pub id: i64,
    pub java_name: Option<String>,
    pub os_name: Option<String>,
    pub os_thread_id: i64,
    pub java_thread_id: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackTrace {
    pub frames: Vec<Frame>,
    pub truncated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub method: Option<Method>,
    /// `getLineNumber()`: -1 when the frame has none.
    pub line_number: i32,
    pub r#type: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
    /// `getType().getName()`: the class's name with `/` as `.`.
    pub type_name: Option<String>,
    pub name: Option<String>,
    pub descriptor: Option<String>,
}

impl Event {
    fn view(&self) -> View<'_> {
        View {
            md: &self.md,
            fields: &self.md.types[self.ty].fields,
            vals: Vals::Event { head: &self.head, rest: &self.values, has_duration: self.has_duration },
            time: &self.time,
        }
    }

    /// `getEventType().getName()`.
    pub fn type_name(&self) -> &str {
        &self.md.types[self.ty].name
    }

    /// `getEventType().getFields()`.
    pub fn fields(&self) -> impl Iterator<Item = Field<'_>> {
        self.md.types[self.ty].fields.iter().map(|f| Field {
            name: &f.name,
            type_name: self.md.type_name(f),
            array: f.array,
            timespan: f.timespan.as_ref().map(|u| u.as_deref().unwrap_or("null")),
        })
    }

    /// `getStartTime().toEpochMilli()`.
    pub fn start_time_epoch_millis(&self) -> i64 {
        self.start_time_epoch_nanos().div_euclid(1_000_000)
    }

    /// `getStartTime()` in nanoseconds since the epoch.
    pub fn start_time_epoch_nanos(&self) -> i64 {
        self.time.timestamp(self.start_ticks)
    }

    /// `getDuration().toNanos()`.
    pub fn duration_nanos(&self) -> i64 {
        if self.start_ticks == self.end_ticks {
            return 0;
        }
        self.time.timestamp(self.end_ticks).wrapping_sub(self.time.timestamp(self.start_ticks))
    }

    /// `getDuration(field).toNanos()`, by the field's `@Timespan` (RecordedObject.java:721-760).
    pub fn get_duration(&self, field: &str) -> i64 {
        let v = self.view();
        let span = match v.get_value(field, true) {
            Got::Prim(Value::Long(l)) => *l,
            Got::Prim(Value::Int(i)) => i64::from(*i),
            Got::Prim(Value::Short(s)) => i64::from(*s),
            Got::Prim(Value::Char(c)) => i64::from(*c),
            Got::Prim(Value::Byte(b)) => i64::from(*b),
            Got::Unsigned(Value::Int(i)) => i64::from(*i as u32),
            Got::Unsigned(Value::Short(s)) => i64::from(*s as u16),
            // RecordedObject.java:730: an unsigned byte widens through a short, sign and all.
            Got::Unsigned(Value::Byte(b)) => i64::from(i16::from(*b) as u16),
            _ => conversion(field, "java.time.Duration"),
        };
        let f = v.descriptor(field, None);
        if span == 0 {
            return 0;
        }
        // RecordedObject.java:741, 744: Duration.ofSeconds(Long.MIN_VALUE) and FOREVER, past toNanos.
        if span == i64::MIN || span == i64::MAX {
            overflow();
        }
        let Some(unit) = &f.timespan else {
            panic!("Attempt to get {} field \"{field}\" with missing @Timespan", v.md.type_name(f))
        };
        match unit.as_deref() {
            Some("MICROSECONDS") => span.wrapping_mul(1000),
            Some("SECONDS") => span.checked_mul(1_000_000_000).unwrap_or_else(|| overflow()),
            Some("MILLISECONDS") => span.checked_mul(1_000_000).unwrap_or_else(|| overflow()),
            Some("NANOSECONDS") => span,
            Some("TICKS") => self.time.timespan(span),
            other => panic!(
                "Attempt to get {} field \"{field}\" with illegal timespan unit {}",
                v.md.type_name(f),
                other.unwrap_or("null")
            ),
        }
    }

    /// `getLong(field)`.
    pub fn get_long(&self, field: &str) -> i64 {
        match self.view().get_value(field, true) {
            Got::Prim(Value::Long(l)) => *l,
            Got::Prim(Value::Int(i)) => i64::from(*i),
            Got::Prim(Value::Short(s)) => i64::from(*s),
            Got::Prim(Value::Char(c)) => i64::from(*c),
            Got::Prim(Value::Byte(b)) => i64::from(*b),
            Got::Unsigned(Value::Int(i)) => i64::from(*i as u32),
            Got::Unsigned(Value::Short(s)) => i64::from(*s as u16),
            Got::Unsigned(Value::Byte(b)) => i64::from(*b as u8),
            _ => conversion(field, "long"),
        }
    }

    /// `getInt(field)`.
    pub fn get_int(&self, field: &str) -> i32 {
        match self.view().get_value(field, true) {
            Got::Prim(Value::Int(i)) | Got::Unsigned(Value::Int(i)) => *i,
            Got::Prim(Value::Short(s)) => i32::from(*s),
            Got::Prim(Value::Char(c)) => i32::from(*c),
            Got::Prim(Value::Byte(b)) => i32::from(*b),
            Got::Unsigned(Value::Short(s)) => i32::from(*s as u16),
            Got::Unsigned(Value::Byte(b)) => i32::from(*b as u8),
            _ => conversion(field, "int"),
        }
    }

    /// `getDouble(field)`.
    pub fn get_double(&self, field: &str) -> f64 {
        match self.view().get_value(field, false) {
            Got::Prim(Value::Double(d)) => *d,
            Got::Prim(Value::Float(f)) => f64::from(*f),
            Got::Prim(Value::Long(l)) => *l as f64,
            Got::Prim(Value::Int(i)) => f64::from(*i),
            Got::Prim(Value::Short(s)) => f64::from(*s),
            Got::Prim(Value::Char(c)) => f64::from(*c),
            Got::Prim(Value::Byte(b)) => f64::from(*b),
            _ => conversion(field, "double"),
        }
    }

    /// `getString(field)`.
    pub fn get_string(&self, field: &str) -> Option<String> {
        let v = self.view();
        v.descriptor(field, Some("java.lang.String"));
        match v.get_value(field, false) {
            Got::Prim(Value::Str(s)) => Some(s.to_string()),
            Got::Null => None,
            _ => panic!("ClassCastException: field \"{field}\" is not a java.lang.String"),
        }
    }

    /// `getThread()`: the `eventThread` field.
    pub fn thread(&self) -> Option<Thread> {
        let v = self.view();
        match v.get_typed("eventThread", Class::Kind(Kind::Thread)) {
            Typed::Val(Got::Obj(o)) => Some(thread_of(o, &self.time)),
            _ => None,
        }
    }

    /// `getThread(field)`.
    pub fn get_thread(&self, field: &str) -> Option<Thread> {
        let v = self.view();
        v.descriptor(field, Some("java.lang.Thread"));
        match v.get_value(field, false) {
            Got::Obj(o) if o.kind == Kind::Thread => Some(thread_of(o, &self.time)),
            Got::Null => None,
            _ => panic!("ClassCastException: field \"{field}\" is not a RecordedThread"),
        }
    }

    /// `getStackTrace()`.
    pub fn stack_trace(&self) -> Option<StackTrace> {
        match self.view().get_typed("stackTrace", Class::Kind(Kind::StackTrace)) {
            Typed::Val(Got::Obj(o)) => Some(stack_trace_of(o, &self.time)),
            _ => None,
        }
    }

    /// `getValue(field)`, when it is a `RecordedMethod`.
    pub fn get_method(&self, field: &str) -> Option<Method> {
        match self.view().get_value(field, false) {
            Got::Obj(o) if o.kind == Kind::Method => Some(method_of(o, &self.time)),
            _ => None,
        }
    }

    /// `hasField(field)`, a dotted name reaching into a struct.
    pub fn has_field(&self, field: &str) -> bool {
        self.view().has_field(field)
    }
}

fn conversion(field: &str, to: &str) -> ! {
    panic!("Attempt to get field \"{field}\" with illegal data type conversion {to}")
}

/// `Math.multiplyExact`'s.
fn overflow() -> ! {
    panic!("long overflow")
}

fn null_pointer(field: &str) -> ! {
    panic!("NullPointerException: field \"{field}\" is null")
}

/// A `RecordedObject`: fields and the values for them.
#[derive(Clone, Copy)]
struct View<'a> {
    md: &'a Metadata,
    fields: &'a [FieldDesc],
    vals: Vals<'a>,
    time: &'a TimeConverter,
}

#[derive(Clone, Copy)]
enum Vals<'a> {
    Plain(&'a [Value]),
    Event { head: &'a [Value; 2], rest: &'a [Value], has_duration: bool },
}

/// What `RecordedObject.getValue` returns.
enum Got<'a> {
    Null,
    /// A primitive, a string or an array of either, as is.
    Prim(&'a Value),
    /// `UnsignedValue`.
    Unsigned(&'a Value),
    Obj(&'a Rc<Obj>),
    Struct(View<'a>),
    /// `structifyArray`'s: `RecordedFrame`s when `frames`.
    StructArray {
        view: View<'a>,
        elements: &'a [Value],
        frames: bool,
    },
}

/// The class `getTyped` asks for.
#[derive(Clone, Copy)]
enum Class {
    Str,
    Long,
    Int,
    Bool,
    ObjectArray,
    Kind(Kind),
}

enum Typed<'a> {
    Default,
    Null,
    Val(Got<'a>),
}

fn obj_view<'a>(o: &'a Obj, time: &'a TimeConverter) -> View<'a> {
    View { md: &o.md, fields: &o.md.types[o.ty].fields, vals: Vals::Plain(&o.values), time }
}

impl<'a> View<'a> {
    fn object_at(&self, i: usize) -> Option<&'a Value> {
        match self.vals {
            Vals::Plain(v) => v.get(i),
            Vals::Event { head, rest, has_duration } => match (i, has_duration) {
                (0, _) => Some(&head[0]),
                (1, true) => Some(&head[1]),
                (i, true) => rest.get(i - 2),
                (i, false) => rest.get(i - 1),
            },
        }
    }

    /// `RecordedObject.getValue(name, allowUnsigned)` (RecordedObject.java:262).
    fn get_value(&self, name: &str, unsigned: bool) -> Got<'a> {
        for (i, f) in self.fields.iter().enumerate() {
            if &*f.name != name {
                continue;
            }
            let Some(o) = self.object_at(i).filter(|o| !matches!(o, Value::Null)) else { return Got::Null };
            let children = self.md.children(f);
            if children.is_empty() {
                if unsigned && f.unsigned {
                    // RecordedObject.java:275: a char or long is returned as is.
                    if matches!(o, Value::Char(_) | Value::Long(_)) {
                        return Got::Prim(o);
                    }
                    return Got::Unsigned(o);
                }
                return Got::Prim(o);
            }
            let view = View { md: self.md, fields: children, vals: Vals::Plain(&[]), time: self.time };
            return match o {
                Value::Obj(obj) => Got::Obj(obj),
                Value::Array(values) | Value::Struct(values) if f.array => Got::StructArray {
                    view,
                    elements: values,
                    frames: matches!(self.md.type_name(f), "jdk.types.StackFrame" | "com.oracle.jfr.types.StackFrame"),
                },
                Value::Array(values) | Value::Struct(values) => Got::Struct(View { vals: Vals::Plain(values), ..view }),
                _ => panic!("ClassCastException: field \"{name}\" is not an Object[]"),
            };
        }
        if let Some((struct_name, sub)) = name.split_once('.')
            && !struct_name.is_empty()
        {
            for f in self.fields {
                if !self.md.children(f).is_empty() && &*f.name == struct_name {
                    return match self.child(struct_name) {
                        Some(child) => child.get_value(sub, unsigned),
                        None => {
                            View { fields: self.md.children(f), ..*self }.descriptor(sub, None);
                            panic!("Field value for \"{struct_name}\" was null. Can't access nested field \"{sub}\"")
                        }
                    };
                }
            }
        }
        panic!("Could not find field with name {name}")
    }

    /// `getValue(name)` as a `RecordedObject`, or null.
    fn child(&self, name: &str) -> Option<View<'a>> {
        match self.get_value(name, false) {
            Got::Null => None,
            Got::Struct(v) => Some(v),
            Got::Obj(o) => Some(obj_view(o, self.time)),
            _ => panic!("ClassCastException: field \"{name}\" is not a RecordedObject"),
        }
    }

    /// `RecordedObject.hasField`.
    fn has_field(&self, name: &str) -> bool {
        if self.fields.iter().any(|f| &*f.name == name) {
            return true;
        }
        if let Some((struct_name, sub)) = name.split_once('.')
            && !struct_name.is_empty()
        {
            for f in self.fields {
                if !self.md.children(f).is_empty()
                    && &*f.name == struct_name
                    && let Some(child) = self.child(struct_name)
                {
                    return child.has_field(sub);
                }
            }
        }
        false
    }

    /// `RecordedObject.getValueDescriptor` (RecordedObject.java:322): the field a dotted name leads to, checked
    /// against `leaf`'s type name when given.
    fn descriptor(&self, name: &str, leaf: Option<&str>) -> &'a FieldDesc {
        let md = self.md;
        let mut fields = self.fields;
        let mut name = name;
        while let Some((first, second)) = name.split_once('.')
            && !first.is_empty()
        {
            match fields.iter().find(|f| &*f.name == first && !md.children(f).is_empty()) {
                Some(f) => {
                    fields = md.children(f);
                    name = second;
                }
                None => panic!("Attempt to get unknown field \"{first}\""),
            }
        }
        match fields.iter().find(|f| &*f.name == name) {
            Some(f) => {
                if let Some(leaf) = leaf
                    && md.type_name(f) != leaf
                {
                    panic!(
                        "Attempt to get {} field \"{name}\" with illegal data type conversion {leaf}",
                        md.type_name(f)
                    );
                }
                f
            }
            None => panic!("Attempt to get unknown field \"{name}\""),
        }
    }

    /// `RecordedObject.getTyped` (RecordedObject.java:179): the default when the field is missing or of another class.
    fn get_typed(&self, name: &str, class: Class) -> Typed<'a> {
        if !self.has_field(name) {
            return Typed::Default;
        }
        let got = self.get_value(name, false);
        let matches = match (&got, class) {
            (Got::Null, _) => return Typed::Null,
            (Got::Prim(Value::Str(_)), Class::Str)
            | (Got::Prim(Value::Long(_)), Class::Long)
            | (Got::Prim(Value::Int(_)), Class::Int)
            | (Got::Prim(Value::Bool(_)), Class::Bool)
            | (Got::Prim(Value::Array(_)) | Got::StructArray { .. }, Class::ObjectArray) => true,
            (Got::Obj(o), Class::Kind(k)) => o.kind == k,
            _ => false,
        };
        if matches { Typed::Val(got) } else { Typed::Default }
    }

    fn typed_string(&self, name: &str) -> Option<String> {
        match self.get_typed(name, Class::Str) {
            Typed::Val(Got::Prim(Value::Str(s))) => Some(s.to_string()),
            _ => None,
        }
    }

    fn typed_long(&self, name: &str, default: i64) -> i64 {
        match self.get_typed(name, Class::Long) {
            Typed::Val(Got::Prim(Value::Long(l))) => *l,
            Typed::Null => null_pointer(name),
            _ => default,
        }
    }

    fn typed_bool(&self, name: &str, default: bool) -> bool {
        match self.get_typed(name, Class::Bool) {
            Typed::Val(Got::Prim(Value::Bool(b))) => *b,
            Typed::Null => null_pointer(name),
            _ => default,
        }
    }
}

/// `RecordedThread`'s getters.
fn thread_of(o: &Obj, time: &TimeConverter) -> Thread {
    let v = obj_view(o, time);
    let os_thread_id = if v.typed_bool("virtual", false) { -1 } else { v.typed_long("osThreadId", -1) };
    // RecordedThread.java:97.
    let java_thread_id = match v.typed_long("javaThreadId", -1) {
        0 => -1,
        id => id,
    };
    Thread {
        id: o.id,
        java_name: v.typed_string("javaName"),
        os_name: v.typed_string("osName"),
        os_thread_id,
        java_thread_id,
    }
}

/// `RecordedStackTrace`'s and `RecordedFrame`'s getters.
fn stack_trace_of(o: &Obj, time: &TimeConverter) -> StackTrace {
    let v = obj_view(o, time);
    let frames = match v.get_typed("frames", Class::ObjectArray) {
        Typed::Val(Got::StructArray { view, elements, frames: true }) => elements
            .iter()
            .map(|e| match e {
                Value::Struct(values) | Value::Array(values) => {
                    let f = View { vals: Vals::Plain(values), ..view };
                    let line_number = match f.get_typed("lineNumber", Class::Int) {
                        Typed::Val(Got::Prim(Value::Int(i))) => *i,
                        Typed::Null => null_pointer("lineNumber"),
                        _ => -1,
                    };
                    let method = match f.get_typed("method", Class::Kind(Kind::Method)) {
                        Typed::Val(Got::Obj(m)) => Some(method_of(m, time)),
                        _ => None,
                    };
                    Frame { method, line_number, r#type: f.typed_string("type") }
                }
                _ => panic!("ClassCastException: a stack frame is not an Object[]"),
            })
            .collect(),
        Typed::Val(_) => panic!("ClassCastException: frames are not RecordedFrames"),
        Typed::Default | Typed::Null => Vec::new(),
    };
    StackTrace { frames, truncated: v.typed_bool("truncated", true) }
}

/// `RecordedMethod`'s getters, the type's name by `RecordedClass.getName`.
fn method_of(o: &Obj, time: &TimeConverter) -> Method {
    let v = obj_view(o, time);
    let type_name = match v.get_typed("type", Class::Kind(Kind::Class)) {
        Typed::Val(Got::Obj(c)) => obj_view(c, time).typed_string("name").map(|n| n.replace('/', ".")),
        _ => None,
    };
    Method { type_name, name: v.typed_string("name"), descriptor: v.typed_string("descriptor") }
}

#[cfg(test)]
mod tests {
    use super::java_utf8;

    fn utf16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn malformed_utf8_is_replaced_as_the_jdk_does() {
        // An encoded surrogate is one replacement in the JDK, three in Rust's lossy decoding.
        assert_eq!(utf16(&java_utf8(b"a\xed\xa0\x80b")), utf16("a\u{fffd}b"));
        // Modified UTF-8's NUL.
        assert_eq!(utf16(&java_utf8(b"\xc0\x80")), utf16("\u{fffd}\u{fffd}"));
        // A truncated 3-byte sequence at the end.
        assert_eq!(utf16(&java_utf8(b"x\xe2\x82")), utf16("x\u{fffd}"));
        // An overlong 4-byte sequence.
        assert_eq!(utf16(&java_utf8(b"\xf0\x80\x80\x80z")), utf16("\u{fffd}\u{fffd}\u{fffd}\u{fffd}z"));
        assert_eq!(java_utf8("caf\u{e9} \u{1f600}".as_bytes()), "caf\u{e9} \u{1f600}");
    }
}
