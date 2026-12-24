// Translated from fastrsc/content/plugins/authentic/npcs/falador/WaynesChains.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WaynesChains {
    me: Weak<WaynesChains>,
    pub shop: Field<Option<Shop>>,
}
impl WaynesChains {
    pub fn new(cx: &Cx) -> Result<Rc<WaynesChains>> {
        #[allow(unused_mut)]
        let mut this_shop: Option<Shop> = None;
        Ok(Rc::new_cyclic(|me| WaynesChains { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WaynesChains> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_world(&self, cx: &Cx, world: Option<World>) -> Result<Option<Shop>> {
        if self.shop.get().is_none() {
            self.shop.set(if (nn(&world)?.get_server(cx)?.get_config(cx)?.want_chain_legs(cx)?) {
                Some(Shop::new(
                    cx,
                    false,
                    25000,
                    100,
                    65,
                    1,
                    &[
                        Item::new_i32_i32(cx, ItemId::BRONZE_CHAIN_MAIL_LEGS.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::IRON_CHAIN_MAIL_LEGS.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::STEEL_CHAIN_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::BLACK_CHAIN_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::MITHRIL_CHAIN_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::ADAMANTITE_CHAIN_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::BRONZE_CHAIN_MAIL_BODY.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::IRON_CHAIN_MAIL_BODY.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::STEEL_CHAIN_MAIL_BODY.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::BLACK_CHAIN_MAIL_BODY.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::MITHRIL_CHAIN_MAIL_BODY.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::ADAMANTITE_CHAIN_MAIL_BODY.id(), 1)?,
                    ],
                )?)
            } else {
                Some(Shop::new(
                    cx,
                    false,
                    25000,
                    100,
                    65,
                    1,
                    &[
                        Item::new_i32_i32(cx, ItemId::BRONZE_CHAIN_MAIL_BODY.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::IRON_CHAIN_MAIL_BODY.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::STEEL_CHAIN_MAIL_BODY.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::BLACK_CHAIN_MAIL_BODY.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::MITHRIL_CHAIN_MAIL_BODY.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::ADAMANTITE_CHAIN_MAIL_BODY.id(), 1)?,
                    ],
                )?)
            });
        }
        return Ok(self.shop.get());
    }
}
impl AbstractShop for WaynesChains {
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
impl OpNpcTrigger for WaynesChains {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for WaynesChains {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::WAYNE.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::WAYNE.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Welcome to Wayne's chains", "Do you wanna buy or sell some chain mail?"],
                )
                .await?;
                let options: List<String> = List::new();
                options.add("Yes please".to_string());
                options.add("No thanks".to_string());
                if player.get_cache(cx)?.has_key(cx, Some("miniquest_dwarf_youth_rescue"))?
                    && (player.get_cache(cx)?.get_int(cx, "miniquest_dwarf_youth_rescue")? == 2)
                {
                    options.add("I need your help with a special armour".to_string());
                }
                let mut options_array: Arr<Option<String>> = Arr::filled(options.size(), None)?;
                options_array = options.to_array_into(&options_array).some();
                let option: i32 =
                    multi_player_npc_bool_strs(cx, player, Some(n), false, &options_array.to_vec()).await?; //do not send over
                if option == 0 {
                    say(cx, Some(player), Some(n), &["Yes Please"]).await?;
                    player.set_accessing_shop(cx, self.shop.get())?;
                    action_sender::show_shop(cx, Some(player), self.shop.get())?;
                } else if option == 1 {
                    say(cx, Some(player), Some(n), &["No thanks"]).await?;
                } else if option == 2 {
                    say(cx, Some(player), Some(n), &["I need your help with a special armor"]).await?;
                    npcsay(cx, Some(player), Some(n), &["special you say? how can I help?"]).await?;
                    say(cx, Some(player), Some(n), &["Gramat told me you can make dragon scale mail"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "ah yes. I am able, but it's very difficult",
                            "first, you need to bring me the materials",
                            "500 dragon metal chains",
                            "and 150 chipped dragon scales",
                        ],
                    )
                    .await?;
                    let mut has_chains: bool = false;
                    let mut has_scales: bool = false;
                    if player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, ItemId::CHIPPED_DRAGON_SCALE.id())?
                        >= 150
                    {
                        has_scales = true;
                        say(cx, Some(player), Some(n), &["i have the scales here"]).await?;
                    } else {
                        say(cx, Some(player), Some(n), &["i don't seem to have enough scales"]).await?;
                    }
                    if player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, ItemId::DRAGON_METAL_CHAIN.id())?
                        >= 500
                    {
                        has_chains = true;
                        say(cx, Some(player), Some(n), &["i have the chains here"]).await?;
                    } else {
                        say(cx, Some(player), Some(n), &["i don't seem to have enough chains"]).await?;
                    }
                    if has_chains && has_scales {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "great, you have the materials",
                                "for my time I also require compensation",
                                "how does 500,000 gold pieces sound",
                            ],
                        )
                        .await?;
                        let option2: i32 =
                            multi_player_npc_bool_strs(cx, player, Some(n), false, &["sounds fair", "no way"]).await?;
                        if option2 == 0 {
                            say(cx, Some(player), Some(n), &["sounds fair"]).await?;
                            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?
                                < 500000
                            {
                                say(cx, Some(player), Some(n), &["but I'm short at the moment"]).await?;
                                npcsay(cx, Some(player), Some(n), &["get the money and return to me"]).await?;
                                return Ok(());
                            }
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::CHIPPED_DRAGON_SCALE.id(), 150)?))?
                                > ((-1) as i64)
                            {
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::DRAGON_METAL_CHAIN.id(), 500)?))?
                                    > ((-1) as i64)
                                {
                                    if player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 500000)?))?
                                        > ((-1) as i64)
                                    {
                                        player.message(cx, Some("you hand over the materials and money"))?;
                                        delay(cx, 4).await?;
                                        player.message(cx, Some("Wayne flashes a smile"))?;
                                        delay(cx, 4).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "i happen to have one made already",
                                                "so there's no need for you to wait",
                                            ],
                                        )
                                        .await?;
                                        player.message(cx, Some("Wayne hands you a dragon scale mail"))?;
                                        give(cx, Some(player), ItemId::DRAGON_SCALE_MAIL.id(), 1)?;
                                        say(cx, Some(player), Some(n), &["thanks"]).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                Some(format!("my pleasure {}", player.get_username(cx)?)),
                                                Some("if you need my help again".to_string()),
                                                Some("i'm always open".to_string()),
                                            ],
                                        )
                                        .await?;
                                        player.message(
                                            cx,
                                            Some("Congratulations! You have received a dragon scale mail"),
                                        )?;
                                    }
                                }
                            }
                        } else if option2 == 1 {
                            say(cx, Some(player), Some(n), &["no way"]).await?;
                            npcsay(cx, Some(player), Some(n), &["suit yourself"]).await?;
                        }
                    } else {
                        npcsay(cx, Some(player), Some(n), &["if you're able to gather them", "come see me again"])
                            .await?;
                    }
                }
            }
            Ok(())
        })
    }
}
