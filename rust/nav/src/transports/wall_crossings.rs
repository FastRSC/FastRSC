//! `openrsc.nav.transports.WallCrossings`.

use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::any_wall_placement::any_wall;
use crate::transports::spec::door;
use crate::transports::spec::every_placement::{Placed, every_boundary};
use crate::transports::spec::rows::{
    cache, cache_at_least, can_kill_at, from, level, quest_at, quest_at_least, quest_complete, tiles, to, wearing, when,
};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec::{self, Spec};
use crate::transports::spec::wall_crossing::{WallCrossing, wall, wall_from_tiles, wall_teleport};
use crate::transports::spec::wall_teleport::railings;

registry_enum! {
    /// Walls the server teleports the player through when operated: magic doors, portals, cave exits, railings and
    /// wall jumps. A wall whose handler steps the player one tile through is a door instead.
    pub enum WallCrossings: Registry::WallCrossings {
        // The shed door teleports to Zanaris only while the Dramen staff is worn, from stage 4, on a members world;
        // otherwise it steps into the shed.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/LostCity.java#L457
        ZANARIS_SHED_DOOR => any_wall(
            66,
            to(126, 3518),
            80,
            &[when(Prereq::all(&[wearing(item_id::DRAMEN_STAFF), quest_at_least(QuestId::LOST_CITY, 4)]))],
        ),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/LostCity.java#L453
        ENTRANA_DUNGEON_MAGIC_DOOR_EXIT => any_wall(65, to(109, 245), 20, &[]),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L189
        GRAND_TREE_MAIN_DOOR_ENTER => any_wall(153, to(416, 165), 40, &[]),
        GRAND_TREE_MAIN_DOOR_EXIT => any_wall(154, to(703, 455), 40, &[]),

        // Steps through from a tile at x >= 414, or from anywhere at Dragon Slayer stage 3.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/DragonSlayer.java#L458
        ELVARGS_CHAMBER_DOOR => Arc::new(
            every_boundary(59, |p| {
                let mut out = Vec::new();
                for arm in step_through(p) {
                    let gate = if arm[0].x >= 414 { Prereq::always() } else { quest_at(QuestId::DRAGON_SLAYER, 3) };
                    out.push(wall(59, p.x, p.z, arm[0], arm[1], 20, &[when(gate)]));
                }
                out
            })
            .facing(&[0, 1]),
        ),

        // Each portal id has one landing, wherever it stands.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/MagicGuildPortals.java#L23
        MAGIC_PORTAL_147 => any_wall(147, to(212, 695), 20, &[]),
        MAGIC_PORTAL_148 => any_wall(148, to(511, 1452), 20, &[]),
        MAGIC_PORTAL_149 => any_wall(149, to(362, 1515), 20, &[]),

        // No plugin handles these doors: the server moves the player by the telepoint at the door's tile.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/GameObjectWallAction.java#L79
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_414_1107 => wall_teleport(156, 414, 1107, 1, to(700, 1395)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_701_1395 => wall_teleport(156, 701, 1395, 1, to(414, 1107)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_419_1107 => wall_teleport(155, 419, 1107, 1, to(708, 1395)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_707_1395 => wall_teleport(155, 707, 1395, 1, to(418, 1107)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_416_2050 => wall_teleport(157, 416, 2050, 0, to(703, 2336)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_703_2337 => wall_teleport(157, 703, 2337, 0, to(416, 2050)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_415_2051 => wall_teleport(160, 415, 2051, 1, to(701, 2338)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_702_2338 => wall_teleport(160, 702, 2338, 1, to(415, 2051)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_418_2051 => wall_teleport(158, 418, 2051, 1, to(705, 2338)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_705_2338 => wall_teleport(158, 705, 2338, 1, to(417, 2051)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_416_2053 => wall_teleport(159, 416, 2053, 0, to(703, 2340)),
        TREE_GNOME_STRONGHOLD_MAGIC_DOOR_703_2340 => wall_teleport(159, 703, 2340, 0, to(416, 2052)),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L428
        WATCH_TOWER_CAVE_EXIT_NW => any_wall(188, to(648, 769), 10, &[]),
        WATCH_TOWER_CAVE_EXIT_N => any_wall(189, to(638, 777), 10, &[]),
        WATCH_TOWER_CAVE_EXIT_GU_TANOTH => any_wall(190, to(629, 777), 10, &[]),
        WATCH_TOWER_CAVE_EXIT_E => any_wall(191, to(631, 789), 10, &[]),
        WATCH_TOWER_CAVE_EXIT_SE => any_wall(187, to(624, 807), 10, &[]),
        WATCH_TOWER_CAVE_EXIT_S => any_wall(192, to(645, 812), 10, &[]),

        // Stated per tile: the handler sides the battlement by the fixed test x <= 664, which holds only for these
        // placements.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L451
        GU_TANOTH_SW_BATTLEMENT_811_W_E_FREE => wall(195, 665, 811, from(664, 811), to(665, 811), 10, &[]),
        GU_TANOTH_SW_BATTLEMENT_812_W_E_FREE => wall(195, 665, 812, from(664, 812), to(665, 812), 10, &[]),
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L454
        GU_TANOTH_SW_BATTLEMENT_811_E_W_GIFTED => wall(
            195,
            665,
            811,
            from(665, 811),
            to(664, 811),
            80,
            &[when(Prereq::any(&[cache("has_ogre_gift"), quest_complete(QuestId::WATCHTOWER)]))],
        ),
        GU_TANOTH_SW_BATTLEMENT_812_E_W_GIFTED => wall(
            195,
            665,
            812,
            from(665, 812),
            to(664, 812),
            80,
            &[when(Prereq::any(&[cache("has_ogre_gift"), quest_complete(QuestId::WATCHTOWER)]))],
        ),

        // Railing 168 is sealed shut and crosses nowhere.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java#L264
        UPASS_RAILING_167 => railings(167, Prereq::always()),
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java#L271
        UPASS_RAILING_169 => railings(169, level(Skill::THIEVING, 50)),
        UPASS_RAILING_170 => railings(170, Prereq::always()),

        // The landing is picked by the jumper's y alone; a failed jump deals 6 damage and still lands.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java#L121
        LEGENDS_RUINED_WALL => Arc::new(
            every_boundary(211, |p| {
                [p.plus(0, 1), p.plus(0, -1)]
                    .into_iter()
                    .map(|e| {
                        wall(
                            211,
                            p.x,
                            p.z,
                            e,
                            if e.y >= 3729 { to(457, 3727) } else { to(455, 3729) },
                            70,
                            &[when(level(Skill::AGILITY, 50)), can_kill_at(6)],
                        )
                    })
                    .collect()
            })
            .facing(&[3]),
        ),

        // The handler sends the wall at (464,3721) into the pools cavern and every other one back to (463,3720).
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java#L51
        LEGENDS_ANCIENT_WALL => wall_from_tiles(
            212,
            464,
            3721,
            &tiles(&[from(464, 3720), from(464, 3722), from(463, 3721), from(465, 3721)]),
            to(467, 3724),
            20,
            &[when(Prereq::any(&[cache_at_least("ancient_wall_runes", 5), quest_complete(QuestId::LEGENDS_QUEST)]))],
        ),
        LEGENDS_ANCIENT_WALL_RETURN => any_wall(
            212,
            to(463, 3720),
            70,
            &[when(Prereq::any(&[cache_at_least("ancient_wall_runes", 5), quest_complete(QuestId::LEGENDS_QUEST)]))],
        ),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct StatedWall {
    boundary_id: i32,
    x: i32,
    z: i32,
}

/// Whether a row here states boundary `boundary_id` at `(x, z)` by its tile, so an any-placement row of the same id
/// leaves that placement out.
pub fn states_wall(boundary_id: i32, x: i32, z: i32) -> bool {
    stated().contains(&StatedWall { boundary_id, x, z })
}

fn stated() -> &'static HashSet<StatedWall> {
    static STATED: OnceLock<HashSet<StatedWall>> = OnceLock::new();
    STATED.get_or_init(|| {
        let mut out = HashSet::new();
        for w in WallCrossings::VALUES {
            let spec: Spec = w.spec();
            if let Some(wall) = transport_spec::downcast::<WallCrossing>(&spec) {
                out.insert(StatedWall { boundary_id: wall.boundary_id, x: wall.x, z: wall.z });
            }
        }
        out
    })
}

fn step_through(p: &Placed) -> Vec<[Point; 2]> {
    let low = door::low_flank(true, p.x, p.z, p.dir).unwrap();
    let high = door::high_flank(true, p.x, p.z, p.dir).unwrap();
    vec![[high, low], [low, high]]
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for w in WallCrossings::VALUES {
        out.extend(w.expand(env));
    }
    out
}
