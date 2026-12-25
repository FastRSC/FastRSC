use std::collections::HashMap;
use std::sync::Arc;

use super::Quests;

/// Quest progress being written quest by quest; read it through [`MutableQuests::snapshot`]. Not thread-safe.
#[derive(Clone, Debug)]
pub struct MutableQuests {
    stages: HashMap<i32, i32>,
    quest_points: i32,
    snapshot: Option<Arc<Quests>>,
}

impl Default for MutableQuests {
    fn default() -> Self {
        MutableQuests::new()
    }
}

impl MutableQuests {
    pub fn new() -> MutableQuests {
        MutableQuests { stages: HashMap::new(), quest_points: Quests::UNTOLD, snapshot: None }
    }

    /// The current progress, frozen. The same instance is returned until the next change.
    pub fn snapshot(&mut self) -> Arc<Quests> {
        self.snapshot.get_or_insert_with(|| Arc::new(Quests::new(&self.stages, self.quest_points))).clone()
    }

    /// Records `quest_id` at `stage`, and answers whether that changed anything: false when the quest was already
    /// known at that stage.
    pub fn set_stage(&mut self, quest_id: i32, stage: i32) -> bool {
        if self.stages.get(&quest_id) == Some(&stage) {
            return false;
        }

        self.snapshot = None;
        self.stages.insert(quest_id, stage);
        true
    }

    /// Records the server's quest-point total; [`Quests::UNTOLD`] until it is known.
    pub fn set_quest_points(&mut self, quest_points: i32) {
        if self.quest_points == quest_points {
            return;
        }

        self.snapshot = None;
        self.quest_points = quest_points;
    }
}
