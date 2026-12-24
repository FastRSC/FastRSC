// Translated from fastrsc/content/plugins/authentic/skills/smithing/Smithing.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::external::item_smithing_def::ItemSmithingDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::can_receive;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::math_util;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_bone_to_pick::ABoneToPick;

pub struct Smithing {
    me: Weak<Smithing>,
    pub dorics_anvil: Field<i32>,
    pub anvil: Field<i32>,
    pub lava_anvil: Field<i32>,
}
impl Smithing {
    pub fn new(cx: &Cx) -> Result<Rc<Smithing>> {
        #[allow(unused_mut)]
        let mut this_dorics_anvil: i32 = 177;
        #[allow(unused_mut)]
        let mut this_anvil: i32 = 50;
        #[allow(unused_mut)]
        let mut this_lava_anvil: i32 = 1285;
        Ok(Rc::new_cyclic(|me| Smithing {
            me: me.clone(),
            dorics_anvil: Field::new(this_dorics_anvil),
            anvil: Field::new(this_anvil),
            lava_anvil: Field::new(this_lava_anvil),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Smithing> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn allow_dorics(&self, cx: &Cx, player: Player) -> Result<bool> {
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DORICS_QUEST)? > (-1) {
            let doric: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::DORIC.id(), 20)?;
            if doric.is_some() {
                npcsay(cx, Some(player), doric, &["Heh who said you could use that?"]).await?;
            }
            //message likely not given out, see https://classic.runescape.wiki/w/Transcript:Doric?diff=79647&oldid=79230
            //player.message("You need to finish Doric's quest to use this anvil");
            return Ok(false);
        }
        return Ok(true);
    }
    pub fn smithing_checks(&self, cx: &Cx, obj: GameObject, item: Item, player: Player) -> Result<bool> {
        // Not an anvil or Doric's Anvil...
        if !((obj.get_id(cx)? == 50) || (obj.get_id(cx)? == 177)) {
            return Ok(false);
        }
        if !player.within_range(cx, obj, 1)? {
            return Ok(false);
        }
        // Using hammer with anvil.
        if item.get_catalog_id(cx)? == ItemId::HAMMER.id() {
            player.message(cx, Some("To forge items use the metal you wish to work with the anvil"))?;
            return Ok(false);
        }
        let min_smithing_level: i32 = self.min_smithing_level(cx, item.get_catalog_id(cx)?)?;
        // Special Dragon Square Shield Case
        if ((min_smithing_level < 0) && (item.get_catalog_id(cx)? != ItemId::RIGHT_HALF_DRAGON_SQUARE_SHIELD.id()))
            && (item.get_catalog_id(cx)? != ItemId::LEFT_HALF_DRAGON_SQUARE_SHIELD.id())
        {
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(false);
        }
        let max_item_id: i32 = player.get_config(cx)?.restrict_item_id(cx)?;
        let world_supports_gold_smithing: bool = (!player.get_config(cx)?.lacks_gold_smithing(cx)?)
            && (math_util::max_unsigned(cx, max_item_id, ItemId::GOLDEN_BOWL.id())? == max_item_id);
        if (item.get_catalog_id(cx)? == ItemId::GOLD_BAR.id()) && (!world_supports_gold_smithing) {
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(false);
        }
        if player.get_skills(cx)?.get_level(cx, skill::smithing(cx)?.id(cx)?)? < min_smithing_level {
            if item.get_catalog_id(cx)? != ItemId::GOLD_BAR.id() {
                player.message(
                    cx,
                    Some(&format!(
                        "You need at least level {} smithing to work with {}",
                        min_smithing_level,
                        text::replace_all(
                            &fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            ),
                            "bar",
                            ""
                        )?
                    )),
                )?;
            } else {
                // not entirely sure should give message here or this one is once Legends started
                // on OSRS the advice is to try to use furnace
                // Logg tested before legends but with level past 50 and was "You're not quite sure what to make from the gold.."
                player.message(cx, Some("You need at least level 50 smithing to work gold..."))?;
            }
            return Ok(false);
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::HAMMER.id(), Some(false))? < 1 {
            player.player_server_message(cx, MessageType::QUEST, Some("You need a hammer to work the metal with."))?;
            return Ok(false);
        }
        return Ok(true);
    }
    pub async fn begin_smithing(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        // Combining Dragon Square Shield Halves
        if (item.get_catalog_id(cx)? == ItemId::RIGHT_HALF_DRAGON_SQUARE_SHIELD.id())
            || (item.get_catalog_id(cx)? == ItemId::LEFT_HALF_DRAGON_SQUARE_SHIELD.id())
        {
            self.attempt_dragon_square_combine(cx, item, player).await?;
            return Ok(());
        }
        let max_item_id: i32 = player.get_config(cx)?.restrict_item_id(cx)?;
        let world_supports_gold_smithing: bool = (!player.get_config(cx)?.lacks_gold_smithing(cx)?)
            && (math_util::max_unsigned(cx, max_item_id, ItemId::GOLDEN_BOWL.id())? == max_item_id);
        // Failure to make a gold bowl without Legend's Quest.
        if (((item.get_catalog_id(cx)? == ItemId::GOLD_BAR.id()) && world_supports_gold_smithing)
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 0))
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? <= 2)
        {
            player.message(cx, Some("You're not quite sure what to make from the gold.."))?;
            return Ok(());
        }
        // Gold
        if item.get_catalog_id(cx)? == ItemId::GOLD_BAR.id() {
            if world_supports_gold_smithing {
                player.message(cx, Some("What would you like to make?"))?;
                self.handle_gold_smithing(cx, player).await?;
            } else {
                player.message(cx, Some("Nothing interesting happens"))?;
            }
            return Ok(());
        }
        player.message(cx, Some("What would you like to make?"))?;
        self.handle_smithing(cx, item, player).await?;
        Ok(())
    }
    pub async fn attempt_dragon_square_combine(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        if player.get_skills(cx)?.get_level(cx, skill::smithing(cx)?.id(cx)?)? < 60 {
            player.message(cx, Some("You need a smithing ability of at least 60 to complete this task."))?;
        } else {
            // non-kosher this message
            if (player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                cx,
                ItemId::RIGHT_HALF_DRAGON_SQUARE_SHIELD.id(),
                Some(false),
            )? < 1)
                || (player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                    cx,
                    ItemId::LEFT_HALF_DRAGON_SQUARE_SHIELD.id(),
                    Some(false),
                )? < 1)
            {
                player.message(cx, Some("You need the two shield halves to repair the shield."))?;
            } else {
                mes(cx, &["You set to work trying to fix the ancient shield."])?;
                delay(cx, 2).await?;
                mes(cx, &["You hammer long and hard and use all of your skill."])?;
                delay(cx, 2).await?;
                mes(cx, &["Eventually, it is ready..."])?;
                delay(cx, 2).await?;
                mes(cx, &["You have repaired the Dragon Square Shield."])?;
                delay(cx, 2).await?;
                if player.get_carried_items(cx)?.remove_items(
                    cx,
                    &[
                        Item::new(cx, ItemId::RIGHT_HALF_DRAGON_SQUARE_SHIELD.id())?,
                        Item::new(cx, ItemId::LEFT_HALF_DRAGON_SQUARE_SHIELD.id())?,
                    ],
                )? {
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::DRAGON_SQUARE_SHIELD.id())?))?;
                    player.inc_exp(cx, skill::smithing(cx)?.id(cx)?, 300, true)?;
                }
            }
        }
        Ok(())
    }
    pub async fn handle_gold_smithing(&self, cx: &Cx, player: Player) -> Result<()> {
        let gold_option: i32 = multi_player_strs(cx, player, &["Golden bowl.", "Cancel"]).await?;
        if gold_option == 1 {
            return Ok(());
        }
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.message(cx, Some("This feature is members only"))?;
            return Ok(());
        }
        if !can_receive(cx, player, Item::new(cx, ItemId::GOLDEN_BOWL.id())?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        /*if (player.isBusy()) {
            return;
        }*/
        if gold_option == 0 {
            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::GOLD_BAR.id(), Some(false))? < 2 {
                player.message(cx, Some("You need two bars of gold to make this item."))?;
                return Ok(());
            }
            let to_make: i32 = if nn(&config(cx)?)?.batch_progression(cx)? {
                (player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::GOLD_BAR.id(), Some(false))? / 2)
            } else {
                1
            };
            startbatch(cx, to_make)?;
            self.batch_gold_smithing(cx, player).await?;
        }
        Ok(())
    }
    pub async fn batch_gold_smithing(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::GOLD_BAR.id(), Some(false))? < 2 {
            player.message(cx, Some("You need two bars of gold to make this item."))?;
            return Ok(());
        }
        mes(cx, &["You hammer the metal..."])?;
        delay(cx, 3).await?;
        if !formulae::break_golden_item(cx, 50, player.get_skills(cx)?.get_level(cx, skill::smithing(cx)?.id(cx)?)?)? {
            // The gold bars may be gone by the end of the wait, a deliberate deviation (design §2, U179).
            if !ifheld(cx, player, ItemId::GOLD_BAR.id(), 2)? {
                return Ok(());
            }
            for x in 0..2 {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GOLD_BAR.id())?))?;
            }
            player.message(cx, Some("You forge a beautiful bowl made out of solid gold."))?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new_i32_i32(cx, ItemId::GOLDEN_BOWL.id(), 1)?))?;
            player.inc_exp(cx, skill::smithing(cx)?.id(cx)?, 120, true)?;
        } else {
            player.message(cx, Some("You make a mistake forging the bowl.."))?;
            delay(cx, 3).await?;
            player.message(cx, Some("You pour molten gold all over the floor.."))?;
            // The gold bar may be gone by the end of the wait, a deliberate deviation (design §2, U182).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GOLD_BAR.id())?))? == ((-1) as i64) {
                return Ok(());
            }
            player.inc_exp(cx, skill::smithing(cx)?.id(cx)?, 4, true)?;
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_gold_smithing(cx, player)).await?;
        }
        Ok(())
    }
    pub async fn handle_smithing(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        // First Smithing Menu
        let first_type: i32 = self.first_menu(cx, item, player).await?;
        if first_type < 0 {
            return Ok(());
        }
        /*if (player.isBusy()) {
            return;
        }*/
        // Second Smithing Menu
        let second_type: i32 = self.second_menu(cx, item, player, first_type).await?;
        if second_type < 0 {
            return Ok(());
        }
        // Distribute to the correct function to make our final choice
        let to_make: i32 = self.choose_item(cx, player, second_type).await?;
        if to_make == (-1) {
            return Ok(());
        }
        let def: Option<ItemSmithingDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_smithing_def(cx, (self.get_bar_type(cx, item.get_catalog_id(cx)?)? * 24) + to_make)?;
        if def.is_none() {
            // No definition found
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(());
        }
        let make_count: i32 = self.get_count(cx, def, item, player).await?;
        if make_count == (-1) {
            return Ok(());
        }
        startbatch(cx, make_count)?;
        self.batch_smithing(cx, player, item, def).await?;
        Ok(())
    }
    pub async fn batch_smithing(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        def: Option<ItemSmithingDef>,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, nn(&def)?.get_item_id(cx)?)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::smithing(cx)?.id(cx)?)? < nn(&def)?.get_required_level(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "You need to be at least level {} smithing to do that",
                    nn(&def)?.get_required_level(cx)?
                )),
            )?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(false))?
            < nn(&def)?.get_required_bars(cx)?
        {
            player.message(
                cx,
                Some(&format!("You need {} bars of metal to make this item", nn(&def)?.get_required_bars(cx)?)),
            )?;
            return Ok(());
        }
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to smith"))?;
                return Ok(());
            }
        }
        player.play_sound(cx, "anvil")?;
        {
            let mut x: i32 = 0;
            while x < nn(&def)?.get_required_bars(cx)? {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                x += 1;
            }
        }
        thinkbubble(cx, Some(item))?;
        let stackable: bool = nn(&player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_item_def(cx, nn(&def)?.get_item_id(cx)?)?)?
        .is_stackable(cx)?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!(
                "You hammer the metal and make {}",
                Smithing::hammered(
                    cx,
                    nn(&player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_entity_handler(cx)?
                        .get_item_def(cx, nn(&def)?.get_item_id(cx)?)?)?
                    .get_name(cx)?,
                    stackable,
                    nn(&def)?.get_amount(cx)?
                )?
            )),
        )?;
        if stackable {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new_i32_i32(cx, nn(&def)?.get_item_id(cx)?, nn(&def)?.get_amount(cx)?)?))?;
        } else {
            {
                let mut x: i32 = 0;
                while x < nn(&def)?.get_amount(cx)? {
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32(cx, nn(&def)?.get_item_id(cx)?, 1)?))?;
                    x += 1;
                }
            }
        }
        player.inc_exp(
            cx,
            skill::smithing(cx)?.id(cx)?,
            self.get_smithing_exp(cx, item.get_catalog_id(cx)?, nn(&def)?.get_required_bars(cx)?)?,
            true,
        )?;
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_smithing(cx, player, item, def)).await?;
        }
        Ok(())
    }
    pub async fn first_menu(&self, cx: &Cx, item: Item, player: Player) -> Result<i32> {
        let mut option: i32 = 0;
        let options: List<String> = List::new();
        let max_item_id: i32 = player.get_config(cx)?.restrict_item_id(cx)?;
        // Steel Bar
        if item.get_catalog_id(cx)? == ItemId::STEEL_BAR.id() {
            options.add_all(&list!["Make Weapon".to_string(), "Make Armour".to_string(),]);
            if player.get_config(cx)?.can_feature_membs(cx)? {
                options.add("Make Missile Heads".to_string());
            }
            if math_util::max_unsigned(cx, max_item_id, ItemId::NAILS.id())? == max_item_id {
                options.add("Make Nails".to_string());
            }
            options.add("Cancel".to_string());
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            option = multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?;
            // Cancel
            if option == (final_options.len() - 1) {
                return Ok(-1);
            }
            // Missile Heads or Nails
            if option > 1 {
                if (option == 2) && (!options.contains(&"Make Missile Heads".to_string())) {
                    // set as nails
                    option = 3;
                }
            }
            return Ok(option);
        }
        // Bronze Bar
        if item.get_catalog_id(cx)? == ItemId::BRONZE_BAR.id() {
            options.add_all(&list!["Make Weapon".to_string(), "Make Armour".to_string(),]);
            if player.get_config(cx)?.can_feature_membs(cx)? {
                options.add("Make Missile Heads".to_string());
            }
            if math_util::max_unsigned(cx, max_item_id, ItemId::BRONZE_WIRE.id())? == max_item_id {
                options.add("Make Craft Item".to_string());
            }
            options.add("Cancel".to_string());
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            option = multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?;
            // Cancel
            if option == (final_options.len() - 1) {
                return Ok(-1);
            }
            // Missile Heads or Craft Item
            if option > 1 {
                if (option == 2) && (!options.contains(&"Make Missile Heads".to_string())) {
                    // set as nails
                    option = 3;
                }
            }
            return Ok(option);
        }
        // Any other bar.
        options.add_all(&list!["Make Weapon".to_string(), "Make Armour".to_string(),]);
        if player.get_config(cx)?.can_feature_membs(cx)? {
            options.add("Make Missile Heads".to_string());
        }
        options.add("Cancel".to_string());
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        option = multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?;
        if option == (final_options.len() - 1) {
            return Ok(-1);
        }
        return Ok(option);
    }
    pub async fn second_menu(&self, cx: &Cx, item: Item, player: Player, first_type: i32) -> Result<i32> {
        let mut offset: i32 = 0;
        let options: List<String> = List::new();
        // Weapon
        if first_type == 0 {
            player.message(cx, Some("Choose a type of weapon to make"))?;
            options.add("Dagger".to_string());
            if player.get_config(cx)?.can_feature_membs(cx)? {
                options.add("Throwing Knife".to_string());
            }
            options.add_all(&list!["Sword".to_string(), "Axe".to_string(), "Mace".to_string(),]);
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let mut option: i32 =
                multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?;
            if (option > 0) && (!options.contains(&"Throwing Knife".to_string())) {
                option += 1;
            }
            return Ok(option);
        }
        offset += 5;
        // Armour
        if first_type == 1 {
            player.message(cx, Some("Choose a type of armour to make"))?;
            let mut option: i32 = multi_player_strs(cx, player, &["Helmet", "Shield", "Armour"]).await?;
            // Cancel
            if option < 0 {
                return Ok(-1);
            }
            return Ok(offset + option);
        }
        offset += 3;
        if first_type == 2 {
            if !nn(&config(cx)?)?.member_world(cx)? {
                player.message(cx, Some("This feature is members only"))?;
                return Ok(-1);
            }
            let mut option: i32 = 0;
            // During or after Tourist Trap
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? >= 8)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == (-1))
            {
                option = multi_player_strs(cx, player, &["Make Arrow Heads.", "Forge Dart Tips.", "Cancel."]).await?;
                // Cancel
                if option == 2 {
                    return Ok(-1);
                }
            } else {
                // Before Tourist Trap
                option = multi_player_strs(cx, player, &["Make Arrow Heads.", "Cancel."]).await?;
                // Cancel
                if option == 2 {
                    return Ok(-1);
                }
            }
            // Cancel
            if option < 0 {
                return Ok(-1);
            }
            return Ok(offset + option);
        }
        if first_type == 3 {
            // Nails
            if item.get_catalog_id(cx)? == ItemId::STEEL_BAR.id() {
                self.make_nails(cx, item, player)?;
            } else {
                // Bronze Wire
                if item.get_catalog_id(cx)? == ItemId::BRONZE_BAR.id() {
                    self.make_wire(cx, item, player).await?;
                }
            }
        }
        return Ok(-1);
    }
    pub fn make_nails(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, ItemId::NAILS.id())?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::smithing(cx)?.id(cx)?)? < 34 {
            player.message(cx, Some("You need to be at least level 34 smithing to do that"))?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::STEEL_BAR.id(), Some(false))? < 1 {
            player.player_server_message(cx, MessageType::QUEST, Some("You need 1 bar of metal to make this item"))?;
            return Ok(());
        }
        thinkbubble(cx, Some(item))?;
        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::STEEL_BAR.id())?))?;
        player.player_server_message(cx, MessageType::QUEST, Some("You hammer the metal and make some nails"))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::NAILS.id(), 2)?))?;
        player.inc_exp(cx, skill::smithing(cx)?.id(cx)?, 150, true)?;
        Ok(())
    }
    pub async fn make_wire(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        player.message(cx, Some("What sort of craft item do you want to make?"))?;
        let bronze_wire_option: i32 = multi_player_strs(cx, player, &["Bronze Wire(1 bar)", "Cancel"]).await?;
        if bronze_wire_option == 1 {
            return Ok(());
        }
        if !nn(&config(cx)?)?.member_world(cx)? {
            player.message(cx, Some("This feature is members only"))?;
            return Ok(());
        }
        if !can_receive(cx, player, Item::new(cx, ItemId::BRONZE_WIRE.id())?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        /*if (player.isBusy()) {
            return;
        }*/
        if player.get_skills(cx)?.get_level(cx, skill::smithing(cx)?.id(cx)?)? < 4 {
            player.message(cx, Some("You need to be at least level 4 smithing to do that"))?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::BRONZE_BAR.id(), Some(false))? < 1 {
            player.player_server_message(cx, MessageType::QUEST, Some("You need 1 bar of metal to make this item"))?;
            return Ok(());
        }
        if bronze_wire_option == 0 {
            thinkbubble(cx, Some(item))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BRONZE_BAR.id())?))?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You hammer the Bronze Bar and make some bronze wire"),
            )?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new_i32_i32(cx, ItemId::BRONZE_WIRE.id(), 1)?))?;
            player.inc_exp(cx, skill::smithing(cx)?.id(cx)?, 50, true)?;
        }
        Ok(())
    }
    pub async fn choose_item(&self, cx: &Cx, player: Player, second_type: i32) -> Result<i32> {
        // Dagger
        if second_type == 0 {
            return Ok(0);
        } else {
            // Throwing Knife
            if second_type == 1 {
                if !nn(&config(cx)?)?.member_world(cx)? {
                    player.message(cx, Some("This feature is members only"))?;
                    return Ok(-1);
                }
                return Ok(1);
            } else {
                // Sword
                if second_type == 2 {
                    return Ok(self.sword_choice(cx, player).await?);
                } else {
                    // Axe
                    if second_type == 3 {
                        return Ok(self.axe_choice(cx, player).await?);
                    } else {
                        // Mace
                        if second_type == 4 {
                            return Ok(9);
                        } else {
                            // Helmet
                            if second_type == 5 {
                                return Ok(self.helmet_choice(cx, player).await?);
                            } else {
                                // Shield
                                if second_type == 6 {
                                    return Ok(self.shield_choice(cx, player).await?);
                                } else {
                                    // Armour
                                    if second_type == 7 {
                                        return Ok(self.armour_choice(cx, player).await?);
                                    } else {
                                        // Arrowheads
                                        if second_type == 8 {
                                            return Ok(18);
                                        } else {
                                            // Dart tips
                                            if second_type == 9 {
                                                if (player.get_quest_stage(
                                                    cx,
                                                    fastrsc_content_api::api::constants::quests::TOURIST_TRAP,
                                                )? >= 8)
                                                    || (player.get_quest_stage(
                                                        cx,
                                                        fastrsc_content_api::api::constants::quests::TOURIST_TRAP,
                                                    )? == (-1))
                                                {
                                                    return Ok(20);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        return Ok(-1);
    }
    pub async fn sword_choice(&self, cx: &Cx, player: Player) -> Result<i32> {
        player.message(cx, Some("What sort of sword do you want to make?"))?;
        let option: i32 = multi_player_strs(
            cx,
            player,
            &["Short sword", "Long sword (2 bars)", "Scimitar (2 bars)", "2-handed sword (3 bars)"],
        )
        .await?;
        if option == 0 {
            return Ok(2); // Short Sword
        } else if option == 1 {
            return Ok(3); // Long Sword
        } else if option == 2 {
            return Ok(4); // Scimitar
        } else {
            if option == 3 {
                return Ok(5); // 2-handed Sword
            }
        }
        return Ok(-1);
    }
    pub async fn axe_choice(&self, cx: &Cx, player: Player) -> Result<i32> {
        player.message(cx, Some("What sort of axe do you want to make?"))?;
        let option: i32 = multi_player_strs(cx, player, &["Hatchet", "Battle Axe (3 bars)"]).await?;
        if option == 0 {
            return Ok(6); // Hatchet
        } else {
            if option == 1 {
                return Ok(8); // Battle Axe
            }
        }
        return Ok(-1);
    }
    pub async fn helmet_choice(&self, cx: &Cx, player: Player) -> Result<i32> {
        player.message(cx, Some("What sort of helmet do you want to make?"))?;
        let option: i32 = multi_player_strs(cx, player, &["Medium Helmet", "Large Helmet (2 bars)"]).await?;
        if option == 0 {
            return Ok(10); // Medium Helmet
        } else {
            if option == 1 {
                return Ok(11); // Large Helmet
            }
        }
        return Ok(-1);
    }
    pub async fn shield_choice(&self, cx: &Cx, player: Player) -> Result<i32> {
        player.message(cx, Some("What sort of shield do you want to make?"))?;
        let option: i32 = multi_player_strs(cx, player, &["Square Shield (2 bars)", "Kite Shield (3 bars)"]).await?;
        if option == 0 {
            return Ok(12); // Square Shield
        } else {
            if option == 1 {
                return Ok(13); // Kite Shield
            }
        }
        return Ok(-1);
    }
    pub async fn armour_choice(&self, cx: &Cx, player: Player) -> Result<i32> {
        player.message(cx, Some("What sort of armour do you want to make?"))?;
        let chain_legs: bool = nn(&config(cx)?)?.want_chain_legs(cx)?;
        let options: List<String> = List::new();
        if chain_legs {
            options.add("Chain mail legs (2 bars)".to_string());
        }
        options.add("Chain mail body (3 bars)".to_string());
        options.add("Plate mail body (5 bars)".to_string());
        options.add("Plate mail legs (3 bars)".to_string());
        options.add("Plated Skirt (3 bars)".to_string());
        if nn(&config(cx)?)?.want_custom_sprites(cx)? {
            options.add("Chain mail top (3 bars)".to_string());
            options.add("Plate mail top (5 bars)".to_string());
        }
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        let mut option: i32 = multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?;
        if chain_legs && (option >= 0) {
            if option == 0 {
                return Ok(21); // Chain Mail Legs
            } else {
                option -= 1;
            }
        }
        if option == 0 {
            return Ok(14); // Chain Mail Body
        } else if option == 1 {
            return Ok(15); // Plate Mail Body
        } else if option == 2 {
            return Ok(16); // Plate Mail Legs
        } else if option == 3 {
            return Ok(17); // Plated Skirt
        } else if nn(&config(cx)?)?.want_custom_sprites(cx)? {
            if option == 4 {
                return Ok(22); // Chain mail top
            } else if option == 5 {
                return Ok(23); // Plate mail top
            }
        }
        return Ok(-1);
    }
    pub async fn get_count(&self, cx: &Cx, def: Option<ItemSmithingDef>, item: Item, player: Player) -> Result<i32> {
        let mut count: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            let options: Arr<Option<String>> = arr![
                Some("Make 1".to_string()),
                Some("Make 5".to_string()),
                Some("Make 10".to_string()),
                Some("Make All".to_string()),
            ];
            count = multi_player_strs(cx, player, &options.to_vec()).await?;
            if count == (-1) {
                return Ok(-1);
            }
            let maximum_make_count: i32 = num::idiv(
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(false))?,
                nn(&def)?.get_required_bars(cx)?,
            )?;
            return Ok(if count != 3 {
                text::parse_int(&text::replace_all(&nn(&options.get(count)?)?, "Make ", "")?)?
            } else {
                maximum_make_count
            });
        }
        return Ok(count);
    }
    /// Gets the smithing exp for the given amount of the right bars
    pub fn get_smithing_exp(&self, cx: &Cx, bar_id: i32, bar_count: i32) -> Result<i32> {
        let exps: Arr<i32> = arr![50, 100, 150, 200, 250, 300,];
        let type_: i32 = self.get_bar_type(cx, bar_id)?;
        if type_ < 0 {
            return Ok(0);
        }
        return Ok((exps.get(type_)? * bar_count));
    }
    /// Gets the min level required to smith a bar
    pub fn min_smithing_level(&self, cx: &Cx, bar_id: i32) -> Result<i32> {
        let levels: Arr<i32> = arr![1, 15, 30, 50, 70, 85,];
        let type_: i32 = self.get_bar_type(cx, bar_id)?;
        if type_ < 0 {
            return Ok(-1);
        }
        return Ok(levels.get(type_)?);
    }
    /// Gets the type of bar we have
    pub fn get_bar_type(&self, cx: &Cx, bar_id: i32) -> Result<i32> {
        match ItemId::get_by_id(cx, bar_id)? {
            ItemId::BRONZE_BAR => {
                return Ok(0);
            }
            ItemId::IRON_BAR => {
                return Ok(1);
            }
            ItemId::STEEL_BAR => {
                return Ok(2);
            }
            ItemId::GOLD_BAR | ItemId::MITHRIL_BAR => {
                return Ok(3);
            }
            ItemId::ADAMANTITE_BAR => {
                return Ok(4);
            }
            ItemId::RUNITE_BAR => {
                return Ok(5);
            }
            _ => {}
        }
        return Ok(-1);
    }
    /// What the anvil's line says was made, a deliberate deviation (design §2, U226): Jagex's words, as the recordings show,
    /// never naming the metal ("a kite shield", "an axe", "10 arrow heads"), with "some throwing knives." and the dart
    /// tips' full stop.
    pub fn hammered(cx: &Cx, name: String, stackable: bool, amount: i32) -> Result<String> {
        let made: String = text::replace_first(
            &fastrsc_java::string::to_lower_case(&name),
            "\\b(bronze|iron|steel|mithril|adamantite|rune) ",
            "",
        )?;
        if made == "throwing knife" {
            return Ok("some throwing knives.".to_string());
        }
        if stackable {
            return Ok(format!(
                "{} {}{}",
                amount,
                made,
                (if made == "dart tips" { ".".to_string() } else { "".to_string() })
            ));
        }
        return Ok(format!(
            "{}{}",
            (if text::index_of_char("aeiou", text::char_at(&made, 0)?) >= 0 {
                "an ".to_string()
            } else {
                "a ".to_string()
            }),
            made
        ));
    }
}
impl UseLocTrigger for Smithing {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == self.anvil.get()) || (obj.get_id(cx)? == self.dorics_anvil.get()))
            || (obj.get_id(cx)? == self.lava_anvil.get()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == self.dorics_anvil.get()) || (obj.get_id(cx)? == self.anvil.get()))
                && (item.get_catalog_id(cx)? == ItemId::ALUMINIUM_BAR.id())
            {
                ABoneToPick::make_aluminium_cog(cx, player).await?;
                return Ok(());
            }
            if obj.get_id(cx)? == self.lava_anvil.get() {
                if player.get_cache(cx)?.has_key(cx, Some("miniquest_dwarf_youth_rescue"))?
                    && (player.get_cache(cx)?.get_int(cx, "miniquest_dwarf_youth_rescue")? == 2)
                {
                    if item.get_catalog_id(cx)? == ItemId::DRAGON_BAR.id() {
                        if !player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .has_in_inventory(cx, ItemId::HAMMER.id())?
                        {
                            player.message(cx, Some("You need a hammer to do that"))?;
                            return Ok(());
                        }
                        if get_current_level(cx, Some(player), skill::smithing(cx)?.id(cx)?)? < 90 {
                            player.message(cx, Some("You need 90 smithing to work dragon metal"))?;
                            return Ok(());
                        }
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DRAGON_BAR.id())?))?
                            > ((-1) as i64)
                        {
                            give(cx, Some(player), ItemId::DRAGON_METAL_CHAIN.id(), 50)?;
                            player.inc_exp(cx, skill::smithing(cx)?.id(cx)?, 1000, true)?;
                        }
                    } else {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
                return Ok(());
            }
            // Doric's Anvil
            if (obj.get_id(cx)? == self.dorics_anvil.get()) && (!self.allow_dorics(cx, player).await?) {
                return Ok(());
            }
            if !self.smithing_checks(cx, obj, item, player)? {
                return Ok(());
            }
            self.begin_smithing(cx, item, player).await?;
            Ok(())
        })
    }
}
