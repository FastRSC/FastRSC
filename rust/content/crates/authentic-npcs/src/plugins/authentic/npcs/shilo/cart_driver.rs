// Translated from fastrsc/content/plugins/authentic/npcs/shilo/CartDriver.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npc_walk_from_player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CartDriver {
    me: Weak<CartDriver>,
}
impl CartDriver {
    pub const TRAVEL_CART_SHILO: i32 = 768;
    pub const TRAVEL_CART_BRIMHAVEN: i32 = 769;
    pub fn new(cx: &Cx) -> Result<Rc<CartDriver>> {
        Ok(Rc::new_cyclic(|me| CartDriver { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CartDriver> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn cart_ride_shilo(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            n,
            &["I am offering a cart ride to Brimhaven if you're interested!", "It will cost 500 Gold"],
        )
        .await?;
        let menu: i32 =
            multi_player_npc_bool_strs(cx, player, n, false, &["Yes, that sounds great!", "No thanks."]).await?;
        //do not send over
        if menu == 0 {
            say(cx, Some(player), n, &["Yes please, I'd like to go to Brimhaven!"]).await?;
            if ifheld(cx, player, ItemId::COINS.id(), 500)? {
                npcsay(cx, Some(player), n, &["Great!", "Just hop into the cart then and we'll go!"]).await?;
                // The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 500)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                mes(cx, &["You Hop into the cart and the driver urges the horses on."])?;
                delay(cx, 2).await?;
                player.teleport(cx, 468, 662)?;
                mes(cx, &["You take a taxing journey through the jungle to Brimhaven."])?;
                delay(cx, 2).await?;
                mes(cx, &["You feel fatigued from the journey, but at least"])?;
                delay(cx, 2).await?;
                mes(cx, &["you didn't have to walk all that distance."])?;
                delay(cx, 2).await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Sorry, but it looks as if you don't have enough money.",
                        "Come back and see me when you have enough for the ride.",
                    ],
                )
                .await?;
            }
        } else if menu == 1 {
            say(cx, Some(player), n, &["No thanks."]).await?;
            npcsay(cx, Some(player), n, &["Ok Bwana, let me know if you change your mind."]).await?;
        }
        Ok(())
    }
    pub async fn cart_ride_brimhaven(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        // only if player has completed Shilo Village
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
            npcsay(
                cx,
                Some(player),
                n,
                &["I am offering a cart ride to Shilo Village if you're interested!", "It will cost 500 Gold"],
            )
            .await?;
            let menu: i32 =
                multi_player_npc_bool_strs(cx, player, n, false, &["Yes, that sounds great!", "No thanks."]).await?;
            //do not send over
            if menu == 0 {
                say(cx, Some(player), n, &["Yes please, I'd like to go to Shilo Village!"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 500)? {
                    npcsay(cx, Some(player), n, &["Great!", "Just hop into the cart then and we'll go!"]).await?;
                    // The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
                    if player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 500)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    mes(cx, &["You Hop into the cart and the driver urges the horses on."])?;
                    delay(cx, 2).await?;
                    player.teleport(cx, 417, 855)?;
                    mes(cx, &["You take a taxing journey through the jungle to Shilo Village."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You feel fatigued from the journey, but at least"])?;
                    delay(cx, 2).await?;
                    mes(cx, &["you didn't have to walk all that distance."])?;
                    delay(cx, 2).await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Sorry, but it looks as if you don't have enough money.",
                            "Come back and see me when you have enough for the ride.",
                        ],
                    )
                    .await?;
                }
            } else if menu == 1 {
                say(cx, Some(player), n, &["No thanks."]).await?;
                npcsay(cx, Some(player), n, &["Ok Bwana, let me know if you change your mind."]).await?;
            }
        } else {
            npcsay(
                cx,
                Some(player),
                n,
                &[
                    "We used to run cart trips down to Shilo Village in south Karamja",
                    "Since the troubles we had",
                    "we've had to stop them though",
                    "too many people got killed",
                ],
            )
            .await?;
        }
        Ok(())
    }
}
impl OpLocTrigger for CartDriver {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == CartDriver::TRAVEL_CART_SHILO)
            || (obj.get_id(cx)? == CartDriver::TRAVEL_CART_BRIMHAVEN));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == CartDriver::TRAVEL_CART_SHILO {
                if fastrsc_java::string::equals_ignore_case(&command, "Board") {
                    player.message(cx, Some("This looks like a sturdy travelling cart."))?;
                    let driver: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::CART_DRIVER_SHILO.id(), 10)?;
                    if driver.is_some() {
                        nn(&driver)?.teleport(cx, player.get_x(cx)?, player.get_y(cx)?)?;
                        delay_none(cx).await?; // 1 tick.
                        npc_walk_from_player(cx, player, driver)?;
                        player.message(cx, Some("A nearby man walks over to you."))?;
                        self.cart_ride_shilo(cx, player, driver).await?;
                    } else {
                        player.message(cx, Some("The cart driver is currently busy."))?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "Look") {
                    player.message(cx, Some("A sturdy travelling cart built for long trips through jungle areas."))?;
                }
            } else if obj.get_id(cx)? == CartDriver::TRAVEL_CART_BRIMHAVEN {
                if fastrsc_java::string::equals_ignore_case(&command, "Board") {
                    player.message(cx, Some("This looks like a sturdy travelling cart."))?;
                    let driver: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::CART_DRIVER_BRIMHAVEN.id(), 10)?;
                    if driver.is_some() {
                        nn(&driver)?.teleport(cx, player.get_x(cx)?, player.get_y(cx)?)?;
                        delay_none(cx).await?; // 1 tick.
                        npc_walk_from_player(cx, player, driver)?;
                        player.message(cx, Some("A nearby man walks over to you."))?;
                        self.cart_ride_brimhaven(cx, player, driver).await?;
                    } else {
                        player.message(cx, Some("The cart driver is currently busy."))?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "Look") {
                    player.message(cx, Some("A sturdy travelling cart built for long trips through jungle areas."))?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for CartDriver {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::CART_DRIVER_SHILO.id()) || (n.get_id(cx)? == NpcId::CART_DRIVER_BRIMHAVEN.id())
        );
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::CART_DRIVER_SHILO.id() {
                say(cx, Some(player), Some(n), &["Hello!"]).await?;
                npcsay(cx, Some(player), Some(n), &["Hello Bwana!"]).await?;
                self.cart_ride_shilo(cx, player, Some(n)).await?;
            } else if n.get_id(cx)? == NpcId::CART_DRIVER_BRIMHAVEN.id() {
                say(cx, Some(player), Some(n), &["Hello!"]).await?;
                npcsay(cx, Some(player), Some(n), &["Hello Bwana!"]).await?;
                self.cart_ride_brimhaven(cx, player, Some(n)).await?;
            }
            Ok(())
        })
    }
}
