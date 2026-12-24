//! `DataConversions` (util/rsc/DataConversions.java), the members content calls. A draw takes the script's dispatch
//! stream, where upstream's shared generator resolves to it (rng-streams §4).

use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::{engine, world};
use crate::ext::java::util::random::Random;
use crate::fault::{Fault, Result};
use fastrsc_server::rng::StreamId;

/// The stream a draw takes: an open `Rng.scope`'s, else the script's dispatch stream, else the running content
/// event's (`Detached.drawStream`).
pub(crate) fn draw_stream(cx: &Cx) -> Result<StreamId> {
    if let Some(scoped) = cx.content().scoped.get() {
        return Ok(scoped);
    }
    match cx.context() {
        Ok(context) => Ok(context.rng),
        Err(_) => crate::eng::rt::detached::draw_stream(cx),
    }
}

/// `low + nextInt(high - low + 1)` on a stream (DataConversions.java:493-495), in `int` arithmetic.
pub(crate) fn random_on(cx: &Cx, s: StreamId, low: i32, high: i32) -> Result<i32> {
    let bound = high.wrapping_sub(low).wrapping_add(1);
    Ok(low.wrapping_add(engine(cx, |w| w.streams.next_int_below(s, bound))?))
}

pub fn random(cx: &Cx, low: i32, high: i32) -> Result<i32> {
    random_on(cx, draw_stream(cx)?, low, high)
}

/// `Math.random()` in upstream; the reference's DataConversions.java:432-434 draws it on the stream.
pub fn random_double(cx: &Cx) -> Result<f64> {
    let s = draw_stream(cx)?;
    Ok(world(cx, |w| w.streams.next_double(s)))
}

/// DataConversions.java:420-422: a `java.util.Random` over the stream a draw takes now.
pub fn get_random(cx: &Cx) -> Result<Option<Random>> {
    Ok(Some(Random(handles::stream(Tag::Random, draw_stream(cx)?))))
}

/// DataConversions.java:68-90: days, hours, minutes and seconds, each truncated.
pub fn get_date_from_msec(_cx: &Cx, diff_m_sec: i64) -> Result<String> {
    let mut left = diff_m_sec.wrapping_div(1000) as i32;
    let ss = left.wrapping_rem(60);
    let (mut mm, mut hh, mut dd) = (0, 0, 0);
    left = left.wrapping_div(60);
    if left > 0 {
        mm = left % 60;
        left /= 60;
        if left > 0 {
            hh = left % 24;
            left /= 24;
            if left > 0 {
                dd = left;
            }
        }
    }
    Ok(format!("{dd} days {hh} hours {mm} minutes {ss} seconds"))
}

/// DataConversions.java:232-242, the engine's.
pub fn strip_bad_characters(_cx: &Cx, value: &str) -> Result<String> {
    Ok(fastrsc_server::player::chat::strip_bad_characters(value))
}

/// DataConversions.java:244-291, the engine's.
pub fn upper_case_all_first(_cx: &Cx, value: &str) -> Result<String> {
    fastrsc_server::player::chat::upper_case_all_first(value).map_err(Into::into)
}

/// DataConversions.java:294-337, the engine's, on the stream a draw here takes.
pub fn speak_tongues(cx: &Cx, common_tongue: &str) -> Result<String> {
    let s = draw_stream(cx)?;
    engine(cx, |w| fastrsc_server::player::chat::speak_tongues(w, common_tongue, s))
}

/// DataConversions.java:536-562: the engine's.
pub fn username_to_hash(_cx: &Cx, s: Option<&str>) -> Result<i64> {
    Ok(fastrsc_server::protocol::names::username_to_hash(s.ok_or_else(Fault::null)?))
}

/// DataConversions.java:668-671: grouped in threes with commas, as the US locale does.
pub fn number_format(_cx: &Cx, i: i32) -> Result<String> {
    let digits = i64::from(i).abs().to_string();
    let mut out = String::new();
    if i < 0 {
        out.push('-');
    }
    for (at, c) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    Ok(out)
}

/// `dd MMMM yyyy` in the host's time zone, English month names (DataConversions.java:128-130).
pub fn date_format(cx: &Cx, l: i64) -> Result<String> {
    Ok(world(cx, |w| fastrsc_server::calendar::date_format(l, (w.zone.legacy)(l))))
}
