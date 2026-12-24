//! `EntityHandler.load` (`EntityHandler.java:156-224`): the definition files of a data root, read the way upstream
//! reads them, with upstream's patches and per-config changes applied in its order.
//!
//! A JSON definition file that fails part-way keeps the definitions read before the failure: upstream catches the
//! exception around the whole file and logs it (`EntityHandler.java:285-287`). Those failures are collected in
//! [`Loaded::problems`] rather than logged.

use std::path::{Path, PathBuf};

use fastrsc_java::string;

use super::defs_xml::{self, XmlObject};
use super::{
    Definitions, FishDef, FishingDef, ItemDef, NpcDef, Point, RateTable, RuneCost, SpellDef, SuccessRate, TelePoint,
    WoodcuttingDef, json_text,
};
use crate::config::ServerConfig;
use crate::error::WorldError;
use crate::ordered::{OrderedMap, OrderedSet};
use crate::org_json::{JSONArray, JSONObject};
use crate::xml::Element;

const MAX_LEVEL_TO_CALC_FOR: usize = 143;

/// `EntityHandler.quickTradeNpcs`: positions whose first command becomes Trade with right_click_trade.
const QUICK_TRADE_NPCS: [usize; 96] = [
    1, 48, 51, 55, 56, 58, 59, 69, 75, 82, 83, 84, 85, 87, 88, 101, 103, 105, 106, 112, 113, 115, 129, 130, 131, 141,
    143, 145, 146, 149, 155, 156, 157, 165, 167, 168, 169, 173, 183, 185, 186, 187, 218, 220, 222, 223, 228, 230, 233,
    235, 250, 260, 269, 278, 280, 282, 289, 297, 308, 325, 327, 328, 329, 330, 331, 336, 337, 371, 391, 398, 501, 514,
    522, 528, 530, 532, 535, 537, 587, 616, 620, 661, 686, 687, 688, 689, 717, 719, 720, 773, 779, 780, 788, 793, 807,
    805,
];
const GNOME_WAITER: usize = 581;
const BLURBERRY_BARMAN: usize = 580;
const AUBURY: usize = 54;
const GUARD_KHAZARD: usize = 375;
const GUARD_KHAZARD_MACE: usize = 376;

/// Arrows, then bolts, made wieldable with the equipment tab (`EntityHandler.java:465-492`).
const WIELDABLE_ARROWS: [usize; 15] = [11, 574, 638, 639, 640, 641, 642, 643, 644, 645, 646, 647, 723, 1449, 1450];
const WIELDABLE_BOLTS: [usize; 5] = [190, 592, 786, 1452, 1451];
/// `RangeUtils.WEARABLE_ARROWS_ID` and `WEARABLE_BOLTS_ID`.
const WEARABLE_ARROWS_ID: i32 = 1000;
const WEARABLE_BOLTS_ID: i32 = 1001;
/// `Equipment.EquipmentSlot.SLOT_AMMO`.
const SLOT_AMMO: i32 = 12;
/// Pickaxe: id, required level, aim, power, appearance (`EntityHandler.java:495-549`).
const PICKAXES: [[i32; 5]; 6] = [
    [156, 1, 0, 0, 434],
    [1258, 1, 7, 5, 435],
    [1259, 5, 11, 8, 436],
    [1260, 20, 16, 12, 437],
    [1261, 30, 23, 17, 438],
    [1262, 40, 36, 26, 439],
];
/// Unenchanted rings made wearable (`EntityHandler.java:552-579`).
const RINGS: [usize; 7] = [283, 284, 285, 286, 287, 543, 1321];
/// Item id and custom appearance with custom_sprites, in upstream's order (`EntityHandler.java:585-728`).
const CUSTOM_APPEARANCES: [(usize, i32); 123] = [
    (87, 230),
    (12, 231),
    (88, 232),
    (203, 233),
    (204, 234),
    (405, 235),
    (428, 236),
    (128, 237),
    (2, 238),
    (129, 239),
    (130, 240),
    (131, 241),
    (404, 242),
    (433, 243),
    (1278, 244),
    (795, 245),
    (214, 246),
    (215, 247),
    (225, 248),
    (226, 249),
    (227, 250),
    (406, 251),
    (434, 252),
    (188, 253),
    (189, 253),
    (648, 254),
    (649, 254),
    (650, 255),
    (651, 255),
    (652, 256),
    (653, 256),
    (654, 257),
    (655, 257),
    (656, 258),
    (657, 258),
    (66, 259),
    (1, 260),
    (67, 261),
    (68, 262),
    (69, 263),
    (397, 264),
    (424, 265),
    (62, 266),
    (28, 267),
    (63, 268),
    (64, 269),
    (65, 270),
    (396, 271),
    (423, 272),
    (1447, 469),
    (560, 273),
    (559, 274),
    (561, 275),
    (562, 276),
    (564, 277),
    (563, 278),
    (565, 279),
    (1448, 470),
    (76, 280),
    (77, 281),
    (78, 282),
    (79, 283),
    (80, 284),
    (81, 285),
    (426, 286),
    (827, 388),
    (1088, 389),
    (1089, 390),
    (1090, 391),
    (1091, 392),
    (1092, 220),
    (1135, 388),
    (1136, 389),
    (1137, 390),
    (1138, 391),
    (1139, 392),
    (1140, 393),
    (289, 405),
    (302, 406),
    (290, 407),
    (303, 408),
    (291, 409),
    (304, 410),
    (292, 411),
    (305, 412),
    (544, 413),
    (522, 414),
    (597, 414),
    (1194, 415),
    (852, 416),
    (721, 417),
    (726, 418),
    (782, 419),
    (385, 420),
    (1029, 421),
    (617, 422),
    (616, 423),
    (618, 424),
    (615, 425),
    (684, 422),
    (683, 423),
    (685, 424),
    (682, 425),
    (1418, 442),
    (1419, 443),
    (1420, 444),
    (1421, 445),
    (1422, 446),
    (1423, 447),
    (1424, 448),
    (1213, 465),
    (1214, 464),
    (1215, 463),
    (1454, 472),
    (1453, 471),
    (82, 477),
    (83, 478),
    (84, 479),
    (427, 480),
    (85, 481),
    (86, 482),
    (398, 483),
    (1496, 485),
];
/// `Functions.ZERO_RESERVED`: a patch's way to say zero, since a zero in a patch means "keep".
const ZERO_RESERVED: i32 = i32::MAX;

/// The definitions, and what upstream would have logged as it read them.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub definitions: Definitions,
    pub problems: Vec<String>,
}

pub struct DefinitionLoader<'a> {
    config_dir: PathBuf,
    config: &'a ServerConfig,
    problems: Vec<String>,
}

/// What stops the reading of one JSON file: the exception as `Throwable.toString` gives it.
type Stopped = String;

fn stopped(e: impl std::fmt::Display) -> Stopped {
    e.to_string()
}

/// `List.get` past the end.
fn get<T>(list: &mut [T], index: usize) -> Result<&mut T, WorldError> {
    let length = list.len();
    list.get_mut(index)
        .ok_or_else(|| WorldError::index_out_of_bounds(format!("Index {index} out of bounds for length {length}")))
}

impl DefinitionLoader<'_> {
    /// The definitions under `config_dir` (upstream's `conf/server`) for `config`.
    pub fn load(config_dir: &Path, config: &ServerConfig) -> Result<Loaded, WorldError> {
        let mut l = DefinitionLoader { config_dir: config_dir.to_path_buf(), config, problems: Vec::new() };
        let definitions = l.load_definitions()?;
        Ok(Loaded { definitions, problems: l.problems })
    }

    fn load_definitions(&mut self) -> Result<Definitions, WorldError> {
        let based_config_data = self.config.game.based_config_data;
        let mut npcs: Vec<MutableNpc> = Vec::new();
        let mut npcs_patch: Vec<MutableNpc> = Vec::new();
        self.load_npcs(&mut npcs, "defs/NpcDefs.json");
        self.load_npcs(&mut npcs, "defs/NpcDefsCustom.json");
        if based_config_data < 85 {
            let patch = self.config_dir.join(format!("defs/NpcDefsPatch{based_config_data}.json"));
            if patch.exists() {
                self.load_patch_npcs(&mut npcs_patch, &patch);
                for i in 0..npcs_patch.len() {
                    if i >= npcs.len() {
                        self.problems.push(format!(
                            "npc patch: java.lang.IndexOutOfBoundsException: Index {i} out of bounds for length {}",
                            npcs.len()
                        ));
                        break;
                    }
                    npcs[i] = MutableNpc::patch(&npcs[i], &npcs_patch[i]);
                }
            }
        }
        self.custom_npc_conditions(&mut npcs)?;
        let mut npc_names = fastrsc_java::HashSet::new();
        let mut npc_names_lower_case = fastrsc_java::HashSet::new();
        let named = if based_config_data < 85 { &npcs_patch } else { &npcs };
        for n in named {
            npc_names.add(n.name.clone().expect("a loaded NPC has a name"));
        }
        for n in named {
            npc_names_lower_case.add(string::to_lower_case(n.name.as_deref().expect("a loaded NPC has a name")));
        }

        let mut items: Vec<MutableItem> = Vec::new();
        let mut items_patch: Vec<MutableItem> = Vec::new();
        self.load_items(&mut items, "defs/ItemDefs.json");
        self.load_items(&mut items, "defs/ItemDefsCustom.json");
        if based_config_data < 85 {
            let patch = self.config_dir.join(format!("defs/ItemDefsPatch{based_config_data}.json"));
            if patch.exists() {
                self.load_patch_items(&mut items_patch, &patch);
                for i in 0..items_patch.len() {
                    if i >= items.len() {
                        self.problems.push(format!(
                            "item patch: java.lang.IndexOutOfBoundsException: Index {i} out of bounds for length {}",
                            items.len()
                        ));
                        break;
                    }
                    items[i] = MutableItem::patch(&items[i], &items_patch[i]);
                }
            }
        }
        self.custom_item_conditions(&mut items)?;

        let dir = self.config_dir.clone();
        let doors = defs_xml::array(&defs_xml::root(&dir, "defs/DoorDef.xml")?)?;
        let game_objects = defs_xml::array(&defs_xml::root(&dir, "defs/GameObjectDef.xml")?)?;
        let prayers = defs_xml::array(&defs_xml::root(&dir, "defs/PrayerDef.xml")?)?;
        let spells = spells(&defs_xml::root(
            &dir,
            if self.config.retro.lacks_prayers { "defs/SpellDefRetro.xml" } else { "defs/SpellDef.xml" },
        )?)?;
        let tiles = defs_xml::array(&defs_xml::root(&dir, "defs/TileDef.xml")?)?;

        let herb_seconds = defs_xml::array(&self.extras("defs/extras/ItemHerbSecond.xml")?)?;
        let dart_tips = by_id(&self.extras("defs/extras/ItemDartTipDef.xml")?)?;
        let gems = by_id(&self.extras("defs/extras/ItemGemDef.xml")?)?;
        let log_cut = by_id(&self.extras("defs/extras/ItemLogCutDef.xml")?)?;
        let bow_string = by_id(&self.extras("defs/extras/ItemBowStringDef.xml")?)?;
        let arrow_heads = by_id(&self.extras("defs/extras/ItemArrowHeadDef.xml")?)?;
        let firemaking = by_id(&self.extras("defs/extras/FiremakingDef.xml")?)?;
        let item_affected_types = defs_xml::map(
            &self.extras("defs/extras/ItemAffectedTypes.xml")?,
            defs_xml::int_value,
            defs_xml::int_array,
        )?;
        let item_un_ident_herb = by_id(&self.extras("defs/extras/ItemUnIdentHerbDef.xml")?)?;
        let item_herb = by_id(&self.extras("defs/extras/ItemHerbDef.xml")?)?;
        let item_edible_heals =
            defs_xml::map(&self.extras("defs/extras/ItemEdibleHeals.xml")?, defs_xml::int_value, defs_xml::int_value)?;
        let item_cooking = by_id(&self.extras("defs/extras/ItemCookingDef.xml")?)?;
        let item_perfect_cooking = by_id(&self.extras("defs/extras/ItemPerfectCookingDef.xml")?)?;
        let item_smelting = by_id(&self.extras("defs/extras/ItemSmeltingDef.xml")?)?;
        let item_smithing = defs_xml::array(&self.extras("defs/extras/ItemSmithingDef.xml")?)?;
        let item_crafting = by_id(&self.extras("defs/extras/ItemCraftingDef.xml")?)?;
        let object_mining = by_id(&self.extras("defs/extras/ObjectMining.xml")?)?;
        let object_woodcutting =
            defs_xml::map(&self.extras("defs/extras/ObjectWoodcutting.xml")?, defs_xml::int_value, |e| {
                Ok(with_wood_rates(defs_xml::object(e)?))
            })?;
        let object_runecraft = by_id(&self.extras("defs/extras/ObjectRunecraft.xml")?)?;
        let object_fishing = defs_xml::map(&self.extras("defs/extras/ObjectFishing.xml")?, defs_xml::int_value, |e| {
            fishing_spot(defs_xml::array(e)?)
        })?;
        let object_harvesting = by_id(&self.extras("defs/extras/ObjectHarvesting.xml")?)?;
        let object_tele_points = defs_xml::map(
            &self.extras("defs/extras/ObjectTelePoints.xml")?,
            |e| {
                let p: Point = defs_xml::object(e)?;
                Ok(Definitions::tile_key(p.x as i32, p.y as i32))
            },
            defs_xml::object::<TelePoint>,
        )?;
        let certers = by_id(&self.extras("defs/extras/NpcCerters.xml")?)?;

        Ok(Definitions {
            items: frozen_items(&items),
            items_patch: frozen_items(&items_patch),
            npcs: frozen_npcs(&npcs),
            npcs_patch: frozen_npcs(&npcs_patch),
            npc_names: OrderedSet::from_hash_set(&npc_names),
            npc_names_lower_case: OrderedSet::from_hash_set(&npc_names_lower_case),
            doors,
            game_objects,
            prayers,
            spells,
            tiles,
            herb_seconds,
            dart_tips,
            gems,
            log_cut,
            bow_string,
            arrow_heads,
            firemaking,
            item_affected_types,
            item_un_ident_herb,
            item_herb,
            item_edible_heals,
            item_cooking,
            item_perfect_cooking,
            item_smelting,
            item_smithing,
            item_crafting,
            object_mining,
            object_woodcutting,
            object_runecraft,
            object_fishing,
            object_harvesting,
            object_tele_points,
            certers,
        })
    }

    /// `EntityHandler.getPath`: with old_skill_defs, the file under `retro/` when it, or its `.gz`, exists
    /// (`EntityHandler.java:226-243`).
    fn extras(&self, path: &str) -> Result<Element, WorldError> {
        let mut path = path.to_string();
        if self.config.retro.old_skill_defs {
            let idx = path.rfind('/').map_or(0, |i| i + 1);
            let retro = format!("{}retro/{}", &path[..idx], &path[idx..]);
            if self.config_dir.join(&retro).exists() || self.config_dir.join(format!("{retro}.gz")).exists() {
                path = retro;
            }
        }
        defs_xml::root(&self.config_dir, &path)
    }

    fn load_npcs(&mut self, into: &mut Vec<MutableNpc>, name: &str) {
        let file = self.config_dir.join(name);
        let mut read = || -> Result<(), Stopped> {
            let object = json_object(&file)?;
            let defs = json_array(&object)?;
            for i in 0..defs.length() {
                let mut def = MutableNpc::default();
                let npc = defs.get_json_object(i).map_err(stopped)?;
                def.name = Some(npc.get_string("name").map_err(stopped)?.to_string());
                def.description = Some(npc.get_string("description").map_err(stopped)?.to_string());
                def.command1 = Some(npc.get_string("command").map_err(stopped)?.to_string());
                def.command2 = Some(npc.get_string("command2").map_err(stopped)?.to_string());
                def.attack = npc.get_int("attack").map_err(stopped)?;
                def.strength = npc.get_int("strength").map_err(stopped)?;
                def.hits = npc.get_int("hits").map_err(stopped)?;
                def.defense = npc.get_int("defense").map_err(stopped)?;
                def.ranged = if npc.get_boolean("ranged").map_err(stopped)? { 1 } else { 0 };
                def.combat_level = npc.get_int("combatlvl").map_err(stopped)?;
                def.members = npc.get_int("isMembers").map_err(stopped)? == 1;
                def.attackable = npc.get_int("attackable").map_err(stopped)? == 1;
                def.aggressive = npc.get_int("aggressive").map_err(stopped)? == 1;
                def.respawn_time = npc.get_int("respawnTime").map_err(stopped)?;
                let mut sprites = vec![0; 12];
                for (j, sprite) in sprites.iter_mut().enumerate() {
                    *sprite = npc.get_int(&format!("sprites{}", j + 1)).map_err(stopped)?;
                }
                def.sprites = Some(sprites);
                def.hair_colour = npc.get_int("hairColour").map_err(stopped)?;
                def.top_colour = npc.get_int("topColour").map_err(stopped)?;
                def.bottom_colour = npc.get_int("bottomColour").map_err(stopped)?;
                def.skin_colour = npc.get_int("skinColour").map_err(stopped)?;
                def.camera1 = npc.get_int("camera1").map_err(stopped)?;
                def.camera2 = npc.get_int("camera2").map_err(stopped)?;
                def.walk_model = npc.get_int("walkModel").map_err(stopped)?;
                def.combat_model = npc.get_int("combatModel").map_err(stopped)?;
                def.combat_sprite = npc.get_int("combatSprite").map_err(stopped)?;
                def.round_mode = npc.get_int("roundMode").map_err(stopped)?;
                into.push(def);
            }
            Ok(())
        };
        if let Err(e) = read() {
            self.problems.push(format!("{name}: {e}"));
        }
    }

    fn load_patch_npcs(&mut self, into: &mut Vec<MutableNpc>, file: &Path) {
        let mut read = || -> Result<(), Stopped> {
            let object = json_object(file)?;
            let defs = json_array(&object)?;
            for i in 0..defs.length() {
                let npc = defs.get_json_object(i).map_err(stopped)?;
                // NPCDef(NPCDefinitionBuilder): the field initialiser gives it twelve zero sprites.
                let mut def = MutableNpc { sprites: Some(vec![0; 12]), ..MutableNpc::default() };
                def.id = npc.get_int("id").map_err(stopped)?;
                def.name = Some(npc.get_string("name").map_err(stopped)?.to_string());
                def.description = Some(npc.get_string("description").map_err(stopped)?.to_string());
                def.command1 = Some(npc.get_string("command").map_err(stopped)?.to_string());
                def.attack = if_zero_reserve(npc.get_int("attack").map_err(stopped)?);
                def.strength = if_zero_reserve(npc.get_int("strength").map_err(stopped)?);
                def.hits = if_zero_reserve(npc.get_int("hits").map_err(stopped)?);
                def.defense = if_zero_reserve(npc.get_int("defense").map_err(stopped)?);
                def.ranged = if npc.get_boolean("ranged").map_err(stopped)? { 1 } else { 0 };
                def.combat_level = npc.get_int("combatlvl").map_err(stopped)?;
                def.members = npc.get_int("isMembers").map_err(stopped)? == 1;
                def.attackable = npc.get_int("attackable").map_err(stopped)? == 1;
                def.aggressive = npc.get_int("aggressive").map_err(stopped)? == 1;
                into.push(def);
            }
            Ok(())
        };
        if let Err(e) = read() {
            self.problems.push(format!("{}: {e}", file_name(file)));
        }
    }

    fn custom_npc_conditions(&self, npcs: &mut [MutableNpc]) -> Result<(), WorldError> {
        let trade = || Some("Trade".to_string());
        if self.config.bank.right_click_trade {
            for id in QUICK_TRADE_NPCS {
                get(npcs, id)?.command1 = trade();
            }
            get(npcs, GNOME_WAITER)?.command2 = trade();
            get(npcs, BLURBERRY_BARMAN)?.command2 = trade();
            if self.config.custom.want_runecraft {
                get(npcs, AUBURY)?.command2 = trade();
            } else {
                get(npcs, AUBURY)?.command1 = trade();
            }
        }
        if self.config.custom.want_runecraft {
            get(npcs, AUBURY)?.command1 = Some("Teleport/Trade".to_string());
        }
        get(npcs, GUARD_KHAZARD)?.command1 = Some("pickpocket".to_string());
        get(npcs, GUARD_KHAZARD_MACE)?.command1 = Some("pickpocket".to_string());
        Ok(())
    }

    // The fields are read in upstream's order, the first that fails stopping the file.
    #[allow(clippy::field_reassign_with_default)]
    fn load_items(&mut self, into: &mut Vec<MutableItem>, name: &str) {
        let file = self.config_dir.join(name);
        let mut read = || -> Result<(), Stopped> {
            let object = json_object(&file)?;
            let defs = json_array(&object)?;
            for i in 0..defs.length() {
                let item = defs.get_json_object(i).map_err(stopped)?;
                let mut def = MutableItem::default();
                def.id = item.get_int("id").map_err(stopped)?;
                def.name = Some(item.get_string("name").map_err(stopped)?.to_string());
                def.description = Some(item.get_string("description").map_err(stopped)?.to_string());
                def.command = Some(split_commands(item.get_string("command").map_err(stopped)?));
                def.is_female_only = item.get_int("isFemaleOnly").map_err(stopped)? == 1;
                def.is_members_only = item.get_int("isMembersOnly").map_err(stopped)? == 1;
                def.is_stackable = item.get_int("isStackable").map_err(stopped)? == 1;
                def.is_untradable = item.get_int("isUntradable").map_err(stopped)? == 1;
                def.is_wearable = item.get_int("isWearable").map_err(stopped)? == 1;
                def.appearance_id = item.get_int("appearanceID").map_err(stopped)?;
                def.wearable_id = item.get_int("wearableID").map_err(stopped)?;
                def.worn_item_index = item.get_int("wearSlot").map_err(stopped)?;
                def.required_level = item.get_int("requiredLevel").map_err(stopped)?;
                def.required_skill_index = item.get_int("requiredSkillID").map_err(stopped)?;
                def.armour_bonus = item.get_long("armourBonus").map_err(stopped)?;
                def.weapon_aim_bonus = item.get_int("weaponAimBonus").map_err(stopped)?;
                def.weapon_power_bonus = item.get_int("weaponPowerBonus").map_err(stopped)?;
                def.magic_bonus = item.get_int("magicBonus").map_err(stopped)?;
                def.prayer_bonus = item.get_int("prayerBonus").map_err(stopped)?;
                def.default_price = item.get_int("basePrice").map_err(stopped)?;
                def.is_noteable = item.get_int("isNoteable").map_err(stopped)? == 1;
                if def.command.as_ref().is_some_and(|c| c.len() == 1 && c[0].is_empty()) {
                    def.command = None;
                }
                into.push(def);
            }
            Ok(())
        };
        if let Err(e) = read() {
            self.problems.push(format!("{name}: {e}"));
        }
    }

    #[allow(clippy::field_reassign_with_default)]
    fn load_patch_items(&mut self, into: &mut Vec<MutableItem>, file: &Path) {
        let mut read = || -> Result<(), Stopped> {
            let object = json_object(file)?;
            let defs = json_array(&object)?;
            for i in 0..defs.length() {
                let item = defs.get_json_object(i).map_err(stopped)?;
                let mut def = MutableItem::default();
                def.id = item.get_int("id").map_err(stopped)?;
                def.name = Some(item.get_string("name").map_err(stopped)?.to_string());
                def.description = Some(item.get_string("description").map_err(stopped)?.to_string());
                def.command = Some(split_commands(item.get_string("command").map_err(stopped)?));
                def.is_stackable = item.get_int("isStackable").map_err(stopped)? == 1;
                def.default_price = item.get_int("basePrice").map_err(stopped)?;
                if item.has("armourBonus") {
                    let bonus = item.get_long("armourBonus").map_err(stopped)?;
                    def.armour_bonus = if bonus == 0 { ZERO_RESERVED as i64 } else { bonus };
                }
                if item.has("weaponAimBonus") {
                    def.weapon_aim_bonus = if_zero_reserve(item.get_int("weaponAimBonus").map_err(stopped)?);
                }
                if item.has("weaponPowerBonus") {
                    def.weapon_power_bonus = if_zero_reserve(item.get_int("weaponPowerBonus").map_err(stopped)?);
                }
                if item.has("magicBonus") {
                    def.magic_bonus = if_zero_reserve(item.get_int("magicBonus").map_err(stopped)?);
                }
                if item.has("prayerBonus") {
                    def.prayer_bonus = if_zero_reserve(item.get_int("prayerBonus").map_err(stopped)?);
                }
                if def.command.as_ref().is_some_and(|c| c.len() == 1 && c[0].is_empty()) {
                    def.command = None;
                }
                into.push(def);
            }
            Ok(())
        };
        if let Err(e) = read() {
            self.problems.push(format!("{}: {e}", file_name(file)));
        }
    }

    fn custom_item_conditions(&self, items: &mut [MutableItem]) -> Result<(), WorldError> {
        if self.config.custom.want_equipment_tab {
            for id in WIELDABLE_ARROWS {
                let i = get(items, id)?;
                i.is_wearable = true;
                i.wearable_id = WEARABLE_ARROWS_ID;
                i.worn_item_index = SLOT_AMMO;
                i.required_level = 1;
                i.required_skill_index = 4;
            }
            for id in WIELDABLE_BOLTS {
                let i = get(items, id)?;
                i.is_wearable = true;
                i.wearable_id = WEARABLE_BOLTS_ID;
                i.worn_item_index = SLOT_AMMO;
                i.required_level = 1;
                i.required_skill_index = 4;
            }
            for p in PICKAXES {
                let i = get(items, p[0] as usize)?;
                i.is_wearable = true;
                i.wearable_id = 16;
                i.worn_item_index = 4;
                i.required_level = p[1];
                i.required_skill_index = 0;
                i.weapon_aim_bonus = p[2];
                i.weapon_power_bonus = p[3];
                i.appearance_id = p[4];
            }
            for id in RINGS {
                let i = get(items, id)?;
                i.is_wearable = true;
                i.wearable_id = 1200;
                i.worn_item_index = 13;
                i.required_skill_index = 0;
            }
        }
        if self.config.custom.want_custom_sprites {
            for (id, appearance) in CUSTOM_APPEARANCES {
                get(items, id)?.appearance_id = appearance;
            }
        }
        Ok(())
    }
}

/// `Path.getFileName`.
fn file_name(file: &Path) -> String {
    file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn by_id<V: XmlObject + Clone>(root: &Element) -> Result<OrderedMap<i32, V>, WorldError> {
    defs_xml::map(root, defs_xml::int_value, defs_xml::object::<V>)
}

/// The object a definition file holds. Upstream decodes in the platform charset (`EntityHandler.java:247`), UTF-8
/// here, each malformed sequence replaced.
fn json_object(file: &Path) -> Result<JSONObject, Stopped> {
    let bytes = std::fs::read(file).map_err(|e| WorldError::file(file, &e).to_string())?;
    json_text::object(&String::from_utf8_lossy(&bytes)).map_err(stopped)
}

/// The array under the object's first key, in `JSONObject`'s own (hash) key order.
fn json_array(object: &JSONObject) -> Result<&JSONArray, Stopped> {
    let Some(names) = object.get_names() else {
        return Err("java.lang.NullPointerException: Cannot load from object array because the return value of \
                    \"org.json.JSONObject.getNames(org.json.JSONObject)\" is null"
            .to_string());
    };
    object.get_json_array(names[0]).map_err(stopped)
}

/// `String.split(",")`.
fn split_commands(command: &str) -> Vec<String> {
    string::split(command, ',').into_iter().map(str::to_string).collect()
}

fn if_zero_reserve(value: i32) -> i32 {
    if value == 0 { ZERO_RESERVED } else { value }
}

fn frozen_items(items: &[MutableItem]) -> Vec<ItemDef> {
    items.iter().map(MutableItem::freeze).collect()
}

fn frozen_npcs(npcs: &[MutableNpc]) -> Vec<NpcDef> {
    npcs.iter().map(MutableNpc::freeze).collect()
}

fn spells(root: &Element) -> Result<Vec<SpellDef>, WorldError> {
    let mut out = Vec::new();
    for e in defs_xml::children(root) {
        let mut spell = SpellDef::default();
        for f in defs_xml::children(e) {
            match f.tag_name.as_str() {
                "name" => spell.name = Some(f.text_content()),
                "description" => spell.description = Some(f.text_content()),
                "exp" => spell.exp = defs_xml::int_value(f)?,
                "reqLevel" => spell.req_level = defs_xml::int_value(f)?,
                "requiredRunes" => {
                    let costs = defs_xml::map(f, defs_xml::int_value, defs_xml::int_value)?;
                    spell.required_runes = Some(costs.iter().map(|(&rune, &count)| RuneCost { rune, count }).collect());
                }
                "runeCount" => spell.rune_count = defs_xml::int_value(f)?,
                "type" => spell.r#type = defs_xml::int_value(f)?,
                "members" => spell.members = string::equals_ignore_case("true", &f.text_content()),
                "evil" => spell.evil = string::equals_ignore_case("true", &f.text_content()),
                other => return Err(WorldError::illegal_argument(format!("No such field SpellDef.{other}"))),
            }
        }
        out.push(spell);
    }
    Ok(out)
}

/// `ObjectFishingDef.calculateFishRates` for every way of fishing one spot (`ObjectFishingDef.java:80-111`).
fn fishing_spot(read: Vec<FishingDef>) -> Result<Vec<FishingDef>, WorldError> {
    let mut out = Vec::new();
    for f in read {
        let Some(defs) = &f.defs else {
            return Err(WorldError::null_pointer("Cannot invoke \"java.util.List.size()\" because \"defs\" is null"));
        };
        let bounds: Vec<SuccessRate> = defs
            .iter()
            .map(|d| SuccessRate { required_level: d.required_level, low_rate: d.low_rate, high_rate: d.high_rate })
            .collect();
        let mut rates: Vec<Vec<f64>> = Vec::with_capacity(defs.len());
        if f.cascade == 1 {
            let mut rate_so_far = vec![0.0; MAX_LEVEL_TO_CALC_FOR];
            for (idx, d) in defs.iter().enumerate() {
                let mut r = vec![0.0; MAX_LEVEL_TO_CALC_FOR];
                for level in 0..MAX_LEVEL_TO_CALC_FOR {
                    if level as i32 >= d.required_level {
                        rate_so_far[level] += cascade_interp(&bounds, level as i32, idx);
                        r[level] = rate_so_far[level];
                    }
                }
                rates.push(r);
            }
        } else {
            for d in defs {
                let mut r = vec![0.0; MAX_LEVEL_TO_CALC_FOR];
                for (level, rate) in r.iter_mut().enumerate() {
                    if level as i32 >= d.required_level {
                        *rate = interp(d.low_rate as f64, d.high_rate as f64, level as i32);
                    }
                }
                rates.push(r);
            }
        }
        let mut computed = Vec::new();
        for (idx, d) in defs.iter().enumerate() {
            computed.push(FishDef {
                exp: d.exp,
                fish_id: d.fish_id,
                required_level: d.required_level,
                low_rate: d.low_rate,
                high_rate: d.high_rate,
                bounds: bounds[idx].clone(),
                rate: RateTable::new(std::mem::take(&mut rates[idx])),
            });
        }
        out.push(FishingDef {
            bait_id: f.bait_id,
            defs: Some(computed),
            net_id: f.net_id,
            depletion: f.depletion,
            respawn_time: f.respawn_time,
            cascade: f.cascade,
        });
    }
    Ok(out)
}

/// `ObjectWoodcuttingDef.calculateWoodRates`.
fn with_wood_rates(d: WoodcuttingDef) -> WoodcuttingDef {
    let req = d.required_level;
    WoodcuttingDef {
        rate_bronze: rates(d.low_bronze, d.high_bronze, req),
        rate_iron: rates(d.low_iron, d.high_iron, req),
        rate_steel: rates(d.low_steel, d.high_steel, req),
        rate_black: rates(d.low_black, d.high_black, req),
        rate_mithril: rates(d.low_mithril, d.high_mithril, req),
        rate_adamantite: rates(d.low_adamantite, d.high_adamantite, req),
        rate_rune: rates(d.low_rune, d.high_rune, req),
        rate_dragon: rates(d.low_dragon, d.high_dragon, req),
        ..d
    }
}

fn rates(low: i32, high: i32, required_level: i32) -> RateTable {
    let mut r = vec![0.0; MAX_LEVEL_TO_CALC_FOR];
    for (level, rate) in r.iter_mut().enumerate() {
        if level as i32 >= required_level {
            *rate = interp(low as f64, high as f64, level as i32);
        }
    }
    RateTable::new(r)
}

/// `Formulae.interp` (`util/rsc/Formulae.java:369-373`).
pub fn interp(low: f64, high: f64, level: i32) -> f64 {
    let value = ((low * (99 - level) as f64 / 98.0).floor() + (high * (level - 1) as f64 / 98.0).floor() + 1.0) as i32;
    (value as f64 / 256.0).clamp(0.0, 1.0)
}

/// `Formulae.cascadeInterp` (`util/rsc/Formulae.java:383-395`).
pub fn cascade_interp(bounds: &[SuccessRate], level: i32, index: usize) -> f64 {
    let mut rate = 1.0;
    for (i, b) in bounds.iter().enumerate() {
        if i == index {
            rate *= interp(b.low_rate as f64, b.high_rate as f64, level);
            return rate;
        }
        if level >= b.required_level {
            rate *= 1.0 - interp(b.low_rate as f64, b.high_rate as f64, level);
        }
    }
    0.0
}

/// An item as upstream's object is while loading.
#[derive(Clone, Default)]
struct MutableItem {
    command: Option<Vec<String>>,
    description: Option<String>,
    name: Option<String>,
    is_female_only: bool,
    is_members_only: bool,
    is_stackable: bool,
    is_untradable: bool,
    is_wearable: bool,
    appearance_id: i32,
    armour_bonus: i64,
    default_price: i32,
    id: i32,
    magic_bonus: i32,
    prayer_bonus: i32,
    required_level: i32,
    required_skill_index: i32,
    weapon_aim_bonus: i32,
    weapon_power_bonus: i32,
    wearable_id: i32,
    worn_item_index: i32,
    is_noteable: bool,
}

impl MutableItem {
    /// `Functions.patchObject` (`plugins/Functions.java:1202-1232`): an object field from the patch unless it is
    /// null; a primitive from the patch unless it is zero or false, and `ZERO_RESERVED` there means zero. So a patch
    /// can never turn a flag off.
    fn patch(base: &MutableItem, diff: &MutableItem) -> MutableItem {
        MutableItem {
            command: diff.command.clone().or_else(|| base.command.clone()),
            description: diff.description.clone().or_else(|| base.description.clone()),
            name: diff.name.clone().or_else(|| base.name.clone()),
            is_female_only: diff.is_female_only || base.is_female_only,
            is_members_only: diff.is_members_only || base.is_members_only,
            is_stackable: diff.is_stackable || base.is_stackable,
            is_untradable: diff.is_untradable || base.is_untradable,
            is_wearable: diff.is_wearable || base.is_wearable,
            appearance_id: patched(diff.appearance_id, base.appearance_id),
            armour_bonus: if diff.armour_bonus != 0 {
                if diff.armour_bonus == ZERO_RESERVED as i64 { 0 } else { diff.armour_bonus }
            } else {
                base.armour_bonus
            },
            default_price: patched(diff.default_price, base.default_price),
            id: patched(diff.id, base.id),
            magic_bonus: patched(diff.magic_bonus, base.magic_bonus),
            prayer_bonus: patched(diff.prayer_bonus, base.prayer_bonus),
            required_level: patched(diff.required_level, base.required_level),
            required_skill_index: patched(diff.required_skill_index, base.required_skill_index),
            weapon_aim_bonus: patched(diff.weapon_aim_bonus, base.weapon_aim_bonus),
            weapon_power_bonus: patched(diff.weapon_power_bonus, base.weapon_power_bonus),
            wearable_id: patched(diff.wearable_id, base.wearable_id),
            worn_item_index: patched(diff.worn_item_index, base.worn_item_index),
            is_noteable: diff.is_noteable || base.is_noteable,
        }
    }

    fn freeze(&self) -> ItemDef {
        ItemDef {
            command: self.command.clone(),
            description: self.description.clone(),
            name: self.name.clone(),
            is_female_only: self.is_female_only,
            is_members_only: self.is_members_only,
            is_stackable: self.is_stackable,
            is_untradable: self.is_untradable,
            is_wearable: self.is_wearable,
            appearance_id: self.appearance_id,
            armour_bonus: self.armour_bonus,
            default_price: self.default_price,
            id: self.id,
            magic_bonus: self.magic_bonus,
            prayer_bonus: self.prayer_bonus,
            required_level: self.required_level,
            required_skill_index: self.required_skill_index,
            weapon_aim_bonus: self.weapon_aim_bonus,
            weapon_power_bonus: self.weapon_power_bonus,
            wearable_id: self.wearable_id,
            worn_item_index: self.worn_item_index,
            is_noteable: self.is_noteable,
        }
    }
}

fn patched(diff: i32, base: i32) -> i32 {
    if diff != 0 { if diff == ZERO_RESERVED { 0 } else { diff } } else { base }
}

/// An NPC as upstream's object is while loading.
#[derive(Clone, Default)]
struct MutableNpc {
    name: Option<String>,
    description: Option<String>,
    aggressive: bool,
    attack: i32,
    attackable: bool,
    members: bool,
    bottom_colour: i32,
    camera1: i32,
    camera2: i32,
    command1: Option<String>,
    command2: Option<String>,
    defense: i32,
    ranged: i32,
    hair_colour: i32,
    hits: i32,
    respawn_time: i32,
    skin_colour: i32,
    sprites: Option<Vec<i32>>,
    strength: i32,
    combat_level: i32,
    top_colour: i32,
    walk_model: i32,
    combat_model: i32,
    combat_sprite: i32,
    round_mode: i32,
    id: i32,
}

impl MutableNpc {
    /// `Functions.patchObject` on `NPCDef`: its three flags are `Boolean` objects, so the patch's always win, false
    /// included; and the patch's twelve zero sprites, being an object, replace the base's.
    fn patch(base: &MutableNpc, diff: &MutableNpc) -> MutableNpc {
        MutableNpc {
            name: diff.name.clone().or_else(|| base.name.clone()),
            description: diff.description.clone().or_else(|| base.description.clone()),
            aggressive: diff.aggressive,
            attack: patched(diff.attack, base.attack),
            attackable: diff.attackable,
            members: diff.members,
            bottom_colour: patched(diff.bottom_colour, base.bottom_colour),
            camera1: patched(diff.camera1, base.camera1),
            camera2: patched(diff.camera2, base.camera2),
            command1: diff.command1.clone().or_else(|| base.command1.clone()),
            command2: diff.command2.clone().or_else(|| base.command2.clone()),
            defense: patched(diff.defense, base.defense),
            ranged: patched(diff.ranged, base.ranged),
            hair_colour: patched(diff.hair_colour, base.hair_colour),
            hits: patched(diff.hits, base.hits),
            respawn_time: patched(diff.respawn_time, base.respawn_time),
            skin_colour: patched(diff.skin_colour, base.skin_colour),
            sprites: diff.sprites.clone().or_else(|| base.sprites.clone()),
            strength: patched(diff.strength, base.strength),
            combat_level: patched(diff.combat_level, base.combat_level),
            top_colour: patched(diff.top_colour, base.top_colour),
            walk_model: patched(diff.walk_model, base.walk_model),
            combat_model: patched(diff.combat_model, base.combat_model),
            combat_sprite: patched(diff.combat_sprite, base.combat_sprite),
            round_mode: patched(diff.round_mode, base.round_mode),
            id: patched(diff.id, base.id),
        }
    }

    fn freeze(&self) -> NpcDef {
        NpcDef {
            name: self.name.clone(),
            description: self.description.clone(),
            aggressive: self.aggressive,
            attack: self.attack,
            attackable: self.attackable,
            members: self.members,
            bottom_colour: self.bottom_colour,
            camera1: self.camera1,
            camera2: self.camera2,
            command1: self.command1.clone(),
            command2: self.command2.clone(),
            defense: self.defense,
            ranged: self.ranged,
            hair_colour: self.hair_colour,
            hits: self.hits,
            respawn_time: self.respawn_time,
            skin_colour: self.skin_colour,
            sprites: self.sprites.clone().expect("a loaded NPC has sprites"),
            strength: self.strength,
            combat_level: self.combat_level,
            top_colour: self.top_colour,
            walk_model: self.walk_model,
            combat_model: self.combat_model,
            combat_sprite: self.combat_sprite,
            round_mode: self.round_mode,
            id: self.id,
        }
    }
}
