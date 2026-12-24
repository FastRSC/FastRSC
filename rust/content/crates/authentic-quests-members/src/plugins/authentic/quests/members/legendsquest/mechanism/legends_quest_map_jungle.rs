// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/mechanism/LegendsQuestMapJungle.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestMapJungle {
    me: Weak<LegendsQuestMapJungle>,
}
impl LegendsQuestMapJungle {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestMapJungle>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestMapJungle { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestMapJungle> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn jungle_west_area(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(nn(&player.get_location(cx)?)?.in_bounds(cx, 432, 872, 477, 909)?);
    }
    pub fn jungle_middle_area(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(nn(&player.get_location(cx)?)?.in_bounds(cx, 384, 874, 431, 909)?);
    }
    pub fn jungle_east_area(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(nn(&player.get_location(cx)?)?.in_bounds(cx, 338, 875, 383, 909)?);
    }
    pub fn mission_breifing(&self, cx: &Cx, player: Player) -> Result<()> {
        action_sender::send_box(cx, Some(player), &"* Legends Guild Quest * % % % %1 : Map the Kharazi Jungle (Southern end of Karamja), there are three main areas that need to be mapped.% %2 : Try to meet up with the local friendly natives, some are not so friendly so be careful.% %3 : See if you can get a trophy or native jungle item from the natives to display in the Legends Guild. You may be given a task or test to earn this.% % %* Note - You may need to get help from other people near the jungle, for example, the local woodsmen may have some knowledge of the Jungle area.".to_string(), true)?;
        Ok(())
    }
    pub async fn check_map_complete(&self, cx: &Cx, player: Player) -> Result<()> {
        if !player.get_cache(cx)?.has_key(cx, Some("JUNGLE_EAST"))? {
            mes(cx, &["@red@You have yet to map the eastern part of the Kharazi Jungle"])?;
            delay(cx, 2).await?;
        } else {
            mes(cx, &["@gre@Eastern area of the Kharazi Jungle - *** Completed ***"])?;
            delay(cx, 2).await?;
        }
        if !player.get_cache(cx)?.has_key(cx, Some("JUNGLE_MIDDLE"))? {
            mes(cx, &["@red@You have yet to map the mid - part of the Kharazi Jungle."])?;
            delay(cx, 2).await?;
        } else {
            mes(cx, &["@gre@Middle area of the Kharazi Jungle- *** Completed ***"])?;
            delay(cx, 2).await?;
        }
        if !player.get_cache(cx)?.has_key(cx, Some("JUNGLE_WEST"))? {
            mes(cx, &["@red@You have yet to map the Western part of the Kharazi Jungle."])?;
            delay(cx, 2).await?;
        } else {
            mes(cx, &["@gre@Western part of the Kharazi Jungle- *** Completed ***"])?;
            delay(cx, 2).await?;
        }
        Ok(())
    }
    pub async fn map_area(&self, cx: &Cx, player: Player) -> Result<()> {
        let random: i32 = data_conversions::random(cx, 0, 100)?;
        if random <= 29 {
            // 30% succeed.
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PAPYRUS.id())?))?;
            mes(cx, &["You neatly add a new section to your map."])?;
            delay(cx, 2).await?;
            if self.jungle_west_area(cx, player)? {
                if !player.get_cache(cx)?.has_key(cx, Some("JUNGLE_WEST"))? {
                    player.get_cache(cx)?.store(cx, Some("JUNGLE_WEST"), true)?;
                }
            }
            if self.jungle_middle_area(cx, player)? {
                if !player.get_cache(cx)?.has_key(cx, Some("JUNGLE_MIDDLE"))? {
                    player.get_cache(cx)?.store(cx, Some("JUNGLE_MIDDLE"), true)?;
                }
            }
            if self.jungle_east_area(cx, player)? {
                if !player.get_cache(cx)?.has_key(cx, Some("JUNGLE_EAST"))? {
                    player.get_cache(cx)?.store(cx, Some("JUNGLE_EAST"), true)?;
                }
            }
            if (player.get_cache(cx)?.has_key(cx, Some("JUNGLE_EAST"))?
                && player.get_cache(cx)?.has_key(cx, Some("JUNGLE_MIDDLE"))?)
                && player.get_cache(cx)?.has_key(cx, Some("JUNGLE_WEST"))?
            {
                mes(cx, &["Well done !"])?;
                delay(cx, 2).await?;
                mes(cx, &["You have completed mapping the Kharazai jungle on the southern end of Karamja,"])?;
                delay(cx, 2).await?;
                mes(cx, &["Grand Vizier Erkle will be pleased."])?;
                delay(cx, 3).await?;
                // The scrolls may be gone by the end of the mapping, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RADIMUS_SCROLLS.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::RADIMUS_SCROLLS_COMPLETE.id())?))?; // switch map to complete map.
                self.check_map_complete(cx, player).await?;
                player.get_cache(cx)?.remove(cx, Some("JUNGLE_EAST"))?;
                player.get_cache(cx)?.remove(cx, Some("JUNGLE_MIDDLE"))?;
                player.get_cache(cx)?.remove(cx, Some("JUNGLE_WEST"))?;
            } else {
                mes(cx, &["You still have some sections of the map to complete."])?;
                delay(cx, 3).await?;
                self.check_map_complete(cx, player).await?;
            }
        } else if random <= 50 {
            // 20 % fail both.
            player.message(cx, Some("You fall over, landing on your charcoal and papyrus, destroying them both."))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PAPYRUS.id())?))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::A_LUMP_OF_CHARCOAL.id())?))?;
        } else if random <= 70 {
            // 20% to fail papyrus
            player.message(cx, Some("You make a mess of the map, the paper is totally ruined."))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PAPYRUS.id())?))?;
        } else if random <= 90 {
            // 20% to fail charcoal
            player.message(cx, Some("You snap your stick of charcoal."))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::A_LUMP_OF_CHARCOAL.id())?))?;
        } else if random <= 100 {
            // 10% to fail and save papyrus
            player.message(cx, Some("You make a mess of the map, but are able to rescue the paper."))?;
        }
        Ok(())
    }
}
impl OpInvTrigger for LegendsQuestMapJungle {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::RADIMUS_SCROLLS_COMPLETE.id() {
                player.message(cx, Some("The map of Kharazi Jungle is complete, Sir Radimus will be pleased."))?;
                let menu: i32 = multi_player_strs(cx, player, &["Read Mission Briefing", "Close"]).await?;
                if menu == 0 {
                    self.mission_breifing(cx, player)?;
                } else if menu == 1 {
                    player.message(cx, Some("You put the scrolls away."))?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::RADIMUS_SCROLLS.id() {
                let mut can_map: bool = true;
                player.message(cx, Some("You open and start to read the scrolls that Radimus gave you."))?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Read Mission Briefing", "Start Mapping Kharazi Jungle."]).await?;
                if menu == 0 {
                    self.mission_breifing(cx, player)?;
                } else if menu == 1 {
                    if ((!self.jungle_west_area(cx, player)?) && (!self.jungle_middle_area(cx, player)?))
                        && (!self.jungle_east_area(cx, player)?)
                    {
                        let rnd: i32 = data_conversions::random(cx, 0, 1)?;
                        if rnd == 0 {
                            mes(cx, &["You're not even in the Kharazi Jungle yet."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["You need to get to the Southern end of Karamja "])?;
                            delay(cx, 2).await?;
                            mes(cx, &["before you can start mapping."])?;
                            delay(cx, 2).await?;
                        } else {
                            mes(cx, &["You prepare to start mapping this area..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["This doesn't look like the Kharazi Jungle! "])?;
                            delay(cx, 2).await?;
                            mes(cx, &["You need to go to the very southern end of the Island of Karamja !"])?;
                            delay(cx, 2).await?;
                        }
                        return Ok(());
                    }
                    mes(cx, &["You prepare to start mapping this area..."])?;
                    delay(cx, 3).await?;
                    if player.get_cache(cx)?.has_key(cx, Some("JUNGLE_EAST"))? && self.jungle_east_area(cx, player)? {
                        mes(cx, &["You have already completed this part of the map."])?;
                        delay(cx, 2).await?;
                        self.check_map_complete(cx, player).await?;
                        return Ok(());
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("JUNGLE_MIDDLE"))?
                        && self.jungle_middle_area(cx, player)?
                    {
                        mes(cx, &["You have already completed this part of the map."])?;
                        delay(cx, 2).await?;
                        self.check_map_complete(cx, player).await?;
                        return Ok(());
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("JUNGLE_WEST"))? && self.jungle_west_area(cx, player)? {
                        mes(cx, &["You have already completed this part of the map."])?;
                        delay(cx, 2).await?;
                        self.check_map_complete(cx, player).await?;
                        return Ok(());
                    }
                    if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PAPYRUS.id(), Some(false))?)
                        && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::A_LUMP_OF_CHARCOAL.id(),
                            Some(false),
                        )?)
                    {
                        // no charcoal or papyrus
                        mes(cx, &["You'll need some papyrus and charcoal to complete this map."])?;
                        delay(cx, 2).await?;
                        can_map = false;
                    } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PAPYRUS.id(), Some(false))?
                        && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::A_LUMP_OF_CHARCOAL.id(),
                            Some(false),
                        )?)
                    {
                        // has papyrus but no charcoal
                        mes(cx, &["You'll need some charcoal to complete this map."])?;
                        delay(cx, 2).await?;
                        can_map = false;
                    } else if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PAPYRUS.id(), Some(false))?)
                        && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::A_LUMP_OF_CHARCOAL.id(),
                            Some(false),
                        )?
                    {
                        // has charcoal but no papyrus
                        mes(cx, &["You'll need some additional Papyrus to complete this map."])?;
                        delay(cx, 2).await?;
                        can_map = false;
                    }
                    //potentially this check was done earlier?
                    if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 50 {
                        player.message(cx, Some("You need a crafting level of 50 to perform this task."))?;
                        return Ok(());
                    }
                    if can_map {
                        self.map_area(cx, player).await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::RADIMUS_SCROLLS.id())
            || (item.get_catalog_id(cx)? == ItemId::RADIMUS_SCROLLS_COMPLETE.id()));
    }
}
/*
 * MAPPING THE JUNGLE!!
 * <p>
 * WEST 432 -> 477
 * MIDDLE 431 < 384
 * EAST 383 > 338
 * <p>
 * From real runescape classic using the map on multiple X coordinate tiles for accurate mapping.
 * <p>
 * SIDE NOTE: There are 5 entrances (Very Deep east & Deep east, Very Deep west & Deep west, One Centered in middle).
 */
