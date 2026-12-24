// Translated from fastrsc/content/plugins/authentic/npcs/portsarim/WydinsGrocery.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WydinsGrocery {
    me: Weak<WydinsGrocery>,
    pub shop: Field<Option<Shop>>,
}
impl WydinsGrocery {
    pub fn new(cx: &Cx) -> Result<Rc<WydinsGrocery>> {
        #[allow(unused_mut)]
        let mut this_shop: Option<Shop> = None;
        Ok(Rc::new_cyclic(|me| WydinsGrocery { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WydinsGrocery> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_world(&self, cx: &Cx, world: Option<World>) -> Result<Option<Shop>> {
        if self.shop.get().is_none() {
            self.shop.set(if nn(&world)?.get_server(cx)?.get_config(cx)?.based_config_data(cx)? >= 28 {
                Some(Shop::new(
                    cx,
                    false,
                    12500,
                    100,
                    70,
                    1,
                    &[
                        Item::new_i32_i32(cx, ItemId::POT_OF_FLOUR.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::RAW_CHICKEN.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::CABBAGE.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::BANANA.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::REDBERRIES.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::BREAD.id(), 0)?,
                        Item::new_i32_i32(cx, ItemId::CHOCOLATE_BAR.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::CHEESE.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::TOMATO.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::POTATO.id(), 1)?,
                    ],
                )?)
            } else {
                Some(Shop::new(
                    cx,
                    false,
                    12500,
                    100,
                    70,
                    1,
                    &[
                        Item::new_i32_i32(cx, ItemId::POT_OF_FLOUR.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RAW_CHICKEN.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::CABBAGE.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::BANANA.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::REDBERRIES.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::BREAD.id(), 0)?,
                        Item::new_i32_i32(cx, ItemId::CHOCOLATE_BAR.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::CHEESE.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::TOMATO.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::POTATO.id(), 1)?,
                    ],
                )?)
            });
        }
        return Ok(self.shop.get());
    }
}
impl AbstractShop for WydinsGrocery {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![self.get_shop_world(cx, world)?,]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(self.shop.get());
    }
}
impl OpBoundTrigger for WydinsGrocery {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 47) && (obj.get_x(cx)? == 277)) && (obj.get_y(cx)? == 658));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == 47) && (obj.get_x(cx)? == 277)) && (obj.get_y(cx)? == 658) {
                let n: Option<Npc> = player.get_world(cx)?.get_npc_by_id(cx, NpcId::WYDIN.id())?;
                if n.is_some() && (!player.get_cache(cx)?.has_key(cx, Some("job_wydin"))?) {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["Heh you can't go in there", "Only employees of the grocery store can go in"],
                    )
                    .await?;
                    let option: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        n,
                        false,
                        &["Well can I get a job here?", "Sorry I didn't realise"],
                    )
                    .await?;
                    //do not send over
                    if option == 0 {
                        say(cx, Some(player), n, &["Can I get a job here?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Well you're keen I'll give you that",
                                "Ok I'll give you a go",
                                "Have you got your own apron?",
                            ],
                        )
                        .await?;
                        if player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::WHITE_APRON.id())?
                        {
                            say(cx, Some(player), n, &["Yes I have one right here"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Wow you are well prepared, you're hired",
                                    "Go through to the back and tidy up for me please",
                                ],
                            )
                            .await?;
                            player.get_cache(cx)?.store(cx, Some("job_wydin"), true)?;
                        } else {
                            say(cx, Some(player), n, &["No"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Well you can't work here unless you have an apron",
                                    "Health and safety regulations, you understand",
                                ],
                            )
                            .await?;
                        }
                    } else if option == 1 {
                        say(cx, Some(player), n, &["Sorry I didn't realise"]).await?;
                    }
                } else {
                    if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::WHITE_APRON.id())? {
                        npcsay(cx, Some(player), n, &["Can you put your apron on before going in there please"])
                            .await?;
                    } else {
                        if player.get_x(cx)? < 277 {
                            do_door(cx, obj, player)?;
                            player.teleport_i32_i32_bool(cx, 277, 658, false)?;
                        } else {
                            do_door(cx, obj, player)?;
                            player.teleport_i32_i32_bool(cx, 276, 658, false)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpNpcTrigger for WydinsGrocery {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for WydinsGrocery {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::WYDIN.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let new_store: bool = (player.get_cache(cx)?.has_key(cx, Some("job_wydin"))?
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PIRATES_TREASURE)? >= 2))
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PIRATES_TREASURE)? == (-1));
            let mut option: i32 = 0;
            if !new_store {
                npcsay(cx, Some(player), Some(n), &["Welcome to my foodstore", "Would you like to buy anything"])
                    .await?;
                option = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["yes please", "No thankyou", "what can you recommend?"],
                )
                .await?;
                //do not send over
                match option {
                    0 => {
                        say(cx, Some(player), Some(n), &["Yes please"]).await?;
                        player.set_accessing_shop(cx, self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                        action_sender::show_shop(
                            cx,
                            Some(player),
                            self.get_shop_world(cx, Some(player.get_world(cx)?))?,
                        )?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["What can you recommend?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["We have this really exotic fruit", "All the way from Karamja", "It's called a banana"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else {
                npcsay(cx, Some(player), Some(n), &["Is it nice and tidy round the back now"]).await?;
                option = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Yes, can I work out front now?",
                        "Yes, are you going to pay me yet?",
                        "No it's a complete mess",
                        "Can I buy something please?",
                    ],
                )
                .await?;
                //do not send over
                if option == 0 {
                    say(cx, Some(player), Some(n), &["Yes, can I work out front now?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["No I'm the one who works here"]).await?;
                } else if option == 1 {
                    say(cx, Some(player), Some(n), &["Yes, are you going to pay me yet?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Umm no not yet"]).await?;
                } else if option == 2 {
                    say(cx, Some(player), Some(n), &["No it's a complete mess"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Ah well, It'll give you something to do won't it"]).await?;
                } else if option == 3 {
                    say(cx, Some(player), Some(n), &["Can I buy something please"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Yes Ok"]).await?;
                    player.set_accessing_shop(cx, self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                    action_sender::show_shop(cx, Some(player), self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                }
            }
            Ok(())
        })
    }
}
