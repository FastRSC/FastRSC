// Translated from fastrsc/content/plugins/authentic/npcs/lumbridge/Hans.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Hans {
    me: Weak<Hans>,
}
impl Hans {
    pub fn new(cx: &Cx) -> Result<Rc<Hans>> {
        Ok(Rc::new_cyclic(|me| Hans { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Hans> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Hans {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::HANS.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Hello what are you doing here?"]).await?;
            let option: i32 = multi(
                cx,
                player,
                Some(n),
                &[
                    "I'm looking for whoever is in charge of this place",
                    "I have come to kill everyone in this castle",
                    "I don't know. I'm lost. Where am I?",
                ],
            )
            .await?;
            if option == 0 {
                npcsay(cx, Some(player), Some(n), &["Sorry, I don't know where he is right now"]).await?;
            } else if option == 1 {
                npcsay(cx, Some(player), Some(n), &["HELP HELP!"]).await?;
            } else if option == 2 {
                npcsay(cx, Some(player), Some(n), &["You are in Lumbridge Castle"]).await?;
            }
            Ok(())
        })
    }
}
