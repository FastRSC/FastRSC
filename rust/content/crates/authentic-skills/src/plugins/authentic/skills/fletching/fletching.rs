// Translated from fastrsc/content/plugins/authentic/skills/fletching/Fletching.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::external::item_arrow_head_def::ItemArrowHeadDef;
use fastrsc_content_api::api::external::item_bow_string_def::ItemBowStringDef;
use fastrsc_content_api::api::external::item_dart_tip_def::ItemDartTipDef;
use fastrsc_content_api::api::external::item_log_cut_def::ItemLogCutDef;
use fastrsc_content_api::api::model::container::carried_items::CarriedItems;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions;
use fastrsc_content_api::api::plugins::functions::can_receive;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::server_configuration::ServerConfiguration;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Fletching {
    me: Weak<Fletching>,
}
impl Fletching {
    pub const ATTACHMENT_IDS: &'static [i32] = &[
        ItemId::ARROW_SHAFTS.id(),
        ItemId::BRONZE_DART_TIPS.id(),
        ItemId::IRON_DART_TIPS.id(),
        ItemId::STEEL_DART_TIPS.id(),
        ItemId::MITHRIL_DART_TIPS.id(),
        ItemId::ADAMANTITE_DART_TIPS.id(),
        ItemId::RUNE_DART_TIPS.id(),
    ];
    pub const UNSTRUNG_BOWS: &'static [i32] = &[
        ItemId::UNSTRUNG_SHORTBOW.id(),
        ItemId::UNSTRUNG_LONGBOW.id(),
        ItemId::UNSTRUNG_OAK_SHORTBOW.id(),
        ItemId::UNSTRUNG_OAK_LONGBOW.id(),
        ItemId::UNSTRUNG_WILLOW_SHORTBOW.id(),
        ItemId::UNSTRUNG_WILLOW_LONGBOW.id(),
        ItemId::UNSTRUNG_MAPLE_SHORTBOW.id(),
        ItemId::UNSTRUNG_MAPLE_LONGBOW.id(),
        ItemId::UNSTRUNG_YEW_SHORTBOW.id(),
        ItemId::UNSTRUNG_YEW_LONGBOW.id(),
        ItemId::UNSTRUNG_MAGIC_SHORTBOW.id(),
        ItemId::UNSTRUNG_MAGIC_LONGBOW.id(),
    ];
    pub const ARROW_HEADS: &'static [i32] = &[
        ItemId::BRONZE_ARROW_HEADS.id(),
        ItemId::IRON_ARROW_HEADS.id(),
        ItemId::STEEL_ARROW_HEADS.id(),
        ItemId::MITHRIL_ARROW_HEADS.id(),
        ItemId::ADAMANTITE_ARROW_HEADS.id(),
        ItemId::RUNE_ARROW_HEADS.id(),
    ];
    pub const LOG_IDS: &'static [i32] = &[
        ItemId::LOGS.id(),
        ItemId::OAK_LOGS.id(),
        ItemId::WILLOW_LOGS.id(),
        ItemId::MAPLE_LOGS.id(),
        ItemId::YEW_LOGS.id(),
        ItemId::MAGIC_LOGS.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<Fletching>> {
        Ok(Rc::new_cyclic(|me| Fletching { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Fletching> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn attach_feathers(&self, cx: &Cx, player: Player, feathers: Item, attachment: Item) -> Result<()> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        // Determine EXP based on amount + item
        let mut result_id: i32 = 0;
        let mut experience: i32 = 4;
        let mut tip_def: Option<ItemDartTipDef> = None;
        if attachment.get_catalog_id(cx)? == ItemId::ARROW_SHAFTS.id() {
            result_id = ItemId::HEADLESS_ARROWS.id();
        } else if {
            tip_def = player
                .get_world(cx)?
                .get_server(cx)?
                .get_entity_handler(cx)?
                .get_item_dart_tip_def(cx, attachment.get_catalog_id(cx)?)?;
            tip_def
        }
        .is_some()
        {
            result_id = nn(&tip_def)?.get_dart_id(cx)?; // Dart ID
            experience = nn(&tip_def)?.get_exp(cx)?;
        } else {
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = 5;
        }
        startbatch(cx, repeat)?;
        self.batch_feathers(cx, player, Some(feathers), Some(attachment), result_id, experience).await?;
        Ok(())
    }
    pub async fn batch_feathers(
        &self,
        cx: &Cx,
        player: Player,
        mut feathers: Option<Item>,
        mut attachment: Option<Item>,
        result_id: i32,
        experience: i32,
    ) -> Result<()> {
        player.message(
            cx,
            Some(&format!(
                "You attach feathers to some of your {}",
                nn(&nn(&attachment)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
            )),
        )?;
        let config: Option<ServerConfiguration> = functions::config(cx)?;
        let ci: CarriedItems = player.get_carried_items(cx)?;
        feathers = ci.get_inventory(cx)?.get(
            cx,
            ci.get_inventory(cx)?.get_last_index_by_id(cx, nn(&feathers)?.get_catalog_id(cx)?, Some(false))?,
        )?;
        attachment = ci.get_inventory(cx)?.get(
            cx,
            ci.get_inventory(cx)?.get_last_index_by_id(cx, nn(&attachment)?.get_catalog_id(cx)?, Some(false))?,
        )?;
        if feathers.is_none() || attachment.is_none() {
            return Ok(());
        }
        let mut loop_amount: i32 = 10.min(nn(&feathers)?.get_amount(cx)?);
        loop_amount = loop_amount.min(nn(&attachment)?.get_amount(cx)?);
        let authentic_client_updates: bool = !nn(&functions::config(cx)?)?.custom_improvements(cx)?;
        let mut times_looped: i32 = 0;
        {
            let mut i: i32 = 0;
            while i < loop_amount {
                if self.check_fatigue(cx, player)? {
                    return Ok(());
                }
                let _ = ci.remove_item_bool(
                    cx,
                    Some(Item::new_i32_i32(cx, nn(&feathers)?.get_catalog_id(cx)?, 1)?),
                    authentic_client_updates,
                )?;
                let _ = ci.remove_item_bool(
                    cx,
                    Some(Item::new_i32_i32(cx, nn(&attachment)?.get_catalog_id(cx)?, 1)?),
                    authentic_client_updates,
                )?;
                let _ = ci.get_inventory(cx)?.add_item_bool(
                    cx,
                    Some(Item::new(cx, result_id)?),
                    authentic_client_updates,
                )?;
                if authentic_client_updates {
                    player.inc_exp(cx, skill::fletching(cx)?.id(cx)?, experience, true)?;
                }
                times_looped += 1;
                i += 1;
            }
        }
        if !authentic_client_updates {
            action_sender::send_inventory(cx, Some(player))?;
            player.inc_exp(cx, skill::fletching(cx)?.id(cx)?, experience * times_looped, true)?;
        }
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_feathers(cx, player, feathers, attachment, result_id, experience)).await?;
        }
        Ok(())
    }
    pub async fn do_arrow_heads(
        &self,
        cx: &Cx,
        player: Player,
        headless_arrows: Item,
        arrow_heads: Item,
    ) -> Result<()> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        let head_def: Option<ItemArrowHeadDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_item_arrow_head_def(cx, arrow_heads.get_catalog_id(cx)?)?;
        if head_def.is_none() {
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::fletching(cx)?.id(cx)?)? < nn(&head_def)?.get_req_level(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "You need a fletching skill of {} or above to do that",
                    nn(&head_def)?.get_req_level(cx)?
                )),
            )?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "You attach {} to some of your arrows",
                fastrsc_java::string::to_lower_case(
                    &nn(&arrow_heads.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                )
            )),
        )?;
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = 5;
        }
        startbatch(cx, repeat)?;
        self.batch_arrowheads(cx, player, Some(headless_arrows), Some(arrow_heads), head_def).await?;
        Ok(())
    }
    pub async fn batch_arrowheads(
        &self,
        cx: &Cx,
        player: Player,
        mut headless_arrows: Option<Item>,
        mut arrow_heads: Option<Item>,
        head_def: Option<ItemArrowHeadDef>,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, nn(&head_def)?.get_arrow_id(cx)?)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        let ci: CarriedItems = player.get_carried_items(cx)?;
        headless_arrows = ci.get_inventory(cx)?.get(
            cx,
            ci.get_inventory(cx)?.get_last_index_by_id(cx, nn(&headless_arrows)?.get_catalog_id(cx)?, Some(false))?,
        )?;
        arrow_heads = ci.get_inventory(cx)?.get(
            cx,
            ci.get_inventory(cx)?.get_last_index_by_id(cx, nn(&arrow_heads)?.get_catalog_id(cx)?, Some(false))?,
        )?;
        if headless_arrows.is_none() || arrow_heads.is_none() {
            return Ok(());
        }
        let mut loop_amount: i32 = 10.min(nn(&headless_arrows)?.get_amount(cx)?);
        loop_amount = loop_amount.min(nn(&arrow_heads)?.get_amount(cx)?);
        let skill_cape_multiplier: i32 =
            if skill_capes::should_activate(cx, player, ItemId::FLETCHING_CAPE)? { 2 } else { 1 };
        let authentic_client_updates: bool = !nn(&config(cx)?)?.custom_improvements(cx)?;
        let mut times_looped: i32 = 0;
        {
            let mut i: i32 = 0;
            while i < loop_amount {
                if player.get_skills(cx)?.get_level(cx, skill::fletching(cx)?.id(cx)?)?
                    < nn(&head_def)?.get_req_level(cx)?
                {
                    player.message(
                        cx,
                        Some(&format!(
                            "You need a fletching skill of {} or above to do that",
                            nn(&head_def)?.get_req_level(cx)?
                        )),
                    )?;
                    return Ok(());
                }
                if self.check_fatigue(cx, player)? {
                    return Ok(());
                }
                let _ = ci.remove_item_bool(
                    cx,
                    Some(Item::new_i32_i32(cx, nn(&headless_arrows)?.get_catalog_id(cx)?, 1)?),
                    authentic_client_updates,
                )?;
                let _ = ci.remove_item_bool(
                    cx,
                    Some(Item::new_i32_i32(cx, nn(&arrow_heads)?.get_catalog_id(cx)?, 1)?),
                    authentic_client_updates,
                )?;
                let _ = ci.get_inventory(cx)?.add_item_bool(
                    cx,
                    Some(Item::new_i32_i32(cx, nn(&head_def)?.get_arrow_id(cx)?, skill_cape_multiplier)?),
                    authentic_client_updates,
                )?;
                if authentic_client_updates {
                    player.inc_exp(
                        cx,
                        skill::fletching(cx)?.id(cx)?,
                        nn(&head_def)?.get_exp(cx)? * skill_cape_multiplier,
                        true,
                    )?;
                }
                times_looped += 1;
                i += 1;
            }
        }
        if !authentic_client_updates {
            action_sender::send_inventory(cx, Some(player))?;
            player.inc_exp(
                cx,
                skill::fletching(cx)?.id(cx)?,
                (nn(&head_def)?.get_exp(cx)? * skill_cape_multiplier) * times_looped,
                true,
            )?;
        }
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_arrowheads(cx, player, headless_arrows, arrow_heads, head_def)).await?;
        }
        Ok(())
    }
    pub async fn do_bow_string(&self, cx: &Cx, player: Player, bow_string: Item, bow: Item) -> Result<()> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        let string_def: Option<ItemBowStringDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_item_bow_string_def(cx, bow.get_catalog_id(cx)?)?;
        if string_def.is_none() {
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            let bowtimes: i32 =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, bow.get_catalog_id(cx)?, Some(false))?;
            let stringtimes: i32 = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                cx,
                bow_string.get_catalog_id(cx)?,
                Some(false),
            )?;
            repeat = bowtimes.min(stringtimes);
        }
        startbatch(cx, repeat)?;
        self.batch_stringing(cx, player, Some(bow), Some(bow_string), string_def).await?;
        Ok(())
    }
    pub async fn batch_stringing(
        &self,
        cx: &Cx,
        player: Player,
        mut bow: Option<Item>,
        mut bow_string: Option<Item>,
        string_def: Option<ItemBowStringDef>,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, nn(&string_def)?.get_bow_id(cx)?)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::fletching(cx)?.id(cx)?)? < nn(&string_def)?.get_req_level(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "You need a fletching skill of {} or above to do that",
                    nn(&string_def)?.get_req_level(cx)?
                )),
            )?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        bow = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&bow)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        bow_string = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&bow_string)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if bow.is_none() || bow_string.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, bow_string)?;
        let _ = player.get_carried_items(cx)?.remove(cx, bow)?;
        player.message(cx, Some("You add a string to the bow"))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, nn(&string_def)?.get_bow_id(cx)?, 1)?))?;
        player.inc_exp(cx, skill::fletching(cx)?.id(cx)?, nn(&string_def)?.get_exp(cx)?, true)?;
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay(cx, 2).await?;
            Box::pin(self.batch_stringing(cx, player, bow, bow_string, string_def)).await?;
        }
        Ok(())
    }
    pub async fn do_log_cut(&self, cx: &Cx, player: Player, knife: Item, log: Item) -> Result<()> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        let cut_def: Option<ItemLogCutDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_item_log_cut_def(cx, log.get_catalog_id(cx)?)?;
        if cut_def.is_none() {
            return Ok(());
        }
        let log_config: bool = nn(&config(cx)?)?.more_shafts_per_better_log(cx)?;
        player.message(cx, Some("What would you like to make?"))?;
        let options: Arr<Option<String>> = if log_config {
            arr![
                Some("Make arrow shafts".to_string()),
                Some("Make shortbow".to_string()),
                Some("Make longbow".to_string()),
            ]
        } else {
            if log.get_catalog_id(cx)? == ItemId::LOGS.id() {
                arr![
                    Some("Make arrow shafts".to_string()),
                    Some("Make shortbow".to_string()),
                    Some("Make longbow".to_string()),
                ]
            } else {
                arr![Some("Make shortbow".to_string()), Some("Make longbow".to_string()),]
            }
        };
        let mut type_: i32 = multi_player_strs(cx, player, &options.to_vec()).await?;
        if (type_ < 0) || (type_ > options.len()) {
            return Ok(());
        }
        if (options.len() == 2) && (type_ >= 0) {
            type_ += 1;
        }
        let mut req_lvl: i32 = 0;
        let mut exp: i32 = 0;
        let mut amount: i32 = 0;
        req_lvl = {
            exp = {
                amount = 0;
                amount
            };
            exp
        };
        let mut id: i32 = ItemId::NOTHING.id();
        let mut cut_message: Option<String> = None;
        match type_ {
            0 => {
                id = ItemId::ARROW_SHAFTS.id();
                req_lvl = nn(&cut_def)?.get_shaft_lvl(cx)?;
                exp = nn(&cut_def)?.get_shaft_exp(cx)?;
                cut_message = Some(format!(
                    "You carefully cut the wood into {} arrow shafts",
                    self.get_number_of_shafts(cx, player, log.get_catalog_id(cx)?)?
                ));
            }
            1 => {
                id = nn(&cut_def)?.get_shortbow_id(cx)?;
                req_lvl = nn(&cut_def)?.get_shortbow_lvl(cx)?;
                exp = nn(&cut_def)?.get_shortbow_exp(cx)?;
                cut_message = Some("You carefully cut the wood into a shortbow".to_string());
            }
            2 => {
                id = nn(&cut_def)?.get_longbow_id(cx)?;
                req_lvl = nn(&cut_def)?.get_longbow_lvl(cx)?;
                exp = nn(&cut_def)?.get_longbow_exp(cx)?;
                cut_message = Some("You carefully cut the wood into a longbow".to_string());
            }
            _ => {}
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, log.get_catalog_id(cx)?, Some(false))?;
        }
        startbatch(cx, repeat)?;
        self.batch_log_cutting(cx, player, Some(log), id, req_lvl, exp, cut_message.clone()).await?;
        Ok(())
    }
    pub async fn batch_log_cutting(
        &self,
        cx: &Cx,
        player: Player,
        mut log: Option<Item>,
        id: i32,
        req_lvl: i32,
        exp: i32,
        cut_message: Option<String>,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, id)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::fletching(cx)?.id(cx)?)? < req_lvl {
            player.message(cx, Some(&format!("You need a fletching skill of {} or above to do that", req_lvl)))?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        log = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&log)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if log.is_none() {
            return Ok(());
        }
        if player.get_carried_items(cx)?.remove(cx, log)? > ((-1) as i64) {
            player.message(cx, cut_message.as_deref())?;
            give(
                cx,
                Some(player),
                id,
                if id == ItemId::ARROW_SHAFTS.id() {
                    self.get_number_of_shafts(cx, player, nn(&log)?.get_catalog_id(cx)?)?
                } else {
                    1
                },
            )?;
            player.inc_exp(cx, skill::fletching(cx)?.id(cx)?, exp, true)?;
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay(cx, 2).await?;
            Box::pin(self.batch_log_cutting(cx, player, log, id, req_lvl, exp, cut_message.clone())).await?;
        }
        Ok(())
    }
    pub fn get_number_of_shafts(&self, cx: &Cx, player: Player, log_id: i32) -> Result<i32> {
        if !nn(&config(cx)?)?.more_shafts_per_better_log(cx)? {
            return Ok(10);
        }
        {
            let mut i: i32 = 0;
            while i < Arr::of(Fletching::LOG_IDS).len() {
                if log_id == Arr::of(Fletching::LOG_IDS).get(i)? {
                    return Ok(10 + (i * 5));
                }
                i += 1;
            }
        }
        return Ok(10);
    }
    pub async fn do_pearl_cut(&self, cx: &Cx, player: Player, chisel: Item, pearl: Item) -> Result<()> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        let mut amount: i32 = 0;
        if pearl.get_catalog_id(cx)? == ItemId::QUEST_OYSTER_PEARLS.id() {
            amount = 25;
        } else if pearl.get_catalog_id(cx)? == ItemId::OYSTER_PEARLS.id() {
            amount = 2;
        } else {
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(());
        }
        let amt: i32 = amount;
        let exp: i32 = 25;
        let pearl_id: i32 = pearl.get_catalog_id(cx)?;
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, pearl_id, Some(false))?;
        }
        startbatch(cx, repeat)?;
        self.batch_pearl_cutting(cx, player, Some(pearl), amount).await?;
        Ok(())
    }
    pub async fn batch_pearl_cutting(
        &self,
        cx: &Cx,
        player: Player,
        mut pearl: Option<Item>,
        amount: i32,
    ) -> Result<()> {
        if player.get_skills(cx)?.get_level(cx, skill::fletching(cx)?.id(cx)?)? < 34 {
            player.message(cx, Some("You need a fletching skill of 34 to do that"))?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        pearl = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&pearl)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if pearl.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, nn(&pearl)?.get_catalog_id(cx)?)?))?;
        player.message(cx, Some("you chisel the pearls into small bolt tips"))?;
        give(cx, Some(player), ItemId::OYSTER_PEARL_BOLT_TIPS.id(), amount)?;
        player.inc_exp(cx, skill::fletching(cx)?.id(cx)?, 100, true)?;
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_pearl_cutting(cx, player, pearl, amount)).await?;
        }
        Ok(())
    }
    pub async fn do_bolt_make(&self, cx: &Cx, player: Player, bolts: Item, tips: Item) -> Result<()> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        if tips.get_catalog_id(cx)? != ItemId::OYSTER_PEARL_BOLT_TIPS.id() {
            // not pearl tips
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(());
        }
        let mut repeat: i32 = 1; // 1 + 1000 for authentic behaviour
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = 5;
        }
        startbatch(cx, repeat)?;
        self.batch_bolts(cx, player, Some(bolts), Some(tips)).await?;
        Ok(())
    }
    pub async fn batch_bolts(
        &self,
        cx: &Cx,
        player: Player,
        mut bolts: Option<Item>,
        mut tips: Option<Item>,
    ) -> Result<()> {
        let config: Option<ServerConfiguration> = functions::config(cx)?;
        let ci: CarriedItems = player.get_carried_items(cx)?;
        bolts = ci
            .get_inventory(cx)?
            .get(cx, ci.get_inventory(cx)?.get_last_index_by_id(cx, nn(&bolts)?.get_catalog_id(cx)?, Some(false))?)?;
        tips = ci.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&tips)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if bolts.is_none() || tips.is_none() {
            return Ok(());
        }
        let mut loop_count: i32 = 10.min(nn(&bolts)?.get_amount(cx)?);
        loop_count = loop_count.min(nn(&tips)?.get_amount(cx)?);
        let skill_cape_multiplier: i32 =
            if skill_capes::should_activate(cx, player, ItemId::FLETCHING_CAPE)? { 2 } else { 1 };
        let mut times_looped: i32 = 0;
        let authentic_client_updates: bool = !nn(&functions::config(cx)?)?.custom_improvements(cx)?;
        {
            let mut i: i32 = 0;
            while i < loop_count {
                if player.get_skills(cx)?.get_level(cx, skill::fletching(cx)?.id(cx)?)? < 34 {
                    player.message(cx, Some("You need a fletching skill of 34 to do that"))?;
                    return Ok(());
                }
                if self.check_fatigue(cx, player)? {
                    return Ok(());
                }
                let _ = ci.remove_item_bool(
                    cx,
                    Some(Item::new_i32_i32(cx, nn(&bolts)?.get_catalog_id(cx)?, 1)?),
                    authentic_client_updates,
                )?;
                let _ = ci.remove_item_bool(
                    cx,
                    Some(Item::new_i32_i32(cx, nn(&tips)?.get_catalog_id(cx)?, 1)?),
                    authentic_client_updates,
                )?;
                let _ = ci.get_inventory(cx)?.add_item_bool(
                    cx,
                    Some(Item::new_i32_i32(cx, ItemId::OYSTER_PEARL_BOLTS.id(), skill_cape_multiplier)?),
                    authentic_client_updates,
                )?;
                if authentic_client_updates {
                    player.inc_exp(cx, skill::fletching(cx)?.id(cx)?, 25 * skill_cape_multiplier, true)?;
                }
                times_looped += 1;
                i += 1;
            }
        }
        if !authentic_client_updates {
            action_sender::send_inventory(cx, Some(player))?;
            player.inc_exp(cx, skill::fletching(cx)?.id(cx)?, (25 * skill_cape_multiplier) * times_looped, true)?;
        }
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_bolts(cx, player, bolts, tips)).await?;
        }
        Ok(())
    }
    pub fn check_fatigue(&self, cx: &Cx, player: Player) -> Result<bool> {
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                if nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2 {
                    player.message(cx, Some("You are too tired to train"))?;
                    return Ok(true);
                }
            }
        }
        return Ok(false);
    }
}
impl UseInvTrigger for Fletching {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        let item1_id: i32 = item1.get_catalog_id(cx)?;
        let item2_id: i32 = item2.get_catalog_id(cx)?;
        // Adding feathers to shafts / darts.
        if (item1_id == ItemId::FEATHER.id())
            && data_conversions::in_array(cx, Some(Arr::of(Fletching::ATTACHMENT_IDS)), item2.get_catalog_id(cx)?)?
        {
            return Ok(true);
        } else if (item2_id == ItemId::FEATHER.id())
            && data_conversions::in_array(cx, Some(Arr::of(Fletching::ATTACHMENT_IDS)), item1.get_catalog_id(cx)?)?
        {
            return Ok(true);
        // Adding bow strings to unstrung bows.
        } else if (item1_id == ItemId::BOW_STRING.id())
            && data_conversions::in_array(cx, Some(Arr::of(Fletching::UNSTRUNG_BOWS)), item2.get_catalog_id(cx)?)?
        {
            return Ok(true);
        } else if (item2_id == ItemId::BOW_STRING.id())
            && data_conversions::in_array(cx, Some(Arr::of(Fletching::UNSTRUNG_BOWS)), item1.get_catalog_id(cx)?)?
        {
            return Ok(true);
        // Add arrow heads to headless arrows.
        } else if (item1_id == ItemId::HEADLESS_ARROWS.id())
            && data_conversions::in_array(cx, Some(Arr::of(Fletching::ARROW_HEADS)), item2.get_catalog_id(cx)?)?
        {
            return Ok(true);
        } else if (item2_id == ItemId::HEADLESS_ARROWS.id())
            && data_conversions::in_array(cx, Some(Arr::of(Fletching::ARROW_HEADS)), item1.get_catalog_id(cx)?)?
        {
            return Ok(true);
        // Use knife on logs.
        } else if ((item1_id == ItemId::KNIFE.id())
            && data_conversions::in_array(cx, Some(Arr::of(Fletching::LOG_IDS)), item2.get_catalog_id(cx)?)?)
            && (skill::fletching(cx)?.id(cx)? != skill::none(cx)?.id(cx)?)
        {
            return Ok(true);
        } else if ((item2_id == ItemId::KNIFE.id())
            && data_conversions::in_array(cx, Some(Arr::of(Fletching::LOG_IDS)), item1.get_catalog_id(cx)?)?)
            && (skill::fletching(cx)?.id(cx)? != skill::none(cx)?.id(cx)?)
        {
            return Ok(true);
        // Cut oyster pearls.
        } else if (item1_id == ItemId::CHISEL.id())
            && ((item2.get_catalog_id(cx)? == ItemId::QUEST_OYSTER_PEARLS.id())
                || (item2.get_catalog_id(cx)? == ItemId::OYSTER_PEARLS.id()))
        {
            return Ok(true);
        } else if (item2_id == ItemId::CHISEL.id())
            && ((item1.get_catalog_id(cx)? == ItemId::QUEST_OYSTER_PEARLS.id())
                || (item1.get_catalog_id(cx)? == ItemId::OYSTER_PEARLS.id()))
        {
            return Ok(true);
        // Add oyster pearl bolt tips to bolts.
        } else if (item1_id == ItemId::OYSTER_PEARL_BOLT_TIPS.id()) && (item2_id == ItemId::CROSSBOW_BOLTS.id()) {
            return Ok(true);
        } else if (item2_id == ItemId::OYSTER_PEARL_BOLT_TIPS.id()) && (item1_id == ItemId::CROSSBOW_BOLTS.id()) {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let item1_id: i32 = item1.get_catalog_id(cx)?;
            let item2_id: i32 = item2.get_catalog_id(cx)?;
            // Adding feathers to shafts / darts.
            if (item1_id == ItemId::FEATHER.id())
                && data_conversions::in_array(cx, Some(Arr::of(Fletching::ATTACHMENT_IDS)), item2.get_catalog_id(cx)?)?
            {
                self.attach_feathers(cx, player, item1, item2).await?;
            } else if (item2_id == ItemId::FEATHER.id())
                && data_conversions::in_array(cx, Some(Arr::of(Fletching::ATTACHMENT_IDS)), item1.get_catalog_id(cx)?)?
            {
                self.attach_feathers(cx, player, item2, item1).await?;
            // Adding bow strings to unstrung bows.
            } else if (item1_id == ItemId::BOW_STRING.id())
                && data_conversions::in_array(cx, Some(Arr::of(Fletching::UNSTRUNG_BOWS)), item2.get_catalog_id(cx)?)?
            {
                self.do_bow_string(cx, player, item1, item2).await?;
            } else if (item2_id == ItemId::BOW_STRING.id())
                && data_conversions::in_array(cx, Some(Arr::of(Fletching::UNSTRUNG_BOWS)), item1.get_catalog_id(cx)?)?
            {
                self.do_bow_string(cx, player, item2, item1).await?;
            // Add arrow heads to headless arrows.
            } else if (item1_id == ItemId::HEADLESS_ARROWS.id())
                && data_conversions::in_array(cx, Some(Arr::of(Fletching::ARROW_HEADS)), item2.get_catalog_id(cx)?)?
            {
                self.do_arrow_heads(cx, player, item1, item2).await?;
            } else if (item2_id == ItemId::HEADLESS_ARROWS.id())
                && data_conversions::in_array(cx, Some(Arr::of(Fletching::ARROW_HEADS)), item1.get_catalog_id(cx)?)?
            {
                self.do_arrow_heads(cx, player, item2, item1).await?;
            // Use knife on logs.
            } else if ((item1_id == ItemId::KNIFE.id())
                && data_conversions::in_array(cx, Some(Arr::of(Fletching::LOG_IDS)), item2.get_catalog_id(cx)?)?)
                && (skill::fletching(cx)?.id(cx)? != skill::none(cx)?.id(cx)?)
            {
                self.do_log_cut(cx, player, item1, item2).await?;
            } else if ((item2_id == ItemId::KNIFE.id())
                && data_conversions::in_array(cx, Some(Arr::of(Fletching::LOG_IDS)), item1.get_catalog_id(cx)?)?)
                && (skill::fletching(cx)?.id(cx)? != skill::none(cx)?.id(cx)?)
            {
                self.do_log_cut(cx, player, item2, item1).await?;
            // Cut oyster pearls.
            } else if (item1_id == ItemId::CHISEL.id())
                && ((item2.get_catalog_id(cx)? == ItemId::QUEST_OYSTER_PEARLS.id())
                    || (item2.get_catalog_id(cx)? == ItemId::OYSTER_PEARLS.id()))
            {
                self.do_pearl_cut(cx, player, item1, item2).await?;
            } else if (item2_id == ItemId::CHISEL.id())
                && ((item1.get_catalog_id(cx)? == ItemId::QUEST_OYSTER_PEARLS.id())
                    || (item1.get_catalog_id(cx)? == ItemId::OYSTER_PEARLS.id()))
            {
                self.do_pearl_cut(cx, player, item2, item1).await?;
            // Add oyster pearl bolt tips to bolts.
            } else if (item1_id == ItemId::OYSTER_PEARL_BOLT_TIPS.id()) && (item2_id == ItemId::CROSSBOW_BOLTS.id()) {
                self.do_bolt_make(cx, player, item2, item1).await?;
            } else if (item2_id == ItemId::OYSTER_PEARL_BOLT_TIPS.id()) && (item1_id == ItemId::CROSSBOW_BOLTS.id()) {
                self.do_bolt_make(cx, player, item1, item2).await?;
            }
            Ok(())
        })
    }
}
