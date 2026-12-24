// Translated from fastrsc/content/plugins/authentic/quests/members/digsite/DigsiteDigAreas.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npc_walk_from_player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DigsiteDigAreas {
    me: Weak<DigsiteDigAreas>,
    pub training_area_items: Field<Arr<i32>>,
    pub digsite_level1_items: Field<Arr<i32>>,
    pub digsite_level2_items: Field<Arr<i32>>,
    pub digsite_level3_items: Field<Arr<i32>>,
}
impl DigsiteDigAreas {
    pub const SOIL: &'static [i32] = &[1065, 1066, 1067];
    pub const ROCK: i32 = 1059;
    pub fn new(cx: &Cx) -> Result<Rc<DigsiteDigAreas>> {
        #[allow(unused_mut)]
        let mut this_training_area_items: Arr<i32> = arr![
            ItemId::NOTHING.id(),
            ItemId::NOTHING_INTEREST.id(),
            ItemId::VASE.id(),
            ItemId::BROKEN_ARROW.id(),
            ItemId::COINS.id(),
            ItemId::CRACKED_ROCK_SAMPLE.id(),
            ItemId::A_LUMP_OF_CHARCOAL.id(),
        ];
        #[allow(unused_mut)]
        let mut this_digsite_level1_items: Arr<i32> = arr![
            ItemId::NOTHING.id(),
            ItemId::BONES.id(),
            ItemId::OPAL.id(),
            ItemId::OLD_BOOT.id(),
            ItemId::OLD_TOOTH.id(),
            ItemId::BROKEN_GLASS.id(),
            ItemId::COPPER_ORE.id(),
            ItemId::ROTTEN_APPLES.id(),
            ItemId::BUTTONS.id(),
            ItemId::RUSTY_SWORD.id(),
            ItemId::VASE.id(),
        ];
        #[allow(unused_mut)]
        let mut this_digsite_level2_items: Arr<i32> = arr![
            ItemId::NOTHING.id(),
            ItemId::BONES.id(),
            ItemId::PURPLEDYE.id(),
            ItemId::POT.id(),
            ItemId::CLAY.id(),
            ItemId::BROKEN_GLASS_DIGSITE_LVL_2.id(),
            ItemId::RATS_TAIL.id(),
            ItemId::BROKEN_STAFF.id(),
            ItemId::DAMAGED_ARMOUR_2.id(),
            ItemId::JUG.id(),
            ItemId::OLD_BOOT.id(),
        ];
        #[allow(unused_mut)]
        let mut this_digsite_level3_items: Arr<i32> = arr![
            ItemId::NOTHING.id(),
            ItemId::BONES.id(),
            ItemId::DAMAGED_ARMOUR_1.id(),
            ItemId::BROKEN_STAFF.id(),
            ItemId::TALISMAN_OF_ZAROS.id(),
            ItemId::BROKEN_ARROW.id(),
            ItemId::BRONZE_SPEAR.id(),
            ItemId::PIE_DISH.id(),
            ItemId::BUTTONS.id(),
            ItemId::OLD_TOOTH.id(),
            ItemId::COINS.id(),
            ItemId::NEEDLE.id(),
            ItemId::CLAY.id(),
            ItemId::IRON_THROWING_KNIFE.id(),
            ItemId::MEDIUM_BLACK_HELMET.id(),
            ItemId::CERAMIC_REMAINS.id(),
            ItemId::BELT_BUCKLE.id(),
            ItemId::OLD_BOOT.id(),
            ItemId::PURPLEDYE.id(),
        ];
        Ok(Rc::new_cyclic(|me| DigsiteDigAreas {
            me: me.clone(),
            training_area_items: Field::new(this_training_area_items),
            digsite_level1_items: Field::new(this_digsite_level1_items),
            digsite_level2_items: Field::new(this_digsite_level2_items),
            digsite_level3_items: Field::new(this_digsite_level3_items),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DigsiteDigAreas> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_level3_digsite(cx: &Cx, player: Player) -> Result<bool> {
        // Top North DONE. + WEST MIDDLE AREA DONE
        return Ok(nn(&player.get_location(cx)?)?.in_bounds(cx, 10, 495, 14, 499)?
            || nn(&player.get_location(cx)?)?.in_bounds(cx, 23, 518, 28, 524)?);
    }
    pub fn do_digsite_item_messages(cx: &Cx, player: Player, item: i32) -> Result<()> {
        if item == ItemId::NOTHING.id() {
            player.message(cx, Some("You find nothing"))?;
        } else if item == ItemId::NOTHING_INTEREST.id() {
            player.message(cx, Some("You find nothing of interest"))?;
        } else if item == ItemId::BONES.id() {
            player.message(cx, Some("You find some bones"))?;
        } else if item == ItemId::PURPLEDYE.id() {
            player.message(cx, Some("You find some purple dye"))?;
        } else if item == ItemId::POT.id() {
            player.message(cx, Some("You find an old pot"))?;
        } else if item == ItemId::CLAY.id() {
            player.message(cx, Some("You find some clay"))?;
        } else if (item == ItemId::BROKEN_GLASS.id()) || (item == ItemId::BROKEN_GLASS_DIGSITE_LVL_2.id()) {
            player.message(cx, Some("You find some broken glass"))?;
        } else if item == ItemId::RATS_TAIL.id() {
            player.message(cx, Some("You find a rat's tail"))?;
        } else if item == ItemId::BROKEN_STAFF.id() {
            player.message(cx, Some("You find a broken staff"))?;
        } else if (item == ItemId::DAMAGED_ARMOUR_1.id()) || (item == ItemId::DAMAGED_ARMOUR_2.id()) {
            player.message(cx, Some("You find some old armour"))?;
        } else if item == ItemId::JUG.id() {
            player.message(cx, Some("You find an old jug"))?;
        } else if item == ItemId::OLD_BOOT.id() {
            player.message(cx, Some("You find an old boot"))?;
        } else if item == ItemId::VASE.id() {
            player.message(cx, Some("You find an old vase"))?;
        } else if item == ItemId::COINS.id() {
            if DigsiteDigAreas::get_level3_digsite(cx, player)? {
                player.message(cx, Some("You find some coins"))?;
            } else {
                player.message(cx, Some("You find a coin"))?;
            }
        } else if item == ItemId::CRACKED_ROCK_SAMPLE.id() {
            player.message(cx, Some("You find a broken rock sample"))?;
        } else if item == ItemId::A_LUMP_OF_CHARCOAL.id() {
            player.message(cx, Some("You find some charcoal"))?;
        } else if item == ItemId::BROKEN_ARROW.id() {
            player.message(cx, Some("You find a broken arrow"))?;
        } else if item == ItemId::OPAL.id() {
            player.message(cx, Some("You find an opal"))?;
        } else if item == ItemId::OLD_TOOTH.id() {
            player.message(cx, Some("You find an old tooth"))?;
        } else if item == ItemId::COPPER_ORE.id() {
            player.message(cx, Some("You find some copper ore"))?;
        } else if item == ItemId::ROTTEN_APPLES.id() {
            player.message(cx, Some("You find a rotten apple"))?;
        } else if item == ItemId::BUTTONS.id() {
            player.message(cx, Some("You find some buttons"))?;
        } else if item == ItemId::RUSTY_SWORD.id() {
            player.message(cx, Some("You find a rusty sword"))?;
        } else if item == ItemId::TALISMAN_OF_ZAROS.id() {
            player.message(cx, Some("You find a strange talisman"))?;
        } else if item == ItemId::BRONZE_SPEAR.id() {
            player.message(cx, Some("You find a bronze spear"))?;
        } else if item == ItemId::PIE_DISH.id() {
            player.message(cx, Some("You find a pie dish"))?;
        } else if item == ItemId::NEEDLE.id() {
            player.message(cx, Some("You find a needle"))?;
        } else if item == ItemId::IRON_THROWING_KNIFE.id() {
            player.message(cx, Some("You find a throwing knife"))?;
        } else if item == ItemId::MEDIUM_BLACK_HELMET.id() {
            player.message(cx, Some("You find an black helmet"))?;
        } else if item == ItemId::CERAMIC_REMAINS.id() {
            player.message(cx, Some("You find some old pottery"))?;
        } else if item == ItemId::BELT_BUCKLE.id() {
            player.message(cx, Some("You find a belt buckle"))?;
        } else if item == ItemId::IRON_DAGGER.id() {
            player.message(cx, Some("You find a dagger"))?;
        }
        Ok(())
    }
    pub fn get_training_areas(&self, cx: &Cx, player: Player) -> Result<bool> {
        // EAST DONE + WEST DONE
        return Ok(nn(&player.get_location(cx)?)?.in_bounds(cx, 13, 526, 17, 529)?
            || nn(&player.get_location(cx)?)?.in_bounds(cx, 24, 526, 27, 529)?);
    }
    pub fn get_level2_digsite(&self, cx: &Cx, player: Player) -> Result<bool> {
        // WEST MIDDLE SMALL WINCH AREA DONE + EAST NORTH DONE + WEST NORTH DONE
        return Ok((nn(&player.get_location(cx)?)?.in_bounds(cx, 24, 514, 26, 516)?
            || nn(&player.get_location(cx)?)?.in_bounds(cx, 14, 506, 15, 509)?)
            || nn(&player.get_location(cx)?)?.in_bounds(cx, 20, 505, 27, 509)?);
    }
    pub fn get_level1_digsite(&self, cx: &Cx, player: Player) -> Result<bool> {
        // MIDDLE DONE + EAST MIDDLE DONE
        return Ok(nn(&player.get_location(cx)?)?.in_bounds(cx, 19, 516, 21, 526)?
            || nn(&player.get_location(cx)?)?.in_bounds(cx, 13, 516, 17, 524)?);
    }
    pub fn get_digsite(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(nn(&player.get_location(cx)?)?.in_bounds(cx, 5, 492, 42, 545)?); // ENTIRE DIGSITE AREA used for spade
    }
    pub async fn do_spade(&self, cx: &Cx, player: Player, item: Item, obj: Option<GameObject>) -> Result<()> {
        let workman_check: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WORKMAN.id(), 15)?;
        if workman_check.is_some() {
            let workman: Option<Npc> =
                addnpc(cx, player.get_world(cx)?, NpcId::WORKMAN.id(), player.get_x(cx)?, player.get_y(cx)?, 30000)?;
            if (((item.get_catalog_id(cx)? == ItemId::SPADE.id())
                && nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_command(cx)?.is_some())
                && fastrsc_java::string::equals_ignore_case(
                    &nn(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_command(cx)?)?.get(0)?,
                    "Dig",
                ))
                && obj.is_none()
            {
                if workman.is_some() {
                    npcsay(cx, Some(player), workman, &["Oi! what do you think you are doing ?"]).await?;
                    npc_walk_from_player(cx, player, workman)?;
                    npcsay(cx, Some(player), workman, &["Don't you realize there are fragile specimens around here ?"])
                        .await?;
                    nn(&workman)?.remove(cx)?;
                }
            } else if ((item.get_catalog_id(cx)? == ItemId::SPADE.id())
                && in_array(cx, nn(&obj)?.get_id(cx)?, Some(Arr::of(DigsiteDigAreas::SOIL)))?)
                && obj.is_some()
            {
                if workman.is_some() {
                    npcsay(cx, Some(player), workman, &["Oi! dont use that spade!"]).await?;
                    npc_walk_from_player(cx, player, workman)?;
                    npcsay(cx, Some(player), workman, &["What are you trying to do, destroy everything of value ?"])
                        .await?;
                    nn(&workman)?.remove(cx)?;
                }
            }
        }
        Ok(())
    }
    pub async fn rock_pick_on_site(&self, cx: &Cx, player: Player, item: Item, obj: GameObject) -> Result<()> {
        if (item.get_catalog_id(cx)? == ItemId::ROCK_PICK.id())
            && in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteDigAreas::SOIL)))?
        {
            if !self.get_level2_digsite(cx, player)? {
                let workman: Option<Npc> = addnpc(
                    cx,
                    player.get_world(cx)?,
                    NpcId::WORKMAN.id(),
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                    30000,
                )?;
                if workman.is_some() {
                    npcsay(cx, Some(player), workman, &["No no, rockpicks should only be used"]).await?;
                    npc_walk_from_player(cx, player, workman)?;
                    npcsay(cx, Some(player), workman, &["To dig in a level 2 site..."]).await?;
                    nn(&workman)?.remove(cx)?;
                }
                return Ok(());
            }
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? < 4)
                && self.get_level2_digsite(cx, player)?
            {
                let workman: Option<Npc> = addnpc(
                    cx,
                    player.get_world(cx)?,
                    NpcId::WORKMAN.id(),
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                    30000,
                )?;
                if workman.is_some() {
                    npcsay(cx, Some(player), workman, &["Sorry, you haven't passed level 2 earth sciences exam"])
                        .await?;
                    npc_walk_from_player(cx, player, workman)?;
                    npcsay(cx, Some(player), workman, &["I can't let you dig here"]).await?;
                    nn(&workman)?.remove(cx)?;
                }
                return Ok(());
            }
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? >= 4)
                && self.get_level2_digsite(cx, player)?
            {
                if nn(&config(cx)?)?.want_fatigue(cx)? {
                    if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                        && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                    {
                        player.message(cx, Some("You are too tired to do any more digging"))?;
                        return Ok(());
                    }
                }
                thinkbubble(cx, Some(Item::new(cx, ItemId::ROCK_PICK.id())?))?;
                player.inc_exp(cx, skill::mining(cx)?.id(cx)?, 70, true)?;
                mes(cx, &["You dig through the earth"])?;
                delay(cx, 3).await?;
                let randomize: i32 = data_conversions::random(cx, 0, (self.digsite_level2_items.get().len() - 1))?;
                let selected_item: i32 = self.digsite_level2_items.get().get(randomize)?;
                DigsiteDigAreas::do_digsite_item_messages(cx, player, selected_item)?;
                if selected_item != (-1) {
                    give(cx, Some(player), selected_item, 1)?;
                }
            }
        }
        Ok(())
    }
    pub async fn trowel_on_site(&self, cx: &Cx, player: Player, item: Item, obj: GameObject) -> Result<()> {
        if (item.get_catalog_id(cx)? == ItemId::TROWEL.id())
            && in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteDigAreas::SOIL)))?
        {
            if self.get_training_areas(cx, player)? {
                thinkbubble(cx, Some(Item::new(cx, ItemId::TROWEL.id())?))?;
                player.inc_exp(cx, skill::mining(cx)?.id(cx)?, 50, true)?;
                mes(cx, &["You dig with the trowel..."])?;
                delay(cx, 3).await?;
                let randomize: i32 = data_conversions::random(cx, 0, (self.training_area_items.get().len() - 1))?;
                let selected_item: i32 = self.training_area_items.get().get(randomize)?;
                DigsiteDigAreas::do_digsite_item_messages(cx, player, selected_item)?;
                // A deliberate deviation (design §2, U11): a "nothing" roll gives nothing.
                if (selected_item != (-1)) && (selected_item != (-2)) {
                    give(cx, Some(player), selected_item, 1)?;
                }
            }
            if self.get_level1_digsite(cx, player)? {
                if ((((((!player
                    .get_carried_items(cx)?
                    .get_equipment(cx)?
                    .has_equipped(cx, ItemId::LEATHER_GLOVES.id())?)
                    && (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::ICE_GLOVES.id())?))
                    && (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::KLANKS_GAUNTLETS.id())?))
                    && (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::STEEL_GAUNTLETS.id())?))
                    && (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::GAUNTLETS_OF_CHAOS.id())?))
                    && (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::GAUNTLETS_OF_COOKING.id())?))
                    && (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::GAUNTLETS_OF_GOLDSMITHING.id())?)
                {
                    let workman: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::WORKMAN.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        30000,
                    )?;
                    if workman.is_some() {
                        npcsay(cx, Some(player), workman, &["Hey, where are your gloves ?"]).await?;
                        npc_walk_from_player(cx, player, workman)?;
                        say(cx, Some(player), workman, &["Err...I haven't got any"]).await?;
                        npcsay(cx, Some(player), workman, &["Well get some and put them on first!"]).await?;
                        nn(&workman)?.remove(cx)?;
                    }
                    return Ok(());
                }
                if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BOOTS.id())? {
                    let workman: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::WORKMAN.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        30000,
                    )?;
                    if workman.is_some() {
                        npcsay(cx, Some(player), workman, &["Oi, no boots!"]).await?;
                        npc_walk_from_player(cx, player, workman)?;
                        npcsay(cx, Some(player), workman, &["No boots no digging!"]).await?;
                        nn(&workman)?.remove(cx)?;
                    }
                    return Ok(());
                }
                if nn(&config(cx)?)?.want_fatigue(cx)? {
                    if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                        && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                    {
                        player.message(cx, Some("You are too tired to do any more digging"))?;
                        return Ok(());
                    }
                }
                thinkbubble(cx, Some(Item::new(cx, ItemId::TROWEL.id())?))?;
                player.inc_exp(cx, skill::mining(cx)?.id(cx)?, 60, true)?;
                mes(cx, &["You dig through the earth"])?;
                delay(cx, 3).await?;
                let randomize: i32 = data_conversions::random(cx, 0, (self.digsite_level1_items.get().len() - 1))?;
                let selected_item: i32 = self.digsite_level1_items.get().get(randomize)?;
                DigsiteDigAreas::do_digsite_item_messages(cx, player, selected_item)?;
                if selected_item != (-1) {
                    give(cx, Some(player), selected_item, 1)?;
                }
            }
            if self.get_level2_digsite(cx, player)? {
                let workman: Option<Npc> = addnpc(
                    cx,
                    player.get_world(cx)?,
                    NpcId::WORKMAN.id(),
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                    30000,
                )?;
                if workman.is_some() {
                    npcsay(cx, Some(player), workman, &["Sorry, you must use a rockpick"]).await?;
                    npc_walk_from_player(cx, player, workman)?;
                    npcsay(cx, Some(player), workman, &["To dig in a level 2 site..."]).await?;
                    nn(&workman)?.remove(cx)?;
                } else {
                    player.message(cx, Some("No rockpicks should only be used in a level 2 site..."))?;
                }
            }
            if DigsiteDigAreas::get_level3_digsite(cx, player)? {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SPECIMEN_JAR.id(), Some(false))? {
                    // HAS SPECIMEN JAR
                    let workman: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::WORKMAN.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        30000,
                    )?;
                    if workman.is_some() {
                        npcsay(cx, Some(player), workman, &["Ahem! I don't see your sample jar"]).await?;
                        npc_walk_from_player(cx, player, workman)?;
                        npcsay(cx, Some(player), workman, &["You must carry one to be able to dig here..."]).await?;
                        say(cx, Some(player), workman, &["Oh, okay"]).await?;
                        nn(&workman)?.remove(cx)?;
                    } else {
                        player.message(cx, Some("You need a sample jar to dig here"))?;
                    }
                    return Ok(());
                }
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SPECIMEN_BRUSH.id(), Some(false))? {
                    // HAS SPECIMEN BRUSH
                    let workman: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::WORKMAN.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        30000,
                    )?;
                    if workman.is_some() {
                        npcsay(cx, Some(player), workman, &["Wait just a minute!"]).await?;
                        npc_walk_from_player(cx, player, workman)?;
                        npcsay(
                            cx,
                            Some(player),
                            workman,
                            &[
                                "I can't let you dig here",
                                "Unless you have a specimen brush with you",
                                "Rules is rules!",
                            ],
                        )
                        .await?;
                        nn(&workman)?.remove(cx)?;
                    } else {
                        player.message(cx, Some("you can't dig here unless you have a specimen brush with you"))?;
                    }
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? < 5 {
                    let workman: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::WORKMAN.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        30000,
                    )?;
                    if workman.is_some() {
                        npcsay(cx, Some(player), workman, &["Sorry, you haven't passed level 3 earth sciences exam"])
                            .await?;
                        npc_walk_from_player(cx, player, workman)?;
                        npcsay(cx, Some(player), workman, &["I can't let you dig here"]).await?;
                        nn(&workman)?.remove(cx)?;
                    }
                    return Ok(());
                }
                thinkbubble(cx, Some(Item::new(cx, ItemId::TROWEL.id())?))?;
                player.inc_exp(cx, skill::mining(cx)?.id(cx)?, 80, true)?;
                mes(cx, &["You dig through the earth"])?;
                delay(cx, 3).await?;
                let randomize: i32 = data_conversions::random(cx, 0, (self.digsite_level3_items.get().len() - 1))?;
                let selected_item: i32 = self.digsite_level3_items.get().get(randomize)?;
                DigsiteDigAreas::do_digsite_item_messages(cx, player, selected_item)?;
                if selected_item != (-1) {
                    if selected_item == ItemId::COINS.id() {
                        give(
                            cx,
                            Some(player),
                            ItemId::COINS.id(),
                            if data_conversions::random(cx, 0, 1)? == 1 { 5 } else { 10 },
                        )?;
                    } else {
                        give(cx, Some(player), selected_item, 1)?;
                    }
                }
            }
        }
        Ok(())
    }
}
impl OpInvTrigger for DigsiteDigAreas {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::SPADE.id()) && self.get_digsite(cx, player)?);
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
            if (item.get_catalog_id(cx)? == ItemId::SPADE.id()) && self.get_digsite(cx, player)? {
                self.do_spade(cx, player, item, None).await?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for DigsiteDigAreas {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteDigAreas::SOIL)))?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteDigAreas::SOIL)))? {
                player.player_server_message(cx, MessageType::QUEST, Some("You examine the patch of soil"))?;
                player.message(cx, Some("You see nothing on the surface"))?;
                say(cx, Some(player), None, &["I think I need something to dig with"]).await?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for DigsiteDigAreas {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteDigAreas::SOIL)))?
            || ((obj.get_id(cx)? == DigsiteDigAreas::ROCK) && (item.get_catalog_id(cx)? == ItemId::ROCK_PICK.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteDigAreas::SOIL)))? {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::TROWEL => {
                        self.trowel_on_site(cx, player, item, obj).await?;
                    }
                    ItemId::SPADE => {
                        self.do_spade(cx, player, item, Some(obj)).await?;
                    }
                    ItemId::ROCK_PICK => {
                        self.rock_pick_on_site(cx, player, item, obj).await?;
                    }
                    ItemId::PANNING_TRAY => {
                        say(cx, Some(player), None, &["No I'd better not - it may damage the tray..."]).await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            }
            if (obj.get_id(cx)? == DigsiteDigAreas::ROCK) && (item.get_catalog_id(cx)? == ItemId::ROCK_PICK.id()) {
                player.message(cx, Some("You chip at the rock with the rockpick"))?;
                player.message(cx, Some("You take the pieces of cracked rock"))?;
                give(cx, Some(player), ItemId::CRACKED_ROCK_SAMPLE.id(), 1)?;
            }
            Ok(())
        })
    }
}
