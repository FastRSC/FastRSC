//! The server's time zones against the JDK's: tests/vectors/ZoneVectors.java wrote zones.txt.gz from the Java the
//! server runs, every zone it lists with its transitions, its offsets both ways, the server's readings and the dates
//! content prints in it; each
//! line here is made again from the Rust server's own tzdb and compared. No host's zone data takes part.

use fastrsc_server::calendar::{self, Zone};
use fastrsc_server::tzdb::{self, TimeZone, ZoneRules};
use std::io::Read;

fn vectors() -> String {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/zones.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(file).unwrap_or_else(|e| panic!("{file}: {e}")))
        .read_to_string(&mut text)
        .expect("zones.txt.gz");
    text
}

/// The transitions after `from` and before `to`, epoch seconds, as `t` lines, with `info`'s offsets either side.
fn walk(out: &mut Vec<String>, rules: &ZoneRules, info: &tzdb::ZoneInfo, from: i64, to: i64) {
    let mut at = from;
    while let Some(t) = rules.next_transition(at).filter(|t| t.epoch_second < to) {
        let s = t.epoch_second;
        out.push(format!("t {s} {} {} {} {}", t.before, t.after, info.offset(s * 1000 - 1), info.offset(s * 1000)));
        at = s;
    }
}

/// Epoch seconds of 1 January of `year`, UTC.
fn year_start(year: i32) -> i64 {
    let y = i64::from(year) - 1;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + 306;
    (era * 146_097 + doe - 719_468) * 86_400
}

/// The server's readings at `millis` in `zone`, as an `f` line.
fn readings(zone: &Zone, millis: i64) -> String {
    let rules = (zone.rules)(millis);
    let legacy = (zone.legacy)(millis);
    let today = calendar::local_date(millis, rules);
    let june = calendar::iso_fields(millis, rules).month == 6;
    let p = calendar::calendar_fields(millis, legacy);
    let month = format!("{:04}-{:02}", p.year, p.month);
    format!(
        "f {millis}|{}|{june}|{}-{}-{}|{}|{month}-{:02}_{:02}.{:02}.{:02} |{month}",
        calendar::chat_stamp(millis, rules),
        today.year,
        today.month,
        today.day,
        calendar::date_format(millis, legacy),
        p.day,
        p.hour,
        p.minute,
        p.second,
    )
}

/// The dates content prints at `millis` in `zone`, as a `d` line: `Date.toString` and `DateFormat.format`.
fn dates(zone: &Zone, millis: i64) -> String {
    format!("d {millis}|{}|{}", calendar::date_string(millis, zone), calendar::date_time_short(millis, zone))
}

#[test]
fn the_zones_are_the_jdks() {
    const FAR_YEARS: [i32; 6] = [2101, 2500, 9999, 10000, 1_000_000, 292_278_993];
    let text = vectors();
    let mut java: Vec<&str> = Vec::new();
    let mut rust: Vec<String> = Vec::new();
    let mut lines = text.lines().peekable();
    let (mut zones, mut tzs, mut dated) = (0, 0, 0);
    while let Some(line) = lines.next() {
        java.push(line);
        let (kind, rest) = line.split_once(' ').expect("a line");
        match kind {
            "version" => rust.push(format!("version {}", tzdb::version())),
            "zone" => {
                zones += 1;
                let id = rest;
                rust.push(format!("zone {id}"));
                let rules = tzdb::region(id).expect("the zone's rules");
                let info = TimeZone::of(id).expect("the zone's TimeZone").info;
                let zone = Zone::of(id).expect("the zone");
                walk(&mut rust, &rules, &info, year_start(1850) - 1, year_start(2101));
                for y in FAR_YEARS {
                    walk(&mut rust, &rules, &info, year_start(y) - 1, year_start(y + 1));
                }
                // The instants the Java read at: its TimeZone's own table's, and the fixed ones.
                while let Some(next) = lines.peek().filter(|l| !l.starts_with("zone ") && !l.starts_with("tz ")) {
                    let next = *next;
                    lines.next();
                    java.push(next);
                    let at: i64 = next.split([' ', '|']).nth(1).and_then(|v| v.parse().ok()).expect("an instant");
                    match &next[..2] {
                        "t " => {}
                        "d " => {
                            dated += 1;
                            rust.push(dates(&zone, at));
                        }
                        "o " => rust.push(format!(
                            "o {at} {} {}",
                            i64::from(rules.offset(at.div_euclid(1000))) * 1000,
                            info.offset(at)
                        )),
                        _ => rust.push(readings(&zone, at)),
                    }
                }
            }
            "tz" => {
                tzs += 1;
                let (asked, _) = rest.split_once(' ').expect("a tz line");
                let id = if asked == "\"\"" { "" } else { asked };
                let tz = TimeZone::of(id);
                let zone = Zone::of(id);
                rust.push(format!(
                    "tz {asked} {} {}",
                    tz.as_ref().map_or("-", |t| t.id.as_str()),
                    tz.is_some() && zone.is_some()
                ));
                while let Some(next) = lines.peek().filter(|l| l.starts_with("f ") || l.starts_with("d ")) {
                    let next = *next;
                    lines.next();
                    java.push(next);
                    let at: i64 = next[2..].split('|').next().and_then(|v| v.parse().ok()).expect("an instant");
                    let read = if next.starts_with("d ") { dates } else { readings };
                    rust.push(zone.as_ref().map_or_else(|| "no zone".to_string(), |z| read(z, at)));
                }
            }
            other => panic!("no vector {other}"),
        }
    }
    assert_eq!(zones, tzdb::zone_ids().count(), "every zone the tzdb lists");
    assert_eq!(zones, 604);
    assert!(tzs > 30, "the TimeZone ids past the zones");
    assert!(java.len() > 130_000, "the vectors are all there");
    assert!(dated > 160_000, "the zones' dates are all there");
    let wrong: Vec<String> = java
        .iter()
        .zip(&rust)
        .filter(|(j, r)| *j != *r)
        .take(40)
        .map(|(j, r)| format!("java: {j}\nrust: {r}"))
        .collect();
    assert_eq!(java.len(), rust.len(), "as many lines\n{}", wrong.join("\n"));
    assert!(wrong.is_empty(), "lines differ:\n{}", wrong.join("\n"));
}
