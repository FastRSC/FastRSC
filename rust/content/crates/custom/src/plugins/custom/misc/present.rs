// Translated from fastrsc/content/plugins/custom/misc/Present.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::content::drop_table::DropTable;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::say_player_str;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_player_trigger::UsePlayerTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

// TODO: this should likely be removed in favour of more authentic quest-style dialogue
/// The static fields of `Present` that are no constants, one set per world.
pub struct PresentStatics {
    pub cabbage_present_drops: Field<Option<DropTable>>,
    pub open_rsc_present_drops: Field<Option<DropTable>>,
}
impl Statics for PresentStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_cabbage_present_drops: Option<DropTable> = None;
        #[allow(unused_mut)]
        let mut st_open_rsc_present_drops: Option<DropTable> = None;
        st_cabbage_present_drops = Some(DropTable::new(cx)?);
        let holiday_table: DropTable = DropTable::new(cx)?;
        let junk_table: DropTable = DropTable::new(cx)?;
        let bronze_table: DropTable = DropTable::new(cx)?;
        let iron_table: DropTable = DropTable::new(cx)?;
        let steel_table: DropTable = DropTable::new(cx)?;
        let black_table: DropTable = DropTable::new(cx)?;
        let mith_table: DropTable = DropTable::new(cx)?;
        let addy_table: DropTable = DropTable::new(cx)?;
        let rune_table: DropTable = DropTable::new(cx)?;
        let ultra_rare_table: DropTable = DropTable::new(cx)?;
        /*
         * Holiday Items Table
         * Authentic holiday items are meant to be more common
         */
        holiday_table.add_item_drop(cx, ItemId::CHRISTMAS_CRACKER.id(), 1, 32, false)?;
        holiday_table.add_item_drop(cx, ItemId::SANTAS_HAT.id(), 1, 24, false)?;
        holiday_table.add_item_drop(cx, ItemId::CHRISTMAS_CAPE.id(), 1, 9, false)?;
        holiday_table.add_item_drop(cx, ItemId::SANTAS_HAT_BEARD.id(), 1, 9, false)?;
        holiday_table.add_item_drop(cx, ItemId::CHRISTMAS_APRON.id(), 1, 9, false)?;
        holiday_table.add_item_drop(cx, ItemId::SANTAS_GLOVES.id(), 1, 9, false)?;
        holiday_table.add_item_drop(cx, ItemId::SANTAS_MITTENS.id(), 1, 9, false)?;
        holiday_table.add_item_drop(cx, ItemId::SANTAS_SUIT_TOP.id(), 1, 9, false)?;
        holiday_table.add_item_drop(cx, ItemId::SANTAS_SUIT_BOTTOM.id(), 1, 9, false)?;
        holiday_table.add_item_drop(cx, ItemId::GREEN_SANTAS_HAT.id(), 1, 9, false)?;
        holiday_table.add_item_drop(cx, ItemId::RUDOLPHS_ANTLERS.id(), 1, 8, false)?;
        holiday_table.add_item_drop(cx, ItemId::GLASS_MILK.id(), 1, 12, false)?;
        holiday_table.add_item_drop(cx, ItemId::CANE_COOKIE.id(), 1, 12, false)?;
        holiday_table.add_item_drop(cx, ItemId::STAR_COOKIE.id(), 1, 12, false)?;
        holiday_table.add_item_drop(cx, ItemId::TREE_COOKIE.id(), 1, 12, false)?;
        holiday_table.add_item_drop(cx, ItemId::PINK_SANTA_HAT.id(), 1, 9, false)?;
        /*
         * Junk Items
         */
        junk_table.add_item_drop(cx, ItemId::COAL.id(), 1, 128, false)?;
        junk_table.add_item_drop(cx, ItemId::CHOCOLATE_BAR.id(), 1, 16, false)?;
        junk_table.add_item_drop(cx, ItemId::BEER.id(), 1, 16, false)?;
        junk_table.add_item_drop(cx, ItemId::TINDERBOX.id(), 1, 16, false)?;
        junk_table.add_item_drop(cx, ItemId::MILK.id(), 1, 16, false)?;
        junk_table.add_item_drop(cx, ItemId::CHOCOLATY_MILK.id(), 1, 16, false)?;
        junk_table.add_item_drop(cx, ItemId::LOGS.id(), 1, 16, false)?;
        junk_table.add_item_drop(cx, ItemId::CAKE.id(), 1, 16, false)?;
        junk_table.add_item_drop(cx, ItemId::CAKE_TIN.id(), 1, 16, false)?;
        /*
         * Bronze Items
         */
        bronze_table.add_item_drop(cx, ItemId::BRONZE_ARROWS.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_PICKAXE.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_AXE.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_LONG_SWORD.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_PLATE_MAIL_BODY.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_PLATE_MAIL_LEGS.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_PLATE_MAIL_TOP.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_PLATED_SKIRT.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_2_HANDED_SWORD.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_CHAIN_MAIL_BODY.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_SPEAR.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_THROWING_DART.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_THROWING_KNIFE.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_KITE_SHIELD.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_SQUARE_SHIELD.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_BATTLE_AXE.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_DAGGER.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_SCIMITAR.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_SHORT_SWORD.id(), 1, 1, false)?;
        bronze_table.add_item_drop(cx, ItemId::BRONZE_MACE.id(), 1, 1, false)?;
        /*
         * Iron Items
         */
        iron_table.add_item_drop(cx, ItemId::IRON_ARROWS.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_PICKAXE.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_AXE.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_LONG_SWORD.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_PLATE_MAIL_BODY.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_PLATE_MAIL_LEGS.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_PLATE_MAIL_TOP.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_PLATED_SKIRT.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_2_HANDED_SWORD.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_CHAIN_MAIL_BODY.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_SPEAR.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_THROWING_DART.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_THROWING_KNIFE.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_KITE_SHIELD.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_SQUARE_SHIELD.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_BATTLE_AXE.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_DAGGER.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_SCIMITAR.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_SHORT_SWORD.id(), 1, 1, false)?;
        iron_table.add_item_drop(cx, ItemId::IRON_MACE.id(), 1, 1, false)?;
        /*
         * Steel Items
         */
        steel_table.add_item_drop(cx, ItemId::STEEL_ARROWS.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_PICKAXE.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_AXE.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_LONG_SWORD.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_PLATE_MAIL_BODY.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_PLATE_MAIL_LEGS.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_PLATE_MAIL_TOP.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_PLATED_SKIRT.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_2_HANDED_SWORD.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_CHAIN_MAIL_BODY.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_SPEAR.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_THROWING_DART.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_THROWING_KNIFE.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_KITE_SHIELD.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_SQUARE_SHIELD.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_BATTLE_AXE.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_DAGGER.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_SCIMITAR.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_SHORT_SWORD.id(), 1, 1, false)?;
        steel_table.add_item_drop(cx, ItemId::STEEL_MACE.id(), 1, 1, false)?;
        /*
         * Black Items
         */
        black_table.add_item_drop(cx, ItemId::BLACK_AXE.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_LONG_SWORD.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_PLATE_MAIL_BODY.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_PLATE_MAIL_LEGS.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_PLATE_MAIL_TOP.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_PLATED_SKIRT.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_2_HANDED_SWORD.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_CHAIN_MAIL_BODY.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_THROWING_KNIFE.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_KITE_SHIELD.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_SQUARE_SHIELD.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_BATTLE_AXE.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_DAGGER.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_SCIMITAR.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_SHORT_SWORD.id(), 1, 1, false)?;
        black_table.add_item_drop(cx, ItemId::BLACK_MACE.id(), 1, 1, false)?;
        /*
         * Mith Items
         */
        mith_table.add_item_drop(cx, ItemId::MITHRIL_ARROWS.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_PICKAXE.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_AXE.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_LONG_SWORD.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_PLATE_MAIL_BODY.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_PLATE_MAIL_LEGS.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_PLATE_MAIL_TOP.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_PLATED_SKIRT.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_2_HANDED_SWORD.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_CHAIN_MAIL_BODY.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_SPEAR.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_THROWING_DART.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_THROWING_KNIFE.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_KITE_SHIELD.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_SQUARE_SHIELD.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_BATTLE_AXE.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_DAGGER.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_SCIMITAR.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_SHORT_SWORD.id(), 1, 1, false)?;
        mith_table.add_item_drop(cx, ItemId::MITHRIL_MACE.id(), 1, 1, false)?;
        /*
         * Addy Items
         */
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_ARROWS.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_PICKAXE.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_AXE.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_LONG_SWORD.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_PLATE_MAIL_BODY.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_PLATE_MAIL_LEGS.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_PLATE_MAIL_TOP.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_PLATED_SKIRT.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_2_HANDED_SWORD.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_CHAIN_MAIL_BODY.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_SPEAR.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_THROWING_DART.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_THROWING_KNIFE.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_KITE_SHIELD.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_SQUARE_SHIELD.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_BATTLE_AXE.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_DAGGER.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_SCIMITAR.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_SHORT_SWORD.id(), 1, 1, false)?;
        addy_table.add_item_drop(cx, ItemId::ADAMANTITE_MACE.id(), 1, 1, false)?;
        /*
         * Rune Items
         */
        rune_table.add_item_drop(cx, ItemId::RUNE_ARROWS.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_PICKAXE.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_AXE.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_LONG_SWORD.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_PLATE_MAIL_BODY.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_PLATE_MAIL_LEGS.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_PLATE_MAIL_TOP.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_SKIRT.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_2_HANDED_SWORD.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_CHAIN_MAIL_BODY.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_SPEAR.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_THROWING_DART.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_THROWING_KNIFE.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_KITE_SHIELD.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_SQUARE_SHIELD.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_BATTLE_AXE.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_DAGGER.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_SCIMITAR.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_SHORT_SWORD.id(), 1, 1, false)?;
        rune_table.add_item_drop(cx, ItemId::RUNE_MACE.id(), 1, 1, false)?;
        /*
         * Ultra Rare Items
         */
        ultra_rare_table.add_item_drop(cx, ItemId::LOOP_KEY_HALF.id(), 1, 38, false)?;
        ultra_rare_table.add_item_drop(cx, ItemId::TOOTH_KEY_HALF.id(), 1, 36, false)?;
        ultra_rare_table.add_item_drop(cx, ItemId::DRAGONSTONE.id(), 1, 19, false)?;
        ultra_rare_table.add_item_drop(cx, ItemId::DRAGONSTONE.id(), 2, 3, false)?;
        ultra_rare_table.add_item_drop(cx, ItemId::DRAGON_SWORD.id(), 1, 14, false)?;
        ultra_rare_table.add_item_drop(cx, ItemId::DRAGON_AXE.id(), 1, 10, false)?;
        ultra_rare_table.add_item_drop(cx, ItemId::DRAGON_MEDIUM_HELMET.id(), 1, 2, false)?;
        ultra_rare_table.add_item_drop(cx, ItemId::RIGHT_HALF_DRAGON_SQUARE_SHIELD.id(), 1, 4, false)?;
        ultra_rare_table.add_item_drop(cx, ItemId::LEFT_HALF_DRAGON_SQUARE_SHIELD.id(), 1, 2, false)?;
        /*
         * Bring all the tables together
         */
        nn(&st_cabbage_present_drops)?.add_table_drop(cx, Some(holiday_table), 170)?;
        nn(&st_cabbage_present_drops)?.add_table_drop(cx, Some(junk_table), 86)?;
        /*
        cabbagePresentDrops.addTableDrop(bronzeTable, 14);
        cabbagePresentDrops.addTableDrop(ironTable, 13);
        cabbagePresentDrops.addTableDrop(steelTable, 12);
        cabbagePresentDrops.addTableDrop(blackTable, 12);
        cabbagePresentDrops.addTableDrop(mithTable, 11);
        cabbagePresentDrops.addTableDrop(addyTable, 10);
        cabbagePresentDrops.addTableDrop(runeTable, 6);
        cabbagePresentDrops.addTableDrop(ultraRareTable, 2);
         */
        /*
         *
         * Open RSC server, only allows innocuous drops within the authentic item id limit
         *
         */
        st_open_rsc_present_drops = Some(DropTable::new(cx)?);
        let pet_table: DropTable = DropTable::new(cx)?;
        let food_table: DropTable = DropTable::new(cx)?;
        let alcohol_table: DropTable = DropTable::new(cx)?;
        let cool_items_table: DropTable = DropTable::new(cx)?;
        let gnome_robes_table: DropTable = DropTable::new(cx)?;
        let cute_socks_table: DropTable = DropTable::new(cx)?;
        let unobtainable_table: DropTable = DropTable::new(cx)?;
        /*
         * Pet table (a bit rude to impose a pet on a friend imo!)
         */
        pet_table.add_item_drop_i32_i32_i32(cx, ItemId::SWAMP_TOAD.id(), 1, 1)?;
        pet_table.add_item_drop_i32_i32_i32(cx, ItemId::KITTEN.id(), 1, 1)?; // turns into swamp toad if gertrude's cat not complete by otherPlayer

        /*
         * Food Table (Semi-common gifts IRL)
         */
        food_table.add_item_drop_i32_i32_i32(cx, ItemId::CABBAGE.id(), 1, 2)?; // yum!
        food_table.add_item_drop_i32_i32_i32(cx, ItemId::CHOC_CRUNCHIES.id(), 1, 3)?; // this additionally gives Bucket of Milk later
        food_table.add_item_drop_i32_i32_i32(cx, ItemId::SPICE_CRUNCHIES.id(), 1, 3)?; // this additionally gives Bucket of Milk later
        food_table.add_item_drop_i32_i32_i32(cx, ItemId::CHOCOLATE_SLICE.id(), 1, 3)?; // this additionally gives Bucket of Milk later
        food_table.add_item_drop_i32_i32_i32(cx, ItemId::UGTHANKI_KEBAB.id(), 1, 1)?;
        food_table.add_item_drop_i32_i32_i32(cx, ItemId::TASTY_UGTHANKI_KEBAB.id(), 1, 1)?;
        food_table.add_item_drop_i32_i32_i32(cx, ItemId::BREAD_DOUGH.id(), 1, 3)?; // "Friendship Bread" https://en.wikipedia.org/wiki/Amish_friendship_bread; sometimes happens near xmas

        /*
         * Alcohol table (a nice gift if they drink and a bad gift if not)
         */
        alcohol_table.add_item_drop_i32_i32_i32(cx, ItemId::BRANDY.id(), 1, 1)?;
        alcohol_table.add_item_drop_i32_i32_i32(cx, ItemId::WHISKY.id(), 1, 1)?;
        alcohol_table.add_item_drop_i32_i32_i32(cx, ItemId::VODKA.id(), 1, 1)?;
        alcohol_table.add_item_drop_i32_i32_i32(cx, ItemId::GIN.id(), 1, 1)?;
        alcohol_table.add_item_drop_i32_i32_i32(cx, ItemId::POISON_CHALICE.id(), 1, 1)?;
        /*
         * Unique gift ideas!
         */
        cool_items_table.add_item_drop_i32_i32_i32(cx, ItemId::OYSTER_PEARL_BOLT_TIPS.id(), 5, 1)?; // maybe can make these into a necklace lol?
        cool_items_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_BALL.id(), 1, 1)?;
        cool_items_table.add_item_drop_i32_i32_i32(cx, ItemId::PARAMAYA_REST_TICKET.id(), 1, 2)?; // hotel gift card
        cool_items_table.add_item_drop_i32_i32_i32(cx, ItemId::SHIP_TICKET.id(), 1, 2)?; // omg a cruise???

        /*
         * Clothes for christmas
         */
        // gnome robe bottoms
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_ROBE_PINK.id(), 1, 1)?;
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_ROBE_GREEN.id(), 1, 1)?;
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_ROBE_PURPLE.id(), 1, 1)?; // dark blue, not purple btw
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_ROBE_CREAM.id(), 1, 1)?;
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_ROBE_BLUE.id(), 1, 1)?; // sky blue
        // gnome robe hats
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOMESHAT_PINK.id(), 1, 1)?;
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOMESHAT_GREEN.id(), 1, 1)?;
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOMESHAT_PURPLE.id(), 1, 1)?; // dark blue, not purple btw
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOMESHAT_CREAM.id(), 1, 1)?;
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOMESHAT_BLUE.id(), 1, 1)?; // sky blue
        // gnome robe tops
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_TOP_PINK.id(), 1, 1)?;
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_TOP_GREEN.id(), 1, 1)?;
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_TOP_PURPLE.id(), 1, 1)?; // dark blue, not purple btw
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_TOP_CREAM.id(), 1, 1)?;
        gnome_robes_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_TOP_BLUE.id(), 1, 1)?; // sky blue

        /*
         * Socks for christmas!
         */
        // gnome "socks"
        cute_socks_table.add_item_drop_i32_i32_i32(cx, ItemId::BOOTS_PINK.id(), 1, 1)?;
        cute_socks_table.add_item_drop_i32_i32_i32(cx, ItemId::BOOTS_GREEN.id(), 1, 1)?;
        cute_socks_table.add_item_drop_i32_i32_i32(cx, ItemId::BOOTS_PURPLE.id(), 1, 1)?; // dark blue, not purple btw
        cute_socks_table.add_item_drop_i32_i32_i32(cx, ItemId::BOOTS_CREAM.id(), 1, 1)?;
        cute_socks_table.add_item_drop_i32_i32_i32(cx, ItemId::BOOTS_BLUE.id(), 1, 1)?; // sky blue
        cute_socks_table.add_item_drop_i32_i32_i32(cx, ItemId::DESERT_BOOTS.id(), 1, 1)?;
        /*
         * Items that are normally unobtainable & kind of make sense to give as xmas gifts
         * These are both food items.
         */
        unobtainable_table.add_item_drop_i32_i32_i32(cx, ItemId::SPECIAL_CURRY_UNUSED.id(), 1, 2)?; // unobtainable item
        unobtainable_table.add_item_drop_i32_i32_i32(cx, ItemId::GNOME_BATTA_UNUSED.id(), 1, 1)?; // unobtainable item

        /*
         * Bring all the tables together
         */
        nn(&st_open_rsc_present_drops)?.add_table_drop(cx, Some(pet_table), 1)?;
        nn(&st_open_rsc_present_drops)?.add_table_drop(cx, Some(food_table), 4)?;
        nn(&st_open_rsc_present_drops)?.add_table_drop(cx, Some(alcohol_table), 3)?;
        nn(&st_open_rsc_present_drops)?.add_table_drop(cx, Some(cool_items_table), 2)?;
        nn(&st_open_rsc_present_drops)?.add_table_drop(cx, Some(gnome_robes_table), 3)?;
        nn(&st_open_rsc_present_drops)?.add_table_drop(cx, Some(cute_socks_table), 3)?;
        nn(&st_open_rsc_present_drops)?.add_table_drop(cx, Some(unobtainable_table), 1)?;
        Ok(PresentStatics {
            cabbage_present_drops: Field::new(st_cabbage_present_drops),
            open_rsc_present_drops: Field::new(st_open_rsc_present_drops),
        })
    }
}
pub struct Present {
    me: Weak<Present>,
}
impl Present {
    pub fn new(cx: &Cx) -> Result<Rc<Present>> {
        Ok(Rc::new_cyclic(|me| Present { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Present> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn cabbage_roll_and_award_present(
        &self,
        cx: &Cx,
        player: Player,
        other_player: Player,
        self_use: bool,
    ) -> Result<()> {
        if !self_use {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You give a present to {}", other_player.get_username(cx)?)),
            )?;
            other_player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("{} handed you a present...", player.get_username(cx)?)),
            )?;
            delay_none(cx).await?;
            other_player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You unwrap the present and reach your hand inside..."),
            )?;
            delay_none(cx).await?;
        }
        let prize_list: List<Item> = nn(&cx.statics::<PresentStatics>()?.cabbage_present_drops.get())?.roll_item(
            cx,
            false,
            Some(other_player),
        )?;
        if prize_list.size() <= 0 {
            return Ok(());
        }
        let prize: Item = prize_list.get(0)?;
        let prize_name: String =
            fastrsc_java::string::to_lower_case(&nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
        if !self_use {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("{} got a {} from your present!", other_player.get_username(cx)?, prize_name)),
            )?;
        }
        other_player.player_server_message(cx, MessageType::QUEST, Some(&format!("You take out a {}.", prize_name)))?;
        delay_none(cx).await?;
        let mut player_dialogue: String;
        if prize.get_catalog_id(cx)? == ItemId::COAL.id() {
            match data_conversions::random(cx, 0, 8)? {
                1 => {
                    player_dialogue = "Naughty boys and girls get coal for christmas".to_string();
                }
                2 => {
                    player_dialogue = "Oh, behave!".to_string();
                }
                3 => {
                    player_dialogue = "I can get you off the Naughty List, for a price...".to_string();
                }
                4 => {
                    player_dialogue = "Darn! Almost had it.".to_string();
                }
                5 => {
                    player_dialogue = "a glitch for a grinch, a pile of coal for you!".to_string();
                }
                6 => {
                    player_dialogue = "For not believing in Christmas you get a lump of coal".to_string();
                }
                7 => {
                    player_dialogue = "for behavior so cold, you are getting a lump of coal".to_string();
                }
                8 => {
                    player_dialogue = "I know what you did last summer".to_string();
                }
                _ => {
                    player_dialogue = "No presents for you!".to_string();
                }
            }
        } else {
            player_dialogue = "Happy holidays".to_string();
        }
        if !self_use {
            player
                .get_update_flags(cx)?
                .set_chat_message(cx, Some(ChatMessage::new(cx, Some(player.into()), &player_dialogue, None)?))?;
        }
        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
        if other_player.is_removed(cx)? {
            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
            return Ok(());
        }
        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
        Ok(())
    }
    pub async fn cabbage_roll_and_award_present_player_player(
        &self,
        cx: &Cx,
        player: Player,
        other_player: Player,
    ) -> Result<()> {
        self.cabbage_roll_and_award_present(cx, player, other_player, false).await?;
        Ok(())
    }
    pub async fn cabbage_roll_and_award_present_player(&self, cx: &Cx, player: Player) -> Result<()> {
        self.cabbage_roll_and_award_present(cx, player, player, true).await?;
        Ok(())
    }
    pub async fn open_rsc_roll_and_award_present(
        &self,
        cx: &Cx,
        player: Player,
        other_player: Player,
        self_use: bool,
    ) -> Result<()> {
        let prize_list: List<Item> = nn(&cx.statics::<PresentStatics>()?.open_rsc_present_drops.get())?.roll_item(
            cx,
            false,
            Some(other_player),
        )?;
        if prize_list.size() <= 0 {
            return Ok(());
        }
        let mut prize: Item = prize_list.get(0)?;
        let prize_name: String =
            fastrsc_java::string::to_lower_case(&nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
        let unwrap_delay: i32 = 2;
        let reading_delay: i32 = 2;
        if !self_use {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You give a present to {}", other_player.get_username(cx)?)),
            )?;
            other_player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("{} handed you a present...", player.get_username(cx)?)),
            )?;
            delay_none(cx).await?;
            if (nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_id(cx)? == ItemId::KITTEN.id())
                && (other_player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GERTRUDES_CAT)?
                    != (-1))
            {
                // kitten selected, but otherPlayer ineligible to receive it, swamp toad substituted
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You hope they enjoy the swamp toad you got them!"),
                )?;
            } else if ((nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_id(cx)? >= ItemId::BOOTS_PINK.id())
                && (nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_id(cx)? <= ItemId::BOOTS_BLUE.id()))
                || (nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_id(cx)? == ItemId::DESERT_BOOTS.id())
            {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You hope they enjoy the socks you got them!"),
                )?;
            } else {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!("You hope they enjoy the {} you got them!", prize_name)),
                )?;
            }
            'sw2: {
                match ItemId::get_by_id(cx, nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_id(cx)?)? {
                    /*
                     * Pet table
                     */
                    ItemId::KITTEN => {
                        if other_player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GERTRUDES_CAT)?
                            == (-1)
                        {
                            // has completed quest requirement
                            other_player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("As you unwrap the present, you hear a mewing noise...!!"),
                            )?;
                            delay(cx, unwrap_delay).await?;
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some(&format!("@yel@{}: oh my gosh a kitten!!?!", other_player.get_username(cx)?)),
                            )?;
                            // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                            if other_player.is_removed(cx)? {
                                give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                                return Ok(());
                            }
                            let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                            say_player_str(cx, other_player, "oh my gosh a kitten!!?!").await?;
                            other_player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some(&format!(
                                    "@yel@{}: yeah, I hope you enjoy your new pet and take good care of them!",
                                    player.get_username(cx)?
                                )),
                            )?;
                            say_player_str(
                                cx,
                                player,
                                "yeah, I hope you enjoy your new pet and take good care of them!",
                            )
                            .await?;
                            break 'sw2;
                        } else {
                            prize = Item::new(cx, ItemId::SWAMP_TOAD.id())?;
                            // fall through to swamp toad case
                        }
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("As you unwrap the present, you hear a croaking noise...!!"),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!("@yel@{}: oh my gosh a toad!!?!", other_player.get_username(cx)?)),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                        say_player_str(cx, other_player, "oh my gosh a toad!!?!").await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "@yel@{}: yeah, I hope you enjoy your new pet and take good care of them!",
                                player.get_username(cx)?
                            )),
                        )?;
                        say_player_str(cx, player, "yeah, I hope you enjoy your new pet and take good care of them!")
                            .await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("@red@Server Message: @whi@please do not viciously dismember your new pet toad"),
                        )?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("@red@Server Message: @whi@please do not viciously dismember your new pet toad"),
                        )?;
                    }
                    ItemId::SWAMP_TOAD => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("As you unwrap the present, you hear a croaking noise...!!"),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!("@yel@{}: oh my gosh a toad!!?!", other_player.get_username(cx)?)),
                        )?;
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                        say_player_str(cx, other_player, "oh my gosh a toad!!?!").await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "@yel@{}: yeah, I hope you enjoy your new pet and take good care of them!",
                                player.get_username(cx)?
                            )),
                        )?;
                        say_player_str(cx, player, "yeah, I hope you enjoy your new pet and take good care of them!")
                            .await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("@red@Server Message: @whi@please do not viciously dismember your new pet toad"),
                        )?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("@red@Server Message: @whi@please do not viciously dismember your new pet toad"),
                        )?;
                    }
                    /*
                     * Food table
                     */
                    ItemId::CABBAGE => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("As you unwrap the present, you can smell something weird..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(cx, MessageType::QUEST, Some("it's a cabbage...!!!"))?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    ItemId::CHOC_CRUNCHIES | ItemId::SPICE_CRUNCHIES | ItemId::CHOCOLATE_SLICE => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        if nn(&prize.get_def(cx, player.get_world(cx)?)?)?.get_id(cx)? == ItemId::CHOCOLATE_SLICE.id() {
                            other_player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("Awh, it's some really nice homemade chocolate cake!"),
                            )?;
                        } else {
                            other_player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some(&format!("Awh, it's some really nice homemade {}!", prize_name)),
                            )?;
                        }
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                        delay(cx, reading_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("and it looks like there's also an entire bucket of milk inside!"),
                        )?;
                        let _ = other_player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MILK.id())?))?;
                    }
                    ItemId::UGTHANKI_KEBAB | ItemId::TASTY_UGTHANKI_KEBAB => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("As you unwrap the present, you can smell something weird..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(cx, MessageType::QUEST, Some("it's an ugthanki kebab!!"))?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    ItemId::BREAD_DOUGH => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("Ah! it's an Amish Friendship Bread starter...!"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                        delay(cx, reading_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You're supposed to break off a piece to act as a starter yeast, and bake the rest."),
                        )?;
                        delay(cx, reading_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("Take the piece you saved and use more flour & water to create volume"),
                        )?;
                        delay(cx, reading_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("The yeast should grow over time if you feed it sugar,"),
                        )?;
                        delay(cx, reading_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("and then you can pass it on to a friend :-)"),
                        )?;
                    }
                    /*
                     * Alcohol table
                     */
                    ItemId::BRANDY | ItemId::WHISKY | ItemId::VODKA | ItemId::GIN => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!("Oh, nice! It's some gnome {}!", prize_name)),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    ItemId::POISON_CHALICE => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("... it's some kind of strange cocktail of random spirits!"),
                        )?;
                        // see https://twitter.com/JagexAsh/status/1073671447753711616 for more info on poison chalice
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    /*
                     * Unique gift ideas!
                     */
                    ItemId::OYSTER_PEARL_BOLT_TIPS => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("Ooh! It's some pointed pearls!"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    ItemId::GNOME_BALL => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("Oh, fun! A gnome ball! I always wanted one of those"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    ItemId::PARAMAYA_REST_TICKET => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("It's a gift card for a free stay in the Paramaya Inn!"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                        if other_player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            != (-1)
                        {
                            // otherPlayer is currently unable to access the inn, located inside shilo village
                            delay(cx, reading_delay + 1).await?;
                            other_player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("... Wonder where that is?"),
                            )?;
                        }
                    }
                    ItemId::SHIP_TICKET => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("WOW!! it's a ticket for @mag@a trip on a cruise ship!!!!"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    /*
                     * Clothes table (Just gnome clothing minus boots)
                     */
                    // gnome robe skirts
                    ItemId::GNOME_ROBE_PINK
                    | ItemId::GNOME_ROBE_GREEN
                    | ItemId::GNOME_ROBE_PURPLE
                    | ItemId::GNOME_ROBE_CREAM
                    | ItemId::GNOME_ROBE_BLUE => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("it's a very nice pastel dress"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    } // gnome hats
                    ItemId::GNOMESHAT_PINK
                    | ItemId::GNOMESHAT_GREEN
                    | ItemId::GNOMESHAT_PURPLE
                    | ItemId::GNOMESHAT_CREAM
                    | ItemId::GNOMESHAT_BLUE => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("it's a very nice pastel hat"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    } // gnome robe tops
                    ItemId::GNOME_TOP_PINK
                    | ItemId::GNOME_TOP_GREEN
                    | ItemId::GNOME_TOP_PURPLE
                    | ItemId::GNOME_TOP_CREAM
                    | ItemId::GNOME_TOP_BLUE => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("it's a very nice pastel shirt"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    /*
                     * Socks for Christmas!
                     */
                    // gnome boots
                    ItemId::BOOTS_PINK
                    | ItemId::BOOTS_GREEN
                    | ItemId::BOOTS_PURPLE
                    | ItemId::BOOTS_CREAM
                    | ItemId::BOOTS_BLUE => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("oh! it's a pair of cute socks"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    ItemId::DESERT_BOOTS => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("oh! it's a pair of socks...!"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                    /*
                     * Unobtainable items
                     */
                    ItemId::SPECIAL_CURRY_UNUSED => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("As you unwrap the present, you can smell something strange..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("it's a special christmas curry!!!"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                        delay(cx, reading_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("I wonder how they made it?"),
                        )?;
                        // reference to it being unobtainable
                    }
                    ItemId::GNOME_BATTA_UNUSED => {
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("As you unwrap the present, you can smell something weird..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("it's a homemade gnome batta... kind of smells like pants"),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                        delay(cx, reading_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("I wonder how they made it?"),
                        )?;
                        // reference to it being unobtainable
                    }
                    /*
                     * Bug in future code if reach default statement
                     */
                    _ => {
                        // should not be reached
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You unwrap the present..."),
                        )?;
                        delay(cx, unwrap_delay).await?;
                        other_player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!("oh! it's a {}!", prize_name)),
                        )?;
                        // The recipient may have logged out meanwhile, so the giver gets the present back, a deliberate deviation (design §2, U180).
                        if other_player.is_removed(cx)? {
                            give(cx, Some(player), ItemId::PRESENT.id(), 1)?;
                            return Ok(());
                        }
                        let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
                    }
                }
            }
        } else {
            // TODO: Should port some of the above unique dialogues & behaviour
            // but in 2020, this code is unreachable on any Open RSC hosted server
            other_player.player_server_message(cx, MessageType::QUEST, Some("You unwrap the present..."))?;
            delay(cx, unwrap_delay).await?;
            other_player.player_server_message(cx, MessageType::QUEST, Some(&format!("oh! it's a {}!", prize_name)))?;
            let _ = other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(prize))?;
        }
        Ok(())
    }
    pub async fn open_rsc_roll_and_award_present_player_player(
        &self,
        cx: &Cx,
        player: Player,
        other_player: Player,
    ) -> Result<()> {
        self.open_rsc_roll_and_award_present(cx, player, other_player, false).await?;
        Ok(())
    }
    pub async fn open_rsc_roll_and_award_present_player(&self, cx: &Cx, player: Player) -> Result<()> {
        self.open_rsc_roll_and_award_present(cx, player, player, true).await?;
        Ok(())
    }
}
impl OpInvTrigger for Present {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (player.is_iron_man(cx, IronmanMode::Ironman.id())?
                || player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                || player.is_iron_man(cx, IronmanMode::Hardcore.id())?
            {
                thinkbubble(cx, Some(item))?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You rip open the present and thrust your hand inside..."),
                )?;
                delay(cx, 3).await?;
                // The present may be gone by the end of the ripping, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
                    return Ok(());
                }
                if nn(&config(cx)?)?.want_equipment_tab(cx)? {
                    // TODO: this is not a very good way to detect Cabbage server config
                    self.cabbage_roll_and_award_present_player(cx, player).await?;
                } else {
                    // this code is usually unreachable, since no other official config has ironman mode enabled
                    self.open_rsc_roll_and_award_present_player(cx, player).await?;
                }
            } else {
                player.message(cx, Some("It would be selfish to keep this for myself"))?;
                player.message(cx, Some("I should give it to someone else"))?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::PRESENT.id());
    }
}
impl UsePlayerTrigger for Present {
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        other_player: Player,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::PRESENT.id() {
                // prevent player from using present on ironmen
                if ((other_player.is_iron_man(cx, IronmanMode::Ironman.id())?
                    || other_player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                    || other_player.is_iron_man(cx, IronmanMode::Hardcore.id())?)
                    || other_player.is_iron_man(cx, IronmanMode::Transfer.id())?
                {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "{} is an Ironman. {} stands alone.",
                            other_player.get_username(cx)?,
                            (if other_player.is_male(cx)? { "He".to_string() } else { "She".to_string() })
                        )),
                    )?;
                    return Ok(());
                }
                // prevent player from using present on themselves
                if ((!nn(&config(cx)?)?.can_use_cracker_on_self(cx)?) && (!player.is_admin(cx)?)) && {
                    let this: &str = &nn(&player.get_current_ip(cx)?)?;
                    other_player
                        .get_current_ip(cx)?
                        .as_deref()
                        .is_some_and(|x| fastrsc_java::string::equals_ignore_case(this, x))
                } {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!("{} does not want your present...", other_player.get_username(cx)?)),
                    )?;
                    return Ok(());
                }
                // prevent player from using present on QoL opt out accounts, accounts who have purposely avoided inauthentic features
                if other_player.get_qol_opt_out(cx)? {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!("{} does not want your present...", other_player.get_username(cx)?)),
                    )?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("They have opted out of new features which are inauthentic."),
                    )?;
                    return Ok(());
                }
                player.face(cx, Some(other_player.into()))?;
                other_player.face(cx, Some(player.into()))?;
                thinkbubble(cx, Some(item))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(item))?;
                if nn(&config(cx)?)?.want_equipment_tab(cx)? {
                    // TODO: this is not a very good way to detect Cabbage server config
                    self.cabbage_roll_and_award_present_player_player(cx, player, other_player).await?;
                } else {
                    // NOT cabbage config
                    self.open_rsc_roll_and_award_present_player_player(cx, player, other_player).await?;
                }
            }
            Ok(())
        })
    }
    fn block_use_player(&self, cx: &Cx, player: Player, other_player: Player, item: Item) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::PRESENT.id());
    }
}
