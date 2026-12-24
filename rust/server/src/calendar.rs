//! The world's calendar in the host's time zone, which the host gives as its offsets from UTC at an instant
//! ([`Zone`], [`crate::model::GameWorld::zone`]): `World.today`'s `LocalDate` (proleptic Gregorian, java.time's) and
//! `DataConversions.dateFormat`'s `SimpleDateFormat("dd MMMM yyyy")` (a `GregorianCalendar`: Julian before
//! 15 October 1582, the year of its era, the months' English names).

/// The host's time zone as the JVM reads its default zone two ways: each an offset from UTC, in ms, at a wall time
/// in ms.
pub struct Zone {
    /// `ZoneId.systemDefault().getRules()`'s (java.time's, which `World.today` reads).
    pub rules: Box<dyn Fn(i64) -> i64 + Send + Sync>,
    /// `TimeZone.getDefault()`'s (`sun.util.calendar.ZoneInfo`'s, which a `SimpleDateFormat` reads): the rules'
    /// from 1900 on, the zone's last standard offset before.
    pub legacy: Box<dyn Fn(i64) -> i64 + Send + Sync>,
    /// `TimeZone.getDefault()`'s short name in `Locale.US` at a wall time in ms, of the time [`Self::legacy`]
    /// reads (`getDisplayName(daylight, SHORT, Locale.US)`, which `Date.toString` prints).
    pub names: Box<dyn Fn(i64) -> String + Send + Sync>,
}

impl Zone {
    /// A zone `offset` ms from UTC at every instant: the JDK's "GMT" at 0, else its custom zone ("GMT+05:30").
    pub fn fixed(offset: i64) -> Zone {
        let name = if offset == 0 { "GMT".to_string() } else { crate::tzdb::custom_id(offset as i32) };
        Zone {
            rules: Box::new(move |_| offset),
            legacy: Box::new(move |_| offset),
            names: Box::new(move |_| name.clone()),
        }
    }

    /// The default zone of a JVM whose `user.timezone` is `id`, both ways, from the JDK's tzdb ([`crate::tzdb`]):
    /// `TimeZone.getTimeZone(id, false)` and its `toZoneId()`; none for an id neither knows.
    pub fn of(id: &str) -> Option<Zone> {
        Zone::of_time_zone(crate::tzdb::TimeZone::of(id)?)
    }

    /// The default zone of a JVM whose default `TimeZone` is `time_zone`, both ways: it and its `toZoneId()`; none
    /// where `ZoneId.of` refuses its id (a custom offset past 18 hours).
    pub fn of_time_zone(time_zone: crate::tzdb::TimeZone) -> Option<Zone> {
        let rules = time_zone.to_zone_id()?;
        let legacy = time_zone.info.clone();
        let names = [time_zone.short_name(false).to_string(), time_zone.short_name(true).to_string()];
        Some(Zone {
            rules: Box::new(move |millis| i64::from(rules.offset(millis.div_euclid(1000))) * 1000),
            legacy: Box::new(move |millis| i64::from(legacy.offset(millis))),
            names: Box::new(move |millis| names[usize::from(time_zone.info.in_daylight(millis))].clone()),
        })
    }
}

impl Default for Zone {
    /// UTC.
    fn default() -> Zone {
        Zone { names: Box::new(|_| "UTC".to_string()), ..Zone::fixed(0) }
    }
}

const DAY_MS: i64 = 86_400_000;
/// The Gregorian calendar's first day, 15 October 1582, in days from 1970-01-01 (`GregorianCalendar`'s default
/// cutover).
const CUTOVER_DAY: i64 = -141_427;

const MONTHS: [&str; 12] = [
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

/// A calendar day: its year (astronomical, 0 the year before 1), month from 1 and day of the month from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: i64,
    pub month: u32,
    pub day: u32,
}

/// The day of `millis` with `offset` ms added, in days from 1970-01-01, as `GregorianCalendar.computeFields` splits
/// it: the offset's whole days and the instant's apart, so neither sum overflows.
fn local_day(millis: i64, offset: i64) -> i64 {
    let mut day = offset / DAY_MS + millis / DAY_MS;
    let mut time = offset % DAY_MS + millis % DAY_MS;
    while time >= DAY_MS {
        time -= DAY_MS;
        day += 1;
    }
    while time < 0 {
        time += DAY_MS;
        day -= 1;
    }
    day
}

/// The proleptic Gregorian date of a day counted from 1970-01-01.
pub fn gregorian(days: i64) -> Date {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    Date { year, month, day }
}

/// The days from 1970-01-01 to the first of `month` of the Julian `year` (astronomical).
fn julian_days(year: i64, month: u32) -> i64 {
    // The fixed date (1 January 1 Gregorian is 1) of 1 January 1 Julian is -1; 1970-01-01 is 719163.
    let m = i64::from(month);
    let leap = year.rem_euclid(4) == 0;
    let adjust = if m <= 2 {
        0
    } else if leap {
        -1
    } else {
        -2
    };
    let fixed = -2 + 365 * (year - 1) + (year - 1).div_euclid(4) + (367 * m - 362).div_euclid(12) + adjust + 1;
    fixed - 719_163
}

/// The Julian date of a day counted from 1970-01-01.
pub fn julian(days: i64) -> Date {
    let fixed = days + 719_163;
    let year = (4 * (fixed + 1) + 1464).div_euclid(1461);
    let prior = days - julian_days(year, 1);
    let correction = if days < julian_days(year, 3) {
        0
    } else if year.rem_euclid(4) == 0 {
        1
    } else {
        2
    };
    let month = (12 * (prior + correction) + 373).div_euclid(367) as u32;
    let day = (days - julian_days(year, month) + 1) as u32;
    Date { year, month, day }
}

/// `Instant.ofEpochMilli(millis).atZone(zone).toLocalDate()`, the zone `offset` ms from UTC then.
pub fn local_date(millis: i64, offset: i64) -> Date {
    gregorian(local_day(millis, offset))
}

/// `new SimpleDateFormat("dd MMMM yyyy").format(millis)`, the zone `offset` ms from UTC then.
pub fn date_format(millis: i64, offset: i64) -> String {
    let t = calendar_fields(millis, offset);
    format!("{:02} {} {:04}", t.day, MONTHS[t.month as usize - 1], t.year)
}

/// A wall time as a calendar's fields read it: the year of its era, the month from 1, the day of the month from 1,
/// the hour of the day, the minute and the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fields {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// The fields of `millis` as `GregorianCalendar.computeFields` reads them (a `SimpleDateFormat`'s), the zone `offset`
/// ms from UTC then: Julian before the cutover.
pub fn calendar_fields(millis: i64, offset: i64) -> Fields {
    let day = local_day(millis, offset);
    let time = (offset % DAY_MS + millis % DAY_MS).rem_euclid(DAY_MS);
    let d = if day >= CUTOVER_DAY { gregorian(day) } else { julian(day) };
    let year = if d.year > 0 { d.year } else { 1 - d.year };
    let seconds = (time / 1000) as u32;
    Fields { year, month: d.month, day: d.day, hour: seconds / 3600, minute: seconds / 60 % 60, second: seconds % 60 }
}

/// The fields of `millis` as `java.time` reads them (`Instant.atZone`, a `DateTimeFormatter`'s): proleptic
/// Gregorian, the year of its era, the zone `offset` ms from UTC then.
pub fn iso_fields(millis: i64, offset: i64) -> Fields {
    let local = millis.div_euclid(1000) + offset / 1000;
    let d = gregorian(local.div_euclid(86_400));
    let seconds = local.rem_euclid(86_400) as u32;
    let year = if d.year > 0 { d.year } else { 1 - d.year };
    Fields { year, month: d.month, day: d.day, hour: seconds / 3600, minute: seconds / 60 % 60, second: seconds % 60 }
}

/// `DateTimeFormatter.ofPattern("HH:mm:ss dd-MM-yy").withZone(zone).format(millis)` (Snapshots.java:50), the zone
/// `offset` ms from UTC then: "yy" the year of its era's last two digits.
pub fn chat_stamp(millis: i64, offset: i64) -> String {
    let t = iso_fields(millis, offset);
    format!("{:02}:{:02}:{:02} {:02}-{:02}-{:02}", t.hour, t.minute, t.second, t.day, t.month, t.year % 100)
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// A wall time's calendar fields in `zone`'s legacy time, as a `GregorianCalendar` splits it: the date, the day of
/// the week from Sunday at 0, and the time of day in ms.
fn legacy_fields(millis: i64, zone: &Zone) -> (Date, usize, i64) {
    let offset = (zone.legacy)(millis);
    let day = local_day(millis, offset);
    let d = if day >= CUTOVER_DAY { gregorian(day) } else { julian(day) };
    let time = (i128::from(millis) + i128::from(offset)).rem_euclid(i128::from(DAY_MS)) as i64;
    (d, (day + 4).rem_euclid(7) as usize, time)
}

fn year_of_era(year: i64) -> i64 {
    if year > 0 { year } else { 1 - year }
}

/// `new Date(millis).toString()` in `zone`: "EEE MMM dd HH:mm:ss zzz yyyy", the year of its era.
pub fn date_string(millis: i64, zone: &Zone) -> String {
    let (d, weekday, time) = legacy_fields(millis, zone);
    format!(
        "{} {} {:02} {:02}:{:02}:{:02} {} {}",
        DAYS[weekday],
        &MONTHS[d.month as usize - 1][..3],
        d.day,
        time / 3_600_000,
        time / 60_000 % 60,
        time / 1000 % 60,
        (zone.names)(millis),
        year_of_era(d.year)
    )
}

/// `DateFormat.getInstance().format(millis)` in `zone` and `Locale.US`: the JDK's CLDR short date and time,
/// "M/d/yy, h:mm a", a narrow no-break space before the marker.
pub fn date_time_short(millis: i64, zone: &Zone) -> String {
    let (d, _, time) = legacy_fields(millis, zone);
    let hour = time / 3_600_000;
    let twelve = if hour % 12 == 0 { 12 } else { hour % 12 };
    let marker = if hour < 12 { "AM" } else { "PM" };
    format!(
        "{}/{}/{:02}, {twelve}:{:02}\u{202f}{marker}",
        d.month,
        d.day,
        year_of_era(d.year) % 100,
        time / 60_000 % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cet() -> Zone {
        // 2025's summer time, enough for the instants below.
        let summer = |millis: i64| (1_743_296_400_000..1_761_440_400_000).contains(&millis);
        Zone {
            rules: Box::new(move |millis| if summer(millis) { 7_200_000 } else { 3_600_000 }),
            legacy: Box::new(move |millis| if summer(millis) { 7_200_000 } else { 3_600_000 }),
            names: Box::new(move |millis| if summer(millis) { "CEST" } else { "CET" }.to_string()),
        }
    }

    #[test]
    fn a_date_prints_as_the_jdk_prints_it() {
        assert_eq!(date_string(1_750_000_003_000, &cet()), "Sun Jun 15 17:06:43 CEST 2025");
        assert_eq!(date_string(1_750_000_003_000, &Zone::default()), "Sun Jun 15 15:06:43 UTC 2025");
        assert_eq!(date_string(0, &Zone::fixed(19_800_000)), "Thu Jan 01 05:30:00 GMT+05:30 1970");
        assert_eq!(date_time_short(1_750_000_003_000, &cet()), "6/15/25, 5:06\u{202f}PM");
        assert_eq!(date_time_short(1_700_000_000_000, &cet()), "11/14/23, 11:13\u{202f}PM");
        assert_eq!(date_time_short(1_700_000_000_000, &Zone::default()), "11/14/23, 10:13\u{202f}PM");
        assert_eq!(date_string(-62_000_000_000_000, &cet()), "Tue Apr 21 10:46:40 CET 5");
        assert_eq!(date_time_short(-62_000_000_000_000, &cet()), "4/21/05, 10:46\u{202f}AM");
    }

    #[test]
    fn the_days_are_the_calendars() {
        assert_eq!(local_date(0, 0), Date { year: 1970, month: 1, day: 1 });
        assert_eq!(local_date(-1, 0), Date { year: 1969, month: 12, day: 31 });
        assert_eq!(date_format(1_750_000_000_000, 0), "15 June 2025");
        // The day before the cutover is 4 October 1582, Julian.
        assert_eq!(date_format((CUTOVER_DAY - 1) * DAY_MS, 0), "04 October 1582");
        assert_eq!(date_format(CUTOVER_DAY * DAY_MS, 0), "15 October 1582");
        for days in [-800_000i64, -141_428, -719_164, -719_163, -719_162, 0] {
            let d = julian(days);
            assert_eq!(julian_days(d.year, d.month) + i64::from(d.day) - 1, days);
        }
    }
}
