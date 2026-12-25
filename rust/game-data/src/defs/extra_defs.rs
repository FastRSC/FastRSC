//! `ExtraDefs`: the skill tables of `defs/extras/` and the spells of `defs/SpellDef.xml`, and `ObjectTelePoints`.
//! Most extras files are an XStream map: `<entry>` elements of an `<int>` key and a value element.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use super::XmlTree;
use super::xml_tree::parse_int;
use crate::error;
use crate::server_conf::ServerConf;

/// `ExtrasXml.eachEntry`: each `<entry>`'s key and value.
fn each_entry(root: &XmlTree, mut consumer: impl FnMut(i32, &XmlTree) -> io::Result<()>) -> io::Result<()> {
    for entry in root.children_named("entry") {
        let kids = entry.children();
        if kids.len() < 2 {
            return Err(error(format!(
                "malformed <entry> in <{}> — expected <int>key</int> + value, got {} children",
                root.name,
                kids.len()
            )));
        }
        consumer(parse_int(kids[0].text())?, &kids[1])?;
    }
    Ok(())
}

/// A table of one value per entry, built with `def`.
fn table<T>(root: &XmlTree, mut def: impl FnMut(&XmlTree) -> io::Result<T>) -> io::Result<HashMap<i32, T>> {
    let mut m = HashMap::new();
    each_entry(root, |id, d| {
        m.insert(id, def(d)?);
        Ok(())
    })?;
    Ok(m)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MiningDef {
    pub required_level: i32,
    pub ore_id: i32,
    pub exp: i32,
    pub depletion: i32,
    pub respawn_time: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fish {
    pub fish_id: i32,
    pub required_level: i32,
    pub exp: i32,
    pub low_rate: i32,
    pub high_rate: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FishingSpot {
    pub net_id: i32,
    pub bait_id: i32,
    pub depletion: i32,
    pub respawn_time: i32,
    pub cascade: i32,
    pub fish: Vec<Fish>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CookingDef {
    pub required_level: i32,
    pub cooked_id: i32,
    pub burned_id: i32,
    pub exp: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerfectCookingDef {
    pub required_level: i32,
    pub exp: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReqOre {
    pub ore_id: i32,
    pub amount: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmeltingDef {
    pub required_level: i32,
    pub bar_id: i32,
    pub exp: i32,
    pub req_ores: Vec<ReqOre>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmithingDef {
    pub required_level: i32,
    pub bars: i32,
    pub item_id: i32,
    pub amount: i32,
}

pub const AXE_TIERS: [&str; 8] = ["bronze", "iron", "steel", "black", "mithril", "adamantite", "rune", "dragon"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WoodcuttingDef {
    pub required_level: i32,
    pub log_id: i32,
    pub exp: i32,
    pub fell: i32,
    pub respawn_time: i32,
    pub low: [i32; 8],
    pub high: [i32; 8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FiremakingDef {
    pub required_level: i32,
    pub exp: i32,
    pub length: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftingDef {
    pub required_level: i32,
    pub item_id: i32,
    pub exp: i32,
    pub gem_id: i32,
}

/// A product with a level and experience: `GemDef` (gemID), `HerbDef` (potionId), `ArrowHeadDef` (arrowID),
/// `BowStringDef` (bowID), `DartTipDef` (dartID) and `UnIdentHerbDef` (newId).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProductDef {
    pub product_id: i32,
    pub required_level: i32,
    pub exp: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HerbSecondDef {
    pub second_id: i32,
    pub unfinished_id: i32,
    pub potion_id: i32,
    pub required_level: i32,
    pub exp: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogCutDef {
    pub shaft_amount: i32,
    pub shaft_level: i32,
    pub shortbow_id: i32,
    pub shortbow_level: i32,
    pub shortbow_exp: i32,
    pub longbow_id: i32,
    pub longbow_level: i32,
    pub longbow_exp: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cert {
    pub name: Option<String>,
    pub cert_id: i32,
    pub item_id: i32,
    pub from_cert_opt: Option<String>,
    pub to_cert_opt: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CerterDef {
    pub r#type: Option<String>,
    pub certs: Vec<Cert>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarvestingDef {
    pub required_level: i32,
    pub produce_id: i32,
    pub exp: i32,
    pub exhaust: i32,
    pub respawn_time: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunecraftDef {
    pub required_level: i32,
    pub rune_id: i32,
    pub rune_name: Option<String>,
    pub exp: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellDef {
    pub id: i32,
    pub name: Option<String>,
    pub required_level: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtraDefs {
    pub edible_heals: HashMap<i32, i32>,
    pub mining: HashMap<i32, MiningDef>,
    pub fishing: HashMap<i32, Vec<FishingSpot>>,
    pub cooking: HashMap<i32, CookingDef>,
    pub perfect_cooking: HashMap<i32, PerfectCookingDef>,
    pub smelting: HashMap<i32, SmeltingDef>,
    pub smithing: Vec<SmithingDef>,
    pub woodcutting: HashMap<i32, WoodcuttingDef>,
    pub firemaking: HashMap<i32, FiremakingDef>,
    pub crafting: HashMap<i32, CraftingDef>,
    pub gems: HashMap<i32, ProductDef>,
    pub herbs: HashMap<i32, ProductDef>,
    pub herb_seconds: Vec<HerbSecondDef>,
    pub log_cut: HashMap<i32, LogCutDef>,
    pub arrow_heads: HashMap<i32, ProductDef>,
    pub bow_strings: HashMap<i32, ProductDef>,
    pub dart_tips: HashMap<i32, ProductDef>,
    pub unident_herbs: HashMap<i32, ProductDef>,
    pub affected_types: HashMap<i32, Vec<i32>>,
    pub certers: HashMap<i32, CerterDef>,
    pub harvesting: HashMap<i32, HarvestingDef>,
    pub runecraft: HashMap<i32, RunecraftDef>,
    pub spells: Vec<SpellDef>,
}

pub const EXTRAS_FILES: [&str; 22] = [
    "ItemEdibleHeals.xml",
    "ObjectMining.xml",
    "ObjectFishing.xml",
    "ItemCookingDef.xml",
    "ItemPerfectCookingDef.xml",
    "ItemSmeltingDef.xml",
    "ItemSmithingDef.xml",
    "ObjectWoodcutting.xml",
    "FiremakingDef.xml",
    "ItemCraftingDef.xml",
    "ItemGemDef.xml",
    "ItemHerbDef.xml",
    "ItemHerbSecond.xml",
    "ItemLogCutDef.xml",
    "ItemArrowHeadDef.xml",
    "ItemBowStringDef.xml",
    "ItemDartTipDef.xml",
    "ItemUnIdentHerbDef.xml",
    "ItemAffectedTypes.xml",
    "NpcCerters.xml",
    "ObjectHarvesting.xml",
    "ObjectRunecraft.xml",
];

pub const SPELL_FILE: &str = "SpellDef.xml";

impl ExtraDefs {
    pub fn load(conf: &ServerConf) -> io::Result<ExtraDefs> {
        let x = conf.extras();
        ExtraDefs::from(|name| XmlTree::parse_file(&x.join(name)), &XmlTree::parse_file(&conf.defs().join(SPELL_FILE))?)
    }

    /// The extras each read in [`EXTRAS_FILES`]' order.
    pub fn from(mut extras: impl FnMut(&str) -> io::Result<XmlTree>, spells: &XmlTree) -> io::Result<ExtraDefs> {
        let product = |id: &'static str| {
            move |d: &XmlTree| -> io::Result<ProductDef> {
                Ok(ProductDef {
                    product_id: d.int_of(id, 0)?,
                    required_level: d.int_of("requiredLvl", 0)?,
                    exp: d.int_of("exp", 0)?,
                })
            }
        };
        let edible_heals = table(&extras("ItemEdibleHeals.xml")?, |v| parse_int(v.text()))?;
        let mining = table(&extras("ObjectMining.xml")?, |d| {
            Ok(MiningDef {
                required_level: d.int_of("requiredLvl", 0)?,
                ore_id: d.int_of("oreId", 0)?,
                exp: d.int_of("exp", 0)?,
                depletion: d.int_of("depletion", 0)?,
                respawn_time: d.int_of("respawnTime", 0)?,
            })
        })?;
        let fishing = table(&extras("ObjectFishing.xml")?, |arr| {
            let mut spots = Vec::new();
            for s in arr.children_named("ObjectFishingDef") {
                let mut fish = Vec::new();
                if let Some(defs) = s.child("defs") {
                    for f in defs.children_named("ObjectFishDef") {
                        fish.push(Fish {
                            fish_id: f.int_of("fishId", 0)?,
                            required_level: f.int_of("requiredLevel", 0)?,
                            exp: f.int_of("exp", 0)?,
                            low_rate: f.int_of("lowRate", 0)?,
                            high_rate: f.int_of("highRate", 0)?,
                        });
                    }
                }
                spots.push(FishingSpot {
                    net_id: s.int_of("netId", 0)?,
                    bait_id: s.int_of("baitId", 0)?,
                    depletion: s.int_of("depletion", 0)?,
                    respawn_time: s.int_of("respawnTime", 0)?,
                    cascade: s.int_of("cascade", 0)?,
                    fish,
                });
            }
            Ok(spots)
        })?;
        let cooking = table(&extras("ItemCookingDef.xml")?, |d| {
            Ok(CookingDef {
                required_level: d.int_of("requiredLvl", 0)?,
                cooked_id: d.int_of("cookedId", 0)?,
                burned_id: d.int_of("burnedId", 0)?,
                exp: d.int_of("exp", 0)?,
            })
        })?;
        let perfect_cooking = table(&extras("ItemPerfectCookingDef.xml")?, |d| {
            Ok(PerfectCookingDef { required_level: d.int_of("requiredLvl", 0)?, exp: d.int_of("exp", 0)? })
        })?;
        let smelting = table(&extras("ItemSmeltingDef.xml")?, |d| {
            let mut req_ores = Vec::new();
            if let Some(reqs) = d.child("reqOres") {
                for r in reqs.children_named("ReqOreDef") {
                    req_ores.push(ReqOre { ore_id: r.int_of("oreId", 0)?, amount: r.int_of("amount", 0)? });
                }
            }
            Ok(SmeltingDef {
                required_level: d.int_of("requiredLvl", 0)?,
                bar_id: d.int_of("barId", 0)?,
                exp: d.int_of("exp", 0)?,
                req_ores,
            })
        })?;
        let smithing = extras("ItemSmithingDef.xml")?
            .children_named("ItemSmithingDef")
            .map(|d| {
                Ok(SmithingDef {
                    required_level: d.int_of("level", 0)?,
                    bars: d.int_of("bars", 0)?,
                    item_id: d.int_of("itemID", 0)?,
                    amount: d.int_of("amount", 0)?,
                })
            })
            .collect::<io::Result<_>>()?;
        let woodcutting = table(&extras("ObjectWoodcutting.xml")?, |d| {
            let mut low = [0; 8];
            let mut high = [0; 8];
            for (i, tier) in AXE_TIERS.iter().enumerate() {
                let tier = format!("{}{}", tier[..1].to_uppercase(), &tier[1..]);
                low[i] = d.int_of(&format!("low{tier}"), 0)?;
                high[i] = d.int_of(&format!("high{tier}"), 0)?;
            }
            Ok(WoodcuttingDef {
                required_level: d.int_of("requiredLevel", 0)?,
                log_id: d.int_of("logId", 0)?,
                exp: d.int_of("exp", 0)?,
                fell: d.int_of("fell", 0)?,
                respawn_time: d.int_of("respawnTime", 0)?,
                low,
                high,
            })
        })?;
        let firemaking = table(&extras("FiremakingDef.xml")?, |d| {
            Ok(FiremakingDef {
                required_level: d.int_of("level", 0)?,
                exp: d.int_of("exp", 0)?,
                length: d.int_of("length", 0)?,
            })
        })?;
        let crafting = table(&extras("ItemCraftingDef.xml")?, |d| {
            Ok(CraftingDef {
                required_level: d.int_of("requiredLvl", 0)?,
                item_id: d.int_of("itemID", 0)?,
                exp: d.int_of("exp", 0)?,
                gem_id: d.int_of("gemID", -1)?,
            })
        })?;
        let gems = table(&extras("ItemGemDef.xml")?, product("gemID"))?;
        let herbs = table(&extras("ItemHerbDef.xml")?, product("potionId"))?;
        let herb_seconds = extras("ItemHerbSecond.xml")?
            .children_named("ItemHerbSecond")
            .map(|d| {
                Ok(HerbSecondDef {
                    second_id: d.int_of("secondID", 0)?,
                    unfinished_id: d.int_of("unfinishedID", 0)?,
                    potion_id: d.int_of("potionID", 0)?,
                    required_level: d.int_of("requiredLvl", 0)?,
                    exp: d.int_of("exp", 0)?,
                })
            })
            .collect::<io::Result<_>>()?;
        let log_cut = table(&extras("ItemLogCutDef.xml")?, |d| {
            Ok(LogCutDef {
                shaft_amount: d.int_of("shaftAmount", 0)?,
                shaft_level: d.int_of("shaftLvl", 0)?,
                shortbow_id: d.int_of("shortbowID", 0)?,
                shortbow_level: d.int_of("shortbowLvl", 0)?,
                shortbow_exp: d.int_of("shortbowExp", 0)?,
                longbow_id: d.int_of("longbowID", 0)?,
                longbow_level: d.int_of("longbowLvl", 0)?,
                longbow_exp: d.int_of("longbowExp", 0)?,
            })
        })?;
        let arrow_heads = table(&extras("ItemArrowHeadDef.xml")?, product("arrowID"))?;
        let bow_strings = table(&extras("ItemBowStringDef.xml")?, product("bowID"))?;
        let dart_tips = table(&extras("ItemDartTipDef.xml")?, product("dartID"))?;
        let unident_herbs = table(&extras("ItemUnIdentHerbDef.xml")?, |d| {
            Ok(ProductDef {
                product_id: d.int_of("newId", 0)?,
                required_level: d.int_of("requiredLvl", 0)?,
                exp: d.int_of("exp", 0)?,
            })
        })?;
        let affected_types = table(&extras("ItemAffectedTypes.xml")?, |arr| {
            arr.children_named("int").map(|i| parse_int(i.text())).collect()
        })?;
        let certers = table(&extras("NpcCerters.xml")?, |d| {
            let mut certs = Vec::new();
            if let Some(certs_el) = d.child("certs") {
                for c in certs_el.children_named("CertDef") {
                    certs.push(Cert {
                        name: c.text_of("name").map(str::to_string),
                        cert_id: c.int_of("certID", 0)?,
                        item_id: c.int_of("itemID", 0)?,
                        from_cert_opt: c.text_of("fromCertOpt").map(str::to_string),
                        to_cert_opt: c.text_of("toCertOpt").map(str::to_string),
                    });
                }
            }
            Ok(CerterDef { r#type: d.text_of("type").map(str::to_string), certs })
        })?;
        let harvesting = table(&extras("ObjectHarvesting.xml")?, |d| {
            Ok(HarvestingDef {
                required_level: d.int_of("requiredLvl", 0)?,
                produce_id: d.int_of("prodId", 0)?,
                exp: d.int_of("exp", 0)?,
                exhaust: d.int_of("exhaust", 0)?,
                respawn_time: d.int_of("respawnTime", 0)?,
            })
        })?;
        let runecraft = table(&extras("ObjectRunecraft.xml")?, |d| {
            Ok(RunecraftDef {
                required_level: d.int_of("requiredLvl", 0)?,
                rune_id: d.int_of("runeId", 0)?,
                rune_name: d.text_of("runeName").map(str::to_string),
                exp: d.int_of("exp", 0)?,
            })
        })?;
        let spells = spells
            .children_named("SpellDef")
            .enumerate()
            .map(|(id, d)| {
                Ok(SpellDef {
                    id: id as i32,
                    name: d.text_of("name").map(str::to_string),
                    required_level: d.int_of("reqLevel", 0)?,
                })
            })
            .collect::<io::Result<_>>()?;
        Ok(ExtraDefs {
            edible_heals,
            mining,
            fishing,
            cooking,
            perfect_cooking,
            smelting,
            smithing,
            woodcutting,
            firemaking,
            crafting,
            gems,
            herbs,
            herb_seconds,
            log_cut,
            arrow_heads,
            bow_strings,
            dart_tips,
            unident_herbs,
            affected_types,
            certers,
            harvesting,
            runecraft,
            spells,
        })
    }

    pub fn summary(&self) -> String {
        format!(
            "edible={} mining={} fishing={} cooking={} perfectCooking={} smelting={} smithing={} woodcutting={} \
             firemaking={} crafting={} gems={} herbs={} herbSeconds={} logCut={} arrowHeads={} bowStrings={} \
             dartTips={} unidentHerbs={} affectedTypes={} certers={} harvesting={} runecraft={} spells={}",
            self.edible_heals.len(),
            self.mining.len(),
            self.fishing.len(),
            self.cooking.len(),
            self.perfect_cooking.len(),
            self.smelting.len(),
            self.smithing.len(),
            self.woodcutting.len(),
            self.firemaking.len(),
            self.crafting.len(),
            self.gems.len(),
            self.herbs.len(),
            self.herb_seconds.len(),
            self.log_cut.len(),
            self.arrow_heads.len(),
            self.bow_strings.len(),
            self.dart_tips.len(),
            self.unident_herbs.len(),
            self.affected_types.len(),
            self.certers.len(),
            self.harvesting.len(),
            self.runecraft.len(),
            self.spells.len()
        )
    }
}

/// `ObjectTelePoints`: the scenery whose command moves a player, from `ObjectTelePoints.xml`.
pub mod object_tele_points {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
        pub command: String,
        pub dest_x: i32,
        pub dest_y: i32,
    }

    pub fn load(file: &Path) -> io::Result<Vec<Point>> {
        from(&XmlTree::parse_file(file)?)
    }

    pub fn from(root: &XmlTree) -> io::Result<Vec<Point>> {
        let mut out = Vec::new();
        for entry in root.children_named("entry") {
            let from = entry.child("Point");
            let to = entry.child("TelePoint");
            let command = to.and_then(|t| t.text_of("command")).or_else(|| entry.text_of("command"));
            let (Some(command), Some(from), Some(to)) = (command, from, to) else { continue };
            out.push(Point {
                x: from.int_of("x", 0)?,
                y: from.int_of("y", 0)?,
                command: command.to_string(),
                dest_x: to.int_of("x", 0)?,
                dest_y: to.int_of("y", 0)?,
            });
        }
        Ok(out)
    }
}
