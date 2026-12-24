// Translated from fastrsc/content/plugins/authentic/npcs/barbarian/Barbarians.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Barbarians {
    me: Weak<Barbarians>,
}
impl Barbarians {
    pub fn new(cx: &Cx) -> Result<Rc<Barbarians>> {
        Ok(Rc::new_cyclic(|me| Barbarians { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Barbarians> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Barbarians {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::BARBARIAN.id()) || (n.get_id(cx)? == NpcId::GUNTHOR_THE_BRAVE.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["Hello"]).await?;
            let random_diag: i32 = data_conversions::random(cx, 0, 11)?;
            if random_diag == 0 {
                npcsay(cx, Some(player), Some(n), &["Go away", "This is our village"]).await?;
            } else if random_diag == 1 {
                npcsay(cx, Some(player), Some(n), &["Hello"]).await?;
            } else if random_diag == 2 {
                npcsay(cx, Some(player), Some(n), &["Wanna fight?"]).await?;
                n.start_combat(cx, Some(player.into()))?;
            } else if random_diag == 3 {
                npcsay(cx, Some(player), Some(n), &["Who are you?"]).await?;
                say(cx, Some(player), Some(n), &["I'm a bold adventurer"]).await?;
                npcsay(cx, Some(player), Some(n), &["You don't look very strong"]).await?;
            } else if random_diag == 4 {
                player.message(cx, Some("The barbarian grunts"))?;
            } else if random_diag == 5 {
                npcsay(cx, Some(player), Some(n), &["Good day, my dear fellow"]).await?;
            } else if random_diag == 6 {
                npcsay(cx, Some(player), Some(n), &["ug"]).await?;
            } else if random_diag == 7 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I'm a little busy right now", "We're getting ready for our next barbarian raid"],
                )
                .await?;
            } else if random_diag == 8 {
                npcsay(cx, Some(player), Some(n), &["Beer?"]).await?;
            } else if random_diag == 9 {
                player.message(cx, Some("The barbarian ignores you"))?;
            } else if random_diag == 10 {
                npcsay(cx, Some(player), Some(n), &["Grr"]).await?;
            } else if random_diag == 11 {
                npcsay(cx, Some(player), Some(n), &["Bones?"]).await?;
                player.message(cx, Some("The barbarian gives you some bones"))?;
                give(cx, Some(player), ItemId::BONES.id(), 1)?;
                say(cx, Some(player), Some(n), &["Err, thanks"]).await?;
            }
            Ok(())
        })
    }
}
