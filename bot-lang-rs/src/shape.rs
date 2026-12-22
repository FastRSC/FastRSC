//! An object's shape: the hashes of its fields' names, in the order they were added. Objects whose fields were added
//! by name, in the same order, share one (a hidden class): a shape knows the shapes one field more makes of it, so an
//! object adding a field it was written with finds its next shape without making one. A field is found by its hash
//! among at most `MAX_SHAPED` of them, then its name, the object's own key: in steps that do not grow with anything a
//! script makes. A shape holds no names: two names of one hash (keyed, coll.rs `text_hash`) would share one and still
//! be told apart by the objects' own keys, and what else a shape says, whether a name is an array index, it is told by
//! too.
//!
//! An object leaves its shape for an index of its own (coll.rs, as a Map's) when a field is deleted, added by a
//! computed key, or once it would have more than `MAX_SHAPED`: what a shape is for, objects of a few fields a script
//! names, it then is not.
//!
//! A shape holds the one it was made from, so that the shapes on the way to one an object has are there for the next
//! object built the same way; the shapes one field more makes of it it holds weakly, so a shape no object reaches is
//! dropped, and takes itself out of the one it was made from as it is. The hashes of a line of shapes, each made from the last, lie in one list they share, each reading as far as
//! its own fields. What shapes there are is the runtime's own: what a script is charged and what it reads are the same
//! whatever shapes it shares.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::{Rc, Weak};

pub(crate) use crate::api::MAX_SHAPED;

const _: () = assert!(MAX_SHAPED <= 32, "a shape's places are the bits of a u32 (`Shape::find`)");

pub(crate) struct Shape {
    /// The shape it was made from, one field fewer; None for the empty shape.
    from: Option<Rc<Shape>>,
    len: usize,
    /// Its fields' hashes, the first `len` of the list; shapes made after it, from it or from those, may have more.
    hashes: Rc<RefCell<Vec<u64>>>,
    /// Whether a field's name is an array index (`index_of`): JavaScript lists those first, in their order.
    pub(crate) ints: bool,
    /// Its last field's, by which the shape it was made from knows it.
    step: Step,
    /// The shapes one field more makes of it.
    next: RefCell<Next>,
}

/// A field added to a shape: its name's hash, and whether the name is an array index.
type Step = (u64, bool);

/// The shapes one field more makes of a shape, by the field's `Step`: most shapes have one or none.
#[derive(Default)]
enum Next {
    #[default]
    None,
    One(Step, Weak<Shape>),
    Many(HashMap<Step, Weak<Shape>, BuildHasherDefault<Keyed>>),
}

/// A hash map's hasher for `Step`s, whose hashes are keyed hashes already (coll.rs `text_hash`): the hash itself.
#[derive(Default)]
struct Keyed(u64);

impl Hasher for Keyed {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, _: &[u8]) {
        unreachable!("a Step")
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }

    fn write_u8(&mut self, b: u8) {
        self.0 ^= b as u64;
    }
}

thread_local! {
    static EMPTY: Rc<Shape> = Rc::new(Shape {
        from: None,
        len: 0,
        hashes: Rc::default(),
        ints: false,
        step: (0, false),
        next: RefCell::new(Next::None),
    });
}

impl Shape {
    /// The shape of no fields.
    pub(crate) fn empty() -> Rc<Shape> {
        EMPTY.with(Rc::clone)
    }

    /// The place of the field of hash `h` that `is` says is the one sought: of its name.
    #[inline]
    pub(crate) fn find(&self, h: u64, mut is: impl FnMut(usize) -> bool) -> Option<usize> {
        let hashes = self.hashes.borrow();
        // The places of hash `h` as bits, every hash compared, without a branch: as many as `MAX_SHAPED`.
        let mut at = hashes[..self.len].iter().enumerate().fold(0u32, |m, (i, &x)| m | ((x == h) as u32) << i);
        while at != 0 {
            let i = at.trailing_zeros() as usize;
            if is(i) {
                return Some(i);
            }
            at &= at - 1;
        }
        None
    }

    /// Its field `i`'s hash.
    #[inline]
    pub(crate) fn hash(&self, i: usize) -> u64 {
        self.hashes.borrow()[..self.len][i]
    }

    /// This shape with field `key` of hash `h` after its own: shared with every object that added the same fields in
    /// the same order. A shape already of `MAX_SHAPED` fields makes none.
    pub(crate) fn with(self: &Rc<Self>, key: &str, h: u64) -> Option<Rc<Shape>> {
        if self.len >= MAX_SHAPED {
            return None;
        }
        let step = (h, index_of(key).is_some());
        let mut next = self.next.borrow_mut();
        let found = match &*next {
            Next::None => None,
            Next::One(at, s) => (*at == step).then(|| s.upgrade()).flatten(),
            Next::Many(m) => m.get(&step).and_then(Weak::upgrade),
        };
        if found.is_some() {
            return found;
        }
        let s = self.made(step);
        let weak = Rc::downgrade(&s);
        match &mut *next {
            Next::One(at, old) => {
                let mut m = HashMap::default();
                m.insert(*at, std::mem::take(old));
                m.insert(step, weak);
                *next = Next::Many(m);
            }
            Next::Many(m) => {
                m.insert(step, weak);
            }
            n => *n = Next::One(step, weak),
        }
        Some(s)
    }

    /// The shape of `step` made from this one dropped: out of its table. Another of the same step there already, made
    /// once that one was unreachable, stays.
    fn forget(&self, step: Step) {
        let mut next = self.next.borrow_mut();
        match &mut *next {
            Next::One(at, s) if *at == step && s.strong_count() == 0 => *next = Next::None,
            Next::Many(m) => {
                if m.get(&step).is_some_and(|s| s.strong_count() == 0) {
                    m.remove(&step);
                }
                // Its table no larger than four times what it holds, so that what a script once made of it it gives
                // back: each shrink as many removes apart as it copies.
                if m.len() * 4 < m.capacity() && m.capacity() > 16 {
                    m.shrink_to(m.len() * 2);
                }
            }
            _ => {}
        }
    }

    /// The shape one field more than this one, of `step`.
    fn made(self: &Rc<Self>, (h, index): Step) -> Rc<Shape> {
        let hashes = {
            let mut list = self.hashes.borrow_mut();
            if list.len() == self.len {
                list.push(h);
                self.hashes.clone()
            } else {
                let mut own = Vec::with_capacity(self.len + 1);
                own.extend_from_slice(&list[..self.len]);
                own.push(h);
                Rc::new(RefCell::new(own))
            }
        };
        Rc::new(Shape {
            from: Some(self.clone()),
            len: self.len + 1,
            hashes,
            ints: self.ints || index,
            step: (h, index),
            next: RefCell::new(Next::None),
        })
    }
}

impl Drop for Shape {
    /// A long line of shapes let go of one at a time, not as deep as the line, each out of the table of the one it
    /// was made from.
    fn drop(&mut self) {
        let mut from = self.from.take();
        let mut step = self.step;
        while let Some(s) = from {
            s.forget(step);
            match Rc::try_unwrap(s) {
                Ok(mut s) => {
                    from = s.from.take();
                    step = s.step;
                }
                Err(_) => break,
            }
        }
    }
}

/// A field's name as an array index, which JavaScript orders first, by number: "0", or digits from 1 to 9 first, below
/// 2^32 - 1.
pub(crate) fn index_of(key: &str) -> Option<u32> {
    let b = key.as_bytes();
    if b.is_empty() || b.len() > 10 || !b.iter().all(u8::is_ascii_digit) || (b[0] == b'0' && b.len() > 1) {
        return None;
    }
    let n: u64 = key.parse().ok()?;
    (n < u32::MAX as u64).then_some(n as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coll::text_hash as hash;

    #[test]
    fn objects_adding_the_same_fields_in_order_share_a_shape() {
        let s1 = Shape::empty().with("a", hash("a")).unwrap().with("b", hash("b")).unwrap();
        let s2 = Shape::empty().with("a", hash("a")).unwrap().with("b", hash("b")).unwrap();
        assert!(Rc::ptr_eq(&s1, &s2));
        let s3 = Shape::empty().with("b", hash("b")).unwrap();
        assert!(!Rc::ptr_eq(&s3, &s1));
        let a = s1.from.clone().unwrap();
        let s4 = a.with("c", hash("c")).unwrap();
        assert_eq!(s1.find(hash("b"), |_| true), Some(1));
        assert_eq!(s1.find(hash("c"), |_| true), None);
        assert_eq!(s4.find(hash("c"), |_| true), Some(1));
        assert_eq!(s4.find(hash("b"), |_| true), None);
        let mut s = Shape::empty();
        for i in 0..MAX_SHAPED {
            s = s.with(&format!("k{i}"), hash(&format!("k{i}"))).unwrap();
        }
        assert!(s.with("one more", hash("one more")).is_none());
        assert!(!s.ints && Shape::empty().with("7", hash("7")).unwrap().ints);
    }

    #[test]
    fn a_shape_no_object_reaches_is_out_of_the_one_it_was_made_from() {
        let children = |s: &Shape| match &*s.next.borrow() {
            Next::None => 0,
            Next::One(..) => 1,
            Next::Many(m) => m.len(),
        };
        let root = Shape::empty().with("root", hash("root")).unwrap();
        let mut held = Vec::new();
        for i in 0..100 {
            let mut s = root.with(&format!("k{i}"), hash(&format!("k{i}"))).unwrap();
            for j in 0..5 {
                s = s.with(&format!("j{j}"), hash(&format!("j{j}"))).unwrap();
            }
            if i % 10 == 0 {
                held.push(s);
            }
        }
        assert_eq!(children(&root), 10);
        held.truncate(1);
        assert_eq!(children(&root), 1);
        let again = root.with("k0", hash("k0")).unwrap();
        assert!(Rc::ptr_eq(
            held[0]
                .from
                .as_ref()
                .unwrap()
                .from
                .as_ref()
                .unwrap()
                .from
                .as_ref()
                .unwrap()
                .from
                .as_ref()
                .unwrap()
                .from
                .as_ref()
                .unwrap(),
            &again
        ));
        drop((held, again));
        assert_eq!(children(&root), 0);
    }

    #[test]
    fn an_index_is_a_canonical_whole_number_below_two_to_the_32_less_one() {
        assert_eq!(index_of("0"), Some(0));
        assert_eq!(index_of("4294967294"), Some(4294967294));
        for no in ["", "01", "-1", "1.5", "4294967295", "1e3", " 1", "a"] {
            assert_eq!(index_of(no), None, "{no:?}");
        }
    }
}
