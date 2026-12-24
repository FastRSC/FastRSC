// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/QuestAdvisor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct QuestAdvisor {
    me: Weak<QuestAdvisor>,
}
impl QuestAdvisor {
    pub fn new(cx: &Cx) -> Result<Rc<QuestAdvisor>> {
        Ok(Rc::new_cyclic(|me| QuestAdvisor { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<QuestAdvisor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for QuestAdvisor {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Greetings traveller",
                    "If you're interested in a bit of adventure",
                    "I can recommend going on a good quest",
                    "There are many secrets to be unconvered",
                    "And wrongs to be set right",
                    "If you talk to the various characters in the game",
                    "Some of them will give you quests",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["What sort of quests are there to do?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "If you select the bar graph in the menu bar",
                    "And then select the quests tabs",
                    "You will see a list of quests",
                    "quests you have completed will show up in green",
                    "You can only do each quest once",
                ],
            )
            .await?;
            let menu: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Thank you for the advice", "Can you recommend any quests?"],
            )
            .await?;
            if menu == 0 {
                say(cx, Some(player), Some(n), &["thank you for the advice"]).await?;
                npcsay(cx, Some(player), Some(n), &["good questing traveller"]).await?;
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 65)
                {
                    player.get_cache(cx)?.set(cx, "tutorial", 65)?;
                }
            } else if menu == 1 {
                say(cx, Some(player), Some(n), &["Can you recommend any quests?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well I hear the cook in Lumbridge castle is having some problems",
                        "When you get to Lumbridge, go into the castle there",
                        "Find the cook and have a chat with him",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Okay thanks for the advice"]).await?;
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 65)
                {
                    player.get_cache(cx)?.set(cx, "tutorial", 65)?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::QUEST_ADVISOR.id());
    }
}
/*
 * Tutorial island quest advisor
 */
