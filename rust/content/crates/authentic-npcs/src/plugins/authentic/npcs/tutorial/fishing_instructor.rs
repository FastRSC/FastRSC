// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/FishingInstructor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FishingInstructor {
    me: Weak<FishingInstructor>,
}
impl FishingInstructor {
    pub fn new(cx: &Cx) -> Result<Rc<FishingInstructor>> {
        Ok(Rc::new_cyclic(|me| FishingInstructor { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FishingInstructor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for FishingInstructor {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 40)
            {
                say(cx, Some(player), Some(n), &["Hi are you here to tell me how to catch fish?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Yes that's right, you're a smart one",
                        "Fishing is a useful skill",
                        "You can sell high level fish for lots of money",
                        "Or of course you can cook it and eat it to heal yourself",
                        "Unfortunately you'll have to start off catching shrimps",
                        "Till your fishing level gets higher",
                        "you'll need this",
                    ],
                )
                .await?;
                player.message(cx, Some("the fishing instructor gives you a somewhat old looking net"))?;
                give(cx, Some(player), ItemId::NET.id(), 1)?; // Add a net to the players inventory
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Go catch some shrimp",
                        "left click on that sparkling piece of water",
                        "While you have the net in your inventory you might catch some fish",
                    ],
                )
                .await?;
                player.get_cache(cx)?.set(cx, "tutorial", 41)?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 41)
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Left click on that splashing sparkling water", "then you can catch some shrimp"],
                )
                .await?;
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::NET.id(), Some(false))? {
                    say(cx, Some(player), Some(n), &["I have lost my net"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Hmm a good fisherman doesn't lose his net", "Ah well heres another one"],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::NET.id(), 1)?;
                }
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 42)
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well done you can now continue with the tutorial",
                        "first You can cook the shrimps on my fire here if you like",
                    ],
                )
                .await?;
                player.get_cache(cx)?.set(cx, "tutorial", 45)?;
            } else {
                npcsay(cx, Some(player), Some(n), &["Go through the next door to continue with the tutorial now"])
                    .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FISHING_INSTRUCTOR.id());
    }
}
/*
 * Tutorial island fishing instructor
 */
