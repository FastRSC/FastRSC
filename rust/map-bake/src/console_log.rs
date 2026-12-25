//! The bakes' console log: map2d's `logback.xml`, which the map bake's and the realm bake's mains run under, each line
//! on standard output as `%d{HH:mm:ss.SSS} %-5level %logger{36} - %msg%n` in the host's zone, the root logger at
//! `INFO`. [`install`] makes it game-data's (and so nav's) log sink.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use fastrsc_game_data::log::{self, Level};
use fastrsc_server::calendar::{self, Zone};
use fastrsc_server::host::local_time;

/// `%logger{36}`.
const LOGGER_WIDTH: usize = 36;

/// Sends game-data's and nav's lines to standard output from now on; false when a sink was named already.
pub fn install() -> bool {
    // The host's zone, as the JVM reads its default one; UTC where the JDK has no rules for it.
    let zone: Option<Zone> = local_time::zone(None).ok();
    log::set_sink(Box::new(move |level, logger, msg| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let offset = zone.as_ref().map_or(0, |z| (z.rules)(now));
        let line = format_line(now, offset, level, logger, msg);
        let _ = std::io::stdout().lock().write_all(line.as_bytes());
    }))
}

/// One line as the pattern writes it, at epoch ms `now` and zone offset `offset` ms.
pub fn format_line(now: i64, offset: i64, level: Level, logger: &str, msg: &str) -> String {
    let t = calendar::iso_fields(now, offset);
    let level = match level {
        Level::Info => "INFO ",
        Level::Warn => "WARN ",
        Level::Error => "ERROR",
    };
    format!(
        "{:02}:{:02}:{:02}.{:03} {level} {} - {msg}\n",
        t.hour,
        t.minute,
        t.second,
        now.rem_euclid(1000),
        abbreviate(logger, LOGGER_WIDTH)
    )
}

/// `%logger{n}`: logback's `TargetLengthBasedClassNameAbbreviator.abbreviate`. A name shorter than `n` stays whole;
/// else its packages, left to right, are each cut to their first character, checked at each dot, until as many
/// characters are cut as the name is over `n`. The first package is cut before any check, so a name of exactly `n`
/// loses it.
pub fn abbreviate(name: &str, n: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    let in_len = chars.len();
    if in_len < n {
        return name.to_string();
    }
    let Some(right_most_dot) = chars.iter().rposition(|&c| c == '.') else {
        return name.to_string();
    };
    let last_segment_len = in_len - right_most_dot;
    let left_target = (n as i64 - last_segment_len as i64).max(0);
    let max_possible_trim = (in_len - last_segment_len) as i64 - left_target;
    let mut out = String::with_capacity(in_len);
    let mut trimmed = 0i64;
    let mut in_dot_state = true;
    let mut i = 0;
    while i < right_most_dot {
        let c = chars[i];
        if c == '.' {
            if trimmed >= max_possible_trim {
                break;
            }
            out.push(c);
            in_dot_state = true;
        } else if in_dot_state {
            out.push(c);
            in_dot_state = false;
        } else {
            trimmed += 1;
        }
        i += 1;
    }
    out.extend(&chars[i..]);
    out
}

#[cfg(test)]
mod tests {
    use super::abbreviate;

    #[test]
    fn names_shorter_than_the_width_stay_whole() {
        assert_eq!("openrsc.gamedata.ServerData", abbreviate("openrsc.gamedata.ServerData", 36));
    }

    #[test]
    fn packages_are_cut_left_to_right_until_the_name_fits() {
        assert_eq!(
            "o.n.t.spec.SomeLongClassNameHere",
            abbreviate("openrsc.nav.transports.spec.SomeLongClassNameHere", 36)
        );
    }

    #[test]
    fn a_name_of_exactly_the_width_loses_its_first_package() {
        assert_eq!("o.nav.transports.AllTransports", abbreviate("openrsc.nav.transports.AllTransports", 36));
    }
}
