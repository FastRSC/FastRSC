// Translated from fastrsc/content/plugins/authentic/quests/members/digsite/DigsiteGuide.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DigsiteGuide {
    me: Weak<DigsiteGuide>,
}
impl DigsiteGuide {
    pub fn new(cx: &Cx) -> Result<Rc<DigsiteGuide>> {
        Ok(Rc::new_cyclic(|me| DigsiteGuide { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DigsiteGuide> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for DigsiteGuide {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::DIGSITE_GUIDE.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::DIGSITE_GUIDE.id() {
                say(cx, Some(player), Some(n), &["Hello, who are you ?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Hello, I am the panning guide", "I'm here to teach you how to pan for gold"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Excellent!"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Let me explain how panning works...",
                        "First You need a panning tray",
                        "Use the tray in the panning points in the water",
                        "Then examine your tray",
                        "If you find any gold, take it to the expert",
                        "Up in the museum storage facility",
                        "He will calculate it's value for you",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Okay thanks"]).await?;
            }
            Ok(())
        })
    }
}
