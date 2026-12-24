//! `java.util.Date`: an instant, printed in the host's zone ([`fastrsc_server::calendar`]).

use crate::cx::Cx;
use crate::eng::world;
use crate::ext::java::util::date::Date;
use crate::fault::Result;
use crate::handle::Handle;

/// A `Date`'s instant, ms since the epoch.
pub(crate) struct Instant(pub i64);

/// `new Date(date)`.
pub fn date_new(cx: &Cx, date: i64) -> Result<Date> {
    Ok(cx.content().heap.alloc(Instant(date)))
}

/// `Date.toString`: "EEE MMM dd HH:mm:ss zzz yyyy" in the host's zone.
pub fn date_to_string(cx: &Cx, this: Date) -> Result<String> {
    let millis = cx.content().heap.get::<Instant>(this.0)?.0;
    Ok(text(cx, millis))
}

/// `new Date(millis).toString()`.
pub(crate) fn text(cx: &Cx, millis: i64) -> String {
    world(cx, |w| fastrsc_server::calendar::date_string(millis, &w.zone))
}

/// The instant of `h`, when it is a `Date`.
pub(crate) fn instant(cx: &Cx, h: Handle) -> Option<i64> {
    cx.content().heap.try_get::<Instant>(h).map(|d| d.0)
}
