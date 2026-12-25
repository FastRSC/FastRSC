//! `openrsc.nav.transports.spec.WallTeleport`.

use std::sync::Arc;

use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::CollisionMap;

use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::wall_object_transport::WallObjectTransport;

/// Every placement of a wall the server moves the player across rather than opening: from either flank of a straight
/// wall to the other, and through a diagonal wall's tile between opposite neighbours. Each arm lands by the tile it is
/// fired from, and exists only where both its tiles can be stood on.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L1632>.
#[derive(Clone, Debug)]
pub struct WallTeleport {
    pub boundary_id: i32,
    pub gate: Prereq,
    pub douse_item_id: i32,
    pub diagonals: bool,
    pub note: Option<String>,
}

pub const FLAME_WALL_ID: i32 = 210;

const COST: i32 = 20;

/// The Legends' Quest flame walls, crossed while carrying the magical fire pass, or by using the blessed bowl of pure
/// water on a segment.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java#L131>
/// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java#L254>.
pub fn flame_walls() -> Spec {
    Arc::new(WallTeleport {
        boundary_id: FLAME_WALL_ID,
        gate: Prereq::fact(Fact::carried_at_least(item_id::MAGICAL_FIRE_PASS, 1)),
        douse_item_id: item_id::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER,
        diagonals: true,
        note: None,
    })
}

/// The Underground Pass railings of `boundary_id`, behind `gate`. The handler moves the player through a straight
/// railing only.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java#L277>.
pub fn railings(boundary_id: i32, gate: Prereq) -> Spec {
    Arc::new(WallTeleport { boundary_id, gate, douse_item_id: -1, diagonals: false, note: None })
}

impl TransportSpec for WallTeleport {
    fn named_by_placement(&self) -> bool {
        true
    }

    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let mut out: Vec<Box<dyn Transport>> = Vec::new();
        for b in env.boundary_locs() {
            if b.id == self.boundary_id {
                self.crossings(&mut out, env.collision_map(), id, b.pos.x, b.pos.y, b.direction);
            }
        }
        out
    }
}

impl WallTeleport {
    fn crossings(&self, out: &mut Vec<Box<dyn Transport>>, map: &CollisionMap, id: &str, x: i32, z: i32, dir: i32) {
        if !self.diagonals && dir != 0 && dir != 1 {
            return;
        }
        for [e, d] in arms(x, z, dir) {
            if !walkable(map, e) || !walkable(map, d) {
                continue;
            }
            out.push(Box::new(
                WallObjectTransport::new(
                    self.boundary_id,
                    x,
                    z,
                    vec![e],
                    d.x,
                    d.y,
                    self.gate.clone(),
                    COST,
                    self.note.clone(),
                )
                .with_placement(id)
                .landing_by_entry(),
            ));
            if self.douse_item_id >= 0 {
                let douse = Prereq::fact(Fact::carried_at_least(self.douse_item_id, 1));
                out.push(Box::new(
                    WallObjectTransport::new(self.boundary_id, x, z, vec![e], d.x, d.y, douse, COST, self.note.clone())
                        .with_placement(id)
                        .with_use_item(self.douse_item_id)
                        .landing_by_entry(),
                ));
            }
        }
    }
}

fn arms(x: i32, z: i32, dir: i32) -> Vec<[Point; 2]> {
    match dir {
        0 => vec![[Point::of(x, z), Point::of(x, z - 1)], [Point::of(x, z - 1), Point::of(x, z)]],
        1 => vec![[Point::of(x, z), Point::of(x - 1, z)], [Point::of(x - 1, z), Point::of(x, z)]],
        2 | 3 => vec![
            [Point::of(x, z - 1), Point::of(x, z + 1)],
            [Point::of(x, z + 1), Point::of(x, z - 1)],
            [Point::of(x - 1, z), Point::of(x + 1, z)],
            [Point::of(x + 1, z), Point::of(x - 1, z)],
        ],
        _ => Vec::new(),
    }
}

fn walkable(map: &CollisionMap, t: Point) -> bool {
    map.in_bounds(t.x, t.y) && !map.fully_blocked(t.x, t.y)
}
