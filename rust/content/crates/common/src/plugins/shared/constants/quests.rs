// Translated from fastrsc/content/plugins/shared/constants/Quests.java by tools/content-tools (RustPort); not edited by hand.

#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Quests {
    me: Weak<Quests>,
}
impl Quests {
    pub const NONE: &'static str = "NONE";
    pub const BLACK_KNIGHTS_FORTRESS: &'static str = "BLACK_KNIGHTS_FORTRESS";
    pub const COOKS_ASSISTANT: &'static str = "COOKS_ASSISTANT";
    pub const DEMON_SLAYER: &'static str = "DEMON_SLAYER";
    pub const DORICS_QUEST: &'static str = "DORICS_QUEST";
    pub const THE_RESTLESS_GHOST: &'static str = "THE_RESTLESS_GHOST";
    pub const GOBLIN_DIPLOMACY: &'static str = "GOBLIN_DIPLOMACY";
    pub const ERNEST_THE_CHICKEN: &'static str = "ERNEST_THE_CHICKEN";
    pub const IMP_CATCHER: &'static str = "IMP_CATCHER";
    pub const PIRATES_TREASURE: &'static str = "PIRATES_TREASURE";
    pub const PRINCE_ALI_RESCUE: &'static str = "PRINCE_ALI_RESCUE";
    pub const ROMEO_N_JULIET: &'static str = "ROMEO_N_JULIET";
    pub const SHEEP_SHEARER: &'static str = "SHEEP_SHEARER";
    pub const SHIELD_OF_ARRAV: &'static str = "SHIELD_OF_ARRAV";
    pub const THE_KNIGHTS_SWORD: &'static str = "THE_KNIGHTS_SWORD";
    pub const VAMPIRE_SLAYER: &'static str = "VAMPIRE_SLAYER";
    pub const WITCHS_POTION: &'static str = "WITCHS_POTION";
    pub const DRAGON_SLAYER: &'static str = "DRAGON_SLAYER";
    pub const WITCHS_HOUSE: &'static str = "WITCHS_HOUSE";
    pub const LOST_CITY: &'static str = "LOST_CITY";
    pub const HEROS_QUEST: &'static str = "HEROS_QUEST";
    pub const DRUIDIC_RITUAL: &'static str = "DRUIDIC_RITUAL";
    pub const MERLINS_CRYSTAL: &'static str = "MERLINS_CRYSTAL";
    pub const SCORPION_CATCHER: &'static str = "SCORPION_CATCHER";
    pub const FAMILY_CREST: &'static str = "FAMILY_CREST";
    pub const TRIBAL_TOTEM: &'static str = "TRIBAL_TOTEM";
    pub const FISHING_CONTEST: &'static str = "FISHING_CONTEST";
    pub const MONKS_FRIEND: &'static str = "MONKS_FRIEND";
    pub const TEMPLE_OF_IKOV: &'static str = "TEMPLE_OF_IKOV";
    pub const CLOCK_TOWER: &'static str = "CLOCK_TOWER";
    pub const THE_HOLY_GRAIL: &'static str = "THE_HOLY_GRAIL";
    pub const FIGHT_ARENA: &'static str = "FIGHT_ARENA";
    pub const TREE_GNOME_VILLAGE: &'static str = "TREE_GNOME_VILLAGE";
    pub const THE_HAZEEL_CULT: &'static str = "THE_HAZEEL_CULT";
    pub const SHEEP_HERDER: &'static str = "SHEEP_HERDER";
    pub const PLAGUE_CITY: &'static str = "PLAGUE_CITY";
    pub const SEA_SLUG: &'static str = "SEA_SLUG";
    pub const WATERFALL_QUEST: &'static str = "WATERFALL_QUEST";
    pub const BIOHAZARD: &'static str = "BIOHAZARD";
    pub const JUNGLE_POTION: &'static str = "JUNGLE_POTION";
    pub const GRAND_TREE: &'static str = "GRAND_TREE";
    pub const SHILO_VILLAGE: &'static str = "SHILO_VILLAGE";
    pub const UNDERGROUND_PASS: &'static str = "UNDERGROUND_PASS";
    pub const OBSERVATORY_QUEST: &'static str = "OBSERVATORY_QUEST";
    pub const TOURIST_TRAP: &'static str = "TOURIST_TRAP";
    pub const WATCHTOWER: &'static str = "WATCHTOWER";
    pub const DWARF_CANNON: &'static str = "DWARF_CANNON";
    pub const MURDER_MYSTERY: &'static str = "MURDER_MYSTERY";
    pub const DIGSITE: &'static str = "DIGSITE";
    pub const GERTRUDES_CAT: &'static str = "GERTRUDES_CAT";
    pub const LEGENDS_QUEST: &'static str = "LEGENDS_QUEST";
    pub const RUNE_MYSTERIES: &'static str = "RUNE_MYSTERIES";
    pub const PEELING_THE_ONION: &'static str = "PEELING_THE_ONION";
    pub fn new(cx: &Cx) -> Result<Rc<Quests>> {
        Ok(Rc::new_cyclic(|me| Quests { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Quests> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
