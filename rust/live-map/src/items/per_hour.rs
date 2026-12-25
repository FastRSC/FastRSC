//! `PerHour`: a rate per hour rounded as it is shown: to whole units below 1k, hundreds below 10k, thousands below
//! 1m, hundred-thousands below 10m and millions above. A decaying rate moves on every sample, so a record holding it
//! unrounded never equals its last read.

pub fn shown(per_hour: f64) -> f64 {
    let a = per_hour.abs();
    let step = if a >= 1e7 {
        1e6
    } else if a >= 1e6 {
        1e5
    } else if a >= 1e4 {
        1e3
    } else if a >= 1e3 {
        100.0
    } else {
        1.0
    };
    fastrsc_java::number::round(per_hour / step) as f64 * step
}

/// Each rate of `per_hour` shown, in its order.
pub fn shown_all(per_hour: &[(String, f64)]) -> Vec<(String, f64)> {
    per_hour.iter().map(|(k, v)| (k.clone(), shown(*v))).collect()
}
