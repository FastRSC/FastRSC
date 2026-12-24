use crate::config::ServerConfig;
use crate::shape::record;

record! {
    /// The settings a world image depends on: the ones `EntityHandler.load`, `WorldLoader` and `WorldPopulator` read.
    /// Worlds whose configs agree on all of them can share one image.
    #[derive(Copy, Eq)]
    pub struct ImageKey {
        pub based_config_data: i32,
        pub based_map_data: i32,
        pub member_world: bool,
        pub want_custom_landscape: bool,
        pub location_data: i32,
        pub lacks_prayers: bool,
        pub old_skill_defs: bool,
        pub right_click_trade: bool,
        pub want_equipment_tab: bool,
        pub want_custom_sprites: bool,
        pub want_runecraft: bool,
        pub want_harvesting: bool,
        pub want_custom_quests: bool,
        pub want_woodcutting_guild: bool,
        pub want_openpk_points: bool,
        pub want_pk_bots: bool,
        pub spawn_auction_npcs: bool,
        pub spawn_iron_man_npcs: bool,
        pub want_fixed_broken_mechanics: bool,
        pub want_decorated_mod_room: bool,
        pub death_island: bool,
        pub mice_to_meet_you_event: bool,
        pub want_mice_to_meet_you_no_rats: bool,
        pub esters_bunnies_event: bool,
        pub a_lumbridge_carol: bool,
        pub army_of_obscurity: bool,
        pub restrict_item_id: i32,
    }
}

impl ImageKey {
    pub fn of(c: &ServerConfig) -> ImageKey {
        ImageKey {
            based_config_data: c.game.based_config_data,
            based_map_data: c.game.based_map_data,
            member_world: c.game.member_world,
            want_custom_landscape: c.custom.want_custom_landscape,
            location_data: c.game.location_data,
            lacks_prayers: c.retro.lacks_prayers,
            old_skill_defs: c.retro.old_skill_defs,
            right_click_trade: c.bank.right_click_trade,
            want_equipment_tab: c.custom.want_equipment_tab,
            want_custom_sprites: c.custom.want_custom_sprites,
            want_runecraft: c.custom.want_runecraft,
            want_harvesting: c.custom.want_harvesting,
            want_custom_quests: c.custom.want_custom_quests,
            want_woodcutting_guild: c.custom.want_woodcutting_guild,
            want_openpk_points: c.custom.want_openpk_points,
            want_pk_bots: c.custom.want_pk_bots,
            spawn_auction_npcs: c.custom.spawn_auction_npcs,
            spawn_iron_man_npcs: c.custom.spawn_iron_man_npcs,
            want_fixed_broken_mechanics: c.game.want_fixed_broken_mechanics,
            want_decorated_mod_room: c.game.want_decorated_mod_room,
            death_island: c.events.death_island,
            mice_to_meet_you_event: c.events.mice_to_meet_you_event,
            want_mice_to_meet_you_no_rats: c.events.want_mice_to_meet_you_no_rats,
            esters_bunnies_event: c.events.esters_bunnies_event,
            a_lumbridge_carol: c.events.a_lumbridge_carol,
            army_of_obscurity: c.events.army_of_obscurity,
            restrict_item_id: c.game.restrict_item_id,
        }
    }
}
