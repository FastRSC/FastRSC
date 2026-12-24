//! The time zones the server reads its calendar in, as the JDK it runs on holds them: tzdb.txt is the JDK's tzdb
//! (`lib/tzdb.dat`, its version first), written out by TzdbTable.java, and read here as `java.time` reads it
//! (`ZoneId`, [`ZoneRules`]) and as `java.util.TimeZone` does ([`ZoneInfo`]). No host's zone data is read.

mod info;
mod rules;

pub use info::ZoneInfo;
pub use rules::{Rule, Transition, ZoneRules};

const TABLE: &str = include_str!("tzdb.txt");

/// The tzdb's version, `ZoneRulesProvider.getVersions`' last.
pub fn version() -> &'static str {
    lines("version").next().map_or("", |l| l.trim())
}

/// `ZoneId.getAvailableZoneIds()`, sorted.
pub fn zone_ids() -> impl Iterator<Item = &'static str> {
    lines("zone").filter_map(|l| l.split(' ').next())
}

/// The table's lines of a kind, less the kind.
fn lines(kind: &'static str) -> impl Iterator<Item = &'static str> {
    TABLE.lines().filter_map(move |l| l.strip_prefix(kind).and_then(|l| l.strip_prefix(' ')))
}

/// The second field of the line of a kind whose first is `key`.
fn lookup(kind: &'static str, key: &str) -> Option<&'static str> {
    lines(kind).find_map(|l| l.split_once(' ').filter(|(k, _)| *k == key).map(|(_, v)| v))
}

/// Whether `id` is one of `ZoneId.SHORT_IDS`' keys.
pub fn is_short_id(id: &str) -> bool {
    lookup("short", id).is_some()
}

/// The rules of a region the tzdb holds (`ZoneRulesProvider.getRules`); none for an id it does not.
pub fn region(id: &str) -> Option<ZoneRules> {
    let index: usize = lookup("zone", id)?.parse().ok()?;
    let line = lines("rules").nth(index)?;
    let f: Vec<&str> = line.split(' ').collect();
    let longs = |s: &str| -> Vec<i64> {
        if s == "-" { Vec::new() } else { s.split(',').map(|v| v.parse().expect("tzdb.txt's instants")).collect() }
    };
    let ints = |s: &str| -> Vec<i32> { s.split(',').map(|v| v.parse().expect("tzdb.txt's offsets")).collect() };
    let last_rules = if f[4] == "-" {
        Vec::new()
    } else {
        f[4].split(';')
            .map(|r| {
                let v = ints(r);
                Rule {
                    month: v[0] as u32,
                    dom: v[1],
                    dow: v[2] as u32,
                    second_of_day: v[3],
                    end_of_day: v[4] == 1,
                    definition: v[5] as u8,
                    standard: v[6],
                    before: v[7],
                    after: v[8],
                }
            })
            .collect()
    };
    Some(ZoneRules {
        standard_transitions: longs(f[0]),
        standard_offsets: ints(f[1]),
        savings_instant_transitions: longs(f[2]),
        wall_offsets: ints(f[3]),
        last_rules,
    })
}

/// `ZoneId.of(id)`'s rules: an offset ("Z", "+hh:mm", "GMT+hh", "UTC", ...) or a region; none where it throws.
pub fn zone_id(id: &str) -> Option<ZoneRules> {
    if id.len() <= 1 || id.starts_with('+') || id.starts_with('-') {
        return zone_offset(id).map(ZoneRules::fixed);
    }
    let prefix = if id.starts_with("UTC") || id.starts_with("GMT") {
        3
    } else if id.starts_with("UT") {
        2
    } else {
        return region(id);
    };
    if id.len() == prefix {
        return Some(ZoneRules::fixed(0));
    }
    if !id[prefix..].starts_with(['+', '-']) {
        return region(id);
    }
    zone_offset(&id[prefix..]).map(ZoneRules::fixed)
}

/// `ZoneOffset.of(id)`'s total seconds: "Z", or +h, +hh, +hh:mm, +hhmm, +hh:mm:ss, +hhmmss; none where it throws.
fn zone_offset(id: &str) -> Option<i32> {
    if id == "Z" {
        return Some(0);
    }
    let id = id.as_bytes();
    let padded;
    let id = if id.len() == 2 {
        padded = [id[0], b'0', id[1]];
        &padded[..]
    } else {
        id
    };
    let number = |pos: usize, colon: bool| -> Option<i32> {
        if colon && id[pos - 1] != b':' {
            return None;
        }
        let (a, b) = (id[pos], id[pos + 1]);
        (a.is_ascii_digit() && b.is_ascii_digit()).then(|| i32::from(a - b'0') * 10 + i32::from(b - b'0'))
    };
    let (hours, minutes, seconds) = match id.len() {
        3 => (number(1, false)?, 0, 0),
        5 => (number(1, false)?, number(3, false)?, 0),
        6 => (number(1, false)?, number(4, true)?, 0),
        7 => (number(1, false)?, number(3, false)?, number(5, false)?),
        9 => (number(1, false)?, number(4, true)?, number(7, true)?),
        _ => return None,
    };
    let sign = match id[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    if hours > 18 || minutes > 59 || seconds > 59 || (hours == 18 && (minutes | seconds) != 0) {
        return None;
    }
    Some(sign * (hours * 3600 + minutes * 60 + seconds))
}

/// A `java.util.TimeZone` as `TimeZone.getTimeZone(id, false)` makes it: its id, normalised for a custom one, and
/// its `ZoneInfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeZone {
    pub id: String,
    pub info: ZoneInfo,
}

impl TimeZone {
    /// `TimeZone.getTimeZone(id, false)`: a region or an alias the JDK's `ZoneInfoFile` holds (the tzdb's links it
    /// keeps apart and `ZoneId.SHORT_IDS`), else a custom "GMT+hh:mm"; none for anything else.
    pub fn of(id: &str) -> Option<TimeZone> {
        if let Some(info) = zone_info(id) {
            return Some(TimeZone { id: id.to_string(), info });
        }
        custom(id)
    }

    /// `getDisplayName(daylight, SHORT, Locale.US)`: the table's name of a region or an alias, a custom zone's id.
    pub fn short_name(&self, daylight: bool) -> &str {
        match lookup("name", &self.id).and_then(|names| names.split_once(' ')) {
            Some((standard, daylight_name)) => {
                if daylight {
                    daylight_name
                } else {
                    standard
                }
            }
            None => &self.id,
        }
    }

    /// `toZoneId()`'s rules, which `ZoneId.systemDefault()` reads: `ZoneId.of(id, ZoneId.SHORT_IDS)`.
    pub fn to_zone_id(&self) -> Option<ZoneRules> {
        zone_id(lookup("short", &self.id).unwrap_or(&self.id))
    }
}

/// `ZoneInfoFile.getZoneInfo0(id)`: the alias's region, found by a binary search of its regions in their order.
fn zone_info(id: &str) -> Option<ZoneInfo> {
    let zid = lookup("alias", id).unwrap_or(id);
    let regions: Vec<&str> = lines("search").next()?.split(' ').collect();
    regions.binary_search(&zid).ok()?;
    Some(ZoneInfo::of(zid, &region(zid)?))
}

/// `TimeZone.parseCustomTimeZone(id)`: "GMT" and a sign, then hours, hours and minutes or hours, minutes and
/// seconds, as "GMT+hh:mm" or "GMT+hh:mm:ss".
fn custom(id: &str) -> Option<TimeZone> {
    if id.encode_utf16().count() < 5 || !id.starts_with("GMT") {
        return None;
    }
    let mut chars = id[3..].chars();
    let negative = match chars.next()? {
        '-' => true,
        '+' => false,
        _ => return None,
    };
    let (mut hours, mut minutes, mut num, mut count_delim, mut len) = (0, 0, 0, 0, 0);
    for c in chars {
        if c == ':' {
            if count_delim > 1 || len == 0 || len > 2 {
                return None;
            }
            if count_delim == 0 {
                hours = num;
            } else {
                minutes = num;
            }
            count_delim += 1;
            num = 0;
            len = 0;
            continue;
        }
        let digit = c.to_digit(10).filter(|_| c.is_ascii_digit())?;
        num = num * 10 + digit as i32;
        len += 1;
        if len > 9 {
            // Java's int overflows past nine digits; no such id passes the checks below either way.
            return None;
        }
    }
    match count_delim {
        0 if len <= 2 => {
            hours = num;
            num = 0;
        }
        0 if len <= 4 => {
            hours = num / 100;
            minutes = num % 100;
            num = 0;
        }
        0 => return None,
        1 if len == 2 => {
            minutes = num;
            num = 0;
        }
        1 => return None,
        _ if len != 2 => return None,
        _ => {}
    }
    if hours > 23 || minutes > 59 || num > 59 {
        return None;
    }
    let offset = (hours * 3600 + minutes * 60 + num) * 1000;
    if offset == 0 {
        let info = zone_info("GMT")?;
        return Some(TimeZone { id: if negative { "GMT-00:00" } else { "GMT+00:00" }.to_string(), info });
    }
    let offset = if negative { -offset } else { offset };
    Some(TimeZone { id: custom_id(offset), info: ZoneInfo::fixed(offset) })
}

/// `ZoneInfoFile.toCustomID`: "GMT+hh:mm", with ":ss" where the offset has seconds.
pub fn custom_id(gmt_offset: i32) -> String {
    let offset = gmt_offset / 1000;
    let sign = if offset >= 0 { '+' } else { '-' };
    let offset = offset.abs();
    let (hh, mm, ss) = (offset / 3600, (offset % 3600) / 60, offset % 60);
    let mut id = format!("GMT{sign}{hh:02}:{mm:02}");
    if ss != 0 {
        id.push_str(&format!(":{ss:02}"));
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_zone_reads() {
        assert!(!version().is_empty());
        let mut n = 0;
        for id in zone_ids() {
            let rules = region(id).expect("a zone's rules");
            let tz = TimeZone::of(id).expect("a zone's TimeZone");
            assert!(tz.info.last_rule_holds(), "{id}'s last rule makes a SimpleTimeZone");
            assert_eq!(tz.to_zone_id().as_ref(), Some(&rules), "{id}");
            n += 1;
        }
        assert_eq!(n, 604);
    }

    #[test]
    fn custom_ids_are_the_jdks() {
        assert_eq!(TimeZone::of("GMT+3").map(|t| t.id), Some("GMT+03:00".to_string()));
        assert_eq!(TimeZone::of("GMT-0130").map(|t| t.id), Some("GMT-01:30".to_string()));
        assert_eq!(TimeZone::of("GMT+1:02:03").map(|t| t.id), Some("GMT+01:02:03".to_string()));
        assert_eq!(TimeZone::of("GMT-0").map(|t| t.id), Some("GMT-00:00".to_string()));
        assert_eq!(TimeZone::of("GMT+24"), None);
        assert_eq!(TimeZone::of("Bogus/Zone"), None);
        assert_eq!(zone_id("GMT+01:02:03"), Some(ZoneRules::fixed(3723)));
    }

    #[test]
    fn names_are_the_jdks() {
        let name = |id: &str, daylight| TimeZone::of(id).map(|t| t.short_name(daylight).to_string());
        assert_eq!(name("Europe/Amsterdam", false).as_deref(), Some("CET"));
        assert_eq!(name("US/Eastern", true).as_deref(), Some("EDT"));
        assert_eq!(name("America/Sao_Paulo", true).as_deref(), Some("GMT-02:00"));
        assert_eq!(name("GMT+5", true).as_deref(), Some("GMT+05:00"));
        assert_eq!(name("GMT-0", false).as_deref(), Some("GMT-00:00"));
        assert_eq!(lines("name").count(), 632, "every region and alias named");
    }
}
