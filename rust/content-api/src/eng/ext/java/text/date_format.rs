//! `java.text.DateFormat`, as content reaches it: `getInstance()`'s short date and time in the host's zone and
//! `Locale.US` ([`fastrsc_server::calendar`]).

use crate::cx::Cx;
use crate::eng::world;
use crate::ext::java::text::date_format::DateFormat;
use crate::fault::{Fault, Result, Throwable};
use crate::handle::Obj;

pub(crate) struct Short;

/// `DateFormat.getInstance()`: a new format each call.
pub fn get_instance(cx: &Cx) -> Result<DateFormat> {
    Ok(cx.content().heap.alloc(Short))
}

/// `Format.format(obj)` (`DateFormat.format(Object, StringBuffer, FieldPosition)`): a `Date`, or a number's
/// `longValue()` as one; anything else, null too, an `IllegalArgumentException`.
pub fn date_format_format(cx: &Cx, this: DateFormat, obj: Obj) -> Result<String> {
    cx.content().heap.get::<Short>(this.0)?;
    let millis = match obj {
        Obj::Int(i) => i64::from(i),
        Obj::Long(l) => l,
        Obj::Double(d) => d as i64,
        Obj::Handle(h) => match crate::eng::ext::java::util::date::instant(cx, h) {
            Some(millis) => millis,
            None => return Err(cannot_format()),
        },
        _ => return Err(cannot_format()),
    };
    Ok(world(cx, |w| fastrsc_server::calendar::date_time_short(millis, &w.zone)))
}

fn cannot_format() -> Fault {
    Fault::with(Throwable::IllegalArgumentException, "Cannot format given Object as a Date")
}
