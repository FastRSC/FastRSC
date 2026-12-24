// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::resumable_crossings;
use fastrsc_content_api::api::content::resumable_crossings::Crossing;
use fastrsc_content_api::api::content::resumable_crossings::Resumer;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::at_quest_stages;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassOrbs {
    me: Weak<UndergroundPassOrbs>,
}
impl UndergroundPassOrbs {
    /// North Passage obstacles
    pub const NORTH_PASSAGE: &'static [i32] = &[825, 828, 829];
    pub const SOUTH_WEST_PASSAGE: i32 = 815;
    pub const SOUTH_WEST_PASSAGE_CLIMB_UP: i32 = 816;
    pub const SOUTH_WEST_PASSAGE_CLIMB_UP_ROPE: i32 = 817;
    pub const SOUTH_WEST_STALAGMITE: i32 = 818;
    pub const WEST_PASSAGE: &'static [i32] = &[819, 820, 821, 822, 823, 824];
    pub const FURNACE: i32 = 813;
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassOrbs>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassOrbs { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassOrbs> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// The south-west passage from {@code from} (UndergroundPassOrbs.java:112-127): before each step's wait the record names
    /// the next step, and it is cleared as the passage swings down, before the last line's wait.
    pub async fn swinging_passage(cx: &Cx, player: Option<Player>, from: i32) -> Result<()> {
        match from {
            0 => {
                nn(&player)?.teleport(cx, 742, 3453)?;
                resumable_crossings::reached(cx, player, Crossing::UNDERGROUND_PASS_SWINGING_PASSAGE, 1)?;
                delay(cx, 2).await?;
                mes(cx, &["you walk down the passage way"])?;
                resumable_crossings::reached(cx, player, Crossing::UNDERGROUND_PASS_SWINGING_PASSAGE, 2)?;
                delay(cx, 3).await?;
                mes(cx, &["the floor seems unstable"])?;
                resumable_crossings::reached(cx, player, Crossing::UNDERGROUND_PASS_SWINGING_PASSAGE, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.message(cx, Some("suddenly with a huge creek the whole passage way swings down"))?;
                if nn(&player)?.get_cache(cx)?.has_key(cx, Some("stalagmite"))? {
                    nn(&player)?.teleport(cx, 716, 3481)?;
                    nn(&player)?.message(cx, Some("your rope saves you, slowly you lower yourself to the floor"))?;
                    resumable_crossings::crossed(cx, player)?;
                } else {
                    nn(&player)?.teleport(cx, 709, 3472)?;
                    nn(&player)?.message(cx, Some("throwing you onto a pit of spikes"))?;
                    nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                    resumable_crossings::crossed(cx, player)?;
                    say(cx, player, None, &["aaarrrgh"]).await?;
                }
            }
            1 => {
                mes(cx, &["you walk down the passage way"])?;
                resumable_crossings::reached(cx, player, Crossing::UNDERGROUND_PASS_SWINGING_PASSAGE, 2)?;
                delay(cx, 3).await?;
                mes(cx, &["the floor seems unstable"])?;
                resumable_crossings::reached(cx, player, Crossing::UNDERGROUND_PASS_SWINGING_PASSAGE, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.message(cx, Some("suddenly with a huge creek the whole passage way swings down"))?;
                if nn(&player)?.get_cache(cx)?.has_key(cx, Some("stalagmite"))? {
                    nn(&player)?.teleport(cx, 716, 3481)?;
                    nn(&player)?.message(cx, Some("your rope saves you, slowly you lower yourself to the floor"))?;
                    resumable_crossings::crossed(cx, player)?;
                } else {
                    nn(&player)?.teleport(cx, 709, 3472)?;
                    nn(&player)?.message(cx, Some("throwing you onto a pit of spikes"))?;
                    nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                    resumable_crossings::crossed(cx, player)?;
                    say(cx, player, None, &["aaarrrgh"]).await?;
                }
            }
            2 => {
                mes(cx, &["the floor seems unstable"])?;
                resumable_crossings::reached(cx, player, Crossing::UNDERGROUND_PASS_SWINGING_PASSAGE, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.message(cx, Some("suddenly with a huge creek the whole passage way swings down"))?;
                if nn(&player)?.get_cache(cx)?.has_key(cx, Some("stalagmite"))? {
                    nn(&player)?.teleport(cx, 716, 3481)?;
                    nn(&player)?.message(cx, Some("your rope saves you, slowly you lower yourself to the floor"))?;
                    resumable_crossings::crossed(cx, player)?;
                } else {
                    nn(&player)?.teleport(cx, 709, 3472)?;
                    nn(&player)?.message(cx, Some("throwing you onto a pit of spikes"))?;
                    nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                    resumable_crossings::crossed(cx, player)?;
                    say(cx, player, None, &["aaarrrgh"]).await?;
                }
            }
            3 => {
                nn(&player)?.message(cx, Some("suddenly with a huge creek the whole passage way swings down"))?;
                if nn(&player)?.get_cache(cx)?.has_key(cx, Some("stalagmite"))? {
                    nn(&player)?.teleport(cx, 716, 3481)?;
                    nn(&player)?.message(cx, Some("your rope saves you, slowly you lower yourself to the floor"))?;
                    resumable_crossings::crossed(cx, player)?;
                } else {
                    nn(&player)?.teleport(cx, 709, 3472)?;
                    nn(&player)?.message(cx, Some("throwing you onto a pit of spikes"))?;
                    nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                    resumable_crossings::crossed(cx, player)?;
                    say(cx, player, None, &["aaarrrgh"]).await?;
                }
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
    pub async fn fall_back(&self, cx: &Cx, player: Player, old: GameObject) -> Result<()> {
        if old.get_id(cx)? == Arr::of(UndergroundPassOrbs::WEST_PASSAGE).get(0)? {
            delay_none(cx).await?;
            player.message(cx, Some("you hear a strange mechanical sound"))?;
            player.teleport(cx, 735, 3446)?;
            self.damage_of_trap(cx, player, old, None, -1).await?;
            delay(cx, 3).await?;
            player.message(cx, Some("You've triggered a trap"))?;
        } else if old.get_id(cx)? == Arr::of(UndergroundPassOrbs::WEST_PASSAGE).get(1)? {
            self.damage_of_trap(cx, player, old, None, -1).await?;
            player.teleport(cx, 735, 3446)?;
            self.first_fallback_trap(cx, player, old).await?;
        } else if old.get_id(cx)? == Arr::of(UndergroundPassOrbs::WEST_PASSAGE).get(2)? {
            self.damage_of_trap(cx, player, old, None, -1).await?;
            player.teleport(cx, 738, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 739, 3446)?), 773, 2, 0)?),
                820,
            )
            .await?;
            player.teleport(cx, 735, 3446)?;
            self.first_fallback_trap(cx, player, old).await?;
        } else if old.get_id(cx)? == Arr::of(UndergroundPassOrbs::WEST_PASSAGE).get(3)? {
            self.damage_of_trap(cx, player, old, None, -1).await?;
            player.teleport(cx, 741, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 742, 3446)?), 773, 2, 0)?),
                821,
            )
            .await?;
            player.teleport(cx, 738, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 739, 3446)?), 773, 2, 0)?),
                820,
            )
            .await?;
            player.teleport(cx, 735, 3446)?;
            self.first_fallback_trap(cx, player, old).await?;
        } else if old.get_id(cx)? == Arr::of(UndergroundPassOrbs::WEST_PASSAGE).get(4)? {
            self.damage_of_trap(cx, player, old, None, -1).await?;
            player.teleport(cx, 744, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 745, 3446)?), 773, 2, 0)?),
                822,
            )
            .await?;
            player.teleport(cx, 741, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 742, 3446)?), 773, 2, 0)?),
                821,
            )
            .await?;
            player.teleport(cx, 738, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 739, 3446)?), 773, 2, 0)?),
                820,
            )
            .await?;
            player.teleport(cx, 735, 3446)?;
            self.first_fallback_trap(cx, player, old).await?;
        } else if old.get_id(cx)? == Arr::of(UndergroundPassOrbs::WEST_PASSAGE).get(5)? {
            self.damage_of_trap(cx, player, old, None, -1).await?;
            player.teleport(cx, 747, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 748, 3446)?), 773, 2, 0)?),
                823,
            )
            .await?;
            player.teleport(cx, 744, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 745, 3446)?), 773, 2, 0)?),
                822,
            )
            .await?;
            player.teleport(cx, 741, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 742, 3446)?), 773, 2, 0)?),
                821,
            )
            .await?;
            player.teleport(cx, 738, 3446)?;
            delay(cx, 3).await?;
            self.damage_of_trap(
                cx,
                player,
                old,
                Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 739, 3446)?), 773, 2, 0)?),
                820,
            )
            .await?;
            player.teleport(cx, 735, 3446)?;
            self.first_fallback_trap(cx, player, old).await?;
        }
        Ok(())
    }
    pub async fn first_fallback_trap(&self, cx: &Cx, player: Player, old: GameObject) -> Result<()> {
        delay(cx, 3).await?;
        player.message(cx, Some("you hear a strange mechanical sound"))?;
        self.damage_of_trap(
            cx,
            player,
            old,
            Some(GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 736, 3446)?), 773, 2, 0)?),
            819,
        )
        .await?;
        delay(cx, 3).await?;
        player.message(cx, Some("You've triggered a trap"))?;
        Ok(())
    }
    pub async fn damage_of_trap(
        &self,
        cx: &Cx,
        player: Player,
        obj: GameObject,
        _new: Option<GameObject>,
        object_id: i32,
    ) -> Result<()> {
        player.damage(cx, ((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 16) + 2))?;
        if _new.is_none() {
            obj.get_world(cx)?.replace_game_object(
                cx,
                Some(obj),
                Some(GameObject::new(
                    cx,
                    obj.get_world(cx)?,
                    obj.get_location(cx)?,
                    773,
                    obj.get_direction(cx)?,
                    obj.get_type(cx)?,
                )?),
            )?;
            obj.get_world(cx)?.delayed_spawn_object(cx, obj.get_loc(cx)?, 3000)?;
            say(cx, Some(player), None, &["aaarrghhh"]).await?;
        } else {
            obj.get_world(cx)?.register_game_object(cx, _new)?;
            say(cx, Some(player), None, &["aaarrghhh"]).await?;
            obj.get_world(cx)?.register_game_object(
                cx,
                Some(GameObject::new(
                    cx,
                    player.get_world(cx)?,
                    Some(point::location(cx, player.get_x(cx)? + 1, player.get_y(cx)?)?),
                    object_id,
                    2,
                    0,
                )?),
            )?;
        }
        Ok(())
    }
}
impl Resumer for UndergroundPassOrbs {
    fn crossings(&self, cx: &Cx) -> Result<Arr<Crossing>> {
        return Ok(arr![Crossing::UNDERGROUND_PASS_SWINGING_PASSAGE,]);
    }
    /// The south-west passage run on from a step a save caught it at, a deliberate deviation (design §2, D-resumable-crossings).
    fn resume<'a>(
        &'a self,
        cx: &'a Cx,
        player: Option<Player>,
        crossing: Crossing,
        step: i32,
        place: Point,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            UndergroundPassOrbs::swinging_passage(cx, player, step).await?;
            Ok(())
        })
    }
}
impl OpLocTrigger for UndergroundPassOrbs {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((((in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassOrbs::NORTH_PASSAGE)))?
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassOrbs::WEST_PASSAGE)))?)
            || (obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_PASSAGE))
            || (obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_PASSAGE_CLIMB_UP))
            || (obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_PASSAGE_CLIMB_UP_ROPE))
            || (obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_STALAGMITE));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, cmd: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassOrbs::NORTH_PASSAGE)))? {
                if fastrsc_java::string::equals_ignore_case(&cmd, "walk here") {
                    mes(cx, &["you walk down the passage way"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("you step on a pressure trigger"))?;
                    player.message(cx, Some("it's a trap"))?;
                    if obj.get_id(cx)? == 825 {
                        player.teleport(cx, 728, 3440)?;
                    } else if obj.get_id(cx)? == 828 {
                        player.teleport(cx, 728, 3438)?;
                    } else if obj.get_id(cx)? == 829 {
                        player.teleport(cx, 728, 3436)?;
                    }
                    obj.get_world(cx)?.replace_game_object(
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
                    obj.get_world(cx)?.delayed_spawn_object(
                        cx,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.game_tick(cx)? * 8,
                    )?;
                    player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                    say(cx, Some(player), None, &["aaarghh"]).await?;
                } else {
                    mes(cx, &["you search the rocks"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["there seems to be some sort of spring activated trap"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you may be able to wedge it open with something?"])?;
                    delay(cx, 3).await?;
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassOrbs::WEST_PASSAGE)))? {
                if fastrsc_java::string::equals_ignore_case(&cmd, "clear") {
                    player.message(cx, Some("you move the rocks from your path"))?;
                    if obj.get_x(cx)? == (player.get_x(cx)? - 1) {
                        player.teleport(cx, player.get_x(cx)? - 2, 3446)?;
                    } else if obj.get_x(cx)? == (player.get_x(cx)? - 2) {
                        player.teleport(cx, player.get_x(cx)? - 3, 3446)?;
                    } else {
                        self.fall_back(cx, player, obj).await?;
                    }
                } else {
                    mes(cx, &["you search the rocks"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("you find a trip wire"))?;
                    let menu: i32 = multi_player_strs(cx, player, &["step over trip wire", "back away"]).await?;
                    if menu == 0 {
                        mes(cx, &["you carefully step over the trip wire"])?;
                        delay(cx, 3).await?;
                        if nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 20)? <= 2 {
                            player.message(cx, Some("...but you brush against it"))?;
                            if obj.get_x(cx)? == (player.get_x(cx)? - 1) {
                                player.teleport(cx, player.get_x(cx)? - 2, 3446)?;
                                delay(cx, 2).await?;
                            } else if obj.get_x(cx)? == (player.get_x(cx)? - 2) {
                                player.teleport(cx, player.get_x(cx)? - 3, 3446)?;
                                delay(cx, 2).await?;
                            }
                            self.fall_back(cx, player, obj).await?;
                        } else {
                            if obj.get_x(cx)? == (player.get_x(cx)? + 1) {
                                player.teleport(cx, player.get_x(cx)? + 2, 3446)?;
                            } else if obj.get_x(cx)? == (player.get_x(cx)? - 1) {
                                player.teleport(cx, player.get_x(cx)? - 2, 3446)?;
                            } else if obj.get_x(cx)? == (player.get_x(cx)? - 2) {
                                player.teleport(cx, player.get_x(cx)? - 3, 3446)?;
                            }
                        }
                    }
                }
            } else if obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_PASSAGE {
                UndergroundPassOrbs::swinging_passage(cx, Some(player), 0).await?;
            } else if obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_PASSAGE_CLIMB_UP {
                mes(cx, &["you begin to climb up the grill"])?;
                delay(cx, 3).await?;
                if nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 10)? <= 2 {
                    // fail
                    mes(cx, &["but you fall back to the floor"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("impailing yourself on the spike's once more"))?;
                    player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5)?;
                    say(cx, Some(player), None, &["aaarrrgh"]).await?;
                } else {
                    // succeed
                    player.teleport(cx, 737, 3453)?;
                    mes(cx, &["as you pull yourself up you hear a mechanical churning"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("as the passage raises back to it's original position"))?;
                }
            } else if obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_PASSAGE_CLIMB_UP_ROPE {
                player.message(cx, Some("you pull your self up the rope"))?;
                mes(cx, &["and climb back into the cavern"])?;
                delay_none(cx).await?;
                player.teleport(cx, 737, 3453)?;
                mes(cx, &["as you pull yourself up you hear a mechanical churning"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("as the passage raises back to it's original position"))?;
            } else if obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_STALAGMITE {
                mes(cx, &["you search the stalagmite"])?;
                delay(cx, 3).await?;
                if player.get_cache(cx)?.has_key(cx, Some("stalagmite"))? {
                    player.message(cx, Some("you untie your rope and place it in your satchel"))?;
                    give(cx, Some(player), ItemId::ROPE.id(), 1)?;
                    player.get_cache(cx)?.remove(cx, Some("stalagmite"))?;
                } else {
                    player.message(cx, Some("but find nothing"))?;
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for UndergroundPassOrbs {
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::ORB_OF_LIGHT_WHITE.id() {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORB_OF_LIGHT_WHITE.id(), None)? {
                    player.message(cx, Some("you are already carrying this orb"))?;
                }
            } else if i.get_id(cx)? == ItemId::ORB_OF_LIGHT_BLUE.id() {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORB_OF_LIGHT_BLUE.id(), None)? {
                    player.message(cx, Some("you are already carrying this orb"))?;
                }
            } else if i.get_id(cx)? == ItemId::ORB_OF_LIGHT_PINK.id() {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORB_OF_LIGHT_PINK.id(), None)? {
                    player.message(cx, Some("you are already carrying this orb"))?;
                }
            } else if i.get_id(cx)? == ItemId::ORB_OF_LIGHT_YELLOW.id() {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORB_OF_LIGHT_YELLOW.id(), None)? {
                    player.message(cx, Some("you are already carrying this orb"))?;
                }
            }
            Ok(())
        })
    }
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        if i.get_id(cx)? == ItemId::ORB_OF_LIGHT_WHITE.id() {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORB_OF_LIGHT_WHITE.id(), None)? {
                return Ok(true);
            }
            return Ok(false);
        } else if i.get_id(cx)? == ItemId::ORB_OF_LIGHT_BLUE.id() {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORB_OF_LIGHT_BLUE.id(), None)? {
                return Ok(true);
            }
            return Ok(false);
        } else if i.get_id(cx)? == ItemId::ORB_OF_LIGHT_PINK.id() {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORB_OF_LIGHT_PINK.id(), None)? {
                return Ok(true);
            }
            return Ok(false);
        } else if i.get_id(cx)? == ItemId::ORB_OF_LIGHT_YELLOW.id() {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORB_OF_LIGHT_YELLOW.id(), None)? {
                return Ok(true);
            }
            return Ok(false);
        }
        return Ok(false);
    }
}
impl UseLocTrigger for UndergroundPassOrbs {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((((item.get_catalog_id(cx)? == ItemId::PLANK.id())
            && ((obj.get_id(cx)? == Arr::of(UndergroundPassOrbs::NORTH_PASSAGE).get(0)?)
                || (obj.get_id(cx)? == Arr::of(UndergroundPassOrbs::NORTH_PASSAGE).get(2)?)))
            || ((item.get_catalog_id(cx)? == ItemId::ROPE.id())
                && (obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_STALAGMITE)))
            || (in_array_object_objects(
                cx,
                Obj::from(item.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::ORB_OF_LIGHT_WHITE.id()),
                    Obj::from(ItemId::ORB_OF_LIGHT_BLUE.id()),
                    Obj::from(ItemId::ORB_OF_LIGHT_PINK.id()),
                    Obj::from(ItemId::ORB_OF_LIGHT_YELLOW.id()),
                ],
            )? && (obj.get_id(cx)? == UndergroundPassOrbs::FURNACE)));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::PLANK.id())
                && ((obj.get_id(cx)? == Arr::of(UndergroundPassOrbs::NORTH_PASSAGE).get(0)?)
                    || (obj.get_id(cx)? == Arr::of(UndergroundPassOrbs::NORTH_PASSAGE).get(2)?))
            {
                player.message(cx, Some("you carefully place the planks over the pressure triggers"))?;
                player.message(cx, Some("you walk across the wooden planks"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PLANK.id())?))?;
                let object: GameObject =
                    GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 728, 3435)?), 827, 0, 0)?;
                object.get_world(cx)?.register_game_object(cx, Some(object))?;
                object.get_world(cx)?.delayed_remove_object(cx, object, nn(&config(cx)?)?.game_tick(cx)? * 5)?;
                player.teleport(cx, 728, 3438)?;
                delay(cx, 2).await?;
                if obj.get_id(cx)? == Arr::of(UndergroundPassOrbs::NORTH_PASSAGE).get(0)? {
                    player.teleport(cx, 728, 3435)?;
                } else if obj.get_id(cx)? == Arr::of(UndergroundPassOrbs::NORTH_PASSAGE).get(2)? {
                    player.teleport(cx, 728, 3441)?;
                }
            } else if (item.get_catalog_id(cx)? == ItemId::ROPE.id())
                && (obj.get_id(cx)? == UndergroundPassOrbs::SOUTH_WEST_STALAGMITE)
            {
                mes(cx, &["you tie one end of the rope to the stalagmite"])?;
                delay(cx, 3).await?;
                mes(cx, &["and the other around your waist"])?;
                delay(cx, 3).await?;
                // The rope may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROPE.id())?))? == ((-1) as i64) {
                    return Ok(());
                }
                if !player.get_cache(cx)?.has_key(cx, Some("stalagmite"))? {
                    player.get_cache(cx)?.store(cx, Some("stalagmite"), true)?;
                }
            } else if in_array_object_objects(
                cx,
                Obj::from(item.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::ORB_OF_LIGHT_WHITE.id()),
                    Obj::from(ItemId::ORB_OF_LIGHT_BLUE.id()),
                    Obj::from(ItemId::ORB_OF_LIGHT_PINK.id()),
                    Obj::from(ItemId::ORB_OF_LIGHT_YELLOW.id()),
                ],
            )? && (obj.get_id(cx)? == UndergroundPassOrbs::FURNACE)
            {
                player.message(cx, Some("you throw the glowing orb into the furnace"))?;
                mes(cx, &["its light quickly dims and then dies"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("you feel a cold shudder run down your spine"))?;
                // The orb may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                if !at_quest_stages(
                    cx,
                    player,
                    fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                    &[7, 8, -1],
                )? {
                    if item.get_catalog_id(cx)? == ItemId::ORB_OF_LIGHT_WHITE.id() {
                        if !player.get_cache(cx)?.has_key(cx, Some("orb_of_light1"))? {
                            player.get_cache(cx)?.store(cx, Some("orb_of_light1"), true)?;
                        }
                    } else if item.get_catalog_id(cx)? == ItemId::ORB_OF_LIGHT_BLUE.id() {
                        if !player.get_cache(cx)?.has_key(cx, Some("orb_of_light2"))? {
                            player.get_cache(cx)?.store(cx, Some("orb_of_light2"), true)?;
                        }
                    } else if item.get_catalog_id(cx)? == ItemId::ORB_OF_LIGHT_PINK.id() {
                        if !player.get_cache(cx)?.has_key(cx, Some("orb_of_light3"))? {
                            player.get_cache(cx)?.store(cx, Some("orb_of_light3"), true)?;
                        }
                    } else if item.get_catalog_id(cx)? == ItemId::ORB_OF_LIGHT_YELLOW.id() {
                        if !player.get_cache(cx)?.has_key(cx, Some("orb_of_light4"))? {
                            player.get_cache(cx)?.store(cx, Some("orb_of_light4"), true)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
