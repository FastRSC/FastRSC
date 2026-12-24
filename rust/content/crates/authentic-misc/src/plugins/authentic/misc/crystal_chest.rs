// Translated from fastrsc/content/plugins/authentic/misc/CrystalChest.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CrystalChest {
    me: Weak<CrystalChest>,
    pub crystal_chest: Field<i32>,
    pub crystal_chest_open: Field<i32>,
}
impl CrystalChest {
    pub fn new(cx: &Cx) -> Result<Rc<CrystalChest>> {
        #[allow(unused_mut)]
        let mut this_crystal_chest: i32 = 248;
        #[allow(unused_mut)]
        let mut this_crystal_chest_open: i32 = 247;
        Ok(Rc::new_cyclic(|me| CrystalChest {
            me: me.clone(),
            crystal_chest: Field::new(this_crystal_chest),
            crystal_chest_open: Field::new(this_crystal_chest_open),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CrystalChest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for CrystalChest {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == self.crystal_chest.get());
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == self.crystal_chest.get() {
                player.message(cx, Some("the chest is locked"))?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for CrystalChest {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(
            (item.get_catalog_id(cx)? == ItemId::CRYSTAL_KEY.id()) && (obj.get_id(cx)? == self.crystal_chest.get())
        );
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::CRYSTAL_KEY.id()) && (obj.get_id(cx)? == self.crystal_chest.get()) {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CRYSTAL_KEY.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let respawn_time: i32 = nn(&config(cx)?)?.scaled_game_ms(cx, 1000)? as i32;
                player.message(cx, Some("you unlock the chest with your key"))?;
                changeloc(cx, Some(obj), respawn_time, self.crystal_chest_open.get())?;
                player.message(cx, Some("You find some treasure in the chest"))?;
                let loot: List<Item> = List::new();
                loot.add(Item::new_i32_i32(cx, ItemId::UNCUT_DRAGONSTONE.id(), 1)?);
                let percent: i32 = data_conversions::random(cx, 0, 10000)?;
                if percent < 26 {
                    loot.add(Item::new_i32_i32(cx, ItemId::RUNE_PLATE_MAIL_LEGS.id(), 1)?);
                } else if percent < 132 {
                    loot.add(Item::new_i32_i32(cx, ItemId::ADAMANTITE_SQUARE_SHIELD.id(), 1)?);
                } else if percent < 407 {
                    loot.add(Item::new_i32_i32(cx, ItemId::IRON_ORE_CERTIFICATE.id(), 30)?);
                } else if percent < 733 {
                    loot.add(Item::new_i32_i32(cx, ItemId::TOOTH_KEY_HALF.id(), 1)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::COINS.id(), 750)?);
                } else if percent < 1084 {
                    loot.add(Item::new_i32_i32(cx, ItemId::RUNITE_BAR.id(), 3)?);
                } else if percent < 1451 {
                    loot.add(Item::new_i32_i32(cx, ItemId::LOOP_KEY_HALF.id(), 1)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::COINS.id(), 750)?);
                } else if percent < 1874 {
                    loot.add(Item::new_i32_i32(cx, ItemId::RUBY.id(), 2)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::DIAMOND.id(), 2)?);
                } else if percent < 2529 {
                    loot.add(Item::new_i32_i32(cx, ItemId::COAL_CERTIFICATE.id(), 20)?);
                } else if percent < 3302 {
                    loot.add(Item::new_i32_i32(cx, ItemId::FIRE_RUNE.id(), 50)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::WATER_RUNE.id(), 50)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::AIR_RUNE.id(), 50)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::EARTH_RUNE.id(), 50)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::MIND_RUNE.id(), 50)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::BODY_RUNE.id(), 50)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::DEATH_RUNE.id(), 10)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::NATURE_RUNE.id(), 10)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::CHAOS_RUNE.id(), 10)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::LAW_RUNE.id(), 10)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::COSMIC_RUNE.id(), 10)?);
                } else if percent < 4359 {
                    loot.add(Item::new_i32_i32(cx, ItemId::RAW_SWORDFISH_CERTIFICATE.id(), 1)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::COINS.id(), 1000)?);
                } else if percent < 8328 {
                    loot.add(Item::new_i32_i32(cx, ItemId::SPINACH_ROLL.id(), 1)?);
                    loot.add(Item::new_i32_i32(cx, ItemId::COINS.id(), 2000)?);
                }
                for i in loot.to_vec() {
                    if (i.get_amount(cx)? > 1) && (!nn(&i.get_def(cx, player.get_world(cx)?)?)?.is_stackable(cx)?) {
                        {
                            let mut x: i32 = 0;
                            while x < i.get_amount(cx)? {
                                let _ = player
                                    .get_carried_items(cx)?
                                    .get_inventory(cx)?
                                    .add(cx, Some(Item::new_i32_i32(cx, i.get_catalog_id(cx)?, 1)?))?;
                                x += 1;
                            }
                        }
                    } else {
                        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(i))?;
                    }
                }
            }
            Ok(())
        })
    }
}
