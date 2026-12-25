//! `openrsc.nav.transports.AllTransports`: the transport registry: every registry enum's constants, and the
//! transports they expand to in a world.
//!
//! Each transport is declared by exactly one [`TransportDef`] constant, and its name derives from that constant
//! ([`named`], [`named_by_placement`]). A name is what a cost override or a prohibition addresses and what a route hop
//! carries.

use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::spec::transport_def::TransportDef;
use super::{
    agility_obstacles, climbs, flame_walls, item_teleports, item_uses, jungle_trees, ladder_specials, levers,
    menu_doors, npc_routes, portals, quest_obstacles, scenery_crossings, special_crossings, special_door,
    spirit_tree_routes, teleport_spell_routes, vines, wall_crossings, webs,
};
use super::{
    agility_obstacles::AgilityObstacles, climbs::Climbs, flame_walls::FlameWalls, item_teleports::ItemTeleports,
    item_uses::ItemUses, jungle_trees::JungleTrees, ladder_specials::LadderSpecials, levers::Levers,
    menu_doors::MenuDoors, npc_routes::NpcRoutes, portals::Portals, quest_obstacles::QuestObstacles,
    scenery_crossings::SceneryCrossings, special_crossings::SpecialCrossings, special_door::SpecialDoor,
    spirit_tree_routes::SpiritTreeRoutes, teleport_spell_routes::TeleportSpellRoutes, vines::Vines,
    wall_crossings::WallCrossings, webs::Webs,
};
use crate::log;
use crate::transport::{Transport, downcast, downcast_mut};
use crate::transports::npc_talk_transport::NpcTalkTransport;
use crate::transports::object_interact_transport::ObjectInteractTransport;
use crate::transports::wall_object_transport::WallObjectTransport;

fn push_all<T: TransportDef + 'static>(defs: &mut Vec<&'static dyn TransportDef>, values: &'static [T]) {
    for v in values {
        defs.push(v);
    }
}

/// Every constant of every registry. Built without a world, once, which panics when two registries declare the same
/// name. The registries are listed by hand, as Java lists them.
pub fn all_defs() -> &'static [&'static dyn TransportDef] {
    static ALL_DEFS: OnceLock<Vec<&'static dyn TransportDef>> = OnceLock::new();
    ALL_DEFS.get_or_init(|| {
        let mut defs: Vec<&'static dyn TransportDef> = Vec::new();
        push_all(&mut defs, Webs::VALUES);
        push_all(&mut defs, Vines::VALUES);
        push_all(&mut defs, Levers::VALUES);
        push_all(&mut defs, SpiritTreeRoutes::VALUES);
        push_all(&mut defs, NpcRoutes::VALUES);
        push_all(&mut defs, FlameWalls::VALUES);
        push_all(&mut defs, JungleTrees::VALUES);
        push_all(&mut defs, QuestObstacles::VALUES);
        push_all(&mut defs, SpecialCrossings::VALUES);
        push_all(&mut defs, TeleportSpellRoutes::VALUES);
        push_all(&mut defs, LadderSpecials::VALUES);
        push_all(&mut defs, Climbs::VALUES);
        push_all(&mut defs, AgilityObstacles::VALUES);
        push_all(&mut defs, SceneryCrossings::VALUES);
        push_all(&mut defs, WallCrossings::VALUES);
        push_all(&mut defs, MenuDoors::VALUES);
        push_all(&mut defs, ItemTeleports::VALUES);
        push_all(&mut defs, SpecialDoor::VALUES);
        push_all(&mut defs, ItemUses::VALUES);
        push_all(&mut defs, Portals::VALUES);
        let mut seen = HashSet::with_capacity(defs.len() * 2);
        let mut duplicates = Vec::new();
        for d in &defs {
            if !seen.insert(d.name()) {
                duplicates.push(d.name());
            }
        }
        if !duplicates.is_empty() {
            panic!("duplicate transport ids across registries: [{}]", duplicates.join(", "));
        }
        defs
    })
}

fn declared_keys() -> &'static HashSet<String> {
    static DECLARED_KEYS: OnceLock<HashSet<String>> = OnceLock::new();
    DECLARED_KEYS.get_or_init(|| {
        let mut keys: HashSet<String> = all_defs().iter().map(|d| d.name().to_string()).collect();
        for d in SpecialDoor::VALUES {
            keys.insert(SpecialDoor::arm_key(d.name(), true));
            keys.insert(SpecialDoor::arm_key(d.name(), false));
        }
        keys
    })
}

fn derived() -> &'static HashSet<&'static str> {
    static DERIVED: OnceLock<HashSet<&'static str>> = OnceLock::new();
    DERIVED.get_or_init(|| all_defs().iter().filter(|d| d.spec().named_by_placement()).map(|d| d.name()).collect())
}

/// Whether `key` names a transport in some world: a constant, a [`SpecialDoor`] arm, or, for a constant derived from
/// every placement, one placement (`C@x_y`), one arm of it (`C@x_y#lowToHigh`, `#highToLow` or an entry `#x_y`) or
/// one direction at every placement (`C#lowToHigh`). Which placements exist is not checked, since that is per world.
pub fn declares(key: &str) -> bool {
    if declared_keys().contains(key) {
        return true;
    }
    match derived_key(key) {
        Some(constant) => derived().contains(constant),
        None => false,
    }
}

/// Java's `([A-Z0-9_]+)(?:@\d+_\d+(?:#(?:lowToHigh|highToLow|\d+_\d+))?|#(?:lowToHigh|highToLow))`, matched
/// whole: the constant it names, or none.
fn derived_key(key: &str) -> Option<&str> {
    let end = key.find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')).unwrap_or(key.len());
    if end == 0 {
        return None;
    }
    let (constant, rest) = key.split_at(end);
    let direction = |s: &str| s == "lowToHigh" || s == "highToLow";
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let tile = |s: &str| s.split_once('_').is_some_and(|(x, y)| digits(x) && digits(y));
    let ok = if let Some(arm) = rest.strip_prefix('#') {
        direction(arm)
    } else if let Some(placed) = rest.strip_prefix('@') {
        match placed.split_once('#') {
            None => tile(placed),
            Some((at, arm)) => tile(at) && (direction(arm) || tile(arm)),
        }
    } else {
        false
    };
    if ok { Some(constant) } else { None }
}

/// Every transport in `env`. Beyond expanding the constants, it pins each NPC-talk transport to the spawns of its
/// NPCs and anchors each object-interact transport not pinned by its row on the nearest placement of its object
/// within 8 tiles of its entry. Built once per world ([`ServerData::kept`]) and shared.
pub fn default_registry(env: &ServerData) -> Arc<Vec<Box<dyn Transport>>> {
    Arc::clone(&env.kept(|env| Registry(Arc::new(build_registry(env)))).0)
}

/// A world's registry, as [`ServerData::kept`] keeps it.
struct Registry(Arc<Vec<Box<dyn Transport>>>);

const LOG: &str = "openrsc.nav.transports.AllTransports";

fn build_registry(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut transports = declared(env);
    let mut pinned = 0;
    for t in &mut transports {
        if let Some(talk) = downcast_mut::<NpcTalkTransport>(t.as_mut()) {
            talk.derive_spawns(env, 15);
            pinned += 1;
        }
    }
    log::info(LOG, || format!("AllTransports: derived spawn indexes for {pinned} npc-talk transports"));
    let mut anchored = 0;
    for t in &mut transports {
        let name = t.name().to_owned();
        let Some(oit) = downcast_mut::<ObjectInteractTransport>(t.as_mut()) else {
            continue;
        };
        if oit.anchor_pinned() {
            continue;
        }
        let mut best_x = 0;
        let mut best_y = 0;
        let mut best_d = i32::MAX;
        for loc in env.scenery_locs() {
            if loc.id != oit.object_id() {
                continue;
            }
            let d = (loc.pos.x - oit.entry_x()).abs().max((loc.pos.y - oit.entry_y()).abs());
            if d < best_d {
                best_d = d;
                best_x = loc.pos.x;
                best_y = loc.pos.y;
            }
        }
        if best_d <= 8 {
            oit.at_scenery(best_x, best_y);
            anchored += 1;
        } else {
            log::warn(LOG, || {
                format!(
                    "AllTransports: no id-{} placement within 8 tiles of entry ({},{}) for '{}' — anchor left at the \
                     entry tile (data suspect)",
                    oit.object_id(),
                    oit.entry_x(),
                    oit.entry_y(),
                    name
                )
            });
        }
    }
    log::info(LOG, || format!("AllTransports: derived scenery anchors for {anchored} object-interact transports"));
    log::info(LOG, || {
        format!("AllTransports: built {} transports from {} declared constants", transports.len(), all_defs().len())
    });
    transports
}

fn declared(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out: Vec<Box<dyn Transport>> = Vec::with_capacity(2300);
    out.extend(special_crossings::all(env));
    out.extend(ladder_specials::all(env));
    out.extend(climbs::all(env));
    out.extend(levers::all(env));
    out.extend(quest_obstacles::all(env));
    out.extend(agility_obstacles::all(env));
    out.extend(teleport_spell_routes::all(env));
    out.extend(special_door::all(env));
    out.extend(npc_routes::all(env));
    out.extend(scenery_crossings::all(env));
    out.extend(wall_crossings::all(env));
    out.extend(menu_doors::all(env));
    out.extend(item_teleports::all(env));
    out.extend(spirit_tree_routes::all(env));
    out.extend(webs::all(env));
    out.extend(vines::all(env));
    out.extend(jungle_trees::all(env));
    out.extend(flame_walls::all(env));
    out.extend(item_uses::all(env));
    out.extend(portals::all(env));
    // The order is each transport's index in the engine, which the nav cache digests: reordering the registries
    // invalidates every cached plane.
    for t in &mut out {
        if let Some(w) = downcast::<WallObjectTransport>(t.as_ref()) {
            *t = w.with_edge_from(env.boundary_locs());
        }
    }
    require_unique_names(&out);
    out
}

/// Names the transports of one constant: the constant itself when there is one, else `CONSTANT#arm`. The arm is the
/// transport's own [`Transport::arm`] when it has one, else `lowToHigh` or `highToLow` for a pair crossing one edge
/// both ways (by x + y, then by x), else its first entry tile `x_y`. Returns `arms`.
pub fn named(constant: &str, mut arms: Vec<Box<dyn Transport>>) -> Vec<Box<dyn Transport>> {
    let pair = is_reverse_pair(&arms);
    let many = arms.len() > 1;
    for t in &mut arms {
        let mut arm = t.arm();
        if arm.is_none() && many {
            let entry = t.entries()[0];
            arm = Some(if pair {
                let dest = t.destination_from(entry);
                let rise = dest.x + dest.y - (entry.x + entry.y);
                let low_to_high = if rise != 0 { rise > 0 } else { dest.x > entry.x };
                (if low_to_high { "lowToHigh" } else { "highToLow" }).to_string()
            } else {
                format!("{}_{}", entry.x, entry.y)
            });
        }
        t.assign_name(match arm {
            None => constant.to_string(),
            Some(a) => format!("{constant}#{a}"),
        });
    }
    arms
}

/// Names the transports of a constant derived from every placement of an object by the placement each engages,
/// `CONSTANT@x_y` (the wall's tile or the scenery's anchor), then within one placement as [`named`] does. The same
/// object on the same tile has the same name in every world. Panics when a transport engages no placement. Returns
/// `arms`, in their order.
pub fn named_by_placement(constant: &str, arms: Vec<Box<dyn Transport>>) -> Vec<Box<dyn Transport>> {
    let count = arms.len();
    let mut placements: Vec<Point> = Vec::new();
    let mut groups: Vec<Vec<(usize, Box<dyn Transport>)>> = Vec::new();
    for (i, t) in arms.into_iter().enumerate() {
        let p = placement_of(t.as_ref());
        match placements.iter().position(|&q| q == p) {
            Some(g) => groups[g].push((i, t)),
            None => {
                placements.push(p);
                groups.push(vec![(i, t)]);
            }
        }
    }
    let mut out: Vec<Option<Box<dyn Transport>>> = (0..count).map(|_| None).collect();
    for (p, group) in placements.into_iter().zip(groups) {
        let (indexes, ts): (Vec<usize>, Vec<Box<dyn Transport>>) = group.into_iter().unzip();
        for (i, t) in indexes.into_iter().zip(named(&placement_key(constant, p), ts)) {
            out[i] = Some(t);
        }
    }
    out.into_iter().map(|t| t.expect("every arm named")).collect()
}

pub fn placement_key(constant: &str, tile: Point) -> String {
    format!("{constant}@{}_{}", tile.x, tile.y)
}

fn placement_of(t: &dyn Transport) -> Point {
    if let Some(wall) = t.boundary() {
        return Point::of(wall.x, wall.y);
    }
    match t.scenery_anchor() {
        Some(anchor) => anchor,
        None => panic!("{} engages no placement to be named by", t.name()),
    }
}

fn is_reverse_pair(arms: &[Box<dyn Transport>]) -> bool {
    if arms.len() != 2 {
        return false;
    }
    let ea = arms[0].entries();
    let eb = arms[1].entries();
    if ea.len() != 1 || eb.len() != 1 {
        return false;
    }
    let a = ea[0];
    let b = eb[0];
    a == arms[1].destination_from(b) && b == arms[0].destination_from(a)
}

fn require_unique_names(transports: &[Box<dyn Transport>]) {
    let mut names = HashSet::new();
    for t in transports {
        if !names.insert(t.name()) {
            panic!("two transports named {}", t.name());
        }
    }
}
