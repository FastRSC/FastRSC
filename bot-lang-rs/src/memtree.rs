//! Kept memory as its owner reads and changes it (docs/hosted-engine.md §10.1): a store shown as a tree of JSON, edits
//! applied to it in order, all or none, within a script's limits, and its content version.
//!
//! `bot.memory` and `bot.worldMemory` are graphs of objects (mem.rs `Image`), `bot.userMemory` a value a key, each a
//! graph of its own (`Kv`). Each is read into a `Graph` here to be shown or changed. A graph store's edits are made to
//! its live objects (`edit_live`), the ones its bots hold, as a script's writes are: the objects they change keep who
//! they are, and the store's next save has the changes as entries of its log. One a row holds is loaded into a store of
//! its own to be changed so (`edit_row`), the save appended to the row's log. To be shown, an image is loaded into a
//! store of its own kind (`MemStore`), as the engine loads one, which counts it against its cap and numbers its objects
//! as `Table::snapshot` does: whose bytes its version is of.

use crate::api::{DEF_KINDS, MAX_DEPTH, MAX_LIST, MAX_SHARED, MAX_SHARED_VALUE, MAX_TEXT};
use crate::mem::{
    self, DEF, FALSE, Image, Kv, LIST, MAP, MemStore, NULL, NUM, OBJ, OBJ_TABLE, Piece, REF, SET, Streamed, TEXT, TRUE,
    UNDEF, get_var, paired, put_var,
};
use crate::obj::{Data, Obj, empty};
use crate::program::Program;
use crate::store::{Keep, ListOp, ROOT_PID, Store, Table};
use crate::value::{Heap, Value, str_of};
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

/// The most edits one change makes.
pub const EDITS_MOST: usize = 256;
/// The most bytes of JSON one change's edits take.
pub const EDITS_BYTES: usize = 60_000;

/// Which graph store an image is of: a bot's `bot.memory`, or the user's `bot.worldMemory` on a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bot,
    World,
}

/// A store as its owner sees it: its content version, what it takes against its cap, and its tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub version: u64,
    pub kept: u64,
    pub cap: u64,
    pub tree: Json,
}

/// What a change came to: what it made and the store after it as shown; or the store as it is, the change refused, and
/// why. A change is made to the store as it is when its owner takes it, whatever was read before: the later of it and
/// a script's write stands.
#[derive(Clone, Debug)]
pub enum Edited<T> {
    Done(T, Shown),
    Refused(String, Shown),
}

/// The content version of a store's canonical bytes: the first 8 bytes of their SHA-256.
pub fn version(bytes: &[u8]) -> u64 {
    let d = Sha256::digest(bytes);
    u64::from_be_bytes(d[..8].try_into().expect("8 bytes"))
}

/// A store of `bot.memory` or `bot.worldMemory` as a row holds it (`Image::from_parts`); None for bytes that are not.
pub fn image_of_row(base: &[u8], log: &[u8]) -> Option<Image> {
    Image::from_parts(base, log)
}

/// `bot.userMemory` as a row and the user's record in TICK hold it: its keeper's version (u64, big-endian), then
/// `Kv::to_bytes`; none for an empty one at version 0. None for bytes that are not.
pub fn user_of_row(base: &[u8]) -> Option<(u64, Kv)> {
    if base.is_empty() {
        return Some((0, Kv::default()));
    }
    let v = u64::from_be_bytes(base.get(..8)?.try_into().ok()?);
    let rest = &base[8..];
    Some((v, if rest.is_empty() { Kv::default() } else { Kv::from_bytes(rest)? }))
}

/// `kv` as a row holds it at its keeper's version `v` (`user_of_row`).
pub fn user_row(v: u64, kv: &Kv) -> Vec<u8> {
    let b = kv.to_bytes();
    let mut out = Vec::with_capacity(8 + b.len());
    out.extend_from_slice(&v.to_be_bytes());
    out.extend_from_slice(&b);
    out
}

/// `img`, of `kind`, as a store loads it: its objects numbered as found from its root, with what it takes and its cap;
/// None for an image that is not the format.
pub fn canonical(kind: Kind, img: &Image) -> Option<(Image, u64, u64)> {
    const NAME: &str = "scratch";
    let mut m: MemStore<()> = MemStore::new();
    let bot = match kind {
        Kind::Bot => {
            m.set_bot(NAME, img.clone());
            if !m.open(NAME).1 {
                return None;
            }
            Some(NAME)
        }
        Kind::World => {
            if !m.set_world(img.clone()) {
                return None;
            }
            None
        }
    };
    let (kept, cap) = m.kept(bot)?;
    Some((m.live(bot)?, kept, cap))
}

/// `img`, of `kind`, shown; None for an image that is not the format.
pub fn show_image(kind: Kind, img: &Image) -> Option<Shown> {
    let (img, kept, cap) = canonical(kind, img)?;
    shown_image(&img, kept, cap)
}

fn shown_image(canon: &Image, kept: u64, cap: u64) -> Option<Shown> {
    let (g, root) = Graph::of_image(canon)?;
    let tree = Render::new(&g).node(&Node::Obj(root), 0);
    Some(Shown { version: version(&canon.to_bytes()), kept, cap, tree })
}

/// The name of the scratch store a row's bot store is loaded into.
const SCRATCH: &str = "scratch";

/// `edits` (JSON, §10.1) made to the store of `kind` a row holds as `base` and `log` (`Image::from_parts`): loaded into
/// a store of its own and changed there as a live one is (`edit_live`), the change what the row is to take, as a
/// running bot's save would go (`Streamed`): its save as the log's next part, or, past the base's size, the store whole
/// as a new base. None for a row that does not read.
pub fn edit_row(kind: Kind, base: &[u8], log: &[u8], edits: &[u8]) -> Option<Edited<Piece>> {
    let img = Image::from_parts(base, log)?;
    let before = show_image(kind, &img)?;
    let mut m: MemStore<()> = MemStore::new();
    m.keep_saves();
    let bot = match kind {
        Kind::Bot => {
            m.set_bot(SCRATCH, img);
            Some(SCRATCH)
        }
        Kind::World => {
            if !m.set_world(img) {
                return None;
            }
            None
        }
    };
    if let Err(why) = m.edit(bot, edits)? {
        return Some(Edited::Refused(why, before));
    }
    let save: Vec<u8> = m.take_saves().into_iter().flat_map(|(_, s)| s.bytes).collect();
    let after = match bot {
        Some(b) => m.bot(b).cloned().unwrap_or_default(),
        None => m.world().clone(),
    };
    let piece = if save.is_empty() { Piece::Log(save) } else { Streamed::at(base.len(), log.len()).next(&after, save) };
    Some(Edited::Done(piece, show_image(kind, &after)?))
}

/// `bot.userMemory` shown; None where a value is not the format.
pub fn show_kv(kv: &Kv) -> Option<Shown> {
    let mut items = Vec::with_capacity(kv.len());
    let mut sizes = Vec::with_capacity(kv.len());
    let mut next = 1;
    for (k, v) in kv.iter() {
        let (g, root) = Graph::of_value(v, &mut next)?;
        items.push(json!([k, Render::new(&g).node(&root, 1)]));
        sizes.push(v.len());
    }
    Some(Shown {
        version: version(&kv.to_bytes()),
        kept: kv.bytes() as u64,
        cap: MAX_SHARED as u64,
        tree: json!({"t": "obj", "items": items, "sizes": sizes}),
    })
}

/// `edits` made to `bot.userMemory` as it is: the memory after. None where a value is not the format.
pub fn edit_kv(kv: &Kv, edits: &[u8]) -> Option<Edited<Kv>> {
    let now = show_kv(kv)?;
    let edits = match parse(edits) {
        Ok(e) => e,
        Err(why) => return Some(Edited::Refused(why, now)),
    };
    let mut after = kv.clone();
    for e in &edits {
        if let Err(why) = edit_kv_once(&mut after, e) {
            return Some(Edited::Refused(why, now));
        }
    }
    if after.bytes() > MAX_SHARED as usize {
        let why =
            format!("bot.userMemory would take {} of its {}.", commas(after.bytes() as u64), commas(MAX_SHARED as u64));
        return Some(Edited::Refused(why, now));
    }
    let shown = show_kv(&after)?;
    Some(Edited::Done(after, shown))
}

fn edit_kv_once(kv: &mut Kv, e: &Edit) -> Result<(), String> {
    let (at, what) = match e {
        Edit::Clear => {
            kv.clear();
            return Ok(());
        }
        Edit::Set(at, v) => (at, Some(v)),
        Edit::Add(at, v) => (at, Some(v)),
        Edit::Delete(at) => (at, None),
    };
    let key = match at.first() {
        Some(Step::Key(k)) => k.clone(),
        Some(Step::Entry(Node::Text(k))) => k.clone(),
        Some(s) => return Err(format!("bot.userMemory's places start at a key, not {}.", s.said())),
        None => return Err("An edit names a place.".into()),
    };
    let rest = &at[1..];
    let bytes = match (e, rest.is_empty()) {
        (Edit::Set(..), true) => {
            let mut g = Graph::default();
            let root = g.insert(what.expect("a value"));
            Some(g.to_value(&root))
        }
        (Edit::Delete(_), true) => {
            if kv.get(&key).is_none() {
                return Err(format!("No key {}.", quoted(&key)));
            }
            None
        }
        _ => {
            let Some(b) = kv.get(&key) else { return Err(format!("No key {}.", quoted(&key))) };
            let (mut g, root) = Graph::of_value(b, &mut 1).ok_or("A value that does not read.")?;
            let e = match e {
                Edit::Set(_, v) => Edit::Set(rest.to_vec(), v.clone()),
                Edit::Add(_, v) => Edit::Add(rest.to_vec(), v.clone()),
                Edit::Delete(_) => Edit::Delete(rest.to_vec()),
                Edit::Clear => unreachable!("cleared"),
            };
            g.apply(root.clone(), &e)?;
            Some(g.to_value(&root))
        }
    };
    if let Some(b) = &bytes
        && b.len() > MAX_SHARED_VALUE as usize
    {
        return Err(format!(
            "A value of bot.userMemory takes at most {}: {} would take {}.",
            commas(MAX_SHARED_VALUE as u64),
            quoted(&key),
            commas(b.len() as u64)
        ));
    }
    kv.put(&key, bytes.as_deref());
    Ok(())
}

/// A value of a graph: a scalar, or one of its objects.
#[derive(Clone, Debug, PartialEq)]
enum Node {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Text(String),
    Def(u8, i32),
    Obj(usize),
}

impl Node {
    /// The same key of a Map or member of a Set: a number by its value (NaN one), the rest by what they are.
    fn same(&self, o: &Node) -> bool {
        match (self, o) {
            (Node::Num(a), Node::Num(b)) => a == b || a.is_nan() && b.is_nan(),
            (a, b) => a == b,
        }
    }
}

/// An object of a graph: its tag (mem.rs), its items (a Map's and an object's key, value, key, value), its id shown.
#[derive(Clone, Debug)]
struct Object {
    tag: u8,
    items: Vec<Node>,
    id: u32,
}

#[derive(Default, Debug)]
struct Graph {
    objs: Vec<Object>,
    /// What the edits applied changed, in order, by object: what the store's save is to say of each (`edit_live`).
    changed: Vec<(usize, Changed)>,
}

/// A change of an object of a graph, as its store's save is to say it.
#[derive(Clone, Debug)]
enum Changed {
    /// An entry of a Set, Map or object set (false) or deleted (true), by its key.
    Entry(Node, bool),
    /// A list's item written.
    Item(u32),
    /// An item added at a list's end.
    Push,
    /// Its record written whole: a list's item taken from among the others, or the root cleared.
    Whole,
}

/// A scalar read at `at` of `b`, past it; Some(None) for an object's tag there, None for bytes that are not the format.
fn read_scalar(b: &[u8], at: &mut usize) -> Option<Option<Node>> {
    Some(match mem::get_scalar::<()>(b, at)? {
        None => None,
        Some(v) => Some(match v {
            Value::Undef => Node::Undef,
            Value::Null => Node::Null,
            Value::Bool(x) => Node::Bool(x),
            Value::Num(x) => Node::Num(x),
            Value::Def { kind, id } => Node::Def(kind, id),
            Value::Kept(s) => Node::Text(s.to_string()),
            _ => return None,
        }),
    })
}

fn put_scalar(out: &mut Vec<u8>, n: &Node) {
    match n {
        Node::Undef => out.push(UNDEF),
        Node::Null => out.push(NULL),
        Node::Bool(false) => out.push(FALSE),
        Node::Bool(true) => out.push(TRUE),
        Node::Num(x) => {
            out.push(NUM);
            out.extend_from_slice(&x.to_le_bytes());
        }
        Node::Def(kind, id) => {
            out.push(DEF);
            out.push(*kind);
            put_var(out, *id as i64 as u64);
        }
        Node::Text(s) => {
            out.push(TEXT);
            put_var(out, s.len() as u64);
            out.extend_from_slice(s.as_bytes());
        }
        Node::Obj(_) => unreachable!("a scalar"),
    }
}

fn is_object_tag(tag: u8) -> bool {
    matches!(tag, LIST | SET | MAP | OBJ | OBJ_TABLE)
}

impl Graph {
    /// An image's objects, each its id its own; with its root's place. None for records that are not the format.
    fn of_image(img: &Image) -> Option<(Graph, usize)> {
        let img = img.compacted();
        let mut g = Graph::default();
        let mut place: HashMap<u32, usize> = HashMap::with_capacity(img.objs.len());
        for (&pid, rec) in &img.objs {
            let tag = *rec.first()?;
            if !is_object_tag(tag) {
                return None;
            }
            place.insert(pid, g.objs.len());
            g.objs.push(Object { tag, items: Vec::new(), id: pid });
        }
        for (pid, rec) in &img.objs {
            let i = place[pid];
            let tag = rec[0];
            let mut at = 1;
            let n = get_var(rec, &mut at)?;
            let left = if paired(tag) { n.checked_mul(2)? } else { n };
            let mut items = Vec::with_capacity(left.min(rec.len() as u64) as usize);
            for _ in 0..left {
                match read_scalar(rec, &mut at)? {
                    Some(n) => items.push(n),
                    None => {
                        if *rec.get(at)? != REF {
                            return None;
                        }
                        at += 1;
                        let id = u32::try_from(get_var(rec, &mut at)?).ok()?;
                        items.push(Node::Obj(*place.get(&id)?));
                    }
                }
            }
            if at != rec.len() {
                return None;
            }
            g.objs[i].items = items;
        }
        let root = *place.get(&ROOT_PID)?;
        Some((g, root))
    }

    /// Its objects from `root` as an image: the root `ROOT_PID`, the rest numbered as they are found; those not
    /// reached left out.
    #[cfg(test)]
    fn to_image(&self, root: usize) -> Image {
        let mut ids: HashMap<usize, u32> = HashMap::new();
        ids.insert(root, ROOT_PID);
        let mut todo = vec![root];
        let mut img = Image::default();
        while let Some(o) = todo.pop() {
            let obj = &self.objs[o];
            let mut rec = vec![obj.tag];
            put_var(&mut rec, if paired(obj.tag) { obj.items.len() / 2 } else { obj.items.len() } as u64);
            for item in &obj.items {
                match item {
                    Node::Obj(j) => {
                        let next = ids.len() as u32 + ROOT_PID;
                        let id = *ids.entry(*j).or_insert_with(|| {
                            todo.push(*j);
                            next
                        });
                        rec.push(REF);
                        put_var(&mut rec, id as u64);
                    }
                    s => put_scalar(&mut rec, s),
                }
            }
            img.objs.insert(ids[&o], rec.into());
        }
        img
    }

    /// A value as `mem::encode` wrote it, its objects numbered from `next` on; with its root. None for bytes that are
    /// not the format.
    fn of_value(b: &[u8], next: &mut u32) -> Option<(Graph, Node)> {
        let mut g = Graph::default();
        let mut open: Vec<(usize, u64)> = Vec::new();
        let mut at = 0;
        let first = g.read_value(b, &mut at, &mut open, next)?;
        while let Some(k) = open.len().checked_sub(1) {
            let v = g.read_value(b, &mut at, &mut open, next)?;
            // An object just opened is the value of the one open before it; its own items come next.
            let o = open[k].0;
            g.objs[o].items.push(v);
            open[k].1 -= 1;
            if open[k].1 == 0 {
                open.remove(k);
            }
        }
        (at == b.len()).then_some((g, first))
    }

    fn read_value(&mut self, b: &[u8], at: &mut usize, open: &mut Vec<(usize, u64)>, next: &mut u32) -> Option<Node> {
        if let Some(n) = read_scalar(b, at)? {
            return Some(n);
        }
        let tag = *b.get(*at)?;
        *at += 1;
        let n = get_var(b, at)?;
        if tag == REF {
            return (n < self.objs.len() as u64).then_some(Node::Obj(n as usize));
        }
        if !is_object_tag(tag) {
            return None;
        }
        let left = if paired(tag) { n.checked_mul(2)? } else { n };
        let i = self.objs.len();
        self.objs.push(Object { tag, items: Vec::new(), id: *next });
        *next += 1;
        if left > 0 {
            open.push((i, left));
        }
        Some(Node::Obj(i))
    }

    /// The value from `root` as `mem::encode` writes one: each object at its first place, a `REF` to its number after.
    fn to_value(&self, root: &Node) -> Vec<u8> {
        let mut out = Vec::new();
        let mut seen: HashMap<usize, u64> = HashMap::new();
        let mut todo = vec![root.clone()];
        while let Some(n) = todo.pop() {
            match n {
                Node::Obj(i) => {
                    if let Some(k) = seen.get(&i) {
                        out.push(REF);
                        put_var(&mut out, *k);
                    } else {
                        seen.insert(i, seen.len() as u64);
                        let o = &self.objs[i];
                        out.push(o.tag);
                        put_var(&mut out, if paired(o.tag) { o.items.len() / 2 } else { o.items.len() } as u64);
                        todo.extend(o.items.iter().rev().cloned());
                    }
                }
                s => put_scalar(&mut out, &s),
            }
        }
        out
    }

    /// `v` made of new objects: its node.
    fn insert(&mut self, v: &New) -> Node {
        match v {
            New::Scalar(n) => n.clone(),
            New::Obj(tag, items) => {
                let i = self.objs.len();
                self.objs.push(Object { tag: *tag, items: Vec::new(), id: 0 });
                let items: Vec<Node> = items.iter().map(|x| self.insert(x)).collect();
                self.objs[i].items = items;
                Node::Obj(i)
            }
        }
    }

    /// Where step `s` is in object `o`'s items: its value's place, a Set's member's, a list's item's; None for none.
    fn place(&self, o: usize, s: &Step) -> Result<Option<usize>, String> {
        let obj = &self.objs[o];
        let pair = |key: &Node| (0..obj.items.len() / 2).find(|&p| obj.items[2 * p].same(key)).map(|p| 2 * p + 1);
        match (obj.tag, s) {
            (OBJ | OBJ_TABLE, Step::Key(k)) => Ok(pair(&Node::Text(k.clone()))),
            (MAP, Step::Key(k)) => Ok(pair(&Node::Text(k.clone()))),
            (MAP, Step::Entry(e)) => Ok(pair(e)),
            (SET, Step::Entry(e)) => Ok(obj.items.iter().position(|m| m.same(e))),
            (SET, Step::Key(k)) => Ok(obj.items.iter().position(|m| m.same(&Node::Text(k.clone())))),
            (LIST, Step::Index(n)) => Ok((*n < obj.items.len() as u64).then_some(*n as usize)),
            (tag, s) => Err(format!("{} has no {}.", tag_said(tag), s.said())),
        }
    }

    /// The object `steps` lead to from `from`.
    fn object_at(&self, from: Node, steps: &[Step]) -> Result<usize, String> {
        let mut cur = from;
        for s in steps {
            let Node::Obj(o) = cur else {
                return Err(format!("Nothing is inside a {} at {}.", node_said(&cur), s.said()));
            };
            match self.place(o, s)? {
                Some(p) => cur = self.objs[o].items[p].clone(),
                None => return Err(format!("Nothing at {}.", s.said())),
            }
        }
        match cur {
            Node::Obj(o) => Ok(o),
            n => Err(format!("A {} holds nothing.", node_said(&n))),
        }
    }

    /// Edit `e` made from `root`, the store's.
    fn apply(&mut self, root: Node, e: &Edit) -> Result<(), String> {
        match e {
            Edit::Clear => {
                let Node::Obj(r) = root else { unreachable!("a store's root is an object") };
                self.objs[r].items.clear();
                self.changed.push((r, Changed::Whole));
                Ok(())
            }
            Edit::Set(at, v) => {
                let (last, up) = at.split_last().ok_or("An edit names a place.")?;
                let o = self.object_at(root, up)?;
                let place = self.place(o, last)?;
                let tag = self.objs[o].tag;
                match (tag, last) {
                    (SET, _) => return Err("A Set's members are added, not set.".into()),
                    (LIST, Step::Index(n)) if place.is_none() && *n != self.objs[o].items.len() as u64 => {
                        return Err(format!("No item {n}: the list holds {}.", self.objs[o].items.len()));
                    }
                    (LIST, _) if place.is_none() && self.objs[o].items.len() >= MAX_LIST => {
                        return Err(format!("A list holds at most {} items.", commas(MAX_LIST as u64)));
                    }
                    _ => {}
                }
                let n = self.insert(v);
                let items = &mut self.objs[o].items;
                let changed = match (place, tag, last) {
                    (Some(p), LIST, _) => {
                        items[p] = n;
                        Changed::Item(p as u32)
                    }
                    (Some(p), _, _) => {
                        items[p] = n;
                        Changed::Entry(items[p - 1].clone(), false)
                    }
                    (None, LIST, _) => {
                        items.push(n);
                        Changed::Push
                    }
                    (None, OBJ | OBJ_TABLE, Step::Key(k)) | (None, MAP, Step::Key(k)) => {
                        items.push(Node::Text(k.clone()));
                        items.push(n);
                        Changed::Entry(Node::Text(k.clone()), false)
                    }
                    (None, MAP, Step::Entry(k)) => {
                        items.push(k.clone());
                        items.push(n);
                        Changed::Entry(k.clone(), false)
                    }
                    _ => unreachable!("a place checked"),
                };
                self.changed.push((o, changed));
                Ok(())
            }
            Edit::Delete(at) => {
                let (last, up) = at.split_last().ok_or("An edit names a place.")?;
                let o = self.object_at(root, up)?;
                let Some(p) = self.place(o, last)? else { return Err(format!("Nothing at {}.", last.said())) };
                let tag = self.objs[o].tag;
                let items = &mut self.objs[o].items;
                let changed = if paired(tag) {
                    let k = items[p - 1].clone();
                    items.drain(p - 1..=p);
                    Changed::Entry(k, true)
                } else if tag == SET {
                    Changed::Entry(items.remove(p), true)
                } else {
                    items.remove(p);
                    Changed::Whole
                };
                self.changed.push((o, changed));
                Ok(())
            }
            Edit::Add(at, v) => {
                let o = self.object_at(root, at)?;
                match self.objs[o].tag {
                    SET => {
                        let New::Scalar(m) = v else {
                            return Err("A Set's members are texts, numbers, booleans or defs.".into());
                        };
                        if !self.objs[o].items.iter().any(|x| x.same(m)) {
                            self.objs[o].items.push(m.clone());
                            self.changed.push((o, Changed::Entry(m.clone(), false)));
                        }
                        Ok(())
                    }
                    LIST => {
                        if self.objs[o].items.len() >= MAX_LIST {
                            return Err(format!("A list holds at most {} items.", commas(MAX_LIST as u64)));
                        }
                        let n = self.insert(v);
                        self.objs[o].items.push(n);
                        self.changed.push((o, Changed::Push));
                        Ok(())
                    }
                    tag => Err(format!("{} takes no add: a list or a Set does.", tag_said(tag))),
                }
            }
        }
    }
}

/// Store `s`'s objects as a graph, its root first, each graph object's live one at its place in the list with it. None
/// for a value no store holds.
fn of_live<P: Clone>(s: &Store<P>) -> Option<(Graph, Vec<Rc<Obj<P>>>)> {
    let prog = Program::default();
    let heap: Heap<P> = Heap::default();
    let root = s.root();
    let mut g = Graph::default();
    let mut objs = vec![root.clone()];
    let mut place: HashMap<*const Obj<P>, usize> = HashMap::from([(Rc::as_ptr(&root), 0)]);
    let mut node = |v: &Value<P>, objs: &mut Vec<Rc<Obj<P>>>| -> Option<Node> {
        Some(match v {
            Value::Undef => Node::Undef,
            Value::Null => Node::Null,
            Value::Bool(b) => Node::Bool(*b),
            Value::Num(x) => Node::Num(*x),
            Value::Def { kind, id } => Node::Def(*kind, *id),
            Value::Obj(o) => Node::Obj(*place.entry(Rc::as_ptr(o)).or_insert_with(|| {
                objs.push(o.clone());
                objs.len() - 1
            })),
            v => Node::Text(str_of(&prog, &heap, v)?.to_owned()),
        })
    };
    let mut i = 0;
    while i < objs.len() {
        let o = objs[i].clone();
        let data = o.data.borrow();
        let (tag, items) = match &*data {
            Data::List(items) => (LIST, items.iter().map(|v| node(v, &mut objs)).collect::<Option<Vec<_>>>()?),
            Data::Coll(c) => {
                let mut items = Vec::with_capacity(if c.map { 2 * c.live } else { c.live });
                for k in (0..c.keys.len()).filter(|&k| !c.dead[k]) {
                    items.push(node(&c.keys[k], &mut objs)?);
                    if c.map {
                        items.push(node(&c.vals[k], &mut objs)?);
                    }
                }
                (mem::coll_tag(c), items)
            }
        };
        g.objs.push(Object { tag, items, id: i as u32 + 1 });
        i += 1;
    }
    Some((g, objs))
}

/// Node `n` as a store holds it, its objects those of `objs`.
fn value_of<P>(n: &Node, objs: &[Rc<Obj<P>>]) -> Value<P> {
    match n {
        Node::Undef => Value::Undef,
        Node::Null => Value::Null,
        Node::Bool(b) => Value::Bool(*b),
        Node::Num(x) => Value::Num(*x),
        Node::Text(t) => Value::Kept(Rc::new(t.clone())),
        Node::Def(kind, id) => Value::Def { kind: *kind, id: *id },
        Node::Obj(i) => Value::Obj(objs[*i].clone()),
    }
}

/// `edits` (JSON, §10.1) made by the store's owner to store `s` of `table`, live, between ticks: in order, all or none,
/// within its cap. Each object an edit changes is changed in place, keeping who it is, so a script that holds it sees
/// the change, and one it deletes leaves the store as one a script deleted does, its first holder's where a bot holds
/// it. Each change goes into the store's next save as a script's does: an entry set or deleted, a list's item written
/// or added, an object new to the store or a list whose item was taken from among the others written whole. Err why
/// it was refused, nothing changed; None for a store that does not read.
pub(crate) fn edit_live<P: Clone>(table: &Table<P>, s: &Store<P>, edits: &[u8]) -> Option<Result<(), String>> {
    let edits = match parse(edits) {
        Ok(e) => e,
        Err(why) => return Some(Err(why)),
    };
    let (mut g, mut objs) = of_live(s)?;
    let live = objs.len();
    for e in &edits {
        if let Err(why) = g.apply(Node::Obj(0), e) {
            return Some(Err(why));
        }
    }
    // What the store holds after, from its root: each object changed or new made, the rest as they are.
    let mut reached = vec![false; g.objs.len()];
    reached[0] = true;
    let mut todo = vec![0];
    let mut order = Vec::new();
    while let Some(i) = todo.pop() {
        order.push(i);
        for n in &g.objs[i].items {
            if let Node::Obj(j) = n
                && !std::mem::replace(&mut reached[*j], true)
            {
                todo.push(*j);
            }
        }
    }
    let mut changed = vec![false; g.objs.len()];
    for &(i, _) in &g.changed {
        changed[i] = true;
    }
    for c in changed.iter_mut().skip(live) {
        *c = true;
    }
    for _ in live..g.objs.len() {
        objs.push(Obj::new(table.next_serial(), Data::List(VecDeque::new()), 0));
    }
    let prog = Program::default();
    let mut heap: Heap<P> = Heap::default();
    let mut made = Vec::new();
    let mut kept = 0u64;
    for &i in &order {
        if !changed[i] {
            kept += objs[i].bytes.get();
            continue;
        }
        let items = g.objs[i].items.iter().map(|n| value_of(n, &objs)).collect();
        let Some((data, bytes)) = mem::data_of(&prog, &heap, g.objs[i].tag, items) else {
            return Some(Err(format!("{} would not read back.", s.label())));
        };
        kept += bytes;
        made.push((i, data, bytes));
    }
    // The root's record, which the cap does not count (`store::root_kept`).
    kept -= crate::api::OBJ_BYTES as u64;
    if kept > s.cap {
        return Some(Err(format!("{} would take {} of its {}.", s.label(), commas(kept), commas(s.cap))));
    }
    // A tick's mark of its own: what it marks dirty is saved once, whatever the last tick marked.
    table.tick();
    for (i, data, bytes) in made {
        let o = &objs[i];
        debug_assert_eq!(o.iters.get(), 0, "no for…of goes through an object between ticks");
        *o.data.borrow_mut() = data;
        o.bytes.set(bytes);
        if i >= live {
            o.home.set(s.id);
            o.fresh.set(false);
        }
    }
    let (mut work, mut released, mut undo) = (0, Vec::new(), Vec::new());
    let mut keep = Keep::new(&prog, &mut heap, &mut work, table, &mut released, &mut undo);
    keep.journal = false;
    keep.recount_store(s, true);
    debug_assert_eq!(s.kept.get(), kept, "a store's count after an edit");
    keep.note_store(s);
    for (i, c) in &g.changed {
        let o = &objs[*i];
        if *i >= live || o.home.get() != s.id {
            // New, written whole where the save finds it; or gone from the store.
            continue;
        }
        match c {
            _ if o.pid.get() == 0 => keep.dirty(s, o),
            Changed::Whole => keep.dirty(s, o),
            Changed::Entry(k, deleted) => s.saving.borrow_mut().ops.push((o.clone(), value_of(k, &objs), *deleted)),
            Changed::Item(p) => s.saving.borrow_mut().lists.push((o.clone(), ListOp::Set(*p))),
            Changed::Push => s.saving.borrow_mut().lists.push((o.clone(), ListOp::Push(1))),
        }
    }
    drop(keep);
    s.poked.set(true);
    for o in released {
        if !o.kept() {
            empty(&o);
        }
    }
    Some(Ok(()))
}

fn tag_said(tag: u8) -> &'static str {
    match tag {
        LIST => "A list",
        SET => "A Set",
        MAP => "A Map",
        _ => "An object",
    }
}

fn node_said(n: &Node) -> &'static str {
    match n {
        Node::Undef => "undefined",
        Node::Null => "null",
        Node::Bool(_) => "boolean",
        Node::Num(_) => "number",
        Node::Text(_) => "text",
        Node::Def(..) => "def",
        Node::Obj(_) => "object",
    }
}

/// A store's graph as JSON (§10.1): each object in full where first met, a `ref` after, `deep` past `MAX_DEPTH`.
struct Render<'g> {
    g: &'g Graph,
    shown: Vec<bool>,
}

impl<'g> Render<'g> {
    fn new(g: &'g Graph) -> Self {
        Render { g, shown: vec![false; g.objs.len()] }
    }

    fn node(&mut self, n: &Node, deep: u8) -> Json {
        match n {
            Node::Undef => json!({"t": "undefined"}),
            Node::Null => json!({"t": "null"}),
            Node::Bool(b) => json!({"t": "bool", "v": b}),
            Node::Num(x) => json!({"t": "num", "v": num_json(*x)}),
            Node::Text(s) => json!({"t": "text", "v": s}),
            Node::Def(kind, id) => {
                json!({"t": "def", "kind": DEF_KINDS.get(*kind as usize).copied().unwrap_or("def"), "id": id})
            }
            Node::Obj(i) => {
                let o = &self.g.objs[*i];
                if self.shown[*i] {
                    return json!({"t": "ref", "id": o.id});
                }
                if deep >= MAX_DEPTH {
                    return json!({"t": "deep", "id": o.id});
                }
                self.shown[*i] = true;
                let items: Vec<Json> = match o.tag {
                    OBJ | OBJ_TABLE => o
                        .items
                        .chunks(2)
                        .map(|kv| {
                            let k = match &kv[0] {
                                Node::Text(s) => Json::String(s.clone()),
                                other => self.node(other, deep + 1),
                            };
                            json!([k, self.node(&kv[1], deep + 1)])
                        })
                        .collect(),
                    MAP => o
                        .items
                        .chunks(2)
                        .map(|kv| json!([self.node(&kv[0], deep + 1), self.node(&kv[1], deep + 1)]))
                        .collect(),
                    _ => o.items.iter().map(|x| self.node(x, deep + 1)).collect(),
                };
                let t = match o.tag {
                    LIST => "list",
                    SET => "set",
                    MAP => "map",
                    _ => "obj",
                };
                json!({"t": t, "id": o.id, "items": items})
            }
        }
    }
}

fn num_json(x: f64) -> Json {
    match serde_json::Number::from_f64(x) {
        Some(n) => Json::Number(n),
        None if x.is_nan() => Json::String("NaN".into()),
        None if x > 0.0 => Json::String("Infinity".into()),
        None => Json::String("-Infinity".into()),
    }
}

/// A step of an edit's place: an object's field (or the user's key), a list's item, a Map's key or a Set's member.
#[derive(Clone, Debug)]
enum Step {
    Key(String),
    Index(u64),
    Entry(Node),
}

impl Step {
    fn said(&self) -> String {
        match self {
            Step::Key(k) => quoted(k),
            Step::Index(n) => format!("[{n}]"),
            Step::Entry(Node::Text(s)) => quoted(s),
            Step::Entry(n) => match n {
                Node::Num(x) => format!("{x}"),
                Node::Bool(b) => b.to_string(),
                Node::Def(k, id) => format!("[{} {id}]", DEF_KINDS.get(*k as usize).copied().unwrap_or("def")),
                n => node_said(n).to_owned(),
            },
        }
    }
}

/// A value an edit writes: a scalar, or a new object of its items (an object's and a Map's key, value, key, value).
#[derive(Clone, Debug)]
enum New {
    Scalar(Node),
    Obj(u8, Vec<New>),
}

#[derive(Clone, Debug)]
enum Edit {
    Set(Vec<Step>, New),
    Delete(Vec<Step>),
    Add(Vec<Step>, New),
    Clear,
}

/// A change's edits as JSON, §10.1; why not, in words.
fn parse(b: &[u8]) -> Result<Vec<Edit>, String> {
    if b.len() > EDITS_BYTES {
        return Err(format!("A change is at most {} bytes.", commas(EDITS_BYTES as u64)));
    }
    let j: Json = serde_json::from_slice(b).map_err(|e| {
        if e.to_string().contains("recursion") {
            "Values nest too deep.".to_owned()
        } else {
            format!("Edits not read: {e}.")
        }
    })?;
    let Json::Array(list) = j else { return Err("Edits are a list.".into()) };
    if list.len() > EDITS_MOST {
        return Err(format!("A change makes at most {EDITS_MOST} edits."));
    }
    list.iter().map(edit_of).collect()
}

fn edit_of(j: &Json) -> Result<Edit, String> {
    let Json::Object(o) = j else { return Err("An edit is an object.".into()) };
    if o.get("clear") == Some(&Json::Bool(true)) && o.len() == 1 {
        return Ok(Edit::Clear);
    }
    let at = match o.get("at") {
        Some(Json::Array(steps)) => steps.iter().map(step_of).collect::<Result<Vec<_>, _>>()?,
        _ => return Err("An edit names its place, at.".into()),
    };
    match (o.get("set"), o.get("delete"), o.get("add"), o.len()) {
        (Some(v), None, None, 2) => Ok(Edit::Set(at, new_of(v, 0)?)),
        (None, Some(Json::Bool(true)), None, 2) => Ok(Edit::Delete(at)),
        (None, None, Some(v), 2) => Ok(Edit::Add(at, new_of(v, 0)?)),
        _ => Err("An edit sets, deletes, adds or clears.".into()),
    }
}

fn step_of(j: &Json) -> Result<Step, String> {
    let Json::Object(o) = j else { return Err("A step is an object.".into()) };
    if o.len() != 1 {
        return Err("A step is a key, an index or an entry.".into());
    }
    match o.iter().next().expect("one") {
        (k, Json::String(s)) if k == "key" => {
            text_fits(s)?;
            Ok(Step::Key(s.clone()))
        }
        (k, Json::Number(n)) if k == "index" => {
            n.as_u64().map(Step::Index).ok_or_else(|| "An index is a whole number.".into())
        }
        (k, v) if k == "entry" => match new_of(v, 0)? {
            New::Scalar(n) => Ok(Step::Entry(n)),
            New::Obj(..) => Err("An entry is a text, number, boolean or def.".into()),
        },
        _ => Err("A step is a key, an index or an entry.".into()),
    }
}

fn text_fits(s: &str) -> Result<(), String> {
    if s.len() > MAX_TEXT && s.encode_utf16().count() > MAX_TEXT {
        return Err(format!("A text is at most {} long.", commas(MAX_TEXT as u64)));
    }
    Ok(())
}

/// A value of an edit, `deep` objects in.
fn new_of(j: &Json, deep: u8) -> Result<New, String> {
    let Json::Object(o) = j else { return Err("A value is an object with its t.".into()) };
    let t = o.get("t").and_then(Json::as_str).ok_or("A value names its t.")?;
    let v = o.get("v");
    let scalar = |n: Node| Ok(New::Scalar(n));
    match t {
        "undefined" => scalar(Node::Undef),
        "null" => scalar(Node::Null),
        "bool" => scalar(Node::Bool(v.and_then(Json::as_bool).ok_or("A boolean's v is true or false.")?)),
        "num" => scalar(Node::Num(match v {
            Some(Json::Number(n)) => n.as_f64().ok_or("Not a number.")?,
            Some(Json::String(s)) if s == "NaN" => f64::NAN,
            Some(Json::String(s)) if s == "Infinity" => f64::INFINITY,
            Some(Json::String(s)) if s == "-Infinity" => f64::NEG_INFINITY,
            _ => return Err("A number's v is a number, NaN, Infinity or -Infinity.".into()),
        })),
        "text" => {
            let s = v.and_then(Json::as_str).ok_or("A text's v is a string.")?;
            text_fits(s)?;
            scalar(Node::Text(s.to_owned()))
        }
        "def" => {
            let kind = o.get("kind").and_then(Json::as_str).ok_or("A def names its kind.")?;
            let kind = DEF_KINDS.iter().position(|k| *k == kind).ok_or_else(|| format!("No def kind {kind}."))?;
            let id = o
                .get("id")
                .and_then(Json::as_i64)
                .and_then(|n| i32::try_from(n).ok())
                .ok_or("A def's id is a whole number.")?;
            scalar(Node::Def(kind as u8, id))
        }
        "obj" | "list" | "set" | "map" => {
            if deep >= MAX_DEPTH {
                return Err(format!("Values nest at most {MAX_DEPTH} deep."));
            }
            let items = match o.get("items") {
                Some(Json::Array(a)) => a,
                None => &Vec::new(),
                _ => return Err("An object's items are a list.".into()),
            };
            let pair = |x: &Json| -> Result<(Json, Json), String> {
                match x {
                    Json::Array(p) if p.len() == 2 => Ok((p[0].clone(), p[1].clone())),
                    _ => Err("An entry is a pair.".into()),
                }
            };
            let mut out = Vec::new();
            let tag = match t {
                "obj" => {
                    let mut keys = std::collections::HashSet::new();
                    for x in items {
                        let (k, v) = pair(x)?;
                        let Json::String(k) = k else { return Err("A field's name is a text.".into()) };
                        text_fits(&k)?;
                        if !keys.insert(k.clone()) {
                            return Err(format!("Field {} twice.", quoted(&k)));
                        }
                        out.push(New::Scalar(Node::Text(k)));
                        out.push(new_of(&v, deep + 1)?);
                    }
                    OBJ
                }
                "map" => {
                    for x in items {
                        let (k, v) = pair(x)?;
                        let New::Scalar(k) = new_of(&k, deep + 1)? else {
                            return Err("A Map's keys are scalars.".into());
                        };
                        if out.iter().step_by(2).any(|e| matches!(e, New::Scalar(n) if n.same(&k))) {
                            return Err("A Map holds each key once.".into());
                        }
                        out.push(New::Scalar(k));
                        out.push(new_of(&v, deep + 1)?);
                    }
                    MAP
                }
                "set" => {
                    for x in items {
                        let New::Scalar(m) = new_of(x, deep + 1)? else {
                            return Err("A Set's members are scalars.".into());
                        };
                        if out.iter().any(|e| matches!(e, New::Scalar(n) if n.same(&m))) {
                            return Err("A Set holds each member once.".into());
                        }
                        out.push(New::Scalar(m));
                    }
                    SET
                }
                _ => {
                    if items.len() > MAX_LIST {
                        return Err(format!("A list holds at most {} items.", commas(MAX_LIST as u64)));
                    }
                    for x in items {
                        out.push(new_of(x, deep + 1)?);
                    }
                    LIST
                }
            };
            Ok(New::Obj(tag, out))
        }
        "ref" | "deep" => Err("A new value is made whole: no ref.".into()),
        t => Err(format!("No value of t {t}.")),
    }
}

fn quoted(s: &str) -> String {
    let mut out = String::new();
    crate::text::json_str(&mut out, s);
    out
}

/// `n` in the site's one format: 1,063.
fn commas(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::with_capacity(d.len() + d.len() / 3);
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::MAX_MEMORY;

    fn empty_shown(kind: Kind) -> Shown {
        show_image(kind, &Image::default()).expect("an empty store")
    }

    fn done<T>(e: Option<Edited<T>>) -> (T, Shown) {
        match e.expect("readable") {
            Edited::Done(t, s) => (t, s),
            Edited::Refused(why, _) => panic!("refused: {why}"),
        }
    }

    fn refused<T>(e: Option<Edited<T>>) -> String {
        match e.expect("readable") {
            Edited::Refused(why, _) => why,
            Edited::Done(..) => panic!("done"),
        }
    }

    /// `edits` made to the row whose base is `img`: the row after, its log taken or its new base.
    fn edit(kind: Kind, img: &Image, edits: Json) -> Option<Edited<Image>> {
        let base = img.to_bytes();
        Some(match edit_row(kind, &base, &[], edits.to_string().as_bytes())? {
            Edited::Done(Piece::Whole(b), s) => Edited::Done(Image::from_bytes(&b).expect("a base"), s),
            Edited::Done(Piece::Log(l), s) => Edited::Done(Image::from_parts(&base, &l).expect("a row"), s),
            Edited::Refused(why, s) => Edited::Refused(why, s),
        })
    }

    fn text(s: &str) -> Json {
        json!({"t": "text", "v": s})
    }

    fn num(x: f64) -> Json {
        json!({"t": "num", "v": x})
    }

    /// Every value kind a store holds, written by edits and shown as written.
    #[test]
    fn every_kind_of_value_is_written_and_shown() {
        let values = json!([
            ["u", {"t": "undefined"}],
            ["n", {"t": "null"}],
            ["b", {"t": "bool", "v": true}],
            ["x", num(1.5)],
            ["nan", {"t": "num", "v": "NaN"}],
            ["inf", {"t": "num", "v": "-Infinity"}],
            ["s", text("hé")],
            ["d", {"t": "def", "kind": "npc", "id": 12}],
            ["l", {"t": "list", "items": [num(1.0), text("a")]}],
            ["set", {"t": "set", "items": [num(2.0), text("b")]}],
            ["m", {"t": "map", "items": [[num(3.0), {"t": "obj", "items": [["k", text("v")]]}]]}],
        ]);
        let edits: Vec<Json> =
            values.as_array().unwrap().iter().map(|p| json!({"at": [{"key": p[0]}], "set": p[1]})).collect();
        for kind in [Kind::Bot, Kind::World] {
            let (img, s) = done(edit(kind, &Image::default(), json!(edits)));
            let items = s.tree["items"].as_array().expect("items");
            assert_eq!(items.len(), 11);
            for (got, want) in items.iter().zip(values.as_array().unwrap()) {
                assert_eq!(got[0], want[0]);
                let mut g = got[1].clone();
                strip_ids(&mut g);
                assert_eq!(g, want[1], "{}", want[0]);
            }
            assert_eq!(s.tree["t"], "obj");
            assert_eq!(s.tree["id"], 1);
            assert!(s.kept > 0 && s.cap == MAX_MEMORY as u64);
            assert_eq!(show_image(kind, &img), Some(s.clone()), "shown again the same");
        }
    }

    /// A store's root is charged no record of its own: an empty store keeps nothing, and every other object is
    /// charged its record as before.
    #[test]
    fn an_empty_store_keeps_nothing() {
        for kind in [Kind::Bot, Kind::World] {
            assert_eq!(empty_shown(kind).kept, 0, "{kind:?}");
            let (_, null) = done(edit(kind, &Image::default(), json!([{"at": [{"key": "l"}], "set": {"t": "null"}}])));
            let (_, list) =
                done(edit(kind, &Image::default(), json!([{"at": [{"key": "l"}], "set": {"t": "list", "items": []}}])));
            assert_eq!(list.kept - null.kept, crate::api::OBJ_BYTES as u64, "{kind:?}: a list's record");
            let (img, deleted) = done(edit(
                kind,
                &Image::default(),
                json!([
                    {"at": [{"key": "l"}], "set": {"t": "list", "items": []}},
                    {"at": [{"key": "l"}], "delete": true},
                ]),
            ));
            assert_eq!(deleted.kept, 0, "{kind:?}: emptied again");
            assert_eq!(show_image(kind, &img).map(|s| s.kept), Some(0), "{kind:?}: loaded again");
        }
    }

    fn strip_ids(j: &mut Json) {
        match j {
            Json::Object(o) => {
                if o.get("t").and_then(Json::as_str) != Some("def") {
                    o.remove("id");
                }
                o.values_mut().for_each(strip_ids);
            }
            Json::Array(a) => a.iter_mut().for_each(strip_ids),
            _ => {}
        }
    }

    /// A graph whose objects hold each other: shown each once, a ref after, by its id.
    #[test]
    fn shared_and_circular_objects_are_refs() {
        let mut g = Graph::default();
        // root { a: list, b: list }; list = [list, {}]; the object held twice.
        g.objs.push(Object { tag: OBJ, items: vec![], id: 0 });
        g.objs.push(Object { tag: LIST, items: vec![], id: 0 });
        g.objs.push(Object { tag: OBJ_TABLE, items: vec![], id: 0 });
        g.objs[0].items = vec![Node::Text("a".into()), Node::Obj(1), Node::Text("b".into()), Node::Obj(2)];
        g.objs[1].items = vec![Node::Obj(1), Node::Obj(2)];
        let img = g.to_image(0);
        let s = show_image(Kind::World, &img).expect("readable");
        let a = &s.tree["items"][0][1];
        assert_eq!(a["t"], "list");
        assert_eq!(a["items"][0], json!({"t": "ref", "id": a["id"]}), "itself inside itself");
        assert_eq!(a["items"][1]["t"], "obj");
        let shared = a["items"][1]["id"].clone();
        assert_eq!(s.tree["items"][1][1], json!({"t": "ref", "id": shared}), "the object met before");
        // An edit through one place of a shared object is seen at the other.
        let (after, s2) = done(edit(Kind::World, &img, json!([{"at": [{"key": "b"}, {"key": "k"}], "set": num(7.0)}])));
        assert_eq!(s2.tree["items"][0][1]["items"][1]["items"], json!([["k", {"t": "num", "v": 7.0}]]));
        assert!(show_image(Kind::World, &after).is_some());
    }

    #[test]
    fn past_max_depth_is_deep() {
        let mut g = Graph::default();
        g.objs.push(Object { tag: OBJ, items: vec![], id: 0 });
        let mut prev = 0;
        for i in 0..(MAX_DEPTH as usize + 5) {
            g.objs.push(Object { tag: LIST, items: vec![], id: 0 });
            let n = Node::Obj(i + 1);
            if prev == 0 {
                g.objs[0].items = vec![Node::Text("l".into()), n];
            } else {
                g.objs[prev].items = vec![n];
            }
            prev = i + 1;
        }
        let s = show_image(Kind::Bot, &g.to_image(0)).expect("readable");
        let mut n = &s.tree["items"][0][1];
        let mut depth = 1;
        while n["t"] == "list" {
            n = &n["items"][0];
            depth += 1;
        }
        assert_eq!(n["t"], "deep");
        assert_eq!(depth, MAX_DEPTH as usize);
    }

    #[test]
    fn each_edit_kind() {
        let k = Kind::Bot;
        let (img, _) = done(edit(
            k,
            &Image::default(),
            json!([
                {"at": [{"key": "l"}], "set": {"t": "list", "items": [num(1.0), num(2.0), num(3.0)]}},
                {"at": [{"key": "s"}], "set": {"t": "set", "items": [text("x")]}},
                {"at": [{"key": "m"}], "set": {"t": "map", "items": [[text("a"), num(1.0)]]}},
                {"at": [{"key": "gone"}], "set": num(0.0)},
            ]),
        ));
        let (img, s) = done(edit(
            k,
            &img,
            json!([
                {"at": [{"key": "l"}, {"index": 1}], "set": num(20.0)},
                {"at": [{"key": "l"}, {"index": 3}], "set": num(4.0)},
                {"at": [{"key": "l"}, {"index": 0}], "delete": true},
                {"at": [{"key": "l"}], "add": num(5.0)},
                {"at": [{"key": "s"}], "add": text("y")},
                {"at": [{"key": "s"}], "add": text("y")},
                {"at": [{"key": "s"}, {"entry": text("x")}], "delete": true},
                {"at": [{"key": "m"}, {"entry": text("a")}], "set": num(2.0)},
                {"at": [{"key": "m"}, {"entry": num(9.0)}], "set": text("nine")},
                {"at": [{"key": "gone"}], "delete": true},
            ]),
        ));
        let mut t = s.tree.clone();
        strip_ids(&mut t);
        assert_eq!(
            t["items"],
            json!([
                ["l", {"t": "list", "items": [num(20.0), num(3.0), num(4.0), num(5.0)]}],
                ["s", {"t": "set", "items": [text("y")]}],
                ["m", {"t": "map", "items": [[text("a"), num(2.0)], [num(9.0), text("nine")]]}],
            ])
        );
        let (_, s) = done(edit(k, &img, json!([{"clear": true}])));
        assert_eq!(s.tree["items"], json!([]));
        assert_eq!(s.version, empty_shown(k).version, "cleared: the empty store's version");
    }

    #[test]
    fn edits_are_all_or_none_and_each_bad_one_refused() {
        let k = Kind::World;
        let (img, before) = done(edit(k, &Image::default(), json!([{"at": [{"key": "l"}], "set": {"t": "list"}}])));
        for (edits, why) in [
            (
                json!([{"at": [{"key": "a"}], "set": num(1.0)}, {"at": [{"key": "nope"}], "delete": true}]),
                "Nothing at \"nope\".",
            ),
            (json!([{"at": [{"key": "l"}, {"index": 5}], "set": num(1.0)}]), "No item 5: the list holds 0."),
            (json!([{"at": [{"key": "l"}, {"key": "x"}], "set": num(1.0)}]), "A list has no \"x\"."),
            (json!([{"at": [], "set": num(1.0)}]), "An edit names a place."),
            (json!([{"at": [{"key": "a"}], "set": {"t": "ref", "id": 1}}]), "A new value is made whole: no ref."),
            (
                json!([{"at": [{"key": "a"}], "set": {"t": "set", "items": [{"t": "list"}]}}]),
                "A Set's members are scalars.",
            ),
            (
                json!([{"at": [{"key": "a"}], "set": {"t": "obj", "items": [["k", num(1.0)], ["k", num(2.0)]]}}]),
                "Field \"k\" twice.",
            ),
            (json!([{"at": [{"key": "a"}], "set": {"t": "def", "kind": "cake", "id": 1}}]), "No def kind cake."),
            (json!([{"at": [{"key": "a"}], "frob": true}]), "An edit sets, deletes, adds or clears."),
            (json!([{"set": num(1.0)}]), "An edit names its place, at."),
            (json!({"clear": true}), "Edits are a list."),
        ] {
            let got = refused(edit(k, &img, edits.clone()));
            assert!(got.starts_with(why) || got == why, "{edits}: {got}");
        }
        let after = show_image(k, &img).expect("readable");
        assert_eq!(after, before, "nothing changed");
    }

    #[test]
    fn the_limits_are_a_scripts() {
        // Texts of 20,000 added one change at a time, until the store's own count passes its cap.
        let big = text(&"x".repeat(20_000));
        let mut img = Image::default();
        let why = loop {
            let k = format!("k{}", show_image(Kind::Bot, &img).unwrap().tree["items"].as_array().unwrap().len());
            match edit(Kind::Bot, &img, json!([{"at": [{"key": k}], "set": big}])).unwrap() {
                Edited::Done(after, s) => {
                    assert!(s.kept <= s.cap);
                    img = after;
                }
                Edited::Refused(why, s) => {
                    assert_eq!(show_image(Kind::Bot, &img), Some(s), "the store as it was");
                    break why;
                }
            }
        };
        assert!(why.starts_with("bot.memory would take "), "{why}");
        assert!(why.ends_with(" of its 65,536."), "{why}");
        // A change's bytes bound its texts first; the language's bound holds all the same.
        assert_eq!(text_fits(&"y".repeat(70_000)), Err("A text is at most 65,536 long.".to_owned()));
        assert_eq!(text_fits(&"é".repeat(MAX_TEXT)), Ok(()), "counted in UTF-16 units");
        let why = refused(edit(
            Kind::World,
            &Image::default(),
            json!([{"at": [{"key": "a"}], "set": text(&"z".repeat(EDITS_BYTES))}]),
        ));
        assert_eq!(why, "A change is at most 60,000 bytes.");
        let many: Vec<Json> =
            (0..=EDITS_MOST).map(|i| json!({"at": [{"key": format!("k{i}")}], "set": num(1.0)})).collect();
        assert_eq!(refused(edit(Kind::World, &Image::default(), json!(many))), "A change makes at most 256 edits.");
        let mut nested = json!({"t": "list"});
        for _ in 0..MAX_DEPTH {
            nested = json!({"t": "list", "items": [nested]});
        }
        let why = refused(edit(Kind::World, &Image::default(), json!([{"at": [{"key": "a"}], "set": nested}])));
        assert_eq!(why, "Values nest too deep.");
        // The user's: each value, and all of them.
        let why = refused(edit_kv(
            &Kv::default(),
            json!([{"at": [{"key": "a"}], "set": text(&"v".repeat(17_000))}]).to_string().as_bytes(),
        ));
        assert!(why.starts_with("A value of bot.userMemory takes at most 16,384: \"a\" would take "), "{why}");
        let mut kv = Kv::default();
        let why = loop {
            let e = json!([{"at": [{"key": format!("k{}", kv.len())}], "set": text(&"v".repeat(15_000))}]);
            match edit_kv(&kv, e.to_string().as_bytes()).unwrap() {
                Edited::Done(after, _) => kv = after,
                Edited::Refused(why, _) => break why,
            }
        };
        assert_eq!(kv.len(), 4);
        assert!(why.starts_with("bot.userMemory would take ") && why.ends_with(" of its 65,536."), "{why}");
    }

    /// The version is of the content: the same after a store's bytes are read back, or loaded into a store and
    /// recorded again, wherever the objects were numbered.
    #[test]
    fn the_version_holds_across_a_reload() {
        let (img, s) = done(edit(
            Kind::World,
            &Image::default(),
            json!([{"at": [{"key": "q"}], "set": {"t": "list", "items": [{"t": "obj", "items": [["x", num(1.0)]]}, text("t")]}}]),
        ));
        let back = Image::from_bytes(&img.to_bytes()).expect("its bytes");
        assert_eq!(show_image(Kind::World, &back).unwrap().version, s.version);
        let mut m: MemStore<()> = MemStore::new();
        m.set_world(back);
        let live = m.live(None).expect("open");
        assert_eq!(version(&live.to_bytes()), s.version, "a live store's record");
        // Numbered otherwise: a log over a base, as a row holds one.
        let row = image_of_row(&img.to_bytes(), &[]).expect("a row");
        assert_eq!(show_image(Kind::World, &row).unwrap().version, s.version);
        assert!(image_of_row(&[0xff, 0xff], &[]).is_none(), "bytes that are not a store");
    }

    #[test]
    fn the_users_memory_is_shown_and_edited_by_key() {
        let (v0, kv) = user_of_row(&[]).expect("none is empty");
        assert_eq!(v0, 0);
        let s = show_kv(&kv).unwrap();
        assert_eq!(s.tree, json!({"t": "obj", "items": [], "sizes": []}));
        let (kv, s) = done(edit_kv(
            &kv,
            json!([
                {"at": [{"key": "n"}], "set": num(3.0)},
                {"at": [{"key": "l"}], "set": {"t": "list", "items": [{"t": "obj"}, num(1.0)]}},
                {"at": [{"key": "l"}], "add": text("end")},
                {"at": [{"key": "l"}, {"index": 0}, {"key": "f"}], "set": {"t": "bool", "v": false}},
            ])
            .to_string()
            .as_bytes(),
        ));
        let mut t = s.tree.clone();
        strip_ids(&mut t);
        assert_eq!(
            t,
            json!({"t": "obj", "sizes": [9, s.tree["sizes"][1]], "items": [
                ["n", num(3.0)],
                ["l", {"t": "list", "items": [{"t": "obj", "items": [["f", {"t": "bool", "v": false}]]}, num(1.0), text("end")]}],
            ]})
        );
        let (v, back) = user_of_row(&user_row(5, &kv)).expect("its bytes");
        assert_eq!(v, 5);
        assert_eq!(show_kv(&back).unwrap(), s, "read back the same");
        for (k, v) in back.iter() {
            assert!(mem::show(v).is_some(), "{k}: a value the runtime reads");
        }
        let (kv, s) = done(edit_kv(&kv, br#"[{"at":[{"key":"n"}],"delete":true}]"#));
        assert_eq!(s.tree["items"].as_array().unwrap().len(), 1);
        assert_eq!(refused(edit_kv(&kv, br#"[{"at":[{"key":"n"}],"delete":true}]"#)), "No key \"n\".");
        let (kv, _) = done(edit_kv(&kv, br#"[{"clear":true}]"#));
        assert!(kv.is_empty());
    }

    #[test]
    fn numbers_take_commas() {
        assert_eq!(commas(0), "0");
        assert_eq!(commas(999), "999");
        assert_eq!(commas(1_063), "1,063");
        assert_eq!(commas(65_536), "65,536");
        assert_eq!(commas(1_234_567), "1,234,567");
    }
}
