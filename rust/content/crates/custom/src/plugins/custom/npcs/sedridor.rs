// Translated from fastrsc/content/plugins/custom/npcs/Sedridor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::quests::free::peeling_the_onion::PeelingTheOnion;
use fastrsc_content_common::plugins::custom::quests::members::rune_mysteries::RuneMysteries;

pub struct Sedridor {
    me: Weak<Sedridor>,
}
impl Sedridor {
    pub fn new(cx: &Cx) -> Result<Rc<Sedridor>> {
        Ok(Rc::new_cyclic(|me| Sedridor { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Sedridor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_peeling_the_onion(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        if nn(&config(cx)?)?.want_custom_quests(cx)?
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?
                >= PeelingTheOnion::STATE_A_NEW_OGRE)
        {
            PeelingTheOnion::sedridor_dialogue(cx, player, npc).await?;
            return Ok(true);
        }
        if player.get_cache(cx)?.has_key(cx, Some("sedridor_post_kresh_quest_dialogue"))? {
            player.get_cache(cx)?.remove(cx, Some("sedridor_post_kresh_quest_dialogue"))?;
            PeelingTheOnion::sedridor_dialogue(cx, player, npc).await?;
            return Ok(true);
        }
        return Ok(false);
    }
}
impl OpNpcTrigger for Sedridor {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let sedridor: Option<Npc> = player.get_world(cx)?.get_npc(
                cx,
                npc.get_id(cx)?,
                player.get_x(cx)? - 2,
                player.get_x(cx)? + 2,
                player.get_y(cx)? - 2,
                player.get_y(cx)? + 2,
            )?;
            if sedridor.is_none() {
                return Ok(());
            }
            RuneMysteries::sedridor_dialog(cx, player, npc, 0).await?;
            Ok(())
        })
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, npc: Npc, command: String) -> Result<bool> {
        return Ok(((((npc.get_id(cx)? == NpcId::SEDRIDOR.id()) && player.get_config(cx)?.want_runecraft(cx)?)
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)?
                == fastrsc_content_api::api::constants::quests::QUEST_STAGE_COMPLETED))
            && fastrsc_java::string::equals_ignore_case(&command, "teleport")));
    }
}
impl TalkNpcTrigger for Sedridor {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if self.handle_peeling_the_onion(cx, player, npc).await? {
                return Ok(());
            }
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &["Welcome, adventurer, to the world-renowned Wizards' Tower", "How many I help you?"],
            )
            .await?;
            let menu: List<String> = List::new();
            // option 0
            menu.add("Nothing, thanks. I'm just looking around".to_string());
            // option 1
            if nn(&config(cx)?)?.want_runecraft(cx)?
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? == (-1))
            {
                menu.add("Teleport me to the rune stone mine".to_string());
            } else if nn(&config(cx)?)?.want_runecraft(cx)?
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? < 2)
            {
                menu.add("What are you doing down here?".to_string());
            } else {
                menu.add("Rune Mysteries".to_string());
            }
            // option 2
            let mut is_rune_mysteries: bool = true;
            if nn(&config(cx)?)?.want_runecraft(cx)?
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? == 1)
            {
                menu.add("I'm looking for the head wizard.".to_string());
            } else if nn(&config(cx)?)?.want_custom_quests(cx)? {
                is_rune_mysteries = false;
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)? {
                    PeelingTheOnion::STATE_NOT_BEGUN => {
                        if nn(&config(cx)?)?.want_runecraft(cx)?
                            && (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)?
                                == (-1))
                        {
                            menu.add("Do you have any other quests for me?".to_string());
                        } else {
                            menu.add("Do you have anything you need doing?".to_string());
                        }
                    }
                    PeelingTheOnion::STATE_STARTED_QUEST_WITH_KRESH => {
                        menu.add("Have you been sending people to bother an ogre?".to_string());
                    }
                    PeelingTheOnion::STATE_STARTED_QUEST_WITH_SEDRIDOR
                    | PeelingTheOnion::STATE_SEDRIDOR_SUGGESTED_YOU_VISIT_MAKE_OVER_MAGE => {
                        menu.add("What was I supposed to do again?".to_string());
                    }
                    PeelingTheOnion::STATE_STARTED_QUEST_WITH_SEDRIDOR_CONFRONTED_KRESH => {
                        menu.add("I've been to see the ogre".to_string());
                    }
                    PeelingTheOnion::STATE_PLAYER_CONSIDERS_OGRE => {
                        menu.add("I've reconsidered and I'm ready to become an ogre...".to_string());
                    }
                    _ => {
                        is_rune_mysteries = true;
                    }
                }
            }
            let choice: i32 = multi(cx, player, Some(npc), &menu.to_array().to_vec()).await?;
            if choice <= 0 {
                return Ok(());
            }
            if is_rune_mysteries || (choice == 1) {
                RuneMysteries::sedridor_dialog(cx, player, npc, choice).await?;
            } else {
                PeelingTheOnion::sedridor_dialogue(cx, player, npc).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::SEDRIDOR.id());
    }
}
