// Translated from fastrsc/content/plugins/authentic/minigames/gnomeball/GnomeNpcs.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::minigames::gnomeball::gnome_field::GnomeField;
use crate::plugins::authentic::minigames::gnomeball::gnome_field::Zone;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::rsc::impl_::projectile::ball_projectile_event::BallProjectileEvent;
use fastrsc_content_api::api::event::rsc::impl_::projectile::ball_projectile_event::BallProjectileEventHooks;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GnomeNpcs {
    me: Weak<GnomeNpcs>,
}
impl GnomeNpcs {
    pub const GNOME_BALLERS_ZONE_PASS: &'static [i32] = &[605, 606, 607, 608];
    pub const GNOME_BALLERS_ZONE1_XP_OUTER: &'static [i32] = &[603, 604];
    pub const GNOME_BALLERS_ZONE2_XP_OUTER: &'static [i32] = &[595, 600, 602];
    pub const GNOME_BALLERS_ZONE1_XP_INNER: &'static [i32] = &[597, 598, 599];
    pub const GNOME_BALLER_NORTH: i32 = 609;
    pub const GNOME_BALLER_SOUTH: i32 = 610;
    pub const GOALIE: i32 = 596;
    pub const CHEERLEADER: i32 = 611;
    pub const REFEREE: i32 = 601;
    pub const OFFICIAL: i32 = 625;
    pub const TACKLING_XP: &'static [i32] = &[15, 20];
    pub fn new(cx: &Cx) -> Result<Rc<GnomeNpcs>> {
        Ok(Rc::new_cyclic(|me| GnomeNpcs { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeNpcs> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn load_if_not_memory(&self, cx: &Cx, player: Player, cache_name: String) -> Result<()> {
        //load from player cache if not present in memory
        if (player.get_attribute::<i32>(cx, &cache_name, Some(-1))? == Some((-1)))
            && player.get_cache(cx)?.has_key(cx, Some(&cache_name))?
        {
            player.set_attribute(cx, &cache_name, Obj::from(player.get_cache(cx)?.get_int(cx, &cache_name)?))?;
        } else if player.get_attribute::<i32>(cx, &cache_name, Some(-1))? == Some((-1)) {
            player.set_attribute(cx, &cache_name, Obj::from(0))?;
        }
        Ok(())
    }
    pub async fn pass_to_team(cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        let current_zone: Zone = nn(&GnomeField::get_instance(cx)?)?.resolve_position_to_zone(cx, player)?;
        if current_zone == Zone::ZONE_NO_PASS {
            player.message(cx, Some("you can't make the pass from here"))?;
        } else if current_zone == Zone::ZONE_PASS {
            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOME_BALL.id(), Some(false))? {
                player.message(cx, Some("you need the ball first"))?;
            } else {
                player.set_attribute(cx, "throwing_ball_game", Obj::from(true))?;
                player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        BallProjectileEvent::new_with(
                            cx,
                            player.get_world(cx)?,
                            player.into(),
                            n.map(Into::into),
                            3,
                            Rc::new(GnomeNpcsAnon1 {}),
                        )?
                        .into(),
                    ),
                )?;
                player.message(cx, Some("you pass the ball to the gnome"))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GNOME_BALL.id())?))?;
                npcsay(cx, Some(player), n, &["run long.."]).await?;
                player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        SingleEvent::new_with(
                            cx,
                            player.get_world(cx)?,
                            Some(player),
                            nn(&config(cx)?)?.game_tick(cx)? * 8,
                            "Gnome Ball Pass Event",
                            Rc::new(GnomeNpcsAnon2 {}),
                        )?
                        .into(),
                    ),
                )?;
            }
        } else {
            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOME_BALL.id(), Some(false))? {
                player.message(cx, Some("you need the ball first"))?;
            } else {
                player.message(cx, Some("you can't make the pass from here"))?;
            }
        }
        Ok(())
    }
    pub async fn tackle_gnome_baller(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        self.load_if_not_memory(cx, player, "gnomeball_npc".to_string())?;
        // and neither does a gnome baller
        if (player.get_attribute::<i32>(cx, "gnomeball_npc", Some(-1))? == Some(0))
            || (Some(n.get_id(cx)?) != player.get_attribute::<i32>(cx, "gnomeball_npc", Some(-1))?)
        {
            player.message(cx, Some("the gnome isn't carrying the ball"))?;
        } else {
            thinkbubble(cx, Some(Item::new(cx, ItemId::GNOME_BALL.id())?))?;
            mes(cx, &["you attempt to tackle the gnome"])?;
            delay(cx, 3).await?;
            if data_conversions::random(cx, 0, 1)? == 0 {
                //successful tackles gives agility xp
                player.player_server_message(cx, MessageType::QUEST, Some("You skillfully grab the ball"))?;
                player.player_server_message(cx, MessageType::QUEST, Some("and push the gnome to the floor"))?;
                npcsay(cx, Some(player), Some(n), &["grrrr"]).await?;
                give(cx, Some(player), ItemId::GNOME_BALL.id(), 1)?;
                player.inc_exp(
                    cx,
                    skill::agility(cx)?.id(cx)?,
                    Arr::of(GnomeNpcs::TACKLING_XP).get(data_conversions::random(cx, 0, 1)?)?,
                    true,
                )?;
                player.set_attribute(cx, "gnomeball_npc", Obj::from(0))?;
                n.set_combat_timer(cx, (-player.get_config(cx)?.game_tick(cx)?) * 4)?;
            } else {
                player.player_server_message(cx, MessageType::QUEST, Some("You're pushed away by the gnome"))?;
                say(cx, Some(player), Some(n), &["ouch"]).await?;
                player.damage(
                    cx,
                    (((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? as f64) * 0.05).ceil()) as i32,
                )?;
                npcsay(cx, Some(player), Some(n), &["hee hee"]).await?;
            }
        }
        Ok(())
    }
}
impl AttackNpcTrigger for GnomeNpcs {
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)),
            n.get_id(cx)?,
        )? || data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
            n.get_id(cx)?,
        )?) || data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
            n.get_id(cx)?,
        )?) || data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)),
            n.get_id(cx)?,
        )?);
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((data_conversions::in_array(cx, Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)), n.get_id(cx)?)?
                || data_conversions::in_array(
                    cx,
                    Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
                    n.get_id(cx)?,
                )?)
                || data_conversions::in_array(
                    cx,
                    Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
                    n.get_id(cx)?,
                )?)
                || data_conversions::in_array(
                    cx,
                    Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)),
                    n.get_id(cx)?,
                )?
            {
                mes(cx, &["you can't attack this gnome"])?;
                delay(cx, 2).await?;
                mes(cx, &["that's cheating"])?;
                delay(cx, 2).await?;
            }
            Ok(())
        })
    }
}
impl OpNpcTrigger for GnomeNpcs {
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        return Ok((((((n.get_id(cx)? == GnomeNpcs::GNOME_BALLER_NORTH)
            || (n.get_id(cx)? == GnomeNpcs::GNOME_BALLER_SOUTH))
            || data_conversions::in_array(cx, Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)), n.get_id(cx)?)?)
            || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
                n.get_id(cx)?,
            )?)
            || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
                n.get_id(cx)?,
            )?)
            || data_conversions::in_array(cx, Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)), n.get_id(cx)?)?);
    }
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let baller: Option<Npc> = player.get_world(cx)?.get_npc(
                cx,
                n.get_id(cx)?,
                player.get_x(cx)? - 2,
                player.get_x(cx)? + 2,
                player.get_y(cx)? - 2,
                player.get_y(cx)? + 2,
            )?;
            if baller.is_none() {
                return Ok(());
            }
            if (n.get_id(cx)? == GnomeNpcs::GNOME_BALLER_NORTH) || (n.get_id(cx)? == GnomeNpcs::GNOME_BALLER_SOUTH) {
                if fastrsc_java::string::equals_ignore_case(&command, "pass to") {
                    GnomeNpcs::pass_to_team(cx, player, Some(n)).await?;
                }
            } else if ((data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)),
                n.get_id(cx)?,
            )? || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
                n.get_id(cx)?,
            )?) || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
                n.get_id(cx)?,
            )?) || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)),
                n.get_id(cx)?,
            )? {
                self.tackle_gnome_baller(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for GnomeNpcs {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)),
            n.get_id(cx)?,
        )? || data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
            n.get_id(cx)?,
        )?) || data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
            n.get_id(cx)?,
        )?) || data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)),
            n.get_id(cx)?,
        )?);
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((data_conversions::in_array(cx, Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)), n.get_id(cx)?)?
                || data_conversions::in_array(
                    cx,
                    Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
                    n.get_id(cx)?,
                )?)
                || data_conversions::in_array(
                    cx,
                    Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
                    n.get_id(cx)?,
                )?)
                || data_conversions::in_array(
                    cx,
                    Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)),
                    n.get_id(cx)?,
                )?
            {
                mes(cx, &["you can't attack this gnome"])?;
                delay(cx, 2).await?;
                mes(cx, &["that's cheating"])?;
                delay(cx, 2).await?;
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for GnomeNpcs {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)),
            n.get_id(cx)?,
        )? || data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
            n.get_id(cx)?,
        )?) || data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
            n.get_id(cx)?,
        )?) || data_conversions::in_array(
            cx,
            Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)),
            n.get_id(cx)?,
        )?);
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((data_conversions::in_array(cx, Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)), n.get_id(cx)?)?
                || data_conversions::in_array(
                    cx,
                    Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
                    n.get_id(cx)?,
                )?)
                || data_conversions::in_array(
                    cx,
                    Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
                    n.get_id(cx)?,
                )?)
                || data_conversions::in_array(
                    cx,
                    Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)),
                    n.get_id(cx)?,
                )?
            {
                mes(cx, &["you can't attack this gnome"])?;
                delay(cx, 2).await?;
                mes(cx, &["that's cheating"])?;
                delay(cx, 2).await?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for GnomeNpcs {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((((((n.get_id(cx)? == GnomeNpcs::CHEERLEADER) || (n.get_id(cx)? == GnomeNpcs::OFFICIAL))
            || (n.get_id(cx)? == GnomeNpcs::REFEREE))
            || data_conversions::in_array(cx, Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)), n.get_id(cx)?)?)
            || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
                n.get_id(cx)?,
            )?)
            || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
                n.get_id(cx)?,
            )?)
            || data_conversions::in_array(cx, Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)), n.get_id(cx)?)?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == GnomeNpcs::CHEERLEADER {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                npcsay(cx, Some(player), Some(n), &["hi there, how are you doing?"]).await?;
                say(cx, Some(player), Some(n), &["not bad thanks"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["i just love the big games", "all those big muscle bound gnomes running around"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["big?"]).await?;
                npcsay(cx, Some(player), Some(n), &["do you play gnome ball?"]).await?;
                let option: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["what is it?", "play! i'm a gnome ball master"],
                )
                .await?;
                //do not send over
                if option == 0 {
                    say(cx, Some(player), Some(n), &["what is it?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["like, only the greatest gnome ball game ever made!"]).await?;
                    say(cx, Some(player), Some(n), &["are there many gnome ball games"]).await?;
                    npcsay(cx, Some(player), Some(n), &["no, there's just one", "and it's the best"]).await?;
                    say(cx, Some(player), Some(n), &["ok, so how do you play?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["the attacker gets the ball and runs towards the goal net"])
                        .await?;
                    say(cx, Some(player), Some(n), &["and...?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["scores of course"]).await?;
                    say(cx, Some(player), Some(n), &["sounds easy enough"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["you'll be playing against the best defenders in the gnome ball league"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["really, are there many teams in the league?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["nope, just us!"]).await?;
                } else if option == 1 {
                    say(cx, Some(player), Some(n), &["play! i'm a gnome ball master?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["really, that's amazing, you're not even a gnome"]).await?;
                    say(cx, Some(player), Some(n), &["it does give me a height advantage"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i look forward to cheering you on"]).await?;
                    say(cx, Some(player), Some(n), &["the first goal's for you"]).await?;
                    npcsay(cx, Some(player), Some(n), &["wow!, thanks"]).await?;
                }
            } else if n.get_id(cx)? == GnomeNpcs::OFFICIAL {
                say(cx, Some(player), Some(n), &["hello there"]).await?;
                npcsay(cx, Some(player), Some(n), &["well hello adventurer, are you playing?"]).await?;
                let option: i32 =
                    multi(cx, player, Some(n), &["not at the moment", "yes, i'm just having a break"]).await?;
                if option == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["well really you shouldn't be on the pitch", "some of these games get really rough"],
                    )
                    .await?;
                    let sub_option: i32 =
                        multi(cx, player, Some(n), &["how do you play?", "it looks like a silly game anyway"]).await?;
                    if sub_option == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "it's easy, you're given a ball from the ref",
                                "the gnomes in orange are on your team",
                                "you then charge at the gnome defense and try to throw the ball..",
                                "..through the net to the goal catcher, it's a rough game but great fun",
                                "it's also a great way to improve your agility",
                            ],
                        )
                        .await?;
                    } else if option == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "gnome ball silly!, this my friend is the backbone of our community",
                                "it also happens to be a great way to stay fit and agile",
                            ],
                        )
                        .await?;
                    }
                } else if option == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "good stuff, there's nothing like chasing a pigs bladder..",
                            "..to remind one that they're alive",
                        ],
                    )
                    .await?;
                }
            } else if n.get_id(cx)? == GnomeNpcs::REFEREE {
                if !player.get_cache(cx)?.has_key(cx, Some("gnomeball"))? {
                    npcsay(cx, Some(player), Some(n), &["hi, welcome to gnome ball"]).await?;
                    say(cx, Some(player), Some(n), &["gnome ball?, how do you play?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "it's pretty simple really, you take the ball from me",
                            "charge at the gnome defense and try to throw the ball..",
                            "..through the net to the goal catcher, it's a rough game but great fun",
                            "it's also a great way to improve your agility",
                            "so do you fancy a game?",
                        ],
                    )
                    .await?;
                    let option: i32 =
                        multi(cx, player, Some(n), &["looks too dangerous for me", "ok then i'll have a go"]).await?;
                    if option == 0 {
                        npcsay(cx, Some(player), Some(n), &["you may be right, we've seen humans die on this field"])
                            .await?;
                    } else if option == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "great stuff",
                                "there are no rules to gnome ball, so it can get a bit rough",
                                "you can pass to the winger gnomes if your behind the start line",
                                "then you can make a run and they'll pass back",
                                "otherwise, if you're feeling brave you, can just charge and dodge",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["sounds easy enough"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["the main aim is to leave with no broken limbs", "i think you should be fine"],
                        )
                        .await?;
                        player.get_cache(cx)?.store(cx, Some("gnomeball"), true)?;
                        npcsay(cx, Some(player), Some(n), &["ready ...  go"]).await?;
                        mes(cx, &["the ref throws the ball into the air"])?;
                        delay(cx, 2).await?;
                        mes(cx, &["you jump up and catch it"])?;
                        delay(cx, 2).await?;
                        give(cx, Some(player), ItemId::GNOME_BALL.id(), 1)?;
                    }
                } else {
                    // player does not have ball
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOME_BALL.id(), Some(false))? {
                        self.load_if_not_memory(cx, player, "gnomeball_npc".to_string())?;
                        // and neither does a gnome baller
                        if in_array_object_objects(
                            cx,
                            Obj::from(player.get_attribute::<i32>(cx, "gnomeball_npc", Some(-1))?),
                            &[Obj::from(0)],
                        )? {
                            player.set_attribute(cx, "throwing_ball_game", Obj::from(false))?;
                            npcsay(cx, Some(player), Some(n), &["ready ...  go"]).await?;
                            mes(cx, &["the ref throws the ball into the air"])?;
                            delay(cx, 2).await?;
                            mes(cx, &["you jump up and catch it"])?;
                            delay(cx, 2).await?;
                            give(cx, Some(player), ItemId::GNOME_BALL.id(), 1)?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["the ball's still in play"]).await?;
                        }
                    } else {
                        npcsay(cx, Some(player), Some(n), &["the ball's still in play"]).await?;
                    }
                }
            } else if ((data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE_PASS)),
                n.get_id(cx)?,
            )? || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_OUTER)),
                n.get_id(cx)?,
            )?) || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE2_XP_OUTER)),
                n.get_id(cx)?,
            )?) || data_conversions::in_array(
                cx,
                Some(Arr::of(GnomeNpcs::GNOME_BALLERS_ZONE1_XP_INNER)),
                n.get_id(cx)?,
            )? {
                self.tackle_gnome_baller(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
pub struct GnomeNpcsAnon1 {}
impl BallProjectileEventHooks for GnomeNpcsAnon1 {
    fn do_spell(&self, cx: &Cx, this: BallProjectileEvent) -> Result<()> {
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeNpcs$1"
    }
}
pub struct GnomeNpcsAnon2 {}
impl SingleEventHooks for GnomeNpcsAnon2 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        nn(&this.get_owner(cx)?)?.message(cx, Some("the gnome throws you a long ball"))?;
        give(cx, this.get_owner(cx)?, ItemId::GNOME_BALL.id(), 1)?;
        nn(&this.get_owner(cx)?)?.set_attribute(cx, "throwing_ball_game", Obj::from(false))?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeNpcs$2"
    }
}
