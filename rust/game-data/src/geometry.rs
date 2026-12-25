//! `openrsc.gamedata.geometry`: tiles, rectangles, walk goals and the areas the map and the teleports treat apart.

use std::fmt;
use std::sync::Arc;

use crate::world::collision_map;

pub use targetable::Targetable;

/// `Point`: a tile; `x` grows to the west and `y` to the south, the floors stacked along `y` [`FLOOR_HEIGHT`] apart
/// (WorldLoader.java:531 and Formulae.java:472 at df86308af).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

pub const FLOOR_HEIGHT: i32 = 944;

impl Point {
    pub const UNKNOWN: Point = Point { x: i32::MIN, y: i32::MIN };

    pub const fn of(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    pub fn known(self) -> bool {
        self != Point::UNKNOWN
    }

    pub fn local_y(self) -> i32 {
        self.y.rem_euclid(FLOOR_HEIGHT)
    }

    pub fn chebyshev(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
        (ax.wrapping_sub(bx)).wrapping_abs().max((ay.wrapping_sub(by)).wrapping_abs())
    }

    /// `(int) Math.sqrt(dx * dx + dy * dy)` in Java's int arithmetic: the metric of the server's `withinRange`
    /// (Point.java:408 at df86308af).
    pub fn pythagoras(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
        let dx = ax.wrapping_sub(bx);
        let dy = ay.wrapping_sub(by);
        (f64::from(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)))).sqrt() as i32
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

/// `Rect`: the tiles from `(min_x, min_y)` to `(max_x, max_y)`, both included; made with its corners in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rect {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

impl Rect {
    pub fn of(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Rect {
        let (min_x, max_x) = if min_x > max_x { (max_x, min_x) } else { (min_x, max_x) };
        let (min_y, max_y) = if min_y > max_y { (max_y, min_y) } else { (min_y, max_y) };
        Rect { min_x, min_y, max_x, max_y }
    }

    /// `Rect.of(Point, Point)`.
    pub fn of_points(a: Point, b: Point) -> Rect {
        Rect::of(a.x, a.y, b.x, b.y)
    }

    /// The footprint of a `width` by `height` scenery anchored at its south-west tile, turned by `dir`
    /// (World.java:511 at df86308af).
    pub fn footprint(anchor_x: i32, anchor_y: i32, width: i32, height: i32, dir: i32) -> Rect {
        let (w, h) = if dir != 0 && dir != 4 { (height, width) } else { (width, height) };
        Rect::of(anchor_x, anchor_y, anchor_x + w - 1, anchor_y + h - 1)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }
}

impl fmt::Display for Rect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Rect[({}, {})..({}, {})]", self.min_x, self.min_y, self.max_x, self.max_y)
    }
}

/// `Area`: an inclusive rectangle of tiles, a [`Point`] or a [`Rect`]. Distances and overlaps compare raw
/// coordinates, so they mean something only between areas on the same [`floor`](Area::floor).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Point(Point),
    Rect(Rect),
}

impl Area {
    pub fn min_x(&self) -> i32 {
        match self {
            Area::Point(p) => p.x,
            Area::Rect(r) => r.min_x,
        }
    }

    pub fn min_y(&self) -> i32 {
        match self {
            Area::Point(p) => p.y,
            Area::Rect(r) => r.min_y,
        }
    }

    pub fn max_x(&self) -> i32 {
        match self {
            Area::Point(p) => p.x,
            Area::Rect(r) => r.max_x,
        }
    }

    pub fn max_y(&self) -> i32 {
        match self {
            Area::Point(p) => p.y,
            Area::Rect(r) => r.max_y,
        }
    }

    /// The floor `min_y` is on: 0 for the ground, one more per [`FLOOR_HEIGHT`].
    pub fn floor(&self) -> i32 {
        self.min_y().div_euclid(FLOOR_HEIGHT)
    }

    /// The middle tile, rounded toward the min corner.
    pub fn center(&self) -> Point {
        Point::of((self.min_x() + self.max_x()) / 2, (self.min_y() + self.max_y()) / 2)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.min_x() && x <= self.max_x() && y >= self.min_y() && y <= self.max_y()
    }

    /// Steps, in king moves, between the closest tiles of the two areas; 0 when they overlap.
    pub fn chebyshev(&self, other: &Area) -> i32 {
        let dx = 0.max((other.min_x() - self.max_x()).max(self.min_x() - other.max_x()));
        let dy = 0.max((other.min_y() - self.max_y()).max(self.min_y() - other.max_y()));
        dx.max(dy)
    }

    pub fn grow(&self, r: i32) -> Rect {
        self.grow_xy(r, r)
    }

    pub fn grow_xy(&self, rx: i32, ry: i32) -> Rect {
        Rect::of(self.min_x() - rx, self.min_y() - ry, self.max_x() + rx, self.max_y() + ry)
    }
}

impl From<Point> for Area {
    fn from(p: Point) -> Area {
        Area::Point(p)
    }
}

impl From<Rect> for Area {
    fn from(r: Rect) -> Area {
        Area::Rect(r)
    }
}

impl fmt::Display for Area {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Area::Point(p) => p.fmt(f),
            Area::Rect(r) => r.fmt(f),
        }
    }
}

/// `Dest`: where a walk is asked to end: a tile, a rectangle (any tile in it), one of several areas, or a
/// [`Targetable`] to stand in reach of.
#[derive(Clone, Debug)]
pub enum Dest {
    Area(Area),
    AnyOf(AnyOf),
    Targetable(Arc<dyn Targetable>),
}

impl Dest {
    /// `Dest.anyOf(options...)`.
    pub fn any_of(options: &[Area]) -> Dest {
        Dest::AnyOf(AnyOf::new(options.to_vec()))
    }

    /// Whether standing on the tile counts as having arrived.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        match self {
            Dest::Area(a) => a.contains(x, y),
            Dest::AnyOf(a) => a.contains(x, y),
            Dest::Targetable(t) => t.contains(x, y),
        }
    }

    pub fn contains_point(&self, p: Point) -> bool {
        self.contains(p.x, p.y)
    }
}

impl From<Point> for Dest {
    fn from(p: Point) -> Dest {
        Dest::Area(Area::Point(p))
    }
}

impl From<Rect> for Dest {
    fn from(r: Rect) -> Dest {
        Dest::Area(Area::Rect(r))
    }
}

/// `Dest.AnyOf`: any tile of any of the areas.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AnyOf {
    options: Vec<Area>,
}

impl AnyOf {
    pub fn new(options: Vec<Area>) -> AnyOf {
        AnyOf { options }
    }

    pub fn options(&self) -> &[Area] {
        &self.options
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.options.iter().any(|a| a.contains(x, y))
    }
}

/// `Targetable`: something in the world a player acts on, at the tile `(x, z)`.
pub mod targetable {
    use std::fmt::Debug;

    use super::Point;

    /// As a [`Dest`](super::Dest) it contains only its own tile; the tiles it can be reached from depend on its
    /// [`kind`](Targetable::kind) and the walls around it, and come from
    /// [`CollisionMap::can_engage`](crate::world::CollisionMap::can_engage).
    pub trait Targetable: Debug + Send + Sync {
        fn id(&self) -> i32;

        fn x(&self) -> i32;

        fn z(&self) -> i32;

        fn point(&self) -> Point {
            Point::of(self.x(), self.z())
        }

        fn contains(&self, tx: i32, ty: i32) -> bool {
            tx == self.x() && ty == self.z()
        }

        fn kind(&self) -> Kind;

        /// The facing: 0, 2, 4 or 6 for a scenery, 0 to 3 for a boundary, 0 for the other kinds.
        fn dir(&self) -> i32 {
            0
        }
    }

    /// What the target is and what is done to it, which picks the server's reach rule.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Kind {
        /// An NPC to attack, talk to or use an item on (WalkToMobAction.java:44 at df86308af).
        Npc,
        /// A player to attack, with an NPC's reach (WalkToMobAction.java:44 at df86308af).
        Player,
        /// A player to trade with: within 4 tiles rather than adjacent (PlayerTradeHandler.java:98 at df86308af).
        PlayerTrade,
        /// A player to use an item on: a mob's reach, and the server also checks it can reach the player
        /// (ItemUseOnPlayer.java:50 at df86308af).
        PlayerUse,
        /// GameObjectAction.java:61 at df86308af.
        Scenery,
        /// GameObjectWallAction.java:57 at df86308af.
        Boundary,
        /// GroundItemTake.java:59 at df86308af.
        Ground,
        /// An NPC known by its spawn, at a tile it holds or will hold. Reached as an [`Npc`](Kind::Npc), except that
        /// a diagonal across a blocked corner counts only when the attack would land from there without a side-step.
        NpcSpawn,
    }
}

/// `TeleportRegion`: the tiles a teleport works from: below `wilderness_limit` and outside [`teleport_blocks`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TeleportRegion {
    pub wilderness_limit: i32,
}

impl TeleportRegion {
    /// Teleport spells.
    pub const SPELLS: TeleportRegion = TeleportRegion { wilderness_limit: teleport_blocks::SPELL_WILDERNESS_LIMIT };

    /// Item teleports, such as a charged dragonstone amulet.
    pub const ITEMS: TeleportRegion = TeleportRegion { wilderness_limit: teleport_blocks::ITEM_WILDERNESS_LIMIT };

    pub const fn new(wilderness_limit: i32) -> TeleportRegion {
        TeleportRegion { wilderness_limit }
    }

    pub fn wilderness_limit(&self) -> i32 {
        self.wilderness_limit
    }

    pub fn contains(&self, x: i32, z: i32) -> bool {
        teleport_blocks::castable(x, z, self.wilderness_limit)
    }
}

/// `TeleportBlocks`: where the server refuses a teleport: at or past a wilderness level, and anywhere in the Fisher
/// King realm, on the Grand Tree's ground floor or in the mod room (SpellHandler.java:1821 and
/// DragonstoneAmulet.java:51 at df86308af).
pub mod teleport_blocks {
    use super::wilderness;

    /// The wilderness level from which teleport spells are refused (SpellHandler.java:1821 at df86308af).
    pub const SPELL_WILDERNESS_LIMIT: i32 = 20;

    /// The wilderness level from which item teleports, such as a charged dragonstone amulet, are refused:
    /// `Constants.GLORY_TELEPORT_LIMIT` (Constants.java:89 at df86308af).
    pub const ITEM_WILDERNESS_LIMIT: i32 = 30;

    /// Whether a teleport refused from wilderness level `wilderness_limit` works on the tile.
    pub fn castable(x: i32, z: i32, wilderness_limit: i32) -> bool {
        wilderness::level(x, z) < wilderness_limit && !contains(x, z)
    }

    /// Whether the tile is in a zone where every teleport is refused, whatever the wilderness level: the Fisher
    /// King realm, the Grand Tree's ground floor and the mod room (Point.java:361, Point.java:369 and Point.java:265
    /// at df86308af).
    pub fn contains(x: i32, z: i32) -> bool {
        is_in(x, z, 388, 4, 427, 40)
            || is_in(x, z, 484, 4, 523, 40)
            || is_in(x, z, 411, 976, 519, 984)
            || is_in(x, z, 411, 1920, 518, 1925)
            || is_in(x, z, 410, 158, 422, 170)
            || is_in(x, z, 64, 1639, 80, 1643)
    }

    fn is_in(x: i32, z: i32, x1: i32, z1: i32, x2: i32, z2: i32) -> bool {
        x >= x1 && x <= x2 && z >= z1 && z <= z2
    }
}

/// `HiddenArea`: what the public map does not show: the wilderness, and the rectangle it draws over it.
pub mod hidden_area {
    use super::wilderness;
    use crate::world::collision_map::FLOOR_HEIGHT;

    /// `HiddenArea.Tiles`: the tiles `x0..=x1` by rows `z0..=z1` of every floor.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Tiles {
        pub x0: i32,
        pub x1: i32,
        pub z0: i32,
        pub z1: i32,
    }

    impl Tiles {
        pub fn covers(&self, x: i32, row: i32) -> bool {
            x >= self.x0 && x <= self.x1 && row >= self.z0 && row <= self.z1
        }
    }

    pub const DRAWN: Tiles = Tiles { x0: 47, x1: 336, z0: 95, z1: 430 };

    pub fn hidden(x: i32, z: i32) -> bool {
        drawn(x, z) || wilderness::contains(x, z)
    }

    pub fn drawn(x: i32, z: i32) -> bool {
        DRAWN.covers(x, z.rem_euclid(FLOOR_HEIGHT))
    }
}

/// `Wilderness`: the server's wilderness, by its own arithmetic (Point.java:372 at df86308af).
pub mod wilderness {
    pub fn contains(x: i32, z: i32) -> bool {
        if x >= 336 {
            return false;
        }
        wild(z) > 0
    }

    /// The wilderness level: 1 at the southern edge, rising northward; 0 outside.
    pub fn level(x: i32, z: i32) -> i32 {
        if !contains(x, z) {
            return 0;
        }
        1 + wild(z) / 6
    }

    fn wild(z: i32) -> i32 {
        2203 - (z + (1776 - 944 * (z / 944)))
    }
}

const _: () = assert!(collision_map::FLOOR_HEIGHT == FLOOR_HEIGHT);

#[cfg(test)]
mod tests {
    use super::{TeleportRegion, wilderness};

    /// `TeleportRegionTest`. A column inside the wilderness, where on floor 0 the level is 1 + (427 - z) / 6.
    const X: i32 = 215;

    #[test]
    fn depth_anchors_match_the_server_formula() {
        assert_eq!(0, wilderness::level(X, 500));
        assert_eq!(19, wilderness::level(X, 314));
        assert_eq!(20, wilderness::level(X, 313));
        assert_eq!(29, wilderness::level(X, 254));
        assert_eq!(30, wilderness::level(X, 248));
    }

    #[test]
    fn spells_stop_at_depth_20() {
        assert!(TeleportRegion::SPELLS.contains(X, 500), "outside the wilderness");
        assert!(TeleportRegion::SPELLS.contains(X, 314), "depth 19");
        assert!(!TeleportRegion::SPELLS.contains(X, 313), "depth 20: 'You can't use teleport after level 20'");
    }

    #[test]
    fn items_stop_at_depth_30() {
        assert!(TeleportRegion::ITEMS.contains(X, 313), "depth 20 is fine for an amulet");
        assert!(TeleportRegion::ITEMS.contains(X, 254), "depth 29");
        assert!(!TeleportRegion::ITEMS.contains(X, 248), "depth 30: GLORY_TELEPORT_LIMIT");
    }

    #[test]
    fn grand_tree_ground_floor_is_blocked_edge_to_edge() {
        for r in [TeleportRegion::SPELLS, TeleportRegion::ITEMS] {
            assert!(!r.contains(410, 158));
            assert!(!r.contains(422, 170));
            assert!(r.contains(409, 158), "one west of the box");
            assert!(r.contains(423, 170), "one east of the box");
            assert!(r.contains(416, 158 + 944), "the tree's first floor is outside the box");
        }
    }

    #[test]
    fn fisher_king_realm_is_blocked_on_every_floor() {
        assert!(!TeleportRegion::ITEMS.contains(388, 4));
        assert!(!TeleportRegion::ITEMS.contains(523, 40));
        assert!(!TeleportRegion::ITEMS.contains(414, 11), "where killing the Titan lands the player");
        assert!(!TeleportRegion::ITEMS.contains(415, 980));
        assert!(!TeleportRegion::ITEMS.contains(518, 1925));
        assert!(TeleportRegion::ITEMS.contains(450, 20), "between the two realm halves");
        assert!(TeleportRegion::ITEMS.contains(415, 41), "one south of the realm");
    }

    #[test]
    fn mod_room_is_blocked() {
        assert!(!TeleportRegion::SPELLS.contains(72, 1641));
        assert!(TeleportRegion::SPELLS.contains(72, 1644));
    }

    #[test]
    fn regions_are_values() {
        assert_eq!(TeleportRegion::SPELLS, TeleportRegion::new(20), "one cast source per region: equal by value");
    }
}
