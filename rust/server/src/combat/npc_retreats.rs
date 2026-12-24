//! `Retreats.npcData` (constants/Retreats.java:13-86): the hits at or below which an NPC retreats.

use super::HITS;
use crate::model::{GameWorld, NpcId};

const TABLE: [[i32; 2]; 72] = [
    [288, 18],
    [655, 15],
    [710, 15],
    [692, 15],
    [690, 15],
    [670, 15],
    [668, 15],
    [716, 15],
    [717, 15],
    [653, 15],
    [190, 10],
    [0, 8],
    [296, 8],
    [342, 8],
    [348, 8],
    [660, 5],
    [8, 5],
    [188, 5],
    [64, 5],
    [351, 5],
    [352, 5],
    [93, 5],
    [43, 5],
    [768, 5],
    [114, 5],
    [462, 3],
    [464, 3],
    [463, 3],
    [3, 2],
    [252, 2],
    [777, 2],
    [70, 2],
    [271, 2],
    [136, 2],
    [386, 2],
    [521, 2],
    [298, 1],
    [67, 1],
    [311, 1],
    [718, 1],
    [89, 1],
    [21, 1],
    [29, 1],
    [19, 1],
    [47, 1],
    [177, 1],
    [367, 1],
    [630, 1],
    [52, 1],
    [41, 1],
    [359, 1],
    [68, 1],
    [214, 1],
    [180, 1],
    [34, 1],
    [23, 1],
    [74, 1],
    [99, 1],
    [343, 1],
    [292, 1],
    [263, 1],
    [234, 1],
    [233, 1],
    [236, 1],
    [238, 1],
    [237, 1],
    [116, 1],
    [24, 1],
    [25, 1],
    [37, 1],
    [641, 1],
    // The PK bot, at PKBOT_MEDIUM_RETREATS (Retreats.java:85, Constants.java:117).
    [816, 25],
];
/// Retreats.java:88-93: the shapeshifter's bear and spider forms, on a world of config 46 only.
const CONFIG_46: [[i32; 2]; 2] = [[246, 5], [245, 1]];
const SHAPESHIFTER_CONFIG: i32 = 46;

/// `NpcBehavior.shouldRetreat` (NpcBehavior.java:468-476).
pub fn should_retreat(world: &GameWorld, n: NpcId) -> bool {
    if world.config.custom.npc_dont_retreat {
        return false;
    }
    let npc = world.npc(n);
    // A later entry of an id replaces an earlier one, as the map's put does.
    let mut at = TABLE.iter().rev().find(|e| e[0] == npc.id).map(|e| e[1]);
    if at.is_none() && world.config.game.based_config_data == SHAPESHIFTER_CONFIG {
        at = CONFIG_46.iter().rev().find(|e| e[0] == npc.id).map(|e| e[1]);
    }
    at.is_some_and(|at| npc.level[HITS] <= at)
}
