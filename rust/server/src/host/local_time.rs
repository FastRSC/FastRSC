//! The server's time zone as the JVM takes its default one: the zone the host names (its `user.timezone`), else
//! the system's id as the JDK reads it on Linux, with the rules of the JDK's own tzdb ([`crate::tzdb`]).

use crate::calendar::{self, Zone};
use crate::net::pcap::LocalTime;
use std::path::Path;

/// The zoneinfo directory the JDK matches a copied /etc/localtime against, by its content, for its id.
const ZONEINFO_DIR: &str = "/usr/share/zoneinfo";
/// The file the JDK reads the system's zone id from with no `TZ`.
const DEFAULT_ZONEINFO_FILE: &str = "/etc/localtime";

/// `millis` since the epoch in `zone`, as `SimpleDateFormat` reads it for a pcap's name (Pcap.java:219-221).
pub fn local(zone: &Zone, millis: i64) -> LocalTime {
    let t = calendar::calendar_fields(millis, (zone.legacy)(millis));
    LocalTime { year: t.year as i32, month: t.month, day: t.day, hour: t.hour, minute: t.minute, second: t.second }
}

/// A wall time, in milliseconds, as an abuse report's chat lines are stamped: "[HH:mm:ss dd-MM-yy] " in `zone`, a
/// zone id, or in the host's zone with none, as `DateTimeFormatter.ofPattern("HH:mm:ss dd-MM-yy")` with
/// `ZoneId.systemDefault()` writes it; an error for a zone the JDK has no rules for.
pub fn stamp(zone: Option<&str>) -> Result<Box<dyn Fn(i64) -> String>, String> {
    let zone = self::zone(zone)?;
    Ok(Box::new(move |millis| format!("[{}] ", calendar::chat_stamp(millis, (zone.rules)(millis)))))
}

/// `zone`, a zone id (`user.timezone`), or the host's zone with none, as the JVM takes its default zone
/// ([`default_time_zone`], [`Zone`]). An error where `ZoneId.systemDefault()` throws for it, a custom offset past
/// 18 hours: the JVM boots with it and throws at each read of `ZoneId.systemDefault()`, which this refuses at the
/// boot in its place.
pub fn zone(zone: Option<&str>) -> Result<Zone, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let tz = default_time_zone(zone, &|| std::env::var("TZ").ok(), now);
    let id = tz.id.clone();
    Zone::of_time_zone(tz)
        .ok_or_else(|| format!("java.time.DateTimeException: Invalid ID for offset-based ZoneId: {id}"))
}

/// `TimeZone.setDefaultZone` (TimeZone.java:727-763): `named` (`user.timezone`) where set, else the system's id
/// ([`system_id`]); an id the JDK has neither rules nor a custom offset for is the C library's offset at `now`, as
/// "GMT±hh:mm" or "GMT" ([`super::c_time::gmt_offset_id`], `tz` the `TZ` variable), and "GMT" where even that is
/// not one. `TimeZone.getTimeZone` warns of a three-letter id on the standard error (TimeZone.java:599-604), as
/// the JVM does once.
pub fn default_time_zone(named: Option<&str>, tz: &dyn Fn() -> Option<String>, now: i64) -> crate::tzdb::TimeZone {
    let mut id = match named.filter(|id| !id.is_empty()) {
        Some(id) => id.to_string(),
        None => system_id(),
    };
    warn_three_letter(&id);
    if let Some(found) = crate::tzdb::TimeZone::of(&id) {
        return found;
    }
    id = super::c_time::gmt_offset_id(tz().as_deref(), now);
    warn_three_letter(&id);
    crate::tzdb::TimeZone::of(&id)
        .unwrap_or_else(|| crate::tzdb::TimeZone::of("GMT").expect("the JDK's tzdb holds GMT"))
}

fn warn_three_letter(id: &str) {
    static WARNED: std::sync::Once = std::sync::Once::new();
    if crate::tzdb::is_short_id(id) {
        WARNED.call_once(|| {
            eprintln!(
                "WARNING: Use of the three-letter time zone ID \"{id}\" is deprecated and it will be removed in a \
                 future release"
            );
        });
    }
}

/// Whether a wall time, in milliseconds, is in June in `zone`, a zone id, or in the host's zone with none, as
/// `Instant.atZone(ZoneId.systemDefault()).getMonth()` reads it; an error for a zone the JDK has no rules for.
pub fn june(zone: Option<&str>) -> Result<Box<dyn Fn(i64) -> bool>, String> {
    let zone = self::zone(zone)?;
    Ok(Box::new(move |millis| calendar::iso_fields(millis, (zone.rules)(millis)).month == 6))
}

/// The system's zone id as the JDK reads it on Linux with no `user.timezone` (TimeZone_md.c's `findJavaTZ_md`):
/// `TZ` where set, else /etc/localtime's, less a leading ':' and "posix/"; "GMT" with neither.
pub fn system_id() -> String {
    let id = match std::env::var("TZ") {
        Ok(tz) if !tz.is_empty() => Some(tz),
        _ => platform_id(),
    };
    let Some(id) = id else {
        return "GMT".to_string();
    };
    let id = id.strip_prefix(':').unwrap_or(&id);
    id.strip_prefix("posix/").unwrap_or(id).to_string()
}

/// `getPlatformTimeZoneID`: the name a symlinked /etc/localtime points at past "zoneinfo/", else the zone file in
/// the zoneinfo directory with the same bytes.
fn platform_id() -> Option<String> {
    let meta = std::fs::symlink_metadata(DEFAULT_ZONEINFO_FILE).ok()?;
    if meta.file_type().is_symlink() {
        let link = std::fs::read_link(DEFAULT_ZONEINFO_FILE).ok()?;
        if let Some(name) = zone_name(&collapse(&link.to_string_lossy())) {
            return Some(name.to_string());
        }
    }
    let buf = std::fs::read(DEFAULT_ZONEINFO_FILE).ok()?;
    find_zoneinfo_file(&buf, Path::new(ZONEINFO_DIR), true)
}

/// `getZoneName`: the path past its first "zoneinfo/".
fn zone_name(path: &str) -> Option<&str> {
    path.find("zoneinfo/").map(|at| &path[at + "zoneinfo/".len()..])
}

/// `removeDuplicateSlashes` and `collapse`: the path with its repeated slashes, "." and ".." segments taken out.
fn collapse(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    let joined = parts.join("/");
    if path.starts_with('/') { format!("/{joined}") } else { joined }
}

/// `findZoneinfoFile`: the zone under `dir` whose file holds `buf`, "UTC" and "GMT" tried first at the top, then
/// each entry in the order the directory lists them, but hidden ones, "ROC", "posixrules" and "localtime".
fn find_zoneinfo_file(buf: &[u8], dir: &Path, top: bool) -> Option<String> {
    if top {
        for popular in ["UTC", "GMT"] {
            if let Some(name) = is_file_identical(buf, &dir.join(popular)) {
                return Some(name);
            }
        }
    }
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "ROC" || name == "posixrules" || name == "localtime" {
            continue;
        }
        if let Some(found) = is_file_identical(buf, &entry.path()) {
            return Some(found);
        }
    }
    None
}

/// `isFileIdentical`: a directory searched, or a file with `buf`'s bytes named past "zoneinfo/".
fn is_file_identical(buf: &[u8], path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.is_dir() {
        return find_zoneinfo_file(buf, path, false);
    }
    if meta.is_file() && meta.len() == buf.len() as u64 && std::fs::read(path).ok()? == buf {
        return zone_name(&path.to_string_lossy()).map(str::to_string);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_links_name_is_past_zoneinfo() {
        assert_eq!(zone_name(&collapse("/usr/share/zoneinfo//Europe/Amsterdam")), Some("Europe/Amsterdam"));
        assert_eq!(zone_name(&collapse("../usr/share/zoneinfo/./Asia/Tokyo")), Some("Asia/Tokyo"));
        assert_eq!(zone_name(&collapse("/nowhere/Foo/Bar")), None);
    }

    /// What JDK 27's `TimeZone.getDefault().getID()` was with `-Duser.timezone` and `TZ` each of these, and
    /// `ZoneId.systemDefault()`'s refusal of a custom offset past 18 hours.
    #[test]
    fn a_zone_the_jdk_lacks_is_the_c_library_s_offset() {
        let now = 1_766_577_600;
        for (named, tz, id) in [
            ("Nowhere/Land", "XYZ-3", "GMT+03:00"),
            ("Nowhere/Land", "Foo/Bar", "GMT"),
            ("GMT+20:00", "XYZ-3", "GMT+20:00"),
            ("Europe/Amsterdam", "XYZ-3", "Europe/Amsterdam"),
        ] {
            let tz = tz.to_string();
            assert_eq!(default_time_zone(Some(named), &|| Some(tz.clone()), now).id, id, "{named}");
        }
        assert!(zone(Some("Nowhere/Land")).is_ok());
        assert_eq!(
            zone(Some("GMT+20:00")).err().as_deref(),
            Some("java.time.DateTimeException: Invalid ID for offset-based ZoneId: GMT+20:00")
        );
    }
}
