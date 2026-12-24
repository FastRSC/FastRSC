//! The C library's local offset from UTC, as glibc's `localtime_r` gives it (`tm_gmtoff`), for the JDK's
//! `getGMTOffsetID` (TimeZone_md.c), which names a system zone the JDK's tzdb lacks by it. glibc's `tzset`: `TZ`,
//! less a leading ':', names a zone file, under `TZDIR` or /usr/share/zoneinfo where relative; else it is a POSIX TZ
//! string; unset, /etc/localtime; "" is UTC ("Universal"); anything that neither reads nor parses, UTC. A zone
//! file's times past its last transition follow its footer's TZ string. A rule-less DST takes the US rules glibc
//! falls back on; glibc takes a `posixrules` file's in their place where one is installed, which hold the same US
//! rules (America/New_York). Leap seconds (the "right/" zones) are not counted.

use std::path::{Path, PathBuf};

const SECS_PER_DAY: i64 = 86_400;

/// `getGMTOffsetID` with `tz` the `TZ` variable (none unset) at `now`, in seconds since the epoch: "GMT" where the
/// local time's hour and minute are UTC's, else "GMT±hh:mm" from `strftime("%z")`.
pub fn gmt_offset_id(tz: Option<&str>, now: i64) -> String {
    let offset = offset(tz, now);
    let (local, gmt) = ((now + offset).rem_euclid(SECS_PER_DAY), now.rem_euclid(SECS_PER_DAY));
    if local / 3600 == gmt / 3600 && local / 60 % 60 == gmt / 60 % 60 {
        return "GMT".to_string();
    }
    let sign = if offset < 0 { '-' } else { '+' };
    let minutes = offset.abs() / 60;
    format!("GMT{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}

/// `tm_gmtoff` at `now` with `tz` the `TZ` variable: seconds east of UTC.
pub fn offset(tz: Option<&str>, now: i64) -> i64 {
    let spec = match tz {
        None => "/etc/localtime",
        Some("") => "Universal",
        Some(tz) => tz.strip_prefix(':').unwrap_or(tz),
    };
    if let Some(file) = std::fs::read(file_path(spec)).ok().and_then(|b| ZoneFile::parse(&b)) {
        return file.offset(now);
    }
    if spec.is_empty() || spec == "/etc/localtime" {
        return 0;
    }
    Rules::parse(spec).map_or(0, |r| r.offset(now))
}

fn file_path(spec: &str) -> PathBuf {
    if spec.starts_with('/') {
        return PathBuf::from(spec);
    }
    let dir = std::env::var("TZDIR").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/share/zoneinfo".into());
    Path::new(&dir).join(spec)
}

/// A TZif file: its transitions, each one's type, the types' offsets and DST flags, and its footer's rules.
struct ZoneFile {
    transitions: Vec<i64>,
    type_of: Vec<u8>,
    types: Vec<(i64, bool)>,
    footer: Option<Rules>,
}

impl ZoneFile {
    /// The 64-bit data of a version 2 or later file, else the 32-bit data of a version 1 one.
    fn parse(b: &[u8]) -> Option<ZoneFile> {
        let (counts, data) = header(b)?;
        if b[4] < b'2' {
            return Self::data(&b[data..], counts, 4).map(|(f, _)| f);
        }
        let (_, skip) = Self::data(&b[data..], counts, 4)?;
        let second = data + skip;
        let (counts, data) = header(b.get(second..)?)?;
        let (mut file, used) = Self::data(&b[second + data..], counts, 8)?;
        let footer = &b[second + data + used..];
        if footer.first() == Some(&b'\n')
            && let Some(end) = footer[1..].iter().position(|&c| c == b'\n')
            && end > 0
        {
            file.footer = std::str::from_utf8(&footer[1..1 + end]).ok().and_then(Rules::parse);
        }
        Some(file)
    }

    /// The data after a header of `counts`, times `width` bytes wide; and the bytes it took.
    fn data(b: &[u8], [isut, isstd, leap, time, types, chars]: [usize; 6], width: usize) -> Option<(ZoneFile, usize)> {
        let len = time * width + time + types * 6 + chars + leap * (width + 4) + isstd + isut;
        if b.len() < len || types == 0 {
            return None;
        }
        let transitions = (0..time)
            .map(|i| {
                let at = &b[i * width..(i + 1) * width];
                if width == 8 {
                    i64::from_be_bytes(at.try_into().expect("eight bytes"))
                } else {
                    i64::from(i32::from_be_bytes(at.try_into().expect("four bytes")))
                }
            })
            .collect();
        let type_of = b[time * width..time * width + time].to_vec();
        if type_of.iter().any(|&t| usize::from(t) >= types) {
            return None;
        }
        let at = time * width + time;
        let types = (0..types)
            .map(|i| {
                let t = &b[at + i * 6..at + i * 6 + 6];
                (i64::from(i32::from_be_bytes([t[0], t[1], t[2], t[3]])), t[4] != 0)
            })
            .collect();
        Some((ZoneFile { transitions, type_of, types, footer: None }, len))
    }

    /// `__tzfile_compute`: before the first transition, the first type that is not DST; past the last, the
    /// footer's rules where there are; else the type of the last transition at or before `now`.
    fn offset(&self, now: i64) -> i64 {
        if self.transitions.first().is_none_or(|&first| now < first) {
            return self.types.iter().find(|t| !t.1).unwrap_or(&self.types[0]).0;
        }
        if now >= *self.transitions.last().expect("a transition")
            && let Some(rules) = &self.footer
        {
            return rules.offset(now);
        }
        let i = self.transitions.partition_point(|&t| t <= now);
        self.types[usize::from(self.type_of[i - 1])].0
    }
}

/// A TZif header's counts, and where its data starts.
fn header(b: &[u8]) -> Option<([usize; 6], usize)> {
    if b.len() < 44 || &b[..4] != b"TZif" {
        return None;
    }
    let count = |i: usize| u32::from_be_bytes(b[20 + i * 4..24 + i * 4].try_into().expect("four bytes")) as usize;
    Some(([count(0), count(1), count(2), count(3), count(4), count(5)], 44))
}

/// When a POSIX rule's change falls in a year.
#[derive(Clone, Copy)]
enum Day {
    /// `Jn`: day n of 365, February 29 never counted.
    J1(i64),
    /// `n`: day n from 0, February 29 counted.
    J0(i64),
    /// `Mm.n.d`: the n-th (5 the last) weekday d of month m.
    M { m: i64, n: i64, d: i64 },
}

/// A POSIX TZ string's standard and DST time: each one's offset east of UTC, and when each begins.
struct Rules {
    offsets: [i64; 2],
    changes: [(Day, i64); 2],
}

impl Rules {
    /// `__tzset_parse_tz`: none where the standard time's name or offset does not parse, which leaves UTC.
    fn parse(tz: &str) -> Option<Rules> {
        let b = tz.as_bytes();
        let mut at = name(b, 0)?;
        let std = parse_offset(b, &mut at)?;
        let mut rules = Rules {
            offsets: [std, std],
            changes: [(Day::M { m: 3, n: 2, d: 0 }, 7200), (Day::M { m: 11, n: 1, d: 0 }, 7200)],
        };
        if at == b.len() {
            return Some(rules);
        }
        let Some(after) = name(b, at) else { return Some(rules) };
        at = after;
        rules.offsets[1] = parse_offset(b, &mut at).unwrap_or(std + 3600);
        let mut first = rules.changes[0];
        if rule(b, &mut at, &mut first, 0) {
            rules.changes[0] = first;
            let mut second = rules.changes[1];
            if rule(b, &mut at, &mut second, 1) {
                rules.changes[1] = second;
            }
        }
        Some(rules)
    }

    /// `__tz_compute`: DST between this year's two changes, the end before the start in the southern hemisphere.
    fn offset(&self, now: i64) -> i64 {
        if self.offsets[0] == self.offsets[1] {
            return self.offsets[0];
        }
        let year = crate::calendar::gregorian(now.div_euclid(SECS_PER_DAY)).year;
        let start = change(self.changes[0], self.offsets[0], year);
        let end = change(self.changes[1], self.offsets[1], year);
        let dst = if start > end { now < end || now >= start } else { now >= start && now < end };
        self.offsets[usize::from(dst)]
    }
}

/// `parse_tzname`: a name of three letters or more, or one in angle brackets; the index past it.
fn name(b: &[u8], at: usize) -> Option<usize> {
    if b.get(at) == Some(&b'<') {
        let len = b[at + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'+' || **c == b'-').count();
        return (len >= 3 && b.get(at + 1 + len) == Some(&b'>')).then_some(at + 2 + len);
    }
    let len = b[at..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
    (len >= 3).then_some(at + len)
}

/// `%hu%n:%hu%n:%hu%n` from `at`: up to three numbers, and the index past the last.
fn hms(b: &[u8], at: usize) -> Option<([i64; 3], usize)> {
    let mut v = [0i64; 3];
    let mut pos = at;
    let mut end = None;
    for (i, slot) in v.iter_mut().enumerate() {
        if i > 0 {
            if b.get(pos) != Some(&b':') {
                break;
            }
            pos += 1;
        }
        let len = b[pos.min(b.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
        if len == 0 {
            break;
        }
        *slot = std::str::from_utf8(&b[pos..pos + len]).ok()?.parse::<i64>().ok()? % 65_536;
        pos += len;
        end = Some(pos);
    }
    end.map(|e| (v, e))
}

/// `parse_offset`: a sign and hh[:mm[:ss]], west of UTC with no sign or '+'; east of UTC returned.
fn parse_offset(b: &[u8], at: &mut usize) -> Option<i64> {
    let c = *b.get(*at)?;
    if c != b'+' && c != b'-' && !c.is_ascii_digit() {
        return None;
    }
    let sign = if c == b'-' { 1 } else { -1 };
    if c == b'+' || c == b'-' {
        *at += 1;
    }
    let ([h, m, s], end) = hms(b, *at)?;
    *at = end;
    Some(sign * (s.min(59) + m.min(59) * 60 + h.min(24) * 3600))
}

/// `parse_rule`: ",date[/time]" into `into`; false where it does not parse.
fn rule(b: &[u8], at: &mut usize, into: &mut (Day, i64), which: usize) -> bool {
    if b.get(*at) == Some(&b',') {
        *at += 1;
    }
    let day = match b.get(*at) {
        Some(b'J') | Some(b'0'..=b'9') => {
            let julian = b[*at] == b'J';
            let from = *at + usize::from(julian);
            let len = b[from.min(b.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
            let Some(d) = std::str::from_utf8(&b[from..from + len]).ok().and_then(|s| s.parse::<i64>().ok()) else {
                return false;
            };
            if d > 365 || julian && d == 0 {
                return false;
            }
            *at = from + len;
            if julian { Day::J1(d) } else { Day::J0(d) }
        }
        Some(b'M') => {
            let mut v = [0i64; 3];
            let mut pos = *at + 1;
            for (i, slot) in v.iter_mut().enumerate() {
                if i > 0 {
                    if b.get(pos) != Some(&b'.') {
                        return false;
                    }
                    pos += 1;
                }
                let len = b[pos.min(b.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
                let Some(n) = std::str::from_utf8(&b[pos..pos + len]).ok().and_then(|s| s.parse::<i64>().ok()) else {
                    return false;
                };
                *slot = n;
                pos += len;
            }
            let [m, n, d] = v;
            if !(1..=12).contains(&m) || !(1..=5).contains(&n) || d > 6 {
                return false;
            }
            *at = pos;
            Day::M { m, n, d }
        }
        None => {
            if which == 0 {
                Day::M { m: 3, n: 2, d: 0 }
            } else {
                Day::M { m: 11, n: 1, d: 0 }
            }
        }
        Some(_) => return false,
    };
    let mut secs = 7200;
    match b.get(*at) {
        None | Some(b',') => {}
        Some(b'/') => {
            *at += 1;
            if *at == b.len() {
                return false;
            }
            let negative = b[*at] == b'-';
            *at += usize::from(negative);
            let ([h, m, s], end) = hms(b, *at).unwrap_or(([2, 0, 0], *at));
            *at = end;
            secs = if negative { -1 } else { 1 } * ((60 * h + m) * 60 + s);
        }
        Some(_) => return false,
    }
    *into = (day, secs);
    true
}

fn leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// `compute_change`: when the rule's change comes in `year`, in seconds since the epoch, its time of day in the
/// time it changes from, `offset` east.
fn change((day, secs): (Day, i64), offset: i64, year: i64) -> i64 {
    let mut t = if year > 1970 {
        ((year - 1970) * 365 + ((year - 1) / 4 - 1970 / 4) - ((year - 1) / 100 - 1970 / 100)
            + ((year - 1) / 400 - 1970 / 400))
            * SECS_PER_DAY
    } else {
        0
    };
    const MON_YDAY: [[i64; 13]; 2] = [
        [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334, 365],
        [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335, 366],
    ];
    match day {
        Day::J1(d) => {
            t += (d - 1) * SECS_PER_DAY;
            if d >= 60 && leap(year) {
                t += SECS_PER_DAY;
            }
        }
        Day::J0(d) => t += d * SECS_PER_DAY,
        Day::M { m, n, d } => {
            let yday = &MON_YDAY[usize::from(leap(year))];
            let m = m as usize;
            t += yday[m - 1] * SECS_PER_DAY;
            // Zeller's congruence: the weekday of the month's first day.
            let m1 = (m as i64 + 9) % 12 + 1;
            let yy0 = if m <= 2 { year - 1 } else { year };
            let (yy1, yy2) = (yy0 / 100, yy0 % 100);
            let mut dow = ((26 * m1 - 2) / 10 + 1 + yy2 + yy2 / 4 + yy1 / 4 - 2 * yy1) % 7;
            if dow < 0 {
                dow += 7;
            }
            let mut day = d - dow;
            if day < 0 {
                day += 7;
            }
            for _ in 1..n {
                if day + 7 >= yday[m] - yday[m - 1] {
                    break;
                }
                day += 7;
            }
            t += day * SECS_PER_DAY;
        }
    }
    t - offset + secs
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINTER: i64 = 1_766_577_600; // 2025-12-24T12:00:00Z
    const SUMMER: i64 = 1_751_371_200; // 2025-07-01T12:00:00Z

    /// What JDK 27's `TimeZone.getDefault().getID()` was with `TZ` each of these, a December day.
    #[test]
    fn the_offset_ids_are_the_jdks() {
        for (tz, id) in [
            ("XYZ-3", "GMT+03:00"),
            ("<+0530>-5:30", "GMT+05:30"),
            ("Foo/Bar", "GMT"),
            ("ABC5DEF,M3.2.0,M11.1.0", "GMT-05:00"),
            ("ABC-10DEF,M10.1.0,M4.1.0/3", "GMT+11:00"),
            ("ABC+3:30", "GMT-03:30"),
            ("ABC5DEF", "GMT-05:00"),
            (":Foo", "GMT"),
            ("Asia/Nowhere", "GMT"),
        ] {
            assert_eq!(gmt_offset_id(Some(tz), WINTER), id, "{tz}");
        }
    }

    #[test]
    fn a_posix_rule_s_dst_is_kept_in_its_hemisphere() {
        assert_eq!(gmt_offset_id(Some("ABC5DEF,M3.2.0,M11.1.0"), SUMMER), "GMT-04:00");
        assert_eq!(gmt_offset_id(Some("ABC5DEF"), SUMMER), "GMT-04:00");
        assert_eq!(gmt_offset_id(Some("ABC-10DEF,M10.1.0,M4.1.0/3"), SUMMER), "GMT+10:00");
        // 2025-03-09 is the second Sunday of March: DST from 02:00 standard time, 07:00 UTC.
        assert_eq!(offset(Some("ABC5DEF,M3.2.0,M11.1.0"), 1_741_503_599), -5 * 3600);
        assert_eq!(offset(Some("ABC5DEF,M3.2.0,M11.1.0"), 1_741_503_600), -4 * 3600);
    }

    #[test]
    fn a_zone_file_is_read_with_its_footer() {
        if !Path::new("/usr/share/zoneinfo/Asia/Kolkata").exists() {
            return;
        }
        assert_eq!(gmt_offset_id(Some("/usr/share/zoneinfo/Asia/Kolkata"), WINTER), "GMT+05:30");
        assert_eq!(offset(Some("America/New_York"), SUMMER), -4 * 3600);
        assert_eq!(offset(Some("America/New_York"), WINTER), -5 * 3600);
        assert_eq!(offset(Some("America/New_York"), 4_102_444_800 + 180 * SECS_PER_DAY), -4 * 3600);
    }
}
