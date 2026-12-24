//! The location files `WorldPopulator` reads, in its order and with its edits
//! (`database/WorldPopulator.java:45-417`). A file that fails part-way keeps what it read before the failure, as
//! upstream catches and logs around each file; the failures are collected instead.

use std::path::{Path, PathBuf};

use super::{ItemLoc, NpcLoc, SceneryLoc};
use crate::config::ServerConfig;
use crate::defs::json_text;
use crate::error::WorldError;
use crate::org_json::{JSONArray, JSONObject};

const BUNNY: i32 = 814;
const DEATH: i32 = 817;
const DUKE_OF_LUMBRIDGE: i32 = 198;
const MUM: i32 = 812;
const TRAMP: i32 = 28;
const SHILOP: i32 = 715;
const PRAETERITUM: i32 = 830;
const PRAESENS: i32 = 831;
const FUTURUM: i32 = 832;
const ASH: i32 = 835;

/// The locations read, and what upstream would have logged reading them.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Locs {
    pub scenery: Vec<SceneryLoc>,
    pub npcs: Vec<NpcLoc>,
    pub items: Vec<ItemLoc>,
    pub problems: Vec<String>,
}

pub struct LocLoader<'a> {
    config_dir: PathBuf,
    config: &'a ServerConfig,
    objects: Vec<SceneryLoc>,
    npcs: Vec<NpcLoc>,
    items: Vec<ItemLoc>,
    problems: Vec<String>,
}

/// What stops the reading of one file: the exception as `Throwable.toString` gives it.
type Stopped = String;

fn stopped(e: impl std::fmt::Display) -> Stopped {
    e.to_string()
}

impl LocLoader<'_> {
    /// The locations under `config_dir` (upstream's `conf/server`) for `config`.
    pub fn load(config_dir: &Path, config: &ServerConfig) -> Locs {
        let mut l = LocLoader {
            config_dir: config_dir.to_path_buf(),
            config,
            objects: Vec::new(),
            npcs: Vec::new(),
            items: Vec::new(),
            problems: Vec::new(),
        };
        l.load_files();
        Locs { scenery: l.objects, npcs: l.npcs, items: l.items, problems: l.problems }
    }

    fn load_files(&mut self) {
        let suffix = match self.config.game.based_map_data {
            14 => "14",
            27 => "27",
            _ => "",
        };
        self.objects(&format!("BoundaryLocs{suffix}.json"), 1);
        self.objects(&format!("SceneryLocs{suffix}.json"), 0);
        self.custom_boundaries();
        self.custom_scenery();
        self.npcs(&format!("NpcLocs{suffix}.json"));
        self.custom_npcs();
        self.items(&format!("GroundItems{suffix}.json"));
        self.custom_items();
    }

    fn location_data(&self) -> i32 {
        self.config.game.location_data
    }

    fn custom_boundaries(&mut self) {
        if self.location_data() == 2 && (self.config.custom.want_custom_quests || self.config.events.death_island) {
            self.objects("BoundaryLocsCustomQuest.json", 1);
        }
    }

    fn custom_scenery(&mut self) {
        if self.location_data() == 4 && self.config.custom.want_openpk_points {
            self.objects("SceneryLocsOpenPk.json", 0);
        }
        if (self.location_data() == 1 || self.location_data() == 2) && self.config.game.want_fixed_broken_mechanics {
            self.objects("SceneryLocsDiscontinued.json", 0);
        }
        if self.location_data() == 2 {
            if self.config.game.want_decorated_mod_room {
                self.objects("SceneryLocsModRoom.json", 0);
            }
            if self.config.custom.want_runecraft {
                self.objects("SceneryLocsRunecraft.json", 0);
            }
            if self.config.custom.want_harvesting {
                self.objects("SceneryLocsHarvesting.json", 0);
            }
            if self.config.custom.want_custom_quests {
                self.objects("SceneryLocsCustomQuest.json", 0);
                self.objects("SceneryLocsExpansion.json", 0);
            }
            if self.config.events.mice_to_meet_you_event {
                self.objects("SceneryLocsMiceToMeetYou.json", 0);
            }
            if self.config.custom.want_woodcutting_guild {
                self.objects("SceneryLocsWoodcuttingGuild.json", 0);
            }
            self.objects("SceneryLocsOther.json", 0);
        }
    }

    fn custom_npcs(&mut self) {
        if (self.location_data() == 1 || self.location_data() == 2) && self.config.game.want_fixed_broken_mechanics {
            self.npcs("NpcLocsDiscontinued.json");
        }
        if self.location_data() == 4 {
            if self.config.custom.want_pk_bots {
                self.npcs("NpcLocsPkBots.json");
            }
            if self.config.custom.want_openpk_points {
                self.npcs("NpcLocsOpenPk.json");
            }
        }
        if self.location_data() == 2 {
            if self.config.game.want_decorated_mod_room {
                self.npcs("NpcLocsModRoom.json");
            }
            if self.config.custom.spawn_auction_npcs {
                self.npcs("NpcLocsAuction.json");
            }
            if self.config.custom.spawn_iron_man_npcs {
                self.npcs("NpcLocsIronman.json");
            }
            if self.config.custom.want_runecraft {
                self.npcs("NpcLocsRunecraft.json");
            }
            if self.config.custom.want_harvesting {
                self.npcs("NpcLocsHarvesting.json");
            }
            if self.config.custom.want_custom_quests {
                self.npcs("NpcLocsCustomQuest.json");
                // Every bunny read so far, authentic ones too, moves upstairs in Ester's house
                // (WorldPopulator.java:270-281).
                if !self.config.events.esters_bunnies_event {
                    for n in &mut self.npcs {
                        if n.id == BUNNY {
                            *n = NpcLoc {
                                id: n.id,
                                start_x: 317,
                                start_y: 1607,
                                min_x: 314,
                                max_x: 319,
                                min_y: 1603,
                                max_y: 1608,
                            };
                        }
                    }
                }
                if !self.config.events.mice_to_meet_you_event {
                    self.npcs.retain(|n| !(n.id == DEATH && n.start_x < 600));
                }
                if !self.config.events.a_lumbridge_carol {
                    self.npcs.retain(|n| {
                        !(n.start_x == 320
                            && (n.id == DUKE_OF_LUMBRIDGE || n.id == MUM || n.id == TRAMP || n.id == SHILOP))
                    });
                    self.npcs.retain(|n| n.id != PRAETERITUM);
                    self.npcs.retain(|n| n.id != PRAESENS);
                    self.npcs.retain(|n| n.id != FUTURUM);
                }
                if !self.config.events.army_of_obscurity {
                    self.npcs.retain(|n| n.id != ASH);
                }
            }
            self.npcs("NpcLocsOther.json");
        }
    }

    fn custom_items(&mut self) {
        if self.location_data() == 2 {
            if self.config.custom.want_harvesting {
                self.items("GroundItemsHarvesting.json");
            }
            if self.config.custom.want_custom_quests {
                self.items("GroundItemsCustomQuest.json");
            }
        }
        if self.config.events.mice_to_meet_you_event {
            self.items("GroundItemsMiceToMeetYou.json");
        }
    }

    /// The object a location file holds. Upstream decodes in the platform charset (`WorldPopulator.java:332`), UTF-8
    /// here, each malformed sequence replaced.
    fn object(&self, name: &str) -> Result<JSONObject, Stopped> {
        let file = self.config_dir.join("defs/locs").join(name);
        let bytes = std::fs::read(&file).map_err(|e| WorldError::file(&file, &e).to_string())?;
        json_text::object(&String::from_utf8_lossy(&bytes)).map_err(stopped)
    }

    fn objects(&mut self, name: &str, r#type: i32) {
        let object = self.object(name);
        let objects = &mut self.objects;
        let read = || -> Result<(), Stopped> {
            let object = object?;
            let locs = array(&object)?;
            for i in 0..locs.length() {
                let loc = locs.get_json_object(i).map_err(stopped)?;
                let id = loc.get_int("id").map_err(stopped)?;
                let pos = loc.get_json_object("pos").map_err(stopped)?;
                let x = pos.get_int("X").map_err(stopped)?;
                let y = pos.get_int("Y").map_err(stopped)?;
                let direction = loc.get_int("direction").map_err(stopped)?;
                objects.push(SceneryLoc { id, x, y, direction, r#type });
            }
            Ok(())
        };
        if let Err(e) = read() {
            self.problems.push(format!("{name}: {e}"));
        }
    }

    /// No two NPCs are kept off one start tile: upstream's check does nothing (`WorldPopulator.java:349-355`).
    fn npcs(&mut self, name: &str) {
        let object = self.object(name);
        let npcs = &mut self.npcs;
        let read = || -> Result<(), Stopped> {
            let object = object?;
            let locs = array(&object)?;
            for i in 0..locs.length() {
                let loc = locs.get_json_object(i).map_err(stopped)?;
                let id = loc.get_int("id").map_err(stopped)?;
                let start = loc.get_json_object("start").map_err(stopped)?;
                let start_x = start.get_int("X").map_err(stopped)?;
                let start_y = start.get_int("Y").map_err(stopped)?;
                let min = loc.get_json_object("min").map_err(stopped)?;
                let min_x = min.get_int("X").map_err(stopped)?;
                let min_y = min.get_int("Y").map_err(stopped)?;
                let max = loc.get_json_object("max").map_err(stopped)?;
                let max_x = max.get_int("X").map_err(stopped)?;
                let max_y = max.get_int("Y").map_err(stopped)?;
                npcs.push(NpcLoc { id, start_x, start_y, min_x, max_x, min_y, max_y });
            }
            Ok(())
        };
        if let Err(e) = read() {
            self.problems.push(format!("{name}: {e}"));
        }
    }

    fn items(&mut self, name: &str) {
        let object = self.object(name);
        let items = &mut self.items;
        let read = || -> Result<(), Stopped> {
            let object = object?;
            let locs = array(&object)?;
            for i in 0..locs.length() {
                let loc = locs.get_json_object(i).map_err(stopped)?;
                let id = loc.get_int("id").map_err(stopped)?;
                let pos = loc.get_json_object("pos").map_err(stopped)?;
                let x = pos.get_int("X").map_err(stopped)?;
                let y = pos.get_int("Y").map_err(stopped)?;
                let amount = loc.get_int("amount").map_err(stopped)?;
                let respawn_time = loc.get_int("respawn").map_err(stopped)?;
                let item = ItemLoc { id, x, y, amount, respawn_time };
                items.retain(|it| !(it.x == item.x && it.y == item.y));
                items.push(item);
            }
            Ok(())
        };
        if let Err(e) = read() {
            self.problems.push(format!("{name}: {e}"));
        }
    }
}

/// The array under the object's first key, in `JSONObject`'s own (hash) key order.
fn array(object: &JSONObject) -> Result<&JSONArray, Stopped> {
    let Some(names) = object.get_names() else {
        return Err("java.lang.NullPointerException: Cannot load from object array because the return value of \
                    \"org.json.JSONObject.getNames(org.json.JSONObject)\" is null"
            .to_string());
    };
    object.get_json_array(names[0]).map_err(stopped)
}
