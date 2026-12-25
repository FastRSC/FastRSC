//! An epoch millisecond in UTC as `java.time` writes and reads it: `Instant.toString` and `Instant.parse`
//! (`DateTimeFormatter.ISO_INSTANT`), and the patterns the operator's files are named by.

/// The UTC civil time of `ms`: year, month, day, hour, minute, second, millisecond.
pub fn civil(ms: i64) -> (i64, u32, u32, u32, u32, u32, u32) {
    let of_day = ms.rem_euclid(86_400_000);
    let crate::calendar::Date { year: y, month: m, day: d } = crate::calendar::gregorian(ms.div_euclid(86_400_000));
    let h = (of_day / 3_600_000) as u32;
    let mi = (of_day / 60_000 % 60) as u32;
    let s = (of_day / 1000 % 60) as u32;
    (y, m, d, h, mi, s, (of_day % 1000) as u32)
}

/// The epoch day of a civil date.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from(if m > 2 { m - 3 } else { m + 9 });
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn year(y: i64) -> String {
    if y > 9999 {
        format!("+{y}")
    } else if y < 0 {
        format!("-{:04}", -y)
    } else {
        format!("{y:04}")
    }
}

/// `Instant.ofEpochMilli(ms).toString()`: `2026-01-01T00:00:00Z`, with `.SSS` when the millisecond is not 0.
pub fn to_string(ms: i64) -> String {
    let (y, mo, d, h, mi, s, milli) = civil(ms);
    let fraction = if milli == 0 { String::new() } else { format!(".{milli:03}") };
    format!("{}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}{fraction}Z", year(y))
}

/// A pattern's `yyyy`: the year of its era, four digits at least, a sign past them (`SignStyle.EXCEEDS_PAD`).
fn pattern_year(y: i64) -> String {
    if y > 9999 { format!("+{y}") } else { format!("{y:04}") }
}

/// `ms` as `DateTimeFormatter.ofPattern(pattern).withZone(zone)` writes `yyyy`, `MM`, `dd`, `HH`, `mm` and `ss`, the
/// zone `offset` ms from UTC then ([`crate::calendar::iso_fields`]).
fn fields(ms: i64, offset: i64) -> (String, u32, u32, u32, u32, u32) {
    let t = crate::calendar::iso_fields(ms, offset);
    (pattern_year(t.year), t.month, t.day, t.hour, t.minute, t.second)
}

/// `yyyyMMdd-HH` of `ms` in UTC (AuditLog.java:96).
pub fn hour_stamp(ms: i64) -> String {
    let (y, mo, d, h, ..) = fields(ms, 0);
    format!("{y}{mo:02}{d:02}-{h:02}")
}

/// `yyyyMMdd-HHmmss-SSS` of `ms` in UTC (InboundLogWriter.java:280, CrashReports.java:84).
pub fn milli_stamp(ms: i64) -> String {
    let (y, mo, d, h, mi, s) = fields(ms, 0);
    format!("{y}{mo:02}{d:02}-{h:02}{mi:02}{s:02}-{:03}", ms.rem_euclid(1000))
}

/// `yyyy-MM-dd HH:mm:ss` of `ms` in `zone` (DiscordWebhooks.java:34).
pub fn seconds_stamp(ms: i64, zone: &crate::calendar::Zone) -> String {
    let (y, mo, d, h, mi, s) = fields(ms, (zone.rules)(ms));
    format!("{y}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

/// Where `ISO_INSTANT`'s parse stopped: the index of its error, or what it threw, as `DateTimeFormatter` words each.
enum Stop {
    At(usize),
    Thrown(&'static str),
}

/// `Instant.parse(text).toEpochMilli()`: `DateTimeFormatter.ISO_INSTANT` (`parseCaseInsensitive().appendInstant()`),
/// whose parse is `DateTimeFormatterBuilder.InstantPrinterParser`'s; its failure as `DateTimeParseException`'s message,
/// or `toEpochMilli`'s `ArithmeticException`'s.
pub fn parse(text: &str) -> Result<i64, String> {
    let t: Vec<u16> = text.encode_utf16().collect();
    let abbr = if t.len() > 64 { format!("{}...", String::from_utf16_lossy(&t[..64])) } else { text.to_string() };
    let (secs, nanos) = match iso_instant(&t) {
        Ok((_, _, end)) if end < t.len() => {
            return Err(format!("Text '{abbr}' could not be parsed, unparsed text found at index {end}"));
        }
        Ok((secs, nanos, _)) => (secs, nanos),
        Err(Stop::At(i)) => return Err(format!("Text '{abbr}' could not be parsed at index {i}")),
        Err(Stop::Thrown(why)) => return Err(format!("Text '{abbr}' could not be parsed: {why}")),
    };
    if !(-31_557_014_167_219_200..=31_556_889_864_403_199).contains(&secs) {
        // `Instant.from` throws, naming the parsed fields as `Parsed.toString` writes them: the second, and the
        // nanosecond with the micro and milli of second its resolving adds. Their order is the field map's, a
        // `HashMap` of identity-hashed keys, which differs between JVM runs; this is one of its orders.
        return Err(format!(
            "Text '{abbr}' could not be parsed: Unable to obtain Instant from TemporalAccessor: {{MilliOfSecond={}, \
             InstantSeconds={secs}, MicroOfSecond={}, NanoOfSecond={nanos}}},ISO of type java.time.format.Parsed",
            nanos / 1_000_000,
            nanos / 1_000
        ));
    }
    let overflow = || "long overflow".to_string();
    // Instant.toEpochMilli.
    if secs < 0 && nanos > 0 {
        let millis = (secs + 1).checked_mul(1000).ok_or_else(overflow)?;
        millis.checked_add(nanos / 1_000_000 - 1000).ok_or_else(overflow)
    } else {
        secs.checked_mul(1000).ok_or_else(overflow)?.checked_add(nanos / 1_000_000).ok_or_else(overflow)
    }
}

/// `InstantPrinterParser.parse` from index 0, strict and case-insensitive: the epoch second, the nanosecond and the
/// index past them.
fn iso_instant(t: &[u16]) -> Result<(i64, i64, usize), Stop> {
    let n = t.len();
    let digit =
        |i: usize| t.get(i).filter(|c| (u16::from(b'0')..=u16::from(b'9')).contains(c)).map(|c| i64::from(c - 48));
    let is = |i: usize, c: u8| t.get(i).is_some_and(|&x| x == u16::from(c));
    let literal = |pos: usize, c: u8| {
        if is(pos, c) || is(pos, c.to_ascii_lowercase()) { Ok(pos + 1) } else { Err(Stop::At(pos)) }
    };
    // `appendValue(field, 2)`: two digits, no sign.
    let two = |pos: usize| -> Result<(i64, usize), Stop> {
        if pos + 2 > n {
            return Err(Stop::At(pos));
        }
        match (digit(pos), digit(pos + 1)) {
            (Some(a), Some(b)) => Ok((a * 10 + b, pos + 2)),
            _ => Err(Stop::At(pos)),
        }
    };
    // `appendValue(YEAR, 4, 10, SignStyle.EXCEEDS_PAD)`.
    let mut pos = 0;
    if pos == n {
        return Err(Stop::At(pos));
    }
    let (positive, negative) = (is(0, b'+'), is(0, b'-'));
    if positive || negative {
        pos += 1;
    }
    let start = pos;
    if start + 4 > n {
        return Err(Stop::At(start));
    }
    let mut year: i64 = 0;
    while pos < (start + 10).min(n) {
        let Some(d) = digit(pos) else { break };
        year = year * 10 + d;
        pos += 1;
    }
    if pos < start + 4 {
        return Err(Stop::At(start));
    }
    let len = pos - start;
    if negative {
        if year == 0 {
            return Err(Stop::At(start - 1));
        }
        year = -year;
    } else if positive && len <= 4 {
        return Err(Stop::At(start - 1));
    } else if !positive && len > 4 {
        return Err(Stop::At(start));
    }
    let pos = literal(pos, b'-')?;
    let (month, pos) = two(pos)?;
    let pos = literal(pos, b'-')?;
    let (day, pos) = two(pos)?;
    let pos = literal(pos, b'T')?;
    let (mut hour, pos) = two(pos)?;
    let pos = literal(pos, b':')?;
    let (minute, pos) = two(pos)?;
    let pos = literal(pos, b':')?;
    let (mut second, mut pos) = two(pos)?;
    // `appendFraction(NANO_OF_SECOND, 0, 9, true)`.
    let mut nano: i64 = 0;
    if is(pos, b'.') {
        pos += 1;
        let from = pos;
        while pos < (from + 9).min(n) {
            let Some(d) = digit(pos) else { break };
            nano = nano * 10 + d;
            pos += 1;
        }
        nano *= 10i64.pow((9 - (pos - from)) as u32);
    }
    // `parseLenient().appendOffset("+HH", "Z")`: OffsetIdPrinterParser.parse, lenient.
    if pos == n {
        return Err(Stop::At(pos));
    }
    let offset;
    if is(pos, b'Z') || is(pos, b'z') {
        offset = 0;
        pos += 1;
    } else if is(pos, b'+') || is(pos, b'-') {
        let sign = if is(pos, b'-') { -1 } else { 1 };
        let colon = n > pos + 3 && is(pos + 3, b':');
        let mut at = pos + 1;
        // `parseDigits`: an optional ':' first where `colon`, then two digits up to 59.
        let pair = |at: usize, first: bool| -> Option<(i64, usize)> {
            let at = if colon && !first {
                if !is(at, b':') {
                    return None;
                }
                at + 1
            } else {
                at
            };
            let v = digit(at)? * 10 + digit(at + 1)?;
            (v <= 59).then_some((v, at + 2))
        };
        let Some((h, next)) = pair(at, true) else { return Err(Stop::At(pos)) };
        at = next;
        let (mut m, mut s) = (0, 0);
        if let Some((v, next)) = pair(at, false) {
            m = v;
            at = next;
            if let Some((v, next)) = pair(at, false) {
                s = v;
                at = next;
            }
        }
        if h > 23 {
            return Err(Stop::Thrown("Value out of range: Hour[0-23], Minute[0-59], Second[0-59]"));
        }
        offset = sign * (h * 3600 + m * 60 + s);
        pos = at;
    } else {
        return Err(Stop::At(pos));
    }
    let mut days = 0;
    if hour == 24 && minute == 0 && second == 0 && nano == 0 {
        hour = 0;
        days = 1;
    } else if hour == 23 && minute == 59 && second == 60 {
        second = 59;
    }
    // `LocalDateTime.of(year % 10_000, ...)`, then `ZoneOffset.ofTotalSeconds`: either throwing stops the parse at 0.
    let y = year % 10_000;
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let month_days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=12).contains(&month)
        || !(1..=month_days).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
        || offset.abs() > 18 * 3600
    {
        return Err(Stop::At(0));
    }
    let epoch_day = days_from_civil(y, month as u32, day as u32) + days;
    let secs = epoch_day * 86_400 + hour * 3600 + minute * 60 + second - offset;
    let Some(eras) = (year / 10_000).checked_mul(146_097 * 25 * 86_400) else { return Err(Stop::At(0)) };
    Ok((secs.wrapping_add(eras), nano, pos))
}

#[cfg(test)]
mod tests {
    /// What `java.time.Instant.parse(s).toEpochMilli()` gave on JDK 27 for each: the millisecond, or the exception's
    /// message.
    #[test]
    fn parse_is_java_s() {
        let java: &[(&str, Result<i64, &str>)] = &[
            ("2024-01-01T10:00:00Z", Ok(1704103200000)),
            ("2024-01-01T10:00Z", Err("Text '2024-01-01T10:00Z' could not be parsed at index 16")),
            ("2024-01-01T10:00:00.5Z", Ok(1704103200500)),
            ("2024-01-01T10:00:00.Z", Ok(1704103200000)),
            ("2024-01-01t10:00:00z", Ok(1704103200000)),
            ("2024-01-01T24:00:00Z", Ok(1704153600000)),
            ("2024-01-01T23:59:60Z", Ok(1704153599000)),
            ("2024-02-30T00:00:00Z", Err("Text '2024-02-30T00:00:00Z' could not be parsed at index 0")),
            ("2024-13-01T00:00:00Z", Err("Text '2024-13-01T00:00:00Z' could not be parsed at index 0")),
            ("2024-01-01T25:00:00Z", Err("Text '2024-01-01T25:00:00Z' could not be parsed at index 0")),
            ("2024-01-01T10:00:00+01:00", Ok(1704099600000)),
            ("2024-01-01T10:00:00+01", Ok(1704099600000)),
            ("2024-01-01T10:00:00+0130", Ok(1704097800000)),
            ("2024-01-01T10:00:00+01:30:15", Ok(1704097785000)),
            ("2024-01-01T10:00:00-00:00", Ok(1704103200000)),
            (
                "2024-01-01T10:00:00.1234567891Z",
                Err("Text '2024-01-01T10:00:00.1234567891Z' could not be parsed at index 29"),
            ),
            (
                "2024-01-01T10:00:00Zjunk",
                Err("Text '2024-01-01T10:00:00Zjunk' could not be parsed, unparsed text found at index 20"),
            ),
            ("", Err("Text '' could not be parsed at index 0")),
            ("x", Err("Text 'x' could not be parsed at index 0")),
            ("2024", Err("Text '2024' could not be parsed at index 4")),
            ("2024-01-01", Err("Text '2024-01-01' could not be parsed at index 10")),
            ("2024-01-01T10:00:00", Err("Text '2024-01-01T10:00:00' could not be parsed at index 19")),
            ("12024-01-01T10:00:00Z", Err("Text '12024-01-01T10:00:00Z' could not be parsed at index 0")),
            ("+12024-01-01T10:00:00Z", Ok(317273623200000)),
            ("-0001-01-01T00:00:00Z", Ok(-62198755200000)),
            ("2024-1-01T10:00:00Z", Err("Text '2024-1-01T10:00:00Z' could not be parsed at index 5")),
            ("2024-01-01 10:00:00Z", Err("Text '2024-01-01 10:00:00Z' could not be parsed at index 10")),
            ("2024-01-01T10:00:00+19:00", Err("Text '2024-01-01T10:00:00+19:00' could not be parsed at index 0")),
            ("2024-01-01T10:00:00+18:00", Ok(1704038400000)),
            ("2024-01-01T10:60:00Z", Err("Text '2024-01-01T10:60:00Z' could not be parsed at index 0")),
            ("2024-01-01T10:00:61Z", Err("Text '2024-01-01T10:00:61Z' could not be parsed at index 0")),
            // Past Instant's range: the fields in the order one JDK 27 run wrote them.
            (
                "-1000000001-01-01T00:00:00Z",
                Err("Text '-1000000001-01-01T00:00:00Z' could not be parsed: Unable to obtain Instant from \
                     TemporalAccessor: {MilliOfSecond=0, InstantSeconds=-31557014198755200, MicroOfSecond=0, \
                     NanoOfSecond=0},ISO of type java.time.format.Parsed"),
            ),
            (
                "+1000000001-01-01T00:00:00.123456789Z",
                Err("Text '+1000000001-01-01T00:00:00.123456789Z' could not be parsed: Unable to obtain Instant \
                     from TemporalAccessor: {MilliOfSecond=123, InstantSeconds=31556889864403200, \
                     MicroOfSecond=123456, NanoOfSecond=123456789},ISO of type java.time.format.Parsed"),
            ),
        ];
        for (text, want) in java {
            assert_eq!(super::parse(text), want.map_err(str::to_string), "{text}");
        }
    }
}
