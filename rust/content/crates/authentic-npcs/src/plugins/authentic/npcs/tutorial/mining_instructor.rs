// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/MiningInstructor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MiningInstructor {
    me: Weak<MiningInstructor>,
}
impl MiningInstructor {
    pub fn new(cx: &Cx) -> Result<Rc<MiningInstructor>> {
        Ok(Rc::new_cyclic(|me| MiningInstructor { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MiningInstructor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for MiningInstructor {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 45)
            {
                say(cx, Some(player), Some(n), &["Good day to you"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "hello I'm a veteran miner!",
                        "I'm here to show you how to mine",
                        "If you want to quickly find out what is in a rock you can prospect it",
                        "right click on this rock here",
                        "And select prospect",
                    ],
                )
                .await?;
                player.get_cache(cx)?.set(cx, "tutorial", 49)?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 49)
            {
                say(cx, Some(player), Some(n), &["Hello again"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["You haven't prospected that rock yet", "Right click on it and select prospect"],
                )
                .await?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 50)
            {
                say(cx, Some(player), Some(n), &["There's tin ore in that rock"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Yes, thats what's in there",
                        "Ok you need to get that tin out of the rock",
                        "First of all you need a pick",
                        "And here we have a pick",
                    ],
                )
                .await?;
                mes(cx, &["The instructor somehow produces a large pickaxe from inside his jacket"])?;
                delay(cx, 3).await?;
                mes(cx, &["The instructor gives you the pickaxe"])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::BRONZE_PICKAXE.id(), 1)?; // Add a bronze pickaxe to the players inventory
                npcsay(cx, Some(player), Some(n), &["Now hit those rocks"]).await?;
                player.get_cache(cx)?.set(cx, "tutorial", 51)?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 51)
            {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_PICKAXE.id(), Some(false))? {
                    say(cx, Some(player), Some(n), &["I have lost my pickaxe"]).await?;
                    mes(cx, &["The instructor somehow produces a large pickaxe from inside his jacket"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The instructor gives you the pickaxe"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::BRONZE_PICKAXE.id(), 1)?; // Add a bronze pickaxe to the players inventory
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "to mine a rock just left click on it",
                        "If you have a pickaxe in your inventory you might get some ore",
                    ],
                )
                .await?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 52)
            {
                if player.get_cache(cx)?.get_int(cx, "tutorial")? == 52 {
                    npcsay(cx, Some(player), Some(n), &["very good"]).await?;
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "If at a later date you find a rock with copper ore",
                        "You can take the copper ore and tin ore to a furnace",
                        "use them on the furnace to make bronze bars",
                        "which you can then either sell",
                        "or use on anvils with a hammer",
                        "To make weapons",
                        "as your mining and smithing levels grow",
                        "you will be able to mine various exciting new metals",
                        "now go through the next door to speak to the bankers",
                    ],
                )
                .await?;
                if player.get_cache(cx)?.get_int(cx, "tutorial")? == 52 {
                    player.get_cache(cx)?.set(cx, "tutorial", 55)?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::MINING_INSTRUCTOR.id());
    }
}
/*
 * Tutorial island mining instructor
 */
