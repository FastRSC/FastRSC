//! The host's zone offsets, the calendar's day and text, and the login history's figures against the Java the
//! server runs: tests/vectors/SeamVectors.java wrote seams.txt from it, and each line here is made again and compared.

use fastrsc_server::calendar;
use fastrsc_server::host::local_time;
use fastrsc_server::persist::login_history;

const VECTORS: &str = include_str!("vectors/seams.txt");

/// 2100-12-31T23:59:59.999Z, the last instant `sun.util.calendar.ZoneInfo`'s transition table holds.
const TABLE_END_MS: i64 = 4_133_980_799_999;

fn hex(s: &str) -> String {
    if s.is_empty() { "-".to_string() } else { s.bytes().map(|b| format!("{b:02x}")).collect() }
}

fn unhex(h: &str) -> String {
    if h == "-" {
        return String::new();
    }
    let bytes: Vec<u8> = (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex")).collect();
    String::from_utf8(bytes).expect("UTF-8")
}

#[test]
fn the_seams_are_the_javas() {
    let mut zones = std::collections::HashMap::new();
    let (mut lines, mut wrong, mut past_table) = (0, Vec::new(), 0);
    for line in VECTORS.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        let made = match t[0] {
            "offset" => {
                let zone =
                    zones.entry(t[1].to_string()).or_insert_with(|| local_time::zone(Some(t[1])).expect("the zone"));
                let at: i64 = t[2].parse().expect("an instant");
                // Past ZoneInfo's table (2100) a zone with daylight saving is a SimpleTimeZone of its last rules,
                // which caches a year across calls: SeamVectors.java asks one TimeZone throughout, where the server
                // formats with a fresh one each time (zones.rs holds those), so the rules' offset alone is held.
                let legacy = if at > TABLE_END_MS {
                    past_table += 1;
                    t[4].to_string()
                } else {
                    (zone.legacy)(at).to_string()
                };
                format!("offset {} {at} {} {legacy}", t[1], (zone.rules)(at))
            }
            "date" => {
                let (offset, at): (i64, i64) = (t[1].parse().expect("an offset"), t[2].parse().expect("an instant"));
                let d = calendar::local_date(at, offset);
                format!("date {offset} {at} {} {} {} {}", d.year, d.month, d.day, calendar::date_format(at, offset))
            }
            "total" => {
                let levels: Vec<i32> = if t[1] == "-" {
                    Vec::new()
                } else {
                    t[1].split(',').map(|v| v.parse().expect("a level")).collect()
                };
                format!("total {} {}", t[1], login_history::total(&levels))
            }
            "cut" => format!("cut {} {}", t[1], hex(&login_history::cut(&unhex(t[1])))),
            other => panic!("no vector {other}"),
        };
        lines += 1;
        if made != line {
            wrong.push(format!("java: {line}\nrust: {made}"));
        }
    }
    assert!(lines > 1000, "the vectors are all there");
    assert_eq!(past_table, 285, "the offsets past ZoneInfo's table whose legacy answer is not held");
    assert!(wrong.is_empty(), "{} of {lines} lines differ:\n{}", wrong.len(), wrong.join("\n"));
}
