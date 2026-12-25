//! `RulerWorld`: what stands in a realm as the lab's bots read it, the hosted engine's placement (`api/lab/placement.tsv`):
//! the world's rules, its NPC defs and spawns, the scenery and walls the world keeps, its free doors and gates, and what
//! can be gathered there. A row a line, tab-separated.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::Hash;
use std::io::{self, Write};
use std::path::Path;

use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_server::host::live_check;
use fastrsc_server::player::player_events::{self, IdleTimer};
use fastrsc_world::config::ConfigParser;

/// The rows' shape: a change to any row's fields changes it, and the engine's `PLACEMENT_VERSION`.
pub const VERSION: i32 = 3;

const WOODCUT: i32 = 8;
const MINING: i32 = 14;

/// The world of `conf`, a realm's conf on the data root `root`, written to `out`.
pub fn write_file(root: &Path, conf: &str, out: &Path) -> io::Result<()> {
    let server = ServerConf::at(&root.join("conf/server"))?;
    let world = WorldProfile::from_conf_file(&root.join(conf), &[])?;
    let data = {
        let landscape = LandscapeSource::resolve(&server, &world)?;
        ServerData::load(&server, &world, &landscape)?
    };
    let settings = live_check::confs(root, conf, &BTreeMap::new())?;
    let game = ConfigParser::parse(&settings, root, conf).map_err(|e| io::Error::other(format!("{e:?}")))?.game;
    let idle = player_events::idle_timer(game.game_tick, game.idle_timer);
    let mut w = io::BufWriter::new(std::fs::File::create(out)?);
    write(&data, &idle, conf, &mut w)?;
    w.flush()
}

pub fn write(data: &ServerData, idle: &IdleTimer, conf: &str, w: &mut dyn Write) -> io::Result<()> {
    let r = data.world().rules();
    w.write_all(format!("# ruler world of {conf}\n").as_bytes())?;
    row(w, "version", &[VERSION])?;
    let respawn = data.world().respawn();
    row(
        w,
        "rules",
        &[
            r.game_tick_ms,
            bit(r.fatigue),
            bit(r.batching),
            r.npc_blocking as i32,
            bit(r.equipment_tab),
            respawn.x,
            respawn.y,
            idle.time_out_ticks,
            bit(idle.counts_fights),
            bit(r.quick_bank),
        ],
    )?;
    for id in 0..data.npc_defs().size() {
        if let Some(d) = data.npc_defs().get(id) {
            row(
                w,
                "npc",
                &[id, bit(d.attackable), bit(d.aggressive), d.combat_level, d.hits, d.strength, d.respawn_time],
            )?;
        }
    }
    for s in data.npc_locs() {
        row(w, "spawn", &[s.id, s.start.x, s.start.z])?;
    }
    let mut scenery_ids = BTreeSet::new();
    for s in registered(data.scenery_locs(), |l| vec![l.pos.x, l.pos.y]) {
        let d = data.object(s.id);
        let width = d.map_or(1, |d| d.width);
        let height = d.map_or(1, |d| d.height);
        row(w, "scenery", &[s.id, s.pos.x, s.pos.y, s.direction, width, height])?;
        scenery_ids.insert(s.id);
    }
    let mut boundary_ids = BTreeSet::new();
    for b in registered(data.boundary_locs(), |l| vec![l.pos.x, l.pos.y, l.direction]) {
        row(w, "wall", &[b.id, b.pos.x, b.pos.y, b.direction])?;
        boundary_ids.insert(b.id);
    }
    for &id in &boundary_ids {
        if data.is_generic_free_door(id) {
            row(w, "door", &[id])?;
        }
    }
    for &id in &scenery_ids {
        let d = data.object(id);
        if let Some(d) = d
            && data.is_generic_free_scenery_door(id)
        {
            row(w, "gate", &[id, d.width, d.height])?;
        }
        if let Some(wood) = data.woodcutting(id) {
            row(w, "gather", &[id, WOODCUT, wood.required_level, wood.log_id, wood.fell, wood.respawn_time])?;
        }
        if let Some(ore) = data.mining(id)
            && ore.ore_id >= 0
        {
            let empties = if r.extended_mining_rocks { ore.depletion } else { 100 };
            row(w, "gather", &[id, MINING, ore.required_level, ore.ore_id, empties, ore.respawn_time])?;
        }
    }
    Ok(())
}

/// The locations the world keeps of `locs`, in their order: a later one at the same `place` (a scenery's tile, a
/// boundary's tile and side) takes the earlier's, as the world registers them (`Population.register`).
pub fn registered<L, K: Eq + Hash>(locs: &[L], place: impl Fn(&L) -> K) -> Vec<&L> {
    let mut last: HashMap<K, usize> = HashMap::new();
    for (i, l) in locs.iter().enumerate() {
        last.insert(place(l), i);
    }
    locs.iter().enumerate().filter(|(i, l)| last[&place(l)] == *i).map(|(_, l)| l).collect()
}

fn bit(b: bool) -> i32 {
    i32::from(b)
}

fn row(w: &mut dyn Write, kind: &str, values: &[i32]) -> io::Result<()> {
    let mut s = String::from(kind);
    for v in values {
        s.push('\t');
        s.push_str(&v.to_string());
    }
    s.push('\n');
    w.write_all(s.as_bytes())
}
