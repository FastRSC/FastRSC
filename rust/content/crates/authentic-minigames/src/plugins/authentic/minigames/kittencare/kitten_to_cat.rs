// Translated from fastrsc/content/plugins/authentic/minigames/kittencare/KittenToCat.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::minigames::kittencare::kitten_message_solver::KittenMessageSolver;
use crate::plugins::authentic::minigames::kittencare::kitten_state::KittenState;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::mini_game_interface::MiniGameInterface;
use fastrsc_content_api::api::plugins::triggers::cat_growth_trigger::CatGrowthTrigger;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct KittenToCat {
    me: Weak<KittenToCat>,
}
impl KittenToCat {
    pub const BASE_FACTOR: i32 = 16;
    pub fn new(cx: &Cx) -> Result<Rc<KittenToCat>> {
        Ok(Rc::new_cyclic(|me| KittenToCat { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<KittenToCat> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn entertain_cat(&self, cx: &Cx, item: Item, player: Player, is_grown: bool) -> Result<()> {
        if item.get_catalog_id(cx)? == ItemId::BALL_OF_WOOL.id() {
            if !is_grown {
                mes(cx, &["your kitten plays around with the ball of wool"])?;
                delay(cx, 3).await?;
                mes(cx, &["it seems to love pouncing on it"])?;
                delay(cx, 3).await?;
                self.reduce_kittens_loneliness(cx, player)?;
            } else {
                mes(cx, &["your cat plays around with the ball of wool"])?;
                delay(cx, 3).await?;
                mes(cx, &["it seems to love pouncing on it"])?;
                delay(cx, 3).await?;
            }
        } else if item.get_catalog_id(cx)? == ItemId::WOOL.id() {
            if !is_grown {
                mes(cx, &["your kitten plays around with the wool"])?;
                delay(cx, 3).await?;
                mes(cx, &["it seems to be enjoying itself"])?;
                delay(cx, 3).await?;
                self.reduce_kittens_loneliness(cx, player)?;
            } else {
                mes(cx, &["your cat plays around with the wool"])?;
                delay(cx, 3).await?;
                mes(cx, &["it seems to be enjoying itself"])?;
                delay(cx, 3).await?;
            }
        }
        Ok(())
    }
    pub async fn feed_cat(&self, cx: &Cx, item: Item, player: Player, is_grown: bool) -> Result<()> {
        let mut feeded: bool = false;
        match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
            ItemId::MILK => {
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BUCKET.id())?))?;
                if !is_grown {
                    mes(cx, &["you give the kitten the milk"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["the kitten quickly laps it up then licks his paws"])?;
                    delay(cx, 3).await?;
                } else {
                    mes(cx, &["you give the cat the milk"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["the kitten quickly laps it up then licks his paws"])?;
                    delay(cx, 3).await?;
                }
                feeded = true;
            }
            ItemId::RAW_SHRIMP
            | ItemId::RAW_SARDINE
            | ItemId::SEASONED_SARDINE
            | ItemId::SARDINE
            | ItemId::RAW_ANCHOVIES
            | ItemId::RAW_TROUT
            | ItemId::TROUT
            | ItemId::RAW_SALMON
            | ItemId::SALMON
            | ItemId::RAW_TUNA
            | ItemId::TUNA => {
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                if !is_grown {
                    mes(
                        cx,
                        &[
                            format!(
                                "you give the kitten the {}",
                                nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                            .as_str(),
                            "the kitten quickly eats it up then licks his paws",
                        ],
                    )?;
                } else {
                    mes(
                        cx,
                        &[
                            format!(
                                "you give the cat the {}",
                                nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                            .as_str(),
                            "it quickly eat's them up and licks its paws",
                        ],
                    )?;
                }
                feeded = true;
            }
            _ => {}
        }
        if feeded && (!is_grown) {
            self.reduce_kittens_hunger(cx, player)?;
        }
        Ok(())
    }
    pub fn reduce_kittens_loneliness(&self, cx: &Cx, player: Player) -> Result<()> {
        let state: Rc<KittenState> = KittenState::new(cx)?;
        state.load_state(cx, player)?;
        let loneliness: i32 = state.get_loneliness(cx)?;
        if loneliness >= KittenToCat::BASE_FACTOR {
            state.set_loneliness(cx, loneliness - KittenToCat::BASE_FACTOR)?;
            state.save_state(cx, player)?;
        }
        Ok(())
    }
    pub fn reduce_kittens_hunger(&self, cx: &Cx, player: Player) -> Result<()> {
        let state: Rc<KittenState> = KittenState::new(cx)?;
        state.load_state(cx, player)?;
        let hunger: i32 = state.get_hunger(cx)?;
        if hunger >= KittenToCat::BASE_FACTOR {
            state.set_hunger(cx, hunger - KittenToCat::BASE_FACTOR)?;
            state.save_state(cx, player)?;
        }
        Ok(())
    }
    pub fn is_entertainment_for_cat(&self, cx: &Cx, item1: Item, item2: Item) -> Result<bool> {
        return Ok(((compare_items_ids(cx, item1, item2, ItemId::KITTEN.id(), ItemId::BALL_OF_WOOL.id())?
            || compare_items_ids(cx, item1, item2, ItemId::CAT.id(), ItemId::BALL_OF_WOOL.id())?)
            || compare_items_ids(cx, item1, item2, ItemId::KITTEN.id(), ItemId::WOOL.id())?)
            || compare_items_ids(cx, item1, item2, ItemId::CAT.id(), ItemId::WOOL.id())?);
    }
    pub fn is_food_on_cat(&self, cx: &Cx, item1: Item, item2: Item) -> Result<bool> {
        return Ok((((item2.get_catalog_id(cx)? == ItemId::KITTEN.id())
            || (item2.get_catalog_id(cx)? == ItemId::CAT.id()))
            && in_array_object_objects(
                cx,
                Obj::from(item1.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::MILK.id()),
                    Obj::from(ItemId::RAW_SHRIMP.id()),
                    Obj::from(ItemId::RAW_SARDINE.id()),
                    Obj::from(ItemId::SEASONED_SARDINE.id()),
                    Obj::from(ItemId::SARDINE.id()),
                    Obj::from(ItemId::RAW_ANCHOVIES.id()),
                    Obj::from(ItemId::RAW_TROUT.id()),
                    Obj::from(ItemId::TROUT.id()),
                    Obj::from(ItemId::RAW_SALMON.id()),
                    Obj::from(ItemId::SALMON.id()),
                    Obj::from(ItemId::RAW_TUNA.id()),
                    Obj::from(ItemId::TUNA.id()),
                ],
            )?)
            || (((item1.get_catalog_id(cx)? == ItemId::KITTEN.id())
                || (item1.get_catalog_id(cx)? == ItemId::CAT.id()))
                && in_array_object_objects(
                    cx,
                    Obj::from(item2.get_catalog_id(cx)?),
                    &[
                        Obj::from(ItemId::MILK.id()),
                        Obj::from(ItemId::RAW_SHRIMP.id()),
                        Obj::from(ItemId::RAW_SARDINE.id()),
                        Obj::from(ItemId::SEASONED_SARDINE.id()),
                        Obj::from(ItemId::SARDINE.id()),
                        Obj::from(ItemId::RAW_ANCHOVIES.id()),
                        Obj::from(ItemId::RAW_TROUT.id()),
                        Obj::from(ItemId::TROUT.id()),
                        Obj::from(ItemId::RAW_SALMON.id()),
                        Obj::from(ItemId::SALMON.id()),
                        Obj::from(ItemId::RAW_TUNA.id()),
                        Obj::from(ItemId::TUNA.id()),
                    ],
                )?));
    }
}
impl MiniGameInterface for KittenToCat {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::minigames::KITTEN_CARE);
    }
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Kitten Care (members)".to_string()));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward(&self, cx: &Cx, player: Player) -> Result<()> {
        Ok(())
        //mini-quest complete handled already
    }
}
impl CatGrowthTrigger for KittenToCat {
    fn block_cat_growth(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KITTEN.id())?);
    }
    fn on_cat_growth<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KITTEN.id())? {
                // no events in memory, check in cache
                let state: Rc<KittenState> = KittenState::new(cx)?;
                state.load_state(cx, player)?;
                let mut kitten_hunger: i32 = state.get_hunger(cx)?;
                let mut kitten_loneliness: i32 = state.get_loneliness(cx)?;
                let mut kitten_events: i32 = state.get_events(cx)?;
                let change_hunger: i32 = data_conversions::random(cx, 4, 6)?;
                let change_loneliness: i32 = data_conversions::random(cx, 4, 6)?;
                // trigger only if the gauges have passed to the next tenth digit
                let t_hunger: bool = ((num::idiv((kitten_hunger + change_hunger), KittenToCat::BASE_FACTOR)?)
                    - (num::idiv(kitten_hunger, KittenToCat::BASE_FACTOR)?))
                    > 0;
                let t_loneliness: bool =
                    ((num::idiv((kitten_loneliness + change_loneliness), KittenToCat::BASE_FACTOR)?)
                        - (num::idiv(kitten_loneliness, KittenToCat::BASE_FACTOR)?))
                        > 0;
                kitten_hunger += change_hunger;
                kitten_loneliness += change_loneliness;
                let mut messages: List<String> = List::new();
                // hungry and lonely
                if t_hunger && t_loneliness {
                    messages = KittenMessageSolver::messages_combined(cx, kitten_hunger, kitten_loneliness)?;
                    kitten_events += 1;
                } else {
                    // just hungry
                    if t_hunger {
                        messages = KittenMessageSolver::messages_hunger(cx, kitten_hunger)?;
                        kitten_events += 1;
                    } else {
                        // just lonely
                        if t_loneliness {
                            messages = KittenMessageSolver::messages_loneliness(cx, kitten_loneliness)?;
                            kitten_events += 1;
                        }
                    }
                }
                for message in messages.to_vec() {
                    player.message(cx, Some(&message))?;
                }
                // kitten runs off - reset counters
                if (kitten_hunger >= (4 * KittenToCat::BASE_FACTOR))
                    || (kitten_loneliness >= (4 * KittenToCat::BASE_FACTOR))
                {
                    let mut total_released: i32 = 1;
                    if player.get_cache(cx)?.has_key(cx, Some("kittens_released"))? {
                        total_released += player.get_cache(cx)?.get_int(cx, "kittens_released")?;
                    }
                    player.get_cache(cx)?.set(cx, "kittens_released", total_released)?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KITTEN.id())?))?;
                    kitten_events = {
                        kitten_hunger = {
                            kitten_loneliness = 0;
                            kitten_loneliness
                        };
                        kitten_hunger
                    };
                } else {
                    // kitten grows to cat - replace and reset counters
                    if kitten_events >= 32 {
                        let mut total_raised: i32 = 1;
                        if player.get_cache(cx)?.has_key(cx, Some("kittens_raised"))? {
                            total_raised += player.get_cache(cx)?.get_int(cx, "kittens_raised")?;
                        }
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KITTEN.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::CAT.id())?))?;
                        player.get_cache(cx)?.set(cx, "kittens_raised", total_raised)?;
                        kitten_events = {
                            kitten_hunger = {
                                kitten_loneliness = 0;
                                kitten_loneliness
                            };
                            kitten_hunger
                        };
                        mes(cx, &["you're kitten has grown into a healthy cat"])?;
                        delay(cx, 2).await?;
                        mes(cx, &["it can hunt for its self now"])?;
                        delay(cx, 2).await?;
                    }
                }
                state.set_events(cx, kitten_events)?;
                state.set_hunger(cx, kitten_hunger)?;
                state.set_loneliness(cx, kitten_loneliness)?;
                state.save_state(cx, player)?;
            }
            Ok(())
        })
    }
}
impl DropObjTrigger for KittenToCat {
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::KITTEN.id());
    }
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::KITTEN.id() {
                let mut total_released: i32 = 1;
                if player.get_cache(cx)?.has_key(cx, Some("kittens_released"))? {
                    total_released += player.get_cache(cx)?.get_int(cx, "kittens_released")?;
                }
                player.get_cache(cx)?.set(cx, "kittens_released", total_released)?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KITTEN.id())?))?;
                mes(cx, &["you drop the kitten"])?;
                delay(cx, 2).await?;
                mes(cx, &["it's upset and runs away"])?;
                delay_none(cx).await?;
            }
            let state: Rc<KittenState> = KittenState::new(cx)?;
            state.save_state(cx, player)?;
            Ok(())
        })
    }
}
impl OpInvTrigger for KittenToCat {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::KITTEN.id())
            || ((item.get_catalog_id(cx)? == ItemId::CAT.id())
                && player.get_config(cx)?.want_extended_cats_behavior(cx)?));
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
            if item.get_catalog_id(cx)? == ItemId::KITTEN.id() {
                mes(cx, &["you softly stroke the kitten"])?;
                delay(cx, 3).await?;
                mes(cx, &["@yel@kitten:..purr..purr.."])?;
                delay(cx, 3).await?;
                mes(cx, &["the kitten appreciates the attention"])?;
                delay_none(cx).await?;
                self.reduce_kittens_loneliness(cx, player)?;
            } else if (item.get_catalog_id(cx)? == ItemId::CAT.id())
                && nn(&config(cx)?)?.want_extended_cats_behavior(cx)?
            {
                mes(cx, &["you softly stroke the cat"])?;
                delay(cx, 3).await?;
                mes(cx, &["@yel@cat:..purr..purr.."])?;
                delay(cx, 3).await?;
                mes(cx, &["it appreciates the attention"])?;
                delay_none(cx).await?;
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for KittenToCat {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(self.is_food_on_cat(cx, item1, item2)? || self.is_entertainment_for_cat(cx, item1, item2)?);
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
            if self.is_food_on_cat(cx, item1, item2)? || self.is_entertainment_for_cat(cx, item1, item2)? {
                let is_grown_cat: bool = (item1.get_catalog_id(cx)? != ItemId::KITTEN.id())
                    && (item2.get_catalog_id(cx)? != ItemId::KITTEN.id());
                let mut item: Item;
                if is_grown_cat {
                    item = if item1.get_catalog_id(cx)? == ItemId::CAT.id() { item2 } else { item1 };
                } else {
                    item = if item1.get_catalog_id(cx)? == ItemId::KITTEN.id() { item2 } else { item1 };
                }
                if self.is_entertainment_for_cat(cx, item1, item2)? {
                    self.entertain_cat(cx, item, player, is_grown_cat).await?;
                } else if self.is_food_on_cat(cx, item1, item2)? {
                    self.feed_cat(cx, item, player, is_grown_cat).await?;
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for KittenToCat {
    fn block_use_npc(&self, cx: &Cx, player: Player, n: Npc, item: Item) -> Result<bool> {
        //only small rats
        return Ok(((item.get_catalog_id(cx)? == ItemId::KITTEN.id())
            || (item.get_catalog_id(cx)? == ItemId::CAT.id()))
            && (n.get_id(cx)? == NpcId::RAT_WITCHES_POTION.id()));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::KITTEN.id()) && (n.get_id(cx)? == NpcId::RAT_WITCHES_POTION.id()) {
                player.message(cx, Some("it pounces on the rat..."))?;
                if data_conversions::random(cx, 0, 9)? == 0 {
                    n.face(cx, Some(player.into()))?;
                    delay_none(cx).await?;
                    n.remove(cx)?;
                    delay(cx, 2).await?;
                    //possibly non kosher
                    mes(cx, &["...and quickly gobbles it up"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["it returns to your satchel licking it's paws"])?;
                    delay(cx, 3).await?;
                    self.reduce_kittens_loneliness(cx, player)?;
                }
            } else if (item.get_catalog_id(cx)? == ItemId::CAT.id())
                && (n.get_id(cx)? == NpcId::RAT_WITCHES_POTION.id())
            {
                player.message(cx, Some("the cat pounces on the rat..."))?;
                n.face(cx, Some(player.into()))?;
                delay_none(cx).await?;
                n.remove(cx)?;
                delay(cx, 2).await?;
                mes(cx, &["...and quickly gobbles it up"])?;
                delay(cx, 3).await?;
                mes(cx, &["it returns to your satchel licking it's paws"])?;
                delay(cx, 3).await?;
            }
            Ok(())
        })
    }
}
