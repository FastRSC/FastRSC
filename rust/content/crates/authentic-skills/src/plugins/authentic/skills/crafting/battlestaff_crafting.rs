// Translated from fastrsc/content/plugins/authentic/skills/crafting/BattlestaffCrafting.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BattlestaffCrafting {
    me: Weak<BattlestaffCrafting>,
}
impl BattlestaffCrafting {
    pub fn new(cx: &Cx) -> Result<Rc<BattlestaffCrafting>> {
        Ok(Rc::new_cyclic(|me| BattlestaffCrafting { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BattlestaffCrafting> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn can_craft(&self, cx: &Cx, item_one: Item, item_two: Item) -> Result<bool> {
        for c in Battlestaff::values().to_vec() {
            if c.is_valid(cx, item_one.get_catalog_id(cx)?, item_two.get_catalog_id(cx)?)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    pub fn result_item_string(&self, cx: &Cx, combined_item: Option<Battlestaff>) -> Result<String> {
        let mut name: String;
        match nn(&combined_item)? {
            Battlestaff::WATER_BATTLESTAFF => {
                name = "a water battlestaff".to_string();
            }
            Battlestaff::EARTH_BATTLESTAFF => {
                // kosher: didn't say "an earth"
                name = "a earth battlestaff".to_string();
            }
            Battlestaff::FIRE_BATTLESTAFF => {
                name = "a fire battlestaff".to_string();
            }
            Battlestaff::AIR_BATTLESTAFF => {
                name = "an air battlestaff".to_string();
            }
            _ => {
                // unimplemented battlestaff or not known
                name = "this".to_string();
            }
        }
        return Ok(name.clone());
    }
}
impl UseInvTrigger for BattlestaffCrafting {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        mut item1: Item,
        mut item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut combine: Option<Battlestaff> = None;
            for c in Battlestaff::values().to_vec() {
                if c.is_valid(cx, item1.get_catalog_id(cx)?, item2.get_catalog_id(cx)?)? {
                    combine = Some(c);
                }
            }
            if player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)?
                < nn(&combine)?.d(cx)?.required_level.get()
            {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "You need a crafting level of {} to make {}",
                        nn(&combine)?.d(cx)?.required_level.get(),
                        self.result_item_string(cx, combine)?
                    )),
                )?;
                return Ok(());
            }
            item1 = nn(&player.get_carried_items(cx)?.get_inventory(cx)?.get(
                cx,
                player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                    cx,
                    nn(&combine)?.d(cx)?.item_id.get(),
                    Some(false),
                )?,
            )?)?;
            item2 = nn(&player.get_carried_items(cx)?.get_inventory(cx)?.get(
                cx,
                player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                    cx,
                    nn(&combine)?.d(cx)?.item_id_other.get(),
                    Some(false),
                )?,
            )?)?;
            if false || false {
                return Ok(());
            }
            let _ = player.get_carried_items(cx)?.remove(cx, Some(item1))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(item2))?;
            delay_none(cx).await?;
            if nn(&nn(&combine)?.d(cx)?.messages.get())?.len() > 1 {
                mes(cx, &[nn(&nn(&combine)?.d(cx)?.messages.get())?.get(0)?.as_str()])?;
                delay(cx, 3).await?;
            } else {
                player.message(cx, Some(&nn(&nn(&combine)?.d(cx)?.messages.get())?.get(0)?))?;
            }
            give(cx, Some(player), nn(&combine)?.d(cx)?.result_item.get(), 1)?;
            player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, nn(&combine)?.d(cx)?.experience.get(), true)?;
            if nn(&nn(&combine)?.d(cx)?.messages.get())?.len() > 1 {
                player.message(cx, Some(&nn(&nn(&combine)?.d(cx)?.messages.get())?.get(1)?))?;
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(self.can_craft(cx, item1, item2)?);
    }
}
java_enum!(Battlestaff { WATER_BATTLESTAFF, EARTH_BATTLESTAFF, FIRE_BATTLESTAFF, AIR_BATTLESTAFF });
/// The fields of a constant of `Battlestaff`.
pub struct BattlestaffData {
    pub item_id: Field<i32>,
    pub item_id_other: Field<i32>,
    pub result_item: Field<i32>,
    pub experience: Field<i32>,
    pub required_level: Field<i32>,
    pub messages: Field<Option<Arr<String>>>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct BattlestaffConstants(Vec<Rc<BattlestaffData>>);
impl Statics for BattlestaffConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(BattlestaffConstants(vec![
            Battlestaff::make(
                cx,
                ItemId::BATTLESTAFF.id(),
                ItemId::WATER_ORB.id(),
                ItemId::BATTLESTAFF_OF_WATER.id(),
                400,
                54,
                arr!["".to_string(),],
            )?,
            Battlestaff::make(
                cx,
                ItemId::BATTLESTAFF.id(),
                ItemId::EARTH_ORB.id(),
                ItemId::BATTLESTAFF_OF_EARTH.id(),
                450,
                58,
                arr!["".to_string(),],
            )?,
            Battlestaff::make(
                cx,
                ItemId::BATTLESTAFF.id(),
                ItemId::FIRE_ORB.id(),
                ItemId::BATTLESTAFF_OF_FIRE.id(),
                500,
                62,
                arr!["".to_string(),],
            )?,
            Battlestaff::make(
                cx,
                ItemId::BATTLESTAFF.id(),
                ItemId::AIR_ORB.id(),
                ItemId::BATTLESTAFF_OF_AIR.id(),
                550,
                66,
                arr!["".to_string(),],
            )?,
        ]))
    }
}
impl Battlestaff {
    fn make(
        cx: &Cx,
        item_one: i32,
        item_two: i32,
        result_item: i32,
        experience: i32,
        level: i32,
        messages: Arr<String>,
    ) -> Result<Rc<BattlestaffData>> {
        #[allow(unused_mut)]
        let mut this_item_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_item_id_other: i32 = 0;
        #[allow(unused_mut)]
        let mut this_result_item: i32 = 0;
        #[allow(unused_mut)]
        let mut this_experience: i32 = 0;
        #[allow(unused_mut)]
        let mut this_required_level: i32 = 0;
        #[allow(unused_mut)]
        let mut this_messages: Option<Arr<String>> = None;
        this_item_id = item_one;
        this_item_id_other = item_two;
        this_result_item = result_item;
        this_experience = experience;
        this_required_level = level;
        this_messages = Some(messages.clone());
        Ok(Rc::new(BattlestaffData {
            item_id: Field::new(this_item_id),
            item_id_other: Field::new(this_item_id_other),
            result_item: Field::new(this_result_item),
            experience: Field::new(this_experience),
            required_level: Field::new(this_required_level),
            messages: Field::new(this_messages),
        }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<BattlestaffData>> {
        Ok(cx.statics::<BattlestaffConstants>()?.0[self as usize].clone())
    }
    pub fn is_valid(self, cx: &Cx, i: i32, is: i32) -> Result<bool> {
        return Ok(((self.d(cx)?.item_id.get() == i) && (self.d(cx)?.item_id_other.get() == is))
            || ((self.d(cx)?.item_id_other.get() == i) && (self.d(cx)?.item_id.get() == is)));
    }
}
