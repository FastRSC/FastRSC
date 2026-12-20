//! What a run does with memory (mem.rs): `bot.memory`, a Map of the bot's own kept apart from its variables, and the
//! user's `memory.world`, `memory.user` and other bots' memory (`memory.of`), each value copied in and out.

use super::*;
use crate::api::{
    COPY_OBJECT, COPY_SHIFT, MAX_MEMORY, MAX_REQUESTS, MAX_SHARED, MAX_SHARED_VALUE, READ_OBJECT, READ_TEXT,
    READ_VALUE, REQUEST, STEP,
};
use crate::mem::{self, Answer, Copied, Kv, Op, ReqCell, Unwritten};

/// `bot.memory`.
pub(crate) const MEM_BOT: u8 = 0;
/// `memory`.
pub(crate) const MEM_ROOT: u8 = 1;
pub(crate) const MEM_WORLD: u8 = 2;
pub(crate) const MEM_USER: u8 = 3;
/// Another bot's, `memory.of(name)`: `Machine::peers`' `id` in run `run`.
pub(crate) const MEM_PEER: u8 = 4;

/// What a value copied into shared memory costs.
fn copy_in_cost(c: Copied) -> u32 {
    let bytes = (c.bytes >> COPY_SHIFT).min(u32::MAX as usize) as u32;
    STEP.saturating_mul(1u32.saturating_add(c.values).saturating_add(bytes))
        .saturating_add(c.objects.saturating_mul(COPY_OBJECT))
}

/// What a value copied out of memory costs, made anew.
fn copy_out_cost(c: Copied) -> u32 {
    let bytes = (c.bytes >> COPY_SHIFT).min(u32::MAX as usize) as u32;
    STEP.saturating_add(c.values.saturating_mul(READ_VALUE))
        .saturating_add(c.texts.saturating_mul(READ_TEXT))
        .saturating_add(c.objects.saturating_mul(READ_OBJECT))
        .saturating_add(bytes.saturating_mul(STEP))
}

/// Memory's name in a fault.
fn label(kind: u8) -> &'static str {
    match kind {
        MEM_BOT => "bot.memory",
        MEM_ROOT => "memory",
        MEM_WORLD => "memory.world",
        MEM_USER => "memory.user",
        _ => "memory.of(…)",
    }
}

impl<H: Host, const T: bool> Run<'_, H, T> {
    /// `name` of memory of `kind` (`Value::Mem`), its arguments on the value stack from `base`.
    // Out of the way of the other members' calls (`member_of`), which run far more often.
    #[inline(never)]
    pub(super) fn memory_member(
        &mut self,
        e: u32,
        (kind, run, id): (u8, u32, u32),
        name: Name,
        base: usize,
        has: bool,
    ) -> R<Value<H::Packet>> {
        let lacks = |r: &mut Self| Err(r.fault(r.xspan(e), format!("{} has no {}.", label(kind), name.as_str())));
        let arg = |r: &Self, k: usize| if has { r.m.vals.get(base + k).cloned() } else { None }.unwrap_or(Value::Undef);
        match kind {
            MEM_ROOT => match name {
                Name::World if !has => Ok(Value::Mem { kind: MEM_WORLD, run: 0, id: 0 }),
                Name::User if !has => Ok(Value::Mem { kind: MEM_USER, run: 0, id: 0 }),
                Name::Of if has => self.peer(e, &arg(self, 0)),
                _ => lacks(self),
            },
            MEM_BOT => self.bot_memory(e, name, base, has),
            MEM_PEER if run != self.run => Err(self.fault(
                self.xspan(e),
                "Another bot's memory is read in the tick it is asked for: ask memory.of(name) again.".into(),
            )),
            _ => {
                self.host.read_shared();
                if name == Name::Size && !has {
                    let n = self.with_kv(e, kind, id, |kv| Ok(kv.len()), |img| img.roots.len())?;
                    return Ok(Value::Num(n as f64));
                }
                if !has {
                    return lacks(self);
                }
                if name == Name::Clear {
                    return self.shared_op(e, kind, Op::Clear, String::new(), &[]);
                }
                if name == Name::Keys && self.m.vals.len() == base {
                    return self.shared_keys(e, kind, id, "");
                }
                let key = self.key_of(e, kind, &arg(self, 0))?;
                match name {
                    Name::Keys => self.shared_keys(e, kind, id, &key),
                    Name::Has | Name::Get => {
                        self.charge(FIND + 2 * text_cost(&key), |r| r.xspan(e))?;
                        if kind == MEM_PEER {
                            return self.peer_get(e, id, &key, name == Name::Has);
                        }
                        let b = self.with_kv(e, kind, id, |kv| Ok(kv.get(&key).cloned()), |_| None)?;
                        match (name, b) {
                            (Name::Has, b) => Ok(Value::Bool(b.is_some())),
                            (_, None) => Ok(Value::Undef),
                            (_, Some(b)) => self.copy_out(e, &b),
                        }
                    }
                    _ if kind == MEM_PEER => lacks(self),
                    Name::Put => {
                        let v = self.copy_in(e, kind, &arg(self, 1))?;
                        let r = self.shared_op(e, kind, Op::Set, key, &[v])?;
                        Ok(if kind == MEM_USER { r } else { Value::Mem { kind, run: 0, id: 0 } })
                    }
                    Name::Delete => self.shared_op(e, kind, Op::Delete, key, &[]),
                    Name::GetAndSet | Name::SetIfAbsent => {
                        let v = self.copy_in(e, kind, &arg(self, 1))?;
                        let op = if name == Name::GetAndSet { Op::GetAndSet } else { Op::SetIfAbsent };
                        self.shared_op(e, kind, op, key, &[v])
                    }
                    Name::CompareAndSet => {
                        let expected = self.copy_in(e, kind, &arg(self, 1))?;
                        let v = self.copy_in(e, kind, &arg(self, 2))?;
                        self.shared_op(e, kind, Op::CompareAndSet, key, &[expected, v])
                    }
                    Name::GetAndIncrement | Name::IncrementAndGet | Name::GetAndAdd => {
                        let n = if name == Name::GetAndAdd {
                            match arg(self, 1) {
                                Value::Num(n) => n,
                                _ => return Err(self.fault(self.xspan(e), "getAndAdd adds a number.".into())),
                            }
                        } else {
                            1.0
                        };
                        let op = if name == Name::IncrementAndGet { Op::AddAndGet } else { Op::GetAndAdd };
                        self.shared_op(e, kind, op, key, &[mem::num_bytes(n)])
                    }
                    _ => lacks(self),
                }
            }
        }
    }

    /// `memory.of(name)`: another bot's memory, or undefined.
    fn peer(&mut self, e: u32, name: &Value<H::Packet>) -> R<Value<H::Packet>> {
        let Some(name) = str_of(self.p, &self.m.heap, name).map(str::to_owned) else {
            return Err(self.fault(self.xspan(e), "memory.of takes a bot's name.".into()));
        };
        self.charge(FIND + text_cost(&name), |r| r.xspan(e))?;
        self.host.read_shared();
        let Some(img) = self.host.peer_memory(&name) else { return Ok(Value::Undef) };
        self.m.peers.push(img);
        Ok(Value::Mem { kind: MEM_PEER, run: self.run, id: self.m.peers.len() as u32 - 1 })
    }

    /// A key of memory of `kind`: a text.
    fn key_of(&mut self, e: u32, kind: u8, v: &Value<H::Packet>) -> R<String> {
        match str_of(self.p, &self.m.heap, v) {
            Some(s) => Ok(s.to_owned()),
            None => Err(self.fault(self.xspan(e), format!("{}'s keys are texts.", label(kind)))),
        }
    }

    /// The shared memory the host gave the tick, asked once.
    fn shared_of(&mut self) -> &Shared {
        if self.m.shared.is_none() {
            self.m.shared = Some(self.host.shared());
        }
        self.m.shared.as_ref().expect("asked")
    }

    /// `f` of the Kv of `kind`, or `img` of another bot's memory: a fault where the host has none.
    fn with_kv<X>(
        &mut self,
        e: u32,
        kind: u8,
        id: u32,
        f: impl FnOnce(&Kv) -> R<X>,
        img: impl FnOnce(&BotImage) -> X,
    ) -> R<X> {
        if kind == MEM_PEER {
            return Ok(img(&self.m.peers[id as usize]));
        }
        let s = self.shared_of().clone();
        match (kind, s.world, s.user) {
            (MEM_WORLD, Some(w), _) => f(&w.borrow()),
            (MEM_USER, _, Some(u)) => f(&u),
            _ => Err(self.fault(self.xspan(e), format!("There is no {} here.", label(kind)))),
        }
    }

    /// `keys(prefix)` of shared memory: its keys that start with `prefix`, in order, a unit each and its text.
    fn shared_keys(&mut self, e: u32, kind: u8, id: u32, prefix: &str) -> R<Value<H::Packet>> {
        let keys: Vec<String> = self.with_kv(
            e,
            kind,
            id,
            |kv| Ok(kv.keys_from(prefix).map(str::to_owned).collect()),
            |img| mem::keys_from(&img.roots, prefix).map(str::to_owned).collect(),
        )?;
        self.texts_made(e, keys)
    }

    /// A list of texts made, a unit each and its text.
    fn texts_made(&mut self, e: u32, texts: Vec<String>) -> R<Value<H::Packet>> {
        let cost: u64 = texts.iter().map(|k| STEP as u64 + text_cost(k) as u64).sum::<u64>() + STEP as u64;
        self.charge(cost.min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
        let at = self.m.vals.len();
        for k in &texts {
            self.made_text(self.xspan(e), utf16_len(k))?;
            self.m.vals.push(Value::Kept(Rc::new(k.clone())));
        }
        self.list_made(e, at, texts.len(), 0)
    }

    /// A value as shared memory holds it: saved whole, `MAX_SHARED_VALUE` at most, for its bytes.
    fn copy_in(&mut self, e: u32, kind: u8, v: &Value<H::Packet>) -> R<Rc<[u8]>> {
        match mem::encode(self.p, &self.m.heap, v, MAX_SHARED_VALUE as usize) {
            Ok((b, copied)) => {
                self.charge(copy_in_cost(copied), |r| r.xspan(e))?;
                Ok(b.into())
            }
            Err(Unwritten::Refused(why)) => Err(self.fault(self.xspan(e), why.into())),
            Err(Unwritten::TooBig) => Err(self.fault(
                self.xspan(e),
                format!("A value of more than {} KB for {}.", MAX_SHARED_VALUE >> 10, label(kind)),
            )),
        }
    }

    /// A value of shared memory, copied out for its bytes: its objects the tick's.
    fn copy_out(&mut self, e: u32, b: &[u8]) -> R<Value<H::Packet>> {
        let from = self.m.heap.born.len();
        let Some((v, copied)) = mem::decode(self.p, &mut self.m.heap, b) else { unreachable!("memory's own format") };
        // Charged once made: a value of `MAX_SHARED_VALUE` at most.
        self.charge(copy_out_cost(copied), |r| r.xspan(e))?;
        self.made_objects(e, from)?;
        Ok(v)
    }

    /// The objects made since `born[from]` counted as made (`MAX_MADE`).
    fn made_objects(&mut self, e: u32, from: usize) -> R<()> {
        let bytes: u64 = self.m.heap.born[from..].iter().map(|o| o.bytes.get()).sum();
        self.make(bytes, self.xspan(e))
    }

    /// `op` of shared memory `kind`: done at once in `memory.world`, undone with the tick; asked of `memory.user`, a
    /// request answered later.
    fn shared_op(&mut self, e: u32, kind: u8, op: Op, key: String, args: &[Rc<[u8]>]) -> R<Value<H::Packet>> {
        if kind == MEM_USER {
            return self.request(e, op, key, args);
        }
        let Some(world) = self.shared_of().world.clone() else {
            return Err(self.fault(self.xspan(e), "There is no memory.world here.".into()));
        };
        if op != Op::Clear {
            self.charge(ENTRY + 2 * text_cost(&key), |r| r.xspan(e))?;
        }
        let before = {
            let kv = world.borrow();
            if op == Op::Clear {
                self.charge(STEP.saturating_mul(1u32.saturating_add(kv.len() as u32)), |r| r.xspan(e))?;
                Some(Undo::WorldAll(Box::new(kv.clone())))
            } else {
                Some(Undo::World { key: key.clone(), before: kv.get(&key).cloned() })
            }
        };
        let done = mem::apply(&mut world.borrow_mut(), op, &key, args);
        let (ok, answer) = match done {
            Ok(x) => x,
            Err(mem::NotANumber) => {
                return Err(self.fault(self.xspan(e), format!("memory.world's \"{key}\" holds no number.")));
            }
        };
        if !ok {
            return Err(self.fault(self.xspan(e), format!("More than {} KB in memory.world.", MAX_SHARED >> 10)));
        }
        if let Some(u) = before {
            self.m.undo.push(u);
        }
        self.wrote = true;
        self.changed_obj = true;
        match answer {
            Answer::Bool(b) => Ok(Value::Bool(b)),
            Answer::Num(n) => Ok(Value::Num(n)),
            Answer::Bytes(None) => Ok(Value::Undef),
            Answer::Bytes(Some(b)) => self.copy_out(e, &b),
        }
    }

    /// A request of `memory.user`, sent at the tick's end where it is not undone.
    fn request(&mut self, e: u32, op: Op, key: String, args: &[Rc<[u8]>]) -> R<Value<H::Packet>> {
        if self.m.requests.len() >= MAX_REQUESTS as usize {
            return Err(
                self.fault(self.xspan(e), format!("More than {MAX_REQUESTS} requests of memory.user in one tick."))
            );
        }
        self.charge(REQUEST + 2 * text_cost(&key), |r| r.xspan(e))?;
        if self.shared_of().user.is_none() {
            return Err(self.fault(self.xspan(e), "There is no memory.user here.".into()));
        }
        let cell = Rc::new(ReqCell::new(op));
        self.m.requests.push(UserRequest { op, key, args: args.to_vec(), cell: cell.clone() });
        self.wrote = true;
        self.changed_obj = true;
        Ok(Value::Req(cell))
    }

    /// `get(key)` or `has(key)` of another bot's memory: a copy of what it holds, made from its saved objects.
    fn peer_get(&mut self, e: u32, id: u32, key: &str, has: bool) -> R<Value<H::Packet>> {
        let img = self.m.peers[id as usize].clone();
        let Some(slot) = img.roots.get(key) else {
            return Ok(if has { Value::Bool(false) } else { Value::Undef });
        };
        if has {
            return Ok(Value::Bool(true));
        }
        let from = self.m.heap.born.len();
        let mut made = HashMap::new();
        let Some(mut copied) = mem::build(self.p, &mut self.m.heap, &img.objs, mem::slot_refs(slot), &mut made) else {
            unreachable!("memory's own format")
        };
        copied.values += 1;
        copied.bytes += slot.len();
        // Charged once made: a bot's memory of `MAX_MEMORY` at most.
        self.charge(copy_out_cost(copied), |r| r.xspan(e))?;
        self.made_objects(e, from)?;
        Ok(mem::slot_value(slot, &made).expect("memory's own format"))
    }

    /// A request's fact: `done`, `ok` (whether it took, once done) and `value` (its answer, once done).
    #[inline(never)]
    pub(super) fn request_member(&mut self, e: u32, cell: &ReqCell, name: Name, has: bool) -> R<Value<H::Packet>> {
        self.host.read_shared();
        let answer = cell.answer.borrow().clone();
        match (name, answer) {
            (Name::Done, a) if !has => Ok(Value::Bool(a.is_some())),
            (Name::Ok, None) | (Name::Value, None) if !has => Ok(Value::Undef),
            (Name::Ok, Some((ok, _))) if !has => Ok(Value::Bool(ok)),
            (Name::Value, Some((_, a))) if !has => match a {
                Answer::Bool(b) => Ok(Value::Bool(b)),
                Answer::Num(n) => Ok(Value::Num(n)),
                Answer::Bytes(None) => Ok(Value::Undef),
                Answer::Bytes(Some(b)) => self.copy_out(e, &b),
            },
            _ => Err(self.fault(self.xspan(e), format!("A request has no {}.", name.as_str()))),
        }
    }

    /// `bot.memory`'s `name`: a Map's, of text keys, whose values the bot keeps apart from its variables.
    fn bot_memory(&mut self, e: u32, name: Name, base: usize, has: bool) -> R<Value<H::Packet>> {
        let root = self.mem.root.clone();
        let key = if has { self.m.vals.get(base).cloned() } else { None };
        if let Some(k) = &key
            && matches!(name, Name::Get | Name::Has | Name::Delete | Name::Put | Name::Keys)
            && str_of(self.p, &self.m.heap, k).is_none()
        {
            return Err(self.fault(self.xspan(e), "bot.memory's keys are texts.".into()));
        }
        match name {
            Name::Keys if has && key.is_some() => {
                let prefix = str_of(self.p, &self.m.heap, key.as_ref().expect("a key")).expect("text").to_owned();
                let keys: Vec<String> = {
                    let data = root.data.borrow();
                    let Data::Coll(c) = &*data else { unreachable!("a Map") };
                    self.charge(STEP.saturating_mul(1u32.saturating_add(c.places() as u32)), |r| r.xspan(e))?;
                    let heap = &self.m.heap;
                    c.keys
                        .iter()
                        .zip(&c.dead)
                        .filter(|(_, d)| !**d)
                        .filter_map(|(k, _)| str_of(self.p, heap, k))
                        .filter(|k| k.starts_with(&prefix))
                        .map(str::to_owned)
                        .collect()
                };
                self.texts_made(e, keys)
            }
            Name::Put | Name::Delete if has => {
                let text = str_of(self.p, &self.m.heap, key.as_ref().expect("a key")).expect("text").to_owned();
                let v = self.coll_member(e, &root, name, base, has)?;
                self.mem.keys.push(text);
                Ok(if name == Name::Put { Value::Mem { kind: MEM_BOT, run: 0, id: 0 } } else { v })
            }
            Name::Clear if has => {
                let keys: Vec<String> = {
                    let data = root.data.borrow();
                    let Data::Coll(c) = &*data else { unreachable!("a Map") };
                    let heap = &self.m.heap;
                    c.keys
                        .iter()
                        .zip(&c.dead)
                        .filter(|(_, d)| !**d)
                        .filter_map(|(k, _)| str_of(self.p, heap, k).map(str::to_owned))
                        .collect()
                };
                let v = self.coll_member(e, &root, name, base, has)?;
                self.mem.keys.extend(keys);
                Ok(v)
            }
            _ => self.coll_member(e, &root, name, base, has),
        }
    }
}

impl<P: Clone> Bot<P> {
    /// What changed of `bot.memory` since this was last asked, to save (`BotImage::apply`): for the host to keep once
    /// the tick that changed it is not undone (`Machine::undo`). The bot's program `p`.
    /// Nothing while it holds more than `MAX_MEMORY`: what was saved stays until it holds less again.
    pub fn take_save(&mut self, p: &Program) -> BotSave {
        if self.mem.kept > MAX_MEMORY as u64 {
            return BotSave::default();
        }
        let heap: Heap<P> = Heap::default();
        let mem = &mut self.mem;
        let mut save = BotSave::default();
        let mut todo: Vec<Rc<Obj<P>>> = std::mem::take(&mut mem.dirty);
        todo.retain(|o| o.in_memory() && !Rc::ptr_eq(o, &mem.root));
        let mut next = mem.next_pid;
        // Ids first, in the order changed, so that each is saved once: an object found through another is one with
        // none yet, given one as it is found.
        for o in &todo {
            if o.pid.get() == 0 {
                o.pid.set(next);
                next += 1;
            }
        }
        todo.sort_unstable_by_key(|o| std::cmp::Reverse(o.pid.get()));
        todo.dedup_by_key(|o| o.pid.get());
        let mut pid = |o: &Rc<Obj<P>>, todo: &mut Vec<Rc<Obj<P>>>| {
            if o.pid.get() == 0 {
                o.pid.set(next);
                next += 1;
                todo.push(o.clone());
            }
            o.pid.get()
        };
        let mut keys = std::mem::take(&mut mem.keys);
        keys.sort();
        keys.dedup();
        {
            let data = mem.root.data.borrow();
            let Data::Coll(c) = &*data else { unreachable!("a Map") };
            for k in keys {
                let key = Value::Kept(Rc::new(k.clone()));
                let slot = c.find(p, &heap, &key, coll::hash(p, &heap, &key)).map(|i| {
                    let mut out = Vec::new();
                    mem::put_slot(&mut out, p, &heap, &c.vals[i], &mut |x| pid(x, &mut todo));
                    out.into()
                });
                save.roots.push((k, slot));
            }
        }
        while let Some(o) = todo.pop() {
            let id = o.pid.get();
            let mut more = Vec::new();
            let rec = mem::record(p, &heap, &o, &mut |x| pid(x, &mut more));
            todo.append(&mut more);
            save.objs.push((id, Some(rec.into())));
        }
        mem.next_pid = next;
        let mut gone = std::mem::take(&mut mem.gone);
        gone.sort_unstable();
        gone.dedup();
        save.objs.extend(gone.into_iter().map(|id| (id, None)));
        save
    }

    /// What `bot.memory` takes, as `MAX_MEMORY` counts it.
    pub fn memory_kept(&self) -> u32 {
        self.mem.kept.min(u32::MAX as u64) as u32
    }
}

impl<P: Clone> Machine<P> {
    /// `bot.memory` as `image` saved it, in place of what `bot` holds there, of program `p`: for a bot between ticks.
    /// Err for an image that is not the format, `bot`'s memory then empty.
    pub fn load_memory(&mut self, p: &Program, bot: &mut Bot<P>, image: &BotImage) -> Result<(), Error> {
        self.clear();
        self.heap.serial = bot.serial;
        let r = self.load_in(p, bot, image);
        for o in self.heap.born.drain(..) {
            o.fresh.set(false);
        }
        bot.serial = self.heap.serial;
        r
    }

    /// `load_memory` in the run under way: its objects new in it.
    pub(super) fn load_in(&mut self, p: &Program, bot: &mut Bot<P>, image: &BotImage) -> Result<(), Error> {
        let mut made = HashMap::new();
        let all: Vec<u32> = image.objs.keys().copied().collect();
        let mut mem = BotMem::new();
        let read = mem::build(p, &mut self.heap, &image.objs, all, &mut made).is_some() && {
            let mut data = mem.root.data.borrow_mut();
            let Data::Coll(c) = &mut *data else { unreachable!("a Map") };
            image.roots.iter().all(|(k, slot)| {
                let Some(v) = mem::slot_value(slot, &made) else { return false };
                if c.grows() {
                    c.rebuild(p, &self.heap, true);
                }
                let key = Value::Kept(Rc::new(k.clone()));
                let h = coll::hash(p, &self.heap, &key);
                let _ = c.put(p, &self.heap, key, v, h);
                true
            })
        };
        if !read {
            mem = BotMem::new();
            made.clear();
        }
        mem::count(p, &self.heap, &mem.root);
        mem.next_pid = image.objs.keys().next_back().map_or(1, |m| m + 1);
        empty(&std::mem::replace(&mut bot.mem, mem).root);
        let mut objs = std::mem::take(&mut bot.objs);
        objs.extend(made.into_values());
        let (kept, unreached) = recount(&bot.globals, &bot.sizes, &mut bot.mem, &mut objs, None);
        for o in unreached {
            empty(&o);
        }
        bot.objs = objs;
        bot.kept = kept;
        bot.mem.dirty.clear();
        bot.mem.gone.clear();
        bot.mem.keys.clear();
        if read {
            Ok(())
        } else {
            Err(Error {
                site: Site { at: 0, end: 0, file: 0 },
                message: "bot.memory as saved could not be read.".into(),
            })
        }
    }

    /// The requests of `memory.user` the last tick made, to send, in the order made: none once it is undone
    /// (`Machine::undo`).
    pub fn take_requests(&mut self) -> Vec<mem::UserRequest> {
        std::mem::take(&mut self.requests)
    }
}
