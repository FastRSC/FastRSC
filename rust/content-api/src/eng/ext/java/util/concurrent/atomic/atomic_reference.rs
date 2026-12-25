//! `java.util.concurrent.atomic.AtomicReference`: a cell content shares between a plugin and what it starts.

use crate::cx::Cx;
use crate::ext::java::util::concurrent::atomic::atomic_reference::AtomicReference;
use crate::fault::{Fault, Result, Throwable};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

type Held = RefCell<Option<Rc<dyn Any>>>;

pub fn atomic_reference_new(cx: &Cx) -> Result<AtomicReference> {
    Ok(cx.content().heap.alloc(Held::new(None)))
}

/// `get`: a value of another class than the one asked for is the cast's `ClassCastException`.
pub fn atomic_reference_get<V: Clone + 'static>(cx: &Cx, this: AtomicReference) -> Result<Option<V>> {
    let held = cx.content().heap.get::<Held>(this.0)?;
    let value = held.borrow().clone();
    match value {
        None => Ok(None),
        Some(v) => v.downcast::<V>().map(|v| Some((*v).clone())).map_err(|_| Fault::new(Throwable::ClassCastException)),
    }
}

pub fn atomic_reference_set<V: Clone + 'static>(cx: &Cx, this: AtomicReference, value: Option<V>) -> Result<()> {
    let held = cx.content().heap.get::<Held>(this.0)?;
    // The cell is shared with what the plugin starts, which may outlive the value's region.
    crate::regions::escaped();
    *held.borrow_mut() = value.map(|v| Rc::new(v) as Rc<dyn Any>);
    Ok(())
}
