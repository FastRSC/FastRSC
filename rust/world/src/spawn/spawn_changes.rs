//! Jagex's spawns as the recordings show them (`npc-spawn-changes.tsv`): spawns added, left out or given another
//! type, a deliberate deviation (design §2, U249):
//! an `add` row is a spawn after every one of the image's, in the table's order, so no spawn's index moves;
//! a `none` row's spawn keeps its index and never enters the world, as a dead NPC whose respawn never comes;
//! a `type` row's spawn keeps its index as the row's type on the row's tile, its box shifted with it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use fastrsc_java::string;

use super::{NpcLoc, int, key, rows};

pub struct SpawnChanges;

const RESOURCE: &str = "npc-spawn-changes.tsv";

#[derive(Default)]
struct Tables {
    added: Vec<NpcLoc>,
    none: BTreeSet<i64>,
    r#type: BTreeMap<i64, [i32; 3]>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut t = Tables::default();
        for (line, f) in rows(crate::resource!("spawn/npc-spawn-changes.tsv")) {
            let id = int(f[1]);
            match f[0] {
                "add" => {
                    let x = int(f[5]);
                    let y = int(f[6]);
                    if f[7] == "-" {
                        t.added.push(NpcLoc { id, start_x: x, start_y: y, min_x: x, max_x: x, min_y: y, max_y: y });
                    } else {
                        let b = string::split(f[7], ',');
                        t.added.push(NpcLoc {
                            id,
                            start_x: x,
                            start_y: y,
                            min_x: int(b[0]),
                            max_x: int(b[1]),
                            min_y: int(b[2]),
                            max_y: int(b[3]),
                        });
                    }
                }
                "none" => {
                    if !t.none.insert(key(id, int(f[2]), int(f[3]))) {
                        panic!("{RESOURCE} lists a spawn twice: {line}");
                    }
                }
                "type" => {
                    let v = [int(f[4]), int(f[5]), int(f[6])];
                    if t.r#type.insert(key(id, int(f[2]), int(f[3])), v).is_some() {
                        panic!("{RESOURCE} lists a spawn twice: {line}");
                    }
                }
                kind => panic!("{RESOURCE}: no kind {kind}"),
            }
        }
        t
    })
}

impl SpawnChanges {
    /// The spawns Jagex's had and upstream lacks, in their index order after the image's spawns. A row without a box
    /// stands on its tile alone until U241 or U247 gives it Jagex's square.
    pub fn added() -> Vec<NpcLoc> {
        tables().added.clone()
    }

    /// Whether this spawn (upstream's start) keeps its index but never enters the world.
    pub fn none(spawn: &NpcLoc) -> bool {
        tables().none.contains(&key(spawn.id, spawn.start_x, spawn.start_y))
    }

    /// The spawn as the row's type on the row's tile, its box shifted with it, when its type is not Jagex's; else as
    /// it is.
    pub fn retype(spawn: &NpcLoc) -> NpcLoc {
        let Some(t) = tables().r#type.get(&key(spawn.id, spawn.start_x, spawn.start_y)) else { return *spawn };
        let dx = t[1] - spawn.start_x;
        let dy = t[2] - spawn.start_y;
        NpcLoc {
            id: t[0],
            start_x: t[1],
            start_y: t[2],
            min_x: spawn.min_x + dx,
            max_x: spawn.max_x + dx,
            min_y: spawn.min_y + dy,
            max_y: spawn.max_y + dy,
        }
    }
}
