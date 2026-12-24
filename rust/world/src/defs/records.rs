//! The definition records, each named after upstream's class and its components after upstream's fields. A text or
//! list component is `None` where upstream's field is null: XStream leaves a field the XML does not name unset.

use super::RateTable;
use crate::shape::{record, xml_record};

record! {
    /// An item definition, as `external/ItemDefinition.java` holds it after loading. Components are named after
    /// upstream's fields.
    ///
    /// `command`: the item's commands, split on commas; `None` where the JSON gave an empty string
    /// (`EntityHandler.java:399-401`). A lone comma splits to an empty list, which stays.
    ///
    /// `worn_item_index`: the equipment slot (the JSON's `wearSlot`)
    ///
    /// `default_price`: the JSON's `basePrice`
    ///
    /// `is_noteable`: the JSON's flag; `ItemDefinition.isNoteable()` derives more from it
    pub struct ItemDef {
        pub command: Option<Vec<String>>,
        pub description: Option<String>,
        pub name: Option<String>,
        pub is_female_only: bool,
        pub is_members_only: bool,
        pub is_stackable: bool,
        pub is_untradable: bool,
        pub is_wearable: bool,
        pub appearance_id: i32,
        pub armour_bonus: i64,
        pub default_price: i32,
        pub id: i32,
        pub magic_bonus: i32,
        pub prayer_bonus: i32,
        pub required_level: i32,
        pub required_skill_index: i32,
        pub weapon_aim_bonus: i32,
        pub weapon_power_bonus: i32,
        pub wearable_id: i32,
        pub worn_item_index: i32,
        pub is_noteable: bool,
    }
}

record! {
    /// An NPC definition, as `external/NPCDef.java` holds it after loading. Components are named after upstream's
    /// fields; `drops` is not here, since nothing at load sets it.
    ///
    /// `id`: 0 unless a patch file set it: the JSON's own id is never read (`EntityHandler.java:250-281`)
    ///
    /// `sprites`: twelve sprite ids
    pub struct NpcDef {
        pub name: Option<String>,
        pub description: Option<String>,
        pub aggressive: bool,
        pub attack: i32,
        pub attackable: bool,
        pub members: bool,
        pub bottom_colour: i32,
        pub camera1: i32,
        pub camera2: i32,
        pub command1: Option<String>,
        pub command2: Option<String>,
        pub defense: i32,
        pub ranged: i32,
        pub hair_colour: i32,
        pub hits: i32,
        pub respawn_time: i32,
        pub skin_colour: i32,
        pub sprites: Vec<i32>,
        pub strength: i32,
        pub combat_level: i32,
        pub top_colour: i32,
        pub walk_model: i32,
        pub combat_model: i32,
        pub combat_sprite: i32,
        pub round_mode: i32,
        pub id: i32,
    }
}

record! {
    /// A spell definition, `external/SpellDef.java`, from `defs/SpellDef.xml` or, when `lacks_prayers`,
    /// `defs/SpellDefRetro.xml` (`EntityHandler.java:183-188`).
    ///
    /// `required_runes`: rune id and count, in the iteration order of the `HashMap` upstream reads them into: callers
    /// walk it to check and take runes, so it decides which missing rune is named
    pub struct SpellDef {
        pub name: Option<String>,
        pub description: Option<String>,
        pub exp: i32,
        pub req_level: i32,
        pub required_runes: Option<Vec<RuneCost>>,
        pub rune_count: i32,
        pub r#type: i32,
        pub members: bool,
        pub evil: bool,
    }
}

record! {
    pub struct RuneCost {
        pub rune: i32,
        pub count: i32,
    }
}

xml_record! {
    /// A tile, as XStream reads the `Point` keys of the tele point map: shorts, as `model/Point.java` has them.
    pub struct Point {
        pub x: i16,
        pub y: i16,
    }
}

xml_record! {
    /// A boundary definition, upstream's `external/DoorDef.java`. Loaded from `defs/DoorDef.xml`; components are named
    /// after upstream's fields.
    pub struct BoundaryDef {
        pub name: Option<String>,
        pub description: Option<String>,
        pub command1: Option<String>,
        pub command2: Option<String>,
        pub door_type: i32,
        pub model_var1: i32,
        pub model_var2: i32,
        pub model_var3: i32,
        pub unknown: i32,
    }
}

xml_record! {
    /// A scenery definition, upstream's `external/GameObjectDef.java`. Loaded from `defs/GameObjectDef.xml`; components
    /// are named after upstream's fields.
    pub struct SceneryDef {
        pub name: Option<String>,
        pub description: Option<String>,
        pub command1: Option<String>,
        pub command2: Option<String>,
        pub ground_item_var: i32,
        pub height: i32,
        pub object_model: Option<String>,
        pub r#type: i32,
        pub width: i32,
    }
}

xml_record! {
    /// A prayer definition, `external/PrayerDef.java`. Loaded from `defs/PrayerDef.xml`; components are named after
    /// upstream's fields.
    pub struct PrayerDef {
        pub name: Option<String>,
        pub description: Option<String>,
        pub drain_rate: i32,
        pub req_level: i32,
    }
}

xml_record! {
    /// A ground overlay definition, `external/TileDef.java`. Loaded from `defs/TileDef.xml`; components are named after
    /// upstream's fields.
    pub struct TileDef {
        pub colour: i32,
        pub object_type: i32,
        pub unknown: i32,
    }
}

xml_record! {
    /// `external/ItemHerbSecond.java`. Loaded from `defs/extras/ItemHerbSecond.xml`; components are named after
    /// upstream's fields.
    pub struct HerbSecondDef {
        pub exp: i32,
        pub potion_id as "potionID": i32,
        pub required_lvl: i32,
        pub second_id as "secondID": i32,
        pub unfinished_id as "unfinishedID": i32,
    }
}

xml_record! {
    /// `external/ItemDartTipDef.java`. Loaded from `defs/extras/ItemDartTipDef.xml`; components are named after
    /// upstream's fields.
    pub struct DartTipDef {
        pub dart_id as "dartID": i32,
        pub exp: i32,
        pub required_lvl: i32,
    }
}

xml_record! {
    /// `external/ItemGemDef.java`. Loaded from `defs/extras/ItemGemDef.xml`; components are named after upstream's
    /// fields.
    pub struct GemDef {
        pub exp: i32,
        pub gem_id as "gemID": i32,
        pub required_lvl: i32,
    }
}

xml_record! {
    /// `external/ItemLogCutDef.java`. Loaded from `defs/extras/ItemLogCutDef.xml`; components are named after
    /// upstream's fields.
    pub struct LogCutDef {
        pub longbow_exp: i32,
        pub longbow_id as "longbowID": i32,
        pub longbow_lvl: i32,
        pub shaft_amount: i32,
        pub shaft_lvl: i32,
        pub shortbow_exp: i32,
        pub shortbow_id as "shortbowID": i32,
        pub shortbow_lvl: i32,
    }
}

xml_record! {
    /// `external/ItemBowStringDef.java`. Loaded from `defs/extras/ItemBowStringDef.xml`; components are named after
    /// upstream's fields.
    pub struct BowStringDef {
        pub bow_id as "bowID": i32,
        pub exp: i32,
        pub required_lvl: i32,
    }
}

xml_record! {
    /// `external/ItemArrowHeadDef.java`. Loaded from `defs/extras/ItemArrowHeadDef.xml`; components are named after
    /// upstream's fields.
    pub struct ArrowHeadDef {
        pub arrow_id as "arrowID": i32,
        pub exp: i32,
        pub required_lvl: i32,
    }
}

xml_record! {
    /// `external/FiremakingDef.java`. Loaded from `defs/extras/FiremakingDef.xml`; components are named after
    /// upstream's fields.
    pub struct FiremakingDef {
        pub exp: i32,
        pub length: i32,
        pub level: i32,
    }
}

xml_record! {
    /// `external/ItemUnIdentHerbDef.java`. Loaded from `defs/extras/ItemUnIdentHerbDef.xml`; components are named after
    /// upstream's fields.
    pub struct UnidentifiedHerbDef {
        pub exp: i32,
        pub required_lvl: i32,
        pub new_id: i32,
    }
}

xml_record! {
    /// `external/ItemHerbDef.java`. Loaded from `defs/extras/ItemHerbDef.xml`; components are named after upstream's
    /// fields.
    pub struct HerbDef {
        pub exp: i32,
        pub potion_id: i32,
        pub required_lvl: i32,
    }
}

xml_record! {
    /// `external/ItemCookingDef.java`. Loaded from `defs/extras/ItemCookingDef.xml`; components are named after
    /// upstream's fields.
    pub struct CookingDef {
        pub burned_id: i32,
        pub cooked_id: i32,
        pub exp: i32,
        pub required_lvl: i32,
    }
}

xml_record! {
    /// `external/ItemPerfectCookingDef.java`. Loaded from `defs/extras/ItemPerfectCookingDef.xml`; components are named
    /// after upstream's fields.
    pub struct PerfectCookingDef {
        pub exp: i32,
        pub required_lvl: i32,
    }
}

xml_record! {
    /// `external/ReqOreDef.java`: one ore a smelt takes. Loaded from `defs/extras/ItemSmeltingDef.xml`; components are
    /// named after upstream's fields.
    pub struct OreRequirement {
        pub amount: i32,
        pub ore_id: i32,
    }
}

xml_record! {
    /// `external/ItemSmeltingDef.java`. Loaded from `defs/extras/ItemSmeltingDef.xml`; components are named after
    /// upstream's fields.
    pub struct SmeltingDef {
        pub bar_id: i32,
        pub exp: i32,
        pub req_ores: Option<Vec<OreRequirement>>,
        pub required_lvl: i32,
    }
}

xml_record! {
    /// `external/ItemSmithingDef.java`. Loaded from `defs/extras/ItemSmithingDef.xml`; components are named after
    /// upstream's fields.
    pub struct SmithingDef {
        pub amount: i32,
        pub bars: i32,
        pub item_id as "itemID": i32,
        pub level: i32,
    }
}

xml_record! {
    /// `external/ItemCraftingDef.java`. Loaded from `defs/extras/ItemCraftingDef.xml`; components are named after
    /// upstream's fields.
    pub struct CraftingDef {
        pub exp: i32,
        pub item_id as "itemID": i32,
        pub required_lvl: i32,
        pub gem_id as "gemID": i32,
    }
}

xml_record! {
    /// `external/ObjectMiningDef.java`. Loaded from `defs/extras/ObjectMining.xml`; components are named after
    /// upstream's fields.
    pub struct MiningDef {
        pub exp: i32,
        pub required_lvl: i32,
        pub depletion: i32,
        pub respawn_time: i32,
        pub ore_id: i32,
    }
}

xml_record! {
    /// A tree, `external/ObjectWoodcuttingDef.java`, from `defs/extras/ObjectWoodcutting.xml`. The `rate` tables are
    /// what `calculateWoodRates` computes from each axe's low and high rates (`ObjectWoodcuttingDef.java:215-266`).
    pub struct WoodcuttingDef {
        pub exp: i32,
        pub fell: i32,
        pub log_id: i32,
        pub required_level: i32,
        pub respawn_time: i32,
        pub low_bronze: i32,
        pub high_bronze: i32,
        pub rate_bronze: RateTable,
        pub low_iron: i32,
        pub high_iron: i32,
        pub rate_iron: RateTable,
        pub low_steel: i32,
        pub high_steel: i32,
        pub rate_steel: RateTable,
        pub low_black: i32,
        pub high_black: i32,
        pub rate_black: RateTable,
        pub low_mithril: i32,
        pub high_mithril: i32,
        pub rate_mithril: RateTable,
        pub low_adamantite: i32,
        pub high_adamantite: i32,
        pub rate_adamantite: RateTable,
        pub low_rune: i32,
        pub high_rune: i32,
        pub rate_rune: RateTable,
        pub low_dragon: i32,
        pub high_dragon: i32,
        pub rate_dragon: RateTable,
    }
}

xml_record! {
    /// `external/ObjectRunecraftDef.java`. Loaded from `defs/extras/ObjectRunecraft.xml`; components are named after
    /// upstream's fields.
    pub struct RunecraftDef {
        pub required_lvl: i32,
        pub rune_id: i32,
        pub rune_name: Option<String>,
        pub exp: i32,
    }
}

xml_record! {
    /// One catch at a fishing spot, `external/ObjectFishDef.java`.
    ///
    /// `bounds`: `lowRate`, `highRate` and `requiredLevel` again, as `ObjectFishingDef.calculateFishRates` copies them
    /// (`ObjectFishingDef.java:86`)
    ///
    /// `rate`: the chance per level that `calculateFishRates` computes
    pub struct FishDef {
        pub exp: i32,
        pub fish_id: i32,
        pub required_level: i32,
        pub low_rate: i32,
        pub high_rate: i32,
        pub bounds: SuccessRate,
        pub rate: RateTable,
    }
}

xml_record! {
    /// One way to fish a spot, `external/ObjectFishingDef.java`, from `defs/extras/ObjectFishing.xml`.
    ///
    /// `defs`: the catches, highest level first: with `cascade == 1` each one's chance is taken from what the ones
    /// before it leave (`ObjectFishingDef.java:90-99`)
    pub struct FishingDef {
        pub bait_id: i32,
        pub defs: Option<Vec<FishDef>>,
        pub net_id: i32,
        pub depletion: i32,
        pub respawn_time: i32,
        pub cascade: i32,
    }
}

xml_record! {
    /// `external/ObjectHarvestingDef.java`. Loaded from `defs/extras/ObjectHarvesting.xml`; components are named after
    /// upstream's fields.
    pub struct HarvestingDef {
        pub exp: i32,
        pub exhaust: i32,
        pub prod_id: i32,
        pub required_lvl: i32,
        pub respawn_time: i32,
    }
}

xml_record! {
    /// `model/TelePoint.java`: where an object's command takes a player, from `defs/extras/ObjectTelePoints.xml`.
    /// Coordinates are shorts, as `model/Point.java` keeps them.
    pub struct TelePoint {
        pub command: Option<String>,
        pub x: i16,
        pub y: i16,
    }
}

xml_record! {
    /// `external/CertDef.java`: one certificate a certer trades. Loaded from `defs/extras/NpcCerters.xml`; components
    /// are named after upstream's fields.
    pub struct CertDef {
        pub cert_id as "certID": i32,
        pub item_id as "itemID": i32,
        pub name: Option<String>,
        pub from_cert_opt: Option<String>,
        pub to_cert_opt: Option<String>,
    }
}

xml_record! {
    /// `external/CerterDef.java`. Loaded from `defs/extras/NpcCerters.xml`; components are named after upstream's
    /// fields.
    pub struct CerterDef {
        pub certs: Option<Vec<CertDef>>,
        pub r#type: Option<String>,
    }
}

record! {
    /// `external/SkillSuccessRate.java`: a level requirement and the low and high rates interpolated between.
    pub struct SuccessRate {
        pub required_level: i32,
        pub low_rate: i32,
        pub high_rate: i32,
    }
}
