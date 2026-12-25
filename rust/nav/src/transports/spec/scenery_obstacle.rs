//! `openrsc.nav.transports.spec.SceneryObstacle`.

use std::sync::Arc;

use fastrsc_game_data::defs::scenery_locs;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::overlays;

use super::any_obstacle::AnyObstacle;
use super::rows::{self, OptionKind, Pays, RowOption};
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{self, Transport};
use crate::transports::scripted_ladder_transport::ScriptedLadderTransport;

/// Operate the object on `(x, y)` and be moved to a fixed tile: a quest or agility obstacle. The entries are derived
/// from the object's definition and the collision map: anywhere in the boundary of an object walked onto, else around
/// its footprint. An entry is kept only when the crossing serves it, one step from the landing or in a walking
/// component the landing is not in, and never on the landing.
///
/// `prereq` is none for no gate; `use_item_id` is the item used on the object, or `-1` for a click, and
/// `consume_count` how many of it the use spends; `fare` is a toll the handler takes instead, or none; the `entry`
/// bounds keep this arm to one side of the object; `spawn_direction` is the direction of an object the handler
/// spawns, or `-1` for one the landscape places.
#[derive(Clone, Debug)]
pub struct SceneryObstacle {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub dest_x: i32,
    pub dest_y: i32,
    pub cost: i32,
    pub prereq: Option<Prereq>,
    pub menu_answers: Vec<Vec<String>>,
    pub use_item_id: i32,
    pub consume_count: i32,
    pub fare: Option<Pays>,
    pub command2: bool,
    pub entry_x_min: i32,
    pub entry_x_max: i32,
    pub entry_y_min: i32,
    pub entry_y_max: i32,
    pub spawn_direction: i32,
    pub note: Option<String>,
}

/// Operate the object on `(x, y)`; panics when a used item that is spent and a fare are both given, since the
/// crossing spends one of them.
pub fn obstacle(id: i32, x: i32, y: i32, to: Point, cost: i32, options: &[RowOption]) -> Spec {
    Arc::new(obstacle_record(id, x, y, to, cost, options))
}

/// [`obstacle`] at every placement of `id`; its options exclude the approach bounds.
pub fn obstacle_anywhere(id: i32, to: Point, cost: i32, options: &[RowOption]) -> Spec {
    rows::allow_only(
        "an any-placement quest obstacle",
        options,
        &[
            OptionKind::When,
            OptionKind::Pays,
            OptionKind::UsesItem,
            OptionKind::Answers,
            OptionKind::SecondCommand,
            OptionKind::CanKillAt,
            OptionKind::Note,
        ],
    );
    Arc::new(AnyObstacle { crossing: obstacle_record(id, 0, 0, to, cost, options) })
}

fn obstacle_record(id: i32, x: i32, y: i32, to: Point, cost: i32, options: &[RowOption]) -> SceneryObstacle {
    rows::allow_only(
        "a quest obstacle",
        options,
        &[
            OptionKind::When,
            OptionKind::Pays,
            OptionKind::UsesItem,
            OptionKind::Answers,
            OptionKind::SecondCommand,
            OptionKind::Approach,
            OptionKind::Spawned,
            OptionKind::CanKillAt,
            OptionKind::Note,
        ],
    );
    let when = match rows::find(OptionKind::When, options) {
        Some(RowOption::When(g)) => Some(g.clone()),
        _ => None,
    };
    let kills = match rows::find(OptionKind::CanKillAt, options) {
        Some(RowOption::CanKillAt(hits)) => Some(*hits),
        _ => None,
    };
    let item = match rows::find(OptionKind::UsesItem, options) {
        Some(RowOption::UsesItem { item_id, spend }) => Some((*item_id, *spend)),
        _ => None,
    };
    let fare = rows::pays_of(options);
    if fare.is_some() && item.is_some_and(|(_, spend)| spend > 0) {
        panic!("a quest obstacle spends either its used item or a fare, not both");
    }
    let mut gate: Option<Prereq> = None;
    if let Some((item_id, spend)) = item {
        gate = Some(Prereq::fact(Fact::carried_at_least(item_id, spend.max(1))));
    }
    if let Some(when) = when {
        gate = Some(match gate {
            None => when,
            Some(g) => Prereq::all(&[g, when]),
        });
    }
    if let Some(fare) = fare {
        let paid = Prereq::fact(Fact::carried_at_least(fare.item_id, fare.count));
        gate = Some(match gate {
            None => paid,
            Some(g) => Prereq::all(&[g, paid]),
        });
    }
    if let Some(hits) = kills {
        gate = Some(match gate {
            None => rows::survives(hits),
            Some(g) => Prereq::all(&[g, rows::survives(hits)]),
        });
    }
    let side = rows::approach_of(options);
    let spawned = match rows::find(OptionKind::Spawned, options) {
        Some(RowOption::Spawned(direction)) => Some(*direction),
        _ => None,
    };
    SceneryObstacle {
        id,
        x,
        y,
        dest_x: to.x,
        dest_y: to.y,
        cost,
        prereq: gate,
        menu_answers: rows::answers_of(options),
        use_item_id: item.map_or(-1, |(item_id, _)| item_id),
        consume_count: item.map_or(0, |(_, spend)| spend),
        fare,
        command2: rows::has(OptionKind::SecondCommand, options),
        entry_x_min: side.x_min,
        entry_x_max: side.x_max,
        entry_y_min: side.y_min,
        entry_y_max: side.y_max,
        spawn_direction: spawned.unwrap_or(-1),
        note: rows::note_of(options),
    }
}

impl TransportSpec for SceneryObstacle {
    fn expand(&self, env: &ServerData, constant: &str) -> Vec<Box<dyn Transport>> {
        self.expand_at(env, constant, self.x, self.y)
    }
}

impl SceneryObstacle {
    pub(crate) fn expand_at(&self, env: &ServerData, constant: &str, x: i32, y: i32) -> Vec<Box<dyn Transport>> {
        let map = env.collision_map();
        let defs = env.object_defs();
        let sceneries = env.scenery_locs();
        let dest_comp = map.component_id(self.dest_x, self.dest_y);
        let def = defs.get(self.id);
        let candidates = match def {
            Some(def) if def.typ == 2 || def.typ == 3 => {
                let direction = self.direction(sceneries, x, y);
                if direction < 0 {
                    return Vec::new();
                }
                let rect = transport::walk_on_boundary(x, y, direction, def.width, def.height);
                transport::enumerate_walk_on_entries(map, rect)
            }
            Some(def) if def.width * def.height > 1 => {
                let direction = self.direction(sceneries, x, y);
                if direction < 0 {
                    return Vec::new();
                }
                transport::entries_for(map, x, y, def.width, def.height, direction)
            }
            _ => transport::enumerate_entries(map, x, y),
        };
        let mut entries = Vec::new();
        for e in candidates {
            if e.x < self.entry_x_min || e.x > self.entry_x_max || e.y < self.entry_y_min || e.y > self.entry_y_max {
                continue;
            }
            if e.x == self.dest_x && e.y == self.dest_y {
                continue;
            }
            let one_step = map.can_step_in(e.x, e.y, self.dest_x, self.dest_y, &overlays::NONE, None);
            let mut bridges;
            if map.fully_blocked(e.x, e.y) {
                // A blocked tile has no component of its own: it bridges only when no step off it already walks to
                // the landing.
                bridges = true;
                for c in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
                    let nx = e.x + c[0];
                    let ny = e.y + c[1];
                    if map.in_bounds(nx, ny)
                        && !map.fully_blocked(nx, ny)
                        && map.can_step_in(e.x, e.y, nx, ny, &overlays::NONE, None)
                        && map.component_id(nx, ny) == dest_comp
                    {
                        bridges = false;
                        break;
                    }
                }
            } else {
                bridges = map.component_id(e.x, e.y) != dest_comp;
            }
            if one_step || bridges {
                entries.push(e);
            }
        }
        if entries.is_empty() {
            return Vec::new();
        }
        let p = self.prereq.clone().unwrap_or_else(Prereq::always);
        let mut t = ScriptedLadderTransport::new(self.id, x, y, self.dest_x, self.dest_y, p, self.cost, entries);
        t.with_note(self.note.clone());
        t.with_placement(constant);
        if !self.menu_answers.is_empty() {
            t.with_dialog(self.menu_answers.clone());
        }
        if self.command2 {
            t.using_command2();
        }
        if self.use_item_id >= 0 {
            t.using_item(self.use_item_id);
            if self.consume_count > 0 {
                t.consuming(self.use_item_id, self.consume_count);
            }
        }
        if let Some(fare) = self.fare {
            t.consuming(fare.item_id, fare.count);
        }
        vec![Box::new(t)]
    }

    fn direction(&self, sceneries: &[scenery_locs::Loc], x: i32, y: i32) -> i32 {
        let direction = self.spawn_direction;
        if direction >= 0 {
            return direction;
        }
        sceneries.iter().find(|l| l.id == self.id && l.pos.x == x && l.pos.y == y).map_or(-1, |l| l.direction)
    }
}
