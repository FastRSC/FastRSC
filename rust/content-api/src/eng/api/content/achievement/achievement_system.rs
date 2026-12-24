//! `AchievementSystem` (content/achievement/AchievementSystem.java): no achievement is loaded, so none is available.

use crate::api::content::achievement::achievement::Achievement;
use crate::api::content::achievement::achievement_system::AchievementSystem;
use crate::api::model::entity::entity::Entity;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::fault::{Fault, Result};
use crate::lang::List;

/// `AchievementSystem.getAvailableQuestsForEntity` (AchievementSystem.java:48-82): a new, empty list.
pub fn achievement_system_get_available_quests_for_entity(
    _cx: &Cx,
    this: AchievementSystem,
    _player: Player,
    _e: Entity,
) -> Result<List<Achievement>> {
    if !handles::is(this.0, Tag::AchievementSystem) {
        return Err(Fault::null());
    }
    Ok(List::from_vec(Vec::new()))
}
