//! `WorldProfile`: which world a data root describes, as its conf file sets it: the landscape revision, the locs
//! files, membership, the features that add locs, and its rules.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::defs::npc_locs::{Pos, Spawn};
use crate::error;
use crate::geometry::Point;
use crate::landscape::LandscapeSource;
use crate::server_conf::ServerConf;
use crate::server_properties::ServerProperties;
use crate::server_rules::ServerRules;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Feature {
    CustomLandscape,
    CustomSprites,
    FixedBrokenMechanics,
    DecoratedModRoom,
    Runecraft,
    Harvesting,
    CustomQuests,
    MissingGuildGreetings,
    WoodcuttingGuild,
    MiceToMeetYou,
    DeathIsland,
    OpenpkPoints,
    PkBots,
    PkMode,
    AuctionNpcs,
    IronmanNpcs,
    EstersBunnies,
    LumbridgeCarol,
    ArmyOfObscurity,
    ABoneToPick,
    CombatOdyssey,
    ArriveLumbridge,
    CustomQuestsLocs,
}

impl Feature {
    pub const ALL: [Feature; 23] = [
        Feature::CustomLandscape,
        Feature::CustomSprites,
        Feature::FixedBrokenMechanics,
        Feature::DecoratedModRoom,
        Feature::Runecraft,
        Feature::Harvesting,
        Feature::CustomQuests,
        Feature::MissingGuildGreetings,
        Feature::WoodcuttingGuild,
        Feature::MiceToMeetYou,
        Feature::DeathIsland,
        Feature::OpenpkPoints,
        Feature::PkBots,
        Feature::PkMode,
        Feature::AuctionNpcs,
        Feature::IronmanNpcs,
        Feature::EstersBunnies,
        Feature::LumbridgeCarol,
        Feature::ArmyOfObscurity,
        Feature::ABoneToPick,
        Feature::CombatOdyssey,
        Feature::ArriveLumbridge,
        Feature::CustomQuestsLocs,
    ];

    /// The conf key that turns the feature on; none for one derived from others.
    pub fn key(self) -> Option<&'static str> {
        Some(match self {
            Feature::CustomLandscape => "custom_landscape",
            Feature::CustomSprites => "custom_sprites",
            Feature::FixedBrokenMechanics => "want_fixed_broken_mechanics",
            Feature::DecoratedModRoom => "want_decorated_mod_room",
            Feature::Runecraft => "want_runecraft",
            Feature::Harvesting => "want_harvesting",
            Feature::CustomQuests => "want_custom_quests",
            Feature::MissingGuildGreetings => "want_missing_guild_greetings",
            Feature::WoodcuttingGuild => "want_woodcutting_guild",
            Feature::MiceToMeetYou => "mice_to_meet_you",
            Feature::DeathIsland => "death_island",
            Feature::OpenpkPoints => "want_openpk_points",
            Feature::PkBots => "want_pk_bots",
            Feature::PkMode => "uses_pk_mode",
            Feature::AuctionNpcs => "spawn_auction_npcs",
            Feature::IronmanNpcs => "spawn_iron_man_npcs",
            Feature::EstersBunnies => "esters_bunnies",
            Feature::LumbridgeCarol => "a_lumbridge_carol",
            Feature::ArmyOfObscurity => "army_of_obscurity",
            Feature::ABoneToPick => "a_bone_to_pick",
            Feature::CombatOdyssey => "want_combat_odyssey",
            Feature::ArriveLumbridge => "arrive_lumbridge",
            Feature::CustomQuestsLocs => return None,
        })
    }

    /// The Java constant's name (`Feature.name()`).
    pub fn java_name(self) -> &'static str {
        match self {
            Feature::CustomLandscape => "CUSTOM_LANDSCAPE",
            Feature::CustomSprites => "CUSTOM_SPRITES",
            Feature::FixedBrokenMechanics => "FIXED_BROKEN_MECHANICS",
            Feature::DecoratedModRoom => "DECORATED_MOD_ROOM",
            Feature::Runecraft => "RUNECRAFT",
            Feature::Harvesting => "HARVESTING",
            Feature::CustomQuests => "CUSTOM_QUESTS",
            Feature::MissingGuildGreetings => "MISSING_GUILD_GREETINGS",
            Feature::WoodcuttingGuild => "WOODCUTTING_GUILD",
            Feature::MiceToMeetYou => "MICE_TO_MEET_YOU",
            Feature::DeathIsland => "DEATH_ISLAND",
            Feature::OpenpkPoints => "OPENPK_POINTS",
            Feature::PkBots => "PK_BOTS",
            Feature::PkMode => "PK_MODE",
            Feature::AuctionNpcs => "AUCTION_NPCS",
            Feature::IronmanNpcs => "IRONMAN_NPCS",
            Feature::EstersBunnies => "ESTERS_BUNNIES",
            Feature::LumbridgeCarol => "LUMBRIDGE_CAROL",
            Feature::ArmyOfObscurity => "ARMY_OF_OBSCURITY",
            Feature::ABoneToPick => "A_BONE_TO_PICK",
            Feature::CombatOdyssey => "COMBAT_ODYSSEY",
            Feature::ArriveLumbridge => "ARRIVE_LUMBRIDGE",
            Feature::CustomQuestsLocs => "CUSTOM_QUESTS_LOCS",
        }
    }
}

const NPC_TRAMP: i32 = 28;
const NPC_DUKE_OF_LUMBRIDGE: i32 = 198;
const NPC_SHILOP: i32 = 715;
const NPC_MUM: i32 = 812;
const NPC_BUNNY: i32 = 814;
const NPC_DEATH: i32 = 817;
const NPC_PRAETERITUM: i32 = 830;
const NPC_PRAESENS: i32 = 831;
const NPC_FUTURUM: i32 = 832;
const NPC_ASH: i32 = 835;
/// ServerConfiguration.java:506 at df86308af.
const DEFAULT_VIEW_DISTANCE: i32 = 2;
/// ServerConfiguration.java:640 at df86308af.
const DEFAULT_RESPAWN: Point = Point::of(120, 648);
/// LoginPacketHandler.java:98 at df86308af.
const TUTORIAL_START: Point = Point::of(216, 744);
/// Java's `-Dopenrsc.world` and `$OPENRSC_WORLD`.
pub const WORLD_ENV: &str = "OPENRSC_WORLD";

#[derive(Clone, Debug, PartialEq)]
pub struct WorldProfile {
    name: String,
    db_name: String,
    based_map_data: i32,
    location_data: i32,
    member_world: bool,
    view_distance: i32,
    respawn: Point,
    rules: ServerRules,
    features: BTreeSet<Feature>,
}

pub struct Builder {
    name: String,
    db_name: Option<String>,
    based_map_data: i32,
    location_data: i32,
    member_world: bool,
    view_distance: i32,
    respawn: Point,
    rules: ServerRules,
    features: BTreeSet<Feature>,
}

impl Builder {
    pub fn db_name(mut self, db_name: &str) -> Builder {
        self.db_name = Some(db_name.to_string());
        self
    }

    pub fn based_map_data(mut self, rev: i32) -> Builder {
        self.based_map_data = rev;
        self
    }

    pub fn location_data(mut self, location_data: i32) -> Builder {
        self.location_data = location_data;
        self
    }

    pub fn member_world(mut self, member_world: bool) -> Builder {
        self.member_world = member_world;
        self
    }

    pub fn view_distance(mut self, grid_radius: i32) -> Builder {
        self.view_distance = grid_radius;
        self
    }

    pub fn respawn(mut self, respawn: Point) -> Builder {
        self.respawn = respawn;
        self
    }

    pub fn rules(mut self, rules: ServerRules) -> Builder {
        self.rules = rules;
        self
    }

    pub fn enable(mut self, features: &[Feature]) -> Builder {
        self.features.extend(features);
        self
    }

    pub fn build(self) -> WorldProfile {
        let db_name = self.db_name.unwrap_or_else(|| self.name.clone());
        WorldProfile::new(
            self.name,
            db_name,
            self.based_map_data,
            self.location_data,
            self.member_world,
            self.view_distance,
            self.respawn,
            self.rules,
            self.features,
        )
    }
}

impl WorldProfile {
    #[allow(clippy::too_many_arguments)]
    fn new(
        name: String,
        db_name: String,
        based_map_data: i32,
        location_data: i32,
        member_world: bool,
        view_distance: i32,
        respawn: Point,
        rules: ServerRules,
        mut features: BTreeSet<Feature>,
    ) -> WorldProfile {
        if location_data == 2 && features.contains(&Feature::CustomQuests) {
            features.insert(Feature::CustomQuestsLocs);
        } else {
            features.remove(&Feature::CustomQuestsLocs);
        }
        WorldProfile {
            name,
            db_name,
            based_map_data,
            location_data,
            member_world,
            view_distance,
            respawn,
            rules,
            features,
        }
    }

    pub fn builder(name: &str) -> Builder {
        Builder {
            name: name.to_string(),
            db_name: None,
            based_map_data: 64,
            location_data: 1,
            member_world: true,
            view_distance: DEFAULT_VIEW_DISTANCE,
            respawn: DEFAULT_RESPAWN,
            rules: ServerRules::server_defaults().clone(),
            features: BTreeSet::new(),
        }
    }

    /// The authentic world, uranium.
    pub fn authentic() -> &'static WorldProfile {
        static AUTHENTIC: OnceLock<WorldProfile> = OnceLock::new();
        AUTHENTIC.get_or_init(|| {
            WorldProfile::builder("uranium")
                .location_data(1)
                .enable(&[Feature::FixedBrokenMechanics])
                .rules(ServerRules::uranium().clone())
                .build()
        })
    }

    pub fn is_authentic(&self) -> bool {
        self == WorldProfile::authentic()
    }

    pub fn from_conf(conf: &ServerConf, world: &str) -> io::Result<WorldProfile> {
        let file = conf.server_dir()?.join(format!("{world}.conf"));
        if !file.exists() {
            return Err(error(format!("No server conf named '{world}' at {}", file.display())));
        }
        WorldProfile::from_conf_file(&file, &[])
    }

    /// The world `conf_file` sets, `overrides` (key, value) read before its lines, so winning.
    pub fn from_conf_file(conf_file: &Path, overrides: &[(&str, &str)]) -> io::Result<WorldProfile> {
        let text = std::fs::read_to_string(conf_file)?;
        let mut lines: Vec<String> = overrides.iter().map(|(k, v)| format!("{k}: {v}")).collect();
        lines.extend(fastrsc_java::string::lines(&text).into_iter().map(str::to_string));
        let props = ServerProperties::parse(&lines);
        let file_name = conf_file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let world = file_name.strip_suffix(".conf").unwrap_or(&file_name).to_string();
        let features = Feature::ALL.into_iter().filter(|f| f.key().is_some_and(|k| props.bool(k, false))).collect();
        Ok(WorldProfile::new(
            world,
            props.string("db_name").unwrap_or("preservation").to_string(),
            props.integer("based_map_data", 100),
            props.integer("location_data", 0),
            props.bool("member_world", true),
            props.integer("view_distance", DEFAULT_VIEW_DISTANCE),
            Point::of(
                props.integer("respawn_location_x", DEFAULT_RESPAWN.x),
                props.integer("respawn_location_y", DEFAULT_RESPAWN.y),
            ),
            ServerRules::from(&props),
            features,
        ))
    }

    /// The world `$OPENRSC_WORLD` names, else the authentic one.
    pub fn resolve(conf: &ServerConf) -> io::Result<WorldProfile> {
        match crate::landscape::setting(WORLD_ENV) {
            None => Ok(WorldProfile::authentic().clone()),
            Some(world) => WorldProfile::from_conf(conf, &world),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn db_name(&self) -> &str {
        &self.db_name
    }

    pub fn based_map_data(&self) -> i32 {
        self.based_map_data
    }

    pub fn location_data(&self) -> i32 {
        self.location_data
    }

    pub fn member_world(&self) -> bool {
        self.member_world
    }

    pub fn respawn(&self) -> Point {
        self.respawn
    }

    pub fn first_login(&self) -> Point {
        if self.has(Feature::ArriveLumbridge) { self.respawn } else { TUTORIAL_START }
    }

    pub fn rules(&self) -> &ServerRules {
        &self.rules
    }

    pub fn has(&self, feature: Feature) -> bool {
        self.features.contains(&feature)
    }

    pub fn features(&self) -> &BTreeSet<Feature> {
        &self.features
    }

    pub fn custom_sprites(&self) -> bool {
        self.has(Feature::CustomSprites)
    }

    pub fn view_distance(&self) -> i32 {
        self.view_distance
    }

    pub fn mob_range(&self) -> i32 {
        self.view_distance * 8 - 1
    }

    pub fn live_view_grid_radius(&self) -> i32 {
        self.view_distance.min(4)
    }

    pub fn absence_is_conclusive(tile_x: i32, tile_z: i32, obs_x: i32, obs_z: i32, grid_radius: i32) -> bool {
        ((tile_x >> 3) - (obs_x >> 3)).abs() <= grid_radius && ((tile_z >> 3) - (obs_z >> 3)).abs() <= grid_radius
    }

    pub fn open_landscape(&self, conf: &ServerConf) -> io::Result<LandscapeSource> {
        if !self.has(Feature::CustomLandscape) {
            return LandscapeSource::from_jag(&conf.data().join("maps"), self.based_map_data, self.member_world);
        }
        LandscapeSource::from_orsc(&conf.data().join(if self.member_world {
            "Custom_Landscape.orsc"
        } else {
            "F2PLandscape.orsc"
        }))
    }

    pub fn boundary_locs(&self, conf: &ServerConf) -> Vec<PathBuf> {
        let locs = conf.locs();
        let mut files = vec![locs.join(format!("BoundaryLocs{}.json", self.authentic_suffix()))];
        if self.location_data == 2 && (self.has(Feature::CustomQuests) || self.has(Feature::DeathIsland)) {
            files.push(locs.join("BoundaryLocsCustomQuest.json"));
        }
        existing(files)
    }

    pub fn scenery_locs(&self, conf: &ServerConf) -> Vec<PathBuf> {
        let locs = conf.locs();
        let mut files = vec![locs.join(format!("SceneryLocs{}.json", self.authentic_suffix()))];
        if self.location_data == 4 && self.has(Feature::OpenpkPoints) {
            files.push(locs.join("SceneryLocsOpenPk.json"));
        }
        if (self.location_data == 1 || self.location_data == 2) && self.has(Feature::FixedBrokenMechanics) {
            files.push(locs.join("SceneryLocsDiscontinued.json"));
        }
        if self.location_data == 2 {
            if self.has(Feature::DecoratedModRoom) {
                files.push(locs.join("SceneryLocsModRoom.json"));
            }
            if self.has(Feature::Runecraft) {
                files.push(locs.join("SceneryLocsRunecraft.json"));
            }
            if self.has(Feature::Harvesting) {
                files.push(locs.join("SceneryLocsHarvesting.json"));
            }
            if self.has(Feature::CustomQuests) {
                files.push(locs.join("SceneryLocsCustomQuest.json"));
                files.push(locs.join("SceneryLocsExpansion.json"));
            }
            if self.has(Feature::MiceToMeetYou) {
                files.push(locs.join("SceneryLocsMiceToMeetYou.json"));
            }
            if self.has(Feature::WoodcuttingGuild) {
                files.push(locs.join("SceneryLocsWoodcuttingGuild.json"));
            }
            files.push(locs.join("SceneryLocsOther.json"));
        }
        existing(files)
    }

    pub fn npc_locs(&self, conf: &ServerConf) -> Vec<PathBuf> {
        let locs = conf.locs();
        let mut files = vec![locs.join(format!("NpcLocs{}.json", self.authentic_suffix()))];
        if (self.location_data == 1 || self.location_data == 2) && self.has(Feature::FixedBrokenMechanics) {
            files.push(locs.join("NpcLocsDiscontinued.json"));
        }
        if self.location_data == 4 {
            if self.has(Feature::PkBots) {
                files.push(locs.join("NpcLocsPkBots.json"));
            }
            if self.has(Feature::OpenpkPoints) {
                files.push(locs.join("NpcLocsOpenPk.json"));
            }
        }
        if self.location_data == 2 {
            if self.has(Feature::DecoratedModRoom) {
                files.push(locs.join("NpcLocsModRoom.json"));
            }
            if self.has(Feature::AuctionNpcs) {
                files.push(locs.join("NpcLocsAuction.json"));
            }
            if self.has(Feature::IronmanNpcs) {
                files.push(locs.join("NpcLocsIronman.json"));
            }
            if self.has(Feature::Runecraft) {
                files.push(locs.join("NpcLocsRunecraft.json"));
            }
            if self.has(Feature::Harvesting) {
                files.push(locs.join("NpcLocsHarvesting.json"));
            }
            if self.has(Feature::CustomQuests) {
                files.push(locs.join("NpcLocsCustomQuest.json"));
            }
            files.push(locs.join("NpcLocsOther.json"));
        }
        existing(files)
    }

    pub fn ground_item_locs(&self, conf: &ServerConf) -> Vec<PathBuf> {
        let locs = conf.locs();
        let mut files = vec![locs.join(format!("GroundItems{}.json", self.authentic_suffix()))];
        if self.location_data == 2 {
            if self.has(Feature::Harvesting) {
                files.push(locs.join("GroundItemsHarvesting.json"));
            }
            if self.has(Feature::CustomQuests) {
                files.push(locs.join("GroundItemsCustomQuest.json"));
            }
        }
        if self.has(Feature::MiceToMeetYou) {
            files.push(locs.join("GroundItemsMiceToMeetYou.json"));
        }
        existing(files)
    }

    /// The spawns as the server places them: some custom-quest NPCs only with their events on.
    pub fn apply_npc_fixups(&self, spawns: Vec<Spawn>) -> Vec<Spawn> {
        if self.location_data != 2 || !self.has(Feature::CustomQuests) {
            return spawns;
        }
        let mut out = Vec::with_capacity(spawns.len());
        for s in spawns {
            let id = s.id;
            if !self.has(Feature::MiceToMeetYou) && id == NPC_DEATH && s.start.x < 600 {
                continue;
            }
            if !self.has(Feature::LumbridgeCarol) {
                if s.start.x == 320
                    && (id == NPC_DUKE_OF_LUMBRIDGE || id == NPC_MUM || id == NPC_TRAMP || id == NPC_SHILOP)
                {
                    continue;
                }
                if id == NPC_PRAETERITUM || id == NPC_PRAESENS || id == NPC_FUTURUM {
                    continue;
                }
            }
            if !self.has(Feature::ArmyOfObscurity) && id == NPC_ASH {
                continue;
            }
            if !self.has(Feature::EstersBunnies) && id == NPC_BUNNY {
                out.push(Spawn {
                    id,
                    start: Pos { x: 317, z: 1607 },
                    min: Pos { x: 314, z: 1603 },
                    max: Pos { x: 319, z: 1608 },
                });
                continue;
            }
            out.push(s);
        }
        out
    }

    /// WorldPopulator.java:53 at df86308af.
    fn authentic_suffix(&self) -> &'static str {
        match self.based_map_data {
            14 => "14",
            27 => "27",
            _ => "",
        }
    }
}

fn existing(files: Vec<PathBuf>) -> Vec<PathBuf> {
    files.into_iter().filter(|p| p.exists()).collect()
}
