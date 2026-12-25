//! `openrsc.nav.transports.NpcRoutes`.

use std::sync::Arc;

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::{item_id, npc_id};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::Feature;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::npc_talk::{
    NpcTalk, at, command, command_ferry, ferry, gated_ferry, npcs, searched_ferry, show_item, spend_item, talk,
};
use crate::transports::spec::rows::{not_quest_at_least, only_in, quest_at, quest_at_least, quest_complete};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec::Spec;
use crate::transports::spec::world_gate::{feature, rule};

registry_enum! {
    /// Conversations and NPC commands that move the player: gliders, charter ships, carts, ferrymen, guides and
    /// guards.
    pub enum NpcRoutes: Registry::NpcRoutes {
        /// At stages 8 and 9 the Grand Tree's pilot offers only Karamja, and crashes in its south at (425,764).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GnomeGlider.java#L139>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GnomeGlider.java#L160>.
        GLIDER_ESCAPE_KARAMJA_STAGE_8 =>
            glider(npc_id::GNOME_PILOT_GRANDTREE, 414, 2995, 425, 764, grand_tree_stage(8), 760, "karamja"),
        GLIDER_ESCAPE_KARAMJA_STAGE_9 =>
            glider(npc_id::GNOME_PILOT_GRANDTREE, 414, 2995, 425, 764, grand_tree_stage(9), 760, "karamja"),
        GLIDER_TO_KARAMJA => glider(npc_id::GNOME_PILOT_GRANDTREE, 414, 2995, 389, 753, grand_tree(), 410, "karamja"),
        /// Varrock's glider crashed on landing, so no glider flies back from there.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GnomeGlider.java#L34>.
        GLIDER_TO_VARROCK => glider(npc_id::GNOME_PILOT_GRANDTREE, 414, 2995, 58, 504, grand_tree(), 410, "varrock"),
        GLIDER_TO_AL_KHARID =>
            glider(npc_id::GNOME_PILOT_GRANDTREE, 414, 2995, 88, 664, grand_tree(), 410, "al kharid"),
        GLIDER_TO_WHITE_WOLF_MOUNTAIN =>
            glider(npc_id::GNOME_PILOT_GRANDTREE, 414, 2995, 400, 461, grand_tree(), 410, "white wolf"),
        GLIDER_KARAMJA_TO_GRAND_TREE =>
            glider(npc_id::GNOME_PILOT_KARAMJA, 389, 753, 414, 2995, grand_tree(), 310, "ok then"),
        GLIDER_AL_KHARID_TO_GRAND_TREE =>
            glider(npc_id::GNOME_PILOT_ALKHARID, 88, 662, 414, 2995, grand_tree(), 320, "ok then"),
        GLIDER_WHITE_WOLF_MOUNTAIN_TO_GRAND_TREE =>
            glider(npc_id::GNOME_PILOT_WHITEMOUNTAIN, 401, 461, 414, 2995, grand_tree(), 320, "ok then"),

        /// Any of the three sailors serves it, so each one's spot is an entry: Lorris's and Tobias's spawn tiles, and
        /// for Thresnor (268,647), the tile beside his spawn that his roam keeps on either server.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/npcs/portsarim/PortSarimSailor.java#L63-L65>.
        SHIP_PORT_SARIM_TO_KARAMJA => spec(ferry(
            npcs(&[npc_id::CAPTAIN_TOBIAS, npc_id::SEAMAN_LORRIS, npc_id::SEAMAN_THRESNOR]),
            vec![Point::of(268, 648), Point::of(270, 654), Point::of(268, 647)],
            324,
            713,
            item_id::COINS,
            FARE,
            240,
            &[&["yes please"]],
        )
        .priced(SHIP_PRICE)),
        /// Customs confiscate any Karamja rum, and then do not let the player board. Either of the two officers on the
        /// jetty serves it, so each one's spawn tile is an entry.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/karamja/BoatFromKaramja.java#L43>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/npcs/karamja/BoatFromKaramja.java#L90-L92>.
        SHIP_KARAMJA_TO_PORT_SARIM => spec(searched_ferry(
            npcs(&[npc_id::CUSTOMS_OFFICER]),
            vec![Point::of(325, 713), Point::of(331, 713)],
            269,
            648,
            item_id::COINS,
            FARE,
            item_id::KARAMJA_RUM,
            310,
            &[&["can i board"], &["search away"], &["ok"]],
        )
        .priced(SHIP_PRICE)),

        /// Either of the two officials on the pier serves it, so each one's spawn tile is an entry.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/npcs/brimhaven/BoatFromBrimhaven.java#L89-L91>.
        SHIP_BRIMHAVEN_TO_ARDOUGNE => spec(searched_ferry(
            npcs(&[npc_id::CUSTOMS_OFFICIAL]),
            vec![Point::of(467, 649), Point::of(467, 651)],
            538,
            617,
            item_id::COINS,
            FARE,
            item_id::KARAMJA_RUM,
            310,
            &[&["can i board"], &["search away"], &["ok"]],
        )
        .priced(SHIP_PRICE)),
        SHIP_PORT_KHAZARD_TO_BRIMHAVEN => spec(ferry(
            npcs(&[npc_id::DOCKY]),
            at(540, 703),
            467,
            647,
            item_id::COINS,
            FARE,
            450,
            &[&["where are you travelling"], &["ok"]],
        )
        .priced(SHIP_PRICE)),
        SHIP_ARDOUGNE_TO_BRIMHAVEN => spec(ferry(
            npcs(&[npc_id::CAPTAIN_BARNABY]),
            at(538, 616),
            467,
            651,
            item_id::COINS,
            FARE,
            230,
            &[&["yes please"]],
        )
        .priced(SHIP_PRICE)),

        /// The boatman lands the player on the world's respawn location, (120,648) on both worlds.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/tutorial/boatman.java#L26>.
        BOAT_TUTORIAL_ISLAND_TO_LUMBRIDGE => spec(talk(
            npcs(&[npc_id::BOATMAN]),
            vec![Point::of(226, 753), Point::of(227, 754), Point::of(230, 757)],
            120,
            648,
            Prereq::always(),
            270,
            &[&["ready to go"]],
        )),

        /// Femi smuggles the player in for 1,000 coins, which he keeps, or free for the favour of the barrel
        /// (`helped_femi`). The favour is not observed, so the fare is always planned; the answer picks the paying
        /// option, which a player holding the favour is never offered.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GrandTree.java#L923>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GrandTree.java#L963>.
        FEMIS_SMUGGLE_CART_INTO_THE_GNOME_STRONGHOLD_STAGE_10 => spec(gated_ferry(
            npcs(&[npc_id::FEMI]),
            vec![Point::of(708, 534), Point::of(703, 532)],
            708,
            510,
            item_id::COINS,
            1000,
            quest_at(QuestId::GRAND_TREE, 10),
            700,
            &[&["here you go"]],
        )),

        /// The monk searches the player and refuses passage to anyone carrying a weapon or armour. Either of the two
        /// monks on the dock serves it, so each one's spawn tile is an entry.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/portsarim/MonkOfEntrana.java#L410>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/npcs/portsarim/MonkOfEntrana.java#L394-L396>.
        PORT_SARIM_ENTRANA_SHIP_MONK => spec(talk(
            npcs(&[npc_id::MONK_OF_ENTRANA_PORTSARIM]),
            vec![Point::of(262, 659), Point::of(266, 659)],
            418,
            570,
            Prereq::fact(Fact::not_carrying_combat_gear()),
            260,
            &[&["ready"]],
        )),

        TEMPLE_OF_IKOV_LAVA_CROSSING_WINELDA =>
            spec(ferry(npcs(&[npc_id::WINELDA]), at(552, 3292), 557, 3290, item_id::LIMPWURT_ROOT, 20, 150, &[])),

        // Where Holgart rows to depends on the stage and on where the player stands (ashore, Kent's
        // island included, or on the platform), never on which of his three spawns is asked. The row out
        // to the platform puts out a lit torch.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/SeaSlug.java#L345
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/Point.java#L329
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/SeaSlug.java#L611
        WITCHAVEN_FISHING_PLATFORM_HOLGART => spec(talk(
            npcs(&[npc_id::HOLGART_LAND]),
            at(516, 612),
            495,
            618,
            quest_at_least(QuestId::SEA_SLUG, 3),
            290,
            &[&["will you take me there", "lets do it"]],
        )),
        /// At stage 6 he rows back without a menu.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/SeaSlug.java#L542>.
        FISHING_PLATFORM_WITCHAVEN_HOLGART => spec(talk(
            npcs(&[npc_id::HOLGART_PLATFORM]),
            at(493, 615),
            515,
            613,
            Prereq::any(&[
                quest_at(QuestId::SEA_SLUG, 3),
                quest_at(QuestId::SEA_SLUG, 5),
                quest_at(QuestId::SEA_SLUG, 6),
                quest_complete(QuestId::SEA_SLUG),
            ]),
            230,
            &[&["go back"]],
        )),
        /// At stage 4 the platform's only way off is this row to the island.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/SeaSlug.java#L460>.
        FISHING_PLATFORM_KENTS_ISLAND_HOLGART => spec(talk(
            npcs(&[npc_id::HOLGART_PLATFORM]),
            at(493, 615),
            512,
            639,
            quest_at(QuestId::SEA_SLUG, 4),
            260,
            &[],
        )),
        KENTS_ISLAND_FISHING_PLATFORM_HOLGART => spec(talk(
            npcs(&[npc_id::HOLGART_ISLAND]),
            at(512, 638),
            495,
            618,
            quest_at_least(QuestId::SEA_SLUG, 4),
            270,
            &[&["will you take me there", "lets do it"]],
        )),

        /// Omart's ladder crosses at stages 3 to 5, the first crossing moving the quest to stage 4; from stage 6 on he
        /// will not use it again.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/BioHazard.java#L267>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/BioHazard.java#L288>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/BioHazard.java#L310>.
        OMART_ROPE_LADDER_EAST_WEST_ARDOUGNE => spec(talk(
            npcs(&[npc_id::OMART]),
            at(624, 616),
            624,
            606,
            Prereq::any(&[
                quest_at(QuestId::BIOHAZARD, 3),
                quest_at(QuestId::BIOHAZARD, 4),
                quest_at(QuestId::BIOHAZARD, 5),
            ]),
            230,
            &[&["lets do it"]],
        )),

        KILRON_ROPE_LADDER_WEST_EAST_ARDOUGNE => spec(talk(
            npcs(&[npc_id::KILRON]),
            at(629, 613),
            622,
            611,
            quest_at_least(QuestId::BIOHAZARD, 4),
            340,
            &[&["yes i do"]],
        )),

        ELKOY_MAZE_GUIDE_BATTLEFIELD_SIDE_GNOME_VILLAGE => spec(talk(
            npcs(&[npc_id::ELKOY]),
            at(622, 675),
            644,
            697,
            quest_at_least(QuestId::TREE_GNOME_VILLAGE, 6),
            390,
            &[&["yes please"]],
        )),

        /// The block lands on the delivered crate inside Handelmort's mansion at stage 2 or once the quest is done,
        /// and before that beside the crate still at the RPDT depot.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TribalTotem.java#L310>.
        CROMPERTY_TELEPORT_BLOCK_HANDELMORT_MANSION => spec(talk(
            npcs(&[npc_id::WIZARD_CROMPERTY]),
            at(545, 576),
            560,
            588,
            quest_at_least(QuestId::TRIBAL_TOTEM, 2),
            530,
            &[&["what have you invented"], &["teleported please"], &["teleport me"]],
        )),

        CROMPERTY_TELEPORT_BLOCK_RPDT_DEPOT => spec(talk(
            npcs(&[npc_id::WIZARD_CROMPERTY]),
            at(545, 576),
            558,
            617,
            not_quest_at_least(QuestId::TRIBAL_TOTEM, 2),
            540,
            &[&["what have you invented"], &["teleported please"], &["teleport me"]],
        )),

        /// The answers get the player jailed, then refuse the fine twice, which sends them free to the Port Sarim
        /// jail.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/alkharid/ShantayPassNpcs.java#L422>.
        SHANTAY_PORT_SARIM_PRISON => spec(talk(
            npcs(&[npc_id::SHANTAY]),
            at(63, 731),
            281,
            665,
            Prereq::always(),
            910,
            &[&["what is this place"], &["definitely an outlaw"], &["not having my money"], &["do your worst"]],
        )),

        TENT_GUARD_SHOW_TECHNICAL_PLANS => spec(show_item(
            npcs(&[npc_id::BEDABIN_NOMAD_GUARD]),
            at(170, 794),
            171,
            792,
            item_id::TECHNICAL_PLANS,
            Prereq::any(&[quest_at(QuestId::TOURIST_TRAP, 6), quest_at(QuestId::TOURIST_TRAP, 7)]),
            40,
        )),

        /// Aubury stores `essence_entrance` 0, so the mine's exit portal brings the player back to him
        /// (`Portals::PORTAL_RAW_ESSENCE_MINE_VARROCK`).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/quests/members/RuneMysteries.java#L353>.
        AUBURY_TELEPORT_RUNE_STONE_MINE => only_in(
            feature(Feature::Runecraft),
            spec(command(
                npcs(&[npc_id::AUBURY]),
                at(102, 523),
                695,
                22,
                quest_complete(QuestId::RUNE_MYSTERIES),
                40,
                1,
            )),
        ),
        /// Sedridor stores `essence_entrance` 1, so the mine's exit portal lands in his basement
        /// (`Portals::PORTAL_RAW_ESSENCE_MINE_WIZARDS_TOWER`).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/quests/members/RuneMysteries.java#L88>.
        SEDRIDOR_TELEPORT_RUNE_STONE_MINE => only_in(
            feature(Feature::Runecraft),
            spec(command(
                npcs(&[npc_id::SEDRIDOR]),
                at(222, 3516),
                695,
                22,
                quest_complete(QuestId::RUNE_MYSTERIES),
                90,
                1,
            )),
        ),

        /// Refused below 100 total level.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/varrock/Auctioneers.java#L88>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/varrock/Auctioneers.java#L132>.
        AUCTION_CLERK_TELEPORT_VARROCK => only_in(
            feature(Feature::AuctionNpcs),
            spec(command_ferry(
                npcs(&[npc_id::AUCTION_CLERK]),
                vec![
                    Point::of(217, 450),
                    Point::of(501, 451),
                    Point::of(101, 512),
                    Point::of(151, 501),
                    Point::of(441, 494),
                    Point::of(283, 568),
                    Point::of(331, 553),
                    Point::of(582, 574),
                    Point::of(553, 610),
                    Point::of(219, 636),
                    Point::of(90, 694),
                    Point::of(369, 715),
                    Point::of(588, 756),
                    Point::of(402, 853),
                    Point::of(713, 1450),
                    Point::of(445, 3370),
                    Point::of(175, 3527),
                ],
                133,
                508,
                item_id::COINS,
                1000,
                Prereq::fact(Fact::total_level_at_least(100)),
                AUCTION_TELEPORT_COST,
                2,
                &[&["yes please"]],
            )),
        ),

        /// Once the quest is done the guard is occupied, unless the world keeps locked post-quest regions open.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerMechanism.java#L308>.
        WATCHTOWER_ENCLAVE_NIGHTSHADE_AFTER_QUEST => only_in(
            rule(|rules| rules.post_quest_regions_open),
            spec(spend_item(
                npcs(&[npc_id::OGRE_GUARD_CAVE_ENTRANCE]),
                at(662, 788),
                647,
                3644,
                item_id::NIGHTSHADE,
                quest_complete(QuestId::WATCHTOWER),
                150,
            )),
        ),

        /// Death in his Varrock house, there only while the event runs, takes the player to his farm once Mice to
        /// Meet You has reached it.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/minigames/micetomeetyou/Death.java#L330>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/database/WorldPopulator.java#L284>.
        DEATH_VARROCK_TO_DEATH_ISLAND => only_in(
            feature(Feature::CustomQuestsLocs),
            spec(talk(
                npcs(&[npc_id::DEATH]),
                at(115, 533),
                975,
                169,
                Prereq::all(&[
                    NpcRoutes::deaths_farm_reached(),
                    Prereq::fact(Fact::cache_bool(NpcRoutes::MICE_EVENT_OFF, false)),
                ]),
                200,
                &[&["take me to your farm"]],
            )),
        ),

        /// Past Iban, at stage 8, the recovered Koftik leads the player out to the cave entrance without a menu: the
        /// pit's only way back to the surface.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassKoftik.java#L299-L316>.
        UNDERGROUND_PASS_PIT_CAVE_ENTRANCE_KOFTIK => spec(talk(
            npcs(&[npc_id::KOFTIK_RECOVERED]),
            at(676, 3493),
            714,
            581,
            quest_at(QuestId::UNDERGROUND_PASS, 8),
            380,
            &[],
        )),
    }
}

impl NpcRoutes {
    /// The server's cache key for Mice to Meet You's stage: 13 once Death has bought his farm, -1 once the miniquest
    /// is done, unset before it starts.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/minigames/micetomeetyou/MiceQuestStates.java#L18>.
    pub const MICE_TO_MEET_YOU: &'static str = "mice_to_meet_you";

    /// An account cache boolean the server does not hold: on while the Mice to Meet You event is off, as seen from
    /// Death's Varrock house standing empty. An account that does not track it passes both the on and the off gate.
    pub const MICE_EVENT_OFF: &'static str = "mice.off";

    /// Mice to Meet You at the stage that unlocks Death Island, or done.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/minigames/micetomeetyou/Death.java#L512>.
    pub(crate) fn deaths_farm_reached() -> Prereq {
        Prereq::any(&[
            Prereq::fact(Fact::cache_int_equals(NpcRoutes::MICE_TO_MEET_YOU, 13)),
            Prereq::fact(Fact::cache_int_equals(NpcRoutes::MICE_TO_MEET_YOU, -1)),
        ])
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for r in NpcRoutes::VALUES {
        out.extend(r.expand(env));
    }
    out
}

/// The command's duration; the 1,000 coins gate the teleport rather than price it.
const AUCTION_TELEPORT_COST: i32 = 60;

/// Every charter ship's fare, in coins.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/portsarim/PortSarimSailor.java#L46>.
const FARE: i32 = 30;

/// The weight a charter crossing adds beyond its duration: routes keep to land unless a ship saves this much walking.
const SHIP_PRICE: i32 = 700;

/// The weight a glider leg adds beyond its duration: a pilot talks to one player at a time and every route runs
/// through the Grand Tree's pilot, so in a busy world a flight is mostly a wait.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/NpcTalkTo.java#L49>.
const GLIDER_PRICE: i32 = 1600;

#[allow(clippy::too_many_arguments)]
fn glider(pilot: i32, x: i32, z: i32, dest_x: i32, dest_z: i32, gate: Prereq, cost: i32, answer: &str) -> Spec {
    spec(talk(npcs(&[pilot]), at(x, z), dest_x, dest_z, gate, cost, &[&[answer]]).priced(GLIDER_PRICE))
}

/// A crossing, as the spec its constant declares.
fn spec(talk: NpcTalk) -> Spec {
    Arc::new(talk)
}

fn grand_tree() -> Prereq {
    Prereq::fact(Fact::quest_complete(QuestId::GRAND_TREE.id()))
}

fn grand_tree_stage(stage: i32) -> Prereq {
    Prereq::fact(Fact::quest_equals(QuestId::GRAND_TREE.id(), stage))
}
