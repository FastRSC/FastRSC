// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/east/SilkMerchant.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SilkMerchant {
    me: Weak<SilkMerchant>,
}
impl SilkMerchant {
    pub fn new(cx: &Cx) -> Result<Rc<SilkMerchant>> {
        Ok(Rc::new_cyclic(|me| SilkMerchant { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SilkMerchant> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for SilkMerchant {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("silkStolen"))?
                && ((player.get_world(cx)?.wall_time(cx)? / 1000)
                    < (player.get_cache(cx)?.get_long(cx, "silkStolen")? + 1200))
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Do you really think I'm going to buy something",
                        "That you have just stolen from me",
                        "guards guards",
                    ],
                )
                .await?;
                let attacker: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GUARD_ARDOUGNE.id(), 5)?; // Guard
                if attacker.is_some() {
                    nn(&attacker)?.set_chasing(cx, Some(player))?;
                }
            } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SILK.id(), Some(false))? {
                say(cx, Some(player), Some(n), &["Hello I have some fine silk from Al Kharid to sell to you"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Ah I may be intersted in that", "What sort of price were you looking at per piece of silk?"],
                )
                .await?;
                let menu: i32 = multi(cx, player, Some(n), &["20 coins", "80 coins", "120 coins", "200 coins"]).await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Ok that suits me"]).await?;
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SILK.id())?))?
                        != ((-1) as i64)
                    {
                        give(cx, Some(player), ItemId::COINS.id(), 20)?;
                    }
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["80 coins that's a bit steep", "How about 40 coins"]).await?;
                    let reply2: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Ok 40 sounds good", "50 and that's my final price", "No that is not enough"],
                    )
                    .await?;
                    if reply2 == 0 {
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SILK.id())?))?
                            != ((-1) as i64)
                        {
                            give(cx, Some(player), ItemId::COINS.id(), 40)?;
                        }
                    } else if reply2 == 1 {
                        npcsay(cx, Some(player), Some(n), &["Done"]).await?;
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SILK.id())?))?
                            != ((-1) as i64)
                        {
                            give(cx, Some(player), ItemId::COINS.id(), 50)?;
                        }
                    }
                } else if menu == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["You'll never get that much for it", "I'll be generous and give you 50 for it"],
                    )
                    .await?;
                    let reply: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Ok I guess 50 will do", "I'll give it to you for 60", "No that is not enough"],
                    )
                    .await?;
                    if reply == 0 {
                        say(cx, Some(player), Some(n), &["Ok I guess 50 will do"]).await?;
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SILK.id())?))?
                            != ((-1) as i64)
                        {
                            give(cx, Some(player), ItemId::COINS.id(), 50)?;
                        }
                    } else if reply == 1 {
                        say(cx, Some(player), Some(n), &["I'll give it you for 60"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["You drive a hard bargain", "but I guess that will have to do"],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SILK.id())?))?
                            != ((-1) as i64)
                        {
                            give(cx, Some(player), ItemId::COINS.id(), 60)?;
                        }
                    } else if reply == 2 {
                        say(cx, Some(player), Some(n), &["No that is not enough"]).await?;
                    }
                } else if menu == 3 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Don't be ridiculous that is far to much", "You insult me with that price"],
                    )
                    .await?;
                }
            } else {
                npcsay(cx, Some(player), Some(n), &["I buy silk", "If you get any silk to sell bring it here"]).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SILK_MERCHANT.id());
    }
}
// WHEN STEALING AND CAUGHT BY A MERCHANT ("Hey thats mine");
// Delay player busy (3000); after stealing and Npc shout out to you.
