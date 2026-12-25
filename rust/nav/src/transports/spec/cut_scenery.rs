//! `openrsc.nav.transports.spec.CutScenery`.

use std::sync::Arc;

use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::CollisionMap;
use fastrsc_game_data::world::overlays;

use super::cut_boundary;
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::kit;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::object_interact_transport::ObjectInteractTransport;

/// What a chopped tree stands as until it grows back; clicking it moves the player onto it too.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/woodcutting/WoodcutJungle.java#L40>.
pub const JUNGLE_TREE_STUMP: i32 = 1087;

/// Every placement of a jungle tree, chopped from a tile beside it: the chop moves the player onto the tree's tile,
/// and needs Woodcutting 50, a machete and an axe. A tree is declared only where two of its engage tiles have no walk
/// of 10 steps or fewer between them.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/woodcutting/WoodcutJungle.java#L77>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/woodcutting/WoodcutJungle.java#L127>.
#[derive(Clone, Debug)]
pub struct CutScenery {
    pub object_ids: Vec<i32>,
}

pub fn jungle_trees() -> Spec {
    Arc::new(CutScenery { object_ids: vec![1086, 1100, 1099, 1092, 1091] })
}

impl TransportSpec for CutScenery {
    fn named_by_placement(&self) -> bool {
        true
    }

    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let mut out: Vec<Box<dyn Transport>> = Vec::new();
        for s in env.scenery_locs() {
            if self.object_ids.contains(&s.id) {
                crossings(&mut out, env.collision_map(), id, s.id, s.pos.x, s.pos.y);
            }
        }
        out
    }
}

fn crossings(out: &mut Vec<Box<dyn Transport>>, map: &CollisionMap, id: &str, object_id: i32, x: i32, z: i32) {
    let entries = map.engage_tiles_around_in(Rect::of(x, z, x, z), &overlays::NONE);
    if !is_bridge(map, &entries) {
        return;
    }
    let gate = Prereq::all(&[
        Prereq::all(&[
            Prereq::fact(Fact::skill_at_least(Skill::WOODCUTTING, cut_boundary::WOODCUTTING_REQ)),
            Prereq::fact(Fact::carried_at_least(item_id::MACHETTE, 1)),
        ]),
        kit::AXE(),
    ]);
    for n in entries {
        let mut t = ObjectInteractTransport::new(object_id, n.x, n.y, x, z, gate.clone(), cut_boundary::JUNGLE_COST);
        t.at_scenery(x, z).or_scenery(&[JUNGLE_TREE_STUMP]).with_placement(id);
        out.push(Box::new(t));
    }
}

fn is_bridge(map: &CollisionMap, entries: &[Point]) -> bool {
    for i in 0..entries.len() {
        for j in i + 1..entries.len() {
            if !cut_boundary::cheap_walk_around_exists(
                map,
                entries[i].x,
                entries[i].y,
                entries[j].x,
                entries[j].y,
                cut_boundary::WALKAROUND_BUDGET,
            ) {
                return true;
            }
        }
    }
    false
}
