// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassPuzzle.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::resumable_crossings;
use fastrsc_content_api::api::content::resumable_crossings::Crossing;
use fastrsc_content_api::api::content::resumable_crossings::Resumer;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassPuzzle {
    me: Weak<UndergroundPassPuzzle>,
}
impl UndergroundPassPuzzle {
    pub const WALK_HERE_ROCK_EAST: i32 = 792;
    pub const WALK_HERE_ROCK_WEST: i32 = 793;
    pub const FAIL_GRILL: i32 = 782;
    pub const LEVER: i32 = 801;
    pub const CAGE: i32 = 802;
    /// Tile puzzle grills
    pub const WORKING_GRILLS: &'static [i32] = &[777, 785, 786, 787, 788, 789, 790, 791];
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassPuzzle>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassPuzzle { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassPuzzle> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// The trap grill {@code obj} on {@code grill} from {@code from} (UndergroundPassPuzzle.java:59-76): before each step's
    /// wait the record names the next step and the grill's tile, and it is cleared with the last line.
    pub async fn trap(
        cx: &Cx,
        player: Option<Player>,
        obj: Option<GameObject>,
        grill: Option<Point>,
        from: i32,
    ) -> Result<()> {
        match from {
            0 => {
                mes(cx, &["you step onto the metal grill"])?;
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    1,
                    grill,
                )?;
                delay(cx, 3).await?;
                nn(&player)?.message(cx, Some("it's a trap"))?;
                nn(&player)?.teleport(cx, 711, 3464)?;
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    2,
                    grill,
                )?;
                delay(cx, 3).await?;
                mes(cx, &["you fall onto a pit of spikes"])?;
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    3,
                    grill,
                )?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 679, 3448)?;
                nn(&player)?
                    .damage(cx, ((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) as i32)?;
                nn(&player)?.message(cx, Some("you crawl out of the pit"))?;
                if obj.is_some() {
                    nn(&player)?.get_world(cx)?.replace_game_object(
                        cx,
                        obj,
                        Some(GameObject::new(
                            cx,
                            nn(&obj)?.get_world(cx)?,
                            nn(&obj)?.get_location(cx)?,
                            778,
                            nn(&obj)?.get_direction(cx)?,
                            nn(&obj)?.get_type(cx)?,
                        )?),
                    )?;
                    nn(&player)?.get_world(cx)?.delayed_spawn_object(
                        cx,
                        nn(&obj)?.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 1000)? as i32,
                    )?;
                }
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    4,
                    grill,
                )?;
                delay(cx, 3).await?;
                nn(&player)?.message(cx, Some("and off the metal grill"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            1 => {
                nn(&player)?.message(cx, Some("it's a trap"))?;
                nn(&player)?.teleport(cx, 711, 3464)?;
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    2,
                    grill,
                )?;
                delay(cx, 3).await?;
                mes(cx, &["you fall onto a pit of spikes"])?;
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    3,
                    grill,
                )?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 679, 3448)?;
                nn(&player)?
                    .damage(cx, ((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) as i32)?;
                nn(&player)?.message(cx, Some("you crawl out of the pit"))?;
                if obj.is_some() {
                    nn(&player)?.get_world(cx)?.replace_game_object(
                        cx,
                        obj,
                        Some(GameObject::new(
                            cx,
                            nn(&obj)?.get_world(cx)?,
                            nn(&obj)?.get_location(cx)?,
                            778,
                            nn(&obj)?.get_direction(cx)?,
                            nn(&obj)?.get_type(cx)?,
                        )?),
                    )?;
                    nn(&player)?.get_world(cx)?.delayed_spawn_object(
                        cx,
                        nn(&obj)?.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 1000)? as i32,
                    )?;
                }
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    4,
                    grill,
                )?;
                delay(cx, 3).await?;
                nn(&player)?.message(cx, Some("and off the metal grill"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            2 => {
                mes(cx, &["you fall onto a pit of spikes"])?;
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    3,
                    grill,
                )?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 679, 3448)?;
                nn(&player)?
                    .damage(cx, ((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) as i32)?;
                nn(&player)?.message(cx, Some("you crawl out of the pit"))?;
                if obj.is_some() {
                    nn(&player)?.get_world(cx)?.replace_game_object(
                        cx,
                        obj,
                        Some(GameObject::new(
                            cx,
                            nn(&obj)?.get_world(cx)?,
                            nn(&obj)?.get_location(cx)?,
                            778,
                            nn(&obj)?.get_direction(cx)?,
                            nn(&obj)?.get_type(cx)?,
                        )?),
                    )?;
                    nn(&player)?.get_world(cx)?.delayed_spawn_object(
                        cx,
                        nn(&obj)?.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 1000)? as i32,
                    )?;
                }
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    4,
                    grill,
                )?;
                delay(cx, 3).await?;
                nn(&player)?.message(cx, Some("and off the metal grill"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            3 => {
                nn(&player)?.teleport(cx, 679, 3448)?;
                nn(&player)?
                    .damage(cx, ((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) as i32)?;
                nn(&player)?.message(cx, Some("you crawl out of the pit"))?;
                if obj.is_some() {
                    nn(&player)?.get_world(cx)?.replace_game_object(
                        cx,
                        obj,
                        Some(GameObject::new(
                            cx,
                            nn(&obj)?.get_world(cx)?,
                            nn(&obj)?.get_location(cx)?,
                            778,
                            nn(&obj)?.get_direction(cx)?,
                            nn(&obj)?.get_type(cx)?,
                        )?),
                    )?;
                    nn(&player)?.get_world(cx)?.delayed_spawn_object(
                        cx,
                        nn(&obj)?.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 1000)? as i32,
                    )?;
                }
                resumable_crossings::reached_player_crossing_i32_point(
                    cx,
                    player,
                    Crossing::UNDERGROUND_PASS_GRILL_TRAP,
                    4,
                    grill,
                )?;
                delay(cx, 3).await?;
                nn(&player)?.message(cx, Some("and off the metal grill"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            4 => {
                nn(&player)?.message(cx, Some("and off the metal grill"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
    pub fn move_forward(&self, cx: &Cx, player: Player, obj: GameObject) -> Result<()> {
        player.message(cx, Some("you step onto the metal grill"))?;
        player.message(cx, Some("you tread carefully as you move forward"))?;
        if obj.get_id(cx)? == 777 {
            player.teleport(cx, 681, 3446)?;
        } else if obj.get_id(cx)? == 785 {
            player.teleport(cx, 683, 3446)?;
        } else if obj.get_id(cx)? == 786 {
            player.teleport(cx, 683, 3448)?;
        } else if obj.get_id(cx)? == 787 {
            player.teleport(cx, 685, 3448)?;
        } else if obj.get_id(cx)? == 788 {
            player.teleport(cx, 687, 3448)?;
        } else if obj.get_id(cx)? == 789 {
            player.teleport(cx, 687, 3450)?;
        } else if obj.get_id(cx)? == 790 {
            player.teleport(cx, 687, 3452)?;
        } else if obj.get_id(cx)? == 791 {
            player.teleport(cx, 689, 3452)?;
        }
        Ok(())
    }
}
impl Resumer for UndergroundPassPuzzle {
    fn crossings(&self, cx: &Cx) -> Result<Arr<Crossing>> {
        return Ok(arr![Crossing::UNDERGROUND_PASS_GRILL_TRAP,]);
    }
    /// The trap run on from a step a save caught it at, a deliberate deviation (design §2, D-resumable-crossings): the grill
    /// it opens is the one on the record's tile, and none is opened when that tile holds no trap grill now.
    fn resume<'a>(
        &'a self,
        cx: &'a Cx,
        player: Option<Player>,
        crossing: Crossing,
        step: i32,
        place: Point,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let grill: Option<GameObject> = nn(&nn(&player)?.get_world(cx)?.get_region_manager(cx)?)?
                .get_region(cx, Some(place))?
                .get_game_object_point(cx, place)?;
            UndergroundPassPuzzle::trap(
                cx,
                player,
                if grill.is_some() && (nn(&grill)?.get_id(cx)? == UndergroundPassPuzzle::FAIL_GRILL) {
                    grill
                } else {
                    None
                },
                Some(place),
                step,
            )
            .await?;
            Ok(())
        })
    }
}
impl OpLocTrigger for UndergroundPassPuzzle {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassPuzzle::WORKING_GRILLS)))?
            || (obj.get_id(cx)? == UndergroundPassPuzzle::FAIL_GRILL))
            || (obj.get_id(cx)? == UndergroundPassPuzzle::WALK_HERE_ROCK_EAST))
            || (obj.get_id(cx)? == UndergroundPassPuzzle::WALK_HERE_ROCK_WEST))
            || (obj.get_id(cx)? == UndergroundPassPuzzle::LEVER));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassPuzzle::WORKING_GRILLS)))? {
                self.move_forward(cx, player, obj)?;
            } else if obj.get_id(cx)? == UndergroundPassPuzzle::FAIL_GRILL {
                UndergroundPassPuzzle::trap(cx, Some(player), Some(obj), obj.get_location(cx)?, 0).await?;
            } else if obj.get_id(cx)? == UndergroundPassPuzzle::WALK_HERE_ROCK_EAST {
                player.teleport(cx, 679, 3447)?;
            } else if obj.get_id(cx)? == UndergroundPassPuzzle::WALK_HERE_ROCK_WEST {
                player.teleport(cx, 690, 3452)?;
            } else if obj.get_id(cx)? == UndergroundPassPuzzle::LEVER {
                mes(cx, &["you pull on the lever"])?;
                delay(cx, 3).await?;
                mes(cx, &["you hear a loud mechanical churning"])?;
                delay(cx, 3).await?;
                let cage_closed: GameObject = GameObject::new(
                    cx,
                    player.get_world(cx)?,
                    Some(point::location(cx, 690, 3449)?),
                    UndergroundPassPuzzle::CAGE,
                    6,
                    0,
                )?;
                let cage_open: GameObject = GameObject::new(
                    cx,
                    player.get_world(cx)?,
                    Some(point::location(cx, 690, 3449)?),
                    UndergroundPassPuzzle::CAGE + 1,
                    6,
                    0,
                )?;
                player.get_world(cx)?.register_game_object(cx, Some(cage_open))?;
                player.get_world(cx)?.delayed_spawn_object(
                    cx,
                    cage_closed.get_loc(cx)?,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 5000)? as i32,
                )?;
                player.message(cx, Some("as the huge railing raises to the cave roof"))?;
                player.message(cx, Some("the cage lowers behind you"))?;
                player.teleport(cx, 690, 3451)?;
            }
            Ok(())
        })
    }
}
