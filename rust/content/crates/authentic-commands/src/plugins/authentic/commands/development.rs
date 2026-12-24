// Translated from fastrsc/content/plugins/authentic/commands/Development.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::appearance_id::AppearanceId;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_drops::NpcDrops;
use fastrsc_content_api::api::content::drop_table::DropTable;
use fastrsc_content_api::api::external::object_fish_def::ObjectFishDef;
use fastrsc_content_api::api::external::object_fishing_def::ObjectFishingDef;
use fastrsc_content_api::api::external::object_woodcutting_def::ObjectWoodcuttingDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::model::world::region::tile_value::TileValue;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::command_trigger::CommandTrigger;
use fastrsc_content_api::api::util::message_filter;
use fastrsc_content_api::api::util::rsc::appearance_retro_converter;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::java::lang::system;
use fastrsc_content_api::ext::java::lang::thread::Thread;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::quests::members::touristtrap::tourist_trap_mechanism::Tourist_Trap_Mechanism;
use fastrsc_content_common::plugins::authentic::skills::fishing::fishing::Fishing;
use fastrsc_content_common::plugins::authentic::skills::woodcutting::woodcutting::Woodcutting;
use fastrsc_java::format::Arg;

/// The static fields of `Development` that are no constants, one set per world.
pub struct DevelopmentStatics {
    pub logger: Field<Logger>,
    pub message_prefix: Field<Option<String>>,
    pub bad_syntax_prefix: Field<Option<String>>,
}
impl Statics for DevelopmentStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"Development".to_string())?;
        #[allow(unused_mut)]
        let mut st_message_prefix: Option<String> = None;
        #[allow(unused_mut)]
        let mut st_bad_syntax_prefix: Option<String> = None;
        Ok(DevelopmentStatics {
            logger: Field::new(st_logger),
            message_prefix: Field::new(st_message_prefix),
            bad_syntax_prefix: Field::new(st_bad_syntax_prefix),
        })
    }
}
pub struct Development {
    me: Weak<Development>,
    // The instance's, one per world, as upstream's static is one per server's class loader (PluginHandler.java:47, PluginJarLoader.java:37): a deliberate deviation (design §2, D-plugin-statics-per-world).
    pub abort_flag: Field<bool>,
}
impl Development {
    pub fn new(cx: &Cx) -> Result<Rc<Development>> {
        #[allow(unused_mut)]
        let mut this_abort_flag: bool = false;
        Ok(Rc::new_cyclic(|me| Development { me: me.clone(), abort_flag: Field::new(this_abort_flag) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Development> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn filter_test(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
        production: bool,
    ) -> Result<()> {
        if production {
            player.message(cx, Some("disabled on production; recompile with production bool false to test"))?;
            return Ok(());
        }
        if !message_filter::badwords_contains(cx, "ass")? {
            message_filter::add_bad_word(cx, "ass")?;
        }
        if !message_filter::badwords_contains(cx, "clown")? {
            message_filter::add_bad_word(cx, "clown")?;
        }
        if !message_filter::badwords_contains(cx, "suck")? {
            message_filter::add_bad_word(cx, "suck")?;
        }
        if !message_filter::badwords_contains(cx, "hell")? {
            message_filter::add_bad_word(cx, "hell")?;
        }
        if !message_filter::badwords_contains(cx, "cow")? {
            message_filter::add_bad_word(cx, "cow")?;
        }
        if !message_filter::goodwords_contains(cx, "class")? {
            message_filter::add_good_word(cx, "class")?;
        }
        if !message_filter::goodwords_contains(cx, "sucks")? {
            message_filter::add_good_word(cx, "sucks")?;
        }
        if !message_filter::goodwords_contains(cx, "hello")? {
            message_filter::add_good_word(cx, "hello")?;
        }
        if !message_filter::goodwords_contains(cx, "one")? {
            message_filter::add_good_word(cx, "one")?;
        }
        let test_strings: Arr<String> = arr![
            "Hello".to_string(),
            "Hey there Hello!".to_string(),
            "Sucks to be y0u, clown".to_string(),
            "Class clown".to_string(),
            "Runescape Classic".to_string(),
            "Runescape classic".to_string(),
            "(()vv".to_string(),
            "( ()v v".to_string(),
            "( () ___ vv".to_string(),
            "Holy (0vv".to_string(),
            "c 0 w".to_string(),
            "( 0 w".to_string(),
            "pre c 0 w cw0 co vv post".to_string(),
            "Holy hell".to_string(),
            "I am a (ow irl".to_string(),
            "H.O.L.Y. C.O.W!".to_string(),
            "H.O.L.Y. (!0!W!".to_string(),
            "cow c o w c o w c co c co w ass COW coassw hello hell clown (0w ( 0 w yeah".to_string(),
            "c@ran@ow".to_string(),
            "@ran@".to_string(),
            "@cow@".to_string(),
            "you are a @cow@".to_string(),
            "Hi everyone, how is everyone doing?".to_string(),
            "one one hell hello one one cow class sucks class hello".to_string(),
        ];
        for test_string in test_strings.to_vec() {
            player.player_server_message(cx, MessageType::QUEST, Some(&format!("@red@{}", test_string)))?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("@gre@{}", message_filter::filter(cx, Some(player), &test_string, "filtertest")?)),
            )?;
            delay_none(cx).await?;
        }
        Ok(())
    }
    pub fn server_stats(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if player.get_config(cx)?.want_discord_monitoring_updates(cx)? {
            nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?.monitoring_send_server_behind(
                cx,
                &format!(
                    "Profiling information requested by **{}** for world **{}**:\n\n{}",
                    player.get_username(cx)?,
                    jstr(&player.get_world(cx)?.get_server(cx)?.get_name(cx)?),
                    player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_game_event_handler(cx)?
                        .build_profiling_debug_information(cx, false)?
                ),
                false,
            )?;
        }
        action_sender::send_box(
            cx,
            Some(player),
            &player
                .get_world(cx)?
                .get_server(cx)?
                .get_game_event_handler(cx)?
                .build_profiling_debug_information(cx, true)?,
            true,
        )?;
        Ok(())
    }
    pub fn show_boundaries(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        let mut boundaries_in_a_row: i32 = player.get_client_limitations(cx)?.max_boundary_id(cx)?;
        if args.len() >= 1 {
            let caught1: Result<()> = (|| -> Result<()> {
                let candidate_boundaries_in_a_row: i32 = text::parse_int(&nn(&args.get(0)?)?)?;
                if candidate_boundaries_in_a_row > 0 {
                    boundaries_in_a_row = candidate_boundaries_in_a_row;
                }
                Ok(())
            })();
            if let Err(ex) = caught1 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (boundaries in a row) (limit) (spacing)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut limit: i32 = player.get_client_limitations(cx)?.max_boundary_id(cx)?;
        if args.len() >= 2 {
            let caught2: Result<()> = (|| -> Result<()> {
                let candidate_limit: i32 = text::parse_int(&nn(&args.get(1)?)?)?;
                limit = candidate_limit.min(player.get_client_limitations(cx)?.max_boundary_id(cx)?);
                Ok(())
            })();
            if let Err(ex) = caught2 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (boundaries in a row) (limit) (spacing)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut spacing: i32 = 2;
        if args.len() >= 3 {
            let caught3: Result<()> = (|| -> Result<()> {
                let candidate_spacing: i32 = text::parse_int(&nn(&args.get(2)?)?)?;
                if candidate_spacing > 0 {
                    spacing = candidate_spacing;
                }
                Ok(())
            })();
            if let Err(ex) = caught3 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (boundaries in a row) (limit) (spacing)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut id: i32 = 0;
        {
            let mut y: i32 = player.get_y(cx)?;
            while id < limit {
                {
                    let mut x: i32 = player.get_x(cx)?;
                    while (x < (boundaries_in_a_row + player.get_x(cx)?)) && (id < limit) {
                        let new_object: GameObject = GameObject::new(
                            cx,
                            player.get_world(cx)?,
                            Some(point::location(cx, x, y)?),
                            {
                                let old = id;
                                id += 1;
                                old
                            },
                            0,
                            1,
                        )?;
                        player.get_world(cx)?.register_game_object(cx, Some(new_object))?;
                        x += 1;
                    }
                }
                y += spacing;
            }
        }
        Ok(())
    }
    pub fn show_scenery(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        let mut scenery_in_a_row: i32 = player.get_client_limitations(cx)?.max_scenery_id(cx)?;
        if args.len() >= 1 {
            let caught4: Result<()> = (|| -> Result<()> {
                let candidate_boundaries_in_a_row: i32 = text::parse_int(&nn(&args.get(0)?)?)?;
                if candidate_boundaries_in_a_row > 0 {
                    scenery_in_a_row = candidate_boundaries_in_a_row;
                }
                Ok(())
            })();
            if let Err(ex) = caught4 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (scenery in a row) (limit) (spacing)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut limit: i32 = player.get_client_limitations(cx)?.max_scenery_id(cx)?;
        if args.len() >= 2 {
            let caught5: Result<()> = (|| -> Result<()> {
                let candidate_limit: i32 = text::parse_int(&nn(&args.get(1)?)?)?;
                limit = candidate_limit.min(player.get_client_limitations(cx)?.max_scenery_id(cx)?);
                Ok(())
            })();
            if let Err(ex) = caught5 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (scenery in a row) (limit) (spacing)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut spacing: i32 = 2;
        if args.len() >= 3 {
            let caught6: Result<()> = (|| -> Result<()> {
                let candidate_spacing: i32 = text::parse_int(&nn(&args.get(2)?)?)?;
                if candidate_spacing > 0 {
                    spacing = candidate_spacing;
                }
                Ok(())
            })();
            if let Err(ex) = caught6 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (scenery in a row) (limit) (spacing)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut id: i32 = 0;
        {
            let mut y: i32 = player.get_y(cx)?;
            while id < limit {
                {
                    let mut x: i32 = player.get_x(cx)?;
                    while (x < ((scenery_in_a_row * spacing) + player.get_x(cx)?)) && (id < limit) {
                        let new_object: GameObject = GameObject::new(
                            cx,
                            player.get_world(cx)?,
                            Some(point::location(cx, x, y)?),
                            {
                                let old = id;
                                id += 1;
                                old
                            },
                            0,
                            0,
                        )?;
                        player.get_world(cx)?.register_game_object(cx, Some(new_object))?;
                        x += spacing;
                    }
                }
                y += spacing;
            }
        }
        Ok(())
    }
    pub fn dump_appearance(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        {
            let mut i: i32 = 0;
            while i < player.get_settings(cx)?.get_appearance(cx)?.get_sprites(cx)?.len() {
                mes(
                    cx,
                    &[format!("{}: {}", i, player.get_settings(cx)?.get_appearance(cx)?.get_sprites(cx)?.get(i)?)
                        .as_str()],
                )?;
                i += 1;
            }
        }
        mes(
            cx,
            &[format!("Top color: {}", player.get_settings(cx)?.get_appearance(cx)?.get_top_colour(cx)?).as_str()],
        )?;
        mes(
            cx,
            &[format!("Trouser color: {}", player.get_settings(cx)?.get_appearance(cx)?.get_trouser_colour(cx)?)
                .as_str()],
        )?;
        Ok(())
    }
    pub fn create_npc(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if (args.len() < 2) || (args.len() == 3) {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id] [radius] (x) (y)",
                    jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = -1;
        let caught7: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught7 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id] [radius] (x) (y)",
                        jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut radius: i32 = -1;
        let caught8: Result<()> = (|| -> Result<()> {
            radius = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught8 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id] [radius] (x) (y)",
                        jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut x: i32 = -1;
        let mut y: i32 = -1;
        if args.len() >= 4 {
            let caught9: Result<()> = (|| -> Result<()> {
                x = text::parse_int(&nn(&args.get(2)?)?)?;
                y = text::parse_int(&nn(&args.get(3)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught9 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] [radius] (x) (y)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            x = player.get_x(cx)?;
            y = player.get_y(cx)?;
        }
        if !player.get_world(cx)?.within_world(cx, x, y)? {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid coordinates",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let npc_loc: Point = Point::new(cx, x, y)?;
        let n: Npc = Npc::new_world_i32_i32_i32_i32_i32_i32_i32(
            cx,
            player.get_world(cx)?,
            id,
            x,
            y,
            x - radius,
            x + radius,
            y - radius,
            y + radius,
        )?;
        if player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, id)?.is_none() {
            player.message(
                cx,
                Some(&format!("{}Invalid npc id", jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        player.get_world(cx)?.register_npc(cx, n)?;
        n.set_should_respawn(cx, true)?;
        player.message(
            cx,
            Some(&format!(
                "{}Added NPC: {} at {} with radius {}",
                jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                jstr(&nn(&n.get_def(cx)?)?.get_name(cx)?),
                npc_loc.to_java_string(cx)?,
                radius
            )),
        )?;
        Ok(())
    }
    pub fn remove_npc(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc_instance_id]",
                    jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = -1;
        let caught10: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught10 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc_instance_id]",
                        jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let npc: Option<Npc> = player.get_world(cx)?.get_npc_i32(cx, id)?;
        if npc.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid npc instance id",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "{}Removed NPC: {} with instance ID {}",
                jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                jstr(&nn(&nn(&npc)?.get_def(cx)?)?.get_name(cx)?),
                id
            )),
        )?;
        player.get_world(cx)?.unregister_npc(cx, npc)?;
        Ok(())
    }
    pub fn create_object(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if (args.len() < 1) || (args.len() == 2) {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id] (x) (y)",
                    jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = -1;
        let caught11: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught11 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id] (x) (y)",
                        jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut x: i32 = -1;
        let mut y: i32 = -1;
        if args.len() >= 3 {
            let caught12: Result<()> = (|| -> Result<()> {
                x = text::parse_int(&nn(&args.get(1)?)?)?;
                y = text::parse_int(&nn(&args.get(2)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught12 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] (x) (y)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            x = player.get_x(cx)?;
            y = player.get_y(cx)?;
        }
        if !player.get_world(cx)?.within_world(cx, x, y)? {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid coordinates",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let object_loc: Point = point::location(cx, x, y)?;
        let object: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, Some(object_loc))?;
        if object.is_some() && (nn(&object)?.get_type(cx)? != 1) {
            player.message(
                cx,
                Some(&format!(
                    "There is already scenery in that spot: {}",
                    jstr(&nn(&nn(&object)?.get_game_object_def(cx)?)?.get_name(cx)?)
                )),
            )?;
            return Ok(());
        }
        if player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_game_object_def(cx, id)?.is_none() {
            player.message(
                cx,
                Some(&format!("{}Invalid scenery id", jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        let new_object: GameObject =
            GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, x, y)?), id, 0, 0)?;
        player.get_world(cx)?.register_game_object(cx, Some(new_object))?;
        player.message(
            cx,
            Some(&format!(
                "{}Added scenery: {} with ID {} at {}",
                jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                jstr(&nn(&new_object.get_game_object_def(cx)?)?.get_name(cx)?),
                new_object.get_id(cx)?,
                match new_object.get_location(cx)? {
                    Some(x) => x.to_java_string(cx)?,
                    None => "null".to_string(),
                }
            )),
        )?;
        Ok(())
    }
    pub fn create_wall_object(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if (args.len() < 1) || (args.len() == 3) {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id] (dir) (x) (y)",
                    jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = -1;
        let caught13: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught13 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id] (dir) (x) (y)",
                        jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut dir: i32 = 0;
        if args.len() >= 2 {
            let caught14: Result<()> = (|| -> Result<()> {
                dir = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught14 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] (dir) (x) (y)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut x: i32 = -1;
        let mut y: i32 = -1;
        if args.len() >= 4 {
            let caught15: Result<()> = (|| -> Result<()> {
                x = text::parse_int(&nn(&args.get(2)?)?)?;
                y = text::parse_int(&nn(&args.get(3)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught15 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] (dir) (x) (y)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            x = player.get_x(cx)?;
            y = player.get_y(cx)?;
        }
        if !player.get_world(cx)?.within_world(cx, x, y)? {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid coordinates",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let object_loc: Point = point::location(cx, x, y)?;
        let object: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, Some(object_loc))?;
        if object.is_some() && (nn(&object)?.get_type(cx)? == 1) {
            player.message(
                cx,
                Some(&format!(
                    "There is already a boundary in that spot: {}",
                    jstr(&nn(&nn(&object)?.get_game_object_def(cx)?)?.get_name(cx)?)
                )),
            )?;
            return Ok(());
        }
        /* TODO: check boundary id is within bounds properly per server & not per client
        if (player.getWorld().getServer().getEntityHandler().getGameObjectDef(id) == null) {
            player.message(messagePrefix + "Invalid scenery id");
            return;
        }*/
        if id > player.get_client_limitations(cx)?.max_boundary_id(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid boundary id",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let new_object: GameObject =
            GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, x, y)?), id, dir, 1)?;
        player.get_world(cx)?.register_game_object(cx, Some(new_object))?;
        player.message(
            cx,
            Some(&format!(
                "{}Added boundary: {} with ID {} at {}",
                jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                jstr(&nn(&new_object.get_game_object_def(cx)?)?.get_name(cx)?),
                new_object.get_id(cx)?,
                match new_object.get_location(cx)? {
                    Some(x) => x.to_java_string(cx)?,
                    None => "null".to_string(),
                }
            )),
        )?;
        Ok(())
    }
    pub fn remove_object(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() == 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (x) (y)",
                    jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut x: i32 = -1;
        if args.len() >= 1 {
            let caught16: Result<()> = (|| -> Result<()> {
                x = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught16 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (x) (y)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            x = player.get_x(cx)?;
        }
        let mut y: i32 = -1;
        if args.len() >= 2 {
            let caught17: Result<()> = (|| -> Result<()> {
                y = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught17 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (x) (y)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            y = player.get_y(cx)?;
        }
        if !player.get_world(cx)?.within_world(cx, x, y)? {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid coordinates",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let object_location: Point = point::location(cx, x, y)?;
        let object: Option<GameObject> =
            nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, Some(object_location))?;
        if object.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}There is no scenery at coordinates {}",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                    object_location.to_java_string(cx)?
                )),
            )?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "{}Removed scenery: {} with ID {}",
                jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                jstr(&nn(&nn(&object)?.get_game_object_def(cx)?)?.get_name(cx)?),
                nn(&object)?.get_id(cx)?
            )),
        )?;
        player.get_world(cx)?.unregister_game_object(cx, object)?;
        Ok(())
    }
    pub async fn cycle_scenery(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        // render player invisible
        for i in 0..12 {
            player.update_worn_items_i32_i32(cx, i, 0)?;
        }
        player.toggle_deny_all_logout_requests(cx)?;
        player.message(cx, Some("Now displaying all scenery in RSC in 5 second intervals."))?;
        let mut max_scenery: i32 = 0;
        if player.get_config(cx)?.restrict_scenery_id(cx)? >= 0 {
            max_scenery = player
                .get_client_limitations(cx)?
                .max_scenery_id(cx)?
                .min(player.get_config(cx)?.restrict_scenery_id(cx)?);
        } else {
            max_scenery = player.get_client_limitations(cx)?.max_scenery_id(cx)?;
        }
        {
            let mut id: i32 = 0;
            while id <= max_scenery {
                let object: Option<GameObject> =
                    nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, player.get_location(cx)?)?;
                if object.is_some() {
                    player.get_world(cx)?.unregister_game_object(cx, object)?;
                }
                let new_object: GameObject =
                    GameObject::new(cx, player.get_world(cx)?, player.get_location(cx)?, id, 0, 0)?;
                player.get_world(cx)?.register_game_object(cx, Some(new_object))?;
                player.message(cx, Some(&format!("scenery id: {}", id)))?;
                delay(cx, 8).await?;
                if self.abort_flag.get() {
                    player.message(cx, Some("Aborting cycle!"))?;
                    self.abort_flag.set(false);
                    return Ok(());
                }
                id += 1;
            }
        }
        player.message(cx, Some("That is all of the scenery in RSC!"))?;
        player.message(
            cx,
            Some(&format!(
                "If you'd like to see it lit from a different angle, I'd suggest editing map tile {}",
                nn(&player.get_location(cx)?)?.point_to_jagex_point(cx)?
            )),
        )?;
        player.message(cx, Some("Then play this same replay again."))?;
        delay(cx, 8).await?;
        player.toggle_deny_all_logout_requests(cx)?;
        Ok(())
    }
    pub async fn cycle_clothing(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        // render player invisible
        for i in 0..12 {
            player.update_worn_items_i32_i32(cx, i, 0)?;
        }
        player.toggle_deny_all_logout_requests(cx)?;
        let is_retro_client: bool =
            player.is_using38_compatible_client(cx)? || player.is_using39_compatible_client(cx)?;
        // A delay missing or no number ends the command, a deliberate deviation (design §2, U80).
        let mut delay_len: i32 = 0;
        let caught18: Result<()> = async {
            delay_len = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        }
        .await;
        if let Err(e) = caught18 {
            if e.is(Throwable::ArrayIndexOutOfBoundsException) || e.is(Throwable::NumberFormatException) {
                return Ok(());
            } else {
                return Err(e);
            }
        }
        player.message(cx, Some("Now displaying all animations in RSC in 5 second intervals."))?;
        {
            let mut id: i32 = 0;
            while id <= player.get_client_limitations(cx)?.max_animation_id(cx)? {
                player.message(
                    cx,
                    Some(&format!(
                        "animation id: {}",
                        (if is_retro_client { appearance_retro_converter::convert(cx, id)? } else { id })
                    )),
                )?;
                player.update_worn_items_i32_i32(cx, AppearanceId::SLOT_BODY, id)?;
                delay(cx, delay_len).await?;
                if self.abort_flag.get() {
                    player.message(cx, Some("Aborting cycle!"))?;
                    self.abort_flag.set(false);
                    return Ok(());
                }
                id += 1;
            }
        }
        player.message(cx, Some("That is all of the animations in RSC!"))?;
        delay(cx, 8).await?;
        player.toggle_deny_all_logout_requests(cx)?;
        Ok(())
    }
    pub fn set_abort_flag(&self, cx: &Cx) -> Result<()> {
        self.abort_flag.set(true);
        Ok(())
    }
    pub fn rotate_object(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() == 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (x) (y) (direction)",
                    jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut x: i32 = -1;
        if args.len() >= 1 {
            let caught19: Result<()> = (|| -> Result<()> {
                x = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught19 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (x) (y) (direction)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            x = player.get_x(cx)?;
        }
        let mut y: i32 = -1;
        if args.len() >= 2 {
            let caught20: Result<()> = (|| -> Result<()> {
                y = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught20 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (x) (y) (direction)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            y = player.get_y(cx)?;
        }
        if !player.get_world(cx)?.get_server(cx)?.get_config(cx)?.want_custom_landscape(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}@red@Warning: @dre@This function will only work for inauthentic clients!",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get())
                )),
            )?;
            player.message(
                cx,
                Some("@dre@It is not possible to dynamically rotate scenery under any authentic protocol of RSC."),
            )?;
        }
        if !player.get_world(cx)?.within_world(cx, x, y)? {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid coordinates",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let object_location: Point = point::location(cx, x, y)?;
        let object: Option<GameObject> =
            nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, Some(object_location))?;
        if object.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}There is no object at coordinates {}",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                    object_location.to_java_string(cx)?
                )),
            )?;
            return Ok(());
        }
        let mut direction: i32 = -1;
        if args.len() >= 3 {
            let caught21: Result<()> = (|| -> Result<()> {
                direction = text::parse_int(&nn(&args.get(2)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught21 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (x) (y) (direction)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            direction = nn(&object)?.get_direction(cx)? + 1;
        }
        direction %= 8;
        direction = direction.wrapping_abs();
        player.get_world(cx)?.unregister_game_object(cx, object)?;
        let new_object: GameObject = GameObject::new(
            cx,
            player.get_world(cx)?,
            Some(point::location(cx, x, y)?),
            nn(&object)?.get_id(cx)?,
            direction,
            nn(&object)?.get_type(cx)?,
        )?;
        player.get_world(cx)?.register_game_object(cx, Some(new_object))?;
        player.message(
            cx,
            Some(&format!(
                "{}Rotated object: {} to rotation {} with instance ID {} at {}",
                jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                jstr(&nn(&new_object.get_game_object_def(cx)?)?.get_name(cx)?),
                new_object.get_direction(cx)?,
                new_object.get_id(cx)?,
                match new_object.get_location(cx)? {
                    Some(x) => x.to_java_string(cx)?,
                    None => "null".to_string(),
                }
            )),
        )?;
        Ok(())
    }
    pub fn tile_information(&self, cx: &Cx, player: Player) -> Result<()> {
        let tv: Option<TileValue> = player.get_world(cx)?.get_tile_point(cx, player.get_location(cx)?)?;
        player.message(
            cx,
            Some(&format!(
                "{}traversal: {}, vertVal:{}, horiz: {}, diagVal: {}, projectile: {}",
                jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                nn(&tv)?.traversal_mask(cx)?,
                ((nn(&tv)?.vertical_wall_val(cx)? as i32) & (0xff_u32 as i32)),
                ((nn(&tv)?.horizontal_wall_val(cx)? as i32) & (0xff_u32 as i32)),
                ((nn(&tv)?.diag_wall_val(cx)? as i32) & (0xff_u32 as i32)),
                nn(&tv)?.projectile_allowed(cx)?
            )),
        )?;
        player
            .message(cx, Some(&format!("originalProjectileAllowed: {}", nn(&tv)?.original_projectile_allowed(cx)?)))?;
        Ok(())
    }
    pub fn region_information(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut debug_players: bool = false;
        if args.len() >= 1 {
            let caught22: Result<()> = (|| -> Result<()> {
                debug_players = data_conversions::parse_boolean(cx, args.get(0)?.as_deref())?;
                Ok(())
            })();
            if let Err(e) = caught22 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (debug_players) (debug_npcs) (debug_items) (debug_objects)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            debug_players = true;
        }
        let mut debug_npcs: bool = false;
        if args.len() >= 2 {
            let caught23: Result<()> = (|| -> Result<()> {
                debug_npcs = data_conversions::parse_boolean(cx, args.get(1)?.as_deref())?;
                Ok(())
            })();
            if let Err(e) = caught23 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (debug_players) (debug_npcs) (debug_items) (debug_objects)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            debug_npcs = true;
        }
        let mut debug_items: bool = false;
        if args.len() >= 3 {
            let caught24: Result<()> = (|| -> Result<()> {
                debug_items = data_conversions::parse_boolean(cx, args.get(2)?.as_deref())?;
                Ok(())
            })();
            if let Err(e) = caught24 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (debug_players) (debug_npcs) (debug_items) (debug_objects)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            debug_items = true;
        }
        let mut debug_objects: bool = false;
        // Four arguments, as the three before test theirs, a deliberate deviation (design §2, U80).
        if args.len() >= 4 {
            let caught25: Result<()> = (|| -> Result<()> {
                debug_objects = data_conversions::parse_boolean(cx, args.get(3)?.as_deref())?;
                Ok(())
            })();
            if let Err(e) = caught25 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (debug_players) (debug_npcs) (debug_items) (debug_objects)",
                            jstr(&cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            debug_objects = true;
        }
        action_sender::send_box(
            cx,
            Some(player),
            &text::replace_all(
                &player.get_region(cx)?.to_string(cx, debug_players, debug_npcs, debug_items, debug_objects)?,
                "\n",
                "%",
            )?,
            true,
        )?;
        Ok(())
    }
    pub fn current_coordinates(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let mut target_player: Option<Player> = None;
        if args.len() > 0 {
            target_player = player
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        } else {
            player.tell_coordinates(cx)?;
            return Ok(());
        }
        if target_player.is_some() {
            player.message(
                cx,
                Some(&format!(
                    "{}{} is at: {}",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_staff_name(cx)?,
                    match nn(&target_player)?.get_location(cx)? {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    }
                )),
            )?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<DevelopmentStatics>()?.message_prefix.get())
                )),
            )?;
        }
        Ok(())
    }
    pub fn test_npc_drops(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        let t: Thread = Thread::new(cx, DropTest::new(cx, player, args.clone())?)?;
        t.start(cx)?;
        Ok(())
    }
    pub fn fishing_rate(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            mes(cx, &["::fishingrate [fishing spot name (see Development.java)] [level] (trials)"])?;
            return Ok(());
        }
        let spot_name: Option<String> = args.get(0)?;
        // A level or trials that is no number ends the command, a deliberate deviation (design §2, U80).
        let mut level: i32 = 0;
        let mut trials: i32 = 10000;
        let caught26: Result<()> = (|| -> Result<()> {
            level = text::parse_int(&nn(&args.get(1)?)?)?;
            if args.len() == 3 {
                trials = text::parse_int(&nn(&args.get(2)?)?)?;
            }
            Ok(())
        })();
        if let Err(e) = caught26 {
            if e.is(Throwable::NumberFormatException) {
                return Ok(());
            } else {
                return Err(e);
            }
        }
        if nn(&spot_name)? == "bigNet" {
            self.big_net_fishing_rate(cx, level, trials, player)?;
            return Ok(());
        }
        let fishing_defs: Map<String, ObjectFishingDef> = Map::hash();
        fishing_defs.put(
            "pike".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 192, 1)?)?,
        );
        fishing_defs.put(
            "troutSalmon".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 192, 0)?)?,
        );
        fishing_defs.put(
            "sardineHerring".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 193, 1)?)?,
        );
        fishing_defs.put(
            "shrimpAnchovies".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 193, 0)?)?,
        );
        fishing_defs.put(
            "lobster".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 194, 1)?)?,
        );
        fishing_defs.put(
            "tunaSwordfish".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 194, 0)?)?,
        );
        fishing_defs.put(
            "shark".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 261, 1)?)?,
        );
        fishing_defs.put(
            "bigNet".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 261, 0)?)?,
        );
        fishing_defs.put(
            "tunaSwordfish2".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 376, 1)?)?,
        );
        fishing_defs.put(
            "lobster2".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 376, 0)?)?,
        );
        fishing_defs.put(
            "tutShrimp".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 493, 0)?)?,
        );
        fishing_defs.put(
            "lobster3".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 557, 1)?)?,
        );
        fishing_defs.put(
            "tunaSwordfish3".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 557, 0)?)?,
        );
        fishing_defs.put(
            "lavaeel".to_string(),
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 271, 0)?)?,
        );
        // An unknown spot ends the command, a deliberate deviation (design §2, U80).
        if fishing_defs.get(&nn(&args.get(0)?)?).is_none() {
            return Ok(());
        }
        let results: Map<i32, i32> = Map::hash();
        {
            let mut i: i32 = 0;
            while i < trials {
                let fish: Option<ObjectFishDef> = nn(&fishing_defs.get(&nn(&args.get(0)?)?))?
                    .fishing_attempt_result(cx, text::parse_int(&nn(&args.get(1)?)?)?)?;
                let mut result: i32 = -1;
                if fish.is_some() {
                    result = nn(&fish)?.get_id(cx)?;
                }
                if results.get(&result).is_some() {
                    results.put(result, nn(&results.get(&result))? + 1);
                } else {
                    results.put(result, 1);
                }
                i += 1;
            }
        }
        mes(cx, &[format!("@whi@At level @gre@{}@whi@ in @gre@{}@whi@ attempts:", level, trials).as_str()])?;
        for key in results.keys() {
            mes(cx, &[format!("@whi@We got @gre@{}@whi@ of id @mag@{}", jstr(results.get(&key)), key).as_str()])?;
        }
        Ok(())
    }
    pub fn big_net_fishing_rate(&self, cx: &Cx, level: i32, trials: i32, player: Player) -> Result<()> {
        let fishy: Rc<Fishing> = Fishing::new(cx)?;
        fishy.test_big_net_fishing(cx, level, trials, player)?;
        Ok(())
    }
    // test combat style desync
    pub fn set_combat_style(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if args.len() == 0 {
            player.set_combat_style(cx, fastrsc_content_api::api::constants::skills::CONTROLLED_MODE)?;
        }
        if args.len() == 1 {
            let caught27: Result<()> = (|| -> Result<()> {
                let proposed_style: i32 = text::parse_int(&nn(&args.get(0)?)?)?;
                player.set_combat_style(cx, proposed_style)?;
                Ok(())
            })();
            if let Err(e) = caught27 {
                if e.is(Throwable::Exception) {
                } else {
                    return Err(e);
                }
            }
        }
        Ok(())
    }
    pub fn proto_dart_tips_test(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            mes(cx, &["::protodarts [level] (trials)"])?;
            return Ok(());
        }
        // A level or trials that is no number ends the command, a deliberate deviation (design §2, U80).
        let mut level: i32 = 0;
        let mut trials: i32 = 10000;
        let caught28: Result<()> = (|| -> Result<()> {
            level = text::parse_int(&nn(&args.get(0)?)?)?;
            if args.len() == 2 {
                trials = text::parse_int(&nn(&args.get(1)?)?)?;
            }
            Ok(())
        })();
        if let Err(e) = caught28 {
            if e.is(Throwable::NumberFormatException) {
                return Ok(());
            } else {
                return Err(e);
            }
        }
        let mut fletch_successes: i32 = 0;
        let mut smith_successes: i32 = 0;
        {
            let mut i: i32 = 0;
            while i < trials {
                if Tourist_Trap_Mechanism::proto_dart_fletch_successful(cx, level)? {
                    fletch_successes += 1;
                }
                if Tourist_Trap_Mechanism::proto_dart_smith_successful(cx, level)? {
                    smith_successes += 1;
                }
                i += 1;
            }
        }
        mes(cx, &[format!("@whi@At level @mag@{}@whi@:", level).as_str()])?;
        mes(
            cx,
            &[format!(
                "@gre@{}@whi@ fletching successes, @lre@{}@whi@ failures.",
                fletch_successes,
                (trials - fletch_successes)
            )
            .as_str()],
        )?;
        mes(
            cx,
            &[format!(
                "@gre@{}@whi@ smithing successes, @lre@{}@whi@ failures.",
                smith_successes,
                (trials - smith_successes)
            )
            .as_str()],
        )?;
        Ok(())
    }
    pub fn log_rate(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        // parse input
        if args.len() < 3 {
            mes(cx, &["::lograte [log name] [level] [axe name] (trials)"])?;
            return Ok(());
        }
        let log_name: Option<String> = args.get(0)?;
        // A level or trials that is no number ends the command, a deliberate deviation (design §2, U80).
        let mut level: i32 = 0;
        let axe: Option<String> = args.get(2)?;
        let mut trials: i32 = 10000;
        let caught29: Result<()> = (|| -> Result<()> {
            level = text::parse_int(&nn(&args.get(1)?)?)?;
            if args.len() == 4 {
                trials = text::parse_int(&nn(&args.get(3)?)?)?;
            }
            Ok(())
        })();
        if let Err(e) = caught29 {
            if e.is(Throwable::NumberFormatException) {
                return Ok(());
            } else {
                return Err(e);
            }
        }
        // translate log name to ObjectWoodcuttingDef
        let mut tree_id: i32 = -1;
        if fastrsc_java::string::equals_ignore_case(&nn(&log_name)?, "normal") {
            tree_id = 0; // 1 & 70 are identical
        } else if fastrsc_java::string::equals_ignore_case(&nn(&log_name)?, "oak") {
            tree_id = 306;
        } else if fastrsc_java::string::equals_ignore_case(&nn(&log_name)?, "willow") {
            tree_id = 307;
        } else if fastrsc_java::string::equals_ignore_case(&nn(&log_name)?, "maple") {
            tree_id = 308;
        } else if fastrsc_java::string::equals_ignore_case(&nn(&log_name)?, "yew") {
            tree_id = 309;
        } else if fastrsc_java::string::equals_ignore_case(&nn(&log_name)?, "magic") {
            tree_id = 310;
        } else {
            mes(cx, &["invalid tree type specified"])?;
            return Ok(());
        }
        let def: Option<ObjectWoodcuttingDef> =
            player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_woodcutting_def(cx, tree_id)?;
        // translate axe name to axeid
        let mut axe_id: i32 = -1;
        if fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "bronze") {
            axe_id = ItemId::BRONZE_AXE.id();
        } else if fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "iron") {
            axe_id = ItemId::IRON_AXE.id();
        } else if fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "steel") {
            axe_id = ItemId::STEEL_AXE.id();
        } else if fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "black") {
            axe_id = ItemId::BLACK_AXE.id();
        } else if fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "mithril") {
            axe_id = ItemId::MITHRIL_AXE.id();
        } else if (fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "adamantite")
            || fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "addy"))
            || fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "adamant")
        {
            axe_id = ItemId::ADAMANTITE_AXE.id();
        } else if fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "rune") {
            axe_id = ItemId::RUNE_AXE.id();
        } else if fastrsc_java::string::equals_ignore_case(&nn(&axe)?, "dragon") {
            axe_id = ItemId::DRAGON_WOODCUTTING_AXE.id();
        }
        let mut logs: i32 = 0;
        {
            let mut i: i32 = 0;
            while i < trials {
                let woody: Rc<Woodcutting> = Woodcutting::new(cx)?;
                if woody.get_log(cx, def, level, axe_id)? {
                    logs += 1;
                }
                i += 1;
            }
        }
        mes(cx, &[format!("@whi@At level @mag@{}@whi@ woodcut:", level).as_str()])?;
        mes(
            cx,
            &[format!(
                "@gre@{} @whi@{} logs were received in @lre@{}@whi@ attempts with the @cya@{} axe",
                logs,
                jstr(&log_name),
                trials,
                jstr(&axe)
            )
            .as_str()],
        )?;
        Ok(())
    }
    pub fn points(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if args.len() == 0 {
            player.message(cx, Some(&format!("You have {} points.", player.get_open_pk_points(cx)?)))?;
        } else {
            // Points that are no number end the command, a deliberate deviation (design §2, U80).
            let mut points: i64 = 0;
            let caught30: Result<()> = (|| -> Result<()> {
                points = text::parse_long(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught30 {
                if e.is(Throwable::NumberFormatException) {
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            player.message(cx, Some(&format!("Setting points to {}", points)))?;
            player.set_open_pk_points(cx, points)?;
        }
        Ok(())
    }
    pub fn play_sound(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if args.len() == 1 {
            action_sender::send_sound(cx, player, args.get(0)?.as_deref())?;
        }
        Ok(())
    }
}
impl CommandTrigger for Development {
    fn block_command(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<bool> {
        return Ok(player.is_dev(cx)?);
    }
    /// Template for ::dev commands
    /// Development usable commands in general
    fn on_command<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if cx.statics::<DevelopmentStatics>()?.message_prefix.get().is_none() {
                cx.statics::<DevelopmentStatics>()?.message_prefix.set(nn(&config(cx)?)?.message_prefix(cx)?);
            }
            if cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.get().is_none() {
                cx.statics::<DevelopmentStatics>()?.bad_syntax_prefix.set(nn(&config(cx)?)?.bad_syntax_prefix(cx)?);
            }
            if ((fastrsc_java::string::equals_ignore_case(&command, "radiusnpc")
                || fastrsc_java::string::equals_ignore_case(&command, "createnpc"))
                || fastrsc_java::string::equals_ignore_case(&command, "cnpc"))
                || fastrsc_java::string::equals_ignore_case(&command, "cpc")
            {
                self.create_npc(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "rpc")
                || fastrsc_java::string::equals_ignore_case(&command, "rnpc"))
                || fastrsc_java::string::equals_ignore_case(&command, "removenpc")
            {
                self.remove_npc(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "removeobject")
                || fastrsc_java::string::equals_ignore_case(&command, "robject"))
                || fastrsc_java::string::equals_ignore_case(&command, "removescenery"))
                || fastrsc_java::string::equals_ignore_case(&command, "rscenery")
            {
                self.remove_object(cx, player, command.clone(), args.clone())?;
            } else if ((((((fastrsc_java::string::equals_ignore_case(&command, "createobject")
                || fastrsc_java::string::equals_ignore_case(&command, "cobject"))
                || fastrsc_java::string::equals_ignore_case(&command, "addobject"))
                || fastrsc_java::string::equals_ignore_case(&command, "aobject"))
                || fastrsc_java::string::equals_ignore_case(&command, "createscenery"))
                || fastrsc_java::string::equals_ignore_case(&command, "cscenery"))
                || fastrsc_java::string::equals_ignore_case(&command, "addscenery"))
                || fastrsc_java::string::equals_ignore_case(&command, "ascenery")
            {
                self.create_object(cx, player, command.clone(), args.clone())?;
            } else if ((((((fastrsc_java::string::equals_ignore_case(&command, "createwallobject")
                || fastrsc_java::string::equals_ignore_case(&command, "cwallobject"))
                || fastrsc_java::string::equals_ignore_case(&command, "addwallobject"))
                || fastrsc_java::string::equals_ignore_case(&command, "awallobject"))
                || fastrsc_java::string::equals_ignore_case(&command, "createboundary"))
                || fastrsc_java::string::equals_ignore_case(&command, "cboundary"))
                || fastrsc_java::string::equals_ignore_case(&command, "addboundary"))
                || fastrsc_java::string::equals_ignore_case(&command, "aboundary")
            {
                self.create_wall_object(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "rotateobject")
                || fastrsc_java::string::equals_ignore_case(&command, "rotatescenery")
            {
                self.rotate_object(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "tile") {
                self.tile_information(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "debugregion") {
                self.region_information(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "coords") {
                self.current_coordinates(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "serverstats") {
                self.server_stats(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "error") {
                // used to verify logging of errors/stdout
                system::out(cx)?.println(cx, &nn(&args.get(0)?)?)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "droptest") {
                self.test_npc_drops(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "fishingRate") {
                self.fishing_rate(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setcombatstyle") {
                self.set_combat_style(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "protodarts") {
                self.proto_dart_tips_test(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "logRate") {
                self.log_rate(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "points") {
                self.points(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "sound") {
                self.play_sound(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "cyclescenery") {
                self.cycle_scenery(cx, player, args.clone()).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "cycleclothing") {
                self.cycle_clothing(cx, player, args.clone()).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "abort") {
                self.set_abort_flag(cx)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "getappearance") {
                self.dump_appearance(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "boundarydemo") {
                self.show_boundaries(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "scenerydemo") {
                self.show_scenery(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "filtertest") {
                self.filter_test(cx, player, command.clone(), args.clone(), true).await?;
            }
            Ok(())
        })
    }
}
/// The static fields of `DropTest` that are no constants, one set per world.
pub struct DropTestStatics {
    pub logger: Field<Logger>,
}
impl Statics for DropTestStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"DropTest".to_string())?;
        Ok(DropTestStatics { logger: Field::new(st_logger) })
    }
}
pub struct DropTest {
    me: Weak<DropTest>,
    pub player: Field<Option<Player>>,
    pub args: Field<Option<Arr<Option<String>>>>,
}
impl DropTest {
    pub fn new(cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<Rc<DropTest>> {
        #[allow(unused_mut)]
        let mut this_player: Option<Player> = None;
        #[allow(unused_mut)]
        let mut this_args: Option<Arr<Option<String>>> = None;
        this_player = Some(player);
        this_args = Some(args.clone());
        Ok(Rc::new_cyclic(|me| DropTest {
            me: me.clone(),
            player: Field::new(this_player),
            args: Field::new(this_args),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DropTest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn pack_catalog_amount(&self, cx: &Cx, catalog_id: i32, amount: i32) -> Result<i64> {
        return Ok((fastrsc_java::number::lshl(catalog_id as i64, 32 as i64) | (amount as i64)));
    }
    pub fn unpack_catalog_amount(&self, cx: &Cx, packed_catalog_amount: i64) -> Result<Arr<i32>> {
        return Ok(arr![
            (fastrsc_java::number::lshr((packed_catalog_amount & ((0xFFFF0000_u32 as i32) as i64)), 32 as i64)) as i32,
            (packed_catalog_amount & ((0xFFFF_u32 as i32) as i64)) as i32,
        ]);
    }
    pub fn run(&self, cx: &Cx) -> Result<()> {
        if nn(&self.args.get())?.len() < 1 {
            nn(&self.player.get())?.player_server_message(
                cx,
                MessageType::QUEST,
                Some("::droptest [npc_id] (count) (ring of wealth)"),
            )?;
            return Ok(());
        }
        // An argument that is no number ends the test, a deliberate deviation (design §2, U80).
        let mut npc_id: i32 = 0;
        let mut count: i64 = 1;
        let mut ring_of_wealth: bool = false;
        let caught31: Result<()> = (|| -> Result<()> {
            npc_id = text::parse_int(&nn(&nn(&self.args.get())?.get(0)?)?)?;
            if nn(&self.args.get())?.len() > 1 {
                count = text::parse_long(&nn(&nn(&self.args.get())?.get(1)?)?)?;
            }
            if nn(&self.args.get())?.len() > 2 {
                ring_of_wealth = text::parse_int(&nn(&nn(&self.args.get())?.get(2)?)?)? == 1;
            }
            Ok(())
        })();
        if let Err(e) = caught31 {
            if e.is(Throwable::NumberFormatException) {
                return Ok(());
            } else {
                return Err(e);
            }
        }
        let npc_drops: NpcDrops = nn(&self.player.get())?.get_world(cx)?.get_npc_drops(cx)?;
        let drop_table: Option<DropTable> = Some(npc_drops.get_drop_table(cx, npc_id)?);
        if drop_table.is_none() {
            nn(&self.player.get())?.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("No NPC for id: {}", npc_id)),
            )?;
            return Ok(());
        }
        if count >= 20000000 {
            nn(&self.player.get())?.player_server_message(cx, MessageType::QUEST, Some("Calculating..."))?;
        }
        let dropped_count: Map<i64, i32> = Map::hash();
        {
            let mut i: i64 = 0;
            while i < count {
                let items: List<Item> =
                    nn(&drop_table)?.roll_item(&cx.detached(), ring_of_wealth, self.player.get())?;
                if items.size() == 0 {
                    // increment item ID -1, amount 0
                    dropped_count.put(-4294967296_i64, dropped_count.get_or_default(&(-4294967296_i64), 0) + 1);
                } else {
                    for item in items.to_vec() {
                        dropped_count.put(
                            self.pack_catalog_amount(cx, item.get_catalog_id(cx)?, item.get_amount(cx)?)?,
                            dropped_count.get_or_default(
                                &self.pack_catalog_amount(cx, item.get_catalog_id(cx)?, item.get_amount(cx)?)?,
                                0,
                            ) + 1,
                        );
                    }
                }
                i += 1;
            }
        }
        if nn(&self.player.get())?.get_config(cx)?.want_custom_sprites(cx)? && (npc_id == 477) {
            system::out(cx)?.println(cx, "Doing KBD custom drop test")?;
            {
                let mut i: i64 = 0;
                while i < count {
                    for item in npc::calculate_custom_king_black_dragon_drop_test(
                        &cx.detached(),
                        self.player.get(),
                        ring_of_wealth,
                    )?
                    .to_vec()
                    {
                        dropped_count.put(
                            self.pack_catalog_amount(cx, item.get_catalog_id(cx)?, item.get_amount(cx)?)?,
                            dropped_count.get_or_default(
                                &self.pack_catalog_amount(cx, item.get_catalog_id(cx)?, item.get_amount(cx)?)?,
                                0,
                            ) + 1,
                        );
                    }
                    i += 1;
                }
            }
        }
        let row_used: String = format!("Dropped counts out of {} trials (RoW: {}):", count, ring_of_wealth);
        cx.statics::<DropTestStatics>()?.logger.get().info(cx, &row_used)?;
        nn(&self.player.get())?.player_server_message(cx, MessageType::QUEST, Some(&row_used))?;
        let final_count: i64 = count;
        dropped_count.for_each(|key: i64, value: i32| -> Result<_> {
            let mut item_name: String = "NOTHING".to_string();
            let unpacked: Arr<i32> = self.unpack_catalog_amount(cx, key)?;
            let catalog_id: i32 = unpacked.get(0)?;
            let amount: i32 = unpacked.get(1)?;
            let mut i: Item = Item::new_i32_i32(cx, catalog_id, amount)?;
            if i.get_catalog_id(cx)? > (-1) {
                item_name = nn(&i.get_def(cx, nn(&self.player.get())?.get_world(cx)?)?)?.get_name(cx)?;
            }
            let output: StringBuilder = StringBuilder::new();
            output.append("@cya@").append(&item_name).append(" (").append(amount).append("): @yel@ ");
            let rate128: f64 = ((value as f64) / (final_count as f64)) * 128.0;
            if rate128 > 1.0 {
                output.append(&text::format("%,.2f", &[Arg::Double(rate128)])?).append(" in 128");
            } else {
                output
                    .append("1 in ")
                    .append(&text::format("%,.1f", &[Arg::Double((final_count as f64) / (value as f64))])?);
            }
            output.append(" @whi@ (").append(value).append(&text::format(
                " drop%s)",
                &[Arg::Str(&(if value == 1 { "".to_string() } else { "s".to_string() }))],
            )?);
            cx.statics::<DropTestStatics>()?.logger.get().info(cx, &text::replace_all(&jstr(&output), "@...@", "")?)?;
            nn(&self.player.get())?.player_server_message(cx, MessageType::QUEST, Some(&jstr(&output)))?;
            Ok(())
        })?;
        Ok(())
    }
}
