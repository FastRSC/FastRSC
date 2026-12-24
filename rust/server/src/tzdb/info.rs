//! `sun.util.calendar.ZoneInfo`, the zone a `java.util.TimeZone` (a `SimpleDateFormat`'s) reads: `ZoneInfoFile`'s
//! table made from a zone's `java.time` rules, 1900 to 2100, and past it a `SimpleTimeZone` of its last rules.

use super::rules::{Rule, ZoneRules, epoch_day, length_of_month};

/// 1900-01-01T00:00Z, in epoch seconds, where the table starts (`ZoneInfoFile.UTC1900`).
const UTC1900: i64 = -2_208_988_800;
/// 2100-12-31T23:59:59Z, in epoch seconds, the last instant the table holds (`ZoneInfoFile.UTC2100`).
const UTC2100: i64 = 4_133_980_799;
/// 2100-01-01T00:00, in local epoch seconds (`ZoneInfoFile.LDT2100`).
const LDT2100: i64 = 4_102_444_800;
/// The last year the table holds (`ZoneInfoFile.LASTYEAR`).
const LASTYEAR: i32 = 2100;
const OFFSET_MASK: i64 = 0x0f;
const DST_MASK: i64 = 0xf0;
const DST_NSHIFT: i64 = 4;
const TRANSITION_NSHIFT: i64 = 12;
const DAY_MS: i64 = 86_400_000;
/// 1970-01-01 as `BaseCalendar`'s fixed date (`AbstractCalendar.EPOCH_OFFSET`).
const EPOCH_OFFSET: i64 = 719_163;

/// `Calendar`'s days of the week, Sunday 1, by the ISO day, Monday 1 (`ZoneInfoFile.toCalendarDOW`).
const TO_CALENDAR_DOW: [i32; 8] = [-1, 2, 3, 4, 5, 6, 7, 1];
/// `SimpleTimeZone`'s time modes by `java.time`'s time definitions (`ZoneInfoFile.toSTZTime`).
const WALL_TIME: i32 = 0;
const STANDARD_TIME: i32 = 1;
const UTC_TIME: i32 = 2;
const TO_STZ_TIME: [i32; 3] = [UTC_TIME, WALL_TIME, STANDARD_TIME];

/// A zone as `ZoneInfo` holds it: offsets in ms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneInfo {
    raw_offset: i32,
    dst_savings: i32,
    transitions: Option<Vec<i64>>,
    offsets: Vec<i32>,
    params: Option<[i32; 10]>,
}

impl ZoneInfo {
    /// `new ZoneInfo(id, rawOffset)`: `raw_offset` ms from UTC at every instant.
    pub fn fixed(raw_offset: i32) -> ZoneInfo {
        ZoneInfo { raw_offset, dst_savings: 0, transitions: None, offsets: Vec::new(), params: None }
    }

    /// `ZoneInfoFile.getZoneInfo(zoneId, ...)`: the table of the rules of the region `zone_id`.
    pub fn of(zone_id: &str, rules: &ZoneRules) -> ZoneInfo {
        let standard_transitions = &rules.standard_transitions;
        let standard_offsets = &rules.standard_offsets;
        let savings = &rules.savings_instant_transitions;
        let wall_offsets = &rules.wall_offsets;
        let last_rules = &rules.last_rules;
        let raw_offset = standard_offsets[standard_offsets.len() - 1] * 1000;
        let mut dst_savings = 0;
        let mut params = None;
        let mut transitions = Vec::new();
        let mut offsets = Vec::new();
        if !savings.is_empty() {
            let mut lastyear = get_year(savings[savings.len() - 1], wall_offsets[savings.len() - 1]);
            let (mut i, mut k) = (0, 1);
            while i < savings.len() && savings[i] < UTC1900 {
                i += 1;
            }
            if i < savings.len() {
                // The table's first offset is the zone's last standard one, then an entry for 1900.
                offsets.push(raw_offset);
                add_trans(
                    &mut transitions,
                    &mut offsets,
                    UTC1900,
                    wall_offsets[i],
                    standard_offset(standard_transitions, standard_offsets, UTC1900),
                );
            }
            while i < savings.len() {
                let trans = savings[i];
                if trans > UTC2100 {
                    lastyear = LASTYEAR;
                    break;
                }
                // A standard offset's change the wall offset does not show is held in the table too.
                while k < standard_transitions.len() {
                    let trans_s = standard_transitions[k];
                    if trans_s >= UTC1900 {
                        if trans_s > trans {
                            break;
                        }
                        if trans_s < trans {
                            add_trans(
                                &mut transitions,
                                &mut offsets,
                                trans_s,
                                wall_offsets[i],
                                standard_offsets[k + 1],
                            );
                        }
                    }
                    k += 1;
                }
                add_trans(
                    &mut transitions,
                    &mut offsets,
                    trans,
                    wall_offsets[i + 1],
                    standard_offset(standard_transitions, standard_offsets, trans),
                );
                i += 1;
            }
            while k < standard_transitions.len() {
                let trans = standard_transitions[k];
                if trans >= UTC1900 {
                    let index = index_of(&mut offsets, 0, wall_offsets[i]);
                    transitions.push((trans.wrapping_mul(1000) << TRANSITION_NSHIFT) | (index as i64 & OFFSET_MASK));
                }
                k += 1;
            }
            if last_rules.len() > 1 {
                while lastyear < LASTYEAR {
                    lastyear += 1;
                    for r in last_rules {
                        let trans = transition_epoch_second(r, lastyear);
                        add_trans(&mut transitions, &mut offsets, trans, r.after, r.standard);
                    }
                }
                let mut start = &last_rules[last_rules.len() - 2];
                let mut end = &last_rules[last_rules.len() - 1];
                if start.after - start.before < 0 && end.after - end.before > 0 {
                    std::mem::swap(&mut start, &mut end);
                }
                let mut p = [0; 10];
                p[0] = start.month as i32 - 1;
                (p[1], p[2]) = day_params(start);
                p[3] = second_of_day(start) * 1000;
                p[4] = TO_STZ_TIME[usize::from(start.definition)];
                p[5] = end.month as i32 - 1;
                (p[6], p[7]) = day_params(end);
                p[8] = second_of_day(end) * 1000;
                p[9] = TO_STZ_TIME[usize::from(end.definition)];
                dst_savings = (start.after - start.before) * 1000;
                // ZoneInfoFile.java's Cairo entry: its end on Thursday at 24:00, not Friday at 0:00.
                if zone_id == "Africa/Cairo" && p[7] == 6 && p[8] == 0 {
                    p[7] = 5;
                    p[8] = 86_400 * 1000;
                }
                params = Some(p);
            } else if !transitions.is_empty() {
                if lastyear < LASTYEAR {
                    // An entry for 2100 at the zone's raw offset.
                    let trans = LDT2100 - i64::from(raw_offset / 1000);
                    let index = index_of(&mut offsets, 0, raw_offset / 1000);
                    transitions.push((trans.wrapping_mul(1000) << TRANSITION_NSHIFT) | (index as i64 & OFFSET_MASK));
                } else if savings.len() > 2 {
                    // Daylight saving held as transitions to 2037 with no rule: the last pair as the rule.
                    let m = savings.len();
                    let start_offset = wall_offsets[m - 1];
                    let start_std = standard_offset(standard_transitions, standard_offsets, savings[m - 2]);
                    let end_offset = wall_offsets[m];
                    let end_std = standard_offset(standard_transitions, standard_offsets, savings[m - 1]);
                    if start_offset > start_std && end_offset == end_std {
                        let (before, after) = (wall_offsets[m - 2], wall_offsets[m - 1]);
                        let mut start_local = savings[m - 2] + i64::from(before);
                        if after <= before {
                            start_local += i64::from(after - before);
                        }
                        let (before, after) = (wall_offsets[m - 1], wall_offsets[m]);
                        let mut end_local = savings[m - 1] + i64::from(before);
                        if after > before {
                            end_local += i64::from(after - before);
                        }
                        let (start_date, end_date) = (gregorian_of(start_local), gregorian_of(end_local));
                        params = Some([
                            start_date.0 - 1,
                            start_date.1,
                            0,
                            start_date.2 * 1000,
                            WALL_TIME,
                            end_date.0 - 1,
                            end_date.1,
                            0,
                            end_date.2 * 1000,
                            WALL_TIME,
                        ]);
                        dst_savings = (start_offset - start_std) * 1000;
                    }
                }
            }
        }
        ZoneInfo {
            raw_offset,
            dst_savings,
            transitions: (!transitions.is_empty()).then_some(transitions),
            offsets,
            params,
        }
    }

    /// `getOffset(long)`: the offset, in ms, at `millis` since the epoch, from a `ZoneInfo` fresh from the
    /// `TimeZone.getDefault()` a `SimpleDateFormat` takes: past the table its last rule's `SimpleTimeZone` is new,
    /// with nothing cached.
    pub fn offset(&self, millis: i64) -> i32 {
        self.offsets(millis).0
    }

    /// Whether `millis` since the epoch is in daylight saving time as `Date.toString` reads it (Date.java:1045): the
    /// daylight part of `getOffsets(millis, offsets)` not 0, so never before the table, nor in a zone without one.
    pub fn in_daylight(&self, millis: i64) -> bool {
        self.offsets(millis).1 != 0
    }

    /// `getOffsets(millis, offsets, UTC_TIME)` (ZoneInfo.java:239): the offset and its daylight part, in ms.
    fn offsets(&self, millis: i64) -> (i32, i32) {
        let Some(transitions) = &self.transitions else {
            return (self.raw_offset, 0);
        };
        let index = transition_index(transitions, millis);
        if index < 0 {
            return (self.raw_offset, 0);
        }
        let index = index as usize;
        let entry = if index < transitions.len() {
            transitions[index]
        } else if let Some(p) = &self.params {
            let offset = SimpleTimeZone::new(self.raw_offset, p, self.dst_savings)
                .expect("every zone's last rule makes a SimpleTimeZone (tzdb's tests hold them all)")
                .offset(millis);
            return (offset, offset - self.raw_offset);
        } else {
            transitions[transitions.len() - 1]
        };
        let dst = ((entry >> DST_NSHIFT) & 0xf) as usize;
        (self.offsets[(entry & OFFSET_MASK) as usize], if dst == 0 { 0 } else { self.offsets[dst] })
    }

    /// Whether every rule this zone holds makes a `SimpleTimeZone` (its constructor throws on none of them).
    pub fn last_rule_holds(&self) -> bool {
        self.params.is_none_or(|p| SimpleTimeZone::new(self.raw_offset, &p, self.dst_savings).is_some())
    }
}

/// `ZoneInfo.getTransitionIndex(date, UTC_TIME)`: the entry in force at `date` ms; -1 before the first, the
/// table's length past the last.
fn transition_index(transitions: &[i64], date: i64) -> isize {
    let (mut low, mut high) = (0isize, transitions.len() as isize - 1);
    while low <= high {
        let mid = (low + high) / 2;
        let mid_val = transitions[mid as usize] >> TRANSITION_NSHIFT;
        match mid_val.cmp(&date) {
            std::cmp::Ordering::Less => low = mid + 1,
            std::cmp::Ordering::Greater => high = mid - 1,
            std::cmp::Ordering::Equal => return mid,
        }
    }
    if low as usize >= transitions.len() { low } else { low - 1 }
}

/// `ZoneInfoFile.indexOf`: where `offset` seconds, in ms, stands in the table's offsets from `from` on, added at
/// the end where it is not.
fn index_of(offsets: &mut Vec<i32>, from: usize, offset: i32) -> usize {
    let offset = offset * 1000;
    if let Some(at) = offsets.iter().skip(from).position(|o| *o == offset) {
        return from + at;
    }
    offsets.push(offset);
    offsets.len() - 1
}

/// `ZoneInfoFile.addTrans`: an entry at `trans` epoch seconds, at `offset` seconds with `std_offset` of it standard.
fn add_trans(transitions: &mut Vec<i64>, offsets: &mut Vec<i32>, trans: i64, offset: i32, std_offset: i32) {
    let offset_index = index_of(offsets, 0, offset);
    let mut dst_index = 0;
    if offset != std_offset {
        dst_index = index_of(offsets, 1, offset - std_offset);
    }
    transitions.push(
        (trans.wrapping_mul(1000) << TRANSITION_NSHIFT)
            | ((dst_index as i64) << DST_NSHIFT & DST_MASK)
            | (offset_index as i64 & OFFSET_MASK),
    );
}

/// `ZoneInfoFile.getStandardOffset`: the standard offset in force at `epoch_sec`.
fn standard_offset(standard_transitions: &[i64], standard_offsets: &[i32], epoch_sec: i64) -> i32 {
    let index = standard_transitions.iter().take_while(|t| epoch_sec >= **t).count();
    standard_offsets[index]
}

/// `ZoneInfoFile.getYear`: the year of `epoch_second` at `offset` seconds.
fn get_year(epoch_second: i64, offset: i32) -> i32 {
    const DAYS_PER_CYCLE: i64 = 146_097;
    const DAYS_0000_TO_1970: i64 = DAYS_PER_CYCLE * 5 - (30 * 365 + 7);
    let second = epoch_second + i64::from(offset);
    let mut zero_day = second.div_euclid(86_400) + DAYS_0000_TO_1970;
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
    let march_month0 = (doy_est * 5 + 2) / 153;
    year_est += march_month0 / 10;
    year_est as i32
}

/// The rule's time of day in seconds, 24:00 as 86400 (`ZoneInfoFile.ZoneOffsetTransitionRule.secondOfDay`).
fn second_of_day(r: &Rule) -> i32 {
    if r.end_of_day { 86_400 } else { r.second_of_day }
}

/// `ZoneInfoFile.ZoneOffsetTransitionRule.getTransitionEpochSecond(year)`.
fn transition_epoch_second(r: &Rule, year: i32) -> i64 {
    let day = if r.dom < 0 {
        let d = epoch_day(year, r.month, (length_of_month(year, r.month) as i32 + 1 + r.dom) as u32);
        if r.dow != 0 { on_or_before(d, r.dow) } else { d }
    } else {
        let d = epoch_day(year, r.month, r.dom as u32);
        if r.dow != 0 { on_or_after(d, r.dow) } else { d }
    };
    let difference = match r.definition {
        0 => 0,
        1 => -r.before,
        _ => -r.standard,
    };
    day * 86_400 + i64::from(second_of_day(r)) + i64::from(difference)
}

/// `ZoneInfoFile.ZoneOffsetTransitionRule.previousOrSame`.
fn on_or_before(epoch_day: i64, dow: u32) -> i64 {
    let cal_dow = (epoch_day + 3).rem_euclid(7) + 1;
    epoch_day - (cal_dow - i64::from(dow)).rem_euclid(7)
}

/// `ZoneInfoFile.ZoneOffsetTransitionRule.nextOrSame`.
fn on_or_after(epoch_day: i64, dow: u32) -> i64 {
    let cal_dow = (epoch_day + 3).rem_euclid(7) + 1;
    epoch_day + (i64::from(dow) - cal_dow).rem_euclid(7)
}

/// `SimpleTimeZone`'s day parameters for a rule (`ZoneInfoFile.getZoneInfo`): the day, then the day of the week,
/// negative for on or after the day; a day from the 24th on, or counted back, as the month's last such day.
fn day_params(r: &Rule) -> (i32, i32) {
    if r.dow == 0 {
        return (r.dom, 0);
    }
    let dow = TO_CALENDAR_DOW[r.dow as usize];
    if r.dom < 0 || r.dom >= 24 { (-1, dow) } else { (r.dom, -dow) }
}

/// The month, day and second of the day of a local epoch second (`LocalDateTime.ofEpochSecond`).
fn gregorian_of(local: i64) -> (i32, i32, i32) {
    let d = crate::calendar::gregorian(local.div_euclid(86_400));
    (d.month as i32, d.day as i32, local.rem_euclid(86_400) as i32)
}

/// `SimpleTimeZone`'s modes of a rule's day: `DOM_MODE`, `DOW_IN_MONTH_MODE`, `DOW_GE_DOM_MODE`, `DOW_LE_DOM_MODE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Dom,
    DowInMonth,
    DowGeDom,
    DowLeDom,
}

/// A `SimpleTimeZone` from `ZoneInfo.getLastRuleInstance`, before any call has cached a year in it.
struct SimpleTimeZone {
    raw_offset: i32,
    dst_savings: i32,
    use_daylight: bool,
    start: (Mode, i32, i32, i32, i32, i32),
    end: (Mode, i32, i32, i32, i32, i32),
}

/// `Calendar`'s month lengths in a common year (`SimpleTimeZone.staticMonthLength`).
const STATIC_MONTH_LENGTH: [i32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

impl SimpleTimeZone {
    /// The constructor of a rule's start and end (month, day, day of the week, time, time mode); none where it
    /// throws.
    fn new(raw_offset: i32, p: &[i32; 10], dst_savings: i32) -> Option<SimpleTimeZone> {
        let use_daylight = p[1] != 0 && p[6] != 0;
        let start = decode(p[0], p[1], p[2], p[3], p[4])?;
        let end = decode(p[5], p[6], p[7], p[8], p[9])?;
        if dst_savings <= 0 {
            return None;
        }
        Some(SimpleTimeZone { raw_offset, dst_savings, use_daylight, start, end })
    }

    /// `getOffset(long)` (`getOffsets(date, null)`) with no year cached: the Gregorian year of the local standard
    /// time, from the table's end on, and that year's start and end of daylight saving.
    fn offset(&self, date: i64) -> i32 {
        let mut offset = self.raw_offset;
        if self.use_daylight {
            // Past the table every instant is after the Gregorian cutover.
            let year =
                crate::calendar::gregorian(date.wrapping_add(i64::from(self.raw_offset)).div_euclid(DAY_MS)).year;
            if year >= 0 {
                offset = self.offset_in(year as i32, date);
            }
        }
        offset
    }

    /// `getOffset(cal, cdate, year, time)` with nothing cached.
    fn offset_in(&self, year: i32, time: i64) -> i32 {
        let mut start = self.start_of(year);
        let mut end = self.end_of(year);
        let mut offset = self.raw_offset;
        if start <= end {
            if time >= start && time < end {
                offset += self.dst_savings;
            }
        } else if time < end {
            start = self.start_of(year.wrapping_sub(1));
            if time >= start {
                offset += self.dst_savings;
            }
        } else if time >= start {
            end = self.end_of(year.wrapping_add(1));
            if time < end {
                offset += self.dst_savings;
            }
        }
        offset
    }

    /// `getStart`.
    fn start_of(&self, year: i32) -> i64 {
        let (mode, month, day, dow, mut time, time_mode) = self.start;
        if time_mode != UTC_TIME {
            time -= self.raw_offset;
        }
        transition(mode, year, month, day, dow, time)
    }

    /// `getEnd`.
    fn end_of(&self, year: i32) -> i64 {
        let (mode, month, day, dow, mut time, time_mode) = self.end;
        if time_mode != UTC_TIME {
            time -= self.raw_offset;
        }
        if time_mode == WALL_TIME {
            time -= self.dst_savings;
        }
        transition(mode, year, month, day, dow, time)
    }
}

/// `decodeStartRule`/`decodeEndRule`: a rule's mode, month, day, day of the week, time and time mode; none where
/// the constructor throws.
fn decode(
    month: i32,
    mut day: i32,
    mut dow: i32,
    time: i32,
    time_mode: i32,
) -> Option<(Mode, i32, i32, i32, i32, i32)> {
    let mut mode = Mode::Dom;
    if day != 0 {
        if !(0..=11).contains(&month) || time < 0 || time > DAY_MS as i32 {
            return None;
        }
        if dow != 0 {
            if dow > 0 {
                mode = Mode::DowInMonth;
            } else {
                dow = -dow;
                if day > 0 {
                    mode = Mode::DowGeDom;
                } else {
                    day = -day;
                    mode = Mode::DowLeDom;
                }
            }
            if dow > 7 {
                return None;
            }
        }
        if mode == Mode::DowInMonth {
            if !(-5..=5).contains(&day) {
                return None;
            }
        } else if day < 1 || day > STATIC_MONTH_LENGTH[month as usize] {
            return None;
        }
    }
    Some((mode, month, day, dow, time, time_mode))
}

/// `SimpleTimeZone.getTransition` on the Gregorian calendar: the rule's day in `year`, in ms, plus `time_of_day`,
/// with the JVM's long arithmetic.
fn transition(mode: Mode, year: i32, month: i32, day: i32, dow: i32, time_of_day: i32) -> i64 {
    let m = month + 1;
    let fixed = match mode {
        Mode::Dom => fixed_date(year, m, day),
        Mode::DowInMonth => {
            let d = if day < 0 { length_of_month(year, m as u32) as i32 } else { 1 };
            nth_day_of_week(day, dow, fixed_date(year, m, d))
        }
        Mode::DowGeDom => nth_day_of_week(1, dow, fixed_date(year, m, day)),
        Mode::DowLeDom => nth_day_of_week(-1, dow, fixed_date(year, m, day)),
    };
    (fixed - EPOCH_OFFSET).wrapping_mul(DAY_MS).wrapping_add(i64::from(time_of_day))
}

/// `GregorianCalendar`'s fixed date (1 January 1 is 1) of a day, the day past the month's end counted on.
fn fixed_date(year: i32, month: i32, day: i32) -> i64 {
    let prev = i64::from(year) - 1;
    let m = i64::from(month);
    let mut days = i64::from(day) + 365 * prev + prev.div_euclid(4) - prev.div_euclid(100)
        + prev.div_euclid(400)
        + (367 * m - 362).div_euclid(12);
    if m > 2 {
        days -= if super::rules::is_leap_year(i64::from(year)) { 1 } else { 2 };
    }
    days
}

/// `AbstractCalendar.getNthDayOfWeek`: the `nth` `dow` (Sunday 1) after the fixed date, or before it where `nth`
/// is negative.
fn nth_day_of_week(nth: i32, dow: i32, fixed: i64) -> i64 {
    if nth > 0 {
        7 * i64::from(nth) + on_or_before_fixed(fixed - 1, dow)
    } else {
        7 * i64::from(nth) + on_or_before_fixed(fixed + 7, dow)
    }
}

/// `AbstractCalendar.getDayOfWeekDateOnOrBefore`.
fn on_or_before_fixed(fixed: i64, dow: i32) -> i64 {
    fixed - (fixed - i64::from(dow - 1)).rem_euclid(7)
}
