//! `openrsc.nav.transports.AgilityObstacles`.

use fastrsc_account_data::quest::QuestId::{LEGENDS_QUEST, TOURIST_TRAP, UNDERGROUND_PASS, WATCHTOWER};
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::kit;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::grew_island_rope_swing_transport;
use crate::transports::spec::any_placement::any_placement;
use crate::transports::spec::bespoke::bespoke;
use crate::transports::spec::every_placement::{Placed, every_scenery};
use crate::transports::spec::rows::*;
use crate::transports::spec::scenery_crossing::{scenery, scenery_to};
use crate::transports::spec::scenery_obstacle::{obstacle, obstacle_anywhere};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec::Spec;
use crate::transports::spec::world_gate::{location_data, rule};
use crate::transports::underground_pass_east_grill_transport;
use crate::transports::underground_pass_old_bridge_transport;
use crate::transports::viyeldi_rope_down_transport;

registry_enum! {
    /// Agility obstacles and shortcuts, and the quest-dungeon climbs, jumps and squeezes that work like one: one
    /// constant each.
    ///
    /// A row lands where the server's handler puts the player on success. Where a roll fails the player ends up
    /// elsewhere, which no row models; a failure that can kill is folded into the gate. Level gates read the current
    /// level, as the handlers do. On an obstacle with no hard minimum, the gate is the roll's floor: the legacy
    /// production roll always fails below its required level.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L91>.
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/util/rsc/Formulae.java#L352>.
    pub enum AgilityObstacles: Registry::AgilityObstacles {
        // Fixed landings per id:
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L179
        FALADOR_SE_WALL_HANDHOLD => any_placement(693, to(338, 555), 10, &[when(level(Skill::AGILITY, 5))]).into(),
        BRIMHAVEN_VINE_SWING_E_W =>
            any_placement(694, to(511, 669), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 10))]).into(),
        BRIMHAVEN_VINE_SWING_W_E =>
            any_placement(695, to(508, 668), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 10))]).into(),
        EDGEVILLE_DUNGEON_ROPE_N_S =>
            any_placement(684, to(207, 3221), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 15))]).into(),
        EDGEVILLE_DUNGEON_ROPE_S_N =>
            any_placement(685, to(206, 3225), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 15))]).into(),
        COAL_TRUCKS_LOG_BALANCE_E_W =>
            any_placement(681, to(592, 458), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 20))]).into(),
        COAL_TRUCKS_LOG_BALANCE_W_E =>
            any_placement(680, to(598, 458), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 20))]).into(),
        YANILLE_AGILITY_DUNGEON_ROPE_N_S =>
            any_placement(628, to(596, 3581), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 57))]).into(),
        YANILLE_AGILITY_DUNGEON_ROPE_S_N =>
            any_placement(627, to(598, 3585), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 57))]).into(),
        YANILLE_AGILITY_LEDGE_N_S =>
            any_placement(614, to(601, 3563), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 40))]).into(),
        YANILLE_AGILITY_LEDGE_S_N =>
            any_placement(615, to(601, 3557), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 40))]).into(),
        YANILLE_RUBBLE_DOWN => any_placement(636, to(580, 3525), 10, &[when(level(Skill::AGILITY, 67))]).into(),
        YANILLE_RUBBLE_UP => any_placement(633, to(582, 3573), 10, &[when(level(Skill::AGILITY, 67))]).into(),
        YANILLE_PIPE_W_E =>
            any_placement(656, to(608, 3568), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 49))]).into(),
        YANILLE_PIPE_E_W =>
            any_placement(657, to(605, 3568), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 49))]).into(),

        /// The swing back from Grew Island; unlike the tied rope out, it checks no level.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L426>.
        GREW_ISLAND_ROPE_S_N => any_placement(664, to(666, 755), AgilityObstacles::COST, &[]).into(),
        YANILLE_CLIMBING_ROCKS => any_placement(1029, to(624, 741), 10, &[when(level(Skill::AGILITY, 15))]).into(),
        YANILLE_WATCHTOWER_HANDHOLDS =>
            any_placement(658, to(637, 1680), 10, &[when(level(Skill::AGILITY, 18))]).into(),

        WILDERNESS_AGILITY_COURSE_VINE_CLIMB_CLIFF =>
            any_placement(709, to(304, 120), AgilityObstacles::COST, &[]).into(),

        UNDERGROUND_PASS_LEDGE_862 => any_placement(
            862,
            to(730, 3494),
            AgilityObstacles::COST,
            &[when(level(Skill::AGILITY, 1)), can_kill_at(2)],
        ).into(),
        UNDERGROUND_PASS_LEDGE_863 => any_placement(
            863,
            to(763, 3442),
            AgilityObstacles::COST,
            &[when(level(Skill::AGILITY, 1)), can_kill_at(2)],
        ).into(),
        UNDERGROUND_PASS_LEDGE_865 => any_placement(
            865,
            to(728, 3499),
            AgilityObstacles::COST,
            &[when(level(Skill::AGILITY, 1)), can_kill_at(2)],
        ).into(),

        // These three land further east from quest stage 4 on, a completed quest included.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassAgilityObstacles.java#L42
        UNDERGROUND_PASS_LEDGE_864_BEFORE_STAGE_4 => any_placement(
            864,
            to(734, 3496),
            AgilityObstacles::COST,
            &[
                when(Prereq::all(&[level(Skill::AGILITY, 1), not_quest_at_least(UNDERGROUND_PASS, 4)])),
                can_kill_at(2),
            ],
        ).into(),
        UNDERGROUND_PASS_LEDGE_864_FROM_STAGE_4 => any_placement(
            864,
            to(751, 3496),
            AgilityObstacles::COST,
            &[
                when(Prereq::all(&[level(Skill::AGILITY, 1), quest_at_least(UNDERGROUND_PASS, 4)])),
                can_kill_at(2),
            ],
        ).into(),
        UNDERGROUND_PASS_LEDGE_872_BEFORE_STAGE_4 => any_placement(
            872,
            to(748, 3497),
            AgilityObstacles::COST,
            &[
                when(Prereq::all(&[level(Skill::AGILITY, 1), not_quest_at_least(UNDERGROUND_PASS, 4)])),
                can_kill_at(2),
            ],
        ).into(),
        UNDERGROUND_PASS_LEDGE_872_FROM_STAGE_4 => any_placement(
            872,
            to(765, 3497),
            AgilityObstacles::COST,
            &[
                when(Prereq::all(&[level(Skill::AGILITY, 1), quest_at_least(UNDERGROUND_PASS, 4)])),
                can_kill_at(2),
            ],
        ).into(),
        UNDERGROUND_PASS_LEDGE_866_BEFORE_STAGE_4 => any_placement(
            866,
            to(738, 3501),
            AgilityObstacles::COST,
            &[
                when(Prereq::all(&[level(Skill::AGILITY, 1), not_quest_at_least(UNDERGROUND_PASS, 4)])),
                can_kill_at(2),
            ],
        ).into(),
        UNDERGROUND_PASS_LEDGE_866_FROM_STAGE_4 => any_placement(
            866,
            to(755, 3501),
            AgilityObstacles::COST,
            &[
                when(Prereq::all(&[level(Skill::AGILITY, 1), quest_at_least(UNDERGROUND_PASS, 4)])),
                can_kill_at(2),
            ],
        ).into(),

        UNDERGROUND_PASS_WALL_GRILL_WEST_CLIMB_ACROSS =>
            any_placement(838, to(766, 3463), AgilityObstacles::COST, &[]).into(),

        UNDERGROUND_PASS_WALL_GRILL_EAST_CLIMB_ACROSS => bespoke(underground_pass_east_grill_transport::for_world),

        // 3 in 10 climbs fall back onto the spikes.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java#L132
        UNDERGROUND_PASS_GRILL_CLIMB_816 => any_placement(816, to(737, 3453), 110, &[can_kill_at(6)]).into(),

        // The side is the player's absolute x.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L449
        EAST_KARAMJA_LOG_BALANCE => every_scenery(692, |p: &Placed| {
            vec![
                obstacle(
                    692,
                    p.x,
                    p.z,
                    to(370, 781),
                    AgilityObstacles::COST,
                    &[x_at_most(367), when(level(Skill::AGILITY, 32)), can_kill_at(1)],
                ),
                obstacle(
                    692,
                    p.x,
                    p.z,
                    to(366, 781),
                    AgilityObstacles::COST,
                    &[x_at_least(368), when(level(Skill::AGILITY, 32)), can_kill_at(1)],
                ),
            ]
        }).into(),

        // The side is the player's absolute y.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L473
        EAST_KARAMJA_STEPPING_STONES => every_scenery(701, |p: &Placed| {
            vec![
                obstacle(
                    701,
                    p.x,
                    p.z,
                    to(346, 808),
                    AgilityObstacles::COST,
                    &[z_at_most(805), when(level(Skill::AGILITY, 32)), can_kill_at(2)],
                ),
                obstacle(
                    701,
                    p.x,
                    p.z,
                    to(347, 805),
                    AgilityObstacles::COST,
                    &[z_at_least(806), when(level(Skill::AGILITY, 32)), can_kill_at(2)],
                ),
            ]
        }).into(),

        // The way is the rock's own x, not the player's.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L160
        SHILO_ROCKS_CLIMB => every_scenery(710, |p: &Placed| {
            vec![obstacle(
                710,
                p.x,
                p.z,
                if p.x == 450 { to(452, 829) } else { to(449, 828) },
                140,
                &[when(level(Skill::AGILITY, 32)), answers(&["easily climb"])],
            )]
        }).into(),

        // The side is the player's absolute x.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L116
        SHILO_BRIDGE_FENCE_JUMP => every_scenery(691, |p: &Placed| {
            vec![
                obstacle(
                    691,
                    p.x,
                    p.z,
                    to(460, 828),
                    200,
                    &[x_at_most(459), when(level(Skill::AGILITY, 32)), answers(&["totally brave"])],
                ),
                obstacle(
                    691,
                    p.x,
                    p.z,
                    to(458, 828),
                    200,
                    &[x_at_least(460), when(level(Skill::AGILITY, 32)), answers(&["totally brave"])],
                ),
            ]
        }).into(),

        UNDERGROUND_PASS_LEDGE_732 => every_scenery(732, ledge_arms).into(),
        UNDERGROUND_PASS_LEDGE_750 => every_scenery(750, ledge_arms).into(),
        UNDERGROUND_PASS_LEDGE_751 => every_scenery(751, ledge_arms).into(),
        UNDERGROUND_PASS_LEDGE_752 => every_scenery(752, ledge_arms).into(),
        UNDERGROUND_PASS_LEDGE_753 => every_scenery(753, ledge_arms).into(),

        UNDERGROUND_PASS_ROCK_731 => every_scenery(731, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_737 => every_scenery(737, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_738 => every_scenery(738, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_739 => every_scenery(739, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_740 => every_scenery(740, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_741 => every_scenery(741, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_742 => every_scenery(742, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_743 => every_scenery(743, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_744 => every_scenery(744, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_745 => every_scenery(745, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_746 => every_scenery(746, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_747 => every_scenery(747, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_748 => every_scenery(748, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_749 => every_scenery(749, |p: &Placed| rock_arms(p, 1, 10)).into(),

        /// Any swamp tile, clicked, drags the player down into the crevasse. Not (697,3441): the first rocks thrown at
        /// the crevasse are spawned on that tile, which deletes its swamp until the server restarts.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L158>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L123>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/world/World.java#L494>.
        UNDERGROUND_PASS_SWAMP_754_DRAG_INTO_CREVASSE =>
            any_placement(754, to(690, 3461), 310, &[can_kill_at(2)]).except(&[Point::of(697, 3441)]).into(),

        /// Rocks thrown on the blessed spider's swamp; the side is the player's absolute y. Not (714,3418): every
        /// throw spawns the rocks there, deleting that swamp tile for good.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L141>.
        UNDERGROUND_PASS_BLESSED_SPIDER_SWAMP_795_USE_ROCKS => every_scenery(795, |p: &Placed| {
            vec![
                obstacle(
                    795,
                    p.x,
                    p.z,
                    to(715, 3416),
                    AgilityObstacles::COST,
                    &[z_at_least(3418), uses_item(item_id::ROCKS, 1)],
                ),
                obstacle(
                    795,
                    p.x,
                    p.z,
                    to(713, 3420),
                    AgilityObstacles::COST,
                    &[z_at_most(3417), uses_item(item_id::ROCKS, 1)],
                ),
            ]
        })
        .except(&[Point::of(714, 3418)]).into(),

        /// Rocks thrown on the crevasse, from either bank. Stated rather than derived from every placement: the
        /// handler matches 754 by id alone, and 754 is also the main floor's swamp, every tile of which would become a
        /// crossing of the crevasse.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L125>.
        UNDERGROUND_PASS_SWAMP_CROSS_754_W_E_USE_ROCKS => scenery(
            754,
            from(695, 3441),
            to(700, 3441),
            AgilityObstacles::COST,
            &[uses_item(item_id::ROCKS, 1), click_at(696, 3441)],
        ),
        UNDERGROUND_PASS_SWAMP_CROSS_754_E_W_USE_ROCKS => scenery(
            754,
            from(700, 3441),
            to(695, 3441),
            AgilityObstacles::COST,
            &[uses_item(item_id::ROCKS, 1), click_at(699, 3441)],
        ),
        /// Off the crevasse's middle tile, which the rocks stand the player on: rocks thrown again land on the west
        /// bank. A swamp tile beside, clicked bare, still drags the player down, as every swamp tile does.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L117-L133>.
        UNDERGROUND_PASS_SWAMP_CROSS_754_MIDWAY_USE_ROCKS => scenery(
            754,
            from(698, 3441),
            to(695, 3441),
            AgilityObstacles::COST,
            &[uses_item(item_id::ROCKS, 1), click_at(699, 3441)],
        ),

        // The rope is lassoed and kept.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L108
        UNDERGROUND_PASS_STALACTITE_771_ROPE =>
            obstacle_anywhere(771, to(695, 3435), AgilityObstacles::COST, &[uses_item(item_id::ROPE, 0)]),
        UNDERGROUND_PASS_STALACTITE_798_ROPE =>
            obstacle_anywhere(798, to(677, 3435), AgilityObstacles::COST, &[uses_item(item_id::ROPE, 0)]),
        UNDERGROUND_PASS_STALACTITE_799_ROPE =>
            obstacle_anywhere(799, to(682, 3436), AgilityObstacles::COST, &[uses_item(item_id::ROPE, 0)]),

        UNDERGROUND_PASS_GATE_OF_ZAMORAK => obstacle_anywhere(875, to(763, 3417), AgilityObstacles::COST, &[]),

        SHILO_SMASHED_TABLE_697_CRAFT_RAFT =>
            obstacle_anywhere(697, to(341, 810), 480, &[answers(&["crude raft"]), second_command()]),

        UNDERGROUND_PASS_OLD_BRIDGE_726_LIT_ARROW => bespoke(underground_pass_old_bridge_transport::for_world),

        SHILO_TOMB_DOLMEN_724_LOOK => every_scenery(724, |p: &Placed| {
            vec![scenery(724, p.plus(-1, 1), to(380, 3625), 100, &[click_at_tile(p.at())])]
        }).into(),

        UNDERGROUND_PASS_ROCK_756 => every_scenery(756, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_757 => every_scenery(757, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_758 => every_scenery(758, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_759 => every_scenery(759, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_760 => every_scenery(760, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_762 => every_scenery(762, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_766 => every_scenery(766, |p: &Placed| rock_arms(p, 1, 10)).into(),
        UNDERGROUND_PASS_ROCK_763 => every_scenery(763, |p: &Placed| rock_from(p, 1, &[[1, 0], [-1, 0]])).into(),
        UNDERGROUND_PASS_ROCK_764 => every_scenery(764, |p: &Placed| rock_from(p, 1, &[[1, 0]])).into(),
        UNDERGROUND_PASS_ROCK_765 => every_scenery(765, |p: &Placed| rock_from(p, 1, &[[1, 0], [-1, 0]])).into(),

        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_819_CLEAR =>
            every_scenery(819, |p: &Placed| vec![west_passage_clear(p)]).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_819_STEP_OVER =>
            every_scenery(819, |p: &Placed| west_passage_step_over(p, 2)).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_820_CLEAR =>
            every_scenery(820, |p: &Placed| vec![west_passage_clear(p)]).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_820_STEP_OVER =>
            every_scenery(820, |p: &Placed| west_passage_step_over(p, 4)).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_821_CLEAR =>
            every_scenery(821, |p: &Placed| vec![west_passage_clear(p)]).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_821_STEP_OVER =>
            every_scenery(821, |p: &Placed| west_passage_step_over(p, 6)).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_822_CLEAR =>
            every_scenery(822, |p: &Placed| vec![west_passage_clear(p)]).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_822_STEP_OVER =>
            every_scenery(822, |p: &Placed| west_passage_step_over(p, 8)).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_823_CLEAR =>
            every_scenery(823, |p: &Placed| vec![west_passage_clear(p)]).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_823_STEP_OVER =>
            every_scenery(823, |p: &Placed| west_passage_step_over(p, 10)).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_824_CLEAR =>
            every_scenery(824, |p: &Placed| vec![west_passage_clear(p)]).into(),
        UNDERGROUND_PASS_WEST_PASSAGE_ROCK_824_STEP_OVER =>
            every_scenery(824, |p: &Placed| west_passage_step_over(p, 12)).into(),

        /// The finished doll thrown into the pit. The server also wants Iban within 10 tiles, which the gate cannot
        /// see.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassIban.java#L36>.
        UNDERGROUND_PASS_PIT_OF_THE_DAMNED_913_DOLL_OF_IBAN => obstacle_anywhere(
            913,
            to(687, 3485),
            340,
            &[
                uses_item(item_id::A_DOLL_OF_IBAN, 1),
                when(Prereq::all(&[
                    not_quest_at_least(UNDERGROUND_PASS, 8),
                    cache("poison_on_doll"),
                    cache("cons_on_doll"),
                    cache("ash_on_doll"),
                    cache("shadow_on_doll"),
                ])),
            ],
        ),

        // Both gates turn back 2 in 5 attempts, whatever the level.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/WildernessAgilityCourse.java#L46
        WILDERNESS_AGILITY_RIDGE_GATE_703 =>
            obstacle_anywhere(703, to(298, 125), 160, &[when(level(Skill::AGILITY, 52))]),

        WILDERNESS_AGILITY_RIDGE_GATE_704_EXIT => obstacle_anywhere(704, to(298, 134), 120, &[]),

        BARBARIAN_AGILITY_ROPESWING_675_SWING_ACROSS => any_placement(
            675,
            to(486, 559),
            AgilityObstacles::COST,
            &[
                when(level(Skill::AGILITY, 35)),
                note("a swing roll, always failed under 35; a slip drops you in the spike pit"),
            ],
        ).into(),

        BARBARIAN_AGILITY_LOG_676_BALANCE_ACROSS => any_placement(
            676,
            to(492, 563),
            AgilityObstacles::COST,
            &[
                when(level(Skill::AGILITY, 35)),
                note("a balance roll, always failed under 35; a slip lands you in the water"),
            ],
        ).into(),

        /// The log again from where its handler stands the player between steps.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/BarbarianAgilityCourse.java#L97>.
        BARBARIAN_AGILITY_LOG_676_MIDWAY => every_scenery(676, |p: &Placed| {
            midway(
                p,
                to(492, 563),
                &[stand(489, 563, 489, 563), stand(490, 563, 490, 563)],
                &[
                    when(level(Skill::AGILITY, 35)),
                    note("a balance roll, always failed under 35; a slip lands you in the water"),
                ],
            )
        }).into(),

        // The handler does nothing for a ledge tile off x 498.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/BarbarianAgilityCourse.java#L120
        BARBARIAN_AGILITY_LEDGE_678_BALANCE_ACROSS => every_scenery(678, |p: &Placed| {
            if p.x != 498 {
                vec![]
            } else {
                vec![obstacle(
                    678,
                    p.x,
                    p.z,
                    to(501, 1506),
                    AgilityObstacles::COST,
                    &[
                        when(level(Skill::AGILITY, 35)),
                        note("a balance roll, always failed under 35; a slip drops you to the ground floor"),
                    ],
                )]
            }
        }).into(),

        BARBARIAN_AGILITY_HANDHOLDS_679_CLIMB_WALL => any_placement(679, to(497, 555), 10, &[]).into(),

        WATCHTOWER_FORCEFIELD_LEVER => obstacle_anywhere(1014, to(492, 3521), 280, &[when(quest_at(WATCHTOWER, 10))]),

        UNDERGROUND_PASS_MUD_PILE_767_CLIMB_TO_MAIN_FLOOR => any_placement(767, to(685, 3420), 100, &[]).into(),
        UNDERGROUND_PASS_MUD_PILE_841_CLIMB => any_placement(841, to(727, 3448), AgilityObstacles::COST, &[]).into(),
        UNDERGROUND_PASS_MUD_PILE_843_CLIMB => any_placement(843, to(753, 3481), AgilityObstacles::COST, &[]).into(),
        UNDERGROUND_PASS_MUD_PILE_844_CLIMB => any_placement(844, to(753, 3475), AgilityObstacles::COST, &[]).into(),
        UNDERGROUND_PASS_MUD_PILE_846_CLIMB => any_placement(846, to(740, 3476), AgilityObstacles::COST, &[]).into(),
        UNDERGROUND_PASS_MUD_PILE_847_CLIMB => any_placement(847, to(735, 3478), AgilityObstacles::COST, &[]).into(),
        UNDERGROUND_PASS_MUD_PILE_890_CLIMB_TO_OLD_STAIRWAY =>
            any_placement(890, to(773, 3417), AgilityObstacles::COST, &[]).into(),

        UNDERGROUND_PASS_NORTH_STONE_STEP_889_CLIMB_TO_SURFACE => any_placement(
            889,
            to(766, 585),
            AgilityObstacles::COST,
            &[when(not_quest_at(UNDERGROUND_PASS, 4))],
        ).into(),
        UNDERGROUND_PASS_LEVER_733_LOWER_BRIDGE_CROSS_W => any_placement(733, to(703, 3420), 90, &[]).into(),
        UNDERGROUND_PASS_DROP_DOWN_LEDGE_812_DROP_TO_CAVE_FLOOR => any_placement(812, to(706, 3439), 10, &[]).into(),

        UNDERGROUND_PASS_SPEAR_ROCK_806 => every_scenery(806, spear_rock_arms).into(),
        UNDERGROUND_PASS_SPEAR_ROCK_807 => every_scenery(807, spear_rock_arms).into(),
        UNDERGROUND_PASS_SPEAR_ROCK_808 => every_scenery(808, spear_rock_arms).into(),
        UNDERGROUND_PASS_SPEAR_ROCK_809 => every_scenery(809, spear_rock_arms).into(),
        UNDERGROUND_PASS_SPEAR_ROCK_810 => every_scenery(810, spear_rock_arms).into(),
        UNDERGROUND_PASS_SPEAR_ROCK_811 => every_scenery(811, spear_rock_arms).into(),
        UNDERGROUND_PASS_SPEAR_ROCK_882 => every_scenery(882, spear_rock_arms).into(),
        UNDERGROUND_PASS_SPEAR_ROCK_883 => every_scenery(883, spear_rock_arms).into(),

        UP_STONE_BRIDGE_892 => every_scenery(892, bridge_arms).into(),
        UP_STONE_BRIDGE_893 => every_scenery(893, bridge_arms).into(),
        UP_STONE_BRIDGE_894 => every_scenery(894, bridge_arms).into(),
        UP_STONE_BRIDGE_895 => every_scenery(895, bridge_arms).into(),
        UP_STONE_BRIDGE_896 => every_scenery(896, bridge_arms).into(),
        UP_STONE_BRIDGE_897 => every_scenery(897, bridge_arms).into(),
        UP_STONE_BRIDGE_898 => every_scenery(898, bridge_arms).into(),
        UP_STONE_BRIDGE_899 => every_scenery(899, bridge_arms).into(),
        UP_STONE_BRIDGE_900 => every_scenery(900, bridge_arms).into(),
        UP_STONE_BRIDGE_901 => every_scenery(901, bridge_arms).into(),
        UP_STONE_BRIDGE_902 => every_scenery(902, bridge_arms).into(),
        UP_STONE_BRIDGE_903 => every_scenery(903, bridge_arms).into(),
        UP_STONE_BRIDGE_904 => every_scenery(904, bridge_arms).into(),
        UP_STONE_BRIDGE_905 => every_scenery(905, bridge_from).into(),
        UP_STONE_BRIDGE_906 => every_scenery(906, bridge_arms).into(),
        UP_STONE_BRIDGE_907 => every_scenery(907, bridge_from).into(),
        UP_STONE_BRIDGE_908 => every_scenery(908, bridge_arms).into(),
        UP_STONE_BRIDGE_909 => every_scenery(909, bridge_arms).into(),
        UP_STONE_BRIDGE_910 => every_scenery(910, bridge_from).into(),

        UP_STONE_BRIDGE_891 => every_scenery(891, |p: &Placed| {
            vec![
                scenery(
                    891,
                    p.plus(3, 0),
                    to(773, p.z),
                    AgilityObstacles::COST,
                    &[
                        click_at_tile(p.at()),
                        when(Prereq::all(&[level(Skill::AGILITY, 1), not_quest_at(UNDERGROUND_PASS, 4)])),
                        can_kill_at(6),
                    ],
                ),
                scenery(
                    891,
                    p.plus(-1, 0),
                    to(776, p.z),
                    AgilityObstacles::COST,
                    &[
                        click_at_tile(p.at()),
                        when(Prereq::all(&[level(Skill::AGILITY, 1), not_quest_at(UNDERGROUND_PASS, 4)])),
                        can_kill_at(6),
                    ],
                ),
            ]
        }).into(),

        UP_BLACK_AREA_ROCK_849 => every_scenery(849, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_850 => every_scenery(850, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_851 => every_scenery(851, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_852 => every_scenery(852, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_853 => every_scenery(853, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_854 => every_scenery(854, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_855 => every_scenery(855, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_857 => every_scenery(857, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_858 => every_scenery(858, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_859 => every_scenery(859, |p: &Placed| rock_arms(p, 6, 30)).into(),
        UP_BLACK_AREA_ROCK_860 => every_scenery(860, |p: &Placed| rock_arms(p, 6, 30)).into(),

        UP_HIJACK_ROCK_856 => every_scenery(856, |p: &Placed| {
            vec![
                obstacle(
                    856,
                    p.x,
                    p.z,
                    to(735, 3479),
                    30,
                    &[x_in(734, 734), when(level(Skill::AGILITY, 1)), can_kill_at(6)],
                ),
                obstacle(
                    856,
                    p.x,
                    p.z,
                    to(734, 3480),
                    30,
                    &[x_at_most(733), when(level(Skill::AGILITY, 1)), can_kill_at(6)],
                ),
                obstacle(
                    856,
                    p.x,
                    p.z,
                    to(734, 3480),
                    30,
                    &[x_at_least(735), when(level(Skill::AGILITY, 1)), can_kill_at(6)],
                ),
            ]
        }).into(),

        UP_BLACK_AREA_MUD_845_CLIMB_SE_POCKET => any_placement(845, to(743, 3483), AgilityObstacles::COST, &[]).into(),

        UP_BLACK_AREA_LEDGE_837_JUMP_OFF => obstacle_anywhere(
            837,
            to(764, 3467),
            AgilityObstacles::COST,
            &[when(level(Skill::AGILITY, 1)), can_kill_at(6)],
        ),

        UP_BLACK_AREA_LEDGE_837_CLIMB_UP => obstacle_anywhere(
            837,
            to(764, 3463),
            50,
            &[
                when(level(Skill::AGILITY, 1)),
                second_command(),
                note("a soft roll; a slip retries in place"),
                can_kill_at(1),
            ],
        ),

        GNOME_AGILITY_COURSE_NET_CLIMB_UP => any_placement(647, to(692, 1448), AgilityObstacles::COST, &[]).into(),
        GNOME_AGILITY_COURSE_PIPE_EXIT => any_placement(654, to(683, 494), 100, &[]).into(),

        GNOME_AGILITY_COURSE_BALANCE_LOG => any_placement(655, to(692, 499), AgilityObstacles::COST, &[]).into(),

        GNOME_AGILITY_COURSE_ROPE_SWING => any_placement(650, to(685, 2396), AgilityObstacles::COST, &[]).into(),

        GNOME_AGILITY_COURSE_WATCH_TOWER_CLIMB_UP =>
            any_placement(648, to(693, 2394), AgilityObstacles::COST, &[]).into(),

        SHILO_TOMB_OF_BERVIRIUS_HANDHOLDS_CLIMB_TO_SURFACE => any_placement(
            690,
            to(471, 836),
            60,
            &[when(level(Skill::AGILITY, 1)), note("a soft roll; a fall lands you at (467,3674)")],
        ).into(),

        // Carrying Ana in a barrel here gets you caught and jailed instead.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java#L372
        TOURIST_TRAP_MINING_CAVE_BACK => any_placement(
            964,
            to(84, 3640),
            AgilityObstacles::COST,
            &[when(Prereq::fact(Fact::not_carrying(item_id::ANA_IN_A_BARREL)))],
        ).into(),
        SKAVID_MAZE_HOLE_YANILLE => any_placement(969, to(609, 742), 10, &[]).into(),
        // The side is the player's absolute y; in, once the crystal is placed or the quest is done (the reward clears
        // the crystal's key).
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java#L156
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestSirRadimusErkle.java#L57
        KHARAZI_CAVERNOUS_OPENING => every_scenery(1145, |p: &Placed| {
            vec![
                obstacle(1145, p.x, p.z, to(395, 3725), 20, &[z_at_least(3733)]),
                obstacle(
                    1145,
                    p.x,
                    p.z,
                    to(395, 3733),
                    20,
                    &[
                        z_at_most(3732),
                        when(Prereq::any(&[cache("cavernous_opening"), quest_complete(LEGENDS_QUEST)])),
                    ],
                ),
            ]
        }).into(),

        /// Into the mine's inner caves. Before the quest is complete the guard jails a player not wearing both slave
        /// robes, and before stage 9 the way is blocked.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java#L383>.
        TOURIST_TRAP_MINING_CAVE => any_placement(
            963,
            to(76, 3640),
            AgilityObstacles::COST,
            &[when(Prereq::any(&[
                quest_complete(TOURIST_TRAP),
                Prereq::all(&[
                    quest_at_least(TOURIST_TRAP, 9),
                    wearing(item_id::SLAVES_ROBE_TOP),
                    wearing(item_id::SLAVES_ROBE_BOTTOM),
                ]),
            ]))],
        ).into(),

        // Without the map, or without a light, a cave lands you elsewhere.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L208
        GU_TANOTH_SKAVID_CAVE_970_650_3555 => any_placement(
            970,
            to(650, 3555),
            10,
            &[when(Prereq::all(&[carrying(item_id::SKAVID_MAP, 1), kit::LIT_LIGHT()]))],
        ).into(),
        GU_TANOTH_SKAVID_CAVE_972_626_3564 => any_placement(
            972,
            to(626, 3564),
            10,
            &[when(Prereq::all(&[carrying(item_id::SKAVID_MAP, 1), kit::LIT_LIGHT()]))],
        ).into(),
        GU_TANOTH_SKAVID_CAVE_950_627_3591 => any_placement(
            950,
            to(627, 3591),
            10,
            &[when(Prereq::all(&[carrying(item_id::SKAVID_MAP, 1), kit::LIT_LIGHT()]))],
        ).into(),
        GU_TANOTH_SKAVID_CAVE_971_638_3564 => any_placement(
            971,
            to(638, 3564),
            10,
            &[when(Prereq::all(&[carrying(item_id::SKAVID_MAP, 1), kit::LIT_LIGHT()]))],
        ).into(),
        GU_TANOTH_SKAVID_CAVE_949_629_3574 => any_placement(
            949,
            to(629, 3574),
            10,
            &[when(Prereq::all(&[carrying(item_id::SKAVID_MAP, 1), kit::LIT_LIGHT()]))],
        ).into(),
        GU_TANOTH_SKAVID_CAVE_975_647_3596 => any_placement(
            975,
            to(647, 3596),
            10,
            &[when(Prereq::all(&[carrying(item_id::SKAVID_MAP, 1), kit::LIT_LIGHT()]))],
        ).into(),

        LEGENDS_ROPE_UP => any_placement(1167, to(471, 3707), 10, &[]).into(),
        LEGENDS_CAVE_EXIT_TO_SURFACE => any_placement(1158, to(452, 874), AgilityObstacles::COST, &[]).into(),
        OGRE_ENCLAVE_EXIT => any_placement(1024, to(662, 788), 10, &[]).into(),
        WATERFALL_JUMP_OFF_BAXTORIAN => any_placement(469, to(654, 485), 130, &[can_kill_at(10)]).into(),

        LEGENDS_CAVE_ENTRANCE_FROM_BOULDERS =>
            obstacle_anywhere(1159, to(452, 3702), 80, &[answers(&["climb into it"])]),

        GNOME_AGILITY_COURSE_SECOND_NET_CLIMB_UP =>
            any_placement(653, to(683, 501), AgilityObstacles::COST, &[]).into(),
        WILDERNESS_AGILITY_COURSE_PIPE_SQUEEZE => any_placement(705, to(294, 112), AgilityObstacles::COST, &[]).into(),
        UNDERGROUND_PASS_SW_ROPE_CLIMB => any_placement(817, to(737, 3453), AgilityObstacles::COST, &[]).into(),

        WATERFALL_LOG_RAFT_BOARD_ISLAND => any_placement(464, to(662, 463), 130, &[]).into(),

        /// Off the island's dead trees into the rapids. Every tree row fires from the tree's own tile: the raft lands
        /// the player on tree 462 and the rope from each tree onto the next.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L327>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L756>.
        WATERFALL_ISLAND_TREE_462_JUMP_OFF => every_scenery(462, |p: &Placed| {
            vec![scenery(462, p.at(), to(654, 485), 130, &[click_at_tile(p.at()), can_kill_at(10)])]
        }).into(),
        WATERFALL_ISLAND_TREE_463_JUMP_OFF => every_scenery(463, |p: &Placed| {
            vec![scenery(463, p.at(), to(654, 485), 130, &[click_at_tile(p.at()), can_kill_at(10)])]
        }).into(),
        WATERFALL_ISLAND_TREE_482_JUMP_OFF => every_scenery(482, |p: &Placed| {
            vec![scenery(482, p.at(), to(654, 485), 130, &[click_at_tile(p.at()), can_kill_at(10)])]
        }).into(),

        WATERFALL_ISLAND_ROPE_TREE_462 => every_scenery(462, |p: &Placed| {
            vec![scenery(
                462,
                p.at(),
                to(662, 467),
                160,
                &[uses_item(item_id::ROPE, 0), click_at_tile(p.at())],
            )]
        }).into(),
        WATERFALL_ISLAND_ROPE_TREE_463 => every_scenery(463, |p: &Placed| {
            vec![scenery(
                463,
                p.at(),
                to(659, 471),
                160,
                &[uses_item(item_id::ROPE, 0), click_at_tile(p.at())],
            )]
        }).into(),
        WATERFALL_ROPE_TREE_482_BAXTORIAN_CAVE => every_scenery(482, |p: &Placed| {
            vec![scenery(
                482,
                p.at(),
                to(659, 3305),
                160,
                &[uses_item(item_id::ROPE, 0), click_at_tile(p.at())],
            )]
        }).into(),

        /// The rocks outside the mining camp's cell, climbed from the tile the bent window bar drops the player on. A
        /// slip costs 7 but lands there all the same.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/TouristTrap.java#L3350>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/TouristTrap.java#L2751>.
        TOURIST_TRAP_ROCKY_ELEVATION_953_CLIMB => every_scenery(953, |p: &Placed| {
            vec![scenery(953, p.plus(-1, 1), to(93, 799), 10, &[click_at_tile(p.at()), can_kill_at(7)])]
        }).into(),

        /// The Viyeldi caves' rock-hewn stairs (1114, 1123, 1124, 1125) and rocky walkways (558 to 561): each matched
        /// by id, a stair's side the player's absolute x or y. Each is a roll at Agility 50; a stair's slip lands where
        /// its descent would, a walkway's drops the player into the main caves.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestCaveAgility.java#L164>.
        LEGENDS_CAVE_ROCK_HEWN_STAIRS_1114 => every_scenery(1114, |p: &Placed| {
            vec![
                obstacle(
                    1114,
                    p.x,
                    p.z,
                    to(426, 3702),
                    AgilityObstacles::COST,
                    &[z_at_least(3706), when(level(Skill::AGILITY, 50)), can_kill_at(3)],
                ),
                obstacle(
                    1114,
                    p.x,
                    p.z,
                    to(426, 3706),
                    AgilityObstacles::COST,
                    &[z_at_most(3705), when(level(Skill::AGILITY, 50)), can_kill_at(3)],
                ),
            ]
        }).into(),

        LEGENDS_CAVE_ROCK_HEWN_STAIRS_1123 => every_scenery(1123, |p: &Placed| {
            vec![
                scenery(
                    1123,
                    p.plus(3, 1),
                    to(422, 3702),
                    AgilityObstacles::COST,
                    &[click_at_tile(p.at()), when(level(Skill::AGILITY, 50)), can_kill_at(3)],
                ),
                scenery(
                    1123,
                    p.plus(-1, 1),
                    to(426, 3702),
                    AgilityObstacles::COST,
                    &[click_at_tile(p.at()), when(level(Skill::AGILITY, 50)), can_kill_at(3)],
                ),
            ]
        }).into(),

        LEGENDS_CAVE_ROCKY_WALKWAY_558 => every_scenery(558, |p: &Placed| walkway(p, &[-1])).into(),
        LEGENDS_CAVE_ROCKY_WALKWAY_559 => every_scenery(559, |p: &Placed| walkway(p, &[1, -1])).into(),
        LEGENDS_CAVE_ROCKY_WALKWAY_560 => every_scenery(560, |p: &Placed| walkway(p, &[1, -1])).into(),
        LEGENDS_CAVE_ROCKY_WALKWAY_561 => every_scenery(561, |p: &Placed| walkway(p, &[1])).into(),

        LEGENDS_CAVE_ROCK_HEWN_STAIRS_1124 => every_scenery(1124, |p: &Placed| {
            vec![
                scenery(
                    1124,
                    p.plus(1, -1),
                    to(419, 3706),
                    AgilityObstacles::COST,
                    &[click_at_tile(p.at()), when(level(Skill::AGILITY, 50)), can_kill_at(3)],
                ),
                scenery(
                    1124,
                    p.plus(1, 3),
                    to(419, 3702),
                    AgilityObstacles::COST,
                    &[click_at_tile(p.at()), when(level(Skill::AGILITY, 50)), can_kill_at(3)],
                ),
            ]
        }).into(),

        LEGENDS_CAVE_ROCK_HEWN_STAIRS_1125 => every_scenery(1125, |p: &Placed| {
            vec![
                obstacle(
                    1125,
                    p.x,
                    p.z,
                    to(423, 3707),
                    AgilityObstacles::COST,
                    &[x_at_most(419), when(level(Skill::AGILITY, 50)), can_kill_at(3)],
                ),
                obstacle(
                    1125,
                    p.x,
                    p.z,
                    to(419, 3707),
                    AgilityObstacles::COST,
                    &[x_at_least(420), when(level(Skill::AGILITY, 50)), can_kill_at(3)],
                ),
            ]
        }).into(),

        BARBARIAN_AGILITY_COURSE_PIPE => every_scenery(671, barbarian_pipe).into(),
        BARBARIAN_AGILITY_COURSE_BACK_PIPE => every_scenery(672, barbarian_pipe).into(),

        WILDERNESS_AGILITY_COURSE_ROPE_SWING => any_placement(
            706,
            to(292, 108),
            AgilityObstacles::COST,
            &[when(level(Skill::AGILITY, 52)), note("a soft roll; a fall lands you at (293,2942)")],
        ).into(),

        WILDERNESS_AGILITY_COURSE_STEPPING_STONES => any_placement(
            707,
            to(297, 106),
            AgilityObstacles::COST,
            &[when(level(Skill::AGILITY, 52)), note("a soft roll; a fall lands you at (292,104)")],
        ).into(),
        WILDERNESS_AGILITY_COURSE_LEDGE => any_placement(
            708,
            to(301, 111),
            80,
            &[when(level(Skill::AGILITY, 52)), note("a soft roll; a fall lands you at (298,2945)")],
        ).into(),

        /// The stones again from where their handler stands the player between steps; (293,105) and (296,105) walk
        /// off instead.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/WildernessAgilityCourse.java#L134>.
        WILDERNESS_AGILITY_COURSE_STEPPING_STONES_MIDWAY => every_scenery(707, |p: &Placed| {
            midway(
                p,
                to(297, 106),
                &[stand(294, 104, 294, 104), stand(295, 104, 295, 104)],
                &[when(level(Skill::AGILITY, 52)), note("a soft roll; a fall lands you at (292,104)")],
            )
        }).into(),

        /// The ledge again from where its handler stands the player between steps; (296,112) walks off instead. From
        /// (300,111) no ledge is in reach and no step leads off, so nothing leaves it.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/WildernessAgilityCourse.java#L152>.
        WILDERNESS_AGILITY_COURSE_LEDGE_MIDWAY => every_scenery(708, |p: &Placed| {
            midway(
                p,
                to(301, 111),
                &[stand(297, 112, 297, 112), stand(298, 112, 298, 112), stand(299, 111, 298, 111)],
                &[when(level(Skill::AGILITY, 52)), note("a soft roll; a fall lands you at (298,2945)")],
            )
        }).into(),

        WATCHTOWER_OGRE_CHASM_JUMP_BACK =>
            any_placement(996, to(646, 805), AgilityObstacles::COST, &[when(level(Skill::AGILITY, 30))]).into(),

        /// The jump over the chasm, paying the bridge guard's toll of 20 coins. With no guard within 5 tiles there is
        /// nothing to pay; the toll is planned all the same.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L342>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L357>.
        WATCHTOWER_OGRE_CHASM_JUMP_OVER_TOLL => obstacle_anywhere(
            995,
            to(647, 799),
            250,
            &[when(level(Skill::AGILITY, 30)), pays(item_id::COINS, 20), answers(&["pay it"])],
        ),
        WATCHTOWER_TUNNEL_CAVE => any_placement(998, to(605, 803), AgilityObstacles::COST, &[]).into(),

        MAGE_ARENA_BARRIER => every_scenery(1027, |p: &Placed| {
            vec![
                obstacle(1027, p.x, p.z, to(228, 118), 10, &[z_at_least(120)]),
                obstacle(
                    1027,
                    p.x,
                    p.z,
                    to(228, 120),
                    40,
                    &[
                        z_at_most(119),
                        // Kolodion's permission, then no banned item carried or worn.
                        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/minigames/mage_arena/MageArena.java#L677
                        when(Prereq::all(&[
                            cache_at_least("mage_arena", 4),
                            Prereq::fact(Fact::not_carrying_mage_arena_banned()),
                        ])),
                    ],
                ),
            ]
        }).into(),

        GREW_ISLAND_ROPE_SWING_TIE_ROPE_MAINLAND_ISLAND => bespoke(grew_island_rope_swing_transport::for_world),
        LEGENDS_VIYELDI_ROPE_DOWN => bespoke(viyeldi_rope_down_transport::for_world),

        // The handler serves these ids on every world, but only location_data 2 places them.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/database/WorldPopulator.java#L213
        TAVERLEY_DUNGEON_PIPE_W_E => only_in(
            location_data(2),
            any_placement(1236, to(375, 3352), 10, &[when(level(Skill::AGILITY, 70))]).into(),
        ),
        TAVERLEY_DUNGEON_PIPE_E_W => only_in(
            location_data(2),
            any_placement(1237, to(372, 3352), 10, &[when(level(Skill::AGILITY, 70))]).into(),
        ),

        ENTRANA_RUBBLE => only_in(
            location_data(2),
            every_scenery(1286, |p: &Placed| {
                vec![
                    scenery(
                        1286,
                        p.plus(0, -1),
                        to(434, 551),
                        AgilityObstacles::COST,
                        &[click_at_tile(p.at()), when(level(Skill::AGILITY, 55))],
                    ),
                    scenery(
                        1286,
                        p.plus(0, 1),
                        to(434, 549),
                        AgilityObstacles::COST,
                        &[click_at_tile(p.at()), when(level(Skill::AGILITY, 55))],
                    ),
                ]
            }).into(),
        ),

        /// A flat 1 in 10 fall into the river for a fifth of maximum Hits; a fall that kills leaves the body on the
        /// bank it left.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L616>.
        TAVERLEY_CATHERBY_STEPPING_STONES => only_in(
            location_data(2),
            any_placement(
                1287,
                to(397, 502),
                90,
                &[
                    when(level(Skill::AGILITY, 50)),
                    note("a soft roll (10%); a fall lands you at (388,522)"),
                    can_kill_at(19),
                ],
            ).into(),
        ),
        /// The same stones the other way: see [`AgilityObstacles::TAVERLEY_CATHERBY_STEPPING_STONES`].
        CATHERBY_TAVERLEY_STEPPING_STONES => only_in(
            location_data(2),
            any_placement(
                1288,
                to(395, 502),
                120,
                &[
                    when(level(Skill::AGILITY, 50)),
                    note("a soft roll (10%); a fall lands you at (388,522)"),
                    can_kill_at(19),
                ],
            ).into(),
        ),

        /// Either way across again from the mid-river stone both handlers stand the player on.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L606>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L643>.
        TAVERLEY_CATHERBY_STEPPING_STONES_MIDWAY => only_in(
            location_data(2),
            every_scenery(1287, |p: &Placed| {
                midway(
                    p,
                    to(397, 502),
                    &[stand(396, 502, 395, 502)],
                    &[
                        when(level(Skill::AGILITY, 50)),
                        note("a soft roll (10%); a fall lands you at (388,522)"),
                        can_kill_at(19),
                    ],
                )
            }).into(),
        ),
        /// See [`AgilityObstacles::TAVERLEY_CATHERBY_STEPPING_STONES_MIDWAY`].
        CATHERBY_TAVERLEY_STEPPING_STONES_MIDWAY => only_in(
            location_data(2),
            every_scenery(1288, |p: &Placed| {
                midway(
                    p,
                    to(395, 502),
                    &[stand(396, 502, 397, 502)],
                    &[
                        when(level(Skill::AGILITY, 50)),
                        note("a soft roll (10%); a fall lands you at (388,522)"),
                        can_kill_at(19),
                    ],
                )
            }).into(),
        ),

        FALADOR_MEMBERS_WALL_HANDHOLDS => only_in(
            location_data(2),
            any_placement(1290, to(339, 544), 10, &[when(level(Skill::AGILITY, 40))]).into(),
        ),

        // A slip into the lava costs 21% of current Hits, which never kills.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L703
        KING_BLACK_DRAGON_LAVA_STONES_TO_LAVA_DUNGEON => only_in(
            location_data(2),
            any_placement(
                1291,
                to(272, 3012),
                AgilityObstacles::LAVA_STONES_COST,
                &[when(level(Skill::AGILITY, 67)), note("a soft roll; a slip lands you back at (281,3016)")],
            ).into(),
        ),
        LAVA_DUNGEON_LAVA_STONES_TO_KING_BLACK_DRAGON => only_in(
            location_data(2),
            any_placement(
                1292,
                to(281, 3015),
                AgilityObstacles::LAVA_STONES_COST,
                &[when(level(Skill::AGILITY, 67)), note("a soft roll; a slip lands you back at (271,3012)")],
            ).into(),
        ),

        // The side is the player's absolute y; a slip costs 20% of current Hits, which never kills.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L761
        SHILO_RIVER_STEPPING_STONE => only_in(
            location_data(2),
            every_scenery(1295, |p: &Placed| {
                vec![
                    scenery(
                        1295,
                        p.plus(-1, 1),
                        to(369, 829),
                        AgilityObstacles::COST,
                        &[
                            click_at_tile(p.at()),
                            when(level(Skill::AGILITY, 85)),
                            note("a soft roll; a slip lands you at (383,836)"),
                        ],
                    ),
                    scenery(
                        1295,
                        p.plus(1, -1),
                        to(367, 831),
                        AgilityObstacles::COST,
                        &[
                            click_at_tile(p.at()),
                            when(level(Skill::AGILITY, 85)),
                            note("a soft roll; a slip lands you at (383,833)"),
                        ],
                    ),
                ]
            }).into(),
        ),
        /// Across again from the stone the handler stands the player on, which counts as the north bank's side.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L746-L775>.
        SHILO_RIVER_STEPPING_STONE_MIDWAY => only_in(
            location_data(2),
            every_scenery(1295, |p: &Placed| {
                midway(
                    p,
                    to(367, 831),
                    &[stand(368, 830, 368, 830)],
                    &[when(level(Skill::AGILITY, 85)), note("a soft roll; a slip lands you at (383,833)")],
                )
            }).into(),
        ),

        LEGENDS_VIYELDI_ROPE_DOWN_AFTER_QUEST =>
            only_in(rule(|r| r.post_quest_regions_open), bespoke(viyeldi_rope_down_transport::after_quest)),
    }
}

impl AgilityObstacles {
    /// Above a ladder's 30 because many obstacles roll and a fall costs a retry. Rows write it qualified, as
    /// `AgilityObstacles::COST`.
    pub const COST: i32 = 45;

    /// The lava stones with their slips folded in: at the Agility 67 gate about 48% of jumps hold, so a crossing takes
    /// about 2.1 jumps. A stronger jumper overpays a little.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L687>.
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/util/rsc/Formulae.java#L358>.
    pub const LAVA_STONES_COST: i32 = 210;
}

/// West, east, north, south of a placement: the tiles a handler's exact-tile tests name.
const SIDES: [[i32; 2]; 4] = [[-1, 0], [1, 0], [0, -1], [0, 1]];

/// Where the rock climb puts a player standing `(dx, dz)` from rock `p`, or none where it moves no one. The landing
/// turns on the rock's direction; rock 749 alone drops a north or south climber straight across.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L338>.
fn rock_landing(p: &Placed, dx: i32, dz: i32) -> Option<Point> {
    let (east, west, north, south) = (dx == 1, dx == -1, dz == -1, dz == 1);
    match p.dir {
        1..=4 => {
            if east {
                Some(p.plus(-1, 0))
            } else if west {
                Some(p.plus(1, 0))
            } else if north {
                Some(if p.object_id == 749 { p.plus(0, 1) } else { p.plus(1, 0) })
            } else if south {
                Some(if p.object_id == 749 { p.plus(0, -1) } else { p.plus(1, 0) })
            } else {
                None
            }
        }
        6 => {
            if north {
                Some(p.plus(0, 1))
            } else if south {
                Some(p.plus(0, -1))
            } else if east {
                Some(p.plus(1, 1))
            } else if west {
                Some(p.plus(0, 1))
            } else {
                None
            }
        }
        0 => {
            if east {
                Some(p.plus(-1, 0))
            } else if west {
                Some(p.plus(1, 0))
            } else if north {
                Some(p.plus(0, 1))
            } else if south {
                Some(p.plus(0, -1))
            } else {
                None
            }
        }
        7 => {
            if east {
                Some(p.plus(-1, -1))
            } else if west {
                Some(p.plus(1, 0))
            } else if north {
                Some(p.plus(0, 1))
            } else if south {
                Some(p.plus(1, 0))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Rock `p` climbed from each side the climb serves, at `cost`. A slip costs `H/42 + 1` on the main floor and
/// `H/5 + 5` in the black area.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L131>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java#L167>.
fn rock_arms(p: &Placed, can_kill: i32, cost: i32) -> Vec<Spec> {
    let mut out = Vec::new();
    for s in SIDES {
        if let Some(to) = rock_landing(p, s[0], s[1]) {
            out.push(obstacle(
                p.object_id,
                p.x,
                p.z,
                to,
                cost,
                &[only_from(p.x + s[0], p.z + s[1]), when(level(Skill::AGILITY, 1)), can_kill_at(can_kill)],
            ));
        }
    }
    out
}

/// A tile a crossing's handler stands the player on between steps, and the placement clicked from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stand {
    on: Point,
    click: Point,
}

fn stand(x: i32, z: i32, click_x: i32, click_z: i32) -> Stand {
    Stand { on: Point::of(x, z), click: Point::of(click_x, click_z) }
}

/// Placement `p` clicked from each of `stands` that names it, landing on `landing`: the whole crossing again. No step
/// leads off these tiles; the server takes the click from a placement underfoot or beside.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Mob.java#L197>.
fn midway(p: &Placed, landing: Point, stands: &[Stand], options: &[RowOption]) -> Vec<Spec> {
    let mut clicked = options.to_vec();
    clicked.push(click_at_tile(p.at()));
    let mut out = Vec::new();
    for s in stands {
        if s.click == p.at() {
            out.push(scenery(p.object_id, s.on, landing, 80, &clicked));
        }
    }
    out
}

/// Rock `p` climbed from each stated side `(dx, dz)`, landing as [`rock_landing`].
fn rock_from(p: &Placed, can_kill: i32, sides: &[[i32; 2]]) -> Vec<Spec> {
    let mut out = Vec::new();
    for s in sides {
        // A side the rock moves nobody from has no landing, which fails when the crossing expands, as Java's does.
        out.push(scenery_to(
            p.object_id,
            p.plus(s[0], s[1]),
            rock_landing(p, s[0], s[1]),
            10,
            &[when(level(Skill::AGILITY, 1)), click_at_tile(p.at()), can_kill_at(can_kill)],
        ));
    }
    out
}

/// Ledge `p` crossed from either side: one facing 2 or 6 lands one tile past it (two for 753), one facing 0 or 4 one
/// tile past. A slip costs `H/42 + 1`.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L299>.
fn ledge_arms(p: &Placed) -> Vec<Spec> {
    let past = if p.object_id == 753 { 2 } else { 1 };
    let mut out = Vec::new();
    if p.dir == 2 || p.dir == 6 {
        out.push(ledge(p, p.plus(-1, 0), p.plus(past, 0)));
        out.push(ledge(p, p.plus(1, 0), p.plus(-past, 0)));
    } else if p.dir == 0 || p.dir == 4 {
        out.push(ledge(p, p.plus(0, -1), p.plus(0, 1)));
        out.push(ledge(p, p.plus(0, 1), p.plus(0, -1)));
    }
    out
}

fn ledge(p: &Placed, from: Point, to: Point) -> Spec {
    obstacle(
        p.object_id,
        p.x,
        p.z,
        to,
        10,
        &[only_from(from.x, from.y), when(level(Skill::AGILITY, 1)), can_kill_at(1)],
    )
}

/// Spear rock `p` searched and disarmed: from the column west of it the player lands one tile east, from anywhere else
/// one tile west. A failed disarm springs the trap for `H/6 + 1`.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L252>.
fn spear_rock_arms(p: &Placed) -> Vec<Spec> {
    vec![
        obstacle(
            p.object_id,
            p.x,
            p.z,
            p.plus(1, 0),
            250,
            &[
                x_in(p.x - 1, p.x - 1),
                when(level(Skill::THIEVING, 1)),
                answers(&["yes"]),
                second_command(),
                note("a disarm roll; retried until it holds"),
                can_kill_at(1),
            ],
        ),
        obstacle(
            p.object_id,
            p.x,
            p.z,
            p.plus(-1, 0),
            250,
            &[
                x_at_least(p.x),
                when(level(Skill::THIEVING, 1)),
                answers(&["yes"]),
                second_command(),
                note("a disarm roll; retried until it holds"),
                can_kill_at(1),
            ],
        ),
    ]
}

/// Stone bridge `p` jumped or crossed: from the column west of it the player lands three tiles east of its tile, from
/// three east of it one tile west; likewise north and south. A slip drops the player to the floor below for
/// `H/5 + 5`.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassAgilityObstacles.java#L108>.
fn bridge_arms(p: &Placed) -> Vec<Spec> {
    let (x, z) = (p.x, p.z);
    vec![
        bridge(p, p.plus(3, 0), &[x_in(x - 1, x - 1)]),
        bridge(p, p.plus(-1, 0), &[x_in(x + 3, x + 3)]),
        bridge(p, p.plus(0, 3), &[x_in(x, x + 2), z_in(z - 1, z - 1)]),
        bridge(p, p.plus(0, -1), &[x_in(x, x + 2), z_in(z + 3, z + 3)]),
    ]
}

fn bridge(p: &Placed, to: Point, side: &[RowOption]) -> Spec {
    let mut options = side.to_vec();
    options.push(when(level(Skill::AGILITY, 1)));
    options.push(can_kill_at(6));
    obstacle(p.object_id, p.x, p.z, to, AgilityObstacles::COST, &options)
}

/// Stone bridge `p` from the tile past each end of its span, landing as [`bridge_arms`].
///
/// Panics when the bridge faces other than 0 or 6.
fn bridge_from(p: &Placed) -> Vec<Spec> {
    let ends: [[Point; 2]; 2] = match p.dir {
        6 => [[p.plus(-1, 0), p.plus(3, 0)], [p.plus(3, 0), p.plus(-1, 0)]],
        0 => [[p.plus(0, -1), p.plus(0, 3)], [p.plus(0, 3), p.plus(0, -1)]],
        _ => panic!("stone bridge {} @{} faces {}; bridgeFrom knows 0 and 6", p.object_id, p.at(), p.dir),
    };
    let mut out = Vec::new();
    for e in ends {
        out.push(scenery(
            p.object_id,
            e[0],
            e[1],
            AgilityObstacles::COST,
            &[when(level(Skill::AGILITY, 1)), click_at_tile(p.at()), can_kill_at(6)],
        ));
    }
    out
}

/// A west-passage trap rock cleared from the east: from two columns east of it the player lands one tile west of it on
/// row 3446; from elsewhere the trap throws them back.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java#L75>.
fn west_passage_clear(p: &Placed) -> Spec {
    obstacle(p.object_id, p.x, p.z, to(p.x - 1, 3446), 10, &[x_in(p.x + 2, p.x + 2)])
}

/// The same rock's trip wire stepped over, from either side. A brush (3 in 20) throws the player back through every
/// trap to the passage's mouth, so the deeper the rock the more it can cost.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java#L89>.
fn west_passage_step_over(p: &Placed, can_kill: i32) -> Vec<Spec> {
    vec![
        obstacle(
            p.object_id,
            p.x,
            p.z,
            to(p.x + 1, 3446),
            210,
            &[x_in(p.x - 1, p.x - 1), answers(&["step over"]), second_command(), can_kill_at(can_kill)],
        ),
        obstacle(
            p.object_id,
            p.x,
            p.z,
            to(p.x - 1, 3446),
            210,
            &[x_in(p.x + 2, p.x + 2), answers(&["step over"]), second_command(), can_kill_at(can_kill)],
        ),
    ]
}

/// Either end of the Barbarian course's pipe; the side is the player's absolute y.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/BarbarianAgilityCourse.java#L55>.
fn barbarian_pipe(p: &Placed) -> Vec<Spec> {
    vec![
        obstacle(
            p.object_id,
            p.x,
            p.z,
            to(487, 554),
            AgilityObstacles::COST,
            &[z_at_most(551), when(level(Skill::AGILITY, 35))],
        ),
        obstacle(
            p.object_id,
            p.x,
            p.z,
            to(487, 551),
            AgilityObstacles::COST,
            &[z_at_least(552), when(level(Skill::AGILITY, 35))],
        ),
    ]
}

/// Walkway stone `p` stepped onto from each stated neighbour: the player lands on the stone's own tile, or slips into
/// the main caves for up to 31.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestCaveAgility.java#L42>.
fn walkway(p: &Placed, dxs: &[i32]) -> Vec<Spec> {
    let mut out = Vec::new();
    for &dx in dxs {
        out.push(scenery(
            p.object_id,
            p.plus(dx, 0),
            p.at(),
            10,
            &[click_at_tile(p.at()), when(level(Skill::AGILITY, 50)), can_kill_at(31)],
        ));
    }
    out
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for a in AgilityObstacles::VALUES {
        out.extend(a.expand(env));
    }
    out
}
