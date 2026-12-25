//! `openrsc.nav.transports.WallObjectTransport`.

use fastrsc_game_data::defs::boundary_locs;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::world::collision_map::CollisionMap;

use crate::eligibility::prereq::Prereq;
use crate::transport::{self, Transport};
use crate::transports::engage_spec::{Action, Boundary, EngageSpec, Target};

/// Operate a wall object, or use an item on it, from one of its entry tiles and be moved to a fixed tile. Every
/// refinement returns a copy; the instance itself does not change.
#[derive(Clone, Debug)]
pub struct WallObjectTransport {
    name: String,
    boundary_id: i32,
    wall_x: i32,
    wall_y: i32,
    entry_tiles: Vec<Point>,
    dest_x: i32,
    dest_y: i32,
    prereq: Prereq,

    cost: i32,
    note: Option<String>,
    placement_id: Option<String>,

    wall_dir: i32,

    use_item_id: i32,
    per_entry: bool,
}

impl WallObjectTransport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        boundary_id: i32,
        wall_x: i32,
        wall_y: i32,
        entry_tiles: Vec<Point>,
        dest_x: i32,
        dest_y: i32,
        prereq: Prereq,
        cost: i32,
        note: Option<String>,
    ) -> WallObjectTransport {
        WallObjectTransport {
            name: String::new(),
            boundary_id,
            wall_x,
            wall_y,
            entry_tiles,
            dest_x,
            dest_y,
            prereq,
            cost,
            note,
            placement_id: None,
            wall_dir: -1,
            use_item_id: -1,
            per_entry: false,
        }
    }

    pub fn with_placement(&self, id: &str) -> WallObjectTransport {
        WallObjectTransport { placement_id: Some(id.to_string()), ..self.clone() }
    }

    /// This crossing fired by using `item_id` on the wall; its arm is named `douse_x_y`.
    pub fn with_use_item(&self, item_id: i32) -> WallObjectTransport {
        WallObjectTransport { use_item_id: item_id, ..self.clone() }
    }

    /// This crossing marked as landing by the tile it is fired from, as a wall the server moves the player across
    /// does, so it must be fired from its planned entry.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L1632>.
    pub fn landing_by_entry(&self) -> WallObjectTransport {
        WallObjectTransport { per_entry: true, ..self.clone() }
    }

    /// This crossing, or, when no entry can be stood on, a copy fired from the walkable tiles beside the wall instead
    /// (a diagonal wall's own tile is blocked). Unchanged when none can be derived.
    pub fn with_walkable_entries(&self, map: &CollisionMap) -> WallObjectTransport {
        for e in &self.entry_tiles {
            if map.in_bounds(e.x, e.y) && !map.fully_blocked(e.x, e.y) && map.component_id(e.x, e.y) != 0 {
                return self.clone();
            }
        }
        let derived = transport::enumerate_entries(map, self.wall_x, self.wall_y);
        if derived.is_empty() {
            return self.clone();
        }
        WallObjectTransport { entry_tiles: derived, ..self.clone() }
    }

    /// This crossing with its wall's direction read off `placements`, from the one placement of its id on its tile.
    /// The server finds a wall by tile and direction; with none or several such placements the direction stays
    /// unknown, `-1`, matching any.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/GameObjectWallAction.java#L51>.
    pub fn with_edge_from(&self, placements: &[boundary_locs::Loc]) -> Box<dyn Transport> {
        if self.wall_dir >= 0 {
            return Box::new(self.clone());
        }
        let mut found = -1;
        for loc in placements {
            if loc.id == self.boundary_id && loc.pos.x == self.wall_x && loc.pos.y == self.wall_y {
                if found >= 0 {
                    return Box::new(self.clone());
                }
                found = loc.direction;
            }
        }
        if found < 0 {
            Box::new(self.clone())
        } else {
            Box::new(WallObjectTransport { wall_dir: found, ..self.clone() })
        }
    }
}

impl Transport for WallObjectTransport {
    fn cost_override_key(&self) -> String {
        match &self.placement_id {
            Some(id) => id.clone(),
            None => self.name.clone(),
        }
    }

    fn landing_depends_on_entry(&self) -> bool {
        self.per_entry
    }

    fn arm(&self) -> Option<String> {
        if self.use_item_id < 0 {
            return None;
        }
        let e = self.entry_tiles[0];
        Some(format!("douse_{}_{}", e.x, e.y))
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entry_tiles.iter().any(|t| t.x == x && t.y == y)
    }

    fn entries(&self) -> Vec<Point> {
        self.entry_tiles.clone()
    }

    fn boundary(&self) -> Option<Boundary> {
        Some(Boundary { boundary_id: self.boundary_id, x: self.wall_x, y: self.wall_y, dir: self.wall_dir })
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(self.dest_x, self.dest_y)
    }

    fn prereq(&self) -> Prereq {
        self.prereq.clone()
    }

    fn cost(&self) -> i32 {
        self.cost
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn assign_name(&mut self, name: String) {
        self.name = name;
    }

    fn note(&self) -> Option<String> {
        self.note.clone()
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        let target = Target::Boundary(self.boundary().expect("a wall object is a boundary"));
        Some(if self.use_item_id >= 0 {
            EngageSpec::of(Action::use_item(self.use_item_id), target)
        } else {
            EngageSpec::of(Action::INTERACT_1, target)
        })
    }
}
