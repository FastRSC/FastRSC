//! `WorldPool`: every bot's view of the world merged into one pool per entity class (`npcs`, `players`, `objects`,
//! `walls`, `ground`), keyed as [`MapEntityDto::server_index`] is, and the delta between two pools. The online bots
//! themselves are left out of `players`: a viewer has them from the bot stream. An entity seen by several bots keeps
//! the view of the bot that reported it last time, so two bots a tick apart do not take turns; a bot that sees it
//! beats one that sees it gone (`id` -1).
//!
//! A row is an entity's columns in this order: key, id, x, z, name, dir, inCombat, hp, maxHp, combatLvl, appearance,
//! skulled, dmg, dmgTick, msg, msgTick, bubble, bubbleTick. A flag is 1 or null, and trailing nulls are cut.
//! Thread-safe.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use fastrsc_java::map::LinkedHashMap;
use fastrsc_java::string::to_lower_case;

use crate::dto::{BotLiveDto, MapEntityDto};
use crate::obj::Obj;

const CLASSES: [&str; 5] = ["npcs", "players", "objects", "walls", "ground"];

struct Pools {
    pools: Vec<LinkedHashMap<i32, MapEntityDto>>,
    observers: Vec<HashMap<i32, String>>,
}

pub struct WorldPool {
    inner: Mutex<Pools>,
}

impl Default for WorldPool {
    fn default() -> Self {
        WorldPool::new()
    }
}

impl WorldPool {
    pub fn new() -> WorldPool {
        WorldPool {
            inner: Mutex::new(Pools {
                pools: CLASSES.iter().map(|_| LinkedHashMap::new()).collect(),
                observers: CLASSES.iter().map(|_| HashMap::new()).collect(),
            }),
        }
    }

    /// Takes in the bots' views and returns what changed since the last update, by class: `u`, rows for entities new
    /// to the pool; `p`, `[key, column, value, ...]` for the columns of a row that changed (null when cleared); `r`,
    /// keys that left. None when nothing changed.
    pub fn update(&self, bots: &[BotLiveDto]) -> Option<Obj> {
        let mut inner = self.inner.lock().unwrap();
        let mut own_indices = HashSet::new();
        let mut own_names = HashSet::new();
        for b in bots {
            if let Some(i) = b.server_index
                && b.status.as_deref() == Some("ONLINE")
            {
                own_indices.insert(i);
                own_names.insert(to_lower_case(&b.username));
            }
        }
        let mut delta: Vec<(String, Obj)> = Vec::new();
        for (c, cls) in CLASSES.iter().enumerate() {
            let players = *cls == "players";
            let mut seen_by: HashMap<i32, String> = HashMap::new();
            let mut next: LinkedHashMap<i32, MapEntityDto> = LinkedHashMap::new();
            for b in bots {
                let Some(list) = list_of(b, cls) else { continue };
                for e in list {
                    if players
                        && (own_indices.contains(&e.server_index)
                            || e.name.as_deref().is_some_and(|n| own_names.contains(&to_lower_case(n))))
                    {
                        continue;
                    }
                    let held = next.peek(&e.server_index);
                    if held.is_none_or(|h| {
                        (h.id < 0 && e.id >= 0)
                            || ((h.id < 0) == (e.id < 0)
                                && inner.observers[c].get(&e.server_index) == Some(&b.username))
                    }) {
                        next.put(e.server_index, e.clone());
                        seen_by.insert(e.server_index, b.username.clone());
                    }
                }
            }
            inner.observers[c] = seen_by;
            let prev = std::mem::replace(&mut inner.pools[c], next);
            let next = &inner.pools[c];
            let mut u = Vec::new();
            let mut p = Vec::new();
            for (k, now) in next.iter() {
                let was = prev.peek(k);
                if was == Some(now) {
                    continue;
                }
                let r = row(now);
                match was {
                    Some(was) if was.id == now.id => p.push(Obj::List(patch(&row(was), &r))),
                    _ => u.push(Obj::List(r)),
                }
            }
            let r: Vec<Obj> = prev.keys().filter(|k| !next.contains_key(k)).map(|k| Obj::Int(*k)).collect();
            if !u.is_empty() || !p.is_empty() || !r.is_empty() {
                let mut d = Vec::new();
                if !u.is_empty() {
                    d.push(("u".to_string(), Obj::List(u)));
                }
                if !p.is_empty() {
                    d.push(("p".to_string(), Obj::List(p)));
                }
                if !r.is_empty() {
                    d.push(("r".to_string(), Obj::List(r)));
                }
                delta.push((cls.to_string(), Obj::Map(d)));
            }
        }
        (!delta.is_empty()).then_some(Obj::Map(delta))
    }

    /// The whole pool as one delta: `full` true, and every row under each class's `u`.
    pub fn seed(&self) -> Obj {
        let inner = self.inner.lock().unwrap();
        let mut out = vec![("full".to_string(), Obj::Bool(true))];
        for (c, cls) in CLASSES.iter().enumerate() {
            let u = inner.pools[c].values().map(|e| Obj::List(row(e))).collect();
            out.push((cls.to_string(), Obj::map(vec![("u", Obj::List(u))])));
        }
        Obj::Map(out)
    }
}

fn patch(was: &[Obj], now: &[Obj]) -> Vec<Obj> {
    let mut out = vec![now[0].clone()];
    for col in 1..was.len().max(now.len()) {
        let a = was.get(col).unwrap_or(&Obj::Null);
        let b = now.get(col).unwrap_or(&Obj::Null);
        if a != b {
            out.push(Obj::Int(col as i32));
            out.push(b.clone());
        }
    }
    out
}

fn list_of<'a>(b: &'a BotLiveDto, cls: &str) -> Option<&'a Vec<MapEntityDto>> {
    match cls {
        "npcs" => b.npcs.as_ref(),
        "players" => b.players.as_ref(),
        "objects" => b.objects.as_ref(),
        "walls" => b.wall_objects.as_ref(),
        "ground" => b.ground_items.as_ref(),
        _ => None,
    }
}

fn row(e: &MapEntityDto) -> Vec<Obj> {
    let mut cols: Vec<Obj> = vec![
        Obj::Int(e.server_index),
        Obj::Int(e.id),
        Obj::Int(e.x),
        Obj::Int(e.z),
        e.name.clone().into(),
        e.dir.into(),
        if e.in_combat { Obj::Int(1) } else { Obj::Null },
        e.hp.into(),
        e.max_hp.into(),
        e.combat_lvl.into(),
        e.appearance.clone().into(),
        if e.skulled == Some(true) { Obj::Int(1) } else { Obj::Null },
        e.dmg.into(),
        e.dmg_tick.into(),
        e.msg.clone().into(),
        e.msg_tick.into(),
        e.bubble.into(),
        e.bubble_tick.into(),
    ];
    while cols.last().is_some_and(|c| matches!(c, Obj::Null)) {
        cols.pop();
    }
    cols
}
