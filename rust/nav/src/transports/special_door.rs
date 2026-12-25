//! `openrsc.nav.transports.SpecialDoor`.

use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::Feature;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::kit;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transport_ref::Arm;
use crate::transports::spec::door::{
    self, door, door_per_arm, every_door, every_door_by_side, every_scenery_door, every_scenery_door_by_side,
    scenery_door, scenery_door_per_arm,
};
use crate::transports::spec::every_placement::{Placed, every_boundary};
use crate::transports::spec::rows::{
    RowOption, answers, by_world, costs, high_to_low_cost, high_to_low_lands_at, high_to_low_price, low_to_high_cost,
    low_to_high_lands_at, note, only_in, opened_with, pays,
};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec::Spec;
use crate::transports::spec::world_gate::{feature, item};

registry_enum! {
    /// Doors and gates that open only for some accounts or only from one side: guild doors, quest and key doors,
    /// picked locks, one-way exits. A door anyone may open is not here: the collision map leaves it open
    /// (`ServerData::is_generic_free_door`).
    pub enum SpecialDoor: Registry::SpecialDoor {
        /// A worn cooking cape stands in for the chef's hat, on a world that has the cape.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L720>.
        DOOR_COOKING_GUILD => by_world(
            item(item_id::COOKING_CAPE),
            door(43, 179, 488, 0, all_of(&[skill(Skill::COOKING, 32), kit::CHEF_GEAR()]), &[]),
            door(43, 179, 488, 0, all_of(&[skill(Skill::COOKING, 32), kit::CHEFS_HAT()]), &[]),
        ),
        DOOR_CHAMPIONS_GUILD => door(44, 150, 554, 0, quest_pts(32), &[]),

        /// Only entering, from y < 3381, asks for the level.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L669>.
        DOOR_MINING_GUILD => door_per_arm(55, 268, 3381, 0, skill(Skill::MINING, 60), Prereq::always(), &[]),
        /// A worn crafting cape stands in for the brown apron, on a world that has the cape.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L697>.
        DOOR_CRAFTING_GUILD => by_world(
            item(item_id::CRAFTING_CAPE),
            door(68, 347, 601, 0, all_of(&[skill(Skill::CRAFTING, 40), kit::CRAFTING_GEAR()]), &[]),
            door(68, 347, 601, 0, all_of(&[skill(Skill::CRAFTING, 40), kit::BROWN_APRON()]), &[]),
        ),
        DOOR_FISHING_GUILD => door(112, 586, 524, 0, skill(Skill::FISHING, 68), &[]),
        DOOR_WIZARDS_GUILD => door(146, 599, 757, 1, skill(Skill::MAGIC, 66), &[]),

        /// From x <= 198 the bronze key opens it, at stage 2 and only while Lady Keli is out of sight; from the other
        /// side a click opens it.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/PrinceAliRescue.java#L988>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/PrinceAliRescue.java#L1043>.
        DOOR_PRINCE_ALI_JAIL => door_per_arm(
            45,
            199,
            640,
            1,
            all_of(&[carrying(item_id::BRONZE_KEY), quest_at(Quest::PRINCE_ALI_RESCUE, 2)]),
            Prereq::always(),
            &[
                opened_with(item_id::BRONZE_KEY),
                note("the planner ignores Lady Keli, who must be lured away first"),
            ],
        ),
        DOOR_HEROS_GUILD => every_door(74, quest_done(Quest::HEROES_QUEST), &[]).into(),
        DOOR_LUCIEN_HIDEOUT => every_door(109, quest_stage(Quest::TEMPLE_OF_IKOV, 1), &[]).into(),
        /// Free from inside the chamber of fear (y 3335 to 3341).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L427>.
        DOOR_TEMPLE_IKOV_FEAR_ROOM => every_door_by_side(
            104,
            |_p, from| from.y >= 3335 && from.y <= 3341,
            Prereq::always(),
            wearing(item_id::PENDANT_OF_LUCIEN),
            &[],
        ).into(),
        /// Without the boots the bridge gives way under the player.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L441>.
        DOOR_TEMPLE_IKOV_BRIDGE => every_door_by_side(
            105,
            |_p, from| from.x >= 546,
            Prereq::always(),
            wearing(item_id::BOOTS_OF_LIGHTFOOTEDNESS),
            &[],
        ).into(),
        DOOR_TEMPLE_IKOV_ICE_ARROW => every_door_by_side(
            106,
            |_p, from| from.x >= 536,
            Prereq::always(),
            any_of(&[quest_done(Quest::TEMPLE_OF_IKOV), cache_on("openSpiderDoor")]),
            &[],
        ).into(),
        DOOR_TEMPLE_IKOV_LEVER_PULL =>
            every_door(107, any_of(&[quest_done(Quest::TEMPLE_OF_IKOV), cache_on("completeLever")]), &[]).into(),
        DOOR_TEMPLE_IKOV_FIRE =>
            every_door(108, any_of(&[quest_done(Quest::TEMPLE_OF_IKOV), cache_on("killedLesarkus")]), &[]).into(),
        DOOR_TEMPLE_IKOV_SHINY_KEY =>
            every_door(110, carrying(item_id::SHINY_KEY), &[opened_with(item_id::SHINY_KEY)]).into(),

        /// Ernest the Chicken's handler takes it, and opens it only from y >= 553.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ErnestTheChicken.java#L547>.
        DOOR_DRAYNOR_MANOR_LOBBY => every_door_by_side(
            36,
            |_p, from| from.y >= 553,
            Prereq::always(),
            Prereq::never(),
            &[note("never opens from inside; leave by the back door")],
        ).into(),

        /// From x <= 270 the guards' uniform must be worn: iron chain mail (the body or the top) and a medium bronze
        /// helmet. From inside it opens free.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/BlackKnightsFortress.java#L289>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/BlackKnightsFortress.java#L327>.
        DOOR_BLACK_KNIGHT_GUARD => door_per_arm(
            38,
            271,
            441,
            1,
            all_of(&[
                any_of(&[wearing(item_id::IRON_CHAIN_MAIL_BODY), wearing(item_id::IRON_CHAIN_MAIL_TOP)]),
                wearing(item_id::MEDIUM_BRONZE_HELMET),
            ]),
            Prereq::always(),
            &[],
        ),

        /// From y <= 442 the first click sets a Black Knight within 5 tiles on the player; the next goes through.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/BlackKnightsFortress.java#L361>.
        DOOR_BLACK_KNIGHT_ESCAPE => door(
            40,
            278,
            443,
            0,
            Prereq::always(),
            &[note("the planner ignores the Black Knights, who stop you while near")],
        ),

        /// Wydin hires only a player wearing a white apron, and lets one through only while it is worn.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/portsarim/WydinsGrocery.java#L129>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/portsarim/WydinsGrocery.java#L145>.
        DOOR_WYDIN_GROCERY =>
            door(47, 277, 658, 1, all_of(&[cache_on("job_wydin"), wearing(item_id::WHITE_APRON)]), &[]),
        DOOR_WITCHS_MAIN_ROOM => door(70, 358, 495, 1, Prereq::always(), &[]),

        /// Opens for a Phoenix Gang member ([`SpecialDoor::ARRAV_GANG`] [`SpecialDoor::ARRAV_PHOENIX`], or the quest
        /// done as one) past stage 4. The handler moves a gang member one tile further after the door, so each arm
        /// lands two tiles from where it started.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ShieldOfArrav.java#L545-L587>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ShieldOfArrav.java#L85>.
        DOOR_PHOENIX_HQ => door(
            19,
            110,
            3370,
            0,
            all_of(&[
                quest_stage(Quest::SHIELD_OF_ARRAV, 5),
                any_of(&[
                    cache_is(SpecialDoor::ARRAV_GANG, SpecialDoor::ARRAV_PHOENIX),
                    quest_at(Quest::SHIELD_OF_ARRAV, SpecialDoor::ARRAV_DONE_PHOENIX),
                ]),
            ]),
            &[low_to_high_lands_at(110, 3371), high_to_low_lands_at(110, 3368)],
        ),
        /// Opens for a Black Arm member ([`SpecialDoor::ARRAV_GANG`] [`SpecialDoor::ARRAV_BLACK_ARM`], or the quest
        /// done as one) past stage 4.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ShieldOfArrav.java#L531-L544>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ShieldOfArrav.java#L80>.
        DOOR_BLACKARM_HQ => door(
            21,
            148,
            533,
            0,
            all_of(&[
                quest_stage(Quest::SHIELD_OF_ARRAV, 5),
                any_of(&[
                    cache_is(SpecialDoor::ARRAV_GANG, SpecialDoor::ARRAV_BLACK_ARM),
                    quest_at(Quest::SHIELD_OF_ARRAV, SpecialDoor::ARRAV_DONE_BLACK_ARM),
                ]),
            ]),
            &[],
        ),

        DOOR_DRAYNOR_MANOR_BACK => door(37, 199, 551, 0, Prereq::always(), &[]),
        /// Without the Khazard helmet and chainmail worn, only the outer side of the doors on x 603 and on y 699 is
        /// stopped; every other side opens.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L474>.
        DOOR_KHAZARD_HOUSE => every_door_by_side(
            113,
            |p, from| (p.x == 603 && from.x < p.x) || (p.z == 699 && from.y < p.z),
            all_of(&[wearing(item_id::KHAZARD_HELMET), wearing(item_id::KHAZARD_CHAINMAIL)]),
            Prereq::always(),
            &[],
        ).into(),
        DOOR_KHAZARD_BFIELD_LOBBY =>
            every_door(114, any_of(&[quest_stage(Quest::FIGHT_ARENA, 3), cache_on("freed_servil")]), &[]).into(),
        DOOR_KHAZARD_BATTLE_FIELD => every_door(115, Prereq::always(), &[]).into(),

        DOOR_MAGIC_WHISTLE => every_door(116, Prereq::always(), &[]).into(),
        DOOR_MERLIN_LOCKED => every_door(
            117,
            any_of(&[
                quest_done(Quest::THE_HOLY_GRAIL),
                all_of(&[quest_stage(Quest::THE_HOLY_GRAIL, 1), quest_done(Quest::MERLINS_CRYSTAL)]),
            ]),
            &[],
        ).into(),
        DOOR_TO_BRAVEK => every_door_by_side(
            121,
            |_p, from| from.x >= 648,
            quest_stage(Quest::PLAGUE_CITY, 9),
            Prereq::always(),
            &[],
        ).into(),

        DOOR_REHNISON_FAMILY => every_door(122, quest_stage(Quest::PLAGUE_CITY, 6), &[]).into(),

        /// From outside (y <= 605 or y >= 612) a mourner turns the player away unless a warrant is carried; from
        /// inside it opens free.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L563>.
        DOOR_INFECTED_ELENA => every_door_by_side(
            123,
            |_p, from| from.y <= 605 || from.y >= 612,
            any_of(&[quest_stage(Quest::PLAGUE_CITY, 11), carrying(item_id::WARRANT)]),
            Prereq::always(),
            &[],
        )
        .written_for(&[Point::of(635, 612), Point::of(637, 606)])
        .into(),

        DOOR_ELENA_HOUSE => every_door(152, quest_done(Quest::PLAGUE_CITY), &[]).into(),

        DOOR_MOURNER_HEADQUARTERS => every_door(
            138,
            all_of(&[
                wearing(item_id::DOCTORS_GOWN),
                any_of(&[cache_on("rotten_apples"), quest_stage(Quest::BIOHAZARD, 5)]),
            ]),
            &[],
        ).into(),

        DOOR_SICK_MOURNER => every_door_by_side(
            141,
            |_p, from| from.y >= 1513,
            Prereq::always(),
            wearing(item_id::DOCTORS_GOWN),
            &[],
        ).into(),

        DOOR_GUIDOR_ROOM => every_door_by_side(
            145,
            |_p, from| from.x <= 82,
            quest_stage(Quest::BIOHAZARD, 7),
            all_of(&[
                quest_stage(Quest::BIOHAZARD, 7),
                all_of(&[wearing(item_id::PRIEST_ROBE), wearing(item_id::PRIEST_GOWN)]),
            ]),
            &[],
        ).into(),
        DOOR_TRAINING_OGRES => every_door(150, Prereq::always(), &[]).into(),

        /// Opens only from x >= 407. The handler tests the stage as `>= 8`, which a completed quest's -1 fails, so
        /// the door stays shut once the quest is done.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L194>.
        DOOR_SHIPYARD_FOREMAN => every_door_by_side(
            161,
            |_p, from| from.x >= 407,
            all_of(&[
                quest_stage(Quest::GRAND_TREE, 8),
                Prereq::not_fact(Fact::quest_complete(QuestId::GRAND_TREE.id())),
            ]),
            Prereq::never(),
            &[],
        ).into(),

        /// Ernest the Chicken's handler takes every door 32 by id, so this one, outside the basement, opens on the
        /// basement's levers too.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ErnestTheChicken.java#L644>.
        DOOR_ERNEST_RIGHT_BOTTOM => door(
            32,
            279,
            1383,
            0,
            all_of(&[
                cache_on("LeverA"),
                cache_on("LeverB"),
                cache_off("LeverC"),
                cache_off("LeverD"),
                cache_off("LeverE"),
                cache_off("LeverF"),
            ]),
            &[],
        ),

        /// Locked, unless the world has `want_barter_wormbrains` on: then the click starts Wormbrain's dialogue
        /// instead.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L787>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/portsarim/WormBrain.java#L21>.
        DOOR_WORMBRAIN_CELL => door(
            30,
            283,
            665,
            0,
            Prereq::never(),
            &[note("opens only through the WormBrain dialogue, which the planner does not drive")],
        ),

        DOOR_ARDY_DUNG_SE => door(88, 509, 3441, 0, all_of(&[cache_on("north_leverA"), cache_on("south_lever")]), &[]),
        DOOR_ARDY_DUNG_SW => door(90, 512, 3441, 0, all_of(&[cache_on("north_leverA"), cache_off("south_lever")]), &[]),
        DOOR_PERFECT_GOLD => every_door(
            91,
            any_of(&[
                quest_done(Quest::FAMILY_CREST),
                all_of(&[cache_on("north_leverA"), cache_on("north_leverB"), cache_off("south_lever")]),
            ]),
            &[],
        ).into(),
        DOOR_ARDY_DUNG_N => every_door(
            92,
            all_of(&[cache_off("north_leverA"), any_of(&[cache_on("south_lever"), cache_on("north_leverB")])]),
            &[],
        ).into(),

        DOOR_WITCHS_RAT_MAGNET => door(71, 356, 495, 1, quest_stage(Quest::WITCHES_HOUSE, 2), &[]),

        DOOR_WITCHS_HIDEOUT => door(72, 356, 492, 1, Prereq::always(), &[]),

        /// Opens once the witch has left it unlocked, at stage 3; at stage 2 a click calls her out.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/WitchesHouse.java#L186>.
        DOOR_WITCHS_SHED => door(73, 351, 492, 0, quest_stage(Quest::WITCHES_HOUSE, 3), &[]),

        DOOR_GARV_GUARD =>
            door(75, 463, 681, 0, any_of(&[quest_done(Quest::HEROES_QUEST), cache_on("garv_door")]), &[]),
        DOOR_GRUBOR_CODE =>
            door(76, 439, 694, 0, all_of(&[cache_on("blackarm_mission"), cache_on("talked_grubor")]), &[]),
        DOOR_GRIP_ROOM =>
            door(77, 463, 676, 0, any_of(&[quest_done(Quest::HEROES_QUEST), cache_on("talked_grip")]), &[]),
        DOOR_CHARLIE_COOK =>
            door(78, 448, 682, 0, any_of(&[quest_done(Quest::HEROES_QUEST), cache_on("talked_alf")]), &[]),

        STRANGE_PANEL_COOK => every_door(79, Prereq::always(), &[]).into(),

        /// The four items are taken as the player passes from x >= 259.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/DragonSlayer.java#L430>.
        DOOR_MAP_PIECE_DWARVEN => every_door_by_side(
            57,
            |_p, from| from.x <= 258,
            Prereq::always(),
            all_of(&[
                carrying(item_id::WIZARDS_MIND_BOMB),
                carrying(item_id::SILK),
                carrying(item_id::LOBSTER_POT),
                carrying(item_id::UNFIRED_BOWL),
            ]),
            &[
                pays(item_id::WIZARDS_MIND_BOMB, 1),
                pays(item_id::SILK, 1),
                pays(item_id::LOBSTER_POT, 1),
                pays(item_id::UNFIRED_BOWL, 1),
            ],
        ).into(),

        /// Going through from Crandor's side sets `crandor_shortcut`, which opens it from the other side.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/DragonSlayer.java#L444>.
        DOOR_CRANDOR_KARAMJA => every_door_by_side(
            58,
            |_p, from| from.y <= 3517,
            Prereq::always(),
            any_of(&[quest_done(Quest::DRAGON_SLAYER), cache_on("crandor_shortcut")]),
            &[note("Dragon Slayer done stands in for the unobservable crandor_shortcut flag")],
        ).into(),

        DOOR_MELZAR_BASEMENT => every_door_by_side(
            54,
            |p, from| from.x == p.x - 1,
            Prereq::always(),
            Prereq::never(),
            &[note("exit-only")],
        ).into(),

        /// From x >= 374, while the suit of armour stands in its alcove, a click brings it to life instead.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/DruidicRitual.java#L325>.
        DOOR_DRUIDIC_GUARDED => door(
            63,
            374,
            3332,
            1,
            Prereq::always(),
            &[
                high_to_low_price(1_000_000),
                note("the planner ignores the suit of armour, which attacks on approach"),
            ],
        ),
        DOOR_DRUIDIC_WALK_A => door(64, 367, 3332, 1, Prereq::always(), &[]),
        DOOR_DRUIDIC_WALK_B => door(64, 369, 3336, 0, Prereq::always(), &[]),

        UNUSUAL_WALL_SCORPION => door(87, 383, 3353, 0, quest_at(Quest::SCORPION_CATCHER, 2), &[]),
        RAT_CAGE_CLOCK_TOWER => every_boundary(111, |p| {
            landing_both_sides(
                p,
                any_of(&[quest_done(Quest::CLOCK_TOWER), cache_on("rats_dead")]),
                |from| if from.x >= 583 { Point::of(582, 3476) } else { Point::of(583, 3476) },
                &[],
            )
        }).into(),

        /// Without the cat delivered, Kardia blasts the player for current Hits / 5 + 5 instead.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java#L58>.
        DOOR_KARDIAS_PLACE => every_door(173, cache_on("kardia_cat"), &[]).into(),

        /// The jail flag cannot be observed, so this arm may be taken while jailed; the answers then refuse Shantay's
        /// fine and take his free transfer to the Port Sarim jail.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L272>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L957>.
        JAIL_DOOR_SHANTAY_PASS => every_door(
            176,
            cache_off("shantay_jail"),
            &[answers(&["not having my money"]), answers(&["do your worst"])],
        ).into(),

        JAIL_DOOR_MINING_CAVE => every_boundary(180, |p| {
            landing_by_side(
                p,
                |_q, from| from.x >= 72,
                carrying_count(item_id::ROCKS, 15),
                Prereq::never(),
                |_from| Point::of(69, 3625),
                &[pays(item_id::ROCKS, 15), high_to_low_cost(70), note("the jail mercenary must be at the gate")],
            )
        }).into(),

        TENT_DOOR_ANVIL => every_boundary(198, |p| {
            landing_by_side(
                p,
                |_q, from| from.y <= 793,
                Prereq::always(),
                Prereq::never(),
                |_from| Point::of(171, 795),
                &[],
            )
        }).into(),

        STURDY_IRON_GATE => every_boundary(200, |p| {
            landing_by_side(
                p,
                |_q, from| from.y >= 3617,
                carrying(item_id::WROUGHT_IRON_KEY),
                Prereq::always(),
                |from| if from.y >= 3617 { Point::of(from.x, from.y - 1) } else { Point::of(from.x, from.y + 1) },
                &[],
            )
        }).into(),

        DOOR_FIX_DWARF_CANNON => every_door(194, quest_at(Quest::DWARF_CANNON, 4), &[]).into(),
        DOOR_DWARF_CANNON_ENGINEER => door(197, 278, 493, 1, quest_stage(Quest::DWARF_CANNON, 5), &[]),

        LOW_FENCE_LUMBER_MILL => door(199, 51, 438, 1, quest_stage(Quest::GERTRUDES_CAT, 2), &[]),

        /// Clock Tower claims the wall at (584,3457) by its tile and opens it the same way.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/ClockTower.java#L381>.
        ODD_LOOKING_WALL => every_door(22, Prereq::always(), &[]).into(),

        DOOR_BRASS_KEY => every_door(23, carrying(item_id::BRASS_KEY), &[opened_with(item_id::BRASS_KEY)]).into(),
        DOOR_DRAYNOR_CLOSET_KEY =>
            every_door(35, carrying(item_id::CLOSET_KEY), &[opened_with(item_id::CLOSET_KEY)]).into(),

        DOOR_WITCHS_FRONT_KEY => every_door(
            69,
            all_of(&[carrying(item_id::FRONT_DOOR_KEY), quest_stage(Quest::WITCHES_HOUSE, 1)]),
            &[opened_with(item_id::FRONT_DOOR_KEY)],
        ).into(),
        DOOR_PHOENIX_WEAPON_KEY => door(
            20,
            103,
            532,
            0,
            carrying(item_id::PHOENIX_GANG_WEAPON_KEY),
            &[opened_with(item_id::PHOENIX_GANG_WEAPON_KEY), costs(70)],
        ),
        DOOR_WATERFALL_OLD_KEY =>
            every_door(135, carrying(item_id::AN_OLD_KEY), &[opened_with(item_id::AN_OLD_KEY)]).into(),
        DOOR_MELZAR_MAZE_KEY => every_door(60, carrying(item_id::MAZE_KEY), &[opened_with(item_id::MAZE_KEY)]).into(),
        DOOR_HEROS_MISC_KEY =>
            every_door(80, carrying(item_id::MISCELLANEOUS_KEY), &[opened_with(item_id::MISCELLANEOUS_KEY)]).into(),
        DOOR_GRIP_TREASURE_KEY =>
            every_door(81, carrying(item_id::BUNCH_OF_KEYS), &[opened_with(item_id::BUNCH_OF_KEYS)]).into(),
        /// Opens on a plain click while the key is carried.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/TouristTrap.java#L3238>.
        DOOR_TT_CELL_DOOR_KEY => door(177, 88, 801, 1, carrying(item_id::CELL_DOOR_KEY), &[]),

        /// Opening it carrying Ana in a barrel loses her to the guards and sends the player to jail.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/TouristTrap.java#L2659>.
        TOURIST_TRAP_IRON_GATE => every_scenery_door(
            932,
            all_of(&[carrying(item_id::METAL_KEY), not_carrying(item_id::ANA_IN_A_BARREL)]),
            &[costs(110)],
        ).into(),

        TENT_DOOR_AL_SHABIM => every_door(196, Prereq::always(), &[]).into(),

        DOOR_DUSTY_KEY => door(84, 355, 3353, 1, carrying(item_id::DUSTY_KEY), &[opened_with(item_id::DUSTY_KEY)]),

        /// Scorpion Catcher takes the jail keys only on the doors at y 3428 and y 3425.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/ScorpionCatcher.java#L569>.
        DOOR_VELRAK_CELL => every_boundary(83, |p| {
            if p.z == 3428 || p.z == 3425 {
                vec![door(83, p.x, p.z, p.dir, carrying(item_id::JAIL_KEYS), &[opened_with(item_id::JAIL_KEYS)])]
            } else {
                vec![]
            }
        }).into(),

        // Each colour key is used up at its door, either way through:
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L1098
        DOOR_MELZAR_RED_KEY => every_door(
            48,
            carrying(item_id::RED_KEY),
            &[opened_with(item_id::RED_KEY), pays(item_id::RED_KEY, 1)],
        ).into(),
        DOOR_MELZAR_ORANGE_KEY => every_door(
            49,
            carrying(item_id::ORANGE_KEY),
            &[opened_with(item_id::ORANGE_KEY), pays(item_id::ORANGE_KEY, 1)],
        ).into(),
        DOOR_MELZAR_YELLOW_KEY => every_door(
            50,
            carrying(item_id::YELLOW_KEY),
            &[opened_with(item_id::YELLOW_KEY), pays(item_id::YELLOW_KEY, 1)],
        ).into(),
        DOOR_MELZAR_BLUE_KEY => every_door(
            51,
            carrying(item_id::BLUE_KEY),
            &[opened_with(item_id::BLUE_KEY), pays(item_id::BLUE_KEY, 1)],
        ).into(),
        DOOR_MELZAR_BLACK_KEY => every_door(
            52,
            carrying(item_id::BLACK_KEY),
            &[opened_with(item_id::BLACK_KEY), pays(item_id::BLACK_KEY, 1)],
        ).into(),
        DOOR_MELZAR_MAGENTA_KEY => every_door(
            53,
            carrying(item_id::MAGENTA_KEY),
            &[opened_with(item_id::MAGENTA_KEY), pays(item_id::MAGENTA_KEY, 1)],
        ).into(),

        // A lock-picked door lets a click through only from the side its handler names; from anywhere
        // else the lock is picked, a Thieving roll:
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/thieving/Thieving.java#L640
        DOOR_THIEVE_50GP => every_door_by_side(
            93,
            |_p, from| from.y <= 591,
            Prereq::always(),
            skill(Skill::THIEVING, 7),
            &[],
        ).into(),

        /// The four doors the handler lists by tile ask Thieving 16 and let one side through on a click; any other
        /// door 94 asks 1 and is picked from both sides.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/thieving/Thieving.java#L578>.
        DOOR_THIEVE_PICKLOCK => every_boundary(94, picklock94).into(),

        DOOR_ARDOUGNE_SEWER => every_door_by_side(
            95,
            |_p, from| from.x <= 556,
            Prereq::always(),
            skill(Skill::THIEVING, 31),
            &[],
        ).into(),

        DOOR_CHAOS_DRUID_TOWER => every_door_by_side(
            96,
            |_p, from| from.y <= 555,
            Prereq::always(),
            skill(Skill::THIEVING, 46),
            &[],
        ).into(),

        DOOR_PALADIN_CASTLE => every_door_by_side(
            97,
            |_p, from| from.y >= 1548 && from.x == 609,
            Prereq::always(),
            skill(Skill::THIEVING, 61),
            &[],
        ).into(),
        DOOR_PIRATE_HIDEOUT => every_door_by_side(
            99,
            |_p, from| (from.x >= 263 && from.x <= 269 && from.y == 104) || (from.x == 266 && from.y >= 100),
            Prereq::always(),
            all_of(&[skill(Skill::THIEVING, 39), carrying(item_id::LOCKPICK)]),
            &[],
        ).into(),
        DOOR_ANIMATED_AXE => every_door_by_side(
            100,
            |_p, from| from.y >= 103 && from.y <= 107,
            Prereq::always(),
            all_of(&[skill(Skill::THIEVING, 32), carrying(item_id::LOCKPICK)]),
            &[],
        ).into(),
        DOOR_YANILLE_SHORTCUT => every_door(
            162,
            all_of(&[skill(Skill::THIEVING, 82), carrying(item_id::LOCKPICK)]),
            &[low_to_high_cost(70), high_to_low_cost(180)],
        ).into(),

        /// The jump moves the player one tile along x, to the wall's x - 1 from its own x and to x + 1 otherwise, so
        /// only a wall facing dir 1 is a crossing.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/BarbarianAgilityCourse.java#L163>.
        LOW_WALL_BARB_LEFT => every_boundary(163, |p| {
            if p.dir == 1 { vec![door(163, p.x, p.z, p.dir, Prereq::always(), &[])] } else { vec![] }
        }).into(),
        LOW_WALL_BARB_RIGHT => every_boundary(164, |p| {
            if p.dir == 1 { vec![door(164, p.x, p.z, p.dir, Prereq::always(), &[])] } else { vec![] }
        }).into(),
        /// Tree Gnome Village takes only the fences on y 705 and the one at (540,445).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TreeGnomeVillage.java#L850>.
        LOOSE_FENCE_TGV => every_boundary(101, |p| {
            if p.z == 705 || (p.x == 540 && p.z == 445) {
                vec![door(101, p.x, p.z, p.dir, Prereq::always(), &[])]
            } else {
                vec![]
            }
        }).into(),

        // Each tutorial door asks for its guide's tutorial stage, at its own tile only:
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L73
        TUT_DOOR_START_GUIDE => door(125, 222, 743, 1, cache_at_least("tutorial", 10), &[]),
        TUT_DOOR_CONTROLS_GUIDE => door(143, 224, 737, 0, cache_at_least("tutorial", 15), &[]),
        TUT_DOOR_COMBAT_INSTRUCTOR => door(130, 220, 727, 1, cache_at_least("tutorial", 25), &[]),
        TUT_DOOR_COOKING_INSTRUCTOR => door(129, 212, 729, 1, cache_at_least("tutorial", 35), &[]),
        TUT_DOOR_FINANCIAL_ADVISOR => door(134, 206, 730, 1, cache_at_least("tutorial", 40), &[]),
        TUT_DOOR_FISHING_INSTRUCTOR => door(131, 201, 734, 0, cache_at_least("tutorial", 45), &[]),
        TUT_DOOR_MINING_INSTRUCTOR => door(132, 198, 746, 0, cache_at_least("tutorial", 55), &[]),
        TUT_DOOR_BANK_ASSISTANT => door(133, 204, 752, 1, cache_at_least("tutorial", 60), &[]),
        TUT_DOOR_QUEST_ADVISOR => door(136, 209, 754, 0, cache_at_least("tutorial", 65), &[]),
        TUT_DOOR_WILDERNESS_GUIDE => door(139, 217, 760, 1, cache_at_least("tutorial", 70), &[]),
        TUT_DOOR_MAGIC_INSTRUCTOR => door(140, 222, 760, 1, cache_at_least("tutorial", 80), &[]),
        TUT_DOOR_FATIGUE_EXPERT => door(213, 226, 760, 1, cache_at_least("tutorial", 90), &[]),
        TUT_DOOR_COMMUNITY_INSTRUCT => door(142, 230, 759, 0, cache_at_least("tutorial", 100), &[]),

        GATE_MEMBERS_RED_DRAGONS => every_scenery_door(93, members_world(), &[]).into(),
        GATE_MEMBERS_TAVERLEY => every_scenery_door(137, members_world(), &[]).into(),
        GATE_MEMBERS_CRAFT_VAULT => every_scenery_door(138, members_world(), &[]).into(),
        GATE_MEMBERS_KARAMJA => every_scenery_door(254, members_world(), &[]).into(),
        GATE_MEMBERS_EDGE_DUNG => every_scenery_door(305, members_world(), &[]).into(),
        GATE_MEMBERS_WILD_BLACK_DRG => every_scenery_door(319, members_world(), &[]).into(),
        GATE_MEMBERS_WILD_ICE_GIANT => every_scenery_door(346, members_world(), &[]).into(),
        GATE_MEMBERS_NE_WILDERNESS => every_scenery_door(347, members_world(), &[]).into(),
        GATE_MEMBERS_WILD_KBD => every_scenery_door(508, members_world(), &[]).into(),
        GATE_MEMBERS_DIGSITE => every_scenery_door(1089, members_world(), &[]).into(),

        /// From y <= 472 it opens where the woodcutting guild is on; from the other side the guild's own gate handler
        /// takes over.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L1227>.
        GATE_MCGRUBORS_WOOD => only_in(
            feature(Feature::WoodcuttingGuild),
            scenery_door_per_arm(356, 560, 472, 2, Prereq::always(), Prereq::never(), &[]),
        ),

        GATE_COMBAT_CAMP => every_scenery_door(563, quest_done(Quest::BIOHAZARD), &[high_to_low_cost(90)]).into(),
        GATE_KARAMJA_GLIDER => scenery_door(660, 387, 760, 2, Prereq::always(), &[]),

        GATE_GNOME_BALL => every_scenery_door_by_side(
            702,
            |_p, from| from.y > 456,
            Prereq::always(),
            not_carrying(item_id::GNOME_BALL),
            &[],
        ).into(),

        /// Worn leather or ice gloves open it; with them on, worn metal armour does not shock.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/WitchesHouse.java#L267>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/WitchesHouse.java#L490>.
        GATE_WITCHS_ELECTRIC => scenery_door(
            256,
            363,
            3325,
            2,
            any_of(&[wearing(item_id::LEATHER_GLOVES), wearing(item_id::ICE_GLOVES)]),
            &[],
        ),

        GATE_MOURNERS_HOUSE => every_scenery_door_by_side(
            504,
            |_p, from| from.x <= 630,
            Prereq::always(),
            carrying(item_id::BIOHAZARD_BRONZE_KEY),
            &[opened_with(item_id::BIOHAZARD_BRONZE_KEY)],
        ).into(),

        /// Below stage 11 the gate still lets the player out from y >= 3448, to (637,3447).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/PlagueCity.java#L947>.
        GATE_NEAR_ELENA =>
            scenery_door_per_arm(457, 637, 3447, 2, quest_stage(Quest::PLAGUE_CITY, 11), Prereq::always(), &[]),
        GATE_NEAR_ELENA_LITTLE_KEY => scenery_door_per_arm(
            457,
            637,
            3447,
            2,
            carrying(item_id::LITTLE_KEY),
            Prereq::never(),
            &[opened_with(item_id::LITTLE_KEY)],
        ),

        GATE_NEAR_GOLRIE => every_scenery_door_by_side(
            480,
            |_p, from| from.y <= 3529,
            quest_stage(Quest::WATERFALL_QUEST, 1),
            carrying(item_id::LARGE_KEY),
            &[opened_with(item_id::LARGE_KEY)],
        ).into(),
        /// Without the amulet the corridor floods and washes the player out to (654,485).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L456>.
        DOORS_WATERFALL_CLOSED => every_scenery_door(471, wearing(item_id::GLARIALS_AMULET), &[costs(100)]).into(),
    }
}

impl SpecialDoor {
    /// The player-cache key naming the Shield of Arrav gang a player joined: [`SpecialDoor::ARRAV_BLACK_ARM`] or
    /// [`SpecialDoor::ARRAV_PHOENIX`]. Absent until the quest passes stage 3, never removed.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ShieldOfArrav.java#L30-L33>.
    pub const ARRAV_GANG: &'static str = "arrav_gang";

    pub const ARRAV_BLACK_ARM: i32 = 0;

    pub const ARRAV_PHOENIX: i32 = 1;

    /// The Shield of Arrav stage of a player who completed it in the Phoenix Gang.
    pub const ARRAV_DONE_PHOENIX: i32 = -1;

    /// The Shield of Arrav stage of a player who completed it in the Black Arm Gang.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/varrock/King.java#L41-L43>.
    pub const ARRAV_DONE_BLACK_ARM: i32 = -2;

    /// The arm from the flank with the smaller coordinate to the one with the larger, at every placement of this
    /// door: toward the higher coordinate, which is into a room at one placement and out of it at another.
    pub fn low_to_high(self) -> Arm {
        Arm { key: SpecialDoor::arm_key(self.name(), true) }
    }

    /// The opposite arm to [`SpecialDoor::low_to_high`].
    pub fn high_to_low(self) -> Arm {
        Arm { key: SpecialDoor::arm_key(self.name(), false) }
    }

    /// The key one arm of door `id` is addressed by: `id#lowToHigh` or `id#highToLow`. Every placement of the door
    /// shares the key of each direction.
    pub fn arm_key(id: &str, low_to_high: bool) -> String {
        format!("{id}{}", if low_to_high { "#lowToHigh" } else { "#highToLow" })
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for d in SpecialDoor::VALUES {
        out.extend(d.expand(env));
    }
    out
}

fn picklock94(p: &Placed) -> Vec<Spec> {
    let listed = p.at() == Point::of(586, 581)
        || p.at() == Point::of(539, 599)
        || p.at() == Point::of(581, 580)
        || p.at() == Point::of(581, 761);
    if !listed {
        return vec![door(
            94,
            p.x,
            p.z,
            p.dir,
            skill(Skill::THIEVING, 1),
            &[note("a roll at requirement 1; retried only where batch_progression is on")],
        )];
    }
    door::by_side(
        true,
        p,
        |_q, from| {
            (from.x == 539 && from.y >= 599)
                || (from.x <= 585 && from.y == 581)
                || (from.x >= 581 && from.y == 580)
                || (from.x == 582 && from.y >= 761)
                || (from.x == 581 && from.y >= 762)
        },
        Prereq::always(),
        skill(Skill::THIEVING, 16),
        &[],
    )
}

/// Java's `landingBySide(p, gate, landing, options)`: `gate` from either flank.
fn landing_both_sides(p: &Placed, gate: Prereq, landing: impl Fn(Point) -> Point, options: &[RowOption]) -> Vec<Spec> {
    landing_by_side(p, |_q, _from| true, gate.clone(), gate, landing, options)
}

fn landing_by_side(
    p: &Placed,
    side: impl Fn(&Placed, Point) -> bool,
    if_side: Prereq,
    otherwise: Prereq,
    landing: impl Fn(Point) -> Point,
    options: &[RowOption],
) -> Vec<Spec> {
    let (Some(low), Some(high)) = (door::low_flank(true, p.x, p.z, p.dir), door::high_flank(true, p.x, p.z, p.dir))
    else {
        return vec![];
    };
    let up = landing(low);
    let down = landing(high);
    let mut all = options.to_vec();
    all.push(low_to_high_lands_at(up.x, up.y));
    all.push(high_to_low_lands_at(down.x, down.y));
    vec![door_per_arm(
        p.object_id,
        p.x,
        p.z,
        p.dir,
        if side(p, low) { if_side.clone() } else { otherwise.clone() },
        if side(p, high) { if_side } else { otherwise },
        &all,
    )]
}

/// The quests a door's gate names, by the server's quest id; -1 for a quest the server has no id for, whose gates
/// never pass.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/constants/Quests.java>.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quest {
    SHIELD_OF_ARRAV,
    ERNEST_THE_CHICKEN,
    DRAGON_SLAYER,
    DRUIDIC_RITUAL,
    WITCHES_HOUSE,
    FAMILY_CREST,
    LOST_CITY,
    HEROES_QUEST,
    MERLINS_CRYSTAL,
    SCORPION_CATCHER,
    TRIBAL_TOTEM,
    TEMPLE_OF_IKOV,
    PLAGUE_CITY,
    BIOHAZARD,
    GRAND_TREE,
    GERTRUDES_CAT,
    SEA_SLUG,
    MURDER_MYSTERY,
    TOURIST_TRAP,
    UNDERGROUND_PASS,
    LEGENDS_QUEST,
    WATCHTOWER,
    DWARF_CANNON,
    BLACK_KNIGHTS_FORTRESS,
    MELZARS_MAZE,
    CLOCK_TOWER,
    WATERFALL_QUEST,
    FIGHT_ARENA,
    FISHING_CONTEST,
    JUNGLE_POTION,
    COOKS_ASSISTANT,
    SHILO_VILLAGE,
    PRINCE_ALI_RESCUE,
    THE_HOLY_GRAIL,
    WITCHS_POTION,
    WANTED,
    ROVING_ELVES,
}

impl Quest {
    pub const VALUES: &'static [Quest] = &[
        Quest::SHIELD_OF_ARRAV,
        Quest::ERNEST_THE_CHICKEN,
        Quest::DRAGON_SLAYER,
        Quest::DRUIDIC_RITUAL,
        Quest::WITCHES_HOUSE,
        Quest::FAMILY_CREST,
        Quest::LOST_CITY,
        Quest::HEROES_QUEST,
        Quest::MERLINS_CRYSTAL,
        Quest::SCORPION_CATCHER,
        Quest::TRIBAL_TOTEM,
        Quest::TEMPLE_OF_IKOV,
        Quest::PLAGUE_CITY,
        Quest::BIOHAZARD,
        Quest::GRAND_TREE,
        Quest::GERTRUDES_CAT,
        Quest::SEA_SLUG,
        Quest::MURDER_MYSTERY,
        Quest::TOURIST_TRAP,
        Quest::UNDERGROUND_PASS,
        Quest::LEGENDS_QUEST,
        Quest::WATCHTOWER,
        Quest::DWARF_CANNON,
        Quest::BLACK_KNIGHTS_FORTRESS,
        Quest::MELZARS_MAZE,
        Quest::CLOCK_TOWER,
        Quest::WATERFALL_QUEST,
        Quest::FIGHT_ARENA,
        Quest::FISHING_CONTEST,
        Quest::JUNGLE_POTION,
        Quest::COOKS_ASSISTANT,
        Quest::SHILO_VILLAGE,
        Quest::PRINCE_ALI_RESCUE,
        Quest::THE_HOLY_GRAIL,
        Quest::WITCHS_POTION,
        Quest::WANTED,
        Quest::ROVING_ELVES,
    ];

    pub fn server_id(self) -> i32 {
        match self {
            Quest::SHIELD_OF_ARRAV => QuestId::SHIELD_OF_ARRAV.id(),
            Quest::ERNEST_THE_CHICKEN => QuestId::ERNEST_THE_CHICKEN.id(),
            Quest::DRAGON_SLAYER => QuestId::DRAGON_SLAYER.id(),
            Quest::DRUIDIC_RITUAL => QuestId::DRUIDIC_RITUAL.id(),
            Quest::WITCHES_HOUSE => QuestId::WITCHS_HOUSE.id(),
            Quest::FAMILY_CREST => QuestId::FAMILY_CREST.id(),
            Quest::LOST_CITY => QuestId::LOST_CITY.id(),
            Quest::HEROES_QUEST => QuestId::HEROS_QUEST.id(),
            Quest::MERLINS_CRYSTAL => QuestId::MERLINS_CRYSTAL.id(),
            Quest::SCORPION_CATCHER => QuestId::SCORPION_CATCHER.id(),
            Quest::TRIBAL_TOTEM => QuestId::TRIBAL_TOTEM.id(),
            Quest::TEMPLE_OF_IKOV => QuestId::TEMPLE_OF_IKOV.id(),
            Quest::PLAGUE_CITY => QuestId::PLAGUE_CITY.id(),
            Quest::BIOHAZARD => QuestId::BIOHAZARD.id(),
            Quest::GRAND_TREE => QuestId::GRAND_TREE.id(),
            Quest::GERTRUDES_CAT => QuestId::GERTRUDES_CAT.id(),
            Quest::SEA_SLUG => QuestId::SEA_SLUG.id(),
            Quest::MURDER_MYSTERY => QuestId::MURDER_MYSTERY.id(),
            Quest::TOURIST_TRAP => QuestId::TOURIST_TRAP.id(),
            Quest::UNDERGROUND_PASS => QuestId::UNDERGROUND_PASS.id(),
            Quest::LEGENDS_QUEST => QuestId::LEGENDS_QUEST.id(),
            Quest::WATCHTOWER => QuestId::WATCHTOWER.id(),
            Quest::DWARF_CANNON => QuestId::DWARF_CANNON.id(),
            Quest::BLACK_KNIGHTS_FORTRESS => QuestId::BLACK_KNIGHTS_FORTRESS.id(),
            Quest::MELZARS_MAZE => -1,
            Quest::CLOCK_TOWER => QuestId::CLOCK_TOWER.id(),
            Quest::WATERFALL_QUEST => QuestId::WATERFALL_QUEST.id(),
            Quest::FIGHT_ARENA => QuestId::FIGHT_ARENA.id(),
            Quest::FISHING_CONTEST => QuestId::FISHING_CONTEST.id(),
            Quest::JUNGLE_POTION => QuestId::JUNGLE_POTION.id(),
            Quest::COOKS_ASSISTANT => QuestId::COOKS_ASSISTANT.id(),
            Quest::SHILO_VILLAGE => QuestId::SHILO_VILLAGE.id(),
            Quest::PRINCE_ALI_RESCUE => QuestId::PRINCE_ALI_RESCUE.id(),
            Quest::THE_HOLY_GRAIL => QuestId::THE_HOLY_GRAIL.id(),
            Quest::WITCHS_POTION => QuestId::WITCHS_POTION.id(),
            Quest::WANTED => -1,
            Quest::ROVING_ELVES => -1,
        }
    }
}

// A members' gate asks only for a members' world, which Uranium and Coleslaw both are:
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L1451
fn members_world() -> Prereq {
    Prereq::always()
}

fn skill(s: Skill, level: i32) -> Prereq {
    Prereq::fact(Fact::skill_at_least(s, level))
}

fn carrying(item_id: i32) -> Prereq {
    Prereq::fact(Fact::carried_at_least(item_id, 1))
}

fn not_carrying(item_id: i32) -> Prereq {
    Prereq::fact(Fact::not_carrying(item_id))
}

fn carrying_count(item_id: i32, count: i32) -> Prereq {
    Prereq::fact(Fact::carried_at_least(item_id, count))
}

fn wearing(item_id: i32) -> Prereq {
    Prereq::fact(Fact::wearing(item_id))
}

fn all_of(ps: &[Prereq]) -> Prereq {
    Prereq::all(ps)
}

fn any_of(ps: &[Prereq]) -> Prereq {
    Prereq::any(ps)
}

fn cache_on(key: &str) -> Prereq {
    Prereq::fact(Fact::cache_bool(key, true))
}

fn cache_off(key: &str) -> Prereq {
    Prereq::fact(Fact::cache_bool(key, false))
}

fn cache_at_least(key: &str, min: i32) -> Prereq {
    Prereq::fact(Fact::cache_int_at_least(key, min))
}

fn cache_is(key: &str, value: i32) -> Prereq {
    Prereq::fact(Fact::cache_int_equals(key, value))
}

fn quest_stage(q: Quest, min_stage: i32) -> Prereq {
    if q.server_id() < 0 { Prereq::never() } else { Prereq::fact(Fact::quest_at_least(q.server_id(), min_stage)) }
}

fn quest_at(q: Quest, stage: i32) -> Prereq {
    if q.server_id() < 0 { Prereq::never() } else { Prereq::fact(Fact::quest_equals(q.server_id(), stage)) }
}

fn quest_done(q: Quest) -> Prereq {
    if q.server_id() < 0 { Prereq::never() } else { Prereq::fact(Fact::quest_complete(q.server_id())) }
}

fn quest_pts(min: i32) -> Prereq {
    Prereq::fact(Fact::quest_points_at_least(min))
}
