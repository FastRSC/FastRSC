//! `java.util.concurrent.atomic.AtomicInteger`: a value in a cell, on the one game thread.

use crate::cx::Cx;
use crate::ext::java::util::concurrent::atomic::atomic_integer::AtomicInteger;
use crate::fault::Result;
use crate::handle::HandleType;
use std::cell::Cell;

struct Value(Cell<i32>);

pub fn atomic_integer_new(cx: &Cx, initial: i32) -> Result<AtomicInteger> {
    Ok(cx.content().heap.alloc(Value(Cell::new(initial))))
}

pub fn atomic_integer_get(cx: &Cx, this: AtomicInteger) -> Result<i32> {
    Ok(cx.content().heap.get::<Value>(this.handle())?.0.get())
}
