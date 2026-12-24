//! `org.apache.commons.lang3.tuple.Triple`: three values, read back as the types they were made of.

use crate::cx::Cx;
use crate::ext::org::apache::commons::lang3::tuple::triple::Triple;
use crate::fault::{Fault, Result, Throwable};
use std::any::Any;
use std::rc::Rc;

struct Values([Rc<dyn Any>; 3]);

/// `Triple.of(left, middle, right)`.
pub(crate) fn of<L: 'static, M: 'static, R: 'static>(cx: &Cx, left: L, middle: M, right: R) -> Triple {
    cx.content().heap.alloc(Values([Rc::new(left), Rc::new(middle), Rc::new(right)]))
}

/// The value at `at`, a `ClassCastException` where the caller reads it as another type.
fn get<T: Clone + 'static>(cx: &Cx, this: Triple, at: usize) -> Result<T> {
    let values = cx.content().heap.get::<Values>(this.0)?;
    values.0[at]
        .downcast_ref::<T>()
        .cloned()
        .ok_or_else(|| Fault::with(Throwable::ClassCastException, "a Triple's value read as another type"))
}

pub fn triple_get_left<L: Clone + 'static>(cx: &Cx, this: Triple) -> Result<L> {
    get(cx, this, 0)
}

pub fn triple_get_middle<M: Clone + 'static>(cx: &Cx, this: Triple) -> Result<M> {
    get(cx, this, 1)
}

pub fn triple_get_right<R: Clone + 'static>(cx: &Cx, this: Triple) -> Result<R> {
    get(cx, this, 2)
}
