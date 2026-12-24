// Translated from fastrsc/content/plugins/authentic/npcs/alkharid/ShantayPassNpcs.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npc_yell;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::validatebankpin;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::misc::woodcutting_guild::WoodcuttingGuild;

/// The static fields of `ShantayPassNpcs` that are no constants, one set per world.
pub struct ShantayPassNpcsStatics {
    pub logger: Field<Logger>,
}
impl Statics for ShantayPassNpcsStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"ShantayPassNpcs".to_string())?;
        Ok(ShantayPassNpcsStatics { logger: Field::new(st_logger) })
    }
}
pub struct ShantayPassNpcs {
    me: Weak<ShantayPassNpcs>,
    //private static int SHANTAY_PASS = ItemId.SHANTAY_DESERT_PASS.id();
    pub shop: Field<Shop>,
    pub in_jail: Field<bool>,
}
impl ShantayPassNpcs {
    //private static int SHANTAY = NpcId.NpcId.SHANTAY.id().id();
    pub const BANK_CHEST: i32 = 942;
    pub const STONE_GATE: i32 = 916;
    pub fn new(cx: &Cx) -> Result<Rc<ShantayPassNpcs>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            10000,
            120,
            70,
            3,
            &[
                Item::new_i32_i32(cx, ItemId::JUG_OF_WATER.id(), 15)?,
                Item::new_i32_i32(cx, ItemId::BOWL_OF_WATER.id(), 15)?,
                Item::new_i32_i32(cx, ItemId::BUCKET_OF_WATER.id(), 15)?,
                Item::new_i32_i32(cx, ItemId::EMPTY_WATER_SKIN.id(), 15)?,
                Item::new_i32_i32(cx, ItemId::FULL_WATER_SKIN.id(), 15)?,
                Item::new_i32_i32(cx, ItemId::DESERT_ROBE.id(), 15)?,
                Item::new_i32_i32(cx, ItemId::DESERT_SHIRT.id(), 15)?,
                Item::new_i32_i32(cx, ItemId::DESERT_BOOTS.id(), 15)?,
                Item::new_i32_i32(cx, ItemId::TINDERBOX.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::CHISEL.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::HAMMER.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_BAR.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::FEATHER.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::SHANTAY_DESERT_PASS.id(), 20)?,
                Item::new_i32_i32(cx, ItemId::KNIFE.id(), 20)?,
            ],
        )?;
        #[allow(unused_mut)]
        let mut this_in_jail: bool = false;
        Ok(Rc::new_cyclic(|me| ShantayPassNpcs {
            me: me.clone(),
            shop: Field::new(this_shop),
            in_jail: Field::new(this_in_jail),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ShantayPassNpcs> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn send_to_port_sarim(&self, cx: &Cx, player: Player, n: Npc, path: i32) -> Result<()> {
        if path == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "You are to be transported to a maximum security prison in Port Sarim.",
                    "I hope you've learnt an important lesson from this.",
                ],
            )
            .await?;
        } else if path == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Very well, I grow tired of you, you'll be taken to a new jail in Port Sarim."],
            )
            .await?;
        }
        player.teleport_i32_i32_bool(cx, 281, 665, false)?;
        player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
        Ok(())
    }
}
impl AbstractShop for ShantayPassNpcs {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpLocTrigger for ShantayPassNpcs {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        if (obj.get_id(cx)? == ShantayPassNpcs::BANK_CHEST)
            || ((obj.get_id(cx)? == ShantayPassNpcs::STONE_GATE) && (player.get_y(cx)? < 735))
        {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // F2P cannot use bank or interact with Stone Gate.
            if !player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)? {
                player.message(cx, Some("you must be on a members' world to do that"))?;
                return Ok(());
            }
            if obj.get_id(cx)? == ShantayPassNpcs::BANK_CHEST {
                if player.is_iron_man(cx, 2)? {
                    player.message(cx, Some("As an Ultimate Ironman, you cannot use the bank."))?;
                    return Ok(());
                }
                if (obj.get_x(cx)? == 58) && (obj.get_y(cx)? == 731) {
                    mes(cx, &["This chest is used by Shantay and his men."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["They can put things in and out of storage for you."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You open the bank."])?;
                    delay(cx, 2).await?;
                } else if (nn(&config(cx)?)?.want_woodcutting_guild(cx)? && (obj.get_x(cx)? == 556))
                    && (obj.get_y(cx)? == 455)
                {
                    if rune_script::ifnearnpc(cx, NpcId::MCGRUBOR.id())? {
                        WoodcuttingGuild::mc_grubor_dialogue(cx, player).await?;
                    } else {
                        mes(cx, &["I should talk to McGrubor before I use his bank chest"])?;
                    }
                    return Ok(());
                }
                if validatebankpin(cx, player, None).await? {
                    player.set_accessing_bank(cx, true)?;
                    action_sender::show_bank(cx, player)?;
                }
            }
            if (obj.get_id(cx)? == ShantayPassNpcs::STONE_GATE) && (player.get_y(cx)? < 735) {
                if command == "go through" {
                    let mut menu: i32 = 0;
                    if !player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::A_FREE_SHANTAY_DISCLAIMER.id(),
                        Some(false),
                    )? {
                        mes(cx, &["There is a large poster on the wall near the gateway. It reads.."])?;
                        delay(cx, 3).await?;
                        mes(
                            cx,
                            &["@gre@The Desert is a VERY Dangerous place...do not enter if you are scared of dying."],
                        )?;
                        delay(cx, 3).await?;
                        mes(cx, &["@gre@Beware of high temperatures, sand storms, robbers, and slavers..."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@gre@No responsibility is taken by Shantay "])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@gre@If anything bad should happen to you in any circumstances whatsoever."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["That seems pretty scary! Are you sure you want to go through?"])?;
                        delay(cx, 3).await?;
                        menu = multi_player_strs(
                            cx,
                            player,
                            &["Yeah, that poster doesn't scare me!", "No, I'm having serious second thoughts now."],
                        )
                        .await?;
                    } else {
                        mes(cx, &["A poster on the wall says exactly the same as the disclaimer."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Are you sure you want to go through?"])?;
                        delay(cx, 3).await?;
                        menu = multi_player_strs(
                            cx,
                            player,
                            &["Yeah, I'm not scared!", "No, I'm having serious second thoughts now."],
                        )
                        .await?;
                    }
                    let shantay_guard: Option<Npc> =
                        ifnearvisnpc(cx, Some(player), NpcId::SHANTAY_PASS_GUARD_STANDING.id(), 5)?;
                    if menu == 0 {
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SHANTAY_DESERT_PASS.id(),
                            Some(false),
                        )? {
                            mes(cx, &["A guard stops you on your way out of the gate..."])?;
                            delay(cx, 3).await?;
                            if shantay_guard.is_some() {
                                npcsay(
                                    cx,
                                    Some(player),
                                    shantay_guard,
                                    &[
                                        "You need a Shantay pass to get through this gate.",
                                        "See Shantay, he will sell you one for a very reasonable price.",
                                    ],
                                )
                                .await?;
                            } else {
                                player.message(cx, Some("Shantay guard seem to be busy at the moment."))?;
                            }
                        } else {
                            if shantay_guard.is_some() {
                                npcsay(
                                    cx,
                                    Some(player),
                                    shantay_guard,
                                    &["Can I see your Shantay Desert Pass please."],
                                )
                                .await?;
                                player.message(cx, Some("You hand over a Shantay Pass."))?;
                                // The pass may be gone by the end of the guard's line, a deliberate deviation (design §2, U179).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::SHANTAY_DESERT_PASS.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                say(cx, Some(player), shantay_guard, &["Sure, here you go!"]).await?;
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::A_FREE_SHANTAY_DISCLAIMER.id(),
                                    Some(false),
                                )? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        shantay_guard,
                                        &[
                                            "Here, have a disclaimer...",
                                            "It means that Shantay isn't responsible if you die in the desert.",
                                        ],
                                    )
                                    .await?;
                                    player.message(cx, Some("The guard gives you a disclaimer."))?;
                                    give(cx, Some(player), ItemId::A_FREE_SHANTAY_DISCLAIMER.id(), 1)?;
                                }
                                player.message(cx, Some("you go through the gate"))?;
                                player.teleport(cx, 62, 735)?;
                            } else {
                                player.message(cx, Some("Shantay guard seem to be busy at the moment."))?;
                            }
                        }
                    } else if menu == 1 {
                        mes(cx, &["You decide that your visit to the desert can be postponed.."])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("Perhaps indefinitely!"))?;
                    }
                } else if command == "look" {
                    mes(cx, &["You look at the huge Stone Gate."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["On the gate is a large poster, it reads."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@gre@The Desert is a VERY Dangerous place...do not enter if you are scared of dying."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@gre@Beware of high temperatures, sand storms, robbers, and slavers..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@gre@No responsibility is taken by Shantay "])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@gre@If anything bad should happen to you in any circumstances whatsoever."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Despite this warning lots of people seem to pass through the gate."])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
}
impl OpNpcTrigger for ShantayPassNpcs {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TakeObjTrigger for ShantayPassNpcs {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(i.get_id(cx)? == ItemId::A_FREE_SHANTAY_DISCLAIMER.id());
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::A_FREE_SHANTAY_DISCLAIMER.id() {
                player.message(cx, Some("This looks very important indeed, would you like to read it now?"))?;
                give(cx, Some(player), ItemId::A_FREE_SHANTAY_DISCLAIMER.id(), 1)?;
                i.remove(cx)?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, I'll read it now!", "No thanks, it'll keep!"]).await?;
                if menu == 0 {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "@red@*** Shantay Disclaimer***% %@gre@The Desert is a VERY Dangerous place.% %@red@Do not enter if you're scared of dying.% %@gre@Beware of high temperatures, sand storms, and slavers% %@red@No responsibility is taken by Shantay% %@gre@If anything bad happens to you under any circumstances.",
                        true,
                    )?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide not to read the disclaimer."))?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for ShantayPassNpcs {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Shantay NPCs should not be interactable in F2P.
            if (!player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)?)
                && nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, n.get_id(cx)?)?)?
                    .is_members(cx)?
            {
                // Do nothing, since NpcTalkTo.java will send a message about members world.
                return Ok(());
            }
            if n.get_id(cx)? == NpcId::SHANTAY_PASS_GUARD_STANDING.id() {
                npcsay(cx, Some(player), Some(n), &["Hello there!", "What can I do for you?"]).await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["I'd like to go into the desert please.", "Nothing thanks."]).await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Of course!"]).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SHANTAY_DESERT_PASS.id(),
                        Some(false),
                    )? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You'll need a Shantay pass to go through the gate into the desert.",
                                "See Shantay, he'll sell you one for a very reasonable price.",
                            ],
                        )
                        .await?;
                    } else {
                        let mut menus: i32 = 0;
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::A_FREE_SHANTAY_DISCLAIMER.id(),
                            Some(false),
                        )? {
                            mes(cx, &["There is a large poster on the wall near the gateway. It reads.."])?;
                            delay(cx, 3).await?;
                            mes(
                                cx,
                                &[
                                    "@gre@The Desert is a VERY Dangerous place...do not enter if you are scared of dying.",
                                ],
                            )?;
                            delay(cx, 3).await?;
                            mes(cx, &["@gre@Beware of high temperatures, sand storms, robbers, and slavers..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@gre@No responsibility is taken by Shantay "])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@gre@If anything bad should happen to you in any circumstances whatsoever."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["That seems pretty scary! Are you sure you want to go through?"])?;
                            delay(cx, 3).await?;
                            menus = multi_player_strs(
                                cx,
                                player,
                                &["Yeah, that poster doesn't scare me!", "No, I'm having serious second thoughts now."],
                            )
                            .await?;
                        } else {
                            mes(cx, &["A poster on the wall says exactly the same as the disclaimer."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Are you sure you want to go through?"])?;
                            delay(cx, 3).await?;
                            menus = multi_player_strs(
                                cx,
                                player,
                                &["Yeah, I'm not scared!", "No, I'm having serious second thoughts now."],
                            )
                            .await?;
                        }
                        if menus == 0 {
                            let npc: Option<Npc> = addnpc_world_i32_i32_i32(
                                cx,
                                n.get_world(cx)?,
                                NpcId::SHANTAY_PASS_GUARD_STANDING.id(),
                                63,
                                731,
                            )?;
                            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                cx,
                                Some(
                                    SingleEvent::new_with(
                                        cx,
                                        player.get_world(cx)?,
                                        None,
                                        nn(&config(cx)?)?.game_tick(cx)? * 50,
                                        "Shantay Pass Talk Delay",
                                        Rc::new(ShantayPassNpcsAnon1 {
                                            outer: self.rc(),
                                            player: player.clone(),
                                            npc: npc.clone(),
                                        }),
                                    )?
                                    .into(),
                                ),
                            )?;
                            delay(cx, 2).await?;
                            npcsay(cx, Some(player), npc, &["Can I see your Shantay Desert Pass please."]).await?;
                            player.message(cx, Some("You hand over a Shantay Pass."))?;
                            // The pass may be gone by the end of the guard's line, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::SHANTAY_DESERT_PASS.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            say(cx, Some(player), npc, &["Sure, here you go!"]).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::A_FREE_SHANTAY_DISCLAIMER.id(),
                                Some(false),
                            )? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    npc,
                                    &[
                                        "Here, have a disclaimer...",
                                        "It means that Shantay isn't responsible if you die in the desert.",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("The guard gives you a disclaimer."))?;
                                give(cx, Some(player), ItemId::A_FREE_SHANTAY_DISCLAIMER.id(), 1)?;
                            }
                            player.message(cx, Some("you go through the gate"))?;
                            player.teleport(cx, 62, 735)?;
                        } else if menus == 1 {
                            mes(cx, &["You decide that your visit to the desert can be postponed.."])?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("Perhaps indefinitely!"))?;
                        }
                    }
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["Ok then, have a nice day."]).await?;
                }
                return Ok(());
            }
            if n.get_id(cx)? == NpcId::SHANTAY_PASS_GUARD_MOVING.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Go talk to Shantay or one of his assistants.",
                        "I'm on duty and I don't have time to talk to the likes of you!",
                    ],
                )
                .await?;
                mes(cx, &["The guard seems quite bad tempered,"])?;
                delay(cx, 3).await?;
                mes(cx, &["probably from having to wear heavy armour in this intense heat."])?;
                delay(cx, 3).await?;
                return Ok(());
            }
            let mut is_shantay: bool = false;
            if n.get_id(cx)? == NpcId::SHANTAY.id() {
                is_shantay = true;
                if data_conversions::random(cx, 0, 25)? == 0 {
                    // 1 in 25 chance to drop kebab recipe
                    let ground_item: GroundItem = GroundItem::new(
                        cx,
                        player.get_world(cx)?,
                        ItemId::SCRUMPLED_PIECE_OF_PAPER.id(),
                        n.get_x(cx)?,
                        n.get_y(cx)?,
                        1,
                        Some(player),
                    )?;
                    player.get_world(cx)?.register_item(cx, ground_item)?;
                }
                npcsay(cx, Some(player), Some(n), &["Hello Effendi, I am Shantay."]).await?;
                if !player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::A_FREE_SHANTAY_DISCLAIMER.id(),
                    Some(false),
                )? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I see you're new!", "Make sure you read the poster before going into the desert."],
                    )
                    .await?;
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "There is a heartbroken Mother just past the gates and in the Desert.",
                            "Her name is Irena and she mourns her lost Daughter. Such a shame.",
                        ],
                    )
                    .await?;
                }
            } else if n.get_id(cx)? == NpcId::ASSISTANT.id() {
                npcsay(cx, Some(player), Some(n), &["Hello Effendi, I am a Shantay Pass Assistant."]).await?;
                if !player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::A_FREE_SHANTAY_DISCLAIMER.id(),
                    Some(false),
                )? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I see you're new!", "Make sure you read the poster before going into the desert."],
                    )
                    .await?;
                }
            }
            let menu: i32 = multi(
                cx,
                player,
                Some(n),
                &["What is this place?", "Can I see what you have to sell please?", "I must be going."],
            )
            .await?;
            if menu == 0 {
                if self.in_jail.get() {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You should be in jail!",
                            "Well, no doubt the authorities in Port Sarim know what they're doing.",
                            "But if you get into any more trouble, you'll be stuck back in jail.",
                        ],
                    )
                    .await?;
                    self.in_jail.set(false);
                    return Ok(());
                }
                npcsay(cx, Some(player), Some(n), &["This is the pass of Shantay."]).await?;
                if is_shantay {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I guard this area with my men.",
                            "I am responsible for keeping this pass open and repaired.",
                            "My men and I prevent outlaws from getting out of the desert.",
                            "And we stop the inexperienced from a dry death in the sands.",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Mr Shantay guards this area with his men.",
                            "He is responsible for keeping this pass open and repaired.",
                            "He and his men prevent outlaws from getting out of the desert.",
                            "And he stops the inexperienced from a dry death in the sands.",
                        ],
                    )
                    .await?;
                }
                npcsay(cx, Some(player), Some(n), &["Which would you say you were?"]).await?;
                let menu2: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I am definitely an outlaw, prepare to die!",
                        "I am a little inexperienced.",
                        "Er, neither, I'm an adventurer.",
                    ],
                )
                .await?;
                if menu2 == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            Some("Ha, very funny.....".to_string()),
                            Some(player.get_text(cx, "ShantayPassNpcsGuardsArrestThem")?),
                        ],
                    )
                    .await?;
                    mes(cx, &["The guards arrest you and place you in the jail."])?;
                    delay(cx, 3).await?;
                    if is_shantay {
                        player.teleport_i32_i32_bool(cx, 67, 729, false)?;
                        player.get_cache(cx)?.store(cx, Some("shantay_jail"), true)?;
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You'll have to stay in there until you pay the fine of five gold pieces.",
                            "Do you want to pay now?",
                        ],
                    )
                    .await?;
                    self.in_jail.set(true);
                    let menu6: i32 =
                        multi(cx, player, Some(n), &["Yes, Ok.", "No thanks, you're not having my money."]).await?;
                    if menu6 == 0 {
                        npcsay(cx, Some(player), Some(n), &["Good, I see that you have come to your senses."]).await?;
                        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? >= 5 {
                            mes(cx, &["You hand over five gold pieces to Shantay."])?;
                            delay(cx, 3).await?;
                            npcsay(cx, Some(player), Some(n), &["Great Effendi, now please try to keep the peace."])
                                .await?;
                            if is_shantay {
                                mes(cx, &["Shantay unlocks the door to the cell."])?;
                                delay(cx, 3).await?;
                            } else {
                                mes(cx, &["The assistant unlocks the door to the cell."])?;
                                delay(cx, 3).await?;
                            }
                            // The coins may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            if player.get_cache(cx)?.has_key(cx, Some("shantay_jail"))? {
                                player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
                            }
                            self.in_jail.set(false);
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "You don't have that kind of cash on you I see.",
                                    "But perhaps you have some in your bank?",
                                    "You can transfer some money from your bank and pay the fine.",
                                    "or you will be sent to a maximum security prison in Port Sarim.",
                                    "Which is it going to be?",
                                ],
                            )
                            .await?;
                            let menu8: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["I'll pay the fine.", "I'm not paying the fine!"],
                            )
                            .await?;
                            //do not send over
                            if menu8 == 0 {
                                say(cx, Some(player), Some(n), &["I'll pay the fine."]).await?;
                                if player.is_iron_man(cx, 2)? {
                                    player.message(cx, Some("As an Ultimate Ironman, you cannot use the bank."))?;
                                    return Ok(());
                                }
                                npcsay(cx, Some(player), Some(n), &["Ok then..., you'll need access to your bank."])
                                    .await?;
                                player.set_accessing_bank(cx, true)?;
                                action_sender::show_bank(cx, player)?;
                                if player.get_cache(cx)?.has_key(cx, Some("shantay_jail"))? {
                                    player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
                                }
                                self.in_jail.set(false);
                            } else if menu8 == 1 {
                                say(cx, Some(player), Some(n), &["No thanks, you're not having my money."]).await?;
                                self.send_to_port_sarim(cx, player, n, 1).await?;
                            }
                        }
                    } else if menu6 == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You have a choice.",
                                "You can either pay five gold pieces or...",
                                "You can be transported to a maximum security prison in Port Sarim.",
                                "Will you pay the five gold pieces?",
                            ],
                        )
                        .await?;
                        let menu7: i32 = multi(cx, player, Some(n), &["Yes, Ok.", "No, do your worst!"]).await?;
                        if menu7 == 0 {
                            npcsay(cx, Some(player), Some(n), &["Good, I see that you have come to your senses."])
                                .await?;
                            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?
                                >= 5
                            {
                                mes(cx, &["You hand over five gold pieces to Shantay."])?;
                                delay(cx, 3).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Great Effendi, now please try to keep the peace."],
                                )
                                .await?;
                                if is_shantay {
                                    mes(cx, &["Shantay unlocks the door to the cell."])?;
                                    delay(cx, 3).await?;
                                } else {
                                    mes(cx, &["The assistant unlocks the door to the cell."])?;
                                    delay(cx, 3).await?;
                                }
                                // The coins may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                if player.get_cache(cx)?.has_key(cx, Some("shantay_jail"))? {
                                    player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
                                }
                                self.in_jail.set(false);
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "You don't have that kind of cash on you I see.",
                                        "But perhaps you have some in your bank?",
                                        "You can transfer some money from your bank and pay the fine.",
                                        "or you will be sent to a maximum security prison in Port Sarim.",
                                        "Which is it going to be?",
                                    ],
                                )
                                .await?;
                                let menu8: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &["I'll pay the fine.", "I'm not paying the fine!"],
                                )
                                .await?;
                                //do not send over
                                if menu8 == 0 {
                                    say(cx, Some(player), Some(n), &["I'll pay the fine."]).await?;
                                    if player.is_iron_man(cx, 2)? {
                                        player.message(cx, Some("As an Ultimate Ironman, you cannot use the bank."))?;
                                        return Ok(());
                                    }
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Ok then..., you'll need access to your bank."],
                                    )
                                    .await?;
                                    player.set_accessing_bank(cx, true)?;
                                    action_sender::show_bank(cx, player)?;
                                    if player.get_cache(cx)?.has_key(cx, Some("shantay_jail"))? {
                                        player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
                                    }
                                    self.in_jail.set(false);
                                } else if menu8 == 1 {
                                    say(cx, Some(player), Some(n), &["No thanks, you're not having my money."]).await?;
                                    self.send_to_port_sarim(cx, player, n, 1).await?;
                                }
                            }
                        } else if menu7 == 1 {
                            self.send_to_port_sarim(cx, player, n, 0).await?;
                        }
                    }
                } else if menu2 == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            Some("Can I recommend that you purchase a full waterskin and a knife!".to_string()),
                            Some("These items will no doubt save your life...".to_string()),
                            Some("A waterskin will keep water from evaporating in the desert.".to_string()),
                            Some("And a keen woodsman with a knife can extract the juice from a cactus.".to_string()),
                            Some("Before you go into the desert, it's advisable to wear desert clothes.".to_string()),
                            Some("It's very hot in the desert and you'll surely cook if you wear armour.".to_string()),
                            Some(
                                "To  keep the pass open and bandit free, we charge a small toll of five gold pieces."
                                    .to_string(),
                            ),
                            if is_shantay {
                                Some("You can buy a desert pass from me, just ask me the open the shop.".to_string())
                            } else {
                                Some("You can buy a desert pass from me, just ask me to open the shop.".to_string())
                            },
                            Some("You can also use our free banking services by clicking on the chest.".to_string()),
                        ],
                    )
                    .await?;
                    let menu5: i32 =
                        multi(cx, player, Some(n), &["Can I see what you have to sell please?", "I must be going."])
                            .await?;
                    if menu5 == 0 {
                        npcsay(cx, Some(player), Some(n), &["Absolutely Effendi!"]).await?;
                        player.set_accessing_shop(cx, Some(self.shop.get()))?;
                        action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                    } else if menu5 == 1 {
                        npcsay(cx, Some(player), Some(n), &[" So long..."]).await?;
                    }
                } else if menu2 == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Great, I have just the thing for the desert adventurer.",
                            "I sell desert clothes which will keep you cool in the heat of the desert.",
                            "I also sell waterskins so that you won't die in the desert.",
                            "A waterskin and a knife help you survive from the juice of a cactus.",
                            "Use the chest to store your items, we'll take them to the bank.",
                            "It's hot in the desert, you'll bake in all that armour.",
                            "To keep the pass open we ask for 5 gold pieces.",
                            "and we give you a Shantay Pass, just ask to see what I sell to buy one.",
                        ],
                    )
                    .await?;
                    let menu3: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Can I see what you have to sell please?",
                            "I must be going.",
                            "Why do I have to pay to go into the desert?",
                        ],
                    )
                    .await?;
                    if menu3 == 0 {
                        npcsay(cx, Some(player), Some(n), &["Absolutely Effendi!"]).await?;
                        player.set_accessing_shop(cx, Some(self.shop.get()))?;
                        action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                    } else if menu3 == 1 {
                        npcsay(cx, Some(player), Some(n), &["So long..."]).await?;
                    } else if menu3 == 2 {
                        if is_shantay {
                            mes(cx, &["Shantay opens his arms wide as if too embrace you."])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Effendi, you insult me!", "I am not interested in making a profit from you!"],
                            )
                            .await?;
                        } else {
                            mes(cx, &["The Assistant opens his arms wide as if too embrace you."])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Effendi, you insult me!", "We are not interested in making a profit from you!"],
                            )
                            .await?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I merely seek to cover my expenses in keeping this pass open.",
                                "There is repair work to carry out and also the mens wages to consider.",
                                "For the paltry sum of 5 Gold pieces, I think we offer a great service.",
                            ],
                        )
                        .await?;
                        let menu4: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Can I see what you have to sell please?", "I must be going."],
                        )
                        .await?;
                        if menu4 == 0 {
                        } else if menu4 == 1 {
                            npcsay(cx, Some(player), Some(n), &[" Absolutely Effendi!"]).await?;
                            player.set_accessing_shop(cx, Some(self.shop.get()))?;
                            action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                        }
                    }
                }
            } else if menu == 1 {
                npcsay(cx, Some(player), Some(n), &["Absolutely Effendi!"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if menu == 2 {
                npcsay(cx, Some(player), Some(n), &["So long..."]).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((((n.get_id(cx)? == NpcId::ASSISTANT.id()) || (n.get_id(cx)? == NpcId::SHANTAY.id()))
            || (n.get_id(cx)? == NpcId::SHANTAY_PASS_GUARD_MOVING.id()))
            || (n.get_id(cx)? == NpcId::SHANTAY_PASS_GUARD_STANDING.id()));
    }
}
pub struct ShantayPassNpcsAnon2 {
    outer: Rc<ShantayPassNpcs>,
    npc: Option<Npc>,
}
impl SingleEventHooks for ShantayPassNpcsAnon2 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        nn(&self.npc)?.remove(cx)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.npcs.alkharid.ShantayPassNpcs$1$1"
    }
}
pub struct ShantayPassNpcsAnon1 {
    outer: Rc<ShantayPassNpcs>,
    player: Player,
    npc: Option<Npc>,
}
impl SingleEventHooks for ShantayPassNpcsAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        npc_yell(cx, self.player, self.npc, &["Right, time for dinner!"])?;
        this.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                SingleEvent::new_with(
                    cx,
                    this.get_world(cx)?,
                    None,
                    nn(&self.npc)?.get_config(cx)?.game_tick(cx)? * 5,
                    "Shantay Pass Guard Remove",
                    Rc::new(ShantayPassNpcsAnon2 { outer: self.outer.clone(), npc: self.npc.clone() }),
                )?
                .into(),
            ),
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.npcs.alkharid.ShantayPassNpcs$1"
    }
}
//private static int ASSISTANT = NpcId.NpcId.ASSISTANT.id().id();
//private static int SHANTAY_DISCLAIMER = ItemId.A_FREE_SHANTAY_DISCLAIMER.id();
//private static int SHANTAY_STANDING_GUARD = NpcId.SHANTAY_PASS_GUARD_STANDING.id();
//private static int SHANTAY_MOVING_GUARD = NpcId.SHANTAY_PASS_GUARD_MOVING.id();
