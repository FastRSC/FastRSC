// Translated from fastrsc/content/plugins/authentic/npcs/seers/Stankers.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Stankers {
    me: Weak<Stankers>,
}
impl Stankers {
    pub fn new(cx: &Cx) -> Result<Rc<Stankers>> {
        Ok(Rc::new_cyclic(|me| Stankers { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Stankers> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Stankers {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::STANKERS.id() {
                npcsay(cx, Some(player), Some(n), &["Hello bold adventurer"]).await?;
                let menu: i32 = multi(cx, player, Some(n), &["Are these your trucks?", "Hello Mr Stankers"]).await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Yes, I use them to transport coal over the river",
                            "I will let other people use them too",
                            "I'm a nice person like that",
                            "Just put coal in a truck and I'll move it down to my depot over the river",
                        ],
                    )
                    .await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["Would you like a poison chalice?"]).await?;
                    let sub_menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Yes please", "what's a poison chalice?", "no thankyou"],
                    )
                    .await?;
                    //do not send over
                    if sub_menu == 0 {
                        say(cx, Some(player), Some(n), &["Yes please"]).await?;
                        player.message(cx, Some("Stankers hands you a glass of strangely coloured liquid"))?;
                        give(cx, Some(player), ItemId::POISON_CHALICE.id(), 1)?;
                    } else if sub_menu == 1 {
                        say(cx, Some(player), Some(n), &["What's a poison chalice?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "It's an exciting drink I've invented",
                                "I don't know what it tastes like",
                                "I haven't tried it myself",
                            ],
                        )
                        .await?;
                    } else if sub_menu == 2 {
                        say(cx, Some(player), Some(n), &["No thankyou"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::STANKERS.id());
    }
}
