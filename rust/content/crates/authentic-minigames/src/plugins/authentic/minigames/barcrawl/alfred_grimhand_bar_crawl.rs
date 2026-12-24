// Translated from fastrsc/content/plugins/authentic/minigames/barcrawl/AlfredGrimhandBarCrawl.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_gate_player_game_object;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::mini_game_interface::MiniGameInterface;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct AlfredGrimhandBarCrawl {
    me: Weak<AlfredGrimhandBarCrawl>,
}
impl AlfredGrimhandBarCrawl {
    pub fn new(cx: &Cx) -> Result<Rc<AlfredGrimhandBarCrawl>> {
        Ok(Rc::new_cyclic(|me| AlfredGrimhandBarCrawl { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<AlfredGrimhandBarCrawl> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl MiniGameInterface for AlfredGrimhandBarCrawl {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::minigames::ALFRED_GRIMHANDS_BARCRAWL);
    }
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Alfred Grimhand's Barcrawl (members)".to_string()));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward(&self, cx: &Cx, player: Player) -> Result<()> {
        Ok(())
        //mini-quest complete handled already
    }
}
impl OpLocTrigger for AlfredGrimhandBarCrawl {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 311) && (obj.get_x(cx)? == 494));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 311) && (obj.get_x(cx)? == 494) {
                if player.get_cache(cx)?.has_key(cx, Some("barcrawl_completed"))? {
                    do_gate_player_game_object(cx, player, obj).await?;
                    return Ok(());
                }
                let barbarian: Option<Npc> =
                    player.get_world(cx)?.get_npc(cx, NpcId::BARBARIAN_GUARD.id(), 494, 500, 538, 550)?;
                if barbarian.is_some() {
                    nn(&barbarian)?.initialize_talk_script(cx, player)?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for AlfredGrimhandBarCrawl {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BARBARIAN_GUARD.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::BARBARIAN_GUARD.id() {
                if player.get_cache(cx)?.has_key(cx, Some("barcrawl_completed"))? {
                    npcsay(cx, Some(player), Some(n), &["Ello friend"]).await?;
                    return Ok(());
                }
                if player.get_cache(cx)?.has_key(cx, Some("barcrawl"))? {
                    npcsay(cx, Some(player), Some(n), &["So hows the barcrawl coming along?"]).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARCRAWL_CARD.id(), Some(false))? {
                        let third: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["I've lost my  barcrawl card", "Not to bad, my barcrawl card is in my bank now"],
                        )
                        .await?;
                        //do not send over
                        if third == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "What are you like?",
                                    "You're gonna have to start all over now",
                                    "Here you go, have another barcrawl card",
                                ],
                            )
                            .await?;
                            give(cx, Some(player), ItemId::BARCRAWL_CARD.id(), 1)?;
                            player.get_cache(cx)?.remove(cx, Some("barone"))?;
                            player.get_cache(cx)?.remove(cx, Some("bartwo"))?;
                            player.get_cache(cx)?.remove(cx, Some("barthree"))?;
                            player.get_cache(cx)?.remove(cx, Some("barfour"))?;
                            player.get_cache(cx)?.remove(cx, Some("barfive"))?;
                            player.get_cache(cx)?.remove(cx, Some("barsix"))?;
                        } else if third == 1 {
                            say(cx, Some(player), Some(n), &["Not to bad, my barcrawl card is in my bank now"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You need it with you when you are going on a barcrawl"],
                            )
                            .await?;
                        }
                        return Ok(());
                    } else if (((((player.get_cache(cx)?.has_key(cx, Some("barone"))?
                        && player.get_cache(cx)?.has_key(cx, Some("bartwo"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("barthree"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("barfour"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("barfive"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("barsix"))?)
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARCRAWL_CARD.id(), Some(false))?
                    {
                        say(cx, Some(player), Some(n), &["I think I jusht about done them all, but I losht count"])
                            .await?;
                        mes(cx, &["You give the card to the barbarian"])?;
                        delay(cx, 3).await?;
                        // The card may be gone by the end of the line, a deliberate deviation (design §2, U182).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BARCRAWL_CARD.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Yep that seems fine",
                                "I never learned to read, but you look like you've drunk plenty",
                                "You can come in now",
                            ],
                        )
                        .await?;
                        player.get_cache(cx)?.store(cx, Some("barcrawl_completed"), true)?;
                        //allows another completion of barcrawl if player had drop tricked
                        player.get_cache(cx)?.remove(cx, Some("barone"))?;
                        player.get_cache(cx)?.remove(cx, Some("bartwo"))?;
                        player.get_cache(cx)?.remove(cx, Some("barthree"))?;
                        player.get_cache(cx)?.remove(cx, Some("barfour"))?;
                        player.get_cache(cx)?.remove(cx, Some("barfive"))?;
                        player.get_cache(cx)?.remove(cx, Some("barsix"))?;
                        player.send_mini_game_complete(cx, self.get_mini_game_id(cx)?, None)?;
                    } else {
                        say(cx, Some(player), Some(n), &["I haven't finished it yet"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Well come back when you have, you lightweight"]).await?;
                    }
                    return Ok(());
                }
                npcsay(cx, Some(player), Some(n), &["Oi whaddya want?"]).await?;
                let first: i32 =
                    multi(cx, player, Some(n), &["I want to come through this gate", "I want some money"]).await?;
                if first == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Barbarians only", "Are you a barbarian?", "You don't look like one"],
                    )
                    .await?;
                    let second: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Hmm, yep you've got me there", "Looks can be deceiving, I am in fact a barbarian"],
                    )
                    .await?;
                    if second == 0 {
                        // NOTHING
                    } else if second == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "If you're a barbarian you need to be able to drink like one",
                                "We barbarians like a good drink",
                                "And I have the perfect challenge for you",
                                "The Alfred Grimhand barcrawl",
                                "First done by Alfred Grimhand",
                            ],
                        )
                        .await?;
                        mes(cx, &["The guard hands you a barcrawl card"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::BARCRAWL_CARD.id(), 1)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Take that card to each of the bars named on it",
                                "The bartenders all know what it means",
                                "We're kinda well known",
                                "They'll give you their strongest drink and sign your card",
                                "When you done all that, we'll be happy to let you in",
                            ],
                        )
                        .await?;
                        player.get_cache(cx)?.store(cx, Some("barcrawl"), true)?;
                    }
                } else if first == 1 {
                    npcsay(cx, Some(player), Some(n), &["Well do I look like a banker to you?"]).await?;
                }
            }
            Ok(())
        })
    }
}
