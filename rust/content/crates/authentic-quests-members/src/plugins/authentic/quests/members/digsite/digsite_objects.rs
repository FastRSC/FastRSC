// Translated from fastrsc/content/plugins/authentic/quests/members/digsite/DigsiteObjects.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::members::digsite::digsite_dig_areas::DigsiteDigAreas;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::changeloc_game_object_game_object;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npc_walk_from_player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DigsiteObjects {
    me: Weak<DigsiteObjects>,
}
impl DigsiteObjects {
    pub const SIGNPOST: &'static [i32] = &[1060, 1061, 1062, 1063];
    /* Objects */
    pub const HOUSE_EAST_CHEST_OPEN: i32 = 1105;
    pub const HOUSE_EAST_CHEST_CLOSED: i32 = 1104;
    pub const HOUSE_EAST_CUPBOARD_OPEN: i32 = 1078;
    pub const HOUSE_EAST_CUPBOARD_CLOSED: i32 = 1074;
    pub const HOUSE_WEST_CHESTS_OPEN: i32 = 17;
    pub const HOUSE_WEST_CHESTS_CLOSED: i32 = 18;
    pub const TENT_CHEST_OPEN: i32 = 1084;
    pub const TENT_CHEST_LOCKED: i32 = 1085;
    pub const HOUSE_BOOKCASE: i32 = 1090;
    pub const SACKS: &'static [i32] = &[1075, 1076];
    pub const BUSH: &'static [i32] = &[1072, 1073];
    pub const BURIED_SKELETON: &'static [i32] = &[1057, 1049];
    pub const SPECIMEN_TRAY: i32 = 1052;
    pub const CLIMB_UP_ROPE_SMALL_CAVE: i32 = 1097;
    pub const CLIMB_UP_ROPE_BIG_CAVE: i32 = 1098;
    pub const BRICK: i32 = 1096;
    pub const X_BARREL: i32 = 1082;
    pub const X_BARREL_OPEN: i32 = 1083;
    pub fn new(cx: &Cx) -> Result<Rc<DigsiteObjects>> {
        Ok(Rc::new_cyclic(|me| DigsiteObjects { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DigsiteObjects> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for DigsiteObjects {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((data_conversions::in_array(
            cx,
            Some(arr![
                DigsiteObjects::HOUSE_EAST_CHEST_OPEN,
                DigsiteObjects::HOUSE_EAST_CHEST_CLOSED,
                DigsiteObjects::HOUSE_EAST_CUPBOARD_OPEN,
                DigsiteObjects::HOUSE_EAST_CUPBOARD_CLOSED,
                DigsiteObjects::HOUSE_WEST_CHESTS_OPEN,
                DigsiteObjects::HOUSE_WEST_CHESTS_CLOSED,
                DigsiteObjects::TENT_CHEST_OPEN,
                DigsiteObjects::TENT_CHEST_LOCKED,
                DigsiteObjects::HOUSE_BOOKCASE,
                DigsiteObjects::SPECIMEN_TRAY,
                DigsiteObjects::CLIMB_UP_ROPE_SMALL_CAVE,
                DigsiteObjects::CLIMB_UP_ROPE_BIG_CAVE,
                DigsiteObjects::BRICK,
                DigsiteObjects::X_BARREL_OPEN,
            ]),
            obj.get_id(cx)?,
        )? || in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::SIGNPOST)))?)
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::SACKS)))?)
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::BURIED_SKELETON)))?)
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::BUSH)))?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == DigsiteObjects::X_BARREL_OPEN {
                player.message(cx, Some("You search the barrel"))?;
                player.message(cx, Some("The barrel has a foul-smelling liquid inside..."))?;
                say(
                    cx,
                    Some(player),
                    None,
                    &["I can't pick this up with my bare hands!", "I'll need something to put it in"],
                )
                .await?;
            } else if obj.get_id(cx)? == DigsiteObjects::BRICK {
                say(
                    cx,
                    Some(player),
                    None,
                    &[
                        "Hmmm, There's a room past these bricks",
                        "If I could move them out of the way",
                        "Then I could find out what's inside...",
                    ],
                )
                .await?;
            } else if (obj.get_id(cx)? == DigsiteObjects::CLIMB_UP_ROPE_SMALL_CAVE)
                || (obj.get_id(cx)? == DigsiteObjects::CLIMB_UP_ROPE_BIG_CAVE)
            {
                player.message(cx, Some("You climb the ladder"))?;
                if obj.get_id(cx)? == DigsiteObjects::CLIMB_UP_ROPE_BIG_CAVE {
                    player.teleport(cx, 25, 515)?;
                } else if obj.get_id(cx)? == DigsiteObjects::CLIMB_UP_ROPE_SMALL_CAVE {
                    player.teleport(cx, 14, 506)?;
                }
            } else if obj.get_id(cx)? == DigsiteObjects::TENT_CHEST_LOCKED {
                player.message(cx, Some("The chest is locked"))?;
            } else if obj.get_id(cx)? == DigsiteObjects::TENT_CHEST_OPEN {
                if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    mes(cx, &["You search the chest"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("You find some unusual powder inside..."))?;
                    give(cx, Some(player), ItemId::UNIDENTIFIED_POWDER.id(), 1)?;
                    player.get_world(cx)?.register_game_object(
                        cx,
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            DigsiteObjects::TENT_CHEST_LOCKED,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                } else {
                    //kosher special case - chest does not close on that command, player must search the chest
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::BUSH)))? {
                player.message(cx, Some("You search the bush"))?;
                if obj.get_id(cx)? == Arr::of(DigsiteObjects::BUSH).get(1)? {
                    say(cx, Some(player), None, &["Hey, something has been dropped here..."]).await?;
                    player.message(cx, Some("You find a rock sample!"))?;
                    give(cx, Some(player), ItemId::ROCK_SAMPLE_PURPLE.id(), 1)?;
                } else {
                    player.player_server_message(cx, MessageType::QUEST, Some("You find nothing of interest"))?;
                }
            } else if obj.get_id(cx)? == DigsiteObjects::SPECIMEN_TRAY {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SPECIMEN_JAR.id(), Some(false))? {
                    let mut workman_check: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WORKMAN.id(), 15)?;
                    if workman_check.is_none() {
                        workman_check = addnpc(
                            cx,
                            player.get_world(cx)?,
                            NpcId::WORKMAN.id(),
                            player.get_x(cx)?,
                            player.get_y(cx)?,
                            30000,
                        )?;
                    }
                    npcsay(cx, Some(player), workman_check, &["Oi! what are you doing ?"]).await?;
                    npc_walk_from_player(cx, player, workman_check)?;
                    let option: i32 =
                        multi_player_strs(cx, player, &["I am on an errand", "I am searching this tray"]).await?;
                    if option == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            workman_check,
                            &["Oh yeah? and whose errand is that then...", "Where is your specimen jar then?"],
                        )
                        .await?;
                        say(cx, Some(player), workman_check, &["Oh I dont have one"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            workman_check,
                            &[
                                "And you reckon you have been sent on an errand...",
                                "Without a specimen jar - no sorry I can't let you do that!",
                            ],
                        )
                        .await?;
                    } else if option == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            workman_check,
                            &["Oh you are, are you ?", "Well, where's your specimen jar?"],
                        )
                        .await?;
                        say(cx, Some(player), workman_check, &["Ah, I don't have one..."]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            workman_check,
                            &[
                                "In that case how can you handle the specimens without it?",
                                "As you should know, specimens are to be kept in sealed specimen jars",
                                "To keep them safe and preserved...",
                                "Next time bring it along!",
                            ],
                        )
                        .await?;
                    }
                    return Ok(());
                }
                let tray_items: Arr<i32> = arr![
                    ItemId::NOTHING.id(),
                    ItemId::BONES.id(),
                    ItemId::CRACKED_ROCK_SAMPLE.id(),
                    ItemId::IRON_DAGGER.id(),
                    ItemId::BROKEN_ARROW.id(),
                    ItemId::BROKEN_GLASS.id(),
                    ItemId::CERAMIC_REMAINS.id(),
                    ItemId::COINS.id(),
                    ItemId::A_LUMP_OF_CHARCOAL.id(),
                ];
                player.inc_exp(cx, skill::mining(cx)?.id(cx)?, 4, true)?;
                mes(cx, &["You sift through the earth in the tray"])?;
                delay(cx, 3).await?;
                let randomize: i32 = data_conversions::random(cx, 0, (tray_items.len() - 1))?;
                let chosen_item: i32 = tray_items.get(randomize)?;
                DigsiteDigAreas::do_digsite_item_messages(cx, player, chosen_item)?;
                if chosen_item != ItemId::NOTHING.id() {
                    give(cx, Some(player), chosen_item, 1)?;
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::SIGNPOST)))? {
                if obj.get_id(cx)? == Arr::of(DigsiteObjects::SIGNPOST).get(0)? {
                    player.message(cx, Some("This site is for training purposes only"))?;
                } else if obj.get_id(cx)? == Arr::of(DigsiteObjects::SIGNPOST).get(1)? {
                    player.message(cx, Some("Level 1 digs only"))?;
                } else if obj.get_id(cx)? == Arr::of(DigsiteObjects::SIGNPOST).get(2)? {
                    player.message(cx, Some("Level 2 digs only"))?;
                } else if obj.get_id(cx)? == Arr::of(DigsiteObjects::SIGNPOST).get(3)? {
                    player.message(cx, Some("Level 3 digs only"))?;
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::SACKS)))? {
                if (obj.get_id(cx)? == Arr::of(DigsiteObjects::SACKS).get(0)?)
                    && (formulae::get_height(cx, obj.get_location(cx)?)? == 3)
                {
                    say(cx, Some(player), None, &["There is nothing under the sack!"]).await?;
                    return Ok(());
                }
                player.player_server_message(cx, MessageType::QUEST, Some("You search the sacks"))?;
                if (obj.get_id(cx)? == Arr::of(DigsiteObjects::SACKS).get(0)?)
                    || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SPECIMEN_JAR.id(), Some(false))?
                {
                    player.player_server_message(cx, MessageType::QUEST, Some("You find nothing of interest"))?;
                } else if (obj.get_id(cx)? == Arr::of(DigsiteObjects::SACKS).get(1)?)
                    && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SPECIMEN_JAR.id(), Some(false))?)
                {
                    say(cx, Some(player), None, &["Hey there's something under here"]).await?;
                    player.message(cx, Some("You find a specimen jar!"))?;
                    give(cx, Some(player), ItemId::SPECIMEN_JAR.id(), 1)?;
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::BURIED_SKELETON)))? {
                player.message(cx, Some("You search the skeleton"))?;
                player.message(cx, Some("You find nothing of interest"))?;
            } else if obj.get_id(cx)? == DigsiteObjects::HOUSE_EAST_CHEST_CLOSED {
                player.message(cx, Some("You open the chest"))?;
                changeloc_game_object_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        DigsiteObjects::HOUSE_EAST_CHEST_OPEN,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
            } else if obj.get_id(cx)? == DigsiteObjects::HOUSE_EAST_CHEST_OPEN {
                if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    player.message(cx, Some("You search the chest"))?;
                    player.message(cx, Some("You find a rock sample"))?;
                    give(cx, Some(player), ItemId::CRACKED_ROCK_SAMPLE.id(), 1)?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            DigsiteObjects::HOUSE_EAST_CHEST_CLOSED,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                }
            } else if obj.get_id(cx)? == DigsiteObjects::HOUSE_BOOKCASE {
                player.message(cx, Some("You search through the bookcase"))?;
                player.message(cx, Some("You find a book on chemicals"))?;
                give(cx, Some(player), ItemId::BOOK_OF_EXPERIMENTAL_CHEMISTRY.id(), 1)?;
            } else if obj.get_id(cx)? == DigsiteObjects::HOUSE_EAST_CUPBOARD_CLOSED {
                open_cupboard(cx, obj, player, DigsiteObjects::HOUSE_EAST_CUPBOARD_OPEN)?;
            } else if obj.get_id(cx)? == DigsiteObjects::HOUSE_EAST_CUPBOARD_OPEN {
                if fastrsc_java::string::equals_ignore_case(&command, "search") {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ROCK_PICK.id(), Some(false))? {
                        player.message(cx, Some("You find a rock pick"))?;
                        give(cx, Some(player), ItemId::ROCK_PICK.id(), 1)?;
                    } else {
                        player.message(cx, Some("You find nothing of interest"))?;
                    }
                    close_cupboard(cx, obj, player, DigsiteObjects::HOUSE_EAST_CUPBOARD_CLOSED)?;
                }
            } else if (obj.get_id(cx)? == DigsiteObjects::HOUSE_WEST_CHESTS_OPEN)
                || (obj.get_id(cx)? == DigsiteObjects::HOUSE_WEST_CHESTS_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "Open") {
                    player.message(cx, Some("You open the chest"))?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            DigsiteObjects::HOUSE_WEST_CHESTS_OPEN,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "Close") {
                    player.message(cx, Some("You close the chest"))?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            DigsiteObjects::HOUSE_WEST_CHESTS_CLOSED,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    player.message(cx, Some("You search the chest, but find nothing"))?;
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for DigsiteObjects {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((((((((obj.get_id(cx)? == DigsiteObjects::TENT_CHEST_LOCKED)
            && (item.get_catalog_id(cx)? == ItemId::DIGSITE_CHEST_KEY.id()))
            || (obj.get_id(cx)? == DigsiteObjects::X_BARREL))
            || (obj.get_id(cx)? == DigsiteObjects::X_BARREL_OPEN))
            || (obj.get_id(cx)? == DigsiteObjects::BRICK))
            || (obj.get_id(cx)? == DigsiteObjects::SPECIMEN_TRAY))
            || (in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::BURIED_SKELETON)))?
                && (item.get_catalog_id(cx)? == ItemId::TROWEL.id())))
            || ((obj.get_id(cx)? == DigsiteObjects::BRICK) && (item.get_catalog_id(cx)? == ItemId::ROCK_PICK.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == DigsiteObjects::TENT_CHEST_LOCKED)
                && (item.get_catalog_id(cx)? == ItemId::DIGSITE_CHEST_KEY.id())
            {
                changeloc_game_object_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        DigsiteObjects::TENT_CHEST_OPEN,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
                player.message(cx, Some("you use the key in the chest"))?;
                player.message(cx, Some("you open the chest"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DIGSITE_CHEST_KEY.id())?))?;
                say(cx, Some(player), None, &["Oops I dropped the key", "Never mind it's open now..."]).await?;
            } else if obj.get_id(cx)? == DigsiteObjects::X_BARREL {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::BRONZE_PICKAXE => {
                        say(cx, Some(player), None, &["I better not - it might break it to pieces!"]).await?;
                    }
                    ItemId::ROCK_PICK => {
                        say(cx, Some(player), None, &["The rockpick is too fat to fit in the gap..."]).await?;
                    }
                    ItemId::SPADE => {
                        say(cx, Some(player), None, &["The spade is far too big to fit"]).await?;
                    }
                    ItemId::IRON_DAGGER => {
                        say(cx, Some(player), None, &["The dagger's blade might break, I need something stronger"])
                            .await?;
                    }
                    ItemId::BROKEN_ARROW => {
                        say(cx, Some(player), None, &["It nearly fits, just a little too thin"]).await?;
                    }
                    ItemId::TROWEL => {
                        changeloc_game_object_game_object(
                            cx,
                            Some(obj),
                            Some(GameObject::new(
                                cx,
                                obj.get_world(cx)?,
                                obj.get_location(cx)?,
                                DigsiteObjects::X_BARREL_OPEN,
                                obj.get_direction(cx)?,
                                obj.get_type(cx)?,
                            )?),
                        )?;
                        say(cx, Some(player), None, &["Great, it's opened it!"]).await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else if obj.get_id(cx)? == DigsiteObjects::X_BARREL_OPEN {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::PANNING_TRAY => {
                        say(
                            cx,
                            Some(player),
                            None,
                            &["Not the best idea i've had...", "It's likely to spill everywhere in that!"],
                        )
                        .await?;
                    }
                    ItemId::SPECIMEN_JAR => {
                        say(cx, Some(player), None, &["Perhaps not, it might contaminate the samples"]).await?;
                    }
                    ItemId::JUG => {
                        say(cx, Some(player), None, &["I had better not, someone might want to drink from this!"])
                            .await?;
                    }
                    ItemId::VASE => {
                        say(cx, Some(player), None, &["I'm not sure it's good for growing flowers!"]).await?;
                    }
                    ItemId::EMPTY_VIAL => {
                        player.message(cx, Some("You fill the vial with the liquid"))?;
                        player.message(cx, Some("You close the barrel"))?;
                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::EMPTY_VIAL.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_LIQUID.id())?))?;
                        changeloc_game_object_game_object(
                            cx,
                            Some(obj),
                            Some(GameObject::new(
                                cx,
                                obj.get_world(cx)?,
                                obj.get_location(cx)?,
                                DigsiteObjects::X_BARREL,
                                obj.get_direction(cx)?,
                                obj.get_type(cx)?,
                            )?),
                        )?;
                        say(
                            cx,
                            Some(player),
                            None,
                            &[
                                "I'm not sure what this stuff is",
                                "I had better be very careful with it",
                                "I had better not spill any I think...",
                            ],
                        )
                        .await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else if obj.get_id(cx)? == DigsiteObjects::BRICK {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::EXPLOSIVE_COMPOUND => {
                        player.message(cx, Some("You pour the compound over the bricks"))?;
                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::EXPLOSIVE_COMPOUND.id())?))?;
                        say(cx, Some(player), None, &["I need some way to ignite this compound..."]).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("brick_ignite"))? {
                            player.get_cache(cx)?.store(cx, Some("brick_ignite"), true)?;
                        }
                    }
                    ItemId::TINDERBOX => {
                        if player.get_cache(cx)?.has_key(cx, Some("brick_ignite"))? {
                            player.message(cx, Some("You strike the tinderbox"))?;
                            player.message(cx, Some("Fizz..."))?;
                            delay_none(cx).await?;
                            say(cx, Some(player), None, &["Whoa! this is going to blow!\"", "I'd better run!"]).await?;
                            delay(cx, 3).await?;
                            player.teleport(cx, 22, 3379)?;
                            player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE, 6)?;
                            player.get_cache(cx)?.remove(cx, Some("brick_ignite"))?;
                            mes(cx, &["\"Bang!!!\""])?;
                            delay(cx, 3).await?;
                            say(
                                cx,
                                Some(player),
                                None,
                                &[
                                    "Wow that was a big explosion!",
                                    "...What's that noise I can hear ?",
                                    "...Sounds like bones moving or something",
                                ],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), None, &["Now what am I trying to achieve here ?"]).await?;
                        }
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else if obj.get_id(cx)? == DigsiteObjects::SPECIMEN_TRAY {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::TROWEL | ItemId::SPADE => {
                        let mut workman_check: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WORKMAN.id(), 15)?;
                        if workman_check.is_none() {
                            workman_check = addnpc(
                                cx,
                                player.get_world(cx)?,
                                NpcId::WORKMAN.id(),
                                player.get_x(cx)?,
                                player.get_y(cx)?,
                                30000,
                            )?;
                        }
                        if item.get_catalog_id(cx)? == ItemId::TROWEL.id() {
                            npcsay(
                                cx,
                                Some(player),
                                workman_check,
                                &["Excuse me...", "No digging in the specimen trays please"],
                            )
                            .await?;
                        } else if item.get_catalog_id(cx)? == ItemId::SPADE.id() {
                            npcsay(
                                cx,
                                Some(player),
                                workman_check,
                                &[
                                    "Oi! what do you think you are doing ?",
                                    "Don't you realize there are fragile specimens around here ?",
                                ],
                            )
                            .await?;
                        }
                    }
                    ItemId::SPECIMEN_JAR => {
                        // behavior unconfirmed on replay - believed to have similar as rs2+
                        say(cx, Some(player), None, &["I'm not sure if this will be useful or not"]).await?;
                        mes(cx, &["You scoop some earth with the jar"])?;
                        delay(cx, 3).await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteObjects::BURIED_SKELETON)))?
                && (item.get_catalog_id(cx)? == ItemId::TROWEL.id())
            {
                let mut workman_check: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WORKMAN.id(), 15)?;
                if workman_check.is_none() {
                    workman_check = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::WORKMAN.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        30000,
                    )?;
                }
                npcsay(
                    cx,
                    Some(player),
                    workman_check,
                    &["Hey! that's fragile!", "Stop poking it around with that trowel!"],
                )
                .await?;
                say(cx, Some(player), workman_check, &["Oh okay, sorry"]).await?;
            } else if (obj.get_id(cx)? == DigsiteObjects::BRICK) && (item.get_catalog_id(cx)? == ItemId::ROCK_PICK.id())
            {
                say(
                    cx,
                    Some(player),
                    None,
                    &[
                        "That would be like cutting the lawn with nail scissors!",
                        "It would take a year to chip away these rocks...",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
}
