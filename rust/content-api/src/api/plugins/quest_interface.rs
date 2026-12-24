use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.QuestInterface`.
pub trait QuestInterface {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32>;
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>>;
    fn get_quest_points(&self, cx: &Cx) -> Result<i32>;
    fn is_members(&self, cx: &Cx) -> Result<bool>;
    ///
    /// Runs inside {@code Player.sendQuestComplete} (Player.java:2770-2786), on the task of the plugin that completes
    /// the quest, so it takes that plugin's script (codemod {@code SCRIPTED_CORE}).
    ///
    fn handle_reward<'a>(&'a self, cx: &'a Cx, _player: Player) -> ScriptFuture<'a, ()>;
}
