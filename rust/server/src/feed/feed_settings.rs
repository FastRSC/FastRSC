//! A world's feed of its whole state (`FeedSettings`), read in the world's process by the map
//! (docs/2026-11-24-world-map.md §7.3). It runs where the process serves the fastrsc WebSocket endpoint
//! (`fastrsc_websocket`), or where `world_feed` is `on`.

use fastrsc_java::{number, string};
use fastrsc_world::config::{ConfSettings, ConfigException};

/// The most players one reader of the feed watches.
pub const WATCH_MAX: i32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeedSettings {
    /// `world_feed`: `on` runs the feed though nothing in the process may read it, as a replay does to show that it
    /// changes no byte; `off`, the default, leaves it to `fastrsc_websocket`.
    pub on: bool,
    /// `world_feed_interval`: a sample every this many ticks, 1 unless set.
    pub interval: i32,
    /// `world_feed_watch`: a reader in the process reads the feed throughout and watches the details of the players
    /// at indexes 0 to this less one, as a replay does to show that copying them changes no byte; 0, the default, for
    /// none. At most [`WATCH_MAX`].
    pub watch: i32,
}

impl FeedSettings {
    /// The world's feed settings.
    pub fn read(raw: &ConfSettings) -> Result<FeedSettings, ConfigException> {
        let feed = raw.get("world_feed").map(string::trim).unwrap_or("off");
        if raw.get("world_feed_token_file").map(string::trim).is_some_and(|v| !v.is_empty()) {
            return Err(ConfigException::new(
                "world_feed_token_file is gone: the map reads the world in its JVM (docs/2026-11-24-world-map.md §7.3); \
                 remove the key",
            ));
        }
        let on = if feed.is_empty() || feed.eq_ignore_ascii_case("off") {
            false
        } else if feed.eq_ignore_ascii_case("on") {
            true
        } else {
            return Err(ConfigException::new(format!(
                "world_feed is on or off, not {feed}: the feed listens on no port, the map reads the world in its JVM \
                 (docs/2026-11-24-world-map.md §7.3); remove the key"
            )));
        };
        let interval = int(raw, "world_feed_interval", 1)?;
        if interval < 1 {
            return Err(ConfigException::new(format!("world_feed_interval is 1 or more, not {interval}")));
        }
        let watch = int(raw, "world_feed_watch", 0)?;
        if !(0..=WATCH_MAX).contains(&watch) {
            return Err(ConfigException::new(format!("world_feed_watch is 0 to {WATCH_MAX}, not {watch}")));
        }
        Ok(FeedSettings { on, interval, watch })
    }
}

/// `raw.get(key).map(String::trim).map(Integer::parseInt).orElse(otherwise)`; Java's `NumberFormatException` as the
/// boot's failure.
fn int(raw: &ConfSettings, key: &str, otherwise: i32) -> Result<i32, ConfigException> {
    match raw.get(key).map(string::trim) {
        None => Ok(otherwise),
        Some(text) => number::parse_int(text, 10).map_err(|_| {
            ConfigException::new(format!("java.lang.NumberFormatException: For input string: \"{text}\""))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn read(pairs: &[(&str, &str)]) -> Result<FeedSettings, String> {
        let values: BTreeMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        FeedSettings::read(&ConfSettings::new(values)).map_err(|e| e.message)
    }

    #[test]
    fn unset_the_feed_is_off_every_tick_watching_none() {
        assert_eq!(Ok(FeedSettings { on: false, interval: 1, watch: 0 }), read(&[]));
        assert_eq!(Ok(FeedSettings { on: false, interval: 1, watch: 0 }), read(&[("world_feed", " ")]));
    }

    #[test]
    fn on_any_case_with_its_interval_and_watch() {
        let read = read(&[("world_feed", " ON "), ("world_feed_interval", " 3"), ("world_feed_watch", "64")]);
        assert_eq!(Ok(FeedSettings { on: true, interval: 3, watch: 64 }), read);
    }

    #[test]
    fn what_is_refused_says_why() {
        assert_eq!(
            Err("world_feed is on or off, not 8043: the feed listens on no port, the map reads the world in its JVM \
                 (docs/2026-11-24-world-map.md §7.3); remove the key"
                .to_string()),
            read(&[("world_feed", "8043")])
        );
        assert_eq!(
            Err("world_feed_token_file is gone: the map reads the world in its JVM (docs/2026-11-24-world-map.md \
                 §7.3); remove the key"
                .to_string()),
            read(&[("world_feed", "bad"), ("world_feed_token_file", "x")])
        );
        assert_eq!(Err("world_feed_interval is 1 or more, not 0".to_string()), read(&[("world_feed_interval", "0")]));
        assert_eq!(Err("world_feed_watch is 0 to 64, not 65".to_string()), read(&[("world_feed_watch", "65")]));
        assert_eq!(Err("world_feed_watch is 0 to 64, not -1".to_string()), read(&[("world_feed_watch", "-1")]));
        assert_eq!(
            Err("java.lang.NumberFormatException: For input string: \"2x\"".to_string()),
            read(&[("world_feed_interval", "2x")])
        );
    }
}
