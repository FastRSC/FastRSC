//! `java.time.zone.ZoneRules` and `ZoneOffsetTransitionRule`: a zone's offsets as `java.time` reads them.

/// 1970-01-01 in days from 0000-01-01 (`LocalDate.DAYS_0000_TO_1970`).
const DAYS_0000_TO_1970: i64 = 146_097 * 5 - (30 * 365 + 7);
const DAYS_PER_CYCLE: i64 = 146_097;
/// `Year.MAX_VALUE`.
const YEAR_MAX: i64 = 999_999_999;

/// `ZoneOffsetTransitionRule`: a transition each year from the zone's last rules on, offsets in seconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// January 1.
    pub month: u32,
    /// The day of the month, or counted back from its end where negative (-1 its last day).
    pub dom: i32,
    /// The day of the week the day moves to (on or after it, on or before it where `dom` is negative), Monday 1;
    /// 0 for none.
    pub dow: u32,
    pub second_of_day: i32,
    /// Midnight at the end of the day (24:00), `second_of_day` 0.
    pub end_of_day: bool,
    /// The time's definition: 0 UTC, 1 wall, 2 standard (`TimeDefinition.ordinal`).
    pub definition: u8,
    pub standard: i32,
    pub before: i32,
    pub after: i32,
}

/// `ZoneOffsetTransition`: the instant, in epoch seconds, and the offsets either side, in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    pub epoch_second: i64,
    pub before: i32,
    pub after: i32,
}

/// `ZoneRules`, as the JDK's tzdb holds them: offsets in seconds, instants in epoch seconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneRules {
    pub standard_transitions: Vec<i64>,
    pub standard_offsets: Vec<i32>,
    pub savings_instant_transitions: Vec<i64>,
    pub wall_offsets: Vec<i32>,
    pub last_rules: Vec<Rule>,
}

impl ZoneRules {
    /// `ZoneRules.of(offset)`: `offset` seconds from UTC at every instant.
    pub fn fixed(offset: i32) -> ZoneRules {
        ZoneRules {
            standard_transitions: Vec::new(),
            standard_offsets: vec![offset],
            savings_instant_transitions: Vec::new(),
            wall_offsets: vec![offset],
            last_rules: Vec::new(),
        }
    }

    /// `getOffset(Instant)`: the offset, in seconds, at `epoch_second`.
    pub fn offset(&self, epoch_second: i64) -> i32 {
        let savings = &self.savings_instant_transitions;
        if savings.is_empty() {
            return self.wall_offsets[0];
        }
        if !self.last_rules.is_empty() && epoch_second > savings[savings.len() - 1] {
            let year = find_year(epoch_second, self.wall_offsets[self.wall_offsets.len() - 1]);
            let transitions = self.find_transition_array(year);
            let mut last = None;
            for t in &transitions {
                if epoch_second < t.epoch_second {
                    return t.before;
                }
                last = Some(t.after);
            }
            return last.expect("a zone's last rules hold a transition");
        }
        let index = match savings.binary_search(&epoch_second) {
            Ok(i) => i as isize,
            Err(i) => i as isize - 1,
        };
        self.wall_offsets[(index + 1) as usize]
    }

    /// `nextTransition(Instant)`: the first transition after `epoch_second`; none past the last.
    pub fn next_transition(&self, epoch_second: i64) -> Option<Transition> {
        let savings = &self.savings_instant_transitions;
        if savings.is_empty() {
            return None;
        }
        if epoch_second >= savings[savings.len() - 1] {
            if self.last_rules.is_empty() {
                return None;
            }
            let year = find_year(epoch_second, self.wall_offsets[self.wall_offsets.len() - 1]);
            if let Some(t) = self.find_transition_array(year).into_iter().find(|t| epoch_second < t.epoch_second) {
                return Some(t);
            }
            if i64::from(year) < YEAR_MAX {
                return self.find_transition_array(year + 1).into_iter().next();
            }
            return None;
        }
        let index = match savings.binary_search(&epoch_second) {
            Ok(i) => i + 1,
            Err(i) => i,
        };
        Some(Transition {
            epoch_second: savings[index],
            before: self.wall_offsets[index],
            after: self.wall_offsets[index + 1],
        })
    }

    /// `findTransitionArray`: the last rules' transitions in `year`.
    fn find_transition_array(&self, year: i32) -> Vec<Transition> {
        self.last_rules.iter().map(|r| r.create_transition(year)).collect()
    }
}

impl Rule {
    /// `createTransition(year)`.
    pub fn create_transition(&self, year: i32) -> Transition {
        let mut day = if self.dom < 0 {
            let d = epoch_day(year, self.month, (length_of_month(year, self.month) as i32 + 1 + self.dom) as u32);
            if self.dow != 0 { previous_or_same(d, self.dow) } else { d }
        } else {
            let d = epoch_day(year, self.month, self.dom as u32);
            if self.dow != 0 { next_or_same(d, self.dow) } else { d }
        };
        if self.end_of_day {
            day += 1;
        }
        let local = day * 86_400 + i64::from(self.second_of_day);
        let wall = match self.definition {
            0 => local + i64::from(self.before),
            2 => local + i64::from(self.before - self.standard),
            _ => local,
        };
        Transition { epoch_second: wall - i64::from(self.before), before: self.before, after: self.after }
    }
}

/// `ZoneRules.findYear`: the year of `epoch_second` at `offset` seconds, capped at `Year.MAX_VALUE`.
fn find_year(epoch_second: i64, offset: i32) -> i32 {
    let local_second = epoch_second + i64::from(offset);
    let mut zero_day = local_second.div_euclid(86_400) + DAYS_0000_TO_1970;
    zero_day -= 60;
    let mut adjust = 0;
    if zero_day < 0 {
        let adjust_cycles = (zero_day + 1) / DAYS_PER_CYCLE - 1;
        adjust = adjust_cycles * 400;
        zero_day += -adjust_cycles * DAYS_PER_CYCLE;
    }
    let mut year_est = (400 * zero_day + 591) / DAYS_PER_CYCLE;
    let mut doy_est = zero_day - (365 * year_est + year_est / 4 - year_est / 100 + year_est / 400);
    if doy_est < 0 {
        year_est -= 1;
        doy_est = zero_day - (365 * year_est + year_est / 4 - year_est / 100 + year_est / 400);
    }
    year_est += adjust;
    if doy_est >= 306 {
        year_est += 1;
    }
    year_est.min(YEAR_MAX) as i32
}

/// `IsoChronology.isLeapYear`.
pub(crate) fn is_leap_year(year: i64) -> bool {
    year & 3 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// `Month.length`.
pub(crate) fn length_of_month(year: i32, month: u32) -> u32 {
    match month {
        2 if is_leap_year(i64::from(year)) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `LocalDate.toEpochDay`.
pub(crate) fn epoch_day(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year);
    let m = i64::from(month);
    let mut total = 365 * y;
    if y >= 0 {
        total += (y + 3) / 4 - (y + 99) / 100 + (y + 399) / 400;
    } else {
        total -= y / -4 - y / -100 + y / -400;
    }
    total += (367 * m - 362) / 12;
    total += i64::from(day) - 1;
    if m > 2 {
        total -= 1;
        if !is_leap_year(y) {
            total -= 1;
        }
    }
    total - DAYS_0000_TO_1970
}

/// The ISO day of the week of an epoch day, Monday 1.
fn day_of_week(epoch_day: i64) -> u32 {
    ((epoch_day + 3).rem_euclid(7) + 1) as u32
}

/// `TemporalAdjusters.previousOrSame`.
fn previous_or_same(epoch_day: i64, dow: u32) -> i64 {
    let back = (i64::from(day_of_week(epoch_day)) - i64::from(dow)).rem_euclid(7);
    epoch_day - back
}

/// `TemporalAdjusters.nextOrSame`.
fn next_or_same(epoch_day: i64, dow: u32) -> i64 {
    let ahead = (i64::from(dow) - i64::from(day_of_week(epoch_day))).rem_euclid(7);
    epoch_day + ahead
}
