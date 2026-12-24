use std::sync::OnceLock;

use fastrsc_java::{number, string};

use super::Quest;
use crate::config::ServerConfig;
use crate::error::WorldError;

/// The quests a world registers, in registration order: `World.getQuests()`. The quest list packet sends them in this
/// order (`ActionSender.java:1158-1178`), quest points are summed over them (`Player.java:1401-1410`), and
/// `World.getQuest` searches them (`World.java:352-359`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct QuestList {
    quests: Vec<Quest>,
}

/// Legends' Quest: a quest with a higher id is a custom one (`constants/Quests.java:53`).
pub(crate) const LEGENDS_QUEST: i32 = 49;

impl QuestList {
    pub fn new(quests: Vec<Quest>) -> QuestList {
        QuestList { quests }
    }

    pub fn quests(&self) -> &[Quest] {
        &self.quests
    }

    /// What `World.registerQuest` keeps of the quest plugins on a world of `config`.
    pub fn registered(config: &ServerConfig) -> Result<QuestList, WorldError> {
        QuestList::registered_of(QuestList::plugins(), config.custom.want_custom_quests)
    }

    pub(crate) fn registered_of(plugins: &[Quest], want_custom_quests: bool) -> Result<QuestList, WorldError> {
        let mut kept: Vec<Quest> = Vec::new();
        for quest in plugins {
            // The checks run before the custom-quest filter, and the id check sees only the quests kept so far
            // (World.java:701-715).
            if string::length(&quest.name) > 40 {
                return Err(WorldError::illegal_argument("Quest name cannot be longer then 40 characters"));
            }
            for k in &kept {
                if k.id == quest.id {
                    return Err(WorldError::illegal_argument("Quest ID must be unique"));
                }
            }
            if !want_custom_quests && quest.id > LEGENDS_QUEST {
                continue;
            }
            kept.push(quest.clone());
        }
        Ok(QuestList::new(kept))
    }

    /// Every quest plugin, custom quests among them, in load order: the names a page shows a stored stage under.
    /// They are every quest plugin of the reference's `plugins.jar`.
    pub fn plugins() -> &'static [Quest] {
        static PLUGINS: OnceLock<Vec<Quest>> = OnceLock::new();
        PLUGINS.get_or_init(|| QuestList::load("quest-plugins.tsv", crate::resource!("quests/quest-plugins.tsv")))
    }

    /// `World.getQuest`: the first quest with `id` (`World.java:352-359`).
    pub fn get(&self, id: i32) -> Result<&Quest, WorldError> {
        self.quests.iter().find(|quest| quest.id == id).ok_or_else(|| WorldError::illegal_argument("No quest found"))
    }

    /// Reads a table of id, name, members, quest points and plugin class, tab-separated; `#` starts a comment line.
    /// A table that is not one is the program's fault.
    pub(crate) fn load(resource: &str, text: &str) -> Vec<Quest> {
        let mut out = Vec::new();
        for line in string::lines(text) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() != 5 {
                panic!("{resource}: not five fields: {line}");
            }
            if f[2] != "true" && f[2] != "false" {
                panic!("{resource}: members is neither true nor false: {line}");
            }
            let int = |s: &str| number::parse_int(s, 10).unwrap_or_else(|_| panic!("{}", number::parse_message(s, 10)));
            out.push(Quest {
                id: int(f[0]),
                name: f[1].to_string(),
                members: f[2] == "true",
                quest_points: int(f[3]),
                plugin: f[4].to_string(),
            });
        }
        out
    }
}
