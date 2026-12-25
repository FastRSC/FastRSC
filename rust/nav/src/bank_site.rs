//! `BankSite`: a bank the planner may route a stop to.

use fastrsc_game_data::geometry::Point;

/// The dearest a stop may be priced, 100,000 ticks: low enough that a route's int weight cannot overflow with two
/// stops on it.
pub const MAX_COST: i32 = 1_000_000;

pub const COST_RULE: &str = "a bank stop's cost is a price from 0 to 1000000 deci-ticks";

/// A bank: `name` the key a `NavPolicy` re-prices a stop here by, `tile` where the stop is planned, `cost` what a stop
/// adds to the walk, in deci-ticks (10 to a tick), from 0 to [`MAX_COST`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BankSite {
    pub name: String,
    pub tile: Point,
    pub cost: i32,
}

impl BankSite {
    /// Java's constructor, whose `IllegalArgumentException` is the error.
    pub fn new(name: impl Into<String>, tile: Point, cost: i32) -> Result<BankSite, String> {
        let name = name.into();
        if !valid_cost(cost) {
            return Err(format!("bank {name} costs {cost} — {COST_RULE}"));
        }
        Ok(BankSite { name, tile, cost })
    }
}

pub fn valid_cost(cost: i32) -> bool {
    (0..=MAX_COST).contains(&cost)
}
