// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_obstacles_map1::UndergroundPassObstaclesMap1;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addloc;
use fastrsc_content_api::api::plugins::functions::at_quest_stages;
use fastrsc_content_api::api::plugins::functions::changeloc_game_object_game_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassObstaclesMap2 {
    me: Weak<UndergroundPassObstaclesMap2>,
}
impl UndergroundPassObstaclesMap2 {
    /// OBJECT IDs
    pub const PILE_OF_MUD_MAP_LEVEL_2: &'static [i32] = &[841, 843, 844, 845, 846, 847];
    pub const CRATE_: i32 = 868;
    pub const RAILINGS: &'static [i32] = &[167, 170, 169, 168];
    pub const DUG_UP_SOIL: &'static [i32] = &[839, 840];
    pub const LEDGE: i32 = 837;
    pub const WALL_GRILL_EAST: i32 = 836;
    pub const WALL_GRILL_WEST: i32 = 838;
    pub const ROCKS: &'static [i32] = &[849, 850, 851, 852, 860, 853, 854, 855, 859, 857, 858];
    pub const HIJACK_ROCK: i32 = 856;
    pub const PASSAGE: i32 = 873;
    pub const CAGE_REMAINS: i32 = 871;
    pub const GATE_OF_IBAN: i32 = 722;
    pub const FLAMES_OF_ZAMORAK: i32 = 830;
    pub const GATE_OF_ZAMORAK: i32 = 875;
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassObstaclesMap2>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassObstaclesMap2 { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassObstaclesMap2> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpBoundTrigger for UndergroundPassObstaclesMap2 {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap2::RAILINGS)))?);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap2::RAILINGS)))? {
                if click == 0 {
                    if obj.get_id(cx)? == 168 {
                        mes(cx, &["the cage door has been sealed shut"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("the poor unicorn can't escape"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("you attempt to pick the lock"))?;
                    if (obj.get_id(cx)? == 169)
                        && (get_current_level(cx, Some(player), skill::thieving(cx)?.id(cx)?)? < 50)
                    {
                        player.message(cx, Some("you need a level of 50 thieving to pick this lock"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You manage to pick the lock"))?;
                    player.message(cx, Some("you walk through"))?;
                    if obj.get_direction(cx)? == 0 {
                        if obj.get_y(cx)? == player.get_y(cx)? {
                            player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)? - 1)?;
                        } else {
                            player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)?)?;
                        }
                    }
                    if obj.get_direction(cx)? == 1 {
                        if obj.get_x(cx)? == player.get_x(cx)? {
                            player.teleport(cx, obj.get_x(cx)? - 1, obj.get_y(cx)?)?;
                        } else {
                            player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)?)?;
                        }
                    }
                    player.inc_exp(cx, skill::thieving(cx)?.id(cx)?, 15, true)?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("the cage slams shut behind you"))?;
                } else if click == 1 {
                    if obj.get_id(cx)? == 168 {
                        mes(cx, &["you search the cage"])?;
                        delay(cx, 3).await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RAILING.id(), Some(false))? {
                            player.message(cx, Some("you find a loose railing lying on the floor"))?;
                            give(cx, Some(player), ItemId::RAILING.id(), 1)?;
                        } else {
                            player.message(cx, Some("but you find nothing"))?;
                        }
                        return Ok(());
                    }
                    player.message(cx, Some("the cage has been locked"))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for UndergroundPassObstaclesMap2 {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((((((((((in_array(
            cx,
            obj.get_id(cx)?,
            Some(Arr::of(UndergroundPassObstaclesMap2::PILE_OF_MUD_MAP_LEVEL_2)),
        )? || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::CRATE_))
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap2::DUG_UP_SOIL)))?)
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::LEDGE))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::WALL_GRILL_EAST))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::WALL_GRILL_WEST))
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap2::ROCKS)))?)
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::HIJACK_ROCK))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::PASSAGE))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::CAGE_REMAINS))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::GATE_OF_IBAN))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::FLAMES_OF_ZAMORAK))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap2::GATE_OF_ZAMORAK));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap2::PILE_OF_MUD_MAP_LEVEL_2)))? {
                if obj.get_id(cx)? == Arr::of(UndergroundPassObstaclesMap2::PILE_OF_MUD_MAP_LEVEL_2).get(0)? {
                    mes(cx, &["you climb the pile of mud..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["it leads to a small tunnel..."])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 727, 3448)?;
                    player.message(cx, Some("..ending at the well entrance"))?;
                } else if obj.get_id(cx)? == Arr::of(UndergroundPassObstaclesMap2::PILE_OF_MUD_MAP_LEVEL_2).get(1)? {
                    mes(cx, &["you climb the pile of mud"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 753, 3481)?;
                } else if obj.get_id(cx)? == Arr::of(UndergroundPassObstaclesMap2::PILE_OF_MUD_MAP_LEVEL_2).get(2)? {
                    mes(cx, &["you climb the pile of mud"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 753, 3475)?;
                } else if obj.get_id(cx)? == Arr::of(UndergroundPassObstaclesMap2::PILE_OF_MUD_MAP_LEVEL_2).get(3)? {
                    mes(cx, &["you climb the pile of mud"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 743, 3483)?;
                } else if obj.get_id(cx)? == Arr::of(UndergroundPassObstaclesMap2::PILE_OF_MUD_MAP_LEVEL_2).get(4)? {
                    mes(cx, &["you climb the pile of mud"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 740, 3476)?;
                } else if obj.get_id(cx)? == Arr::of(UndergroundPassObstaclesMap2::PILE_OF_MUD_MAP_LEVEL_2).get(5)? {
                    mes(cx, &["you climb the pile of mud"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 735, 3478)?;
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::CRATE_ {
                mes(cx, &["you search the crate"])?;
                delay(cx, 3).await?;
                if !player.get_cache(cx)?.has_key(cx, Some("crate_food"))? {
                    player.message(cx, Some("inside you find some food"))?;
                    give(cx, Some(player), ItemId::SALMON.id(), 2)?;
                    give(cx, Some(player), ItemId::MEAT_PIE.id(), 2)?;
                    player.get_cache(cx)?.store(cx, Some("crate_food"), true)?;
                } else {
                    player.message(cx, Some("but you find nothing"))?;
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap2::DUG_UP_SOIL)))? {
                mes(cx, &["under the soil is a tunnel"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("would you like to enter?"))?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["no, im scared of small spaces", "yep, let's do it"]).await?;
                if menu == 1 {
                    mes(cx, &["you climb into the small tunnel"])?;
                    delay(cx, 3).await?;
                    if obj.get_id(cx)? == Arr::of(UndergroundPassObstaclesMap2::DUG_UP_SOIL).get(1)? {
                        player.teleport(cx, 745, 3457)?;
                    } else {
                        player.teleport(cx, 747, 3470)?;
                    }
                    player.message(cx, Some("and crawl into a small dark passage"))?;
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::LEDGE {
                if fastrsc_java::string::equals_ignore_case(&command, "climb up") {
                    player.message(cx, Some("you climb the ledge"))?;
                    if nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 10)? <= 1 {
                        player.message(cx, Some("but you slip"))?;
                        player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 42) + 1)?;
                        say(cx, Some(player), None, &["aargh"]).await?;
                    } else {
                        player.teleport(cx, 764, 3463)?;
                    }
                } else {
                    player.message(cx, Some("you take a few paces back..."))?;
                    player.message(cx, Some("and run torwards the ledge..."))?;
                    player.teleport(cx, 764, 3461)?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("you land way short of the other platform"))?;
                    player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                    player.teleport(cx, 764, 3467)?;
                    say(cx, Some(player), None, &["ooof"]).await?;
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::WALL_GRILL_EAST {
                if !player.get_cache(cx)?.has_key(cx, Some("rope_wall_grill"))? {
                    mes(cx, &["the wall grill is too high"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("you can't quite reach"))?;
                } else {
                    mes(cx, &["you use the rope tied to the grill to pull yourself up"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("you then climb across the grill to the otherside"))?;
                    player.teleport(cx, 762, 3472)?;
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::WALL_GRILL_WEST {
                mes(cx, &["you climb across the grill to the otherside"])?;
                delay(cx, 3).await?;
                player.teleport(cx, 766, 3463)?;
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap2::ROCKS)))? {
                match obj.get_id(cx)? {
                    859 | 858 => {
                        UndergroundPassObstaclesMap1::do_rock(
                            cx,
                            Some(obj),
                            player,
                            (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5,
                            false,
                            5,
                        )
                        .await?; // fall side 5.
                    }
                    854 | 853 | 855 | 857 => {
                        UndergroundPassObstaclesMap1::do_rock(
                            cx,
                            Some(obj),
                            player,
                            (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5,
                            false,
                            4,
                        )
                        .await?; // fall side 4.
                    }
                    852 => {
                        UndergroundPassObstaclesMap1::do_rock(
                            cx,
                            Some(obj),
                            player,
                            (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5,
                            false,
                            3,
                        )
                        .await?; // fall side 3.
                    }
                    851 => {
                        UndergroundPassObstaclesMap1::do_rock(
                            cx,
                            Some(obj),
                            player,
                            (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5,
                            false,
                            2,
                        )
                        .await?; // fall side 2.
                    }
                    _ => {
                        UndergroundPassObstaclesMap1::do_rock(
                            cx,
                            Some(obj),
                            player,
                            (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5,
                            false,
                            1,
                        )
                        .await?; // fall side 1
                    }
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::HIJACK_ROCK {
                player.message(cx, Some("you climb onto the rock"))?;
                if nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 5)? == 4 {
                    player.message(cx, Some("but you slip"))?;
                    player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                    player.teleport(cx, 734, 3483)?;
                    say(cx, Some(player), None, &["aargh"]).await?;
                } else {
                    if player.get_x(cx)? == 734 {
                        player.teleport(cx, 735, 3479)?;
                    } else {
                        player.teleport(cx, 734, 3480)?;
                    }
                    player.message(cx, Some("and step down the other side"))?;
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::PASSAGE {
                mes(cx, &["you walk down the passage way"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("you step on a pressure trigger"))?;
                player.message(cx, Some("it's a trap"))?;
                if (obj.get_x(cx)? == 737) || (obj.get_x(cx)? == 735) {
                    player.teleport(cx, 737, 3489)?;
                } else if obj.get_x(cx)? == 733 {
                    player.teleport(cx, 733, 3489)?;
                }
                player.get_world(cx)?.replace_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        826,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
                player.get_world(cx)?.delayed_spawn_object(
                    cx,
                    obj.get_loc(cx)?,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 5000)? as i32,
                )?;
                player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                say(cx, Some(player), None, &["aaarghh"]).await?;
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::CAGE_REMAINS {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? >= 5)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                        == (-1))
                {
                    mes(cx, &["you search the cage remains"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("nothing remains"))?;
                    return Ok(());
                }
                if !player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNDERGROUND_PASS_UNICORN_HORN.id(),
                    None,
                )? {
                    delay(cx, 3).await?;
                    player.message(cx, Some("all that remains is a damaged horn"))?;
                    give(cx, Some(player), ItemId::UNDERGROUND_PASS_UNICORN_HORN.id(), 1)?;
                } else {
                    player.message(cx, Some("nothing remains"))?;
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::GATE_OF_IBAN {
                player.message(cx, Some("you pull on the great door"))?;
                if ((player.get_cache(cx)?.has_key(cx, Some("flames_of_zamorak1"))?
                    && player.get_cache(cx)?.has_key(cx, Some("flames_of_zamorak2"))?)
                    && (player.get_cache(cx)?.has_key(cx, Some("flames_of_zamorak3"))?
                        && (player.get_cache(cx)?.get_int(cx, "flames_of_zamorak3")? >= 2)))
                    || at_quest_stages(
                        cx,
                        player,
                        fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                        &[7, 8, -1],
                    )?
                {
                    mes(cx, &["from behind the door you hear cry's and moans"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("the door slowly creeks open"))?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            723,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    addloc(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32,
                    )?;
                    player.teleport(cx, 766, 3417)?;
                    delay(cx, 2).await?;
                    player.teleport(cx, 770, 3417)?;
                    player.message(cx, Some("you walk into the darkness"))?;
                } else {
                    player.message(cx, Some("the door refuses to open"))?;
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::GATE_OF_ZAMORAK {
                changeloc_game_object_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        723,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
                addloc(cx, obj.get_world(cx)?, obj.get_loc(cx)?, nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32)?;
                player.teleport(cx, 766, 3417)?;
                mes(cx, &["you open the huge wooden door"])?;
                delay(cx, 3).await?;
                player.teleport(cx, 763, 3417)?;
                player.message(cx, Some("and walk through"))?;
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap2::FLAMES_OF_ZAMORAK {
                mes(cx, &["you search the stone structure"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("on the side you find an old inscription"))?;
                player.message(cx, Some("it reads..."))?;
                action_sender::send_box(
                    cx,
                    Some(player),
                    "@red@While I sense the soft beating of a good heart I will not open% %@red@Feed me three crests of the blessed warriors, and the%@red@creatures remains% %@red@Throw them to me as an offering, a gift of hatred, a token% %@red@Then finally rejoice as all goodness dies in my flames",
                    true,
                )?;
            }
            Ok(())
        })
    }
}
// 753, 3475
