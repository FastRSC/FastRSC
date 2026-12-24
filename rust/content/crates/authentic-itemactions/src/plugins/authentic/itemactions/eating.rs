// Translated from fastrsc/content/plugins/authentic/itemactions/Eating.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::hp_update::HpUpdate;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::reset_gnome_cooking;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::starts_with_vowel;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Eating {
    me: Weak<Eating>,
}
impl Eating {
    pub fn new(cx: &Cx) -> Result<Rc<Eating>> {
        Ok(Rc::new_cyclic(|me| Eating { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Eating> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_max_boost(
        &self,
        cx: &Cx,
        player: Player,
        affected_stat: i32,
        percentage_increase: i32,
        modifier: i32,
    ) -> Result<i32> {
        let max_stat: i32 = player.get_skills(cx)?.get_max_stat(cx, affected_stat)?;
        let max_boost_stat: i32 = (max_stat
            + data_conversions::round_up(
                cx,
                ((player.get_skills(cx)?.get_max_stat(cx, affected_stat)? as f64) / 100.0)
                    * (percentage_increase as f64),
            )?)
            + modifier;
        return Ok(max_boost_stat);
    }
    pub async fn handle_kebab(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        let rand: i32 = data_conversions::random(cx, 0, 31)?;
        let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
        player.player_server_message(cx, MessageType::QUEST, Some("You eat the Kebab"))?;
        let mut hp_restored: i32 = 0;
        if rand == 0 {
            // 1/32 or 3% chance chance of 2-4 damage (can never kill)
            player.player_server_message(cx, MessageType::QUEST, Some("That tasted a bit dodgy"))?;
            player.message(cx, Some("You feel a bit ill"))?;
            if player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? > 2 {
                let dmg: i32 = data_conversions::random(cx, 2, 4)?;
                let new_hp: i32 = (player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? - dmg).max(1);
                player.get_skills(cx)?.set_level_i32_i32_bool(cx, skill::hits(cx)?.id(cx)?, new_hp, send_update)?;
                if !send_update {
                    player.get_skills(cx)?.send_update_all(cx)?;
                }
            }
        } else if rand <= 1 {
            // 1/32 or 3% chance to heal 30 hits and gaining 1-3 levels att, str, def
            player.player_server_message(cx, MessageType::QUEST, Some("Wow that was an amazing kebab!"))?;
            player.message(cx, Some("You feel slightly invigorated"))?;
            let boost: i32 = data_conversions::random(cx, 1, 3)?;
            let skills: Arr<i32> =
                arr![skill::attack(cx)?.id(cx)?, skill::strength(cx)?.id(cx)?, skill::defense(cx)?.id(cx)?,];
            let mut boosted: bool = false;
            for skill in skills.to_vec() {
                if player.get_skills(cx)?.get_level(cx, skill)? <= player.get_skills(cx)?.get_max_stat(cx, skill)? {
                    player.get_skills(cx)?.set_level_i32_i32_bool(
                        cx,
                        skill,
                        player.get_skills(cx)?.get_level(cx, skill)? + boost,
                        send_update,
                    )?;
                    boosted = true;
                }
            }
            if (!send_update) && boosted {
                player.get_skills(cx)?.send_update_all(cx)?;
            }
            hp_restored = 30;
        } else if rand <= 8 {
            // 7/32 or 21% chance of healing 10-20 hits
            player.player_server_message(cx, MessageType::QUEST, Some("That was a good kebab"))?;
            delay(cx, 2).await?;
            player.message(cx, Some("You feel a lot better"))?;
            hp_restored = data_conversions::random(cx, 10, 20)?;
        } else if rand <= 28 {
            // 20/32 or 62% chance of healing 10% max hits
            player.player_server_message(cx, MessageType::QUEST, Some("It heals some health"))?;
            hp_restored = (player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)? * 10) / 100;
        } else {
            // 3/32 or 9% that does nothing
            player.player_server_message(cx, MessageType::QUEST, Some("The kebab didn't seem to do a lot"))?;
            hp_restored = 0;
        }
        if (hp_restored > 0)
            && (player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?
                < player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?)
        {
            let mut new_stat: i32 = player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? + hp_restored;
            if new_stat > player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)? {
                new_stat = player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?;
            }
            player.get_skills(cx)?.set_level_i32_i32_bool(cx, skill::hits(cx)?.id(cx)?, new_stat, send_update)?;
            if !send_update {
                player.get_skills(cx)?.send_update_all(cx)?;
            }
        }
        Ok(())
    }
    pub async fn handle_tasty_kebab(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        thinkbubble(cx, Some(item))?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("You eat the {}", nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)),
        )?;
        player.player_server_message(cx, MessageType::QUEST, Some("It heals some health"))?;
        match data_conversions::random(cx, 0, 2)? {
            0 => {
                say(cx, Some(player), None, &["Yummmmm!"]).await?;
            }
            1 => {
                say(cx, Some(player), None, &["Oh, so nice!!!"]).await?;
            }
            2 => {
                say(cx, Some(player), None, &["Lovely!"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
    // cakes, pies and pizzas (except plain pizza) are eaten partially
    pub fn eaten_by_parts(&self, cx: &Cx, player: Player, item: Item) -> Result<bool> {
        let eaten_by_parts: Arr<i32> = arr![
            ItemId::CAKE.id(),
            ItemId::PARTIAL_CAKE.id(),
            ItemId::CHOCOLATE_CAKE.id(),
            ItemId::PARTIAL_CHOCOLATE_CAKE.id(),
            ItemId::SLICE_OF_CAKE.id(),
            ItemId::ROCK_CAKE.id(),
            ItemId::APPLE_PIE.id(),
            ItemId::HALF_AN_APPLE_PIE.id(),
            ItemId::REDBERRY_PIE.id(),
            ItemId::HALF_A_REDBERRY_PIE.id(),
            ItemId::MEAT_PIE.id(),
            ItemId::HALF_A_MEAT_PIE.id(),
            ItemId::PUMPKIN_PIE.id(),
            ItemId::HALF_A_PUMPKIN_PIE.id(),
            ItemId::WHITE_PUMPKIN_PIE.id(),
            ItemId::HALF_A_WHITE_PUMPKIN_PIE.id(),
            ItemId::MEAT_PIZZA.id(),
            ItemId::HALF_MEAT_PIZZA.id(),
            ItemId::ANCHOVIE_PIZZA.id(),
            ItemId::HALF_ANCHOVIE_PIZZA.id(),
            ItemId::PINEAPPLE_PIZZA.id(),
            ItemId::HALF_PINEAPPLE_PIZZA.id(),
        ];
        // Cakes
        // Pies
        // Pizzas
        return Ok(data_conversions::in_array(cx, Some(eaten_by_parts.clone()), item.get_catalog_id(cx)?)?);
    }
    pub fn add_food_result(&self, cx: &Cx, player: Player, id: i32) -> Result<()> {
        if id == ItemId::MEAT_PIZZA.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::HALF_MEAT_PIZZA.id())?))?;
        } else if id == ItemId::ANCHOVIE_PIZZA.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::HALF_ANCHOVIE_PIZZA.id())?))?;
        } else if id == ItemId::PINEAPPLE_PIZZA.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::HALF_PINEAPPLE_PIZZA.id())?))?;
        } else if id == ItemId::CAKE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::PARTIAL_CAKE.id())?))?;
        } else if id == ItemId::PARTIAL_CAKE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::SLICE_OF_CAKE.id())?))?;
        } else if id == ItemId::CHOCOLATE_CAKE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::PARTIAL_CHOCOLATE_CAKE.id())?))?;
        } else if id == ItemId::PARTIAL_CHOCOLATE_CAKE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::CHOCOLATE_SLICE.id())?))?;
        } else if id == ItemId::APPLE_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::HALF_AN_APPLE_PIE.id())?))?;
        } else if id == ItemId::HALF_AN_APPLE_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::PIE_DISH.id())?))?;
        } else if id == ItemId::REDBERRY_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::HALF_A_REDBERRY_PIE.id())?))?;
        } else if id == ItemId::HALF_A_REDBERRY_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::PIE_DISH.id())?))?;
        } else if id == ItemId::MEAT_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::HALF_A_MEAT_PIE.id())?))?;
        } else if id == ItemId::HALF_A_MEAT_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::PIE_DISH.id())?))?;
        } else if id == ItemId::LILYS_PUMPKIN_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::HALF_A_LILYS_PUMPKIN_PIE.id())?))?;
        } else if id == ItemId::HALF_A_LILYS_PUMPKIN_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::PIE_DISH.id())?))?;
        } else if id == ItemId::PUMPKIN_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::HALF_A_PUMPKIN_PIE.id())?))?;
        } else if id == ItemId::HALF_A_PUMPKIN_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::PIE_DISH.id())?))?;
        } else if id == ItemId::WHITE_PUMPKIN_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::HALF_A_WHITE_PUMPKIN_PIE.id())?))?;
        } else if id == ItemId::HALF_A_WHITE_PUMPKIN_PIE.id() {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::PIE_DISH.id())?))?;
        } else if (((id == ItemId::STEW.id()) || (id == ItemId::CURRY.id()))
            || (id == ItemId::SPECIAL_CURRY_UNUSED.id()))
            || (id == ItemId::SEAWEED_SOUP.id())
        {
            let _ =
                player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::BOWL.id())?))?;
        }
        Ok(())
    }
    pub fn hits_cape_heal(&self, cx: &Cx, player: Player) -> Result<i32> {
        let skillcape_heal: i32 = skill_capes::should_activate_int(cx, player, ItemId::HITS_CAPE)?;
        match skillcape_heal {
            3 => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@lre@Your Hits cape allows you to gain a lot more nourishment from the food"),
                )?;
                return Ok(6);
            }
            2 => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@lre@Your Hits cape allows you to gain some more nourishment from the food"),
                )?;
                return Ok(4);
            }
            1 => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@lre@Your Hits cape allows you to gain a little more nourishment from the food"),
                )?;
                return Ok(2);
            }
            _ => {
                return Ok(0);
            }
        }
        #[allow(unreachable_code)]
        {
            unreachable!("Java's control flow does not reach here")
        }
    }
}
impl OpInvTrigger for Eating {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok((((item.is_edible(cx, player.get_world(cx)?)?
            || (item.get_catalog_id(cx)? == ItemId::ROTTEN_APPLES.id()))
            || (item.get_catalog_id(cx)? == ItemId::FISH_OIL.id()))
            || (item.get_catalog_id(cx)? == ItemId::SWEETENED_SLICES.id()))
            || (item.get_catalog_id(cx)? == ItemId::SWEETENED_CHUNKS.id()));
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.is_edible(cx, player.get_world(cx)?)? || (item.get_catalog_id(cx)? == ItemId::ROTTEN_APPLES.id()) {
                if item.get_item_status(cx)?.get_noted(cx)? {
                    return Ok(());
                }
                let to_remove: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                    cx,
                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                        cx,
                        item.get_catalog_id(cx)?,
                        Some(false),
                    )?,
                )?;
                if player.get_carried_items(cx)?.remove(cx, to_remove)? == ((-1) as i64) {
                    return Ok(());
                }
                action_sender::send_sound(cx, player, Some("eat"))?;
                let id: i32 = item.get_catalog_id(cx)?;
                let mut gave_message: bool = false;
                let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
                let mut gave_boost: bool = false;
                if ((id == ItemId::SPECIAL_DEFENSE_CABBAGE.id()) || (id == ItemId::CABBAGE.id()))
                    || (id == ItemId::RED_CABBAGE.id())
                {
                    if id == ItemId::SPECIAL_DEFENSE_CABBAGE.id() {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "You eat the {}",
                                fastrsc_java::string::to_lower_case(
                                    &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                )
                            )),
                        )?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("It seems to taste nicer than normal"),
                        )?;
                        let lv: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::defense(cx)?.id(cx)?)?;
                        let new_stat: i32 = player.get_skills(cx)?.get_level(cx, skill::defense(cx)?.id(cx)?)? + 1;
                        if new_stat <= (lv + 1) {
                            player.get_skills(cx)?.set_level_i32_i32_bool(
                                cx,
                                skill::defense(cx)?.id(cx)?,
                                new_stat,
                                send_update,
                            )?;
                            if !send_update {
                                player.get_skills(cx)?.send_update_all(cx)?;
                            }
                        }
                    } else {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "You eat the {}. Yuck!",
                                fastrsc_java::string::to_lower_case(
                                    &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                )
                            )),
                        )?;
                        player.player_server_message(cx, MessageType::QUEST, Some("It heals some health anyway"))?;
                    }
                    gave_message = true;
                } else if id == ItemId::KEBAB.id() {
                    self.handle_kebab(cx, player, item).await?;
                    //Player already healed at this point. End plugin early.
                    return Ok(());
                } else if id == ItemId::TASTY_UGTHANKI_KEBAB.id() {
                    self.handle_tasty_kebab(cx, player, item).await?;
                    gave_message = true;
                } else if id == ItemId::COOKED_OOMLIE_MEAT_PARCEL.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You eat the prepared Oomlie meat in Palm leaf parcel"),
                    )?;
                    player.message(cx, Some("It tastes very gamey !"))?;
                    gave_message = true;
                } else if id == ItemId::SPINACH_ROLL.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the spinach roll"))?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("It tastes a bit weird, but fills you up"),
                    )?;
                    if player.get_config(cx)?.spinach_roll_boosts(cx)? {
                        let potted_max: i32 = self.get_max_boost(cx, player, skill::strength(cx)?.id(cx)?, 10, 2)?;
                        if player.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)? < (potted_max + 5) {
                            player.get_skills(cx)?.set_level_i32_i32_bool(
                                cx,
                                skill::strength(cx)?.id(cx)?,
                                player.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)? + 5,
                                send_update,
                            )?;
                            gave_boost = true;
                        }
                    }
                } else if (id == ItemId::CHOCOLATE_BOMB.id()) || (id == ItemId::GNOME_WAITER_CHOCOLATE_BOMB.id()) {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the choc bomb"))?;
                    player.message(cx, Some("it tastes great"))?;
                } else if (id == ItemId::VEGBALL.id()) || (id == ItemId::GNOME_WAITER_VEGBALL.id()) {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the veg ball"))?;
                    player.message(cx, Some("it tastes quite good"))?;
                } else if (id == ItemId::WORM_HOLE.id()) || (id == ItemId::GNOME_WAITER_WORM_HOLE.id()) {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "You eat the {}",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    say(cx, Some(player), None, &["yuck"]).await?;
                    player.message(cx, Some("that was awful"))?;
                } else if (id == ItemId::TANGLED_TOADS_LEGS.id())
                    || (id == ItemId::GNOME_WAITER_TANGLED_TOADS_LEGS.id())
                {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the tangled toads legs"))?;
                    player.message(cx, Some("it tastes.....slimey"))?;
                } else if id == ItemId::ROCK_CAKE.id() {
                    // authentic does not send message to quest tab
                    mes(
                        cx,
                        &[format!(
                            "You eat the {}",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )
                        .as_str()],
                    )?;
                    say(cx, Some(player), None, &["Ow! I nearly broke a tooth!"]).await?;
                    player.message(cx, Some("You feel strangely heavier and more tired"))?;
                } else if id == ItemId::EQUA_LEAVES.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You eat the leaves..chewy but tasty"),
                    )?;
                } else if id == ItemId::DWELLBERRIES.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the berrys..quite tasty"))?;
                } else if id == ItemId::LEMON.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the lemon ..it's very sour"))?;
                } else if id == ItemId::LEMON_SLICES.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You eat the lemon slices ..they're very sour"),
                    )?;
                } else if id == ItemId::DICED_LEMON.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You eat the lemon cubes ..they're very sour"),
                    )?;
                } else if id == ItemId::LIME.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the lime ..it's quite sour"))?;
                } else if (id == ItemId::LIME_SLICES.id()) || (id == ItemId::LIME_CHUNKS.id()) {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "You eat the {}..they're quite sour",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                } else if id == ItemId::GRAPEFRUIT.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You eat the grapefruit ...it's somewhat bitter"),
                    )?;
                } else if id == ItemId::GRAPEFRUIT_SLICES.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You eat the grapefruit slices ...they're somewhat bitter"),
                    )?;
                } else if id == ItemId::DICED_GRAPEFRUIT.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You eat the grapefruit cubes ...they're somewhat bitter"),
                    )?;
                } else if id == ItemId::ORANGE.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the orange ...yum"))?;
                } else if id == ItemId::ORANGE_SLICES.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the orange slices ...yum"))?;
                } else if id == ItemId::DICED_ORANGE.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the orange cubes ...yum"))?;
                } else if id == ItemId::FRESH_PINEAPPLE.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the pineapple ...yum"))?;
                } else if id == ItemId::PINEAPPLE_CHUNKS.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the pineapple chunks ..yum"))?;
                } else if id == ItemId::CREAM.id() {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You eat the cream..you get some on your nose"),
                    )?;
                } else if id == ItemId::COOKEDMEAT.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the meat"))?;
                } else if id == ItemId::GNOMEBOWL.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the gnome bowl"))?;
                    player.message(cx, Some("it's pretty tastless"))?;
                    reset_gnome_cooking(cx, player)?;
                } else if id == ItemId::GNOMECRUNCHIE.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You eat the gnome crunchies"))?;
                    reset_gnome_cooking(cx, player)?;
                } else if (id == ItemId::CHEESE_AND_TOMATO_BATTA.id())
                    || (id == ItemId::GNOME_WAITER_CHEESE_AND_TOMATO_BATTA.id())
                {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You eat the cheese and tomato batta"),
                    )?;
                    player.message(cx, Some("it's quite tasty"))?;
                } else if (((id == ItemId::TOAD_BATTA.id()) || (id == ItemId::GNOME_WAITER_TOAD_BATTA.id()))
                    || (id == ItemId::WORM_BATTA.id()))
                    || (id == ItemId::GNOME_WAITER_WORM_BATTA.id())
                {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "You eat the {}",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    player.message(cx, Some("it's a bit chewy"))?;
                } else if (((id == ItemId::FRUIT_BATTA.id()) || (id == ItemId::GNOME_WAITER_FRUIT_BATTA.id()))
                    || (id == ItemId::VEG_BATTA.id()))
                    || (id == ItemId::GNOME_WAITER_VEG_BATTA.id())
                {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "You eat the {}",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    player.message(cx, Some("it's tastes pretty good"))?;
                } else if (((id == ItemId::CHOC_CRUNCHIES.id()) || (id == ItemId::GNOME_WAITER_CHOC_CRUNCHIES.id()))
                    || (id == ItemId::SPICE_CRUNCHIES.id()))
                    || (id == ItemId::GNOME_WAITER_SPICE_CRUNCHIES.id())
                {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "You eat the {}",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    player.message(cx, Some("they're very tasty"))?;
                } else if (((id == ItemId::WORM_CRUNCHIES.id()) || (id == ItemId::GNOME_WAITER_WORM_CRUNCHIES.id()))
                    || (id == ItemId::TOAD_CRUNCHIES.id()))
                    || (id == ItemId::GNOME_WAITER_TOAD_CRUNCHIES.id())
                {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "You eat the {}",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    player.message(cx, Some("they're a bit chewy"))?;
                } else if self.eaten_by_parts(cx, player, item)? {
                    let item_name: String = fastrsc_java::string::to_lower_case(
                        &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                    );
                    let mut message: String = "".to_string();
                    let needle_st: String = "half a".to_string();
                    let mut orig_name: String;
                    if item_name.contains("pie") {
                        if item_name.contains(format!("{} ", needle_st).as_str()) {
                            orig_name = text::substring_from(&item_name, 7)?; // "half a "
                        } else if item_name.contains(format!("{}n ", needle_st).as_str()) {
                            orig_name = text::substring_from(&item_name, 8)?; // "half an "
                        } else {
                            // complete pies
                            orig_name = item_name.clone();
                        }
                        message = format!(
                            "You eat half of a{}{}",
                            (if starts_with_vowel(cx, &orig_name)? { "n ".to_string() } else { " ".to_string() }),
                            orig_name
                        );
                    } else if item_name.contains("pizza") {
                        message = "You eat half of the pizza".to_string();
                    } else {
                        // cakes
                        let is_chocolate: bool = item_name.contains("chocolate");
                        if item_name.contains("slice") {
                            message = format!(
                                "You eat the {}",
                                (if is_chocolate {
                                    "chocolate slice".to_string()
                                } else {
                                    "slice of cake".to_string()
                                })
                            );
                        } else if item_name.contains("partial") {
                            message = format!(
                                "You eat some more of the {}cake",
                                (if is_chocolate { "chocolate ".to_string() } else { " ".to_string() })
                            );
                        } else if item_name.contains("cake") {
                            message = format!(
                                "You eat part of the {}cake",
                                (if is_chocolate { "chocolate ".to_string() } else { " ".to_string() })
                            );
                        } else {
                            // shouldn't happen
                            message = format!("You eat the {}", item_name);
                        }
                    }
                    player.player_server_message(cx, MessageType::QUEST, Some(&message))?;
                } else if id == ItemId::ROTTEN_APPLES.id() {
                    // authentic does not give message to quest tab
                    mes(cx, &["you eat an apple"])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), None, &["yuck"]).await?;
                    player.message(cx, Some("it's rotten, you spit it out"))?;
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "You eat the {}",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                }
                let heals: bool = player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?
                    < player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?;
                if heals {
                    let base_heal: i32 = item.eating_heals(cx, player.get_world(cx)?)?;
                    let extra_heal: i32 = if item.can_level_dependent_heal(cx, player.get_world(cx)?)? {
                        player.get_skills(cx)?.get_max_stat(cx, skill::cooking(cx)?.id(cx)?)? / 15
                    } else {
                        0
                    };
                    let mut new_hp: i32 =
                        ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? + base_heal) + extra_heal)
                            + self.hits_cape_heal(cx, player)?;
                    if new_hp > player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)? {
                        new_hp = player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?;
                    }
                    player.get_skills(cx)?.set_level_i32_i32_bool(cx, skill::hits(cx)?.id(cx)?, new_hp, send_update)?;
                }
                if (heals || gave_boost) && (!send_update) {
                    player.get_skills(cx)?.send_update_all(cx)?;
                }
                if heals && (!gave_message) {
                    player.player_server_message(cx, MessageType::QUEST, Some("It heals some health"))?;
                    if nn(&config(cx)?)?.want_parties(cx)? {
                        if player.get_party(cx)?.is_some() {
                            player.get_update_flags(cx)?.set_hp_update(cx, HpUpdate::new(cx, player, 0)?)?;
                            nn(&player.get_party(cx)?)?.send_party(cx)?;
                        }
                    }
                }
                self.add_food_result(cx, player, id)?;
            } else if item.get_catalog_id(cx)? == ItemId::FISH_OIL.id() {
                let id: i32 = item.get_catalog_id(cx)?;
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, id, 1)?))? == ((-1) as i64) {
                    return Ok(());
                }
                action_sender::send_sound(cx, player, Some("eat"))?;
                let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
                player.player_server_message(cx, MessageType::QUEST, Some("You eat the fish oil"))?;
                // Heal
                if player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?
                    < player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?
                {
                    // See if it heals
                    if data_conversions::random(cx, 1, 2)? == 1 {
                        let mut new_hp: i32 = player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? + 1;
                        if new_hp > player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)? {
                            new_hp = player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?;
                        }
                        player.get_skills(cx)?.set_level_i32_i32_bool(
                            cx,
                            skill::hits(cx)?.id(cx)?,
                            new_hp,
                            send_update,
                        )?;
                        if !send_update {
                            player.get_skills(cx)?.send_update_all(cx)?;
                        }
                        player.player_server_message(cx, MessageType::QUEST, Some("It heals some health"))?;
                    } else {
                        player.player_server_message(cx, MessageType::QUEST, Some("You don't feel a difference"))?;
                    }
                }
            } else if (item.get_catalog_id(cx)? == ItemId::SWEETENED_SLICES.id())
                || (item.get_catalog_id(cx)? == ItemId::SWEETENED_CHUNKS.id())
            {
                let id: i32 = item.get_catalog_id(cx)?;
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, id, 1)?))? == ((-1) as i64) {
                    return Ok(());
                }
                action_sender::send_sound(cx, player, Some("eat"))?;
                let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
                player.player_server_message(cx, MessageType::QUEST, Some("You eat the sweetened fruit"))?;
                // Heal
                if player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?
                    < player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?
                {
                    let mut new_hp: i32 = player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?
                        + data_conversions::random(cx, 1, 2)?;
                    if new_hp > player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)? {
                        new_hp = player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?;
                    }
                    player.get_skills(cx)?.set_level_i32_i32_bool(cx, skill::hits(cx)?.id(cx)?, new_hp, send_update)?;
                    if !send_update {
                        player.get_skills(cx)?.send_update_all(cx)?;
                    }
                    player.player_server_message(cx, MessageType::QUEST, Some("It heals some health"))?;
                }
            }
            Ok(())
        })
    }
}
