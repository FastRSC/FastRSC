//! `openrsc.nav.transports.spec.CutBoundary`.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::CollisionMap;
use fastrsc_game_data::world::overlays;

use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::kit;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::jungle_vine_transport::{self, JungleVineTransport};
use crate::transports::web_transport::{self, WebTransport};

const WEB_COST: i32 = 150;

pub(crate) const JUNGLE_COST: i32 = 40;

pub(crate) const WALKAROUND_BUDGET: i32 = 100;

pub(crate) const WOODCUTTING_REQ: i32 = 50;

/// Every placement of a boundary that is cut with a carried item and then stepped through: a web or a jungle vine. A
/// wall on a tile edge opens the crossing between its two flanks; a diagonal boundary fills its own tile, and opens
/// each axis whose two neighbours can be stepped to from that tile.
///
/// A web is cut with a knife or a melee weapon, or, on a world with left-click webs, by clicking it with any weapon or
/// a knife carried; both directions cross. A vine needs Woodcutting 50 and a machete, and the chop moves the player
/// onto the vine's own tile, so a wall-edge vine crosses only towards that tile. A vine is declared only where no walk
/// of 10 steps or fewer reaches the far side.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/CutWeb.java#L30>,
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/CutWeb.java#L51>,
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/woodcutting/WoodcutJungle.java#L65>
/// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/woodcutting/WoodcutJungle.java#L127>.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CutBoundary {
    pub boundary_id: i32,
}

pub fn webs() -> Spec {
    Arc::new(CutBoundary { boundary_id: web_transport::WEB_ID })
}

pub fn vines() -> Spec {
    Arc::new(CutBoundary { boundary_id: jungle_vine_transport::VINE_ID })
}

impl TransportSpec for CutBoundary {
    fn named_by_placement(&self) -> bool {
        true
    }

    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let mut out: Vec<Box<dyn Transport>> = Vec::new();
        for b in env.boundary_locs() {
            if b.id == self.boundary_id {
                Cut { x: b.pos.x, z: b.pos.y, dir: b.direction, boundary_id: self.boundary_id }.crossings(
                    &mut out,
                    env.collision_map(),
                    id,
                    env.world().rules().left_click_webs,
                );
            }
        }
        out
    }
}

struct Cut {
    x: i32,
    z: i32,
    dir: i32,
    boundary_id: i32,
}

impl Cut {
    fn is_web(&self) -> bool {
        self.boundary_id == web_transport::WEB_ID
    }

    fn crossings(&self, out: &mut Vec<Box<dyn Transport>>, map: &CollisionMap, id: &str, click_webs: bool) {
        let gate = if self.is_web() {
            if click_webs { kit::WEB_CUTTER_ANY_WEAPON() } else { kit::WEB_CUTTER() }
        } else {
            Prereq::all(&[
                Prereq::fact(Fact::skill_at_least(Skill::WOODCUTTING, WOODCUTTING_REQ)),
                Prereq::fact(Fact::carried_at_least(item_id::MACHETTE, 1)),
            ])
        };
        let (x, z) = (self.x, self.z);
        match self.dir {
            0 => self.edge(out, x, z - 1, x, z, false, map, &gate, id, click_webs),
            1 => self.edge(out, x - 1, z, x, z, false, map, &gate, id, click_webs),
            2 | 3 => {
                let ns = self.can_cross(map, x, z - 1) && self.can_cross(map, x, z + 1);
                let ew = self.can_cross(map, x - 1, z) && self.can_cross(map, x + 1, z);
                if ns {
                    self.edge(out, x, z - 1, x, z + 1, true, map, &gate, id, click_webs);
                }
                if ew {
                    self.edge(out, x - 1, z, x + 1, z, true, map, &gate, id, click_webs);
                }
            }
            _ => {}
        }
    }

    fn can_cross(&self, map: &CollisionMap, tx: i32, ty: i32) -> bool {
        map.in_bounds(tx, ty) && map.can_step_in(self.x, self.z, tx, ty, &overlays::NONE, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn edge(
        &self,
        out: &mut Vec<Box<dyn Transport>>,
        ax: i32,
        ay: i32,
        bx: i32,
        by: i32,
        step_through: bool,
        map: &CollisionMap,
        gate: &Prereq,
        id: &str,
        click_webs: bool,
    ) {
        if !walkable(map, ax, ay) || !walkable(map, bx, by) {
            return;
        }
        let (x, z, dir) = (self.x, self.z, self.dir);
        if self.is_web() {
            out.push(Box::new(WebTransport::new(id, x, z, dir, ax, ay, bx, by, gate.clone(), WEB_COST, click_webs)));
            out.push(Box::new(WebTransport::new(id, x, z, dir, bx, by, ax, ay, gate.clone(), WEB_COST, click_webs)));
            return;
        }
        if cheap_walk_around_exists(map, ax, ay, bx, by, WALKAROUND_BUDGET) {
            return;
        }
        out.push(Box::new(JungleVineTransport::new(
            id,
            x,
            z,
            dir,
            ax,
            ay,
            bx,
            by,
            step_through,
            gate.clone(),
            JUNGLE_COST,
        )));
        if step_through {
            out.push(Box::new(JungleVineTransport::new(
                id,
                x,
                z,
                dir,
                bx,
                by,
                ax,
                ay,
                step_through,
                gate.clone(),
                JUNGLE_COST,
            )));
        }
    }
}

pub(crate) fn walkable(map: &CollisionMap, x: i32, y: i32) -> bool {
    map.in_bounds(x, y) && !map.fully_blocked(x, y)
}

/// Whether a walk of fewer than `budget / 10` cardinal steps, the obstacle left standing, reaches `(dx, dy)` from
/// `(sx, sy)`.
pub(crate) fn cheap_walk_around_exists(map: &CollisionMap, sx: i32, sy: i32, dx: i32, dy: i32, budget: i32) -> bool {
    let max_steps = budget / 10;
    let mut q: VecDeque<(i32, i32, i32)> = VecDeque::new();
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    q.push_back((sx, sy, 0));
    seen.insert((sx, sy));
    while let Some((cx, cy, steps)) = q.pop_front() {
        if steps >= max_steps {
            continue;
        }
        for (nx, ny) in [(cx, cy - 1), (cx, cy + 1), (cx - 1, cy), (cx + 1, cy)] {
            if !map.in_bounds(nx, ny) || seen.contains(&(nx, ny)) {
                continue;
            }
            if !map.can_step_in(cx, cy, nx, ny, &overlays::NONE, None) {
                continue;
            }
            if nx == dx && ny == dy {
                return true;
            }
            seen.insert((nx, ny));
            q.push_back((nx, ny, steps + 1));
        }
    }
    false
}
