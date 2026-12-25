//! What a run does with a script's objects (`{a: 1}`): a Map of text keys (coll.rs) with JavaScript's rules for keys
//! and their order, and without its methods. A field named in the code is found by the object's shape (shape.rs) for
//! what a list's item costs; one found by a computed key costs as a Map's.

use super::*;
use crate::api::{FIELD, FIELD_ADD, FIELD_SET, KEY_ORDER};
use crate::program::Prop;
use crate::shape::{MAX_SHAPED, index_of};

/// The names every JavaScript object has from its prototype: a field of one reads or writes otherwise in JavaScript.
const OWN_NAMES: &[&str] = &[
    "__proto__",
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// Whether `name` is one of `OWN_NAMES`.
#[inline]
pub(crate) fn own_name(name: &str) -> bool {
    name.len() >= 7 && OWN_NAMES.contains(&name)
}

impl<H: Host, const T: bool> Run<'_, H, T> {
    /// `{…}`: its properties in order, each added as an assignment adds it.
    pub(super) fn object_literal(&mut self, e: u32, start: u32, len: u32) -> R<Value<H::Packet>> {
        self.charge(LIST, |r| r.xspan(e))?;
        let bytes = CollData::<H::Packet>::new_obj().bytes();
        self.make(bytes, self.xspan(e))?;
        let room = (len as usize).min(MAX_SHAPED);
        let o = Obj::new(
            self.m.heap.next_serial(),
            Data::Coll(CollData::new_obj_for(room)),
            crate::api::OBJ_BYTES as u64 + bytes,
        );
        self.m.heap.born.push(o.clone());
        for k in start..start + len {
            match self.p.props[k as usize] {
                Prop::Named { key, v } => {
                    let v = self.expr(v)?;
                    self.field_put(e, &o, Value::Lit(key), self.p.str_hash(key), v, true)?;
                }
                Prop::Computed { k, v } => {
                    let kv = self.expr(k)?;
                    let (key, h) = self.object_key(k, kv)?;
                    let v = self.expr(v)?;
                    self.field_put(e, &o, key, h, v, false)?;
                }
                Prop::Spread(x) => {
                    let from = self.expr(x)?;
                    self.assign_from(x, &o, &from)?;
                }
            }
        }
        Ok(Value::Obj(o))
    }

    /// A computed key as an object's: a text, or a number as its text, written as a template writes it. Its hash
    /// beside it.
    pub(super) fn object_key(&mut self, e: u32, kv: Value<H::Packet>) -> R<(Value<H::Packet>, u64)> {
        let key = match kv {
            Value::Num(n) => {
                self.charge(if fraction(n) { FRACTION } else { DIGITS }, |r| r.xspan(e))?;
                let m = &mut *self.m;
                let off = m.heap.text.len();
                js_num(&mut m.heap.text, n);
                let units = m.heap.text.len() - off;
                self.make(units as u64 * 2, self.xspan(e))?;
                self.m.heap.text_from(off)
            }
            Value::Lit(_) | Value::Sym { .. } | Value::Text { .. } | Value::Kept(_) => kv,
            _ => return Err(self.fault(self.xspan(e), "An object's key is a text or a number.".into())),
        };
        let s = str_of(self.p, &self.m.heap, &key).expect("text");
        if own_name(s) {
            let message = format!("`{s}` is every JavaScript object's own: name the field otherwise.");
            return Err(self.fault(self.xspan(e), message));
        }
        let h = coll::hash(self.p, &self.m.heap, &key);
        Ok((key, h))
    }

    /// Field `key`, of hash `h`, of object `o`: undefined where it has none. One `named` in the code is found by the
    /// object's shape for `FIELD`; else for `FIND`. Its name's text besides.
    pub(super) fn field_get(
        &mut self,
        e: u32,
        o: &Rc<Obj<H::Packet>>,
        key: &Value<H::Packet>,
        h: u64,
        named: bool,
    ) -> R<Value<H::Packet>> {
        let heap = &self.m.heap;
        let data = o.data.borrow();
        let Data::Coll(c) = &*data else { unreachable!("an object") };
        let cost = if named && c.shape.is_some() { FIELD } else { FIND } + key_cost(self.p, heap, key);
        let v = c.find(self.p, heap, key, h).map_or(Value::Undef, |i| c.vals[i].clone());
        drop(data);
        self.charge(cost, |r| r.xspan(e))?;
        Ok(v)
    }

    /// `o.key = v` or `o[key] = v`: a field there already is set in its place; a new one is added last, by the
    /// object's shape where it is `named` in the code and the shape has room, else to its index (`unshape`).
    pub(super) fn field_put(
        &mut self,
        e: u32,
        o: &Rc<Obj<H::Packet>>,
        key: Value<H::Packet>,
        h: u64,
        v: Value<H::Packet>,
        named: bool,
    ) -> R<()> {
        let (found, shape) = {
            let data = o.data.borrow();
            let Data::Coll(c) = &*data else { unreachable!("an object") };
            (c.find(self.p, &self.m.heap, &key, h), c.shape.clone())
        };
        let Some(shape) = shape else {
            return self.coll_put(e, o, key, v).map(|_| ());
        };
        if let Some(i) = found {
            let cost = if named { FIELD_SET } else { FIND } + key_cost(self.p, &self.m.heap, &key);
            self.charge(cost, |r| r.xspan(e))?;
            return self.set_val(e, o, i, v);
        }
        let next = if named { shape.with(str_of(self.p, &self.m.heap, &key).expect("text"), h) } else { None };
        let Some(next) = next else {
            self.unshape(e, o)?;
            return self.coll_put(e, o, key, v).map(|_| ());
        };
        self.charge(FIELD_ADD + key_cost(self.p, &self.m.heap, &key), |r| r.xspan(e))?;
        self.change(e, o)?;
        self.save_bytes(e, o, self.slot_bytes(&key) + self.slot_bytes(&v))?;
        let key = self.taken(e, o, key)?;
        let v = self.taken(e, o, v)?;
        let add = 2 * ITEM_BYTES as i64 + self.extra(&key) + self.extra(&v);
        let k = (o.home.get() != NOWHERE).then(|| key.clone());
        if let Data::Coll(c) = &mut *o.data.borrow_mut() {
            c.push_field(key, v, next);
        }
        self.journal(o, || Undo::Unfield { o: o.clone(), was: shape });
        if let Some(k) = k {
            self.entry_saved(e, o, &k, false)?;
        }
        self.make(2 * ITEM_BYTES as u64, self.xspan(e))?;
        self.grew(e, o, add)
    }

    /// Object `o`'s shape given up for an index, as a Map's: each field's key hashed again, as `coll_put` charges
    /// making a Map's index again.
    fn unshape(&mut self, e: u32, o: &Rc<Obj<H::Packet>>) -> R<()> {
        let cost = {
            let data = o.data.borrow();
            let Data::Coll(c) = &*data else { unreachable!("an object") };
            let heap = &self.m.heap;
            let keys: u64 = c.keys.iter().map(|k| key_cost(self.p, heap, k) as u64).sum();
            REHASH as u64 * coll::slots_for(c.live + 1 + c.live / 2) as u64 + keys
        };
        self.charge(cost.min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
        self.change(e, o)?;
        let frame = coll_frame(o);
        let was = match &mut *o.data.borrow_mut() {
            Data::Coll(c) => c.unshape(self.p, &self.m.heap),
            Data::List(_) => unreachable!("an object"),
        };
        self.journal(o, || Undo::Reshape { o: o.clone(), was });
        let delta = coll_frame(o) as i64 - frame as i64;
        self.make(delta.max(0) as u64, self.xspan(e))?;
        self.grew(e, o, delta)
    }

    /// `delete o.key` or `delete o[key]`: true, as JavaScript's, whether it had the field or not.
    pub(super) fn field_delete(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, key: Value<H::Packet>, h: u64) -> R<()> {
        let (found, shaped) = {
            let data = o.data.borrow();
            let Data::Coll(c) = &*data else { unreachable!("an object") };
            (c.find(self.p, &self.m.heap, &key, h).is_some(), c.shape.is_some())
        };
        if shaped {
            self.charge(FIND + key_cost(self.p, &self.m.heap, &key), |r| r.xspan(e))?;
            if !found {
                return Ok(());
            }
            self.unshape(e, o)?;
        }
        self.coll_delete(e, o, key).map(|_| ())
    }

    /// Its field `i` given value `v`.
    pub(super) fn set_val(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, i: usize, v: Value<H::Packet>) -> R<()> {
        self.change(e, o)?;
        if o.home.get() != NOWHERE {
            let key = match &*o.data.borrow() {
                Data::Coll(c) => self.slot_bytes(&c.keys[i]),
                Data::List(_) => unreachable!("an object"),
            };
            self.save_bytes(e, o, key + self.slot_bytes(&v))?;
        }
        let v = self.taken(e, o, v)?;
        let add = self.extra(&v);
        let stored = o.home.get() != NOWHERE;
        let (before, k) = match &mut *o.data.borrow_mut() {
            Data::Coll(c) => (std::mem::replace(&mut c.vals[i], v), stored.then(|| c.keys[i].clone())),
            Data::List(_) => unreachable!("a Map"),
        };
        let delta = add - self.extra(&before);
        self.dropped(o, &before);
        self.journal(o, || Undo::Val { o: o.clone(), i: i as u32, before });
        if let Some(k) = k {
            self.entry_saved(e, o, &k, false)?;
        }
        self.grew(e, o, delta)
    }

    /// `key in o`.
    pub(super) fn field_in(&mut self, e: u32, kv: Value<H::Packet>, ov: &Value<H::Packet>) -> R<bool> {
        let o = match ov {
            Value::Obj(o) if o.is_object() => o.clone(),
            _ => return Err(self.fault(self.xspan(e), "`in` looks for a field of an object.".into())),
        };
        let (key, h) = self.object_key(e, kv)?;
        self.charge(FIND + key_cost(self.p, &self.m.heap, &key), |r| r.xspan(e))?;
        let data = o.data.borrow();
        let Data::Coll(c) = &*data else { unreachable!("an object") };
        Ok(c.find(self.p, &self.m.heap, &key, h).is_some())
    }

    /// The places of object `o`'s fields in JavaScript's order: those named by an array index first, by number, then
    /// the rest in the order they were added. Charged their sort where there are such.
    fn field_order(&mut self, e: u32, o: &Obj<H::Packet>) -> R<Vec<usize>> {
        let unshaped = match &*o.data.borrow() {
            Data::Coll(c) if c.shape.is_none() => c.places() as u64,
            _ => 0,
        };
        self.charge((unshaped * KEY_ORDER as u64).min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
        let (mut order, ints) = {
            let data = o.data.borrow();
            let Data::Coll(c) = &*data else { unreachable!("an object") };
            let heap = &self.m.heap;
            let order: Vec<usize> = (0..c.places()).filter(|&i| !c.dead[i]).collect();
            let index = |i: usize| str_of(self.p, heap, &c.keys[i]).and_then(index_of);
            let ints = match &c.shape {
                Some(s) => s.ints,
                None => order.iter().any(|&i| index(i).is_some()),
            };
            if !ints {
                return Ok(order);
            }
            let keyed: Vec<(u64, usize)> = order.iter().map(|&i| (index(i).map_or(u64::MAX, u64::from), i)).collect();
            (keyed, true)
        };
        let n = order.len() as u64;
        if ints && n > 1 {
            let cost = STEP as u64 * n * (64 - (n - 1).leading_zeros()) as u64;
            self.charge(cost.min(u32::MAX as u64) as u32, |r| r.xspan(e))?;
            order.sort_by_key(|&(k, i)| (k, i));
        }
        Ok(order.into_iter().map(|(_, i)| i).collect())
    }

    /// `Object.keys(o)`, `Object.values(o)`, `Object.entries(o)` or `Object.assign(o, …from)`.
    pub(super) fn object_fn(&mut self, e: u32, f: MathFn, args: u32, n: u32) -> R<Value<H::Packet>> {
        let ov = self.expr(args)?;
        let o = match &ov {
            Value::Obj(o) if o.is_object() => o.clone(),
            _ => {
                return Err(self.fault(self.xspan(args), format!("{} takes an object.", f.as_str())));
            }
        };
        if f == MathFn::ObjectAssign {
            for a in args + 1..args + n {
                let from = self.expr(a)?;
                self.assign_from(a, &o, &from)?;
            }
            return Ok(ov);
        }
        let order = self.field_order(e, &o)?;
        self.charge(order.len() as u32 * STEP, |r| r.xspan(e))?;
        let base = self.m.vals.len();
        let mut depth = 0;
        for i in order {
            let (k, v) = {
                let data = o.data.borrow();
                let Data::Coll(c) = &*data else { unreachable!("an object") };
                (c.keys[i].clone(), c.vals[i].clone())
            };
            let x = match f {
                MathFn::ObjectKeys => k,
                MathFn::ObjectValues => v,
                _ => self.pair(e, k, v)?,
            };
            depth = depth.max(depth_of(&self.m.heap, &x));
            self.m.vals.push(x);
        }
        let len = self.m.vals.len() - base;
        self.list_made(e, base, len, depth)
    }

    /// `from`'s fields set in object `o`, in JavaScript's order, as `Object.assign` and a spread set them: none of
    /// null or undefined. Those of an object with a shape are named, as its shape's are.
    fn assign_from(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, from: &Value<H::Packet>) -> R<()> {
        let src = match from {
            Value::Null | Value::Undef => return Ok(()),
            Value::Obj(s) if s.is_object() => s.clone(),
            _ => return Err(self.fault(self.xspan(e), "Only an object's fields are copied into an object.".into())),
        };
        let order = self.field_order(e, &src)?;
        let named = matches!(&*src.data.borrow(), Data::Coll(c) if c.shape.is_some());
        for i in order {
            let (k, v, h) = {
                let data = src.data.borrow();
                let Data::Coll(c) = &*data else { unreachable!("an object") };
                let h = match &c.shape {
                    Some(s) => s.hash(i),
                    None => coll::hash(self.p, &self.m.heap, &c.keys[i]),
                };
                (c.keys[i].clone(), c.vals[i].clone(), h)
            };
            self.charge(STEP, |r| r.xspan(e))?;
            self.field_put(e, o, k, h, v, named)?;
        }
        Ok(())
    }

    /// `o.name` of a fact's name, `o` an object: its field of that name.
    pub(super) fn named_field(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, name: Name) -> R<Value<H::Packet>> {
        let key = self.p.name_str(name);
        if key == NONE {
            return Err(self.fault(self.xspan(e), "An object has no methods.".into()));
        }
        self.field_get(e, o, &Value::Lit(key), self.p.str_hash(key), true)
    }

    /// `ov[iv]` of an object `ov`.
    pub(super) fn index_field(&mut self, e: u32, o: &Rc<Obj<H::Packet>>, iv: Value<H::Packet>) -> R<Value<H::Packet>> {
        let (key, h) = self.object_key(e, iv)?;
        self.field_get(e, o, &key, h, false)
    }

    /// The object `ov` is, to read or write `what` of (a field, by `key`'s text, where `what` is "field"); a fault for
    /// any other value.
    #[inline]
    pub(super) fn object_of(&mut self, e: u32, ov: &Value<H::Packet>, what: &str, key: u32) -> R<Rc<Obj<H::Packet>>> {
        match ov {
            Value::Obj(o) if o.is_object() => Ok(o.clone()),
            _ => Err(self.not_object(e, ov, what, key)),
        }
    }

    #[cold]
    fn not_object(&mut self, e: u32, ov: &Value<H::Packet>, what: &str, key: u32) -> Stop {
        let what = if key == NONE { what.to_owned() } else { format!("{what} {}", self.p.str(key)) };
        match ov {
            Value::Undef => self.fault(self.xspan(e), format!("undefined has no {what}: test for undefined first.")),
            Value::Handle { kind, .. } => {
                let message = format!("A {} has no {what}.", self.host.kind_name(*kind));
                self.fault(self.xspan(e), message)
            }
            _ => self.fault(self.xspan(e), format!("Only an object has a {what}.")),
        }
    }

    /// `o.key op= e` or `o.key = e` (`S::SetField`).
    pub(super) fn set_field(&mut self, s: u32, on: u32, key: u32, op: AssignOp, e: u32) -> R<()> {
        let ov = self.expr(on)?;
        if let Some(len) = list_len(&self.m.heap, &ov)
            && self.p.str(key) == "length"
        {
            let next = match op {
                AssignOp::Set => self.expr(e)?,
                AssignOp::Arith(op) => {
                    let v = self.expr(e)?;
                    self.arith(self.p.sspan[s as usize], op, &Value::Num(len as f64), &v)?
                }
            };
            return self.set_length(on, &ov, &next);
        }
        let o = self.object_of(on, &ov, "field", key)?;
        let (k, h) = (Value::Lit(key), self.p.str_hash(key));
        let next = match op {
            AssignOp::Set => self.expr(e)?,
            AssignOp::Arith(op) => {
                let old = self.field_get(on, &o, &k, h, true)?;
                let v = self.expr(e)?;
                self.arith(self.p.sspan[s as usize], op, &old, &v)?
            }
        };
        self.field_put(on, &o, k, h, next, true)
    }

    /// `o[i] op= e` of an object `o` (`S::SetItem`).
    pub(super) fn set_index_field(
        &mut self,
        s: u32,
        o: &Rc<Obj<H::Packet>>,
        i: u32,
        iv: Value<H::Packet>,
        op: AssignOp,
        e: u32,
    ) -> R<()> {
        let (k, h) = self.object_key(i, iv)?;
        let next = match op {
            AssignOp::Set => self.expr(e)?,
            AssignOp::Arith(op) => {
                let old = self.field_get(i, o, &k, h, false)?;
                let v = self.expr(e)?;
                self.arith(self.p.sspan[s as usize], op, &old, &v)?
            }
        };
        self.field_put(i, o, k, h, next, false)
    }

    /// `delete e.key` or `delete e[i]` (`X::Delete`).
    pub(super) fn delete(&mut self, x: u32, on: u32, key: u32, i: u32) -> R<Value<H::Packet>> {
        let ov = self.expr(on)?;
        let o = self.object_of(x, &ov, "field to delete", NONE)?;
        let (k, h) = if i == NONE {
            (Value::Lit(key), self.p.str_hash(key))
        } else {
            let iv = self.expr(i)?;
            self.object_key(i, iv)?
        };
        self.field_delete(x, &o, k, h)?;
        Ok(Value::Bool(true))
    }
}
