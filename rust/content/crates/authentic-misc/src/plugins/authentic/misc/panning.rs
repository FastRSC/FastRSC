// Translated from fastrsc/content/plugins/authentic/misc/Panning.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::lowestnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Panning {
    me: Weak<Panning>,
}
impl Panning {
    pub const PANNING_POINT: i32 = 1058;
    pub fn new(cx: &Cx) -> Result<Rc<Panning>> {
        Ok(Rc::new_cyclic(|me| Panning { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Panning> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_panning(&self, cx: &Cx, obj: GameObject, item: Item, player: Player) -> Result<bool> {
        if !player.get_cache(cx)?.has_key(cx, Some("unlocked_panning"))? {
            return Ok(false);
        }
        thinkbubble(cx, Some(Item::new(cx, ItemId::PANNING_TRAY.id())?))?;
        player.play_sound(cx, "mix")?;
        player.player_server_message(cx, MessageType::QUEST, Some("You scrape the tray along the bottom"))?;
        mes(cx, &["You swirl away the excess water"])?;
        delay(cx, 3).await?;
        thinkbubble(cx, Some(Item::new(cx, ItemId::PANNING_TRAY_FULL.id())?))?;
        player.player_server_message(cx, MessageType::QUEST, Some("You lift the full tray from the water"))?;
        // The tray may be gone by the end of the swirl, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PANNING_TRAY.id())?))? == ((-1) as i64) {
            return Ok(false);
        }
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new(cx, ItemId::PANNING_TRAY_FULL.id())?))?;
        player.inc_exp(cx, skill::mining(cx)?.id(cx)?, 20, true)?;
        return Ok(false);
    }
}
impl OpInvTrigger for Panning {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(((item.get_catalog_id(cx)? == ItemId::PANNING_TRAY.id())
            || (item.get_catalog_id(cx)? == ItemId::PANNING_TRAY_FULL.id()))
            || (item.get_catalog_id(cx)? == ItemId::PANNING_TRAY_GOLD_NUGGET.id()));
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::PANNING_TRAY.id() {
                player.player_server_message(cx, MessageType::QUEST, Some("You search the contents of the tray"))?;
                say(cx, Some(player), None, &["Err, why am I searching an empty tray ?"]).await?;
            } else if item.get_catalog_id(cx)? == ItemId::PANNING_TRAY_FULL.id() {
                mes(cx, &["You search the contents of the tray..."])?;
                delay(cx, 3).await?;
                let random_number: i32 = data_conversions::random(cx, 0, 100)?;
                let mut add_item: i32 = -1;
                let mut add_amount: i32 = 1;
                if random_number < 40 {
                    // 40%
                    add_item = -1;
                } else if random_number < 50 {
                    // 10%
                    add_item = ItemId::UNCUT_OPAL.id();
                } else if random_number < 60 {
                    // 10%
                    add_item = ItemId::UNCUT_JADE.id();
                } else if random_number < 70 {
                    // 10%
                    add_item = ItemId::COINS.id();
                    let random_coins: Arr<i32> = arr![1, 2, 5, 10,];
                    add_amount = random_coins.get(data_conversions::random(cx, 0, (random_coins.len() - 1))?)?;
                } else if random_number < 80 {
                    // 10%
                    add_item = ItemId::ROCK_SAMPLE_ORANGE.id();
                } else if random_number < 90 {
                    // 10%
                    add_item = ItemId::GOLD_NUGGETS.id();
                } else if random_number < 100 {
                    // 10%
                    add_item = ItemId::UNCUT_SAPPHIRE.id();
                }
                // The full tray may be gone by the end of the search, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PANNING_TRAY_FULL.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::PANNING_TRAY.id())?))?;
                if add_item != (-1) {
                    if add_item == ItemId::COINS.id() {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You find some coins within the mud"),
                        )?;
                    } else if add_item == ItemId::ROCK_SAMPLE_ORANGE.id() {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You find a rock sample covered in mud"),
                        )?;
                    } else if ((add_item == ItemId::UNCUT_OPAL.id()) || (add_item == ItemId::UNCUT_JADE.id()))
                        || (add_item == ItemId::UNCUT_SAPPHIRE.id())
                    {
                        player.player_server_message(cx, MessageType::QUEST, Some("You find a gem within the mud!"))?;
                    } else if add_item == ItemId::PANNING_TRAY_GOLD_NUGGET.id() {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You find some gold nuggets within the mud!"),
                        )?;
                    }
                    give(cx, Some(player), add_item, add_amount)?;
                } else {
                    player.player_server_message(cx, MessageType::QUEST, Some("The tray contains only plain mud"))?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::PANNING_TRAY_GOLD_NUGGET.id() {
                // The tray's removal is read, as a note's would fail; none can be, as the tray is not noteable (ItemDefinition.java:470),
                // a deliberate deviation (design §2, U179).
                if player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::PANNING_TRAY_GOLD_NUGGET.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::PANNING_TRAY.id())?))?;
                give(cx, Some(player), ItemId::GOLD_NUGGETS.id(), 1)?;
                player.message(cx, Some("You take the gold form the panning tray"))?;
                player.message(cx, Some("You have a handful of gold nuggets"))?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for Panning {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == Panning::PANNING_POINT);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == Panning::PANNING_POINT {
                player.message(cx, Some("If I had a panning tray I could pan here"))?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for Panning {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(obj.get_id(cx)? == Panning::PANNING_POINT);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == Panning::PANNING_POINT {
                if item.get_catalog_id(cx)? == ItemId::PANNING_TRAY.id() {
                    // a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 8 tiles, as the
                    // recordings show.
                    let guide: Option<Npc> = lowestnearvisnpc(cx, player, NpcId::DIGSITE_GUIDE.id(), 8)?;
                    if guide.is_some() {
                        // NOT SURE? if(p.getQuestStage(Quests.DIGSITE) < 2) {
                        if !player.get_cache(cx)?.has_key(cx, Some("unlocked_panning"))? {
                            npcsay(cx, Some(player), guide, &["Hey! you can't pan yet!"]).await?;
                            say(cx, Some(player), guide, &["Why not ?"]).await?;
                            npcsay(cx, Some(player), guide, &["We do not allow the uninvited to pan here"]).await?;
                            let menu: i32 =
                                multi(cx, player, guide, &["Okay, forget it", "So how do I become invited then ?"])
                                    .await?;
                            if menu == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    guide,
                                    &["You can of course use this place when you know what you are doing"],
                                )
                                .await?;
                            } else if menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    guide,
                                    &[
                                        "I'm not supposed to let people pan here",
                                        "Unless they have permission from the authorities first",
                                        "Mind you I could let you have a go...",
                                        "If you're willing to do me a favour",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), guide, &["What's that ?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    guide,
                                    &[
                                        "Well...to be honest...",
                                        "What I would really like...",
                                        "Is a nice cup of tea !",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), guide, &["Tea !?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    guide,
                                    &[
                                        "Absolutely, I'm parched !",
                                        "If you could bring me one of those...",
                                        "I would be more than willing to let you pan here",
                                    ],
                                )
                                .await?;
                            }
                        } else {
                            self.handle_panning(cx, obj, item, player).await?;
                        }
                    }
                } else if item.get_catalog_id(cx)? == ItemId::PANNING_TRAY_FULL.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("This panning tray already contains something"),
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::PANNING_TRAY_GOLD_NUGGET.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("This panning tray already contains gold"),
                    )?;
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for Panning {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::DIGSITE_GUIDE.id());
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::DIGSITE_GUIDE.id() {
                if item.get_catalog_id(cx)? == ItemId::PANNING_TRAY.id() {
                    player.message(cx, Some("You give the panning tray to the guide"))?;
                    npcsay(cx, Some(player), Some(npc), &["Yes, this is a panning tray..."]).await?;
                }
                if item.get_catalog_id(cx)? == ItemId::PANNING_TRAY_FULL.id() {
                    player.message(cx, Some("You give the full panning tray to the guide"))?;
                    npcsay(cx, Some(player), Some(npc), &["This is no good to me", "I don't deal with finds"]).await?;
                }
                if item.get_catalog_id(cx)? == ItemId::PANNING_TRAY_GOLD_NUGGET.id() {
                    player.message(cx, Some("You give the full panning tray to the guide"))?;
                    npcsay(cx, Some(player), Some(npc), &["I am afraid I don't deal with finds", "That's not my job"])
                        .await?;
                }
                if item.get_catalog_id(cx)? == ItemId::CUP_OF_TEA.id() {
                    if player.get_cache(cx)?.has_key(cx, Some("unlocked_panning"))? {
                        npcsay(cx, Some(player), Some(npc), &["No thanks, I've had enough!"]).await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Ah! Lovely!", "You can't beat a good cuppa...", "You're free to pan all you want"],
                        )
                        .await?;
                        say(cx, Some(player), Some(npc), &["Thanks"]).await?;
                        // The tea may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CUP_OF_TEA.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        player.get_cache(cx)?.store(cx, Some("unlocked_panning"), true)?;
                    }
                }
            }
            Ok(())
        })
    }
}
