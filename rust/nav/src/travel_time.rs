//! `TravelTime` and `TravelTimes`: how long a trip takes, in deci-ticks, or no route.

use std::fmt;

/// A trip's duration in deci-ticks (a tenth of a game tick), or [`TravelTime::NO_ROUTE`]. Ordered with every
/// duration before no route.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TravelTime(i32);

impl TravelTime {
    pub const NO_ROUTE: TravelTime = TravelTime(-1);
    pub const ZERO: TravelTime = TravelTime(0);

    /// A negative count is no route.
    pub fn of_deci(deci: i32) -> TravelTime {
        if deci < 0 { TravelTime::NO_ROUTE } else { TravelTime(deci) }
    }

    /// Panics on a negative count, or one past `i32::MAX` deci-ticks, as Java's `ofTicks` throws.
    pub fn of_ticks(ticks: i32) -> TravelTime {
        assert!(ticks >= 0, "negative ticks {ticks}; no route is NO_ROUTE");
        TravelTime::of_deci(ticks.checked_mul(10).expect("integer overflow"))
    }

    pub fn is_reachable(&self) -> bool {
        self.0 >= 0
    }

    /// The deci-ticks; none for no route, where Java throws `NoRouteException`.
    pub fn deci(&self) -> Option<i32> {
        (self.0 >= 0).then_some(self.0)
    }

    pub fn ticks(&self) -> Option<i32> {
        self.deci().map(|d| d / 10)
    }

    pub fn deci_or_else(&self, if_no_route: i32) -> i32 {
        if self.0 >= 0 { self.0 } else { if_no_route }
    }

    pub fn ticks_or_else(&self, if_no_route: i32) -> i32 {
        if self.0 >= 0 { self.0 / 10 } else { if_no_route }
    }

    pub fn raw(&self) -> i32 {
        self.0
    }

    pub fn within(&self, max_deci: i32) -> bool {
        self.0 >= 0 && self.0 <= max_deci
    }
}

impl PartialOrd for TravelTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TravelTime {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.0 as u32).cmp(&(other.0 as u32))
    }
}

impl fmt::Display for TravelTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 < 0 { f.write_str("no route") } else { write!(f, "{} deci", self.0) }
    }
}

/// `TravelTimes`: one [`TravelTime`] per destination of a batch, in the batch's order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TravelTimes {
    deci: Vec<i32>,
}

impl TravelTimes {
    pub fn of_deci(deci: Vec<i32>) -> TravelTimes {
        TravelTimes { deci }
    }

    /// A batch of `size`, each no route until set.
    pub fn builder(size: usize) -> TravelTimes {
        TravelTimes { deci: vec![-1; size] }
    }

    pub fn set(mut self, i: usize, t: TravelTime) -> TravelTimes {
        self.deci[i] = t.raw();
        self
    }

    pub fn len(&self) -> usize {
        self.deci.len()
    }

    pub fn is_empty(&self) -> bool {
        self.deci.is_empty()
    }

    pub fn get(&self, i: usize) -> TravelTime {
        TravelTime::of_deci(self.deci[i])
    }

    pub fn concat(&self, more: &TravelTimes) -> TravelTimes {
        let mut both = self.deci.clone();
        both.extend_from_slice(&more.deci);
        TravelTimes { deci: both }
    }

    /// The index of the quickest reachable destination, the first of a tie; none when nothing is reachable.
    pub fn nearest(&self) -> Option<usize> {
        let mut best: Option<usize> = None;
        for (i, &d) in self.deci.iter().enumerate() {
            if d >= 0 && best.is_none_or(|b| d < self.deci[b]) {
                best = Some(i);
            }
        }
        best
    }
}

impl fmt::Display for TravelTimes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[")?;
        for i in 0..self.deci.len() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{}", self.get(i))?;
        }
        f.write_str("]")
    }
}
