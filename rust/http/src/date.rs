//! HTTP dates: written as Tomcat's `FastHttpDateFormat` writes them (RFC 1123 in GMT), read as Tomcat's
//! `Request.getDateHeader` and Spring's `ServletWebRequest.parseDateValue` read them (ServletWebRequest.java:59: RFC
//! 1123, RFC 850 and asctime, in GMT).

use std::time::{SystemTime, UNIX_EPOCH};

const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const LONG_DAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const LONG_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Epoch ms now.
pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Days since the epoch to (year, month 1-12, day 1-31): Howard Hinnant's `civil_from_days`.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// (year, month 1-12, day 1-31) to days since the epoch, the month and day carried over as a lenient
/// `GregorianCalendar` carries them.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y + (m - 1).div_euclid(12);
    let m = (m - 1).rem_euclid(12) + 1;
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 + (d - 1)
}

/// `ms`, epoch ms, as `Thu, 24 Dec 2026 10:00:00 GMT`.
pub fn format(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil(days);
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} GMT",
        DAYS[days.rem_euclid(7) as usize],
        d,
        MONTHS[(m - 1) as usize],
        y,
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// `ms` as `java.util.Date.toString` writes it, in UTC: `Thu Dec 24 10:00:00 UTC 2026`.
pub fn java_date(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil(days);
    format!(
        "{} {} {:02} {:02}:{:02}:{:02} UTC {}",
        DAYS[days.rem_euclid(7) as usize],
        MONTHS[(m - 1) as usize],
        d,
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        y
    )
}

/// `ms` as Jackson writes an `Instant` of whole milliseconds: `2026-12-24T10:00:00.123Z`.
pub fn iso_millis(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rem / 3600, rem % 3600 / 60, rem % 60, ms.rem_euclid(1000))
}

/// The text after a day-of-week name, either form, any case, as `SimpleDateFormat`'s `EEE` takes it.
fn after_weekday(s: &str) -> Option<&str> {
    for names in [&LONG_DAYS[..], &DAYS[..]] {
        for n in names {
            if s.len() >= n.len() && s[..n.len()].eq_ignore_ascii_case(n) {
                return Some(&s[n.len()..]);
            }
        }
    }
    None
}

/// A month name, either form, any case, and the text after it.
fn month(s: &str) -> Option<(i64, &str)> {
    for names in [&LONG_MONTHS[..], &MONTHS[..]] {
        for (i, n) in names.iter().enumerate() {
            if s.len() >= n.len() && s[..n.len()].eq_ignore_ascii_case(n) {
                return Some((i as i64 + 1, &s[n.len()..]));
            }
        }
    }
    None
}

/// Digits at the start of `s`, at most `max` of them, and the text after.
fn number(s: &str, max: usize) -> Option<(i64, &str)> {
    let n = s.bytes().take(max).take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return None;
    }
    Some((s[..n].parse().ok()?, &s[n..]))
}

fn lit<'a>(s: &'a str, l: &str) -> Option<&'a str> {
    s.strip_prefix(l)
}

/// `HH:mm:ss`.
fn clock(s: &str) -> Option<(i64, &str)> {
    let (h, s) = number(s, 9)?;
    let s = lit(s, ":")?;
    let (m, s) = number(s, 9)?;
    let s = lit(s, ":")?;
    let (sec, s) = number(s, 9)?;
    Some((h * 3600 + m * 60 + sec, s))
}

/// ` GMT`, ` UTC` or a numeric zone after the time; the offset in seconds.
fn zone(s: &str) -> Option<i64> {
    let s = lit(s, " ")?;
    if s.eq_ignore_ascii_case("GMT") || s.eq_ignore_ascii_case("UTC") || s.eq_ignore_ascii_case("UT") {
        return Some(0);
    }
    let (sign, rest) = match s.as_bytes().first()? {
        b'+' => (1, &s[1..]),
        b'-' => (-1, &s[1..]),
        _ => return None,
    };
    if rest.len() != 4 || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let v: i64 = rest.parse().ok()?;
    Some(sign * (v / 100 * 3600 + v % 100 * 60))
}

/// An HTTP date as epoch ms; none for text that is none of the three forms.
pub fn parse(s: &str) -> Option<i64> {
    rfc1123(s).or_else(|| rfc850(s)).or_else(|| asctime(s))
}

/// `EEE, dd MMM yyyy HH:mm:ss zzz`.
fn rfc1123(s: &str) -> Option<i64> {
    let s = lit(after_weekday(s)?, ", ")?;
    let (d, s) = number(s, 9)?;
    let s = lit(s, " ")?;
    let (m, s) = month(s)?;
    let s = lit(s, " ")?;
    let (y, s) = number(s, 9)?;
    let s = lit(s, " ")?;
    let (t, s) = clock(s)?;
    let z = zone(s)?;
    Some((days_from_civil(y, m, d) * 86_400 + t - z) * 1000)
}

/// `EEE, dd-MMM-yy HH:mm:ss zzz`, a two-digit year within 80 years before and 20 after now, as `SimpleDateFormat`
/// reads `yy`.
fn rfc850(s: &str) -> Option<i64> {
    let s = lit(after_weekday(s)?, ", ")?;
    let (d, s) = number(s, 9)?;
    let s = lit(s, "-")?;
    let (m, s) = month(s)?;
    let s = lit(s, "-")?;
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    let (mut y, s) = number(s, 9)?;
    if digits <= 2 {
        let (now_y, _, _) = civil(now_ms().div_euclid(86_400_000));
        let century = (now_y - 80).div_euclid(100) * 100;
        y += century;
        if y < now_y - 80 {
            y += 100;
        }
    }
    let s = lit(s, " ")?;
    let (t, s) = clock(s)?;
    let z = zone(s)?;
    Some((days_from_civil(y, m, d) * 86_400 + t - z) * 1000)
}

/// `EEE MMM dd HH:mm:ss yyyy`.
fn asctime(s: &str) -> Option<i64> {
    let s = lit(after_weekday(s)?, " ")?;
    let (m, s) = month(s)?;
    let s = s.trim_start_matches(' ');
    let (d, s) = number(s, 9)?;
    let s = lit(s, " ")?;
    let (t, s) = clock(s)?;
    let s = lit(s, " ")?;
    let (y, s) = number(s, 9)?;
    if !s.is_empty() {
        return None;
    }
    Some((days_from_civil(y, m, d) * 86_400 + t) * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_both_ways() {
        assert_eq!(format(0), "Thu, 01 Jan 1970 00:00:00 GMT");
        assert_eq!(format(1_798_106_400_000), "Thu, 24 Dec 2026 10:00:00 GMT");
        assert_eq!(parse("Thu, 24 Dec 2026 10:00:00 GMT"), Some(1_798_106_400_000));
        assert_eq!(parse("Thursday, 24-Dec-26 10:00:00 GMT"), Some(1_798_106_400_000));
        assert_eq!(parse("Thu Dec 24 10:00:00 2026"), Some(1_798_106_400_000));
        assert_eq!(parse("garbage"), None);
    }
}
