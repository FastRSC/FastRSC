// Translated from fastrsc/content/plugins/authentic/npcs/yanille/ColonelRadick.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ColonelRadick {
    me: Weak<ColonelRadick>,
}
impl ColonelRadick {
    pub fn new(cx: &Cx) -> Result<Rc<ColonelRadick>> {
        Ok(Rc::new_cyclic(|me| ColonelRadick { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ColonelRadick> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for ColonelRadick {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::COLONEL_RADICK.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::COLONEL_RADICK.id() {
                npcsay(cx, Some(player), Some(n), &["Who goes there?", "friend or foe?"]).await?;
                let menu: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["Friend", "foe", "Why's this town so heavily defended?"],
                )
                .await?;
                //do not send over
                if menu == 0 {
                    say(cx, Some(player), Some(n), &["Friend"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Ok good to hear it"]).await?;
                } else if menu == 1 {
                    say(cx, Some(player), Some(n), &["Foe"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Oh righty"]).await?;
                    n.start_combat(cx, Some(player.into()))?;
                } else if menu == 2 {
                    say(cx, Some(player), Some(n), &["Why's this town so heavily defended?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Yanille is on the southwest border of Kandarin",
                            "Beyond here you go into the feldip hills",
                            "Which is major ogre teritory",
                            "Our job is to defend Yanille from the ogres",
                        ],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
}
