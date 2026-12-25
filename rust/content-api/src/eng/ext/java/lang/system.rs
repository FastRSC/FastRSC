//! `java.lang.System`'s static members content reaches.

use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::ext::java::io::print_stream::PrintStream;
use crate::fault::{Fault, Result, Throwable};
use crate::handle::{HandleType, Obj};
use crate::lang::Arr;

/// `System.out`: what it prints goes to the world's log, where the process's standard output goes.
pub fn out(_cx: &Cx) -> Result<PrintStream> {
    Ok(PrintStream::of(handles::make(Tag::PrintStream, 1)))
}

/// `System.err`: what it prints goes to the world's log, where the process's standard error goes.
pub fn err(_cx: &Cx) -> Result<PrintStream> {
    Ok(PrintStream::of(handles::make(Tag::PrintStream, 2)))
}

/// `System.arraycopy` of one array into another: `src[src_pos..src_pos + length]` to `dest[dest_pos..]`, as if
/// through a copy when they are one array. A null array throws `NullPointerException`; a range past either
/// array's end, or a negative position or length, `ArrayIndexOutOfBoundsException`, nothing copied.
pub fn arraycopy(_cx: &Cx, src: Obj, src_pos: i32, dest: Obj, dest_pos: i32, length: i32) -> Result<()> {
    let (src, dest) = match (src, dest) {
        (Obj::Any(src), Obj::Any(dest)) => (src, dest),
        (Obj::Null, _) | (_, Obj::Null) => return Err(Fault::null()),
        _ => return Err(Fault::not_built("System.arraycopy of what is not an array")),
    };
    if let (Some(s), Some(d)) = (src.downcast_ref::<Arr<String>>(), dest.downcast_ref::<Arr<Option<String>>>()) {
        return copy(s, src_pos, d, dest_pos, length, |x| Some(x.clone()));
    }
    macro_rules! same {
        ($($t:ty),*) => {$(
            if let (Some(s), Some(d)) = (src.downcast_ref::<Arr<$t>>(), dest.downcast_ref::<Arr<$t>>()) {
                return copy(s, src_pos, d, dest_pos, length, Clone::clone);
            }
        )*};
    }
    same!(Option<String>, String, i32, i64, bool, u8, char);
    Err(Fault::not_built("System.arraycopy of these arrays' element types"))
}

fn copy<S: Clone + 'static, D: Clone + 'static>(
    src: &Arr<S>,
    src_pos: i32,
    dest: &Arr<D>,
    dest_pos: i32,
    length: i32,
    each: impl Fn(&S) -> D,
) -> Result<()> {
    let out = || Fault::new(Throwable::ArrayIndexOutOfBoundsException);
    if src_pos < 0 || dest_pos < 0 || length < 0 {
        return Err(out());
    }
    if i64::from(src_pos) + i64::from(length) > i64::from(src.len())
        || i64::from(dest_pos) + i64::from(length) > i64::from(dest.len())
    {
        return Err(out());
    }
    let taken: Vec<S> = src.to_vec()[src_pos as usize..(src_pos + length) as usize].to_vec();
    for (i, x) in taken.iter().enumerate() {
        dest.set(dest_pos + i as i32, each(x))?;
    }
    Ok(())
}

/// `System.nanoTime`: the host's monotonic clock, which only a live world's uptime reads (PlayerModerator.java:1504).
pub fn nano_time(cx: &Cx) -> Result<i64> {
    match world(cx, |w| w.nano_clock) {
        Some(clock) => Ok(clock()),
        None => Err(Fault::not_built("System.nanoTime: the world has no clock")),
    }
}
