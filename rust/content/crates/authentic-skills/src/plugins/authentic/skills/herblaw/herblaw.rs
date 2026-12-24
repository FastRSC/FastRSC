// Translated from fastrsc/content/plugins/authentic/skills/herblaw/Herblaw.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::external::item_herb_def::ItemHerbDef;
use fastrsc_content_api::api::external::item_herb_second::ItemHerbSecond;
use fastrsc_content_api::api::external::item_un_ident_herb_def::ItemUnIdentHerbDef;
use fastrsc_content_api::api::model::container::carried_items::CarriedItems;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::can_receive;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::java::util::concurrent::atomic::atomic_reference::AtomicReference;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Herblaw {
    me: Weak<Herblaw>,
    pub low: Field<i32>,
    pub high: Field<i32>,
    pub oil_per_fish: Field<Map<i32, Arr<i32>>>,
}
impl Herblaw {
    pub const UNIDENTIFIED_HERBS: &'static [i32] = &[
        ItemId::UNIDENTIFIED_GUAM_LEAF.id(),
        ItemId::UNIDENTIFIED_MARRENTILL.id(),
        ItemId::UNIDENTIFIED_TARROMIN.id(),
        ItemId::UNIDENTIFIED_HARRALANDER.id(),
        ItemId::UNIDENTIFIED_RANARR_WEED.id(),
        ItemId::UNIDENTIFIED_IRIT_LEAF.id(),
        ItemId::UNIDENTIFIED_AVANTOE.id(),
        ItemId::UNIDENTIFIED_KWUARM.id(),
        ItemId::UNIDENTIFIED_CADANTINE.id(),
        ItemId::UNIDENTIFIED_DWARF_WEED.id(),
        ItemId::UNIDENTIFIED_TORSTOL.id(),
        ItemId::UNIDENTIFIED_SNAKE_WEED.id(),
        ItemId::UNIDENTIFIED_ARDRIGAL.id(),
        ItemId::UNIDENTIFIED_SITO_FOIL.id(),
        ItemId::UNIDENTIFIED_VOLENCIA_MOSS.id(),
        ItemId::UNIDENTIFIED_ROGUES_PURSE.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<Herblaw>> {
        #[allow(unused_mut)]
        let mut this_low: i32 = 0;
        #[allow(unused_mut)]
        let mut this_high: i32 = 1;
        #[allow(unused_mut)]
        let mut this_oil_per_fish: Map<i32, Arr<i32>> = {
            let made = Map::hash();
            made.put(ItemId::RAW_TROUT.id(), arr![0, 1,]);
            made.put(ItemId::RAW_COD.id(), arr![1, 1,]);
            made.put(ItemId::RAW_PIKE.id(), arr![1, 1,]);
            made.put(ItemId::RAW_SALMON.id(), arr![1, 1,]);
            made.put(ItemId::RAW_TUNA.id(), arr![1, 2,]);
            made.put(ItemId::RAW_LOBSTER.id(), arr![1, 2,]);
            made.put(ItemId::RAW_BASS.id(), arr![1, 3,]);
            made.put(ItemId::RAW_SWORDFISH.id(), arr![1, 3,]);
            made.put(ItemId::RAW_SHARK.id(), arr![2, 3,]);
            made.put(ItemId::RAW_SEA_TURTLE.id(), arr![4, 4,]);
            made.put(ItemId::RAW_MANTA_RAY.id(), arr![4, 4,]);
            made.put(ItemId::TUNA.id(), arr![0, 1,]);
            made.put(ItemId::LOBSTER.id(), arr![0, 1,]);
            made.put(ItemId::BASS.id(), arr![0, 1,]);
            made.put(ItemId::SWORDFISH.id(), arr![0, 1,]);
            made.put(ItemId::SHARK.id(), arr![1, 1,]);
            made.put(ItemId::SEA_TURTLE.id(), arr![2, 2,]);
            made.put(ItemId::MANTA_RAY.id(), arr![2, 2,]);
            made
        };
        Ok(Rc::new_cyclic(|me| Herblaw {
            me: me.clone(),
            low: Field::new(this_low),
            high: Field::new(this_high),
            oil_per_fish: Field::new(this_oil_per_fish),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Herblaw> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_herb_identify(&self, cx: &Cx, herb: Item, player: Player) -> Result<()> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        let herb_def: Option<ItemUnIdentHerbDef> = herb.get_un_ident_herb_def(cx, player.get_world(cx)?)?;
        if herb_def.is_none() {
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < nn(&herb_def)?.get_level_required(cx)? {
            player.player_server_message(cx, MessageType::QUEST, Some("You cannot identify this herb"))?;
            player.player_server_message(cx, MessageType::QUEST, Some("you need a higher herblaw level"))?;
            return Ok(());
        }
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
            player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, herb.get_catalog_id(cx)?, Some(false))?;
        }
        startbatch(cx, repeat)?;
        self.batch_identify(cx, player, herb, herb_def).await?;
        Ok(())
    }
    pub async fn batch_identify(
        &self,
        cx: &Cx,
        player: Player,
        herb: Item,
        herb_def: Option<ItemUnIdentHerbDef>,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, nn(&herb_def)?.get_new_id(cx)?)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < nn(&herb_def)?.get_level_required(cx)? {
            player.player_server_message(cx, MessageType::QUEST, Some("You cannot identify this herb"))?;
            player.player_server_message(cx, MessageType::QUEST, Some("you need a higher herblaw level"))?;
            return Ok(());
        }
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
            player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
            return Ok(());
        }
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to identify this herb"))?;
                return Ok(());
            }
        }
        let new_item: Item = Item::new(cx, nn(&herb_def)?.get_new_id(cx)?)?;
        let herb_to_remove: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                herb.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if herb_to_remove.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, herb_to_remove)?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(new_item))?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("This herb is {}", nn(&new_item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)),
        )?;
        self.give_herb_experience(cx, player, herb)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay(cx, 2).await?;
            Box::pin(self.batch_identify(cx, player, herb, herb_def)).await?;
        }
        Ok(())
    }
    pub fn give_herb_experience(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        let herb_def: Option<ItemUnIdentHerbDef> = item.get_un_ident_herb_def(cx, player.get_world(cx)?)?;
        if herb_def.is_none() {
            return Ok(());
        }
        player.inc_exp(cx, skill::herblaw(cx)?.id(cx)?, nn(&herb_def)?.get_exp(cx)?, true)?;
        Ok(())
    }
    pub async fn do_herblaw(&self, cx: &Cx, player: Player, vial: Item, herb: Item) -> Result<()> {
        let vial_id: i32 = vial.get_catalog_id(cx)?;
        let herb_id: i32 = herb.get_catalog_id(cx)?;
        let carried_items: CarriedItems = player.get_carried_items(cx)?;
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        if (vial_id == ItemId::VIAL.id()) && (herb_id == ItemId::GROUND_BAT_BONES.id()) {
            player.message(cx, Some("You mix the ground bones into the water"))?;
            player.message(cx, Some("Fizz!!!"))?;
            say(cx, Some(player), None, &["Oh dear, the mixture has evaporated!", "It's useless..."]).await?;
            // The vial of water may be gone by the end of the say, a deliberate deviation (design §2, U179).
            if carried_items.remove(cx, Some(Item::new(cx, vial_id)?))? == ((-1) as i64) {
                return Ok(());
            }
            let _ = carried_items.remove(cx, Some(Item::new(cx, herb_id)?))?;
            let _ = carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::EMPTY_VIAL.id())?))?;
            return Ok(());
        }
        if (vial_id == ItemId::VIAL.id()) && (herb_id == ItemId::JANGERBERRIES.id()) {
            player.message(cx, Some("You mix the berries into the water"))?;
            // The trigger's item is still carried at the plugin's first run (design §2, U178).
            let _ = carried_items.remove(cx, Some(Item::new(cx, vial_id)?))?;
            let _ = carried_items.remove(cx, Some(Item::new(cx, herb_id)?))?;
            let _ = carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::UNFINISHED_POTION.id())?))?;
            return Ok(());
        }
        if (vial_id == ItemId::VIAL.id()) && (herb_id == ItemId::ARDRIGAL.id()) {
            player.message(cx, Some("You put the ardrigal herb into the watervial."))?;
            player.message(cx, Some("You make a solution of Ardrigal."))?;
            // The trigger's item is still carried at the plugin's first run (design §2, U178).
            let _ = carried_items.remove(cx, Some(Item::new(cx, vial_id)?))?;
            let _ = carried_items.remove(cx, Some(Item::new(cx, herb_id)?))?;
            let _ = carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::ARDRIGAL_SOLUTION.id())?))?;
            return Ok(());
        }
        if (vial_id == ItemId::VIAL.id()) && (herb_id == ItemId::SNAKE_WEED.id()) {
            player.message(cx, Some("You put the Snake Weed herb into the watervial."))?;
            player.message(cx, Some("You make a solution of Snake Weed."))?;
            // The trigger's item is still carried at the plugin's first run (design §2, U178).
            let _ = carried_items.remove(cx, Some(Item::new(cx, vial_id)?))?;
            let _ = carried_items.remove(cx, Some(Item::new(cx, herb_id)?))?;
            let _ =
                carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::SNAKES_WEED_SOLUTION.id())?))?;
            return Ok(());
        }
        let herb_def: Option<ItemHerbDef> =
            player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_herb_def(cx, herb_id)?;
        if herb_def.is_none() {
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .count_id(cx, vial_id, Some(false))?
                .min(player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, herb_id, Some(false))?);
        }
        startbatch(cx, repeat)?;
        self.batch_potion_making(cx, player, Some(herb), herb_def, Some(vial)).await?;
        Ok(())
    }
    pub async fn batch_potion_making(
        &self,
        cx: &Cx,
        player: Player,
        mut herb: Option<Item>,
        herb_def: Option<ItemHerbDef>,
        mut vial: Option<Item>,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, nn(&herb_def)?.get_potion_id(cx)?)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        let ci: CarriedItems = player.get_carried_items(cx)?;
        if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < nn(&herb_def)?.get_req_level(cx)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("you need level {} herblaw to make this potion", nn(&herb_def)?.get_req_level(cx)?)),
            )?;
            return Ok(());
        }
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
            player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
            return Ok(());
        }
        herb = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&herb)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        vial = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&vial)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if vial.is_none() || herb.is_none() {
            return Ok(());
        }
        let herb_name: String = nn(&nn(&herb)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("You put the {} into the vial of water", herb_name)),
        )?;
        player.play_sound(cx, "mix")?;
        let _ = ci.remove(cx, vial)?;
        if skill_capes::should_activate(cx, player, ItemId::HERBLAW_CAPE)? {
            mes(cx, &[format!("@gr2@Your Herblaw cape activates, saving your {}", herb_name).as_str()])?;
        } else {
            let _ = ci.remove(cx, herb)?;
        }
        let _ = ci.get_inventory(cx)?.add(cx, Some(Item::new(cx, nn(&herb_def)?.get_potion_id(cx)?)?))?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay(cx, 2).await?;
            Box::pin(self.batch_potion_making(cx, player, herb, herb_def, vial)).await?;
        }
        Ok(())
    }
    pub async fn do_herb_second(
        &self,
        cx: &Cx,
        player: Player,
        second: Item,
        unfinished: Item,
        def: Option<ItemHerbSecond>,
        is_swapped: bool,
    ) -> Result<()> {
        let second_id: i32 = second.get_catalog_id(cx)?;
        let unfinished_id: i32 = unfinished.get_catalog_id(cx)?;
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        if unfinished_id != nn(&def)?.get_unfinished_id(cx)? {
            return Ok(());
        }
        let bubble_item: AtomicReference = AtomicReference::new(cx)?;
        bubble_item.set::<Item>(cx, None)?;
        // Shaman potion constraint
        if ((second_id == ItemId::JANGERBERRIES.id()) && (unfinished_id == ItemId::UNFINISHED_GUAM_POTION.id()))
            && ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? >= 0)
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? < 6))
        {
            say(
                cx,
                Some(player),
                None,
                &[
                    "Hmmm...perhaps I shouldn't try and mix these items together",
                    "It might have unpredictable results...",
                ],
            )
            .await?;
            return Ok(());
        } else if (second_id == ItemId::JANGERBERRIES.id()) && (unfinished_id == ItemId::UNFINISHED_GUAM_POTION.id()) {
            if !is_swapped {
                bubble_item.set(cx, Some(unfinished))?;
            } else {
                bubble_item.set(cx, Some(second))?;
            }
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .count_id(cx, second_id, Some(false))?
                .min(player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, unfinished_id, Some(false))?);
        }
        startbatch(cx, repeat)?;
        self.batch_potion_secondary(cx, player, Some(unfinished), Some(second), def, bubble_item).await?;
        Ok(())
    }
    pub async fn batch_potion_secondary(
        &self,
        cx: &Cx,
        player: Player,
        mut unfinished: Option<Item>,
        mut second: Option<Item>,
        def: Option<ItemHerbSecond>,
        bubble_item: AtomicReference,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, nn(&def)?.get_potion_id(cx)?)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < nn(&def)?.get_req_level(cx)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You need a herblaw level of {} to make this potion", nn(&def)?.get_req_level(cx)?)),
            )?;
            return Ok(());
        }
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
            player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
            return Ok(());
        }
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to make this potion"))?;
                return Ok(());
            }
        }
        let carried_items: CarriedItems = player.get_carried_items(cx)?;
        unfinished = carried_items.get_inventory(cx)?.get(
            cx,
            carried_items.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&unfinished)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        second = carried_items.get_inventory(cx)?.get(
            cx,
            carried_items.get_inventory(cx)?.get_last_index_by_id(cx, nn(&second)?.get_catalog_id(cx)?, Some(false))?,
        )?;
        if unfinished.is_none() || second.is_none() {
            return Ok(());
        }
        if bubble_item.get::<Item>(cx)?.is_some() {
            thinkbubble(cx, bubble_item.get::<Item>(cx)?)?;
        }
        let second_name: String = nn(&nn(&second)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("You mix the {} into your potion", second_name)),
        )?;
        player.play_sound(cx, "mix")?;
        let _ = carried_items.remove(cx, unfinished)?;
        if skill_capes::should_activate(cx, player, ItemId::HERBLAW_CAPE)? {
            mes(cx, &[format!("@gr2@Your Herblaw cape activates, saving your {}", second_name).as_str()])?;
        } else {
            let _ = carried_items.remove(cx, second)?;
        }
        let _ =
            carried_items.get_inventory(cx)?.add(cx, Some(Item::new_i32_i32(cx, nn(&def)?.get_potion_id(cx)?, 1)?))?;
        player.inc_exp(cx, skill::herblaw(cx)?.id(cx)?, nn(&def)?.get_exp(cx)?, true)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay(cx, 2).await?;
            Box::pin(self.batch_potion_secondary(cx, player, unfinished, second, def, bubble_item)).await?;
        }
        Ok(())
    }
    pub async fn do_custom_herb_second(
        &self,
        cx: &Cx,
        player: Player,
        unfinished_pot_id: i32,
        secondary_id: i32,
    ) -> Result<()> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        let mut req_level: i32 = 1;
        let mut xp: i32 = 0;
        let mut result_id: i32 = -1;
        let mut required_count: i32 = 1;
        if unfinished_pot_id == ItemId::UNFINISHED_MARRENTILL_POTION.id() {
            xp = 200;
            req_level = 12;
            result_id = ItemId::FULL_RUNECRAFT_POTION.id();
            required_count = 10;
        } else if unfinished_pot_id == ItemId::UNFINISHED_AVANTOE_POTION.id() {
            xp = 500;
            req_level = 57;
            result_id = ItemId::FULL_SUPER_RUNECRAFT_POTION.id();
            required_count = 10;
        } else if unfinished_pot_id == ItemId::UNFINISHED_DWARFWEED_POTION.id() {
            xp = 690;
            req_level = 76;
            result_id = ItemId::FULL_MAGIC_POTION.id();
        } else if unfinished_pot_id == ItemId::UNFINISHED_TORSTOL_POTION.id() {
            xp = 720;
            req_level = 81;
            result_id = ItemId::FULL_POTION_OF_SARADOMIN.id();
        } else if unfinished_pot_id == ItemId::FULL_RANGING_POTION.id() {
            xp = 730;
            req_level = 83;
            result_id = ItemId::FULL_SUPER_RANGING_POTION.id();
        } else if unfinished_pot_id == ItemId::FULL_MAGIC_POTION.id() {
            xp = 740;
            req_level = 85;
            result_id = ItemId::FULL_SUPER_MAGIC_POTION.id();
        }
        if player.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < req_level {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You need a herblaw level of {} to make this potion", req_level)),
            )?;
            return Ok(());
        }
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
            player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
            return Ok(());
        }
        if (player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, secondary_id, Some(false))? < required_count)
            && (secondary_id == ItemId::FISH_OIL.id())
        {
            player.message(cx, Some("You don't have enough Fish oil to make this potion"))?;
            return Ok(());
        }
        if result_id == (-1) {
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = (num::idiv(
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, secondary_id, Some(false))?,
                required_count,
            )?)
            .min(player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                cx,
                unfinished_pot_id,
                Some(false),
            )?);
        }
        startbatch(cx, repeat)?;
        self.batch_custom_herb_second(cx, player, unfinished_pot_id, secondary_id, result_id, xp, required_count)
            .await?;
        Ok(())
    }
    pub async fn batch_custom_herb_second(
        &self,
        cx: &Cx,
        player: Player,
        unfinished_pot_id: i32,
        secondary_id: i32,
        result_id: i32,
        xp: i32,
        required_secondaries: i32,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, result_id)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to make this potion"))?;
                return Ok(());
            }
        }
        let unfinished: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                unfinished_pot_id,
                Some(false),
            )?,
        )?;
        let secondary: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(cx, secondary_id, Some(false))?,
        )?;
        if unfinished.is_none() || secondary.is_none() {
            return Ok(());
        }
        if nn(&secondary)?.get_amount(cx)? < required_secondaries {
            return Ok(());
        }
        let secondary_name: String = nn(&nn(&secondary)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("You mix the {} into your potion", secondary_name)),
        )?;
        player.play_sound(cx, "mix")?;
        let _ = player.get_carried_items(cx)?.remove(cx, unfinished)?;
        if skill_capes::should_activate(cx, player, ItemId::HERBLAW_CAPE)? {
            mes(cx, &[format!("@gr2@Your Herblaw cape activates, saving your {}", secondary_name).as_str()])?;
        } else {
            // Have to do this because fish oil is stacked
            let _ = player
                .get_carried_items(cx)?
                .remove(cx, Some(Item::new_i32_i32(cx, secondary_id, required_secondaries)?))?;
        }
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, result_id)?))?;
        player.inc_exp(cx, skill::herblaw(cx)?.id(cx)?, xp, true)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay(cx, 2).await?;
            Box::pin(self.batch_custom_herb_second(
                cx,
                player,
                unfinished_pot_id,
                secondary_id,
                result_id,
                xp,
                required_secondaries,
            ))
            .await?;
        }
        Ok(())
    }
    pub async fn make_liquid(
        &self,
        cx: &Cx,
        player: Player,
        ingredient: Item,
        unfinished_pot: Item,
        is_swapped: bool,
    ) -> Result<bool> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(false);
        }
        let unfinished_pot_id: i32 = unfinished_pot.get_catalog_id(cx)?;
        let ingredient_id: i32 = ingredient.get_catalog_id(cx)?;
        let carried_items: CarriedItems = player.get_carried_items(cx)?;
        if ((unfinished_pot_id == ItemId::UNFINISHED_POTION.id())
            && ((ingredient_id == ItemId::GROUND_BAT_BONES.id()) || (ingredient_id == ItemId::GUAM_LEAF.id())))
            || ((ingredient_id == ItemId::UNFINISHED_POTION.id())
                && ((unfinished_pot_id == ItemId::GROUND_BAT_BONES.id())
                    || (unfinished_pot_id == ItemId::GUAM_LEAF.id())))
        {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You mix the liquid with the {}",
                    fastrsc_java::string::to_lower_case(
                        &nn(&ingredient.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                    )
                )),
            )?;
            player.message(cx, Some("Bang!!!"))?;
            display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, true)?;
            player.damage(cx, 8)?;
            say(cx, Some(player), None, &["Ow!"]).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You mixed this ingredients incorrectly and the mixture exploded!"),
            )?;
            // The potion or the herb may be gone by the end of the say, a deliberate deviation (design §2, U179).
            if (!ifheld(cx, player, unfinished_pot_id, 1)?) || (!ifheld(cx, player, ingredient_id, 1)?) {
                return Ok(false);
            }
            let _ = carried_items.remove(cx, Some(Item::new(cx, unfinished_pot_id)?))?;
            let _ = carried_items.remove(cx, Some(Item::new(cx, ingredient_id)?))?;
            let _ =
                carried_items.get_inventory(cx)?.add(cx, Some(Item::new_i32_i32(cx, ItemId::EMPTY_VIAL.id(), 1)?))?;
            return Ok(false);
        }
        if ((unfinished_pot_id == ItemId::UNFINISHED_OGRE_POTION.id())
            && (ingredient_id == ItemId::GROUND_BAT_BONES.id()))
            || ((unfinished_pot_id == ItemId::GROUND_BAT_BONES.id())
                && (ingredient_id == ItemId::UNFINISHED_OGRE_POTION.id()))
        {
            if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < 14 {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You need to have a herblaw level of 14 or over to mix this liquid"),
                )?;
                return Ok(false);
            }
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
                player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
                return Ok(false);
            }
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? >= 0)
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? < 6)
            {
                say(
                    cx,
                    Some(player),
                    None,
                    &[
                        "Hmmm...perhaps I shouldn't try and mix these items together",
                        "It might have unpredictable results...",
                    ],
                )
                .await?;
                return Ok(false);
            } else if carried_items.has_catalog_id_i32(cx, ingredient_id)?
                && carried_items.has_catalog_id_i32(cx, unfinished_pot_id)?
            {
                if !is_swapped {
                    thinkbubble(cx, Some(unfinished_pot))?;
                } else {
                    thinkbubble(cx, Some(ingredient))?;
                }
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "You mix the {} into the liquid",
                        fastrsc_java::string::to_lower_case(
                            &nn(&ingredient.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                        )
                    )),
                )?;
                player.player_server_message(cx, MessageType::QUEST, Some("You produce a strong potion"))?;
                let _ = carried_items.remove(cx, Some(Item::new(cx, ingredient_id)?))?;
                let _ = carried_items.remove(cx, Some(Item::new(cx, unfinished_pot_id)?))?;
                let _ = carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::OGRE_POTION.id())?))?;
                //the other half has been done already
                player.inc_exp(cx, skill::herblaw(cx)?.id(cx)?, 100, true)?;
            }
        }
        return Ok(false);
    }
    pub async fn do_grind(&self, cx: &Cx, player: Player, mortar: Item, item: Item) -> Result<()> {
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.send_member_error_message(cx)?;
            return Ok(());
        }
        let mut new_id: i32 = -1;
        match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
            ItemId::UNICORN_HORN => {
                new_id = ItemId::GROUND_UNICORN_HORN.id();
            }
            ItemId::BLUE_DRAGON_SCALE => {
                new_id = ItemId::GROUND_BLUE_DRAGON_SCALE.id();
            }
            /*
             * Quest items.
             */
            ItemId::BAT_BONES => {
                new_id = ItemId::GROUND_BAT_BONES.id();
            }
            ItemId::A_LUMP_OF_CHARCOAL => {
                new_id = ItemId::GROUND_CHARCOAL.id();
                player.message(cx, Some("You grind the charcoal to a powder"))?;
            }
            ItemId::CHOCOLATE_BAR => {
                new_id = ItemId::CHOCOLATE_DUST.id();
            }
            _ => {} /*
                     * End of Herblaw Quest Items.
                     */
        }
        if nn(&config(cx)?)?.want_runecraft(cx)? && self.oil_per_fish.get().get(&item.get_catalog_id(cx)?).is_some() {
            new_id = ItemId::FISH_OIL.id();
        }
        if new_id == (-1) {
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(false))?;
        }
        startbatch(cx, repeat)?;
        self.batch_grind(cx, player, Some(item), new_id).await?;
        Ok(())
    }
    pub async fn batch_grind(&self, cx: &Cx, player: Player, mut item: Option<Item>, new_id: i32) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, new_id)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        item = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&item)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        let fish: bool = nn(&config(cx)?)?.want_runecraft(cx)? && (new_id == ItemId::FISH_OIL.id());
        let mut min: i32 = 1;
        let mut max: i32 = 1;
        if fish {
            min = nn(&self.oil_per_fish.get().get(&nn(&item)?.get_catalog_id(cx)?))?.get(self.low.get())?;
            max = nn(&self.oil_per_fish.get().get(&nn(&item)?.get_catalog_id(cx)?))?.get(self.high.get())?;
        }
        if nn(&item)?.get_catalog_id(cx)? != ItemId::A_LUMP_OF_CHARCOAL.id() {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You grind the {} to {}",
                    (if fish {
                        "fish".to_string()
                    } else {
                        nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                    }),
                    (if fish { "oil".to_string() } else { "dust".to_string() })
                )),
            )?;
        }
        if ((nn(&item)?.get_catalog_id(cx)? == ItemId::A_LUMP_OF_CHARCOAL.id())
            || (nn(&item)?.get_catalog_id(cx)? == ItemId::BAT_BONES.id()))
            || fish
        {
            thinkbubble(cx, Some(Item::new(cx, ItemId::PESTLE_AND_MORTAR.id())?))?;
        }
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, new_id, data_conversions::random(cx, min, max)?)?))?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay(cx, 2).await?;
            Box::pin(self.batch_grind(cx, player, item, new_id)).await?;
        }
        Ok(())
    }
}
impl OpInvTrigger for Herblaw {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if data_conversions::in_array(cx, Some(Arr::of(Herblaw::UNIDENTIFIED_HERBS)), item.get_catalog_id(cx)?)?
                && fastrsc_java::string::equals_ignore_case(&command, "Identify")
            {
                self.handle_herb_identify(cx, item, player).await?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(Arr::of(Herblaw::UNIDENTIFIED_HERBS)),
            item.get_catalog_id(cx)?,
        )? && fastrsc_java::string::equals_ignore_case(&command, "Identify"));
    }
}
impl UseInvTrigger for Herblaw {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        used_with: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut second_def: Option<ItemHerbSecond> = None;
            let item_id: i32 = item.get_catalog_id(cx)?;
            let used_with_id: i32 = used_with.get_catalog_id(cx)?;
            let carried_items: CarriedItems = player.get_carried_items(cx)?;
            // Add secondary ingredient
            if {
                second_def = player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_herb_second(
                    cx,
                    item_id,
                    used_with_id,
                )?;
                second_def
            }
            .is_some()
            {
                self.do_herb_second(cx, player, item, used_with, second_def, false).await?;
            } else if {
                second_def = player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_herb_second(
                    cx,
                    used_with_id,
                    item_id,
                )?;
                second_def
            }
            .is_some()
            {
                self.do_herb_second(cx, player, used_with, item, second_def, true).await?;
            // Grind ingredient
            } else if item_id == ItemId::PESTLE_AND_MORTAR.id() {
                self.do_grind(cx, player, item, used_with).await?;
            } else if used_with_id == ItemId::PESTLE_AND_MORTAR.id() {
                self.do_grind(cx, player, used_with, item).await?;
            // Add herb to vial
            } else if item_id == ItemId::VIAL.id() {
                self.do_herblaw(cx, player, item, used_with).await?;
            } else if used_with_id == ItemId::VIAL.id() {
                self.do_herblaw(cx, player, used_with, item).await?;
            // Ogre potion (Watchtower quest)
            } else if (item_id == ItemId::UNFINISHED_OGRE_POTION.id())
                && (used_with_id == ItemId::GROUND_BAT_BONES.id())
            {
                self.make_liquid(cx, player, used_with, item, true).await?;
            } else if (item_id == ItemId::GROUND_BAT_BONES.id())
                && (used_with_id == ItemId::UNFINISHED_OGRE_POTION.id())
            {
                self.make_liquid(cx, player, item, used_with, false).await?;
            } else if (item_id == ItemId::UNFINISHED_POTION.id())
                && ((used_with_id == ItemId::GROUND_BAT_BONES.id()) || (used_with_id == ItemId::GUAM_LEAF.id()))
            {
                self.make_liquid(cx, player, item, used_with, false).await?;
            } else if (used_with_id == ItemId::UNFINISHED_POTION.id())
                && ((item_id == ItemId::GROUND_BAT_BONES.id()) || (item_id == ItemId::GUAM_LEAF.id()))
            {
                self.make_liquid(cx, player, used_with, item, true).await?;
            // Explosive compound (Digsite quest)
            } else if ((used_with_id == ItemId::NITROGLYCERIN.id()) && (item_id == ItemId::AMMONIUM_NITRATE.id()))
                || ((used_with_id == ItemId::AMMONIUM_NITRATE.id()) && (item_id == ItemId::NITROGLYCERIN.id()))
            {
                if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < 10 {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to have a herblaw level of 10 or over to mix this liquid"),
                    )?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
                    player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
                    return Ok(());
                }
                player.inc_exp(cx, skill::herblaw(cx)?.id(cx)?, 20, true)?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You mix the nitrate powder into the liquid"),
                )?;
                player.message(cx, Some("It has produced a foul mixture"))?;
                thinkbubble(cx, Some(Item::new(cx, ItemId::AMMONIUM_NITRATE.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::AMMONIUM_NITRATE.id())?))?;
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::NITROGLYCERIN.id())?))?;
                let _ =
                    carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::MIXED_CHEMICALS_1.id())?))?;
            } else if ((used_with_id == ItemId::GROUND_CHARCOAL.id()) && (item_id == ItemId::MIXED_CHEMICALS_1.id()))
                || ((used_with_id == ItemId::MIXED_CHEMICALS_1.id()) && (item_id == ItemId::GROUND_CHARCOAL.id()))
            {
                if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < 10 {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to have a herblaw level of 10 or over to mix this liquid"),
                    )?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
                    player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
                    return Ok(());
                }
                player.inc_exp(cx, skill::herblaw(cx)?.id(cx)?, 25, true)?;
                player.player_server_message(cx, MessageType::QUEST, Some("You mix the charcoal into the liquid"))?;
                player.message(cx, Some("It has produced an even fouler mixture"))?;
                thinkbubble(cx, Some(Item::new(cx, ItemId::GROUND_CHARCOAL.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::GROUND_CHARCOAL.id())?))?;
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::MIXED_CHEMICALS_1.id())?))?;
                let _ =
                    carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::MIXED_CHEMICALS_2.id())?))?;
            } else if ((used_with_id == ItemId::ARCENIA_ROOT.id()) && (item_id == ItemId::MIXED_CHEMICALS_2.id()))
                || ((used_with_id == ItemId::MIXED_CHEMICALS_2.id()) && (item_id == ItemId::ARCENIA_ROOT.id()))
            {
                if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < 10 {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to have a herblaw level of 10 or over to mix this liquid"),
                    )?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
                    player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
                    return Ok(());
                }
                player.inc_exp(cx, skill::herblaw(cx)?.id(cx)?, 30, true)?;
                player.message(cx, Some("You mix the root into the mixture"))?;
                player.message(cx, Some("You produce a potentially explosive compound..."))?;
                thinkbubble(cx, Some(Item::new(cx, ItemId::ARCENIA_ROOT.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::ARCENIA_ROOT.id())?))?;
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::MIXED_CHEMICALS_2.id())?))?;
                let _ =
                    carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::EXPLOSIVE_COMPOUND.id())?))?;
                say(cx, Some(player), None, &["Excellent this looks just right"]).await?;
            // Blamish oil (Heroes quest)
            } else if ((used_with_id == ItemId::UNFINISHED_HARRALANDER_POTION.id())
                && (item_id == ItemId::BLAMISH_SNAIL_SLIME.id()))
                || ((used_with_id == ItemId::BLAMISH_SNAIL_SLIME.id())
                    && (item_id == ItemId::UNFINISHED_HARRALANDER_POTION.id()))
            {
                if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < 25 {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need a herblaw level of 25 to make this potion"),
                    )?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
                    player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
                    return Ok(());
                }
                player.inc_exp(cx, skill::herblaw(cx)?.id(cx)?, 320, true)?;
                player.message(cx, Some("You mix the slime into your potion"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::UNFINISHED_HARRALANDER_POTION.id())?))?;
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::BLAMISH_SNAIL_SLIME.id())?))?;
                let _ = carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::BLAMISH_OIL.id())?))?;
            // Snakes weed potion (Legends quest)
            } else if ((used_with_id == ItemId::SNAKES_WEED_SOLUTION.id()) && (item_id == ItemId::ARDRIGAL.id()))
                || ((used_with_id == ItemId::ARDRIGAL.id()) && (item_id == ItemId::SNAKES_WEED_SOLUTION.id()))
            {
                if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < 45 {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to have a herblaw level of 45 or over to mix this potion"),
                    )?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
                    player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
                    return Ok(());
                }
                //player needs to have learned secret from gujuo
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 0)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? < 7)
                {
                    player.message(cx, Some("You're not quite sure what effect this will have."))?;
                    player.message(cx, Some("You decide against experimenting."))?;
                    return Ok(());
                }
                player.message(cx, Some("You add the Ardrigal to the Snakesweed Solution."))?;
                player.message(cx, Some("The mixture seems to bubble slightly with a strange effervescence..."))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::ARDRIGAL.id())?))?;
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::SNAKES_WEED_SOLUTION.id())?))?;
                let _ = carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::GUJUO_POTION.id())?))?;
            } else if ((used_with_id == ItemId::ARDRIGAL_SOLUTION.id()) && (item_id == ItemId::SNAKE_WEED.id()))
                || ((used_with_id == ItemId::SNAKE_WEED.id()) && (item_id == ItemId::ARDRIGAL_SOLUTION.id()))
            {
                if player.get_skills(cx)?.get_level(cx, skill::herblaw(cx)?.id(cx)?)? < 45 {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to have a herblaw level of 45 or over to mix this potion"),
                    )?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL)? != (-1) {
                    player.message(cx, Some("You need to complete Druidic ritual quest first"))?;
                    return Ok(());
                }
                //player needs to have learned secret from gujuo
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 0)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? < 7)
                {
                    player.message(cx, Some("You're not quite sure what effect this will have."))?;
                    player.message(cx, Some("You decide against experimenting."))?;
                    return Ok(());
                }
                player.message(cx, Some("You add the Snake Weed to the Ardrigal solution."))?;
                player.message(cx, Some("The mixture seems to bubble slightly with a strange effervescence..."))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::SNAKE_WEED.id())?))?;
                let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::ARDRIGAL_SOLUTION.id())?))?;
                let _ = carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::GUJUO_POTION.id())?))?;
            }
            // Runecraft potion
            let runecraft: bool = nn(&config(cx)?)?.want_runecraft(cx)?;
            let fish_oil: bool = (item_id == ItemId::FISH_OIL.id()) || (used_with_id == ItemId::FISH_OIL.id());
            let marrentill: bool = (item_id == ItemId::UNFINISHED_MARRENTILL_POTION.id())
                || (used_with_id == ItemId::UNFINISHED_MARRENTILL_POTION.id());
            let avantoe: bool = (item_id == ItemId::UNFINISHED_AVANTOE_POTION.id())
                || (used_with_id == ItemId::UNFINISHED_AVANTOE_POTION.id());
            if runecraft && ((fish_oil && marrentill) || (fish_oil && avantoe)) {
                if item_id == ItemId::FISH_OIL.id() {
                    self.do_custom_herb_second(cx, player, used_with_id, item_id).await?;
                } else {
                    self.do_custom_herb_second(cx, player, item_id, used_with_id).await?;
                }
            }
            // Potions added with Harvesting
            let harvesting: bool = nn(&config(cx)?)?.want_harvesting(cx)?;
            let sara_wine: bool =
                (item_id == ItemId::WINE_OF_SARADOMIN.id()) || (used_with_id == ItemId::WINE_OF_SARADOMIN.id());
            let dragonfruit: bool =
                (item_id == ItemId::SLICED_DRAGONFRUIT.id()) || (used_with_id == ItemId::SLICED_DRAGONFRUIT.id());
            let coconut: bool = (item_id == ItemId::HALF_COCONUT.id()) || (used_with_id == ItemId::HALF_COCONUT.id());
            let dwarfweed: bool = (item_id == ItemId::UNFINISHED_DWARFWEED_POTION.id())
                || (used_with_id == ItemId::UNFINISHED_DWARFWEED_POTION.id());
            let torstol: bool = (item_id == ItemId::UNFINISHED_TORSTOL_POTION.id())
                || (used_with_id == ItemId::UNFINISHED_TORSTOL_POTION.id());
            let reg_potion: bool = (((item_id == ItemId::FULL_MAGIC_POTION.id())
                || (used_with_id == ItemId::FULL_MAGIC_POTION.id()))
                || (item_id == ItemId::FULL_RANGING_POTION.id()))
                || (used_with_id == ItemId::FULL_RANGING_POTION.id());
            if harvesting && (((sara_wine && dwarfweed) || (dragonfruit && torstol)) || (coconut && reg_potion)) {
                if ((item_id == ItemId::WINE_OF_SARADOMIN.id()) || (item_id == ItemId::SLICED_DRAGONFRUIT.id()))
                    || (item_id == ItemId::HALF_COCONUT.id())
                {
                    self.do_custom_herb_second(cx, player, used_with_id, item_id).await?;
                } else {
                    self.do_custom_herb_second(cx, player, item_id, used_with_id).await?;
                }
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, used_with: Item) -> Result<bool> {
        let item_id: i32 = item.get_catalog_id(cx)?;
        let used_with_id: i32 = used_with.get_catalog_id(cx)?;
        if player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_item_herb_second(cx, item_id, used_with_id)?
            .is_some()
            || player
                .get_world(cx)?
                .get_server(cx)?
                .get_entity_handler(cx)?
                .get_item_herb_second(cx, used_with_id, item_id)?
                .is_some()
        {
            return Ok(true);
        } else if (item_id == ItemId::PESTLE_AND_MORTAR.id()) || (used_with_id == ItemId::PESTLE_AND_MORTAR.id()) {
            return Ok(true);
        } else if (item_id == ItemId::VIAL.id()) || (used_with_id == ItemId::VIAL.id()) {
            return Ok(true);
        } else if ((item_id == ItemId::UNFINISHED_OGRE_POTION.id()) && (used_with_id == ItemId::GROUND_BAT_BONES.id()))
            || ((item_id == ItemId::GROUND_BAT_BONES.id()) && (used_with_id == ItemId::UNFINISHED_OGRE_POTION.id()))
        {
            return Ok(true);
        } else if ((item_id == ItemId::UNFINISHED_POTION.id())
            && ((used_with_id == ItemId::GROUND_BAT_BONES.id()) || (used_with_id == ItemId::GUAM_LEAF.id())))
            || ((used_with_id == ItemId::UNFINISHED_POTION.id())
                && ((item_id == ItemId::GROUND_BAT_BONES.id()) || (item_id == ItemId::GUAM_LEAF.id())))
        {
            return Ok(true);
        } else if ((used_with_id == ItemId::NITROGLYCERIN.id()) && (item_id == ItemId::AMMONIUM_NITRATE.id()))
            || ((used_with_id == ItemId::AMMONIUM_NITRATE.id()) && (item_id == ItemId::NITROGLYCERIN.id()))
        {
            return Ok(true);
        } else if ((used_with_id == ItemId::GROUND_CHARCOAL.id()) && (item_id == ItemId::MIXED_CHEMICALS_1.id()))
            || ((used_with_id == ItemId::MIXED_CHEMICALS_1.id()) && (item_id == ItemId::GROUND_CHARCOAL.id()))
        {
            return Ok(true);
        } else if ((used_with_id == ItemId::ARCENIA_ROOT.id()) && (item_id == ItemId::MIXED_CHEMICALS_2.id()))
            || ((used_with_id == ItemId::MIXED_CHEMICALS_2.id()) && (item_id == ItemId::ARCENIA_ROOT.id()))
        {
            return Ok(true);
        } else if ((used_with_id == ItemId::UNFINISHED_HARRALANDER_POTION.id())
            && (item_id == ItemId::BLAMISH_SNAIL_SLIME.id()))
            || ((used_with_id == ItemId::BLAMISH_SNAIL_SLIME.id())
                && (item_id == ItemId::UNFINISHED_HARRALANDER_POTION.id()))
        {
            return Ok(true);
        } else if ((used_with_id == ItemId::SNAKES_WEED_SOLUTION.id()) && (item_id == ItemId::ARDRIGAL.id()))
            || ((used_with_id == ItemId::ARDRIGAL.id()) && (item_id == ItemId::SNAKES_WEED_SOLUTION.id()))
        {
            return Ok(true);
        } else if ((used_with_id == ItemId::ARDRIGAL_SOLUTION.id()) && (item_id == ItemId::SNAKE_WEED.id()))
            || ((used_with_id == ItemId::SNAKE_WEED.id()) && (item_id == ItemId::ARDRIGAL_SOLUTION.id()))
        {
            return Ok(true);
        }
        // Runecraft potion
        let runecraft: bool = player.get_config(cx)?.want_runecraft(cx)?;
        let fish_oil: bool = (item_id == ItemId::FISH_OIL.id()) || (used_with_id == ItemId::FISH_OIL.id());
        let marrentill: bool = (item_id == ItemId::UNFINISHED_MARRENTILL_POTION.id())
            || (used_with_id == ItemId::UNFINISHED_MARRENTILL_POTION.id());
        let avantoe: bool = (item_id == ItemId::UNFINISHED_AVANTOE_POTION.id())
            || (used_with_id == ItemId::UNFINISHED_AVANTOE_POTION.id());
        if runecraft && ((fish_oil && marrentill) || (fish_oil && avantoe)) {
            return Ok(true);
        }
        // Harvesting related pots
        let harvesting: bool = player.get_config(cx)?.want_harvesting(cx)?;
        let sara_wine: bool =
            (item_id == ItemId::WINE_OF_SARADOMIN.id()) || (used_with_id == ItemId::WINE_OF_SARADOMIN.id());
        let dragonfruit: bool =
            (item_id == ItemId::SLICED_DRAGONFRUIT.id()) || (used_with_id == ItemId::SLICED_DRAGONFRUIT.id());
        let coconut: bool = (item_id == ItemId::HALF_COCONUT.id()) || (used_with_id == ItemId::HALF_COCONUT.id());
        let dwarfweed: bool = (item_id == ItemId::UNFINISHED_DWARFWEED_POTION.id())
            || (used_with_id == ItemId::UNFINISHED_DWARFWEED_POTION.id());
        let torstol: bool = (item_id == ItemId::UNFINISHED_TORSTOL_POTION.id())
            || (used_with_id == ItemId::UNFINISHED_TORSTOL_POTION.id());
        let reg_potion: bool = (((item_id == ItemId::FULL_MAGIC_POTION.id())
            || (used_with_id == ItemId::FULL_MAGIC_POTION.id()))
            || (item_id == ItemId::FULL_RANGING_POTION.id()))
            || (used_with_id == ItemId::FULL_RANGING_POTION.id());
        if harvesting && (((sara_wine && dwarfweed) || (dragonfruit && torstol)) || (coconut && reg_potion)) {
            return Ok(true);
        }
        return Ok(false);
    }
}
