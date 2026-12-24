// Translated from fastrsc/content/plugins/custom/misc/GrapeEmpowerment.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GrapeEmpowerment {
    me: Weak<GrapeEmpowerment>,
}
impl GrapeEmpowerment {
    pub fn new(cx: &Cx) -> Result<Rc<GrapeEmpowerment>> {
        Ok(Rc::new_cyclic(|me| GrapeEmpowerment { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GrapeEmpowerment> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn make_powerful_wine(
        &self,
        cx: &Cx,
        player: Player,
        item1: Item,
        item2: Item,
        result_wine_id: i32,
    ) -> Result<()> {
        if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 70 {
            player.message(cx, Some("You need level 70 cooking to do this"))?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.contains(cx, item1)?
            && player.get_carried_items(cx)?.get_inventory(cx)?.contains(cx, item2)?
        {
            if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 70 {
                player.player_server_message(cx, MessageType::QUEST, Some("You need level 70 cooking to do this"))?;
                return Ok(());
            }
            let mut repeat: i32 = 1;
            if nn(&config(cx)?)?.batch_progression(cx)? {
                repeat = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .count_id(cx, item1.get_catalog_id(cx)?, Some(false))?
                    .min(player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                        cx,
                        item2.get_catalog_id(cx)?,
                        Some(false),
                    )?);
            }
            startbatch(cx, repeat)?;
            self.batch_powerful_wine_making(cx, player, item1, item2, result_wine_id).await?;
        }
        Ok(())
    }
    pub async fn batch_powerful_wine_making(
        &self,
        cx: &Cx,
        player: Player,
        item1: Item,
        item2: Item,
        result_wine_id: i32,
    ) -> Result<()> {
        player.player_server_message(cx, MessageType::QUEST, Some("You squeeze the grapes into the jug"))?;
        // The grapes or the jug may be gone after the last pass, a deliberate deviation (design §2, U179).
        if (!ifheld(cx, player, item1.get_catalog_id(cx)?, 1)?) || (!ifheld(cx, player, item2.get_catalog_id(cx)?, 1)?)
        {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item1.get_catalog_id(cx)?)?))?;
        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item2.get_catalog_id(cx)?)?))?;
        delay(cx, 5).await?;
        if formulae::calc_production_successful_legacy(
            cx,
            70,
            player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)?,
            true,
            105,
        )? {
            player.player_server_message(cx, MessageType::QUEST, Some("You make some powerful wine"))?;
            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, result_wine_id)?))?;
            player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 550, true)?;
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You accidentally make some bad wine"))?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::BAD_OR_UNFERMENTED_WINE.id())?))?;
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_powerful_wine_making(cx, player, item1, item2, result_wine_id)).await?;
        }
        Ok(())
    }
    pub async fn batch_power(
        &self,
        cx: &Cx,
        player: Player,
        mut grapes: Option<Item>,
        powered_grapes_id: i32,
        process_string: String,
    ) -> Result<()> {
        grapes = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&grapes)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if grapes.is_none() {
            return Ok(());
        }
        player.message(cx, Some(&process_string))?;
        let _ = player.get_carried_items(cx)?.remove(cx, grapes)?;
        let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
        player.get_skills(cx)?.set_level_i32_i32_bool(
            cx,
            skill::prayer(cx)?.id(cx)?,
            player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)? - 1,
            send_update,
        )?;
        if !send_update {
            player.get_skills(cx)?.send_update_all(cx)?;
        }
        give(cx, Some(player), powered_grapes_id, 1)?;
        delay_none(cx).await?;
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_power(cx, player, grapes, powered_grapes_id, process_string.clone())).await?;
        }
        Ok(())
    }
}
impl UseInvTrigger for GrapeEmpowerment {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item1.get_item_status(cx)?.get_noted(cx)? || item2.get_item_status(cx)?.get_noted(cx)? {
                return Ok(());
            }
            if (!nn(&config(cx)?)?.member_world(cx)?) || (!nn(&config(cx)?)?.want_harvesting(cx)?) {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
            if compare_items_ids(cx, item1, item2, ItemId::GRAPES.id(), ItemId::HOLY_SYMBOL_OF_SARADOMIN.id())? {
                if nn(&player.get_location(cx)?)?.is_in_zamorak_monks_place(cx)? {
                    let monk: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::MONK_OF_ZAMORAK.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        TimeUnit::SECONDS.to_millis(cx, 120)? as i32,
                    )?;
                    if monk.is_some() {
                        delay_none(cx).await?;
                        npcsay(cx, Some(player), monk, &["How dare you go blessing in Saradomins name"]).await?;
                        delay_none(cx).await?;
                        nn(&monk)?.set_chasing(cx, Some(player))?;
                        return Ok(());
                    }
                } else if !nn(&player.get_location(cx)?)?.is_in_saradomin_monks_place(cx)? {
                    player.message(cx, Some("Nothing seems to occur"))?;
                    return Ok(());
                }
                if player.get_level(cx, skill::harvesting(cx)?.id(cx)?)? < 85 {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Your harvesting level is not high enough"),
                    )?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("to hold blessed grapes and they would just wither"),
                    )?;
                    delay(cx, 2).await?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need a harvesting level of 85 to bless the grapes"),
                    )?;
                    return Ok(());
                }
                if (!player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::MONKS_ROBE_TOP.id())?)
                    && (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::MONKS_ROBE_BOTTOM.id())?)
                {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Your faith in Saradomin is not strong enough"),
                    )?;
                    delay(cx, 2).await?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to be wearing the set of monk robes to bless the grapes"),
                    )?;
                    return Ok(());
                }
                let mut repeat: i32 = 1;
                let current_prayer: i32 = player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)?;
                if current_prayer < 1 {
                    player.message(cx, Some("You do not feel devout enough to bless the grapes"))?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("Try recharging your prayer points"))?;
                    return Ok(());
                }
                if nn(&config(cx)?)?.batch_progression(cx)? {
                    repeat = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, ItemId::GRAPES.id())?
                        .min(current_prayer);
                }
                startbatch(cx, repeat)?;
                self.batch_power(
                    cx,
                    player,
                    Some(Item::new(cx, ItemId::GRAPES.id())?),
                    ItemId::GRAPES_OF_SARADOMIN.id(),
                    "You bless the grapes".to_string(),
                )
                .await?;
                return Ok(());
            } else if compare_items_ids(cx, item1, item2, ItemId::GRAPES.id(), ItemId::UNHOLY_SYMBOL_OF_ZAMORAK.id())? {
                if nn(&player.get_location(cx)?)?.is_in_saradomin_monks_place(cx)? {
                    let monk: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::MONK.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        TimeUnit::SECONDS.to_millis(cx, 120)? as i32,
                    )?;
                    if monk.is_some() {
                        delay_none(cx).await?;
                        npcsay(cx, Some(player), monk, &["You better stop cursing around on Zamoraks name"]).await?;
                        delay_none(cx).await?;
                        nn(&monk)?.set_chasing(cx, Some(player))?;
                        return Ok(());
                    }
                } else if !nn(&player.get_location(cx)?)?.is_in_zamorak_monks_place(cx)? {
                    player.message(cx, Some("Nothing seems to occur"))?;
                    return Ok(());
                }
                if player.get_level(cx, skill::harvesting(cx)?.id(cx)?)? < 85 {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Your harvesting level is not high enough"),
                    )?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("to hold cursed grapes and they would just wither"),
                    )?;
                    delay(cx, 2).await?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need a harvesting level of 85 to curse the grapes"),
                    )?;
                    return Ok(());
                }
                if (!player
                    .get_carried_items(cx)?
                    .get_equipment(cx)?
                    .has_equipped(cx, ItemId::ROBE_OF_ZAMORAK_TOP.id())?)
                    && (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::ROBE_OF_ZAMORAK_BOTTOM.id())?)
                {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Your faith in Zamorak is not strong enough"),
                    )?;
                    delay(cx, 2).await?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to be wearing the set of zamorak robes to curse the grapes"),
                    )?;
                    return Ok(());
                }
                let mut repeat: i32 = 1;
                let current_prayer: i32 = player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)?;
                if current_prayer < 1 {
                    player.message(cx, Some("You do not feel devout enough to curse the grapes"))?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("Try recharging your prayer points"))?;
                    return Ok(());
                }
                if nn(&config(cx)?)?.batch_progression(cx)? {
                    repeat = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, ItemId::GRAPES.id())?
                        .min(current_prayer);
                }
                startbatch(cx, repeat)?;
                self.batch_power(
                    cx,
                    player,
                    Some(Item::new(cx, ItemId::GRAPES.id())?),
                    ItemId::GRAPES_OF_ZAMORAK.id(),
                    "You curse the grapes".to_string(),
                )
                .await?;
                return Ok(());
            } else if compare_items_ids(cx, item1, item2, ItemId::GRAPES_OF_SARADOMIN.id(), ItemId::JUG_OF_WATER.id())?
            {
                self.make_powerful_wine(cx, player, item1, item2, ItemId::WINE_OF_SARADOMIN.id()).await?;
            } else if compare_items_ids(cx, item1, item2, ItemId::GRAPES_OF_ZAMORAK.id(), ItemId::JUG_OF_WATER.id())? {
                self.make_powerful_wine(cx, player, item1, item2, ItemId::WINE_OF_ZAMORAK.id()).await?;
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        if compare_items_ids(cx, item1, item2, ItemId::GRAPES.id(), ItemId::HOLY_SYMBOL_OF_SARADOMIN.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::GRAPES.id(), ItemId::UNHOLY_SYMBOL_OF_ZAMORAK.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::GRAPES_OF_SARADOMIN.id(), ItemId::JUG_OF_WATER.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::GRAPES_OF_ZAMORAK.id(), ItemId::JUG_OF_WATER.id())? {
            return Ok(true);
        }
        return Ok(false);
    }
}
