//! Jagex's spawn tiles (`npc-spawn-tiles.tsv`: the spawn as the world image has it, the tile Jagex's NPC spawned on,
//! the evidence). A world spawn of that type starting on that start starts on Jagex's tile, and respawns there, as
//! the recordings show, a deliberate deviation (design §2, U248).
//! Its box moves with it: the row's box (`minX,maxX,minY,maxY`) when it has one, else the image's box shifted by the
//! move; U241, U245 and U247 then give it Jagex's square or its one tile around the moved start.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use fastrsc_java::string;

use super::{NpcLoc, int, key, rows};

pub struct SpawnTiles;

const RESOURCE: &str = "npc-spawn-tiles.tsv";

/// Jagex's tile, and the row's box when it has one.
type Tile = ([i32; 2], Option<[i32; 4]>);

fn tile() -> &'static BTreeMap<i64, Tile> {
    static TILE: OnceLock<BTreeMap<i64, Tile>> = OnceLock::new();
    TILE.get_or_init(|| {
        let mut m = BTreeMap::new();
        for (line, f) in rows(crate::resource!("spawn/npc-spawn-tiles.tsv")) {
            let at = [int(f[3]), int(f[4])];
            let v = if f[5] == "-" {
                (at, None)
            } else {
                let b = string::split(f[5], ',');
                (at, Some([int(b[0]), int(b[1]), int(b[2]), int(b[3])]))
            };
            if m.insert(key(int(f[0]), int(f[1]), int(f[2])), v).is_some() {
                panic!("{RESOURCE} lists a spawn twice: {line}");
            }
        }
        m
    })
}

impl SpawnTiles {
    /// Whether this spawn's start is moved to Jagex's tile.
    pub fn moved(loc: &NpcLoc) -> bool {
        tile().contains_key(&key(loc.id, loc.start_x, loc.start_y))
    }

    /// The spawn started on Jagex's tile, its box the row's or upstream's shifted by the move, when upstream's start
    /// is not Jagex's spawn tile; else the spawn as it is.
    pub fn r#move(loc: &NpcLoc) -> NpcLoc {
        let Some((t, b)) = tile().get(&key(loc.id, loc.start_x, loc.start_y)) else { return *loc };
        if let Some(b) = b {
            return NpcLoc {
                id: loc.id,
                start_x: t[0],
                start_y: t[1],
                min_x: b[0],
                max_x: b[1],
                min_y: b[2],
                max_y: b[3],
            };
        }
        let dx = t[0] - loc.start_x;
        let dy = t[1] - loc.start_y;
        NpcLoc {
            id: loc.id,
            start_x: t[0],
            start_y: t[1],
            min_x: loc.min_x + dx,
            max_x: loc.max_x + dx,
            min_y: loc.min_y + dy,
            max_y: loc.max_y + dy,
        }
    }
}
