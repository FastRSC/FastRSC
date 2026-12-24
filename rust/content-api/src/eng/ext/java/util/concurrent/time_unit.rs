//! `java.util.concurrent.TimeUnit`.

use crate::cx::Cx;
use crate::ext::java::util::concurrent::time_unit::TimeUnit;
use crate::fault::Result;

/// The unit's length in nanoseconds.
fn nanos(unit: TimeUnit) -> i64 {
    match unit {
        TimeUnit::NANOSECONDS => 1,
        TimeUnit::MICROSECONDS => 1_000,
        TimeUnit::MILLISECONDS => 1_000_000,
        TimeUnit::SECONDS => 1_000_000_000,
        TimeUnit::MINUTES => 60_000_000_000,
        TimeUnit::HOURS => 3_600_000_000_000,
        TimeUnit::DAYS => 86_400_000_000_000,
    }
}

/// `TimeUnit.toMillis`: a finer unit's count divided toward zero, a coarser one's multiplied and held at
/// `Long.MAX_VALUE` or `Long.MIN_VALUE` where the product would pass it.
pub fn time_unit_to_millis(_cx: &Cx, this: TimeUnit, duration: i64) -> Result<i64> {
    const MILLI: i64 = 1_000_000;
    let scale = nanos(this);
    if scale <= MILLI {
        return Ok(duration / (MILLI / scale));
    }
    let ratio = scale / MILLI;
    let most = i64::MAX / ratio;
    Ok(if duration > most {
        i64::MAX
    } else if duration < -most {
        i64::MIN
    } else {
        duration * ratio
    })
}
