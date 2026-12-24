use crate::api::content::achievement::achievement::Achievement;
use crate::api::model::entity::entity::Entity;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.achievement.AchievementSystem`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AchievementSystem(pub Handle);
handle!(AchievementSystem);
impl AchievementSystem {
    pub fn get_available_quests_for_entity(self, cx: &Cx, _player: Player, _e: Entity) -> Result<List<Achievement>> {
        crate::eng::api::content::achievement::achievement_system::achievement_system_get_available_quests_for_entity(
            cx, self, _player, _e,
        )
    }
}
