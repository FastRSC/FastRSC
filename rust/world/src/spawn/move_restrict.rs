//! Jagex's floor restriction per NPC type (`npc-move-restrict.tsv`): 1 outdoors only, 2 indoors only, indoors being a
//! tile whose ground overlay is a floor of type 2. Jagex's NPCs of these types never stepped onto the forbidden kind,
//! as the recordings show, a deliberate deviation (design §2, U246).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::{int, rows};

pub struct MoveRestrict;

const RESOURCE: &str = "npc-move-restrict.tsv";

/// By type id, its restriction; a type past the end has none.
fn restrict() -> &'static [u8] {
    static RESTRICT: OnceLock<Vec<u8>> = OnceLock::new();
    RESTRICT.get_or_init(load)
}

fn load() -> Vec<u8> {
    let mut m: BTreeMap<i32, i32> = BTreeMap::new();
    for (line, f) in rows(crate::resource!("spawn/npc-move-restrict.tsv")) {
        let restrict = int(f[1]);
        if restrict != MoveRestrict::OUTDOORS && restrict != MoveRestrict::INDOORS {
            panic!("{RESOURCE}: a restriction of 1 or 2: {line}");
        }
        if m.insert(int(f[0]), restrict).is_some() {
            panic!("{RESOURCE} lists a type twice: {line}");
        }
    }
    let mut by_id = vec![0u8; (m.keys().next_back().copied().unwrap_or(-1) + 1) as usize];
    for (id, restrict) in m {
        by_id[id as usize] = restrict as u8;
    }
    by_id
}

impl MoveRestrict {
    pub const NONE: i32 = 0;
    pub const OUTDOORS: i32 = 1;
    pub const INDOORS: i32 = 2;

    /// The type's restriction: [`MoveRestrict::NONE`], [`MoveRestrict::OUTDOORS`] or [`MoveRestrict::INDOORS`].
    pub fn of(npc_id: i32) -> i32 {
        let restrict = restrict();
        if npc_id >= 0 && (npc_id as usize) < restrict.len() { restrict[npc_id as usize] as i32 } else { Self::NONE }
    }

    /// Whether an NPC of this restriction may not stand on a tile that is (or is not) indoors.
    pub fn forbids(restrict: i32, indoors: bool) -> bool {
        if restrict == Self::OUTDOORS { indoors } else { restrict == Self::INDOORS && !indoors }
    }
}
