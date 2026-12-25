use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, LazyLock};

use super::{MutableQuests, QuestId, QuestPoints};

/// An account's quest stages, frozen; see [`QuestId`] for what a stage means.
#[derive(Clone, Debug)]
pub struct Quests {
    stages: HashMap<i32, i32>,
    quest_points: i32,
    quest_ids: BTreeSet<i32>,
}

static EMPTY: LazyLock<Arc<Quests>> = LazyLock::new(|| MutableQuests::new().snapshot());

impl Quests {
    /// A quest-point total the server has not sent yet.
    pub const UNTOLD: i32 = -1;

    /// `Quests.EMPTY`.
    pub fn empty() -> Arc<Quests> {
        EMPTY.clone()
    }

    pub(crate) fn new(stages: &HashMap<i32, i32>, server_quest_points: i32) -> Quests {
        let mut quests =
            Quests { stages: stages.clone(), quest_points: 0, quest_ids: stages.keys().copied().collect() };
        quests.quest_points = if server_quest_points != Quests::UNTOLD {
            server_quest_points
        } else {
            QuestPoints::total(|q| quests.stage(q))
        };
        quests
    }

    /// The ids of every quest a stage is known for, not started ones included; in ascending order, which no reader
    /// may rely on.
    pub fn quest_ids(&self) -> &BTreeSet<i32> {
        &self.quest_ids
    }

    /// The stage of `quest_id`; [`QuestId::STAGE_NOT_STARTED`] when none is known.
    pub fn stage(&self, quest_id: i32) -> i32 {
        self.stages.get(&quest_id).copied().unwrap_or(QuestId::STAGE_NOT_STARTED)
    }

    pub fn stage_of(&self, quest: QuestId) -> i32 {
        self.stage(quest.id())
    }

    pub fn complete(&self, quest_id: i32) -> bool {
        QuestId::is_completed(self.stage(quest_id))
    }

    pub fn complete_of(&self, quest: QuestId) -> bool {
        self.complete(quest.id())
    }

    /// The server's quest-point total, or until it has sent one, the total [`QuestPoints::total`] derives from the
    /// stages.
    pub fn quest_points(&self) -> i32 {
        self.quest_points
    }
}
