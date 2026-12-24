// Translated from fastrsc/content/plugins/custom/npcs/Gardener.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Gardener {
    me: Weak<Gardener>,
    pub shop: Field<Option<Shop>>,
}
impl Gardener {
    pub fn new(cx: &Cx) -> Result<Rc<Gardener>> {
        #[allow(unused_mut)]
        let mut this_shop: Option<Shop> = Some(Shop::new(
            cx,
            false,
            3000,
            130,
            40,
            3,
            &[
                Item::new_i32_i32(cx, ItemId::FRUIT_PICKER.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::HAND_SHOVEL.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::HERB_CLIPPERS.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::WATERING_CAN.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::SOIL.id(), 1)?,
            ],
        )?);
        Ok(Rc::new_cyclic(|me| Gardener { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Gardener> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_world(&self, cx: &Cx, world: Option<World>) -> Result<Option<Shop>> {
        if self.shop.get().is_none() {
            self.shop.set(if (nn(&world)?.get_server(cx)?.get_config(cx)?.member_world(cx)?) {
                Some(Shop::new(
                    cx,
                    false,
                    3000,
                    130,
                    40,
                    3,
                    &[
                        Item::new_i32_i32(cx, ItemId::FRUIT_PICKER.id(), 10)?,
                        Item::new_i32_i32(cx, ItemId::HAND_SHOVEL.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::HERB_CLIPPERS.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::WATERING_CAN.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::SOIL.id(), 1)?,
                    ],
                )?)
            } else {
                Some(Shop::new(
                    cx,
                    false,
                    3000,
                    130,
                    40,
                    3,
                    &[
                        Item::new_i32_i32(cx, ItemId::FRUIT_PICKER.id(), 10)?,
                        Item::new_i32_i32(cx, ItemId::HAND_SHOVEL.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::WATERING_CAN.id(), 2)?,
                    ],
                )?)
            });
        }
        return Ok(self.shop.get());
    }
}
impl AbstractShop for Gardener {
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
impl OpNpcTrigger for Gardener {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let gardener: Option<Npc> = player.get_world(cx)?.get_npc(
                cx,
                n.get_id(cx)?,
                player.get_x(cx)? - 2,
                player.get_x(cx)? + 2,
                player.get_y(cx)? - 2,
                player.get_y(cx)? + 2,
            )?;
            if gardener.is_none() {
                return Ok(());
            }
            if fastrsc_java::string::equals_ignore_case(&command, "Trade") && nn(&config(cx)?)?.right_click_trade(cx)? {
                if !player.get_qol_opt_out(cx)? {
                    let shop: Option<Shop> = self.get_shop_world(cx, Some(player.get_world(cx)?))?;
                    player.set_accessing_shop(cx, shop)?;
                    action_sender::show_shop(cx, Some(player), shop)?;
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Right click trading is a QoL feature which you are opted out of."),
                    )?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Consider using an original RSC client so that you don't see the option."),
                    )?;
                }
            }
            Ok(())
        })
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::GARDENER.id()) && fastrsc_java::string::equals_ignore_case(&command, "Trade")
        );
    }
}
impl TalkNpcTrigger for Gardener {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Can I help you at all?"]).await?;
            let option: i32 = multi(
                cx,
                player,
                Some(n),
                &["Yes please. What are you selling?", "No thanks", "Do you have any tips on getting produce?"],
            )
            .await?;
            match option {
                0 => {
                    npcsay(cx, Some(player), Some(n), &["Take a look"]).await?;
                    player.set_accessing_shop(cx, self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                    action_sender::show_shop(cx, Some(player), self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                }
                2 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Certainly, is there anything in particular", "you might be wondering about?"],
                    )
                    .await?;
                    let sub_option: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Sometimes I damage the produce",
                            "How can I take care for a specific harvesting spot?",
                            "I don't seem to improve my harvesting skills on certain areas",
                        ],
                    )
                    .await?;
                    if sub_option == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You can get yield from fruit trees and allotments by hand",
                                "but you will get better results if you use a tool",
                                "such as fruit pickers or hand shovels",
                            ],
                        )
                        .await?;
                    } else if sub_option == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "While collecting you may weaken the spot",
                                "in such case you will know whether to soil or water it",
                                "and in doing so you may end up with extra produce",
                            ],
                        )
                        .await?;
                    } else if sub_option == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Some areas have magical soil and the allotment",
                                "never depletes",
                                "Others are drops mysterious forces have",
                                "left behind in synchronized harmony",
                                "and you simply pick up instead of harvest",
                            ],
                        )
                        .await?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GARDENER.id());
    }
}
