// Translated from fastrsc/content/plugins/authentic/itemactions/Drinkables.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::constants::skill::Skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addstat;
use fastrsc_content_api::api::plugins::functions::concat;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::healstat;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::isstatup;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::reset_gnome_bartending;
use fastrsc_content_api::api::plugins::functions::substat;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::itemactions::runecraft_potion::RunecraftPotion;
use fastrsc_java::format::Arg;

pub struct Drinkables {
    me: Weak<Drinkables>,
}
impl Drinkables {
    pub fn new(cx: &Cx) -> Result<Rc<Drinkables>> {
        Ok(Rc::new_cyclic(|me| Drinkables { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Drinkables> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn try_give_beer_glass(cx: &Cx, player: Player) -> Result<()> {
        if ((player.get_config(cx)?.restrict_item_id(cx)? >= 0)
            && (player.get_config(cx)?.restrict_item_id(cx)? < ItemId::BEER_GLASS.id()))
            || (player.get_client_limitations(cx)?.max_item_id(cx)? < ItemId::BEER_GLASS.id())
        {
            return Ok(());
        }
        give(cx, Some(player), ItemId::BEER_GLASS.id(), 1)?;
        Ok(())
    }
    pub async fn use_fishing_potion(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        new_item: i32,
        left: i32,
    ) -> Result<()> {
        let affected_stat: i32 = skill::fishing(cx)?.id(cx)?;
        if player.get_config(cx)?.wait_to_reboost(cx)? && isstatup(cx, player.into(), affected_stat)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You already have boosted {}",
                    player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_constants(cx)?
                        .get_skills(cx)?
                        .get_skill_name(cx, affected_stat)?
                )),
            )?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "You drink some of your {}",
                fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
            )),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        // Constant increase by 3 Fishing
        addstat(cx, player, skill::fishing(cx)?.id(cx)?, 3, 0)?;
        delay(cx, 2).await?;
        if left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(cx, Some(&format!("You have {} doses of potion left", left)))?;
        }
        Ok(())
    }
    pub async fn use_cure_potion(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        new_item: i32,
        doses_left: i32,
    ) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "You drink some of your {}",
                fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
            )),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        player.cure(cx)?;
        player.set_cure_poison_protection(cx)?; // 3 minutes.
        delay(cx, 2).await?;
        if doses_left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(cx, Some(&format!("You have {} doses of potion left", doses_left)))?;
        }
        Ok(())
    }
    pub async fn use_poison_antidote_potion(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        new_item: i32,
        doses_left: i32,
    ) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "You drink some of your {} potion",
                fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
            )),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        player.cure(cx)?;
        player.set_antidote_protection(cx)?; // 6 minutes.
        delay(cx, 2).await?;
        if doses_left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(cx, Some(&format!("You have {} doses of potion left", doses_left)))?;
        }
        Ok(())
    }
    pub async fn use_normal_potion_player_item_i32s_i32s_i32s_i32_i32(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        affected_stats: Arr<i32>,
        percentage_increases: Arr<i32>,
        modifiers: Arr<i32>,
        new_item: i32,
        left: i32,
    ) -> Result<()> {
        for affected_stat in affected_stats.to_vec() {
            if player.get_config(cx)?.wait_to_reboost(cx)? && isstatup(cx, player.into(), affected_stat)? {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "You already have boosted {}",
                        player
                            .get_world(cx)?
                            .get_server(cx)?
                            .get_constants(cx)?
                            .get_skills(cx)?
                            .get_skill_name(cx, affected_stat)?
                    )),
                )?;
                return Ok(());
            }
        }
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "You drink some of your {}",
                fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
            )),
        )?;
        for i in 0..affected_stats.len() {
            addstat(cx, player, affected_stats.get(i)?, modifiers.get(i)?, percentage_increases.get(i)?)?;
        }
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        delay(cx, 2).await?;
        if left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "You have {} dose{} of potion left",
                    left,
                    (if left == 1 { "".to_string() } else { "s".to_string() })
                )),
            )?;
        }
        Ok(())
    }
    pub async fn use_normal_potion(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        affected_stat: i32,
        percentage_increase: i32,
        modifier: i32,
        new_item: i32,
        left: i32,
    ) -> Result<()> {
        let mut skill_name: String;
        if affected_stat == skill::ranged(cx)?.id(cx)? {
            skill_name = "ranging".to_string();
        } else {
            skill_name = fastrsc_java::string::to_lower_case(
                &player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_constants(cx)?
                    .get_skills(cx)?
                    .get_skill_name(cx, affected_stat)?,
            );
        }
        if player.get_config(cx)?.wait_to_reboost(cx)? && isstatup(cx, player.into(), affected_stat)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You already have boosted {}", skill_name)),
            )?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(cx, Some(&text::format("You drink some of your %s potion", &[Arg::Str(&skill_name)])?))?;
        addstat(cx, player, affected_stat, modifier, percentage_increase)?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        delay(cx, 2).await?;
        if left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "You have {} dose{} of potion left",
                    left,
                    (if left == 1 { "".to_string() } else { "s".to_string() })
                )),
            )?;
        }
        Ok(())
    }
    pub async fn use_zamorak_potion(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        new_item: i32,
        left: i32,
    ) -> Result<()> {
        let boost_stats: Arr<i32> = arr![skill::attack(cx)?.id(cx)?, skill::strength(cx)?.id(cx)?,];
        for affected_stat in boost_stats.to_vec() {
            if player.get_config(cx)?.wait_to_reboost(cx)? && isstatup(cx, player.into(), affected_stat)? {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "You already have boosted {}",
                        player
                            .get_world(cx)?
                            .get_server(cx)?
                            .get_constants(cx)?
                            .get_skills(cx)?
                            .get_skill_name(cx, affected_stat)?
                    )),
                )?;
                return Ok(());
            }
        }
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(cx, Some("You drink some of the foul liquid"))?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        let is_last_dose: bool = item.get_catalog_id(cx)? == ItemId::ONE_POTION_OF_ZAMORAK.id();
        let common_affected_stats: Arr<i32> = arr![
            skill::attack(cx)?.id(cx)?,
            skill::defense(cx)?.id(cx)?,
            skill::strength(cx)?.id(cx)?,
            skill::hits(cx)?.id(cx)?,
        ];
        let prayer_skills: Arr<Skill> = player.get_skills(cx)?.get_prayer_skills(cx)?;
        let prayer_stats: Arr<i32> = Arr::filled(prayer_skills.len(), 0)?;
        for i in 0..prayer_skills.len() {
            prayer_stats.set(i, prayer_skills.get(i)?.id(cx)?)?;
        }
        let affected_stats: Arr<i32> = concat::<Arr<i32>>(cx, common_affected_stats.clone(), prayer_stats.clone())?;
        let percentage_increase: Arr<i32> = concat::<Arr<i32>>(
            cx,
            arr![20, -10, 12, -10,],
            Arr::from_vec(stream::map(prayer_stats.to_vec(), |x: i32| -> Result<_> { Ok(10) })?),
        )?;
        let mut modifier: Arr<i32>;
        if is_last_dose {
            modifier = concat::<Arr<i32>>(
                cx,
                arr![2, -2, 2, 0,],
                Arr::from_vec(stream::map(prayer_stats.to_vec(), |x: i32| -> Result<_> { Ok(0) })?),
            )?;
        } else {
            modifier = concat::<Arr<i32>>(
                cx,
                arr![4, -4, 2, 0,],
                Arr::from_vec(stream::map(prayer_stats.to_vec(), |x: i32| -> Result<_> { Ok(0) })?),
            )?;
        }
        for i in 0..affected_stats.len() {
            let is_boost: bool = percentage_increase.get(i)? >= 0;
            if is_boost {
                addstat(cx, player, affected_stats.get(i)?, modifier.get(i)?, percentage_increase.get(i)?)?;
            } else {
                substat(cx, player, affected_stats.get(i)?, -modifier.get(i)?, -percentage_increase.get(i)?)?;
            }
        }
        delay(cx, 2).await?;
        if left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "You have {} dose{} of potion left",
                    left,
                    (if left == 1 { "".to_string() } else { "s".to_string() })
                )),
            )?;
        }
        Ok(())
    }
    pub async fn use_prayer_potion(cx: &Cx, player: Player, item: Item, new_item: i32, left: i32) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "You drink some of your {}",
                fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
            )),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        let prayer_skills: Arr<Skill> = player.get_skills(cx)?.get_prayer_skills(cx)?;
        for prayer_stat in prayer_skills.to_vec() {
            // Restore prayer by 25% + 7
            healstat(cx, player, prayer_stat.id(cx)?, 7, 25)?;
        }
        delay(cx, 2).await?;
        if left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "You have {} dose{} of potion left",
                    left,
                    (if left == 1 { "".to_string() } else { "s".to_string() })
                )),
            )?;
        }
        Ok(())
    }
    pub async fn use_stat_restore_potion(cx: &Cx, player: Player, item: Item, new_item: i32, left: i32) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "You drink some of your {}",
                fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
            )),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        // In RSC stat restore potion is only applicable for Attack, Strength, and Defense
        let affected_stats: Arr<i32> =
            arr![skill::attack(cx)?.id(cx)?, skill::defense(cx)?.id(cx)?, skill::strength(cx)?.id(cx)?,];
        for i in 0..affected_stats.len() {
            // Restore by 30% + 10
            healstat(cx, player, affected_stats.get(i)?, 10, 30)?;
        }
        delay(cx, 2).await?;
        if left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "You have {} dose{} of potion left",
                    left,
                    (if left == 1 { "".to_string() } else { "s".to_string() })
                )),
            )?;
        }
        Ok(())
    }
    pub fn handle_spirits(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        mes(
            cx,
            &[format!(
                "You drink the {}",
                fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
            )
            .as_str()],
        )?;
        mes(cx, &["You feel slightly reinvigorated"])?;
        mes(cx, &["And slightly dizzy too"])?;
        // Need more data. Likely would have scaled with level.
        if item.get_catalog_id(cx)? == ItemId::WHISKY.id() {
            substat(cx, player, skill::attack(cx)?.id(cx)?, 6, 0)?;
        } else {
            substat(cx, player, skill::attack(cx)?.id(cx)?, 3, 0)?;
        }
        addstat(cx, player, skill::strength(cx)?.id(cx)?, 5, 0)?;
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 4, 0)?;
        Ok(())
    }
    pub fn handle_cocktail(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        // Need more data. Likely would have scaled with level.
        substat(cx, player, skill::attack(cx)?.id(cx)?, 3, 0)?;
        substat(cx, player, skill::defense(cx)?.id(cx)?, 1, 0)?;
        substat(cx, player, skill::strength(cx)?.id(cx)?, 4, 0)?;
        mes(cx, &["You drink the cocktail"])?;
        mes(cx, &["It tastes awful..yuck"])?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new(cx, ItemId::COCKTAIL_GLASS.id())?))?;
        reset_gnome_bartending(cx, player)?;
        Ok(())
    }
    pub fn handle_fruit_cocktail(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        if item.get_catalog_id(cx)? == ItemId::PINEAPPLE_PUNCH.id() {
            healstat(cx, player, skill::hits(cx)?.id(cx)?, 9, 0)?;
        } else {
            healstat(cx, player, skill::hits(cx)?.id(cx)?, 8, 0)?;
        }
        mes(cx, &["You drink the cocktail"])?;
        mes(cx, &["yum ..it tastes great"])?;
        mes(cx, &["You feel reinvigorated"])?;
        give(cx, Some(player), ItemId::COCKTAIL_GLASS.id(), 1)?;
        Ok(())
    }
    pub fn handle_special_cocktail(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        // heal constant 5 - needs checking
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 5, 0)?;
        // removes 3% + 1 from attack
        substat(cx, player, skill::attack(cx)?.id(cx)?, 1, 3)?;
        // adds 6% + 1 to strength
        addstat(cx, player, skill::strength(cx)?.id(cx)?, 1, 6)?;
        mes(cx, &["You drink the cocktail"])?;
        mes(cx, &["yum ..it tastes great"])?;
        mes(cx, &["although you feel slightly dizzy"])?;
        give(cx, Some(player), ItemId::COCKTAIL_GLASS.id(), 1)?;
        Ok(())
    }
    pub async fn handle_bad_wine(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(cx, Some("You drink the bad wine"))?;
        thinkbubble(cx, Some(item))?;
        give(cx, Some(player), ItemId::JUG.id(), 1)?;
        // removes constant 3
        substat(cx, player, skill::attack(cx)?.id(cx)?, 3, 0)?;
        delay(cx, 2).await?;
        player.message(cx, Some("You start to feel sick"))?;
        Ok(())
    }
    pub fn handle_wine(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        thinkbubble(cx, Some(item))?;
        mes(cx, &["You drink the wine"])?;
        mes(cx, &["It makes you feel a bit dizzy"])?;
        // wine used to be two dose likely before the cooking update of 11 June 2001
        let two_dose_wine: bool = (player.get_config(cx)?.restrict_item_id(cx)? >= 0)
            && (player.get_config(cx)?.restrict_item_id(cx)? < ItemId::CHEESE.id());
        //half-wine set to 1/25k chance
        let rand: i32 = data_conversions::random(cx, 0, 25000)?;
        let is_full_wine: bool = item.get_catalog_id(cx)? == ItemId::WINE.id();
        if is_full_wine && (two_dose_wine || (rand == 0)) {
            give(cx, Some(player), ItemId::HALF_FULL_WINE_JUG.id(), 1)?;
        } else {
            give(cx, Some(player), ItemId::JUG.id(), 1)?;
        }
        let heal_amount: i32 = if (!is_full_wine) || two_dose_wine { 5 } else { 11 };
        let lower_amount: i32 = if (!is_full_wine) || two_dose_wine { 1 } else { 3 };
        healstat(cx, player, skill::hits(cx)?.id(cx)?, heal_amount, 0)?;
        substat(cx, player, skill::attack(cx)?.id(cx)?, lower_amount, 0)?;
        Ok(())
    }
    pub fn handle_chocolaty_milk(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        thinkbubble(cx, Some(item))?;
        player.message(cx, Some("You drink the chocolaty milk"))?;
        give(cx, Some(player), ItemId::BUCKET.id(), 1)?;
        // heal constant 4
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 4, 0)?;
        Ok(())
    }
    pub fn handle_tea(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        thinkbubble(cx, Some(item))?;
        // authentic does not send to quest tab
        player.message(cx, Some("You drink the cup of tea"))?;
        // heal 2% plus 2 to hp
        // if below 50 hits add 3, otherwise add 2
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 2, 2)?;
        // add 2% plus 2 levels to attack
        // if below 50 attack add 2, otherwise add 3
        addstat(cx, player, skill::attack(cx)?.id(cx)?, 2, 2)?;
        Ok(())
    }
    pub fn handle_beer(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        thinkbubble(cx, Some(item))?;
        mes(cx, &["You drink the beer"])?;
        mes(cx, &["You feel slightly reinvigorated"])?;
        mes(cx, &["And slightly dizzy too"])?;
        Drinkables::try_give_beer_glass(cx, player)?;
        // drain 5% + 1 from attack
        substat(cx, player, skill::attack(cx)?.id(cx)?, 1, 5)?;
        // add 2 (constant - needs checking) to strength
        addstat(cx, player, skill::strength(cx)?.id(cx)?, 2, 0)?;
        // heal 1
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 1, 0)?;
        Ok(())
    }
    pub async fn handle_greenmans_ale(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        thinkbubble(cx, Some(item))?;
        mes(cx, &["You drink the greenmans ale"])?;
        Drinkables::try_give_beer_glass(cx, player)?;
        delay(cx, 2).await?;
        mes(cx, &["It has a strange taste"])?;
        // remove 5% from all melee stats
        substat(cx, player, skill::attack(cx)?.id(cx)?, 0, 5)?;
        substat(cx, player, skill::defense(cx)?.id(cx)?, 0, 5)?;
        // only add 1 (constant) to herblaw
        addstat(cx, player, skill::herblaw(cx)?.id(cx)?, 1, 0)?;
        // heal 1
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 1, 0)?;
        Ok(())
    }
    pub async fn handle_wizards_mind_bomb(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        thinkbubble(cx, Some(item))?;
        mes(cx, &["you drink the Wizard's Mind Bomb"])?;
        Drinkables::try_give_beer_glass(cx, player)?;
        delay(cx, 2).await?;
        mes(cx, &["You feel very strange"])?;
        // remove 5% from all melee stats
        substat(cx, player, skill::attack(cx)?.id(cx)?, 0, 5)?;
        substat(cx, player, skill::defense(cx)?.id(cx)?, 0, 5)?;
        substat(cx, player, skill::strength(cx)?.id(cx)?, 0, 5)?;
        let magic_skills: Arr<Skill> = player.get_skills(cx)?.get_magic_skills(cx)?;
        for magic_stat in magic_skills.to_vec() {
            // add 2% plus 2 levels
            // if below 50 magic add 2, otherwise add 3
            addstat(cx, player, magic_stat.id(cx)?, 2, 2)?;
        }
        // heal 1
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 1, 0)?;
        Ok(())
    }
    pub async fn handle_dwarven_stout(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        thinkbubble(cx, Some(item))?;
        mes(cx, &["You drink the Dwarven Stout"])?;
        mes(cx, &["It tastes foul"])?;
        Drinkables::try_give_beer_glass(cx, player)?;
        delay(cx, 3).await?;
        mes(cx, &["It tastes pretty strong too"])?;
        // remove 5% from all melee stats
        substat(cx, player, skill::attack(cx)?.id(cx)?, 0, 5)?;
        substat(cx, player, skill::defense(cx)?.id(cx)?, 0, 5)?;
        substat(cx, player, skill::strength(cx)?.id(cx)?, 0, 5)?;
        // add 1 to mining and smithing (constant)
        addstat(cx, player, skill::smithing(cx)?.id(cx)?, 1, 0)?;
        addstat(cx, player, skill::mining(cx)?.id(cx)?, 1, 0)?;
        // heal 1
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 1, 0)?;
        Ok(())
    }
    pub async fn handle_asgarnian_ale(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        mes(cx, &["You drink the Ale"])?;
        thinkbubble(cx, Some(item))?;
        Drinkables::try_give_beer_glass(cx, player)?;
        delay(cx, 2).await?;
        mes(cx, &["You feel slightly reinvigorated"])?;
        mes(cx, &["And slightly dizzy too"])?;
        // add 5% + 1 to attack
        substat(cx, player, skill::attack(cx)?.id(cx)?, 1, 5)?;
        // add constant 2 strength (needs checking, might have been 1 at low levels)
        addstat(cx, player, skill::strength(cx)?.id(cx)?, 2, 0)?;
        // heal 1
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 1, 0)?;
        Ok(())
    }
    pub async fn handle_dragon_bitter(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        mes(cx, &["You drink the Dragon bitter"])?;
        Drinkables::try_give_beer_glass(cx, player)?;
        thinkbubble(cx, Some(item))?;
        delay(cx, 2).await?;
        mes(cx, &["You feel slightly reinvigorated"])?;
        mes(cx, &["And slightly dizzy too"])?;
        // add 5% + 1 to attack
        substat(cx, player, skill::attack(cx)?.id(cx)?, 1, 5)?;
        // add constant 2 strength (needs checking, might have been 1 at low levels)
        addstat(cx, player, skill::strength(cx)?.id(cx)?, 2, 0)?;
        // heal 1
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 1, 0)?;
        Ok(())
    }
    pub async fn handle_grog(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        mes(cx, &["You drink the Grog"])?;
        thinkbubble(cx, Some(item))?;
        Drinkables::try_give_beer_glass(cx, player)?;
        delay(cx, 2).await?;
        mes(cx, &["You feel slightly reinvigorated"])?;
        mes(cx, &["And slightly dizzy too"])?;
        // XXX: all needs checking - probably should be the same as other regional ales
        // remove constant 6 strength
        substat(cx, player, skill::attack(cx)?.id(cx)?, 6, 0)?;
        // add constant 3 strength
        addstat(cx, player, skill::strength(cx)?.id(cx)?, 3, 0)?;
        // heal 3
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 3, 0)?;
        Ok(())
    }
    pub fn handle_poison_chalice(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        let chance: i32 = data_conversions::random(cx, 0, 5)?;
        let mut needs: i32 = 0;
        match chance {
            0 => {
                // Hits -1 or -3
                substat(
                    cx,
                    player,
                    skill::hits(cx)?.id(cx)?,
                    if data_conversions::random(cx, 0, 1)? == 0 { 1 } else { 3 },
                    0,
                )?;
                player.message(cx, Some("That tasted a bit dodgy. You feel a bit ill"))?;
            }
            1 => {
                // Hits +5%
                healstat(cx, player, skill::hits(cx)?.id(cx)?, 0, 5)?;
                player.message(cx, Some("It heals some health"))?;
            }
            2 => {
                // Crafting +1 Attack & Defence -1
                addstat(cx, player, skill::crafting(cx)?.id(cx)?, 1, 0)?;
                substat(cx, player, skill::attack(cx)?.id(cx)?, 1, 0)?;
                substat(cx, player, skill::defense(cx)?.id(cx)?, 1, 0)?;
                player.message(cx, Some("You feel a little strange"))?;
            }
            3 => {
                // Hits +15% Thieving + 1
                healstat(cx, player, skill::hits(cx)?.id(cx)?, 0, 15)?;
                addstat(cx, player, skill::thieving(cx)?.id(cx)?, 1, 0)?;
                player.message(cx, Some("You feel a lot better"))?;
            }
            4 => {
                // Hits +30% Attack, Defence, Strength +4
                healstat(cx, player, skill::hits(cx)?.id(cx)?, 0, 30)?;
                addstat(cx, player, skill::attack(cx)?.id(cx)?, 4, 0)?;
                addstat(cx, player, skill::strength(cx)?.id(cx)?, 4, 0)?;
                addstat(cx, player, skill::defense(cx)?.id(cx)?, 4, 0)?;
                player.message(cx, Some("Wow that was an amazing!! You feel really invigorated"))?;
            }
            5 => {
                // No effect
                player.message(cx, Some("It has a slight taste of apricot"))?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl OpInvTrigger for Drinkables {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(fastrsc_java::string::equals_ignore_case(&command, "drink")
            && (!in_array(cx, item.get_catalog_id(cx)?, Some(Arr::of(RunecraftPotion::RUNECRAFT_POTIONS)))?));
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        mut item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_item_status(cx)?.get_noted(cx)? {
                return Ok(());
            }
            // act on the last item from inventory
            item = nn(&player.get_carried_items(cx)?.get_inventory(cx)?.get(
                cx,
                player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                    cx,
                    item.get_catalog_id(cx)?,
                    Some(false),
                )?,
            )?)?;
            let id: i32 = item.get_catalog_id(cx)?;
            if (((id == ItemId::BRANDY.id()) || (id == ItemId::VODKA.id())) || (id == ItemId::GIN.id()))
                || (id == ItemId::WHISKY.id())
            {
                Drinkables::handle_spirits(cx, player, item)?;
            } else if ((id == ItemId::HALF_COCKTAIL_GLASS.id()) || (id == ItemId::FULL_COCKTAIL_GLASS.id()))
                || (id == ItemId::ODD_LOOKING_COCKTAIL.id())
            {
                Drinkables::handle_cocktail(cx, player, item)?;
            } else if (((id == ItemId::FRUIT_BLAST.id()) || (id == ItemId::BLURBERRY_BARMAN_FRUIT_BLAST.id()))
                || (id == ItemId::PINEAPPLE_PUNCH.id()))
                || (id == ItemId::BLURBERRY_BARMAN_PINEAPPLE_PUNCH.id())
            {
                Drinkables::handle_fruit_cocktail(cx, player, item)?;
            } else if (((((((((id == ItemId::BLURBERRY_SPECIAL.id())
                || (id == ItemId::BLURBERRY_BARMAN_BLURBERRY_SPECIAL.id()))
                || (id == ItemId::WIZARD_BLIZZARD.id()))
                || (id == ItemId::BLURBERRY_BARMAN_WIZARD_BLIZZARD.id()))
                || (id == ItemId::SGG.id()))
                || (id == ItemId::BLURBERRY_BARMAN_SGG.id()))
                || (id == ItemId::CHOCOLATE_SATURDAY.id()))
                || (id == ItemId::BLURBERRY_BARMAN_CHOCOLATE_SATURDAY.id()))
                || (id == ItemId::DRUNK_DRAGON.id()))
                || (id == ItemId::BLURBERRY_BARMAN_DRUNK_DRAGON.id())
            {
                Drinkables::handle_special_cocktail(cx, player, item)?;
            } else if id == ItemId::BAD_OR_UNFERMENTED_WINE.id() {
                if player.get_config(cx)?.fermented_wine(cx)?
                    || ((player.get_config(cx)?.restrict_item_id(cx)? >= 0)
                        && (player.get_config(cx)?.restrict_item_id(cx)? < ItemId::CHEESE.id()))
                {
                    // item can't be drunk since is treated unfermented wine
                    return Ok(());
                }
                Drinkables::handle_bad_wine(cx, player, item).await?;
            } else if (id == ItemId::HALF_FULL_WINE_JUG.id()) || (id == ItemId::WINE.id()) {
                Drinkables::handle_wine(cx, player, item)?;
            } else if id == ItemId::CHOCOLATY_MILK.id() {
                Drinkables::handle_chocolaty_milk(cx, player, item)?;
            } else if id == ItemId::CUP_OF_TEA.id() {
                Drinkables::handle_tea(cx, player, item)?;
            } else if id == ItemId::BEER.id() {
                Drinkables::handle_beer(cx, player, item)?;
            } else if id == ItemId::GREENMANS_ALE.id() {
                Drinkables::handle_greenmans_ale(cx, player, item).await?;
            } else if id == ItemId::WIZARDS_MIND_BOMB.id() {
                Drinkables::handle_wizards_mind_bomb(cx, player, item).await?;
            } else if id == ItemId::DWARVEN_STOUT.id() {
                Drinkables::handle_dwarven_stout(cx, player, item).await?;
            } else if id == ItemId::ASGARNIAN_ALE.id() {
                Drinkables::handle_asgarnian_ale(cx, player, item).await?;
            } else if id == ItemId::DRAGON_BITTER.id() {
                Drinkables::handle_dragon_bitter(cx, player, item).await?;
            } else if id == ItemId::GROG.id() {
                Drinkables::handle_grog(cx, player, item).await?;
            } else if id == ItemId::POISON_CHALICE.id() {
                Drinkables::handle_poison_chalice(cx, player, item)?;
            } else if id == ItemId::FULL_STRENGTH_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::strength(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::THREE_STRENGTH_POTION.id(),
                    3,
                )
                .await?;
            } else if id == ItemId::THREE_STRENGTH_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::strength(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::TWO_STRENGTH_POTION.id(),
                    2,
                )
                .await?;
            } else if id == ItemId::TWO_STRENGTH_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::strength(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::ONE_STRENGTH_POTION.id(),
                    1,
                )
                .await?;
            } else if id == ItemId::ONE_STRENGTH_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::strength(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::EMPTY_VIAL.id(),
                    0,
                )
                .await?;
            } else if id == ItemId::FULL_ATTACK_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::attack(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::TWO_ATTACK_POTION.id(),
                    2,
                )
                .await?;
            } else if id == ItemId::TWO_ATTACK_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::attack(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::ONE_ATTACK_POTION.id(),
                    1,
                )
                .await?;
            } else if id == ItemId::ONE_ATTACK_POTION.id() {
                self.use_normal_potion(cx, player, item, skill::attack(cx)?.id(cx)?, 10, 3, ItemId::EMPTY_VIAL.id(), 0)
                    .await?;
            } else if id == ItemId::FULL_STAT_RESTORATION_POTION.id() {
                Drinkables::use_stat_restore_potion(cx, player, item, ItemId::TWO_STAT_RESTORATION_POTION.id(), 2)
                    .await?;
            } else if id == ItemId::TWO_STAT_RESTORATION_POTION.id() {
                Drinkables::use_stat_restore_potion(cx, player, item, ItemId::ONE_STAT_RESTORATION_POTION.id(), 1)
                    .await?;
            } else if id == ItemId::ONE_STAT_RESTORATION_POTION.id() {
                Drinkables::use_stat_restore_potion(cx, player, item, ItemId::EMPTY_VIAL.id(), 0).await?;
            } else if id == ItemId::FULL_DEFENSE_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::defense(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::TWO_DEFENSE_POTION.id(),
                    2,
                )
                .await?;
            } else if id == ItemId::TWO_DEFENSE_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::defense(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::ONE_DEFENSE_POTION.id(),
                    1,
                )
                .await?;
            } else if id == ItemId::ONE_DEFENSE_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::defense(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::EMPTY_VIAL.id(),
                    0,
                )
                .await?;
            } else if id == ItemId::FULL_RESTORE_PRAYER_POTION.id() {
                Drinkables::use_prayer_potion(cx, player, item, ItemId::TWO_RESTORE_PRAYER_POTION.id(), 2).await?;
            } else if id == ItemId::TWO_RESTORE_PRAYER_POTION.id() {
                Drinkables::use_prayer_potion(cx, player, item, ItemId::ONE_RESTORE_PRAYER_POTION.id(), 1).await?;
            } else if id == ItemId::ONE_RESTORE_PRAYER_POTION.id() {
                Drinkables::use_prayer_potion(cx, player, item, ItemId::EMPTY_VIAL.id(), 0).await?;
            } else if id == ItemId::FULL_SUPER_ATTACK_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::attack(cx)?.id(cx)?,
                    15,
                    5,
                    ItemId::TWO_SUPER_ATTACK_POTION.id(),
                    2,
                )
                .await?;
            } else if id == ItemId::TWO_SUPER_ATTACK_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::attack(cx)?.id(cx)?,
                    15,
                    5,
                    ItemId::ONE_SUPER_ATTACK_POTION.id(),
                    1,
                )
                .await?;
            } else if id == ItemId::ONE_SUPER_ATTACK_POTION.id() {
                self.use_normal_potion(cx, player, item, skill::attack(cx)?.id(cx)?, 15, 5, ItemId::EMPTY_VIAL.id(), 0)
                    .await?;
            } else if id == ItemId::FULL_FISHING_POTION.id() {
                self.use_fishing_potion(cx, player, item, ItemId::TWO_FISHING_POTION.id(), 2).await?;
            } else if id == ItemId::TWO_FISHING_POTION.id() {
                self.use_fishing_potion(cx, player, item, ItemId::ONE_FISHING_POTION.id(), 1).await?;
            } else if id == ItemId::ONE_FISHING_POTION.id() {
                self.use_fishing_potion(cx, player, item, ItemId::EMPTY_VIAL.id(), 0).await?;
            } else if id == ItemId::FULL_SUPER_STRENGTH_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::strength(cx)?.id(cx)?,
                    15,
                    5,
                    ItemId::TWO_SUPER_STRENGTH_POTION.id(),
                    2,
                )
                .await?;
            } else if id == ItemId::TWO_SUPER_STRENGTH_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::strength(cx)?.id(cx)?,
                    15,
                    5,
                    ItemId::ONE_SUPER_STRENGTH_POTION.id(),
                    1,
                )
                .await?;
            } else if id == ItemId::ONE_SUPER_STRENGTH_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::strength(cx)?.id(cx)?,
                    15,
                    5,
                    ItemId::EMPTY_VIAL.id(),
                    0,
                )
                .await?;
            } else if id == ItemId::FULL_SUPER_DEFENSE_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::defense(cx)?.id(cx)?,
                    15,
                    5,
                    ItemId::TWO_SUPER_DEFENSE_POTION.id(),
                    2,
                )
                .await?;
            } else if id == ItemId::TWO_SUPER_DEFENSE_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::defense(cx)?.id(cx)?,
                    15,
                    5,
                    ItemId::ONE_SUPER_DEFENSE_POTION.id(),
                    1,
                )
                .await?;
            } else if id == ItemId::ONE_SUPER_DEFENSE_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::defense(cx)?.id(cx)?,
                    15,
                    5,
                    ItemId::EMPTY_VIAL.id(),
                    0,
                )
                .await?;
            } else if id == ItemId::FULL_RANGING_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::ranged(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::TWO_RANGING_POTION.id(),
                    2,
                )
                .await?;
            } else if id == ItemId::TWO_RANGING_POTION.id() {
                self.use_normal_potion(
                    cx,
                    player,
                    item,
                    skill::ranged(cx)?.id(cx)?,
                    10,
                    3,
                    ItemId::ONE_RANGING_POTION.id(),
                    1,
                )
                .await?;
            } else if id == ItemId::ONE_RANGING_POTION.id() {
                self.use_normal_potion(cx, player, item, skill::ranged(cx)?.id(cx)?, 10, 3, ItemId::EMPTY_VIAL.id(), 0)
                    .await?;
            } else if id == ItemId::FULL_CURE_POISON_POTION.id() {
                self.use_cure_potion(cx, player, item, ItemId::TWO_CURE_POISON_POTION.id(), 2).await?;
            } else if id == ItemId::TWO_CURE_POISON_POTION.id() {
                self.use_cure_potion(cx, player, item, ItemId::ONE_CURE_POISON_POTION.id(), 1).await?;
            } else if id == ItemId::ONE_CURE_POISON_POTION.id() {
                self.use_cure_potion(cx, player, item, ItemId::EMPTY_VIAL.id(), 0).await?;
            } else if id == ItemId::FULL_POISON_ANTIDOTE.id() {
                self.use_poison_antidote_potion(cx, player, item, ItemId::TWO_POISON_ANTIDOTE.id(), 2).await?;
            } else if id == ItemId::TWO_POISON_ANTIDOTE.id() {
                self.use_poison_antidote_potion(cx, player, item, ItemId::ONE_POISON_ANTIDOTE.id(), 1).await?;
            } else if id == ItemId::ONE_POISON_ANTIDOTE.id() {
                self.use_poison_antidote_potion(cx, player, item, ItemId::EMPTY_VIAL.id(), 0).await?;
            } else if id == ItemId::FULL_POTION_OF_ZAMORAK.id() {
                self.use_zamorak_potion(cx, player, item, ItemId::TWO_POTION_OF_ZAMORAK.id(), 2).await?;
            } else if id == ItemId::TWO_POTION_OF_ZAMORAK.id() {
                self.use_zamorak_potion(cx, player, item, ItemId::ONE_POTION_OF_ZAMORAK.id(), 1).await?;
            } else if id == ItemId::ONE_POTION_OF_ZAMORAK.id() {
                self.use_zamorak_potion(cx, player, item, ItemId::EMPTY_VIAL.id(), 0).await?;
            } else {
                let magic_skills: Arr<Skill> = player.get_skills(cx)?.get_magic_skills(cx)?;
                let magic_stat: Arr<i32> = Arr::filled(magic_skills.len(), 0)?;
                for i in 0..magic_skills.len() {
                    magic_stat.set(i, magic_skills.get(i)?.id(cx)?)?;
                }
                // XXX should consider moving these to inauthentic plugin class
                if id == ItemId::FULL_MAGIC_POTION.id() {
                    self.use_normal_potion_player_item_i32s_i32s_i32s_i32_i32(
                        cx,
                        player,
                        item,
                        magic_stat.clone(),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(10) })?),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(3) })?),
                        ItemId::TWO_MAGIC_POTION.id(),
                        2,
                    )
                    .await?;
                } else if id == ItemId::TWO_MAGIC_POTION.id() {
                    self.use_normal_potion_player_item_i32s_i32s_i32s_i32_i32(
                        cx,
                        player,
                        item,
                        magic_stat.clone(),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(10) })?),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(3) })?),
                        ItemId::ONE_MAGIC_POTION.id(),
                        1,
                    )
                    .await?;
                } else if id == ItemId::ONE_MAGIC_POTION.id() {
                    self.use_normal_potion_player_item_i32s_i32s_i32s_i32_i32(
                        cx,
                        player,
                        item,
                        magic_stat.clone(),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(10) })?),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(3) })?),
                        ItemId::EMPTY_VIAL.id(),
                        0,
                    )
                    .await?;
                } else if id == ItemId::FULL_SUPER_RANGING_POTION.id() {
                    self.use_normal_potion(
                        cx,
                        player,
                        item,
                        skill::ranged(cx)?.id(cx)?,
                        15,
                        5,
                        ItemId::TWO_SUPER_RANGING_POTION.id(),
                        2,
                    )
                    .await?;
                } else if id == ItemId::TWO_SUPER_RANGING_POTION.id() {
                    self.use_normal_potion(
                        cx,
                        player,
                        item,
                        skill::ranged(cx)?.id(cx)?,
                        15,
                        5,
                        ItemId::ONE_SUPER_RANGING_POTION.id(),
                        1,
                    )
                    .await?;
                } else if id == ItemId::ONE_SUPER_RANGING_POTION.id() {
                    self.use_normal_potion(
                        cx,
                        player,
                        item,
                        skill::ranged(cx)?.id(cx)?,
                        15,
                        5,
                        ItemId::EMPTY_VIAL.id(),
                        0,
                    )
                    .await?;
                } else if id == ItemId::FULL_SUPER_MAGIC_POTION.id() {
                    self.use_normal_potion_player_item_i32s_i32s_i32s_i32_i32(
                        cx,
                        player,
                        item,
                        magic_stat.clone(),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(15) })?),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(5) })?),
                        ItemId::TWO_SUPER_MAGIC_POTION.id(),
                        2,
                    )
                    .await?;
                } else if id == ItemId::TWO_SUPER_MAGIC_POTION.id() {
                    self.use_normal_potion_player_item_i32s_i32s_i32s_i32_i32(
                        cx,
                        player,
                        item,
                        magic_stat.clone(),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(15) })?),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(5) })?),
                        ItemId::ONE_SUPER_MAGIC_POTION.id(),
                        1,
                    )
                    .await?;
                } else if id == ItemId::ONE_SUPER_MAGIC_POTION.id() {
                    self.use_normal_potion_player_item_i32s_i32s_i32s_i32_i32(
                        cx,
                        player,
                        item,
                        magic_stat.clone(),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(15) })?),
                        Arr::from_vec(stream::map(magic_stat.to_vec(), |x: i32| -> Result<_> { Ok(5) })?),
                        ItemId::EMPTY_VIAL.id(),
                        0,
                    )
                    .await?;
                } else {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
