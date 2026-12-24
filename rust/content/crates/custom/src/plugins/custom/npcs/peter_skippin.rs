// Translated from fastrsc/content/plugins/custom/npcs/PeterSkippin.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct PeterSkippin {
    me: Weak<PeterSkippin>,
}
impl PeterSkippin {
    pub fn new(cx: &Cx) -> Result<Rc<PeterSkippin>> {
        Ok(Rc::new_cyclic(|me| PeterSkippin { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PeterSkippin> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl KillNpcTrigger for PeterSkippin {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? != NpcId::PETER_SKIPPIN.id() {
                return Ok(());
            }
            // Peter Skippin is invincible
            npc.get_skills(cx)?.set_level(cx, skill::hits(cx)?.id(cx)?, nn(&npc.get_def(cx)?)?.get_hits(cx)?)?;
            npc.set_killed(cx, false)?;
            rune_script::npcsay(cx, &["I'm the most non-competitive", "So I win"]).await?;
            return Ok(());
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::PETER_SKIPPIN.id());
    }
}
impl TalkNpcTrigger for PeterSkippin {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? != NpcId::PETER_SKIPPIN.id() {
                return Ok(());
            }
            rune_script::npcsay(cx, &["Oh hey", "Welcome to RuneScape"]).await?;
            if rune_script::multi(cx, &["I'd like to skip the tutorial", "Thank you"]).await? != 0 {
                return Ok(());
            }
            rune_script::npcsay(cx, &["Ok"]).await?;
            if player.get_iron_man(cx)? == IronmanMode::Hardcore.id() {
                rune_script::npcsay(
                    cx,
                    &[
                        "You look like a pretty hardcore person",
                        "I'll let you handle skipping the tutorial on your own",
                        "You can either select the option from the Settings menu",
                        "Or type \"::skiptutorial\" in your chatbox",
                    ],
                )
                .await?;
            } else {
                rune_script::npcattack(cx)?;
                rune_script::say(cx, &["What are you doing?!"]).await?;
                rune_script::npcsay(cx, &["Sending you to Lumbridge", "Have fun kid"]).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::PETER_SKIPPIN.id());
    }
}
