//! `PublicTransports`: the world's transports as anyone may be shown them, `api/map/transports.json`: where each is
//! taken, where it lands, what it is called, its fare and what it needs, in the game's terms. What only routing reads
//! (costs, weights, policy switches, the registry's names, notes, server player-cache keys, survival margins) is left
//! out, and so is a transport with no place on the map, such as a teleport spell.
//!
//! The file is [`File`]. Transports taken at one place, of one kind and under one title, share a `place`:
//! `[kind, title, x, z, object, dir, npc, routes]`, `kind` an index into `kinds`, `title` into `text`, `(x, z)` the
//! tile it is taken at (its object, its wall or its first entry tile), `object` and `dir` the scenery it is (else -1
//! and 0), `npc` the NPC it is (else -1). Each route is `[action, x, z, fare, needs, fromX, fromZ]`: `action` the text
//! of what is done, `(x, z)` the landing, `fare` and `needs` texts or -1 for none, and `(fromX, fromZ)` where it is
//! taken from, the tile its transport stands the player on. Every z is absolute, the floor folded in
//! ([`FLOOR_HEIGHT`] to a floor).

use std::collections::HashMap;

use fastrsc_account_data::container::{MutableBank, MutableInventory};
use fastrsc_account_data::eligibility::Snapshot;
use fastrsc_account_data::quest::{MutableQuests, QuestId};
use fastrsc_account_data::stats::{MutableStats, Skill};
use fastrsc_game_data::defs::NpcDef;
use fastrsc_game_data::defs::scenery_locs;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::FLOOR_HEIGHT;
use fastrsc_java::format::{self, Arg};
use fastrsc_java::{character, string};
use fastrsc_map::json::Value;
use fastrsc_nav::eligibility::eligibility_inputs::{Fact, Kind as FactKind};
use fastrsc_nav::probe::transport_labels;
use fastrsc_nav::transport::Transport;
use fastrsc_nav::transports::all_transports;
use fastrsc_nav::transports::engage_spec::Target;
use fastrsc_nav::transports::spec::transport_def::Registry;

/// The kinds a place is drawn as, by its index in [`File::kinds`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(non_camel_case_types)]
pub enum Kind {
    STAIRS,
    DOOR,
    BOAT,
    GLIDER,
    SHORTCUT,
    TELEPORT,
    OTHER,
}

impl Kind {
    pub const VALUES: [Kind; 7] =
        [Kind::STAIRS, Kind::DOOR, Kind::BOAT, Kind::GLIDER, Kind::SHORTCUT, Kind::TELEPORT, Kind::OTHER];

    fn ordinal(self) -> usize {
        Kind::VALUES.iter().position(|&k| k == self).expect("a kind")
    }

    fn key(self) -> String {
        format!("{self:?}").to_lowercase()
    }
}

/// `api/map/transports.json`: the kinds' names, the text table and the places.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub kinds: Vec<String>,
    pub text: Vec<String>,
    pub places: Vec<Value>,
}

impl File {
    /// The record as Jackson writes it.
    pub fn to_value(&self) -> Value {
        Value::Object(vec![
            ("kinds".to_string(), Value::Array(self.kinds.iter().map(Value::str).collect())),
            ("text".to_string(), Value::Array(self.text.iter().map(Value::str).collect())),
            ("places".to_string(), Value::Array(self.places.clone())),
        ])
    }
}

/// Further than this many tiles, a crossing on one floor is no walk past an obstacle but a jump across the map.
pub const FAR: i32 = 40;

const H: i32 = FLOOR_HEIGHT;

// The words of a registry constant that name a crossing by water; Holgart sails the fishing platform's boat, and the
// banana crates are stowed on a ship.
const BOAT_WORDS: [&str; 6] = ["SHIP", "BOAT", "ROWBOAT", "RAFT", "HOLGART", "BANANA"];

type Route = [i64; 7];

struct Place {
    kind: Kind,
    title: String,
    x: i32,
    z: i32,
    object: i32,
    dir: i32,
    npc: i32,
    routes: Vec<Route>,
}

struct Builder<'a> {
    data: &'a ServerData,
    registry: HashMap<&'static str, Registry>,
    scenery_at: HashMap<(i32, i32), &'a scenery_locs::Loc>,
    text: Vec<String>,
    text_index: HashMap<String, usize>,
    places: Vec<Place>,
    place_index: HashMap<String, usize>,
}

/// The public transports of `data`'s world, as its registry builds them.
pub fn of(data: &ServerData) -> File {
    let mut b = Builder::new(data);
    for t in all_transports::default_registry(data).iter() {
        b.add(t.as_ref());
    }
    b.file()
}

impl<'a> Builder<'a> {
    fn new(data: &'a ServerData) -> Builder<'a> {
        let mut registry = HashMap::new();
        for d in all_transports::all_defs() {
            registry.insert(d.name(), d.registry());
        }
        let mut scenery_at = HashMap::new();
        for loc in data.scenery_locs() {
            scenery_at.entry((loc.pos.x, loc.pos.y)).or_insert(loc);
        }
        Builder {
            data,
            registry,
            scenery_at,
            text: Vec::new(),
            text_index: HashMap::new(),
            places: Vec::new(),
            place_index: HashMap::new(),
        }
    }

    fn add(&mut self, t: &dyn Transport) {
        let entries = t.entries();
        let Some(&entry) = entries.first() else {
            return;
        };
        let landing = t.destination_from(entry);
        let name = t.name();
        let constant = &name[..name.find(['#', '@']).unwrap_or(name.len())];
        let mut at = entry;
        let mut object = -1;
        let mut dir = 0;
        let mut npc = -1;
        let mut title: Option<String> = None;
        let anchor = t.scenery_anchor();
        let wall = t.boundary();
        let target = t.engage_spec().map(|d| d.target);
        if let Some(anchor) = anchor {
            at = anchor;
            let loc = self.scenery_at.get(&(anchor.x, anchor.y)).copied();
            if let Some(loc) = loc
                && let Some(def) = self.data.object(loc.id)
            {
                object = loc.id;
                dir = loc.direction;
                title = def.name.clone();
            }
        } else if let Some(wall) = wall {
            at = Point::of(wall.x, wall.y);
            title = self.data.door_defs().get(wall.boundary_id).and_then(|def| def.name.clone());
        }
        let mut npc_def: Option<&NpcDef> = None;
        if let Some(Target::Npcs(n)) = &target
            && let Some(&first) = n.npc_ids.first()
        {
            npc_def = self.data.npc(first);
            if let Some(def) = npc_def
                && anchor.is_none()
                && wall.is_none()
            {
                npc = def.id;
                title = def.name.clone();
            }
        }
        let kind = kind_of(self.registry.get(constant).copied(), constant, title.as_deref(), entry, landing);
        let action = self.action(t, kind, npc_def);
        let title = match title {
            Some(t) if !string::is_blank(&t) => t,
            _ => action.clone().unwrap_or_else(|| words(kind).to_string()),
        };
        let title = capitalised(string::trim(&title));
        let fare = self.fare(t, entry);
        let needs = t.prereq().render(&mut |f, negated| self.word(f, negated, &fare));
        let place_key = format!("{kind:?}|{title}|{}|{}", at.x, at.y);
        let p = match self.place_index.get(&place_key) {
            Some(&i) => i,
            None => {
                self.places.push(Place {
                    kind,
                    title: title.clone(),
                    x: at.x,
                    z: at.y,
                    object,
                    dir,
                    npc,
                    routes: Vec::new(),
                });
                self.place_index.insert(place_key, self.places.len() - 1);
                self.places.len() - 1
            }
        };
        let action_text = match &action {
            Some(a) if *a != title => a.clone(),
            _ => String::new(),
        };
        let action_index = self.index(&action_text);
        let fare_index = if fare.is_empty() {
            -1
        } else {
            let text = self.fare_text(&fare);
            self.index(&text) as i64
        };
        let needs_index = match &needs {
            None => -1,
            Some(n) => self.index(n) as i64,
        };
        let route: Route = [
            action_index as i64,
            i64::from(landing.x),
            i64::from(landing.y),
            fare_index,
            needs_index,
            i64::from(entry.x),
            i64::from(entry.y),
        ];
        let routes = &mut self.places[p].routes;
        if !routes.contains(&route) {
            routes.push(route);
        }
    }

    fn file(mut self) -> File {
        let places = std::mem::take(&mut self.places);
        let mut out = Vec::with_capacity(places.len());
        for p in places {
            let title = self.index(&p.title);
            let routes = p.routes.iter().map(|r| Value::Array(r.iter().map(|&v| Value::Int(v)).collect())).collect();
            out.push(Value::Array(vec![
                Value::Int(p.kind.ordinal() as i64),
                Value::Int(title as i64),
                Value::Int(i64::from(p.x)),
                Value::Int(i64::from(p.z)),
                Value::Int(i64::from(p.object)),
                Value::Int(i64::from(p.dir)),
                Value::Int(i64::from(p.npc)),
                Value::Array(routes),
            ]));
        }
        File { kinds: Kind::VALUES.iter().map(|k| k.key()).collect(), text: self.text, places: out }
    }

    // The map's label of the transport, its NPC named as the world names it; none where it has no verb.
    fn action(&self, t: &dyn Transport, kind: Kind, npc: Option<&NpcDef>) -> Option<String> {
        let mut label = transport_labels::of(t, self.data);
        if label == t.name() {
            return None;
        }
        if label.starts_with("Command ") {
            // An NPC's menu command, which the server data names only by its number.
            return if kind == Kind::TELEPORT {
                Some(match label.find(", ") {
                    None => "Teleport".to_string(),
                    Some(comma) => format!("Teleport{}", &label[comma..]),
                })
            } else {
                None
            };
        }
        if let Some(name) = npc.and_then(|n| n.name.as_deref()) {
            let lower = string::to_lower_case(name);
            if let Some(i) = label.find(&lower) {
                label = format!("{}{}{}", &label[..i], name, &label[i + lower.len()..]);
            }
        }
        Some(label)
    }

    // What one use takes from a fresh account standing at the entry: its fare in the world's items. A charge takes no
    // item. In the order the fare first names each item.
    fn fare(&self, t: &dyn Transport, entry: Point) -> Vec<(i32, i64)> {
        let fresh = Snapshot::new(
            self.data,
            MutableInventory::new().snapshot(),
            MutableBank::new().snapshot(),
            MutableStats::new().snapshot(),
            MutableQuests::new().snapshot(),
            entry,
        );
        let mut out: Vec<(i32, i64)> = Vec::new();
        for c in t.consumes(&fresh) {
            if c.charge().is_none() {
                match out.iter_mut().find(|(id, _)| *id == c.id) {
                    Some(e) => e.1 += c.count,
                    None => out.push((c.id, c.count)),
                }
            }
        }
        out
    }

    fn fare_text(&self, fare: &[(i32, i64)]) -> String {
        let parts: Vec<String> = fare.iter().map(|&(item, count)| self.counted(count, item)).collect();
        parts.join(", ")
    }

    fn counted(&self, count: i64, item: i32) -> String {
        let name = self.data.item_defs().name_of(item);
        if count <= 1 {
            name
        } else {
            format::format("%,d %s", &[Arg::Long(count), Arg::Str(&name)]).expect("a valid format")
        }
    }

    /// A fact as a player would put it; none for one that holds for anyone as far as the map says: no game fact (a
    /// player-cache key negated, a routing policy, the hits the planner keeps in hand, room in the pack), or nothing
    /// to say (a level of 1, carrying what the fare takes). A player-cache key that must be set is "an unlock".
    fn word(&self, f: &Fact, negated: bool, fare: &[(i32, i64)]) -> Option<String> {
        let quest = match f.kind {
            FactKind::QUEST_AT_LEAST | FactKind::QUEST_COMPLETE | FactKind::QUEST_EQUALS => QuestId::name_of(f.item_id),
            _ => String::new(),
        };
        let item = if f.item_id > 0 { self.data.item_defs().name_of(f.item_id) } else { String::new() };
        let n = f.threshold;
        let counted = |n: i32| self.counted(i64::from(n), f.item_id);
        match f.kind {
            FactKind::CARRIED_AT_LEAST => {
                if !negated {
                    let fared = fare.iter().find(|(id, _)| *id == f.item_id).map_or(0, |e| e.1);
                    return if fared >= i64::from(n) {
                        None
                    } else if n <= 1 {
                        Some(item)
                    } else {
                        Some(counted(n))
                    };
                }
                Some(if n <= 1 { format!("no {item}") } else { format!("under {}", counted(n)) })
            }
            FactKind::NOT_CARRYING => {
                if !negated {
                    return Some(if n <= 0 { format!("no {item}") } else { format!("at most {}", counted(n)) });
                }
                Some(format!("over {}", counted(n)))
            }
            FactKind::WEARING => Some(format!("{}{item}", if negated { "not wearing " } else { "wearing " })),
            FactKind::SKILL_AT_LEAST | FactKind::BASE_SKILL_AT_LEAST => {
                let s = f.skill.expect("a skill fact has its skill");
                let skill = capitalised(&string::to_lower_case(s.name()));
                if s == Skill::HITS || (n <= 1 && !negated) {
                    return None;
                }
                Some(if negated { format!("{skill} under {n}") } else { format!("{skill} {n}") })
            }
            // A stage below 0 is one of the quest's ends; stage 0 is every account's.
            FactKind::QUEST_AT_LEAST => {
                if n < 0 {
                    Some(format!("{quest}{}", if negated { " not complete" } else { " complete" }))
                } else if n == 0 {
                    if negated { Some("never".to_string()) } else { None }
                } else if n == 1 {
                    Some(format!("{quest}{}", if negated { " not started" } else { " started" }))
                } else if negated {
                    Some(format!("before {quest} stage {n}"))
                } else {
                    Some(format!("{quest} stage {n}+"))
                }
            }
            FactKind::QUEST_COMPLETE => Some(format!("{quest}{}", if negated { " not complete" } else { " complete" })),
            FactKind::QUEST_EQUALS => {
                let stage = if n < 0 { format!("{quest} complete") } else { format!("{quest} stage {n}") };
                Some(if negated { format!("not at {stage}") } else { stage })
            }
            FactKind::CARRYING_MELEE_WEAPON => {
                Some((if negated { "no melee weapon" } else { "a melee weapon" }).to_string())
            }
            FactKind::NOT_CARRYING_COMBAT_GEAR
            | FactKind::NOT_CARRYING_TOMB_BANNED
            | FactKind::NOT_CARRYING_MAGE_ARENA_BANNED => {
                if negated {
                    None
                } else {
                    Some(f.display(Some(self.data.item_defs())))
                }
            }
            FactKind::QUEST_POINTS_AT_LEAST => Some(format!("{}{n} quest points", if negated { "under " } else { "" })),
            FactKind::TOTAL_LEVEL_AT_LEAST => Some(format!("total level {}{n}", if negated { "under " } else { "" })),
            FactKind::CACHE_BOOL | FactKind::CACHE_INT_AT_LEAST | FactKind::CACHE_INT_EQUALS => {
                if negated {
                    None
                } else {
                    Some("an unlock".to_string())
                }
            }
            FactKind::OWNED_AT_LEAST => Some(if n <= 1 {
                format!("{}{item}", if negated { "no " } else { "owning " })
            } else {
                format!("{}{}", if negated { "under " } else { "owning " }, counted(n))
            }),
            FactKind::IN_GROUP => None,
            FactKind::ROOM_FOR | FactKind::TELEPORT_SPELLS_ALLOWED | FactKind::TELEPORT_JEWELLERY_ALLOWED => None,
        }
    }

    fn index(&mut self, s: &str) -> usize {
        if let Some(&i) = self.text_index.get(s) {
            return i;
        }
        self.text.push(s.to_string());
        self.text_index.insert(s.to_string(), self.text.len() - 1);
        self.text.len() - 1
    }
}

/// What a transport is drawn as: by its registry, and where that does not say, by how far it goes. A boat and a glider
/// are told apart from the other routes by the registry constant's name, or by the name of `thing`, the object or NPC
/// taken (a ship, a raft).
pub fn kind_of(registry: Option<Registry>, constant: &str, thing: Option<&str>, entry: Point, landing: Point) -> Kind {
    let reach = (entry.x - landing.x).abs().max((entry.y % H - landing.y % H).abs());
    let climbs = entry.y / H != landing.y / H;
    if registry == Some(Registry::Climbs) || registry == Some(Registry::LadderSpecials) {
        return Kind::STAIRS;
    }
    let words: Vec<&str> = constant.split('_').collect();
    if !words.contains(&"LADDER") && !words.contains(&"DOOR") && !words.contains(&"GATE") {
        if words.contains(&"GLIDER") {
            return Kind::GLIDER;
        }
        let upper = thing.map(string::to_upper_case);
        let named: Vec<&str> = match &upper {
            None => Vec::new(),
            Some(u) => u.split(|c: char| !c.is_ascii_uppercase()).collect(),
        };
        if BOAT_WORDS.iter().any(|w| words.contains(w) || named.contains(w)) {
            return Kind::BOAT;
        }
        if words.contains(&"CART") {
            return Kind::OTHER;
        }
    }
    if matches!(
        registry,
        Some(
            Registry::Portals
                | Registry::Levers
                | Registry::SpiritTreeRoutes
                | Registry::ItemUses
                | Registry::ItemTeleports
                | Registry::TeleportSpellRoutes
        )
    ) {
        return Kind::TELEPORT;
    }
    if reach > FAR {
        return Kind::TELEPORT;
    }
    if matches!(registry, Some(Registry::SpecialDoor | Registry::MenuDoors | Registry::WallCrossings)) {
        return Kind::DOOR;
    }
    if matches!(
        registry,
        Some(
            Registry::AgilityObstacles
                | Registry::JungleTrees
                | Registry::Vines
                | Registry::Webs
                | Registry::FlameWalls
        )
    ) {
        return Kind::SHORTCUT;
    }
    if registry == Some(Registry::NpcRoutes) {
        return Kind::OTHER;
    }
    if climbs {
        return Kind::STAIRS;
    }
    if reach <= 2 { Kind::DOOR } else { Kind::SHORTCUT }
}

fn words(kind: Kind) -> &'static str {
    match kind {
        Kind::STAIRS => "Stairs",
        Kind::DOOR => "Door",
        Kind::BOAT => "Boat",
        Kind::GLIDER => "Glider",
        Kind::SHORTCUT => "Shortcut",
        Kind::TELEPORT => "Teleport",
        Kind::OTHER => "Transport",
    }
}

fn capitalised(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let first = char::from_u32(character::to_upper_case(first as u32)).expect("a char");
            format!("{first}{}", chars.as_str())
        }
    }
}
