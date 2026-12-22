//! What a run does with `bot.userMemory` (mem.rs `Kv`): the user's, on every world, each value copied in and out, and
//! each change a request, answered once the world tick is over. `bot.memory`, `bot.worldMemory` and
//! `bot.botMemory(name)` are stores of live objects (store.rs).

use super::*;
use crate::api::{
    COPY_OBJECT, COPY_SHIFT, MAX_REQUESTS, MAX_SHARED_VALUE, READ_OBJECT, READ_TEXT, READ_VALUE, REQUEST, STEP,
};
use crate::mem::{self, Answer, Copied, Op, ReqCell, Unwritten};

/// `bot.memory`.
pub(crate) const MEM_BOT: u8 = 0;
/// `bot.worldMemory`.
pub(crate) const MEM_WORLD: u8 = 2;
/// `bot.userMemory`.
pub(crate) const MEM_USER: u8 = 3;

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

impl<H: Host, const T: bool> Run<'_, H, T> {
    /// `name` of `bot.userMemory`, its arguments on the value stack from `base`.
    // Out of the way of the other members' calls (`member_of`), which run far more often.
    #[inline(never)]
    pub(super) fn memory_member(&mut self, e: u32, name: Name, base: usize, has: bool) -> R<Value<H::Packet>> {
        let lacks = |r: &mut Self| Err(r.fault(r.xspan(e), format!("bot.userMemory has no {}.", name.as_str())));
        let arg = |r: &Self, k: usize| if has { r.m.vals.get(base + k).cloned() } else { None }.unwrap_or(Value::Undef);
        self.host.read_shared();
        if name == Name::Size && !has {
            self.charge(STEP, |r| r.xspan(e))?;
            return Ok(Value::Num(self.table.user.borrow().len() as f64));
        }
        if !has {
            return lacks(self);
        }
        if name == Name::Clear {
            return self.request(e, Op::Clear, &Value::Undef, &[]);
        }
        if name == Name::Keys {
            if self.m.vals.len() != base {
                return Err(self.fault(self.xspan(e), "bot.userMemory.keys takes no arguments.".into()));
            }
            let user = self.table.user.borrow().clone();
            let keys = user.keys().map(|k| Value::Kept(k.0.clone())).collect();
            return self.texts_made(e, keys);
        }
        let key = arg(self, 0);
        let Some(text) = str_of(self.p, &self.m.heap, &key) else {
            return Err(self.fault(self.xspan(e), "bot.userMemory's keys are texts.".into()));
        };
        let key_cost = 2 * text_cost(text);
        match name {
            Name::Has | Name::Get => {
                self.charge(FIND + key_cost, |r| r.xspan(e))?;
                let h = coll::hash(self.p, &self.m.heap, &key);
                let text = str_of(self.p, &self.m.heap, &key).expect("text");
                let got = self.table.user.borrow().get_hashed(text, h).cloned();
                match (name, got) {
                    (Name::Has, got) => Ok(Value::Bool(got.is_some())),
                    (_, None) => Ok(Value::Undef),
                    (_, Some(b)) => self.copy_out(e, &b),
                }
            }
            Name::Put => self.encoded_op(e, Op::Set, &key, &[arg(self, 1)]),
            Name::Delete => self.request(e, Op::Delete, &key, &[]),
            Name::GetAndSet | Name::SetIfAbsent => {
                let op = if name == Name::GetAndSet { Op::GetAndSet } else { Op::SetIfAbsent };
                self.encoded_op(e, op, &key, &[arg(self, 1)])
            }
            Name::CompareAndSet => self.encoded_op(e, Op::CompareAndSet, &key, &[arg(self, 1), arg(self, 2)]),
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
                self.request(e, op, &key, &[&mem::num_bytes(n)])
            }
            _ => lacks(self),
        }
    }

    /// `bot.botMemory(name)`: the memory of the user's running bot `name` on this world, as live as its own; undefined
    /// for none.
    pub(super) fn bot_memory_of(&mut self, e: u32, name: &Value<H::Packet>) -> R<Value<H::Packet>> {
        let Some(name) = str_of(self.p, &self.m.heap, name).map(str::to_owned) else {
            return Err(self.fault(self.xspan(e), "bot.botMemory takes a bot's name.".into()));
        };
        self.charge(FIND + text_cost(&name), |r| r.xspan(e))?;
        self.host.read_shared();
        Ok(match self.table.named(&name) {
            Some(s) => Value::Obj(s.root()),
            None => Value::Undef,
        })
    }

    /// A list of texts made, a unit each and its text.
    pub(super) fn texts_made(&mut self, e: u32, texts: Vec<Value<H::Packet>>) -> R<Value<H::Packet>> {
        let (p, heap) = (self.p, &self.m.heap);
        let cost: u64 =
            texts.iter().map(|k| STEP as u64 + text_cost(str_of(p, heap, k).expect("text")) as u64).sum::<u64>()
                + STEP as u64;
        self.charge(cost.min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
        let at = self.m.vals.len();
        let n = texts.len();
        for k in texts {
            let units = utf16_len(str_of(self.p, &self.m.heap, &k).expect("text"));
            self.made_text(self.xspan(e), units)?;
            self.m.vals.push(k);
        }
        self.list_made(e, at, n, 0)
    }

    /// A value as `bot.userMemory` holds it, in `out`: saved whole, `MAX_SHARED_VALUE` at most, for its bytes.
    fn copy_in(&mut self, e: u32, v: &Value<H::Packet>, out: &mut Vec<u8>) -> R<()> {
        match mem::encode(out, self.p, &self.m.heap, v, MAX_SHARED_VALUE as usize) {
            Ok(copied) => self.charge(copy_in_cost(copied), |r| r.xspan(e)),
            Err(Unwritten::Refused(why)) => Err(self.fault(self.xspan(e), why.into())),
            Err(Unwritten::TooBig) => Err(self.fault(
                self.xspan(e),
                format!("A value of more than {} KB for bot.userMemory.", MAX_SHARED_VALUE >> 10),
            )),
        }
    }

    /// A value of `bot.userMemory`, copied out for its bytes: its objects the tick's.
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

    /// `op` of `bot.userMemory` with `vals` copied in, in order, as its arguments: a request.
    fn encoded_op(&mut self, e: u32, op: Op, key: &Value<H::Packet>, vals: &[Value<H::Packet>]) -> R<Value<H::Packet>> {
        let mut enc = std::mem::take(&mut self.m.enc);
        for (v, out) in vals.iter().zip(enc.iter_mut()) {
            if let Err(x) = self.copy_in(e, v, out) {
                self.m.enc = enc;
                return Err(x);
            }
        }
        let args: [&[u8]; 2] = [&enc[0], &enc[1]];
        let r = self.request(e, op, key, &args[..vals.len()]);
        self.m.enc = enc;
        r
    }

    /// A request of `bot.userMemory`, sent at the tick's end where it is not undone.
    fn request(&mut self, e: u32, op: Op, key: &Value<H::Packet>, args: &[&[u8]]) -> R<Value<H::Packet>> {
        if self.m.requests.len() >= MAX_REQUESTS as usize {
            return Err(
                self.fault(self.xspan(e), format!("More than {MAX_REQUESTS} requests of bot.userMemory in one tick."))
            );
        }
        let key = str_of(self.p, &self.m.heap, key).unwrap_or("").to_owned();
        self.charge(REQUEST + 2 * text_cost(&key), |r| r.xspan(e))?;
        let cell = Rc::new(ReqCell::new(op));
        let args = args.iter().map(|a| Rc::from(*a)).collect();
        self.m.requests.push(UserRequest { op, key, args, cell: cell.clone() });
        self.wrote = true;
        self.changed_obj = true;
        Ok(Value::Req(cell))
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
}

impl<P> Machine<P> {
    /// The requests of `bot.userMemory` the last tick made, to send, in the order made: none once it is undone
    /// (`Machine::undo`).
    pub fn take_requests(&mut self) -> Vec<mem::UserRequest> {
        std::mem::take(&mut self.requests)
    }
}
