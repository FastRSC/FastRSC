//! `openrsc.nav.transports.spec.ClimbScenery`.

use std::sync::Arc;

use fastrsc_game_data::defs::{ObjectDef, object_tele_points, scenery_locs};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_java::string;

use super::scripted_climb::Placement;
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::prereq::Prereq;
use crate::transport::{self, Transport};
use crate::transports::ladder_specials;
use crate::transports::ladder_transport::{self, LadderTransport};
use crate::transports::scripted_ladder_transport::ScriptedLadderTransport;

/// A climb's cost, in the planner's units of 10 per walked tile.
pub const COST: i32 = 30;

/// Climbing scenery that another handler catches by its id, so the default landing would be wrong; each is declared
/// where it is scripted, or not at all.
pub const SCRIPTED_IDS: &[i32] = &[
    130, 227, 331, 359, 369, 370, 458, 585, 586, 635, 646, 659, 920, 928, 981, 982, 983, 985, 997, 1017, 1021, 1097,
    1098, 244, 649, 648, 776, 249, 732, 750, 751, 752, 753, 816, 836, 838, 862, 863, 864, 865, 866, 872, 709, 677, 629,
    621, 199,
];

/// Every placed scenery whose first command climbs up or down, as the server's default ladder handler takes it: by
/// the command alone. The landing is the object's tele point when the world defines one; else, for a one-tile object,
/// the player's own column one floor up or down; else a fixed tile beside a multi-tile staircase, by its direction.
/// Objects another handler scripts are left out: the ids in [`SCRIPTED_IDS`] and the placements
/// [`ladder_specials`] declares.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L25>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L111>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L286>.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClimbScenery;

pub fn every_climb() -> Spec {
    Arc::new(ClimbScenery)
}

impl TransportSpec for ClimbScenery {
    fn named_by_placement(&self) -> bool {
        true
    }

    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let scripted = ladder_specials::scripted_placements();
        let mut out: Vec<Box<dyn Transport>> = Vec::new();
        for loc in env.scenery_locs() {
            if SCRIPTED_IDS.contains(&loc.id)
                || scripted.contains(&Placement { object_id: loc.id, x: loc.pos.x, z: loc.pos.y })
            {
                continue;
            }
            let def = env.object_defs().get(loc.id);
            if let (Some(def), Some(up)) = (def, climbs_up(def)) {
                out.extend(climb(loc, def, up, env, id));
            }
        }
        out
    }
}

fn climb(loc: &scenery_locs::Loc, def: &ObjectDef, up: bool, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    let map = env.collision_map();
    let object_id = loc.id;
    let x = loc.pos.x;
    let z = loc.pos.y;
    if let Some(over) = tele_point(env.object_tele_points(), x, z) {
        let entries = transport::entries_for(map, x, z, def.width, def.height, loc.direction);
        if entries.is_empty() {
            return Vec::new();
        }
        let mut t = ScriptedLadderTransport::new(object_id, x, z, over.x, over.y, Prereq::always(), COST, entries);
        t.with_placement(id);
        return vec![Box::new(t)];
    }
    if def.height <= 1 {
        // Up from floor 2, or down from the basement, the server keeps the player's y:
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/util/rsc/Formulae.java#L510
        if ladder_transport::new_y(z, up) == z {
            return Vec::new();
        }
        let entries = transport::entries_for(map, x, z, def.width, def.height, loc.direction);
        if entries.is_empty() {
            return Vec::new();
        }
        let mut t = LadderTransport::new(object_id, x, z, up, entries, Prereq::always(), COST);
        t.with_placement(id);
        return vec![Box::new(t)];
    }
    let Some(dst) = staircase_landing(x, z, loc.direction, def.height, up) else {
        return Vec::new();
    };
    let entries = transport::entries_for(map, x, z, def.width, def.height, loc.direction);
    if entries.is_empty() {
        return Vec::new();
    }
    let mut t = ScriptedLadderTransport::new(object_id, x, z, dst.x, dst.y, Prereq::always(), COST, entries);
    t.with_placement(id);
    vec![Box::new(t)]
}

fn tele_point(points: &[object_tele_points::Point], x: i32, z: i32) -> Option<Point> {
    points.iter().find(|p| p.x == x && p.y == z).map(|p| Point::of(p.dest_x, p.dest_y))
}

fn staircase_landing(x: i32, z: i32, dir: i32, height: i32, up: bool) -> Option<Point> {
    let new_y = ladder_transport::new_y(z, up);
    if new_y == z {
        return None;
    }
    let mut rx = x;
    let mut ry = new_y;
    match dir {
        0 => ry -= if up { -height } else { 1 },
        2 => rx -= if up { -height } else { 1 },
        4 => ry += if up { -1 } else { height },
        6 => rx += if up { -1 } else { height },
        _ => {}
    }
    Some(Point::of(rx, ry))
}

pub(crate) fn climbs_up(def: Option<&ObjectDef>) -> Option<bool> {
    let cmd = def?.command1.as_deref()?;
    let lower = string::to_lower_case(cmd);
    let n = string::trim(&lower);
    if n == "climb-up" || n == "climb up" || n == "go up" {
        return Some(true);
    }
    if n == "climb-down" || n == "climb down" || n == "go down" {
        return Some(false);
    }
    None
}
