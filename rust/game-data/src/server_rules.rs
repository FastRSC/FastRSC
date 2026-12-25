//! `ServerRules`: the rules a world's conf sets that the bot and the map read, at the server's defaults where the conf
//! is silent.

use crate::defs::NpcDef;
use crate::server_properties::ServerProperties;
use std::sync::OnceLock;

pub const MEMBERS_BANK_CAPACITY: i32 = 192;
pub const F2P_BANK_CAPACITY: i32 = 48;
pub const CUSTOM_BANK_CAPACITY: i32 = 1592;
pub const UNRESTRICTED: i32 = -1;

/// The keys uranium.conf sets to other than the server's defaults.
const URANIUM_OVERRIDES: [&str; 4] = [
    "strict_check_all: false",
    "strict_pdart_check: false",
    "strict_pknife_check: false",
    "strict_pspear_check: false",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NpcBlocking {
    None,
    AggressiveToLevel,
    Aggressive,
    Attackable,
    All,
}

impl NpcBlocking {
    /// The Java constant's name (`NpcBlocking.name()`).
    pub fn java_name(self) -> &'static str {
        match self {
            NpcBlocking::None => "NONE",
            NpcBlocking::AggressiveToLevel => "AGGRESSIVE_TO_LEVEL",
            NpcBlocking::Aggressive => "AGGRESSIVE",
            NpcBlocking::Attackable => "ATTACKABLE",
            NpcBlocking::All => "ALL",
        }
    }

    pub fn of_mode(mode: i32) -> NpcBlocking {
        match mode {
            1 => NpcBlocking::AggressiveToLevel,
            2 => NpcBlocking::Aggressive,
            3 => NpcBlocking::Attackable,
            4 => NpcBlocking::All,
            _ => NpcBlocking::None,
        }
    }

    pub fn blocks(self, def: Option<&NpcDef>, combat_level: i32) -> bool {
        match self {
            NpcBlocking::None => false,
            NpcBlocking::AggressiveToLevel => def.is_some_and(|d| {
                d.aggressive && d.attackable && (combat_level <= 0 || combat_level < d.combat_level * 2 + 1)
            }),
            NpcBlocking::Aggressive => def.is_some_and(|d| d.aggressive && d.attackable),
            NpcBlocking::Attackable => def.is_some_and(|d| d.attackable),
            NpcBlocking::All => true,
        }
    }

    pub fn may_block(self, def: Option<&NpcDef>) -> bool {
        self.blocks(def, 0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ServerRules {
    pub npc_blocking: NpcBlocking,
    pub max_pvp_melee_distance: i32,
    pub fatigue: bool,
    pub sleeping: bool,
    pub equipment_tab: bool,
    pub batching: bool,
    pub bank_capacity: i32,
    pub custom_banks: bool,
    pub quick_bank: bool,
    pub bank_pins: bool,
    pub bank_notes: bool,
    pub bank_presets: bool,
    pub cert_deposit: bool,
    pub certer_bank_exchange: bool,
    pub drop_x: bool,
    pub quick_trade: bool,
    pub decanting: bool,
    pub post_quest_regions_open: bool,
    pub post_quest_items_reclaimable: bool,
    pub wormbrain_barter: bool,
    pub game_tick_ms: i32,
    pub npc_respawn_multiplier: f64,
    pub max_item_id: i32,
    pub max_scenery_id: i32,
    pub combat_exp_rate: f64,
    pub skilling_exp_rate: f64,
    pub fishing_spots_deplete: bool,
    pub extended_mining_rocks: bool,
    pub npcs_dont_retreat: bool,
    pub left_click_webs: bool,
    pub no_level_requirement_wield: bool,
    pub equip_quest_items_without_quests: bool,
    pub strict_check_all: bool,
    pub strict_poisoned_dart_check: bool,
    pub strict_poisoned_knife_check: bool,
    pub strict_poisoned_spear_check: bool,
    pub form_fitting_chainmail: bool,
    pub combat_odyssey: bool,
    pub kbd_rare_drop_table: bool,
    pub aggro_range: i32,
    pub stops_gathering_fatigued: bool,
    pub looted_chests_stuck: bool,
}

impl ServerRules {
    pub fn server_defaults() -> &'static ServerRules {
        static DEFAULTS: OnceLock<ServerRules> = OnceLock::new();
        DEFAULTS.get_or_init(|| ServerRules::from(&ServerProperties::parse(Vec::<&str>::new())))
    }

    pub fn uranium() -> &'static ServerRules {
        static URANIUM: OnceLock<ServerRules> = OnceLock::new();
        URANIUM.get_or_init(|| ServerRules::from(&ServerProperties::parse(URANIUM_OVERRIDES)))
    }

    pub fn from(conf: &ServerProperties) -> ServerRules {
        let member_world = conf.bool("member_world", true);
        let custom_banks = conf.bool("want_custom_banks", false);
        ServerRules {
            npc_blocking: NpcBlocking::of_mode(conf.integer("npc_blocking", 2)),
            max_pvp_melee_distance: conf.integer("max_pvp_melee_attack_distance", 2),
            fatigue: conf.bool("want_fatigue", true),
            sleeping: conf.bool("features_sleep", true),
            equipment_tab: conf.bool("want_equipment_tab", false),
            batching: conf.bool("batch_progression", false),
            bank_capacity: if member_world {
                if custom_banks { CUSTOM_BANK_CAPACITY } else { MEMBERS_BANK_CAPACITY }
            } else {
                F2P_BANK_CAPACITY
            },
            custom_banks,
            quick_bank: conf.bool("right_click_bank", false),
            bank_pins: conf.bool("want_bank_pins", false),
            bank_notes: conf.bool("want_bank_notes", false),
            bank_presets: conf.bool("want_bank_presets", false),
            cert_deposit: conf.bool("want_cert_deposit", false),
            certer_bank_exchange: conf.bool("want_certer_bank_exchange", false),
            drop_x: conf.bool("want_drop_x", false),
            quick_trade: conf.bool("right_click_trade", false),
            decanting: conf.bool("want_decanting", false),
            post_quest_regions_open: conf.bool("locked_post_quest_regions_accessible", false),
            post_quest_items_reclaimable: conf.bool("can_retrieve_post_quest_items", false),
            wormbrain_barter: conf.bool("want_barter_wormbrains", false),
            game_tick_ms: conf.integer("game_tick", 640),
            npc_respawn_multiplier: conf.decimal("npc_respawn_multiplier", 1.0),
            max_item_id: ceiling(conf.integer("restrict_item_id", 1289)),
            max_scenery_id: ceiling(conf.integer("restrict_scenery_id", 1188)),
            combat_exp_rate: conf.decimal("combat_exp_rate", 1.0),
            skilling_exp_rate: conf.decimal("skilling_exp_rate", 1.0),
            fishing_spots_deplete: conf.bool("fishing_spots_depletable", false),
            extended_mining_rocks: conf.bool("mining_rocks_extended", false),
            npcs_dont_retreat: conf.bool("npc_dont_retreat", false),
            left_click_webs: conf.bool("want_leftclick_webs", false),
            no_level_requirement_wield: conf.bool("no_level_requirement_wield", false),
            equip_quest_items_without_quests: conf.bool("equip_quest_items_without_quests", false),
            strict_check_all: conf.bool("strict_check_all", true),
            strict_poisoned_dart_check: conf.bool("strict_pdart_check", true),
            strict_poisoned_knife_check: conf.bool("strict_pknife_check", true),
            strict_poisoned_spear_check: conf.bool("strict_pspear_check", true),
            form_fitting_chainmail: conf.bool("custom_sprites", false) && conf.bool("form_fitting_chainmail", false),
            combat_odyssey: conf.bool("want_combat_odyssey", false),
            kbd_rare_drop_table: conf.bool("custom_sprites", false)
                && !conf.bool("want_openpk_points", false)
                && conf.bool("want_custom_quests", false),
            aggro_range: conf.integer("aggro_range", 1),
            stops_gathering_fatigued: conf.integer("stop_skilling_fatigued", 1) >= 1,
            looted_chests_stuck: conf.bool("looted_chests_stuck", false),
        }
    }
}

/// The server applies a ceiling only when it is >= 0 (World.java:950 at df86308af).
fn ceiling(value: i32) -> i32 {
    if value < 0 { UNRESTRICTED } else { value }
}
