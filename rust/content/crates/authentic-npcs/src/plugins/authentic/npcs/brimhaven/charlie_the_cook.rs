// Translated from fastrsc/content/plugins/authentic/npcs/brimhaven/CharlieTheCook.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CharlieTheCook {
    me: Weak<CharlieTheCook>,
}
impl CharlieTheCook {
    pub fn new(cx: &Cx) -> Result<Rc<CharlieTheCook>> {
        Ok(Rc::new_cyclic(|me| CharlieTheCook { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CharlieTheCook> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn fellow_phoenix(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["Aha a fellow phoenix", "What brings you to Brimhaven?"]).await?;
        let menu2: i32 = multi(
            cx,
            player,
            Some(n),
            &["Sun, sand and the fresh sea air", "I want to steal Scarface Pete's candlesticks"],
        )
        .await?;
        if menu2 == 0 {
            npcsay(cx, Some(player), Some(n), &["Well they are some things we have here yes"]).await?;
        } else if menu2 == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Ah yes the candlesticks",
                    "Our progress hasn't been amazing on that front",
                    "Though we can help you a bit",
                    "The setting up of this restaurant is the start of things",
                    "We have a secret door out of the back of here",
                    "It leads through the back of Mr Olbor's garden",
                    "At the other side of Olbor's garden is an old side entrance",
                    "To Scarface Pete's mansion",
                    "It seems to have been blocked off from the rest of the mansion",
                    "We can't find a way through, we're sure it must be of some use though",
                ],
            )
            .await?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for CharlieTheCook {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::CHARLIE_THE_COOK.id() {
                npcsay(cx, Some(player), Some(n), &["Hey what are you doing round here"]).await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["I'm looking for a gherkin", "I'm a fellow member of the phoenix gang", "Just exploring"],
                )
                .await?;
                if menu == 0 {
                    self.fellow_phoenix(cx, player, n).await?;
                } else if menu == 1 {
                    self.fellow_phoenix(cx, player, n).await?;
                } else if menu == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["This kitchen isn't for exploring", "It's a private establishment, now get out"],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::CHARLIE_THE_COOK.id());
    }
}
