// Translated from fastrsc/content/plugins/authentic/npcs/varrock/ThessaliasClothes.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_bone_to_pick::ABoneToPick;

pub struct ThessaliasClothes {
    me: Weak<ThessaliasClothes>,
    pub shop: Field<Shop>,
}
impl ThessaliasClothes {
    pub fn new(cx: &Cx) -> Result<Rc<ThessaliasClothes>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            30000,
            100,
            55,
            3,
            &[
                Item::new_i32_i32(cx, ItemId::WHITE_APRON.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::LEATHER_ARMOUR.id(), 12)?,
                Item::new_i32_i32(cx, ItemId::LEATHER_GLOVES.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::BOOTS.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::BROWN_APRON.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::PINK_SKIRT.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BLACK_SKIRT.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::BLUE_SKIRT.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::RED_CAPE.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::SILK.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::PRIEST_ROBE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::PRIEST_GOWN.id(), 3)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| ThessaliasClothes { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ThessaliasClothes> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    // returns "true" if holiday items were given
    pub async fn check_one_time_uranium_holiday_items(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        let current_time: i64 = player.get_world(cx)?.wall_time(cx)? / 1000;
        if (current_time >= 1635638400) && (current_time < 1636848000) {
            // Between Halloween 2021 and November 14th 2021 UTC
            if player.get_cache(cx)?.has_key(cx, Some("pumpkin_voucher"))? {
                npcsay(cx, Some(player), Some(n), &["Hey! thanks for coming to see me"]).await?;
                npcsay(cx, Some(player), Some(n), &["Someone came and left some pumpkins for you"]).await?;
                npcsay(cx, Some(player), Some(n), &["They also left a message"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["@cya@\"Speak to the Witch in Rimmington on RSC Cabbage and Coleslaw\""],
                )
                .await?;
                npcsay(cx, Some(player), Some(n), &["@cya@\"for a special custom Holiday Quest!\""]).await?;
                npcsay(cx, Some(player), Some(n), &["Anyway, here's your pumpkins"]).await?;
                let allocated_pumpkins: i32 = player.get_cache(cx)?.get_int(cx, "pumpkin_voucher")?;
                player.get_cache(cx)?.remove(cx, Some("pumpkin_voucher"))?;
                give(cx, Some(player), ItemId::PUMPKIN.id(), allocated_pumpkins)?;
                player.get_cache(cx)?.store_str_i64(cx, Some("redeemed_pumpkins"), allocated_pumpkins as i64)?;
                npcsay(cx, Some(player), Some(n), &["I got kind of hungry so I ate one of them"]).await?;
                npcsay(cx, Some(player), Some(n), &["Hope you don't mind. They're really good!"]).await?;
                player.player_server_message(cx, MessageType::QUEST, Some("@or2@Happy Halloween!"))?;
                return Ok(true);
            }
        } else if (current_time >= 1640390400) && (current_time < 1641600000) {
            // Between Christmas 2021 and January 8th 2022 UTC
            if player.get_cache(cx)?.has_key(cx, Some("cracker_voucher"))? {
                npcsay(cx, Some(player), Some(n), &["Hey! thanks for coming to see me"]).await?;
                npcsay(cx, Some(player), Some(n), &["Someone came and left some crackers for you"]).await?;
                npcsay(cx, Some(player), Some(n), &["They also left a message"]).await?;
                npcsay(cx, Some(player), Some(n), &["@cya@\"Come check out RSC Cabbage and Coleslaw\""]).await?;
                npcsay(cx, Some(player), Some(n), &["@cya@\"and meet Santa!!\""]).await?;
                npcsay(cx, Some(player), Some(n), &["Anyway, here's your crackers"]).await?;
                let allocated_crackers: i32 = player.get_cache(cx)?.get_int(cx, "cracker_voucher")?;
                player.get_cache(cx)?.remove(cx, Some("cracker_voucher"))?;
                give(cx, Some(player), ItemId::CHRISTMAS_CRACKER.id(), allocated_crackers)?;
                player.get_cache(cx)?.store_str_i64(cx, Some("redeemed_crackers"), allocated_crackers as i64)?;
                npcsay(cx, Some(player), Some(n), &["I've got to say, even though they're crackers"]).await?;
                npcsay(cx, Some(player), Some(n), &["they don't taste very good"]).await?;
                npcsay(cx, Some(player), Some(n), &["I tried to eat one but i bit into some unrefined silver instead"])
                    .await?;
                npcsay(cx, Some(player), Some(n), &["Really bizarre"]).await?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@red@M@whi@e@gre@r@whi@r@red@y @red@C@whi@h@gre@r@whi@i@red@s@whi@t@gre@m@whi@a@red@s@whi@!"),
                )?;
                // "Merry Christmas!"
                return Ok(true);
            }
        } else if (current_time >= 1650153600) && (current_time < 1651363200) {
            // Between Easter April 17th 2022 and May 1st 2022 UTC
            if player.get_cache(cx)?.has_key(cx, Some("easter_egg_voucher"))? {
                npcsay(cx, Some(player), Some(n), &["Hey! thanks for coming to see me"]).await?;
                npcsay(cx, Some(player), Some(n), &["Someone came and left some easter eggs for you"]).await?;
                npcsay(cx, Some(player), Some(n), &["They also left a message"]).await?;
                npcsay(cx, Some(player), Some(n), &["@cya@\"Come check out RSC Cabbage and Coleslaw\""]).await?;
                npcsay(cx, Some(player), Some(n), &["@cya@\"for a special custom Holiday Quest in Lumbridge Swamp!\""])
                    .await?;
                npcsay(cx, Some(player), Some(n), &["Anyway, here's your easter eggs"]).await?;
                let allocated_eggs: i32 = player.get_cache(cx)?.get_int(cx, "easter_egg_voucher")?;
                player.get_cache(cx)?.remove(cx, Some("easter_egg_voucher"))?;
                give(cx, Some(player), ItemId::EASTER_EGG.id(), allocated_eggs)?;
                player.get_cache(cx)?.store_str_i64(cx, Some("redeemed_easter_eggs"), allocated_eggs as i64)?;
                npcsay(cx, Some(player), Some(n), &["I got kind of hungry so I ate one of them"]).await?;
                npcsay(cx, Some(player), Some(n), &["Sorry about that"]).await?;
                npcsay(cx, Some(player), Some(n), &["But the chocolate is really good stuff"]).await?;
                npcsay(cx, Some(player), Some(n), &["Probably straight from Karamja"]).await?;
                npcsay(cx, Some(player), Some(n), &["Hope you enjoy them too!"]).await?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@mag@H@yel@a@cya@p@yel@p@mag@y @cya@E@yel@a@mag@s@yel@t@cya@e@yel@r@mag@!"),
                )?;
                // "Happy Easter!"
                return Ok(true);
            }
        } else if (current_time >= 1667174400) && (current_time < 1668384000) {
            // Between Halloween 2022 and November 14th 2022 UTC
            if player.get_cache(cx)?.has_key(cx, Some("halloween_mask_voucher"))? {
                npcsay(cx, Some(player), Some(n), &["Hey! thanks for coming to see me"]).await?;
                npcsay(cx, Some(player), Some(n), &["Someone came and left some mask samples in my store"]).await?;
                let allocated_masks: i32 = player.get_cache(cx)?.get_int(cx, "halloween_mask_voucher")?;
                let spaces_required: i32 =
                    allocated_masks * (if player.get_config(cx)?.want_custom_sprites(cx)? { 5 } else { 3 });
                if player.get_carried_items(cx)?.get_inventory(cx)?.get_free_slots(cx)? < spaces_required {
                    npcsay(cx, Some(player), Some(n), &["There's a lot of them though"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[Some(format!("come back when you can carry at least {} masks", spaces_required))],
                    )
                    .await?;
                    return Ok(true);
                }
                npcsay(cx, Some(player), Some(n), &["They wanted me to sell them but honestly"]).await?;
                npcsay(cx, Some(player), Some(n), &["They're really niche and not that great quality"]).await?;
                npcsay(cx, Some(player), Some(n), &["You can have them if you want"]).await?;
                player.get_cache(cx)?.remove(cx, Some("halloween_mask_voucher"))?;
                give(cx, Some(player), ItemId::RED_HALLOWEEN_MASK.id(), allocated_masks)?;
                give(cx, Some(player), ItemId::GREEN_HALLOWEEN_MASK.id(), allocated_masks)?;
                give(cx, Some(player), ItemId::BLUE_HALLOWEEN_MASK.id(), allocated_masks)?;
                if player.get_config(cx)?.want_custom_sprites(cx)? {
                    give(cx, Some(player), ItemId::PINK_HALLOWEEN_MASK.id(), allocated_masks)?;
                    give(cx, Some(player), ItemId::BLACK_HALLOWEEN_MASK.id(), allocated_masks)?;
                }
                player.get_cache(cx)?.store_str_i64(cx, Some("redeemed_halloween_masks"), allocated_masks as i64)?;
                npcsay(cx, Some(player), Some(n), &["They also left a message"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["@cya@\"Speak to the Witch in Rimmington on RSC Cabbage and Coleslaw\""],
                )
                .await?;
                npcsay(cx, Some(player), Some(n), &["@cya@\"for a special custom Holiday Quest!\""]).await?;
                player.player_server_message(cx, MessageType::QUEST, Some("@or2@Happy Halloween!"))?;
                return Ok(true);
            }
        } else if (current_time >= 1671926400) && (current_time < 1673136000) {
            // Between Christmas 2022 and January 8th 2023 UTC
            if player.get_cache(cx)?.has_key(cx, Some("santas_hat_voucher"))? {
                npcsay(cx, Some(player), Some(n), &["Hey! thanks for coming to see me"]).await?;
                if player.get_cache(cx)?.has_key(cx, Some("redeemed_halloween_masks"))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["That guy came back and this time left some Santa hat samples for me to sell"],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Some guy came and left some Santa hat samples for me to sell"],
                    )
                    .await?;
                }
                npcsay(cx, Some(player), Some(n), &["They're actually pretty good quality"]).await?;
                npcsay(cx, Some(player), Some(n), &["and the white puffs taste good"]).await?;
                npcsay(cx, Some(player), Some(n), &["but I really can't see a large market for them"]).await?;
                npcsay(cx, Some(player), Some(n), &["So you can have them if you want"]).await?;
                let allocated_santas_hats: i32 = player.get_cache(cx)?.get_int(cx, "santas_hat_voucher")?;
                player.get_cache(cx)?.remove(cx, Some("santas_hat_voucher"))?;
                give(cx, Some(player), ItemId::SANTAS_HAT.id(), allocated_santas_hats)?;
                player.get_cache(cx)?.store_str_i64(cx, Some("redeemed_santas_hats"), allocated_santas_hats as i64)?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@red@M@whi@e@gre@r@whi@r@red@y @red@C@whi@h@gre@r@whi@i@red@s@whi@t@gre@m@whi@a@red@s@whi@!"),
                )?;
                // "Merry Christmas!"
                return Ok(true);
            }
        }
        return Ok(false);
    }
}
impl AbstractShop for ThessaliasClothes {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for ThessaliasClothes {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TakeObjTrigger for ThessaliasClothes {
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::BUNNY_EARS.id() {
                if !player.is_admin(cx)? {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BUNNY_EARS.id())?
                        || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::BUNNY_EARS.id())? > 0)
                    {
                        player.message(cx, Some("You don't need another set of bunny ears"))?;
                        player.message(cx, Some("You only have one head"))?;
                        return Ok(());
                    }
                }
                if (!player.get_cache(cx)?.has_key(cx, Some("bunny_ears"))?)
                    || (player.get_cache(cx)?.get_int(cx, "bunny_ears")? == 0)
                {
                    player.get_cache(cx)?.put(
                        cx,
                        "bunny_ears",
                        Obj::from(player.get_world(cx)?.today(cx)?.get_year(cx)?),
                    )?;
                }
            } else if i.get_id(cx)? == ItemId::SCYTHE.id() {
                if !player.is_admin(cx)? {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SCYTHE.id())?
                        || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::SCYTHE.id())? > 0)
                    {
                        player.message(cx, Some("You don't need another scythe"))?;
                        player.message(cx, Some("You already have one"))?;
                        return Ok(());
                    }
                }
                if (!player.get_cache(cx)?.has_key(cx, Some("scythe"))?)
                    || (player.get_cache(cx)?.get_int(cx, "scythe")? == 0)
                {
                    player.get_cache(cx)?.put(
                        cx,
                        "scythe",
                        Obj::from(player.get_world(cx)?.today(cx)?.get_year(cx)?),
                    )?;
                }
            } else if i.get_id(cx)? == ItemId::RING_OF_EGG.id() {
                if !player.is_admin(cx)? {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RING_OF_EGG.id())?
                        || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::RING_OF_EGG.id())? > 0)
                    {
                        player.message(cx, Some("You don't need another egg ring"))?;
                        player.message(cx, Some("You already have one"))?;
                        return Ok(());
                    }
                }
            } else if i.get_id(cx)? == ItemId::RING_OF_BUNNY.id() {
                if !player.is_admin(cx)? {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RING_OF_BUNNY.id())?
                        || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::RING_OF_BUNNY.id())? > 0)
                    {
                        player.message(cx, Some("You don't need another bunny ring"))?;
                        player.message(cx, Some("You already have one"))?;
                        return Ok(());
                    }
                }
            } else if i.get_id(cx)? == ItemId::CAPE_OF_INCLUSION.id() {
                if !player.is_admin(cx)? {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CAPE_OF_INCLUSION.id())?
                        || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::CAPE_OF_INCLUSION.id())? > 0)
                    {
                        player.message(cx, Some("You don't need another cape"))?;
                        player.message(cx, Some("You already have one"))?;
                        return Ok(());
                    }
                }
            }
            let _ = player.ground_item_take(cx, i)?;
            Ok(())
        })
    }
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(((((i.get_id(cx)? == ItemId::BUNNY_EARS.id()) || (i.get_id(cx)? == ItemId::SCYTHE.id()))
            || (i.get_id(cx)? == ItemId::RING_OF_BUNNY.id()))
            || (i.get_id(cx)? == ItemId::RING_OF_EGG.id()))
            || (i.get_id(cx)? == ItemId::CAPE_OF_INCLUSION.id()));
    }
}
impl TalkNpcTrigger for ThessaliasClothes {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::THESSALIA.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["Hello"]).await?;
            // Check if player needs to claim a holiday item. Return if items are given.
            if self.check_one_time_uranium_holiday_items(cx, player, n).await? {
                return Ok(());
            }
            npcsay(cx, Some(player), Some(n), &["Do you want to buy any fine clothes?"]).await?;
            let ears: bool = player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BUNNY_EARS.id())?
                || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::BUNNY_EARS.id())? > 0);
            let scythe: bool = player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SCYTHE.id())?
                || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::SCYTHE.id())? > 0);
            let mut bunny_ring: bool = false;
            let mut egg_ring: bool = false;
            let mut skull_ring: bool = false;
            let mut pride_cape: bool = false;
            // Check for custom items
            if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                if nn(&config(cx)?)?.want_custom_quests(cx)? {
                    bunny_ring = player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RING_OF_BUNNY.id())?
                        || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::RING_OF_BUNNY.id())? > 0);
                    egg_ring = player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RING_OF_EGG.id())?
                        || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::RING_OF_EGG.id())? > 0);
                    skull_ring = player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RING_OF_SKULL.id())?
                        || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::RING_OF_SKULL.id())? > 0);
                }
                pride_cape = player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CAPE_OF_INCLUSION.id())?
                    || (nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::CAPE_OF_INCLUSION.id())? > 0);
            }
            let options: List<String> = List::new();
            let option_scythe: String = "I have lost my scythe can I get another one please?".to_string();
            if player.get_cache(cx)?.has_key(cx, Some("scythe"))? && (!scythe) {
                options.add(option_scythe.clone());
            }
            let option_ears: String = "I have lost my bunny ears can I get some more please?".to_string();
            if player.get_cache(cx)?.has_key(cx, Some("bunny_ears"))? && (!ears) {
                options.add(option_ears.clone());
            }
            let option_bunny_ring: String = "I have lost my bunny ring can I get another one please?".to_string();
            if player.get_cache(cx)?.has_key(cx, Some("ester_rings"))? && (!bunny_ring) {
                options.add(option_bunny_ring.clone());
            }
            let option_egg_ring: String = "I have lost my egg ring can I get another one please?".to_string();
            if player.get_cache(cx)?.has_key(cx, Some("ester_rings"))? && (!egg_ring) {
                options.add(option_egg_ring.clone());
            }
            let option_pride_cape: String = "Can I get another cape of inclusion please?".to_string();
            if player.get_cache(cx)?.has_key(cx, Some("pride_cape"))? && (!pride_cape) {
                options.add(option_pride_cape.clone());
            }
            let option_skull_ring: String = "I have lost my skull ring can I get another one please?".to_string();
            if (ABoneToPick::get_stage(cx, player)? == ABoneToPick::COMPLETED) && (!skull_ring) {
                options.add(option_skull_ring.clone());
            }
            let option_shop: String = "What have you got?".to_string();
            options.add(option_shop.clone());
            let option_bye: String = "No, thank you".to_string();
            options.add(option_bye.clone());
            let option: i32 =
                multi_player_npc_bool_strs(cx, player, Some(n), false, &options.to_array().to_vec()).await?;
            if option == (-1) {
                return Ok(());
            }
            if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_scythe) {
                say(cx, Some(player), Some(n), &["I have lost my scythe can I get another please?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Ohh you poor dear, I have another here"]).await?;
                player.message(cx, Some("Thessalia gives you a new scythe"))?;
                give(cx, Some(player), ItemId::SCYTHE.id(), 1)?;
            } else if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_ears) {
                say(cx, Some(player), Some(n), &["I have lost my bunny ears can I get some more please?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Ohh you poor dear, I have some more here"]).await?;
                player.message(cx, Some("Thessalia gives you some new bunny ears"))?;
                give(cx, Some(player), ItemId::BUNNY_EARS.id(), 1)?;
            } else if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_shop) {
                say(cx, Some(player), Some(n), &["What have you got?"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if options.get(option)? == option_bunny_ring.as_str() {
                say(cx, Some(player), Some(n), &[Some(option_bunny_ring.clone())]).await?;
                npcsay(cx, Some(player), Some(n), &["Ohh you poor dear, I have another here"]).await?;
                player.message(cx, Some("Thessalia gives you a new bunny ring"))?;
                give(cx, Some(player), ItemId::RING_OF_BUNNY.id(), 1)?;
            } else if options.get(option)? == option_egg_ring.as_str() {
                say(cx, Some(player), Some(n), &[Some(option_egg_ring.clone())]).await?;
                npcsay(cx, Some(player), Some(n), &["Ohh you poor dear, I have another here"]).await?;
                player.message(cx, Some("Thessalia gives you a new egg ring"))?;
                give(cx, Some(player), ItemId::RING_OF_EGG.id(), 1)?;
            } else if options.get(option)? == option_pride_cape.as_str() {
                say(cx, Some(player), Some(n), &[Some(option_pride_cape.clone())]).await?;
                npcsay(cx, Some(player), Some(n), &["Ohh you poor dear, I have another here"]).await?;
                player.message(cx, Some("Thessalia gives you a new cape of inclusion"))?;
                give(cx, Some(player), ItemId::CAPE_OF_INCLUSION.id(), 1)?;
            } else if options.get(option)? == option_skull_ring.as_str() {
                say(cx, Some(player), Some(n), &[Some(option_skull_ring.clone())]).await?;
                npcsay(cx, Some(player), Some(n), &["Ohh you poor dear, I have another here"]).await?;
                player.message(cx, Some("Thessalia gives you a new skull ring"))?;
                give(cx, Some(player), ItemId::RING_OF_SKULL.id(), 1)?;
            } else {
                say(cx, Some(player), Some(n), &["No, thank you"]).await?;
            }
            Ok(())
        })
    }
}
