// Translated from fastrsc/content/plugins/authentic/npcs/lostcity/FairyQueen.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FairyQueen {
    me: Weak<FairyQueen>,
}
impl FairyQueen {
    pub fn new(cx: &Cx) -> Result<Rc<FairyQueen>> {
        Ok(Rc::new_cyclic(|me| FairyQueen { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FairyQueen> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for FairyQueen {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FAIRY_QUEEN.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::FAIRY_QUEEN.id() {
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["How do crops and such survive down here?", "What's so good about this place?"],
                )
                .await?;
                if menu == 0 {
                    say(cx, Some(player), Some(n), &["Surely they need a bit of sunlight?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Clearly you come from a plane dependant on sunlight",
                            "Down here the plants grow in the aura of faerie",
                        ],
                    )
                    .await?;
                } else if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Zanaris is a meeting point of cultures",
                            "those from many worlds converge here to exchange knowledge and goods",
                        ],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
}
