//! `LegSearch`'s values: a leg's links and steps, as an [`super::Engine`]'s plans quote them.
//!
//! Java's `LegSearch` is also the seam a plan prices its legs through, made by a `LegSearch.Factory`; its other maker
//! is the walker's, so here the engine plans through its own hierarchy search alone.

use fastrsc_game_data::geometry::{Point, Rect};

/// One step of a leg, in travel order: the tile it reaches, and how. A hop names its transport, in registry order,
/// with the tile it is taken from and the tile it lands on, which can lie a tile or two off `at`. A seam crossing names
/// the span the walk may cross by. Any other link is a waypoint of the search's own, no step of a route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub at: Point,
    /// The hop's transport, or [`Link::NONE`].
    pub transport: i32,
    /// The hop's entry tile; none for no hop.
    pub entry: Option<Point>,
    /// The hop's landing tile; none for no hop.
    pub landing: Option<Point>,
    /// The seam crossing's span; none for no crossing.
    pub span: Option<Rect>,
}

impl Link {
    pub const NONE: i32 = -1;

    /// A waypoint at `at`: neither a hop nor a crossing.
    pub fn waypoint(at: Point) -> Link {
        Link { at, transport: Link::NONE, entry: None, landing: None, span: None }
    }

    pub fn hop(&self) -> bool {
        self.transport >= 0
    }
}

/// A leg's links and its own weight and time, read off its route: what a plan quotes once it has chosen the leg. The
/// first link is a waypoint at or near the start, or a hop taken from the start tile itself. A leg to a bank ends on
/// the bank's tile, and a leg from a bank starts on it. A local walk has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Steps {
    pub links: Vec<Link>,
    pub weight: i64,
    pub time: i64,
}
