// Translated from fastrsc/content/plugins/authentic/npcs/portsarim/MonkOfEntrana.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::external::item_definition::ItemDefinition;
use fastrsc_content_api::api::model::container::equipment::EquipmentSlot;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MonkOfEntrana {
    me: Weak<MonkOfEntrana>,
    // This list is only entrana-blocked items with catalog id < 1290 (authentic items)
    pub blocked_items: Field<Arr<i32>>,
    pub blocked_items_only_on_cabbage: Field<Arr<i32>>,
    pub blocked_items_custom: Field<Arr<i32>>,
}
impl MonkOfEntrana {
    pub fn new(cx: &Cx) -> Result<Rc<MonkOfEntrana>> {
        #[allow(unused_mut)]
        let mut this_blocked_items: Arr<i32> = arr![
            ItemId::BRONZE_ARROWS.id(),
            ItemId::IRON_ARROWS.id(),
            ItemId::STEEL_ARROWS.id(),
            ItemId::MITHRIL_ARROWS.id(),
            ItemId::ADAMANTITE_ARROWS.id(),
            ItemId::RUNE_ARROWS.id(),
            ItemId::ICE_ARROWS.id(),
            ItemId::POISON_BRONZE_ARROWS.id(),
            ItemId::POISON_IRON_ARROWS.id(),
            ItemId::POISON_STEEL_ARROWS.id(),
            ItemId::POISON_MITHRIL_ARROWS.id(),
            ItemId::POISON_ADAMANTITE_ARROWS.id(),
            ItemId::POISON_RUNE_ARROWS.id(),
            ItemId::BRONZE_ARROW_HEADS.id(),
            ItemId::IRON_ARROW_HEADS.id(),
            ItemId::STEEL_ARROW_HEADS.id(),
            ItemId::MITHRIL_ARROW_HEADS.id(),
            ItemId::ADAMANTITE_ARROW_HEADS.id(),
            ItemId::RUNE_ARROW_HEADS.id(),
            ItemId::BRONZE_AXE.id(),
            ItemId::IRON_AXE.id(),
            ItemId::STEEL_AXE.id(),
            ItemId::BLACK_AXE.id(),
            ItemId::MITHRIL_AXE.id(),
            ItemId::ADAMANTITE_AXE.id(),
            ItemId::RUNE_AXE.id(),
            ItemId::BRONZE_BATTLE_AXE.id(),
            ItemId::IRON_BATTLE_AXE.id(),
            ItemId::STEEL_BATTLE_AXE.id(),
            ItemId::BLACK_BATTLE_AXE.id(),
            ItemId::MITHRIL_BATTLE_AXE.id(),
            ItemId::ADAMANTITE_BATTLE_AXE.id(),
            ItemId::RUNE_BATTLE_AXE.id(),
            ItemId::DRAGON_AXE.id(),
            ItemId::BATTLESTAFF.id(),
            ItemId::BATTLESTAFF_OF_AIR.id(),
            ItemId::BATTLESTAFF_OF_WATER.id(),
            ItemId::BATTLESTAFF_OF_EARTH.id(),
            ItemId::BATTLESTAFF_OF_FIRE.id(),
            ItemId::ENCHANTED_BATTLESTAFF_OF_AIR.id(),
            ItemId::ENCHANTED_BATTLESTAFF_OF_WATER.id(),
            ItemId::ENCHANTED_BATTLESTAFF_OF_EARTH.id(),
            ItemId::ENCHANTED_BATTLESTAFF_OF_FIRE.id(),
            ItemId::LONGBOW.id(),
            ItemId::OAK_LONGBOW.id(),
            ItemId::WILLOW_LONGBOW.id(),
            ItemId::MAPLE_LONGBOW.id(),
            ItemId::YEW_LONGBOW.id(),
            ItemId::MAGIC_LONGBOW.id(),
            ItemId::SHORTBOW.id(),
            ItemId::OAK_SHORTBOW.id(),
            ItemId::WILLOW_SHORTBOW.id(),
            ItemId::MAPLE_SHORTBOW.id(),
            ItemId::YEW_SHORTBOW.id(),
            ItemId::MAGIC_SHORTBOW.id(),
            ItemId::LEATHER_ARMOUR.id(),
            ItemId::BRONZE_CHAIN_MAIL_BODY.id(),
            ItemId::IRON_CHAIN_MAIL_BODY.id(),
            ItemId::STEEL_CHAIN_MAIL_BODY.id(),
            ItemId::BLACK_CHAIN_MAIL_BODY.id(),
            ItemId::MITHRIL_CHAIN_MAIL_BODY.id(),
            ItemId::ADAMANTITE_CHAIN_MAIL_BODY.id(),
            ItemId::RUNE_CHAIN_MAIL_BODY.id(),
            ItemId::PHOENIX_CROSSBOW.id(),
            ItemId::CROSSBOW.id(),
            ItemId::CROSSBOW_BOLTS.id(),
            ItemId::POISON_CROSSBOW_BOLTS.id(),
            ItemId::OYSTER_PEARL_BOLTS.id(),
            ItemId::OYSTER_PEARL_BOLT_TIPS.id(),
            ItemId::BRONZE_DAGGER.id(),
            ItemId::IRON_DAGGER.id(),
            ItemId::STEEL_DAGGER.id(),
            ItemId::BLACK_DAGGER.id(),
            ItemId::MITHRIL_DAGGER.id(),
            ItemId::ADAMANTITE_DAGGER.id(),
            ItemId::RUNE_DAGGER.id(),
            ItemId::POISONED_BRONZE_DAGGER.id(),
            ItemId::POISONED_IRON_DAGGER.id(),
            ItemId::POISONED_STEEL_DAGGER.id(),
            ItemId::POISONED_BLACK_DAGGER.id(),
            ItemId::POISONED_MITHRIL_DAGGER.id(),
            ItemId::POISONED_ADAMANTITE_DAGGER.id(),
            ItemId::POISONED_RUNE_DAGGER.id(),
            ItemId::DWARF_CANNON_BASE.id(),
            ItemId::DWARF_CANNON_STAND.id(),
            ItemId::DWARF_CANNON_BARRELS.id(),
            ItemId::DWARF_CANNON_FURNACE.id(),
            ItemId::MEDIUM_BRONZE_HELMET.id(),
            ItemId::MEDIUM_IRON_HELMET.id(),
            ItemId::MEDIUM_STEEL_HELMET.id(),
            ItemId::MEDIUM_BLACK_HELMET.id(),
            ItemId::MEDIUM_MITHRIL_HELMET.id(),
            ItemId::MEDIUM_ADAMANTITE_HELMET.id(),
            ItemId::MEDIUM_RUNE_HELMET.id(),
            ItemId::DRAGON_MEDIUM_HELMET.id(),
            ItemId::LARGE_BRONZE_HELMET.id(),
            ItemId::LARGE_IRON_HELMET.id(),
            ItemId::LARGE_STEEL_HELMET.id(),
            ItemId::LARGE_BLACK_HELMET.id(),
            ItemId::LARGE_MITHRIL_HELMET.id(),
            ItemId::LARGE_ADAMANTITE_HELMET.id(),
            ItemId::LARGE_RUNE_HELMET.id(),
            ItemId::BRONZE_MACE.id(),
            ItemId::IRON_MACE.id(),
            ItemId::STEEL_MACE.id(),
            ItemId::BLACK_MACE.id(),
            ItemId::MITHRIL_MACE.id(),
            ItemId::ADAMANTITE_MACE.id(),
            ItemId::RUNE_MACE.id(),
            ItemId::BRONZE_PLATE_MAIL_BODY.id(),
            ItemId::IRON_PLATE_MAIL_BODY.id(),
            ItemId::STEEL_PLATE_MAIL_BODY.id(),
            ItemId::BLACK_PLATE_MAIL_BODY.id(),
            ItemId::MITHRIL_PLATE_MAIL_BODY.id(),
            ItemId::ADAMANTITE_PLATE_MAIL_BODY.id(),
            ItemId::RUNE_PLATE_MAIL_BODY.id(),
            ItemId::BRONZE_PLATE_MAIL_LEGS.id(),
            ItemId::IRON_PLATE_MAIL_LEGS.id(),
            ItemId::STEEL_PLATE_MAIL_LEGS.id(),
            ItemId::BLACK_PLATE_MAIL_LEGS.id(),
            ItemId::MITHRIL_PLATE_MAIL_LEGS.id(),
            ItemId::ADAMANTITE_PLATE_MAIL_LEGS.id(),
            ItemId::RUNE_PLATE_MAIL_LEGS.id(),
            ItemId::BRONZE_PLATE_MAIL_TOP.id(),
            ItemId::IRON_PLATE_MAIL_TOP.id(),
            ItemId::STEEL_PLATE_MAIL_TOP.id(),
            ItemId::BLACK_PLATE_MAIL_TOP.id(),
            ItemId::MITHRIL_PLATE_MAIL_TOP.id(),
            ItemId::ADAMANTITE_PLATE_MAIL_TOP.id(),
            ItemId::RUNE_PLATE_MAIL_TOP.id(),
            ItemId::BRONZE_PLATED_SKIRT.id(),
            ItemId::IRON_PLATED_SKIRT.id(),
            ItemId::STEEL_PLATED_SKIRT.id(),
            ItemId::BLACK_PLATED_SKIRT.id(),
            ItemId::MITHRIL_PLATED_SKIRT.id(),
            ItemId::ADAMANTITE_PLATED_SKIRT.id(),
            ItemId::RUNE_SKIRT.id(),
            ItemId::BRONZE_SCIMITAR.id(),
            ItemId::IRON_SCIMITAR.id(),
            ItemId::STEEL_SCIMITAR.id(),
            ItemId::BLACK_SCIMITAR.id(),
            ItemId::MITHRIL_SCIMITAR.id(),
            ItemId::ADAMANTITE_SCIMITAR.id(),
            ItemId::RUNE_SCIMITAR.id(),
            ItemId::BRONZE_SQUARE_SHIELD.id(),
            ItemId::IRON_SQUARE_SHIELD.id(),
            ItemId::STEEL_SQUARE_SHIELD.id(),
            ItemId::BLACK_SQUARE_SHIELD.id(),
            ItemId::MITHRIL_SQUARE_SHIELD.id(),
            ItemId::ADAMANTITE_SQUARE_SHIELD.id(),
            ItemId::RUNE_SQUARE_SHIELD.id(),
            ItemId::DRAGON_SQUARE_SHIELD.id(),
            ItemId::BRONZE_KITE_SHIELD.id(),
            ItemId::IRON_KITE_SHIELD.id(),
            ItemId::STEEL_KITE_SHIELD.id(),
            ItemId::BLACK_KITE_SHIELD.id(),
            ItemId::MITHRIL_KITE_SHIELD.id(),
            ItemId::ADAMANTITE_KITE_SHIELD.id(),
            ItemId::RUNE_KITE_SHIELD.id(),
            ItemId::WOODEN_SHIELD.id(),
            ItemId::ANTI_DRAGON_BREATH_SHIELD.id(),
            ItemId::BRONZE_SPEAR.id(),
            ItemId::IRON_SPEAR.id(),
            ItemId::STEEL_SPEAR.id(),
            ItemId::MITHRIL_SPEAR.id(),
            ItemId::ADAMANTITE_SPEAR.id(),
            ItemId::RUNE_SPEAR.id(),
            ItemId::POISONED_BRONZE_SPEAR.id(),
            ItemId::POISONED_IRON_SPEAR.id(),
            ItemId::POISONED_STEEL_SPEAR.id(),
            ItemId::POISONED_MITHRIL_SPEAR.id(),
            ItemId::POISONED_ADAMANTITE_SPEAR.id(),
            ItemId::POISONED_RUNE_SPEAR.id(),
            ItemId::BRONZE_2_HANDED_SWORD.id(),
            ItemId::IRON_2_HANDED_SWORD.id(),
            ItemId::STEEL_2_HANDED_SWORD.id(),
            ItemId::BLACK_2_HANDED_SWORD.id(),
            ItemId::MITHRIL_2_HANDED_SWORD.id(),
            ItemId::ADAMANTITE_2_HANDED_SWORD.id(),
            ItemId::RUNE_2_HANDED_SWORD.id(),
            ItemId::BRONZE_SHORT_SWORD.id(),
            ItemId::IRON_SHORT_SWORD.id(),
            ItemId::STEEL_SHORT_SWORD.id(),
            ItemId::BLACK_SHORT_SWORD.id(),
            ItemId::MITHRIL_SHORT_SWORD.id(),
            ItemId::ADAMANTITE_SHORT_SWORD.id(),
            ItemId::RUNE_SHORT_SWORD.id(),
            ItemId::BRONZE_LONG_SWORD.id(),
            ItemId::IRON_LONG_SWORD.id(),
            ItemId::STEEL_LONG_SWORD.id(),
            ItemId::BLACK_LONG_SWORD.id(),
            ItemId::MITHRIL_LONG_SWORD.id(),
            ItemId::ADAMANTITE_LONG_SWORD.id(),
            ItemId::RUNE_LONG_SWORD.id(),
            ItemId::DRAGON_SWORD.id(),
            ItemId::BRONZE_THROWING_DART.id(),
            ItemId::IRON_THROWING_DART.id(),
            ItemId::STEEL_THROWING_DART.id(),
            ItemId::MITHRIL_THROWING_DART.id(),
            ItemId::ADAMANTITE_THROWING_DART.id(),
            ItemId::RUNE_THROWING_DART.id(),
            ItemId::BRONZE_DART_TIPS.id(),
            ItemId::IRON_DART_TIPS.id(),
            ItemId::STEEL_DART_TIPS.id(),
            ItemId::MITHRIL_DART_TIPS.id(),
            ItemId::ADAMANTITE_DART_TIPS.id(),
            ItemId::RUNE_DART_TIPS.id(),
            ItemId::POISONED_BRONZE_THROWING_DART.id(),
            ItemId::POISONED_IRON_THROWING_DART.id(),
            ItemId::POISONED_STEEL_THROWING_DART.id(),
            ItemId::POISONED_MITHRIL_THROWING_DART.id(),
            ItemId::POISONED_ADAMANTITE_THROWING_DART.id(),
            ItemId::POISONED_RUNE_THROWING_DART.id(),
            ItemId::BRONZE_THROWING_KNIFE.id(),
            ItemId::IRON_THROWING_KNIFE.id(),
            ItemId::STEEL_THROWING_KNIFE.id(),
            ItemId::BLACK_THROWING_KNIFE.id(),
            ItemId::MITHRIL_THROWING_KNIFE.id(),
            ItemId::ADAMANTITE_THROWING_KNIFE.id(),
            ItemId::RUNE_THROWING_KNIFE.id(),
            ItemId::POISONED_BRONZE_THROWING_KNIFE.id(),
            ItemId::POISONED_IRON_THROWING_KNIFE.id(),
            ItemId::POISONED_STEEL_THROWING_KNIFE.id(),
            ItemId::POISONED_BLACK_THROWING_KNIFE.id(),
            ItemId::POISONED_MITHRIL_THROWING_KNIFE.id(),
            ItemId::POISONED_ADAMANTITE_THROWING_KNIFE.id(),
            ItemId::POISONED_RUNE_THROWING_KNIFE.id(),
            ItemId::SILVERLIGHT.id(),
            ItemId::STAKE.id(),
            ItemId::EXCALIBUR.id(),
            ItemId::FALADIAN_KNIGHTS_SWORD.id(),
            ItemId::MACE_OF_ZAMORAK.id(),
            ItemId::KHAZARD_HELMET.id(),
            ItemId::KHAZARD_CHAINMAIL.id(),
            ItemId::BLOODY_AXE_OF_ZAMORAK.id(),
            ItemId::CARNILLEAN_ARMOUR.id(),
            ItemId::CATTLE_PROD.id(),
            ItemId::STAFF_OF_IBAN.id(),
            ItemId::STAFF_OF_ARMADYL.id(),
            ItemId::PROTOTYPE_THROWING_DART.id(),
            ItemId::PROTOTYPE_DART_TIP.id(),
        ];
        #[allow(unused_mut)]
        let mut this_blocked_items_only_on_cabbage: Arr<i32> = arr![
            ItemId::PRESENT.id(),
            ItemId::BRONZE_PICKAXE.id(),
            ItemId::IRON_PICKAXE.id(),
            ItemId::STEEL_PICKAXE.id(),
            ItemId::MITHRIL_PICKAXE.id(),
            ItemId::ADAMANTITE_PICKAXE.id(),
            ItemId::RUNE_PICKAXE.id(),
        ];
        #[allow(unused_mut)]
        let mut this_blocked_items_custom: Arr<i32> = arr![
            ItemId::HALLOWEEN_CRACKER.id(),
            ItemId::DRAGON_ARROWS.id(),
            ItemId::POISON_DRAGON_ARROWS.id(),
            ItemId::DRAGON_BOLTS.id(),
            ItemId::POISON_DRAGON_BOLTS.id(),
        ];
        Ok(Rc::new_cyclic(|me| MonkOfEntrana {
            me: me.clone(),
            blocked_items: Field::new(this_blocked_items),
            blocked_items_only_on_cabbage: Field::new(this_blocked_items_only_on_cabbage),
            blocked_items_custom: Field::new(this_blocked_items_custom),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MonkOfEntrana> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn item_is_blocked(&self, cx: &Cx, player: Player, item: Option<Item>) -> Result<bool> {
        if player.get_config(cx)?.want_custom_sprites(cx)?
            && data_conversions::in_array(
                cx,
                Some(self.blocked_items_only_on_cabbage.get()),
                nn(&item)?.get_catalog_id(cx)?,
            )?
        {
            // Disallow certain items with different behaviours than authentic only on Cabbage config
            return Ok(true);
        }
        if nn(&item)?.get_catalog_id(cx)? <= ItemId::SCYTHE.id() {
            // non-custom items, the block list was probably done manually, since Scythe was tested to be an allowed item, and it gives stats.
            // another surprising tested-allowed-item is the Staff of fire.
            // See https://gitlab.com/open-runescape-classic/core/-/issues/2831 for total list of known tested items
            return Ok(data_conversions::in_array(cx, Some(self.blocked_items.get()), nn(&item)?.get_catalog_id(cx)?)?);
        } else {
            // for custom items, we will follow some general rules
            let def: Option<ItemDefinition> = nn(&item)?.get_def(cx, player.get_world(cx)?)?;
            if nn(&def)?.is_wieldable(cx)? {
                // allow anything in neck and cape slot
                if (nn(&def)?.get_wield_position(cx)? == EquipmentSlot::SLOT_NECK.get_index(cx)?)
                    || (nn(&def)?.get_wield_position(cx)? == EquipmentSlot::SLOT_CAPE.get_index(cx)?)
                {
                    return Ok(false);
                }
                // don't allow anything with a ranged level requirement
                if nn(&def)?.get_required_skill_index(cx)? == skill::ranged(cx)?.id(cx)? {
                    return Ok(true);
                }
                // allow anything without melee combat stats and armor, otherwise block
                return Ok(((nn(&def)?.get_weapon_power_bonus(cx)? != 0)
                    || (nn(&def)?.get_weapon_aim_bonus(cx)? != 0))
                    || (nn(&def)?.get_armour_bonus(cx)? != 0));
            }
            return Ok(data_conversions::in_array(
                cx,
                Some(self.blocked_items_custom.get()),
                nn(&item)?.get_catalog_id(cx)?,
            )?);
        }
    }
    pub fn player_not_allowed_on_entrana(&self, cx: &Cx, player: Player) -> Result<bool> {
        {
            for item in player.get_carried_items(cx)?.get_inventory(cx)?.get_items(cx)?.to_vec() {
                if self.item_is_blocked(cx, player, Some(item))? {
                    return Ok(true);
                }
            }
        }
        if nn(&config(cx)?)?.want_equipment_tab(cx)? {
            let mut item: Option<Item> = None;
            {
                let mut i: i32 = 0;
                while i < fastrsc_content_api::api::model::container::equipment::SLOT_COUNT {
                    'next1: {
                        item = player.get_carried_items(cx)?.get_equipment(cx)?.get(cx, i)?;
                        if item.is_none() {
                            break 'next1;
                        }
                        if self.item_is_blocked(cx, player, item)? {
                            return Ok(true);
                        }
                    }
                    i += 1;
                }
            }
        }
        return Ok(false);
    }
}
impl OpLocTrigger for MonkOfEntrana {
    fn on_op_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        game_object: GameObject,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let monk: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MONK_OF_ENTRANA_PORTSARIM.id(), 10)?;
            if monk.is_some() {
                nn(&monk)?.initialize_talk_script(cx, player)?;
            } else {
                player.message(cx, Some("I need to speak to the monk before boarding the ship."))?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, game_object: GameObject, command: String) -> Result<bool> {
        return Ok(((game_object.get_id(cx)? == SceneryId::SHIP_BACK_ENTRANA.id())
            || (game_object.get_id(cx)? == SceneryId::SHIP_MIDDLE_ENTRANA.id()))
            || (game_object.get_id(cx)? == SceneryId::SHIP_FRONT_ENTRANA.id()));
    }
}
impl TalkNpcTrigger for MonkOfEntrana {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::MONK_OF_ENTRANA_PORTSARIM.id())
            || (npc.get_id(cx)? == NpcId::MONK_OF_ENTRANA_UNRELEASED.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)? {
                return Ok(());
            }
            if npc.get_id(cx)? == NpcId::MONK_OF_ENTRANA_PORTSARIM.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Are you looking to take passage to our holy island?",
                        "If so your weapons and armour must be left behind",
                    ],
                )
                .await?;
                if multi(cx, player, Some(npc), &["No I don't wish to go", "Yes, Okay I'm ready to go"]).await? == 1 {
                    mes(cx, &["The monk quickly searches you"])?;
                    delay(cx, 5).await?;
                    if self.player_not_allowed_on_entrana(cx, player)? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Sorry we cannow allow you on to our island",
                                "Make sure you are not carrying weapons or armour please",
                            ],
                        )
                        .await?;
                    } else {
                        mes(cx, &["You board the ship"])?;
                        delay(cx, 5).await?;
                        player.teleport_i32_i32_bool(cx, 418, 570, false)?;
                        delay(cx, 3).await?;
                        mes(cx, &["The ship arrives at Entrana"])?;
                    }
                }
            } else if npc.get_id(cx)? == NpcId::MONK_OF_ENTRANA_UNRELEASED.id() {
                // This code does not run, it is hypothetical & not based on reality.
                // There is not a spawn of this monk anywhere.
                npcsay(cx, Some(player), Some(npc), &["Are you looking to take passage back to port sarim?"]).await?;
                if multi(cx, player, Some(npc), &["No I don't wish to go", "Yes, Okay I'm ready to go"]).await? == 1 {
                    mes(cx, &["You board the ship"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 264, 660, false)?;
                    delay(cx, 3).await?;
                    mes(cx, &["The ship arrives at Port Sarim"])?;
                    delay(cx, 3).await?;
                }
                return Ok(());
            }
            Ok(())
        })
    }
}
// Arrows
// Poison Arrows
// Arrow Heads
// Woodcutting Axes
// Battle Axes
// Battle Staves
// Bows (can be made but not brought)
// Chain Mail Body
// unconfirmed
// Cross Bows
// Crossbow Bolts
// Daggers
// Poisoned Daggers
// Dwarf Cannon
// Helmets
// probably
// Maces
// Plate mail bodies
// Plate mail legs
// plate mail tops
// plated skirts
// scimitars
// shields
// probably
// Spears & poisoned
// 2h, short, long swords
// Throwing Dart & tips & poisoned (untested)
// Throwing knife & poisoned (untested)
// Quest Weapons (mostly untested)
// confirmed blocked
// unreleased
// unreleased
// can't wear it anyway but maybe the monk would say something
// unconfirmed
/* Assuming they forgot to block quest items after some point...
ItemId.MACHETTE.id(),
ItemId.A_SILVER_DAGGER.id(),
ItemId.STAFF_OF_ZAMORAK.id(),
ItemId.STAFF_OF_GUTHIX.id(),
ItemId.STAFF_OF_SARADOMIN.id(),
ItemId.DAGGER.id(),
ItemId.DARK_DAGGER.id(),
ItemId.GLOWING_DARK_DAGGER.id(),
 */
// Scythe was allowed.
// weapons can come out on cabbage config
// weapons can come out
