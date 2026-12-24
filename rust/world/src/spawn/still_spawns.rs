//! The spawns whose NPC Jagex's recordings show never stepping (`npc-still.tsv`: the spawn and the evidence). A world
//! spawn of that type starting on that start stands still, its box its start tile alone, as the recordings show,
//! a deliberate deviation (design §2, U245).
//! The tile it stands on is its start, Jagex's where U248 moves it ([`super::SpawnTiles`]).

use std::collections::BTreeSet;
use std::sync::OnceLock;

use super::{NpcLoc, int, key, rows};

pub struct StillSpawns;

const RESOURCE: &str = "npc-still.tsv";

fn still() -> &'static BTreeSet<i64> {
    static STILL: OnceLock<BTreeSet<i64>> = OnceLock::new();
    STILL.get_or_init(|| {
        let mut m = BTreeSet::new();
        for (line, f) in rows(crate::resource!("spawn/npc-still.tsv")) {
            if !m.insert(key(int(f[0]), int(f[1]), int(f[2]))) {
                panic!("{RESOURCE} lists a spawn twice: {line}");
            }
        }
        m
    })
}

impl StillSpawns {
    /// Whether Jagex's NPC of this spawn (upstream's start) never stepped.
    pub fn still(spawn: &NpcLoc) -> bool {
        still().contains(&key(spawn.id, spawn.start_x, spawn.start_y))
    }

    /// The spawn standing on its start, its box that tile alone.
    pub fn pin(loc: &NpcLoc) -> NpcLoc {
        NpcLoc {
            id: loc.id,
            start_x: loc.start_x,
            start_y: loc.start_y,
            min_x: loc.start_x,
            max_x: loc.start_x,
            min_y: loc.start_y,
            max_y: loc.start_y,
        }
    }
}
