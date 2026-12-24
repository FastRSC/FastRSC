// Translated from fastrsc/content/plugins/authentic/commands/Event.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::staff_log::StaffLog;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::inventory::Inventory;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::group;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::triggers::command_trigger::CommandTrigger;
use fastrsc_content_api::api::util::elsewhere;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::staff_rank;
use fastrsc_content_api::api::util::stored_writes;
use fastrsc_content_api::api::util::stored_writes::Written;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreChangeOutcome;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreChanged;
use fastrsc_content_api::ext::fastrsc::server::social::backbone::BackboneAccount;
use fastrsc_content_api::ext::fastrsc::server::staff::staff_rules::StaffRulesCapability;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

/// The static fields of `Event` that are no constants, one set per world.
pub struct EventStatics {
    pub logger: Field<Logger>,
    pub message_prefix: Field<Option<String>>,
    pub bad_syntax_prefix: Field<Option<String>>,
    pub town_locations: Field<Map<String, Point>>,
    pub town_locations_retro: Field<Map<String, Point>>,
}
impl Statics for EventStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"Event".to_string())?;
        #[allow(unused_mut)]
        let mut st_message_prefix: Option<String> = None;
        #[allow(unused_mut)]
        let mut st_bad_syntax_prefix: Option<String> = None;
        #[allow(unused_mut)]
        let mut st_town_locations: Map<String, Point> = Map::linked()
            .with("varrock".to_string(), point::location(cx, 122, 509)?)
            .with("falador".to_string(), point::location(cx, 304, 542)?)
            .with("draynor".to_string(), point::location(cx, 214, 632)?)
            .with("portsarim".to_string(), point::location(cx, 269, 643)?)
            .with("karamja".to_string(), point::location(cx, 370, 685)?)
            .with("alkharid".to_string(), point::location(cx, 89, 693)?)
            .with("lumbridge".to_string(), point::location(cx, 120, 648)?)
            .with("edgeville".to_string(), point::location(cx, 217, 449)?)
            .with("castle".to_string(), point::location(cx, 270, 352)?)
            .with("taverly".to_string(), point::location(cx, 373, 498)?)
            .with("clubhouse".to_string(), point::location(cx, 653, 491)?)
            .with("seers".to_string(), point::location(cx, 501, 450)?)
            .with("barbarian".to_string(), point::location(cx, 233, 513)?)
            .with("rimmington".to_string(), point::location(cx, 325, 663)?)
            .with("catherby".to_string(), point::location(cx, 440, 501)?)
            .with("ardougne".to_string(), point::location(cx, 549, 589)?)
            .with("yanille".to_string(), point::location(cx, 583, 747)?)
            .with("lostcity".to_string(), point::location(cx, 127, 3518)?)
            .with("gnome".to_string(), point::location(cx, 703, 527)?)
            .with("shilovillage".to_string(), point::location(cx, 400, 850)?)
            .with("tutorial".to_string(), point::location(cx, 217, 740)?)
            .with("modroom".to_string(), point::location(cx, 75, 1641)?)
            .with("entrana".to_string(), point::location(cx, 425, 564)?)
            .with("waterfall".to_string(), point::location(cx, 659, 3302)?)
            .with("zanaris".to_string(), point::location(cx, 127, 3518)?)
            .with("gertrude".to_string(), point::location(cx, 160, 515)?)
            .with("fishingguild".to_string(), point::location(cx, 587, 503)?)
            .with("taibwowannai".to_string(), point::location(cx, 447, 749)?)
            .with("brimhaven".to_string(), point::location(cx, 446, 694)?)
            .with("shantay".to_string(), point::location(cx, 62, 729)?)
            .with("trawler".to_string(), point::location(cx, 549, 702)?)
            .with("observatory".to_string(), point::location(cx, 713, 697)?)
            .with("crandor".to_string(), point::location(cx, 419, 625)?)
            .with("icemountain".to_string(), point::location(cx, 288, 461)?)
            .with("champion".to_string(), point::location(cx, 151, 556)?)
            .with("hero".to_string(), point::location(cx, 372, 438)?)
            .with("digsite".to_string(), point::location(cx, 20, 527)?)
            .with("legend".to_string(), point::location(cx, 513, 543)?)
            .with("volcano".to_string(), point::location(cx, 413, 693)?);
        #[allow(unused_mut)]
        let mut st_town_locations_retro: Map<String, Point> = Map::linked()
            .with("varrock".to_string(), point::location(cx, 122, 509)?)
            .with("falador".to_string(), point::location(cx, 304, 542)?)
            .with("draynor".to_string(), point::location(cx, 210, 624)?)
            .with("draynormanor".to_string(), point::location(cx, 210, 567)?)
            .with("countdraynor".to_string(), point::location(cx, 204, 3382)?)
            .with("goblin".to_string(), point::location(cx, 323, 448)?)
            .with("portsarim".to_string(), point::location(cx, 269, 643)?)
            .with("karamja".to_string(), point::location(cx, 334, 713)?)
            .with("battlefield".to_string(), point::location(cx, 361, 706)?)
            .with("karamjamiddle".to_string(), point::location(cx, 361, 706)?)
            .with("alkharid".to_string(), point::location(cx, 72, 685)?)
            .with("lumbridge".to_string(), point::location(cx, 120, 648)?)
            .with("edgeville".to_string(), point::location(cx, 217, 461)?)
            .with("monk".to_string(), point::location(cx, 256, 462)?)
            .with("palace".to_string(), point::location(cx, 130, 470)?)
            .with("reldo".to_string(), point::location(cx, 128, 457)?)
            .with("thurgo".to_string(), point::location(cx, 287, 707)?)
            .with("doric".to_string(), point::location(cx, 325, 489)?)
            .with("cook".to_string(), point::location(cx, 179, 483)?)
            .with("jollyboar".to_string(), point::location(cx, 81, 444)?)
            .with("ghosttown".to_string(), point::location(cx, 217, 461)?)
            .with("barbarian".to_string(), point::location(cx, 233, 513)?)
            .with("rimmington".to_string(), point::location(cx, 325, 663)?)
            .with("alkharidmodroom".to_string(), point::location(cx, 75, 1641)?)
            .with("modroom".to_string(), point::location(cx, 81, 522)?)
            .with("gertrude".to_string(), point::location(cx, 160, 515)?)
            .with("icemountain".to_string(), point::location(cx, 288, 461)?)
            .with("champion".to_string(), point::location(cx, 151, 556)?)
            .with("poh".to_string(), point::location(cx, 93, 508)?)
            .with("varrockpoh".to_string(), point::location(cx, 93, 508)?)
            .with("playerownedhouses".to_string(), point::location(cx, 93, 508)?)
            .with("faladorpoh".to_string(), point::location(cx, 284, 556)?)
            .with("wizardstower".to_string(), point::location(cx, 216, 686)?)
            .with("tower".to_string(), point::location(cx, 216, 686)?)
            .with("swamp".to_string(), point::location(cx, 119, 706)?)
            .with("chasm".to_string(), point::location(cx, 71, 592)?)
            .with("eastvarrockmine".to_string(), point::location(cx, 70, 545)?)
            .with("varrockmineeast".to_string(), point::location(cx, 70, 545)?)
            .with("westvarrockmine".to_string(), point::location(cx, 158, 544)?)
            .with("varrockminewest".to_string(), point::location(cx, 158, 544)?);
        Ok(EventStatics {
            logger: Field::new(st_logger),
            message_prefix: Field::new(st_message_prefix),
            bad_syntax_prefix: Field::new(st_bad_syntax_prefix),
            town_locations: Field::new(st_town_locations),
            town_locations_retro: Field::new(st_town_locations_retro),
        })
    }
}
pub struct Event {
    me: Weak<Event>,
}
impl Event {
    pub fn new(cx: &Cx) -> Result<Rc<Event>> {
        Ok(Rc::new_cyclic(|me| Event { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Event> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn set_pidless(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [on/off]",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let before: bool = player.get_config(cx)?.pidless_catching(cx)?;
        if ((fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "on")
            || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "yes"))
            || (nn(&args.get(0)?)? == "1"))
            || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "true")
        {
            player.get_config(cx)?.set_pidless_catching(cx, true)?;
        } else if ((fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "off")
            || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "no"))
            || (nn(&args.get(0)?)? == "0"))
            || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "false")
        {
            player.get_config(cx)?.set_pidless_catching(cx, false)?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [on/off]",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        if before != player.get_config(cx)?.pidless_catching(cx)? {
            let announcement: String = format!(
                "@ran@ANNOUCEMENT: @whi@{}@ora@ set pidless catching to @gre@{}",
                player.get_username(cx)?,
                (if player.get_config(cx)?.pidless_catching(cx)? {
                    "Enabled".to_string()
                } else {
                    "Disabled".to_string()
                })
            );
            for player_to_update in player.get_world(cx)?.get_players(cx)?.to_vec() {
                if !player_to_update.is_using_custom_client(cx)? {
                    action_sender::send_message(
                        cx,
                        Some(player_to_update),
                        None,
                        Some(MessageType::QUEST),
                        Some(&announcement),
                        player.get_icon_authentic(cx)? as i32,
                        None,
                    )?;
                } else {
                    action_sender::send_message(
                        cx,
                        Some(player_to_update),
                        Some(player),
                        Some(MessageType::GLOBAL_CHAT),
                        Some(&announcement),
                        player.get_icon(cx)?,
                        None,
                    )?;
                }
            }
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "@ora@Nothing changed, PIDLESS_CATCHING remains @gre@{}",
                    player.get_config(cx)?.pidless_catching(cx)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn rftele_to_tp(&self, cx: &Cx, player: Player, command: String, mut args: Arr<Option<String>>) -> Result<()> {
        let mut bad_format: bool = false;
        let mut second_arg_is_player: bool = false;
        if args.len() >= 2 {
            if text::length(&nn(&args.get(1)?)?) != 4 {
                bad_format = true;
            }
            let caught1: Result<()> = (|| -> Result<()> {
                text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught1 {
                if ex.is(Throwable::NumberFormatException) {
                    // can't rftele players with 4 length number names in shorthand notation, sorry!
                    second_arg_is_player = true;
                } else {
                    return Err(ex);
                }
            }
        }
        bad_format = bad_format | (((args.len() < 1) || (text::length(&nn(&args.get(0)?)?) != 5)) || (args.len() > 3));
        if bad_format {
            self.tell_bad_rf_tele(cx, player, command.clone())?;
            return Ok(());
        }
        let mut absolute_coordinate: Point;
        if (args.len() >= 2) && (!second_arg_is_player) {
            if fastrsc_java::string::equals_ignore_case(&command, "rtele") {
                self.tell_bad_rf_tele(cx, player, command.clone())?;
                return Ok(());
            }
            absolute_coordinate =
                point::jagex_point_to_point(cx, Some(&format!("{} {}", jstr(&args.get(0)?), jstr(&args.get(1)?))))?;
        } else {
            if fastrsc_java::string::equals_ignore_case(&command, "ftele") {
                self.tell_bad_rf_tele(cx, player, command.clone())?;
                return Ok(());
            }
            absolute_coordinate = point::jagex_point_to_point(cx, args.get(0)?.as_deref())?;
        }
        if absolute_coordinate.get_x(cx)? == fastrsc_content_api::api::model::point::UNABLE_TO_CONVERT {
            match absolute_coordinate.get_y(cx)? {
                _ => {
                    self.tell_bad_rf_tele(cx, player, command.clone())?;
                    return Ok(());
                }
            }
        }
        match args.len() {
            1 => {
                args = arr![
                    Some(text::format("%d", &[Arg::Int(absolute_coordinate.get_x(cx)?),])?),
                    Some(text::format("%d", &[Arg::Int(absolute_coordinate.get_y(cx)?),])?),
                ];
                self.teleport_command(cx, player, command.clone(), args.clone())?;
                return Ok(());
            }
            2 => {
                if second_arg_is_player {
                    args = arr![
                        Some(text::format("%d", &[Arg::Int(absolute_coordinate.get_x(cx)?),])?),
                        Some(text::format("%d", &[Arg::Int(absolute_coordinate.get_y(cx)?),])?),
                        args.get(1)?,
                    ];
                } else {
                    args.set(0, Some(text::format("%d", &[Arg::Int(absolute_coordinate.get_x(cx)?)])?))?;
                    args.set(1, Some(text::format("%d", &[Arg::Int(absolute_coordinate.get_y(cx)?)])?))?;
                }
                self.teleport_command(cx, player, command.clone(), args.clone())?;
                return Ok(());
            }
            3 => {
                args.set(0, args.get(2)?)?;
                args.set(1, Some(text::format("%d", &[Arg::Int(absolute_coordinate.get_x(cx)?)])?))?;
                args.set(2, Some(text::format("%d", &[Arg::Int(absolute_coordinate.get_y(cx)?)])?))?;
                self.teleport_command(cx, player, command.clone(), args.clone())?;
                return Ok(());
            }
            _ => {
                self.tell_bad_rf_tele(cx, player, command.clone())?;
                return Ok(());
            }
        }
        Ok(())
    }
    pub fn teleport_command(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [town/player] OR ",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [town/player] OR ",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [x] [y] OR",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [radius] OR",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [x] [y]",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut target_player: Option<Player> = None;
        let mut is_town_or_player: bool = false; // false if input is an X & Y coordinate.
        let mut town: Option<String> = Some("".to_string());
        let mut x: i32 = -1;
        let mut y: i32 = -1;
        let mut radius: i32 = 3;
        let mut original_location: Option<Point> = None;
        let mut teleport_to: Option<Point> = None;
        if args.len() == 1 {
            target_player = Some(player);
            town = args.get(0)?;
            is_town_or_player = true;
        } else if args.len() == 2 {
            let caught4: Result<()> = 'try4: {
                x = tri!('try4, text::parse_int(&tri!('try4, nn(&tri!('try4, args.get(0))))));
                is_town_or_player = false;
                let caught5: Result<()> = (|| -> Result<()> {
                    y = text::parse_int(&nn(&args.get(1)?)?)?;
                    target_player = Some(player);
                    Ok(())
                })();
                if let Err(ex) = caught5 {
                    if ex.is(Throwable::NumberFormatException) {
                        tri!('try4, player.message(cx, Some(&format!("{}{} [x] [y]", jstr(&tri!('try4, cx.statics::<EventStatics>()).bad_syntax_prefix.get()), fastrsc_java::string::to_upper_case(&command)))));
                        return Ok(());
                    } else {
                        break 'try4 Err(ex);
                    }
                }
                Ok(())
            };
            if let Err(ex) = caught4 {
                if ex.is(Throwable::NumberFormatException) {
                    target_player = player
                        .get_world(cx)?
                        .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
                    let caught6: Result<()> = (|| -> Result<()> {
                        radius = text::parse_int(&nn(&args.get(1)?)?)?;
                        if radius < 0 {
                            radius = 0;
                        }
                        if radius > 16 {
                            radius = 16;
                        }
                        town = args.get(0)?;
                        target_player = Some(player);
                        Ok(())
                    })();
                    if let Err(ex1) = caught6 {
                        if ex1.is(Throwable::NumberFormatException) {
                            town = args.get(1)?;
                        } else {
                            return Err(ex1);
                        }
                    }
                    is_town_or_player = true;
                } else {
                    return Err(ex);
                }
            }
        } else if args.len() >= 3 {
            target_player = player
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
            let caught7: Result<()> = (|| -> Result<()> {
                x = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught7 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] [x] [y]",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
            let caught8: Result<()> = (|| -> Result<()> {
                y = text::parse_int(&nn(&args.get(2)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught8 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] [x] [y]",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
            is_town_or_player = false;
        }
        if is_town_or_player {
            // Check player first
            let tp_to: Option<Player> =
                player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, town.as_deref())?)?;
            if tp_to.is_none() {
                if (player.is_using38_compatible_client(cx)? || player.is_using39_compatible_client(cx)?)
                    || player.is_using69_compatible_client(cx)?
                {
                    teleport_to = cx
                        .statics::<EventStatics>()?
                        .town_locations_retro
                        .get()
                        .get(&fastrsc_java::string::to_lower_case(&nn(&town)?));
                } else {
                    teleport_to = cx
                        .statics::<EventStatics>()?
                        .town_locations
                        .get()
                        .get(&fastrsc_java::string::to_lower_case(&nn(&town)?));
                }
                if teleport_to.is_none() {
                    player.message(
                        cx,
                        Some(&format!("{}Invalid target", jstr(&cx.statics::<EventStatics>()?.message_prefix.get()))),
                    )?;
                    return Ok(());
                }
            } else {
                if nn(&tp_to)?.is_invisible_to(cx, Some(player.into()))? && (!player.is_admin(cx)?) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}You can not teleport to an invisible player.",
                            jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                }
                if fastrsc_java::string::equals_ignore_case(&command, "tpat") || (radius == 0) {
                    teleport_to = nn(&tp_to)?.get_location(cx)?;
                } else {
                    teleport_to = Some(nn(&nn(&tp_to)?.get_location(cx)?)?.furthest_walkable_tile(
                        cx,
                        player.get_world(cx)?,
                        radius,
                    )?);
                }
            }
        } else {
            teleport_to = Some(Point::new(cx, x, y)?);
        }
        if !player.get_world(cx)?.within_world(cx, nn(&teleport_to)?.get_x(cx)?, nn(&teleport_to)?.get_y(cx)?)? {
            player.message(
                cx,
                Some(&format!("{}Invalid coordinates", jstr(&cx.statics::<EventStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        if target_player.is_none() {
            // Offline teleport
            let target_username: Option<String> = args.get(0)?;
            let player_id: i32 = player
                .get_world(cx)?
                .get_server(cx)?
                .get_database(cx)?
                .player_id_from_username(cx, target_username.as_deref())?;
            // A character online on another world is not this world's to move, and its stored tile is written only while no world holds it: a deliberate deviation (design §2, D-stored-writes-held).
            if (player_id == (-1)) || stored_writes::held_elsewhere(cx, player, target_username.as_deref())? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Invalid name or player is not online",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            // The online path's rank test, on the stored group: a deliberate deviation (design §2, D-staff-rank-checks).
            if staff_rank::protects(cx, player, target_username.as_deref())? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You can not teleport a staff member of equal or greater rank.",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let moved_to: Option<Point> = teleport_to;
            stored_writes::move_(cx, player, player_id, moved_to, {
                let player = player;
                let target_username = target_username.clone();
                let moved_to = moved_to;
                let this = self.rc();
                move |cx: &Cx, written: Written| -> Result<_> {
                    match written {
                        Written::HELD => {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}Invalid name or player is not online",
                                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                                )),
                            )?;
                        }
                        Written::FAILED => {
                            player.message(cx, Some("There was a database error"))?;
                        }
                        Written::WRITTEN => {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}You have teleported {} to {}",
                                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                                    jstr(&target_username),
                                    match moved_to {
                                        Some(x) => x.to_java_string(cx)?,
                                        None => "null".to_string(),
                                    }
                                )),
                            )?;
                            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                                cx,
                                StaffLog::new(
                                    cx,
                                    player,
                                    15,
                                    Some(&format!(
                                        "{} has offline teleported {} to {}",
                                        player.get_username(cx)?,
                                        jstr(&target_username),
                                        match moved_to {
                                            Some(x) => x.to_java_string(cx)?,
                                            None => "null".to_string(),
                                        }
                                    )),
                                )?
                                .into(),
                            )?;
                        }
                        _ => {}
                    }
                    Ok(())
                }
            })?;
            return Ok(());
        }
        if ((!nn(&target_player)?.is_default_user(cx)?)
            && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && (player.get_group_id(cx)? >= nn(&target_player)?.get_group_id(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not teleport a staff member of equal or greater rank.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (player.is_jailed(cx)? && (nn(&target_player)?.get_username_hash(cx)? == player.get_username_hash(cx)?))
            && (!player.is_admin(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not teleport while you are jailed.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        original_location = nn(&target_player)?.get_location(cx)?;
        // Same player and command usage is tpto or goto, we want to set a return point in order to use ::return later
        if (fastrsc_java::string::equals_ignore_case(&command, "goto")
            || fastrsc_java::string::equals_ignore_case(&command, "tpto"))
            && (nn(&target_player)?.get_username_hash(cx)? == player.get_username_hash(cx)?)
        {
            nn(&target_player)?.set_summon_return_point(cx)?;
        }
        nn(&target_player)?.teleport_i32_i32_bool(
            cx,
            nn(&teleport_to)?.get_x(cx)?,
            nn(&teleport_to)?.get_y(cx)?,
            true,
        )?;
        nn(&target_player)?.reset_following(cx)?;
        player.message(
            cx,
            Some(&format!(
                "{}You have teleported {} to {} from {}",
                jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                match nn(&target_player)?.get_location(cx)? {
                    Some(x) => x.to_java_string(cx)?,
                    None => "null".to_string(),
                },
                match original_location {
                    Some(x) => x.to_java_string(cx)?,
                    None => "null".to_string(),
                }
            )),
        )?;
        if ((nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (nn(&target_player)?.get_location(cx)? != original_location))
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}You have been teleported to {} from {}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    match nn(&target_player)?.get_location(cx)? {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    },
                    match original_location {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    }
                )),
            )?;
        }
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                15,
                Some(&format!(
                    "{} has teleported {} to {} from {}",
                    player.get_username(cx)?,
                    nn(&target_player)?.get_username(cx)?,
                    match nn(&target_player)?.get_location(cx)? {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    },
                    match original_location {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    }
                )),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn return_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        let target_player: Option<Player> = if args.len() > 0 {
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?
        } else {
            Some(player)
        };
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?) && (!player.is_mod(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not return other players.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if ((!nn(&target_player)?.is_default_user(cx)?)
            && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && (player.get_group_id(cx)? >= nn(&target_player)?.get_group_id(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not return a staff member of equal or greater rank.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if !nn(&target_player)?.was_summoned(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}{} has not been summoned.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_username(cx)?
                )),
            )?;
            return Ok(());
        }
        let original_location: Option<Point> = nn(&target_player)?.return_from_summon(cx)?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                15,
                Some(&format!(
                    "{} has returned {} to {} from {}",
                    player.get_username(cx)?,
                    nn(&target_player)?.get_username(cx)?,
                    match nn(&target_player)?.get_location(cx)? {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    },
                    match original_location {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    }
                )),
            )?
            .into(),
        )?;
        player.message(
            cx,
            Some(&format!(
                "{}You have returned {} to {} from {}",
                jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                match nn(&target_player)?.get_location(cx)? {
                    Some(x) => x.to_java_string(cx)?,
                    None => "null".to_string(),
                },
                match original_location {
                    Some(x) => x.to_java_string(cx)?,
                    None => "null".to_string(),
                }
            )),
        )?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}You have been returned by {}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    player.get_staff_name(cx)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn possess_mob(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if fastrsc_java::string::to_lower_case(&command).contains("npc") {
            // possession of monster
            if 1 > args.len() {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc instance id]",
                        jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            }
            let mut npc_instance_id: i32 = 0;
            let caught10: Result<()> = (|| -> Result<()> {
                npc_instance_id = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught10 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [npc instance id]",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            let target_npc: Option<Npc> = player.get_world(cx)?.get_npc_i32(cx, npc_instance_id)?;
            if target_npc.is_none() {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Couldn't find that npc.",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                    )),
                )?;
            } else {
                player.set_cache_invisible(cx, true)?;
                player.set_possessing(cx, target_npc.map(Into::into))?;
                player.message(
                    cx,
                    Some(&format!(
                        "{}Your spirit has entered @mag@{}",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        jstr(&nn(&nn(&target_npc)?.get_def(cx)?)?.get_name(cx)?)
                    )),
                )?;
            }
        } else {
            // possession of player
            let mut target_player: Option<Player> = None;
            if fastrsc_java::string::equals_ignore_case(&command, "possessrandom")
                || fastrsc_java::string::equals_ignore_case(&command, "pr")
            {
                if args.len() > 0 {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} takes no arguments",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                }
                let mut retries: i32 = 0;
                while (target_player.is_none()
                    || (nn(&target_player)?.get_username(cx)? == player.get_username(cx)?.as_str()))
                    && ({
                        let old = retries;
                        retries += 1;
                        old
                    } < 30)
                {
                    target_player = player.get_world(cx)?.get_random_player(&cx.detached())?;
                }
                if target_player.is_none()
                    || (nn(&target_player)?.get_username(cx)? == player.get_username(cx)?.as_str())
                {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Could not find player to possess.",
                            jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                }
            } else if fastrsc_java::string::equals_ignore_case(&command, "possessnext")
                || fastrsc_java::string::equals_ignore_case(&command, "pn")
            {
                let mut preferred_pid: i32 = -1;
                if args.len() > 0 {
                    let caught11: Result<()> = (|| -> Result<()> {
                        preferred_pid = text::parse_int(&nn(&args.get(0)?)?)?;
                        Ok(())
                    })();
                    if let Err(e) = caught11 {
                        if e.is(Throwable::NumberFormatException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} (preferred player pid)",
                                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            return Ok(());
                        } else {
                            return Err(e);
                        }
                    }
                }
                if preferred_pid < 0 {
                    if player.get_possessing(cx)?.is_some_and(|x| cx.instance_of::<Player>(x)) {
                        preferred_pid = nn(&player.get_possessing(cx)?)?.get_index(cx)? + 1;
                    } else if player.get_possessing(cx)?.is_some_and(|x| cx.instance_of::<Npc>(x)) {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}Not supported to go to next npc.",
                                jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                            )),
                        )?;
                        player.message(
                            cx,
                            Some(&format!(
                                "{}Please free your soul from this monster, then try again.",
                                jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                            )),
                        )?;
                        return Ok(());
                    } else {
                        // not currently possessing anything
                        preferred_pid = 0;
                    }
                }
                target_player = player.get_world(cx)?.get_next_player(cx, preferred_pid, player.get_index(cx)?)?;
                if target_player.is_none()
                    || (nn(&target_player)?.get_username(cx)? == player.get_username(cx)?.as_str())
                {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Could not find player to possess.",
                            jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                }
            } else {
                if 1 > args.len() {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player name]",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                }
                target_player = player
                    .get_world(cx)?
                    .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
            }
            if target_player.is_none() {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Invalid name or player is not online.",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                    )),
                )?;
            } else {
                player.set_cache_invisible(cx, true)?;
                player.set_possessing(cx, target_player.map(Into::into))?;
                player.message(
                    cx,
                    Some(&format!(
                        "{}Your spirit has entered @mag@{}",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        nn(&target_player)?.get_username(cx)?
                    )),
                )?;
            }
        }
        Ok(())
    }
    // LAIN watches quietly.
    pub fn leap_about_instant_navigator(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut interval: i32 = 5;
        let mut serial: bool = true;
        if args.len() > 0 {
            let caught12: Result<()> = (|| -> Result<()> {
                interval = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught12 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (tick observation length) (serial)",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        }
        if args.len() > 1 {
            let caught13: Result<()> = (|| -> Result<()> {
                serial = data_conversions::parse_boolean(cx, args.get(1)?.as_deref())?;
                Ok(())
            })();
            if let Err(e) = caught13 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (tick observation length) (serial)",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        }
        player.become_lain(cx, serial, interval)?;
        Ok(())
    }
    pub fn reset_command(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if player.is_lain(cx)? {
            player.reset_following(cx)?;
            player.message(cx, Some("You are forgotten."))?;
        } else {
            if player.has_elevated_priveledges(cx)? {
                let i: Inventory = player.get_carried_items(cx)?.get_inventory(cx)?;
                {
                    if !i.has_catalog_id(cx, ItemId::RESETCRYSTAL.id())? {
                        let _ = i.add(cx, Some(Item::new_i32_i32(cx, ItemId::RESETCRYSTAL.id(), 1)?))?;
                        player.message(cx, Some("Here you go. A shiny crystal that lets you reset things."))?;
                    } else {
                        player.message(cx, Some("You're already holding a resetcrystal."))?;
                    }
                }
            }
        }
        Ok(())
    }
    pub fn weird_command(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if player.is_lain(cx)? {
            player.reset_lain(cx)?;
            // Only a player possessed, a deliberate deviation (design §2, U119).
            if let Some(possessed) = match player.get_possessing(cx)? {
                Some(x) if cx.instance_of::<Player>(x) => Some(cx.cast::<Player>(x)?),
                _ => None,
            } {
                player.message(
                    cx,
                    Some(&format!(
                        "@whi@Commencing extended observation of @mag@{}@whi@...",
                        possessed.get_username(cx)?
                    )),
                )?;
            }
        }
        Ok(())
    }
    pub fn npc_talk(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc_id] [msg]",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let caught14: Result<()> = (|| -> Result<()> {
            let npc_id: i32 = text::parse_int(&nn(&args.get(0)?)?)?;
            let msg: StringBuilder = StringBuilder::new();
            for i in 1..args.len() {
                msg.append(&args.get(i)?).append(" ");
            }
            fastrsc_java::string::trim(&jstr(&msg)).to_string();
            let npc: Option<Npc> = player.get_world(cx)?.get_npc(
                cx,
                npc_id,
                player.get_x(cx)? - 10,
                player.get_x(cx)? + 10,
                player.get_y(cx)? - 10,
                player.get_y(cx)? + 10,
            )?;
            let message: String =
                data_conversions::upper_case_all_first(cx, &data_conversions::strip_bad_characters(cx, &jstr(&msg))?)?;
            if npc.is_some() {
                for player_to_chat in nn(&nn(&npc)?.get_view_area(cx)?)?.get_players_in_view(cx)?.to_vec() {
                    nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?
                        .update_npc_appearances(cx, player_to_chat)?; // First call is to flush any NPC chat that is generated by other server processes
                    nn(&npc)?.get_update_flags(cx)?.set_chat_message(
                        cx,
                        Some(ChatMessage::new(cx, npc.map(Into::into), &message, Some(player_to_chat.into()))?),
                    )?;
                    nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?
                        .update_npc_appearances(cx, player_to_chat)?;
                    nn(&npc)?.get_update_flags(cx)?.set_chat_message(cx, None)?;
                }
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}NPC could not be found",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                    )),
                )?;
            }
            Ok(())
        })();
        if let Err(e) = caught14 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc_id] [msg]",
                        jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
            } else {
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn enable_left_click_teleport(&self, cx: &Cx, player: Player) -> Result<()> {
        player.set_attribute(cx, "blink", Obj::from(!nn(&player.get_attribute::<bool>(cx, "blink", Some(false))?)?))?;
        player.message(
            cx,
            Some(&format!(
                "{}Your blink status is now {}",
                jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                jstr(player.get_attribute::<bool>(cx, "blink", Some(false))?)
            )),
        )?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                10,
                Some(&format!("Blink was set - {}", jstr(player.get_attribute::<bool>(cx, "blink", Some(false))?))),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn enable_invisibility(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let target_player: Option<Player> = if args.len() > 0 {
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?
        } else {
            Some(player)
        };
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if ((!nn(&target_player)?.is_default_user(cx)?)
            && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && (!player.is_super_mod(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not make other users invisible.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if ((!nn(&target_player)?.is_default_user(cx)?)
            && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && (player.get_group_id(cx)? >= nn(&target_player)?.get_group_id(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not change the invisible state of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut invisible: bool = false;
        let mut toggle: bool = false;
        if args.len() > 1 {
            let caught15: Result<()> = (|| -> Result<()> {
                invisible = data_conversions::parse_boolean(cx, args.get(1)?.as_deref())?;
                toggle = false;
                Ok(())
            })();
            if let Err(ex) = caught15 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] (boolean)",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            toggle = true;
            invisible = false;
        }
        let mut new_invisible: bool = false;
        if toggle {
            new_invisible = nn(&target_player)?.toggle_cache_invisible(cx)?;
        } else {
            new_invisible = nn(&target_player)?.set_cache_invisible(cx, invisible)?;
        }
        let invisible_text: String = if new_invisible { "invisible".to_string() } else { "visible".to_string() };
        player.message(
            cx,
            Some(&format!(
                "{}{} is now {}",
                jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                invisible_text
            )),
        )?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}A staff member has made you {}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    invisible_text
                )),
            )?;
        }
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                14,
                Some(&format!(
                    "{} has made {} {}",
                    player.get_username(cx)?,
                    nn(&target_player)?.get_username(cx)?,
                    invisible_text
                )),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn set_no_render(&self, cx: &Cx, player: Player) -> Result<()> {
        for i in 0..12 {
            player.update_worn_items_i32_i32(cx, i, 0)?;
        }
        player.message(cx, Some("you're truly invisible now!"))?;
        Ok(())
    }
    pub fn enable_invulnerability(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let target_player: Option<Player> = if args.len() > 0 {
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?
        } else {
            Some(player)
        };
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if ((!nn(&target_player)?.is_default_user(cx)?)
            && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && (!player.is_super_mod(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not make other users invisible.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if ((!nn(&target_player)?.is_default_user(cx)?)
            && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && (player.get_group_id(cx)? >= nn(&target_player)?.get_group_id(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not change the invulnerable state of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut invulnerable: bool = false;
        let mut toggle: bool = false;
        if args.len() > 1 {
            let caught16: Result<()> = (|| -> Result<()> {
                invulnerable = data_conversions::parse_boolean(cx, args.get(1)?.as_deref())?;
                toggle = false;
                Ok(())
            })();
            if let Err(ex) = caught16 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] (boolean)",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            toggle = true;
            invulnerable = false;
        }
        let mut new_invulnerable: bool = false;
        if toggle {
            new_invulnerable = nn(&target_player)?.toggle_cache_invulnerable(cx)?;
        } else {
            new_invulnerable = nn(&target_player)?.set_cache_invulnerable(cx, invulnerable)?;
        }
        let invulnerble_text: String =
            if new_invulnerable { "invulnerable".to_string() } else { "vulnerable".to_string() };
        player.message(
            cx,
            Some(&format!(
                "{}{} is now {}",
                jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                invulnerble_text
            )),
        )?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}A staff member has made you {}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    invulnerble_text
                )),
            )?;
        }
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                22,
                Some(&format!(
                    "{} has made {} {}",
                    player.get_username(cx)?,
                    nn(&target_player)?.get_username(cx)?,
                    invulnerble_text
                )),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn toggle_event_chest(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut time: i32 = 0;
        let mut radius: i32 = 0;
        let mut direction: i32 = 0;
        if args.len() >= 1 {
            let caught17: Result<()> = (|| -> Result<()> {
                time = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught17 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (time_in_minutes) (radius) (direction)",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            time = 60;
        }
        if args.len() >= 2 {
            let caught18: Result<()> = (|| -> Result<()> {
                radius = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught18 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (time_in_minutes) (radius) (direction)",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            radius = 4;
        }
        player.get_world(cx)?.set_event_chest_radius(cx, radius)?;
        if args.len() >= 3 {
            let caught19: Result<()> = 'try19: {
                direction = tri!('try19, text::parse_int(&tri!('try19, nn(&tri!('try19, args.get(2))))));
                if (direction < 0) || (direction > 7) {
                    tri!('try19, player.message(cx, Some(&format!("{}{} Invalid direction. Try 0-7", jstr(&tri!('try19, cx.statics::<EventStatics>()).bad_syntax_prefix.get()), fastrsc_java::string::to_upper_case(&command)))));
                    tri!('try19, player.message(cx, Some(&format!("{}{} (time_in_minutes) (radius) (direction)", jstr(&tri!('try19, cx.statics::<EventStatics>()).bad_syntax_prefix.get()), fastrsc_java::string::to_upper_case(&command)))));
                    return Ok(());
                }
                Ok(())
            };
            if let Err(ex) = caught19 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (time_in_minutes) (radius) (direction)",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            direction = 0;
        }
        let object_loc: Option<Point> = player.get_location(cx)?;
        let existing_object: Option<GameObject> =
            nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, object_loc)?;
        if player.get_world(cx)?.event_chest(cx)?.is_none() {
            if (existing_object.is_some() && (nn(&existing_object)?.get_type(cx)? != 1))
                && ((nn(&existing_object)?.get_id(cx)? != 18) && (nn(&existing_object)?.get_id(cx)? != 17))
            {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Could not enable event chest at {} due to blocking {}.",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        match player.get_location(cx)? {
                            Some(x) => x.to_java_string(cx)?,
                            None => "null".to_string(),
                        },
                        jstr(&nn(&nn(&existing_object)?.get_game_object_def(cx)?)?.get_name(cx)?)
                    )),
                )?;
            } else {
                let mut scenery_id: i32 = 247; // bugged out crystal chest (open)
                if ((player.get_world(cx)?.today(cx)?.get_month_value(cx)? == 10)
                    && (player.get_world(cx)?.today(cx)?.get_day_of_month(cx)? == 31))
                    || ((player.get_world(cx)?.today(cx)?.get_month_value(cx)? == 11)
                        && (player.get_world(cx)?.today(cx)?.get_day_of_month(cx)? == 1))
                {
                    scenery_id = 257; // thematic cauldron for Halloween
                }
                let new_object: GameObject =
                    GameObject::new(cx, player.get_world(cx)?, object_loc, scenery_id, direction, 0)?;
                player.get_world(cx)?.register_game_object(cx, Some(new_object))?;
                player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        SingleEvent::new_with(
                            cx,
                            player.get_world(cx)?,
                            None,
                            time * 60000,
                            "Unregister Event Chest",
                            Rc::new(EventAnon1 {
                                outer: self.rc(),
                                new_object: new_object.clone(),
                                player: player.clone(),
                            }),
                        )?
                        .into(),
                    ),
                )?;
                player.get_world(cx)?.set_event_chest(cx, Some(new_object))?;
                player.message(
                    cx,
                    Some(&format!(
                        "{}Event chest has been enabled at {}.",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        match player.get_location(cx)? {
                            Some(x) => x.to_java_string(cx)?,
                            None => "null".to_string(),
                        }
                    )),
                )?;
            }
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}Event chest at {} has been disabled.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    match nn(&player.get_world(cx)?.event_chest(cx)?)?.get_location(cx)? {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    }
                )),
            )?;
            // TODO: Removing the chest should be a function on world.
            player.get_world(cx)?.unregister_game_object(cx, player.get_world(cx)?.event_chest(cx)?)?;
            player.get_world(cx)?.set_event_chest(cx, None)?;
            player.get_world(cx)?.set_event_chest_radius(cx, 4)?;
        }
        Ok(())
    }
    pub fn toggle_seers_party(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut time: i32 = 0;
        if args.len() >= 1 {
            let caught20: Result<()> = (|| -> Result<()> {
                time = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught20 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (time_in_minutes)",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            time = 60;
        }
        if !nn(&player.get_location(cx)?)?.is_in_seers_party_hall(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}This command can only be run within the vicinity of the seers party hall",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let upstairs: bool = nn(&player.get_location(cx)?)?.is_in_seers_party_hall_upstairs(cx)?;
        let object_loc: Point = if upstairs { Point::new(cx, 495, 1411)? } else { Point::new(cx, 495, 467)? };
        let existing_object: Option<GameObject> =
            nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, Some(object_loc))?;
        if (existing_object.is_some() && (nn(&existing_object)?.get_type(cx)? != 1))
            && ((nn(&existing_object)?.get_id(cx)? != 18) && (nn(&existing_object)?.get_id(cx)? != 17))
        {
            player.message(
                cx,
                Some(&format!(
                    "{}Could not enable seers party hall {} object exists: {}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    (if upstairs { "upstairs".to_string() } else { "downstairs".to_string() }),
                    jstr(&nn(&nn(&existing_object)?.get_game_object_def(cx)?)?.get_name(cx)?)
                )),
            )?;
        } else if (existing_object.is_some() && (nn(&existing_object)?.get_type(cx)? != 1))
            && ((nn(&existing_object)?.get_id(cx)? == 18) || (nn(&existing_object)?.get_id(cx)? == 17))
        {
            player.get_world(cx)?.unregister_game_object(cx, existing_object)?;
            player.message(
                cx,
                Some(&format!(
                    "{}Seers party hall {} has been disabled.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    (if upstairs { "upstairs".to_string() } else { "downstairs".to_string() })
                )),
            )?;
        } else {
            let new_object: GameObject = GameObject::new(cx, player.get_world(cx)?, Some(object_loc), 18, 0, 0)?;
            player.get_world(cx)?.register_game_object(cx, Some(new_object))?;
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                cx,
                Some(
                    SingleEvent::new_with(
                        cx,
                        player.get_world(cx)?,
                        None,
                        time * 60000,
                        "Unregister Seers Party Hall",
                        Rc::new(EventAnon2 {
                            outer: self.rc(),
                            new_object: new_object.clone(),
                            player: player.clone(),
                        }),
                    )?
                    .into(),
                ),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}Seers party hall {} has been enabled.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    (if upstairs { "upstairs".to_string() } else { "downstairs".to_string() })
                )),
            )?;
        }
        Ok(())
    }
    pub fn disable_pvp_event(&self, cx: &Cx, player: Player, command: String) -> Result<()> {
        player.get_world(cx)?.set_event_x(cx, -1)?;
        player.get_world(cx)?.set_event_y(cx, -1)?;
        player.get_world(cx)?.set_event(cx, false)?;
        player.get_world(cx)?.set_event_combat_min(cx, -1)?;
        player.get_world(cx)?.set_event_combat_max(cx, -1)?;
        player.message(
            cx,
            Some(&format!("{}Event disabled", jstr(&cx.statics::<EventStatics>()?.message_prefix.get()))),
        )?;
        player
            .get_world(cx)?
            .get_server(cx)?
            .get_game_logger(cx)?
            .add_query(cx, StaffLog::new(cx, player, 8, Some("Stopped an ongoing event"))?.into())?;
        Ok(())
    }
    pub fn enable_pvp_event(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 4 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [x] [y] [minCb] [maxCb]",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut x: i32 = -1;
        let caught21: Result<()> = (|| -> Result<()> {
            x = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught21 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [x] [y] [minCb] [maxCb]",
                        jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut y: i32 = -1;
        let caught22: Result<()> = (|| -> Result<()> {
            y = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught22 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [x] [y] [minCb] [maxCb]",
                        jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut cb_min: i32 = -1;
        let caught23: Result<()> = (|| -> Result<()> {
            cb_min = text::parse_int(&nn(&args.get(2)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught23 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [x] [y] [minCb] [maxCb]",
                        jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut cb_max: i32 = -1;
        let caught24: Result<()> = (|| -> Result<()> {
            cb_max = text::parse_int(&nn(&args.get(3)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught24 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [x] [y] [minCb] [maxCb]",
                        jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.get_world(cx)?.set_event_x(cx, x)?;
        player.get_world(cx)?.set_event_y(cx, y)?;
        player.get_world(cx)?.set_event(cx, true)?;
        player.get_world(cx)?.set_event_combat_min(cx, cb_min)?;
        player.get_world(cx)?.set_event_combat_max(cx, cb_max)?;
        player.message(
            cx,
            Some(&format!(
                "{}Event enabled: {}, {}, Combat level range: {} - {}",
                jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                x,
                y,
                player.get_world(cx)?.event_combat_min(cx)?,
                player.get_world(cx)?.event_combat_max(cx)?
            )),
        )?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                9,
                Some(&format!(
                    "Created event at: ({}, {}) cb-min: {} cb-max: {}",
                    x,
                    y,
                    player.get_world(cx)?.event_combat_min(cx)?,
                    player.get_world(cx)?.event_combat_max(cx)?
                )),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn change_group_id(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name] OR to set a group",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name] [group_id/group_name]",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        if target_player.is_none() {
            // A player online on another world takes the online path: a deliberate deviation (design §2, D-account-target-elsewhere).
            if elsewhere::online(cx, player, args.get(0)?.as_deref())? {
                self.change_group_id_elsewhere(cx, player, command.clone(), args.clone())?;
                return Ok(());
            }
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if args.len() == 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{}@whi@ has group {}{}{}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_staff_name(cx)?,
                    group::get_staff_prefix(
                        cx,
                        nn(&target_player)?.get_world(cx)?,
                        nn(&target_player)?.get_group_id(cx)?
                    )?,
                    jstr(&group::group_names(cx)?.get(&nn(&target_player)?.get_group_id(cx)?)),
                    (if player.is_dev(cx)? {
                        format!(" ({})", nn(&target_player)?.get_group_id(cx)?)
                    } else {
                        "".to_string()
                    })
                )),
            )?;
        } else if args.len() >= 2 {
            // The staff rules' MANAGE_RANKS, the website's, in place of isAdmin: a deliberate deviation (design §2, D-staff-rules-in-game).
            if !staff_rank::holds(cx, player, StaffRulesCapability::MANAGE_RANKS)? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You do not have permission to modify users' group.",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let mut new_group: i32 = -1;
            let old_group: i32 = nn(&target_player)?.get_group_id(cx)?;
            let mut new_group_name: Option<String> = None;
            let old_group_name: Option<String> = group::group_names(cx)?.get(&old_group);
            let caught25: Result<()> = (|| -> Result<()> {
                new_group = text::parse_int(&nn(&args.get(1)?)?)?;
                new_group_name = group::group_names(cx)?.get(&new_group);
                Ok(())
            })();
            if let Err(e) = caught25 {
                if e.is(Throwable::NumberFormatException) {
                    new_group_name = Some("".to_string());
                    for i in 1..args.len() {
                        new_group_name = Some(format!("{}{} ", jstr(&new_group_name), jstr(&args.get(i)?)));
                    }
                    new_group_name = Some(fastrsc_java::string::trim(&nn(&new_group_name)?).to_string());
                    for entry in group::group_names(cx)?.entries() {
                        if fastrsc_java::string::equals_ignore_case(&nn(&new_group_name)?, &entry.1.clone()) {
                            new_group = entry.0.clone();
                            new_group_name = Some(entry.1.clone());
                            break;
                        }
                    }
                } else {
                    return Err(e);
                }
            }
            if group::group_names(cx)?.get(&new_group).is_none() {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Invalid group_id or group_name",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            if (player.get_group_id(cx)? >= new_group)
                || (player.get_group_id(cx)? >= nn(&target_player)?.get_group_id(cx)?)
            {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You can't to set {}@whi@ to group {}{}{}",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        nn(&target_player)?.get_staff_name(cx)?,
                        group::get_staff_prefix(cx, nn(&target_player)?.get_world(cx)?, new_group)?,
                        jstr(&new_group_name),
                        (if player.is_dev(cx)? { format!(" ({})", new_group) } else { "".to_string() })
                    )),
                )?;
                return Ok(());
            }
            nn(&target_player)?.set_group_id(cx, new_group)?;
            if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
            {
                nn(&target_player)?.message(
                    cx,
                    Some(&format!(
                        "{}{}@whi@ has set your group to {}{}{}",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        player.get_staff_name(cx)?,
                        group::get_staff_prefix(cx, nn(&target_player)?.get_world(cx)?, new_group)?,
                        jstr(&new_group_name),
                        (if nn(&target_player)?.is_dev(cx)? { format!(" ({})", new_group) } else { "".to_string() })
                    )),
                )?;
            }
            player.message(
                cx,
                Some(&format!(
                    "{}Set {}@whi@ to group {}{}{}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_staff_name(cx)?,
                    group::get_staff_prefix(cx, nn(&target_player)?.get_world(cx)?, new_group)?,
                    jstr(&new_group_name),
                    (if player.is_dev(cx)? { format!(" ({})", new_group) } else { "".to_string() })
                )),
            )?;
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    23,
                    Some(&format!(
                        "{} has changed {}'s group to {} from {}",
                        player.get_username(cx)?,
                        nn(&target_player)?.get_username(cx)?,
                        jstr(&new_group_name),
                        jstr(&old_group_name)
                    )),
                )?
                .into(),
            )?;
        }
        Ok(())
    }
    /// {@link #changeGroupId} for a player online on another world (Event.java:986-1058): its name and group the account's
    /// as this world knows them; the change made in the store, which tests the target's group against the staff member's
    /// on the stored rank, and the staff member's lines once it commits; the target told on its own world. A deliberate deviation (design §2, D-account-target-elsewhere).
    pub fn change_group_id_elsewhere(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let target: Option<BackboneAccount> = elsewhere::account(cx, player, args.get(0)?.as_deref())?;
        if target.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if args.len() == 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{}{}@whi@ has group {}{}{}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    group::get_staff_prefix(cx, player.get_world(cx)?, nn(&target)?.group_id(cx)?)?,
                    nn(&target)?.username(cx)?,
                    group::get_staff_prefix(cx, player.get_world(cx)?, nn(&target)?.group_id(cx)?)?,
                    jstr(&group::group_names(cx)?.get(&nn(&target)?.group_id(cx)?)),
                    (if player.is_dev(cx)? { format!(" ({})", nn(&target)?.group_id(cx)?) } else { "".to_string() })
                )),
            )?;
            return Ok(());
        }
        // As changeGroupId's, a deliberate deviation (design §2, D-staff-rules-in-game).
        if !staff_rank::holds(cx, player, StaffRulesCapability::MANAGE_RANKS)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You do not have permission to modify users' group.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut parsed: i32 = -1;
        let mut parsed_name: Option<String> = None;
        let caught26: Result<()> = (|| -> Result<()> {
            parsed = text::parse_int(&nn(&args.get(1)?)?)?;
            parsed_name = group::group_names(cx)?.get(&parsed);
            Ok(())
        })();
        if let Err(e) = caught26 {
            if e.is(Throwable::NumberFormatException) {
                parsed_name = Some("".to_string());
                for i in 1..args.len() {
                    parsed_name = Some(format!("{}{} ", jstr(&parsed_name), jstr(&args.get(i)?)));
                }
                parsed_name = Some(fastrsc_java::string::trim(&nn(&parsed_name)?).to_string());
                for entry in group::group_names(cx)?.entries() {
                    if fastrsc_java::string::equals_ignore_case(&nn(&parsed_name)?, &entry.1.clone()) {
                        parsed = entry.0.clone();
                        parsed_name = Some(entry.1.clone());
                        break;
                    }
                }
            } else {
                return Err(e);
            }
        }
        let new_group: i32 = parsed;
        let new_group_name: Option<String> = parsed_name.clone();
        if group::group_names(cx)?.get(&new_group).is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid group_id or group_name",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if player.get_group_id(cx)? >= new_group {
            player.message(
                cx,
                Some(&format!(
                    "{}You can't to set {}{}@whi@ to group {}{}{}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    group::get_staff_prefix(cx, player.get_world(cx)?, nn(&target)?.group_id(cx)?)?,
                    nn(&target)?.username(cx)?,
                    group::get_staff_prefix(cx, player.get_world(cx)?, new_group)?,
                    jstr(&new_group_name),
                    (if player.is_dev(cx)? { format!(" ({})", new_group) } else { "".to_string() })
                )),
            )?;
            return Ok(());
        }
        // The target's line as setGroupID leaves it, its group the new one; none when the staff member is invisible to it.
        let lines: List<String> = if player.state_is_invisible(cx)? && (player.get_group_id(cx)? < new_group) {
            list![]
        } else {
            list![format!(
                "{}{}@whi@ has set your group to {}{}{}",
                jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                player.get_staff_name(cx)?,
                group::get_staff_prefix(cx, player.get_world(cx)?, new_group)?,
                jstr(&new_group_name),
                (if elsewhere::is_dev(cx, new_group)? { format!(" ({})", new_group) } else { "".to_string() })
            ),]
        };
        elsewhere::change(
            cx,
            player,
            elsewhere::command(
                cx,
                player,
                Some(&nn(&target)?.username(cx)?),
                Some(new_group),
                None,
                list![],
                false,
                "setgroup",
                Some(player.get_group_id(cx)?),
                false,
                lines.clone(),
            )?,
            {
                let player = player;
                let new_group = new_group;
                let new_group_name = new_group_name.clone();
                let this = self.rc();
                move |cx: &Cx, o: CharacterStoreChangeOutcome| -> Result<_> {
                    match o.changed(cx)? {
                        CharacterStoreChanged::NO_ACCOUNT => {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}Invalid name or player is not online",
                                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                                )),
                            )?;
                        }
                        CharacterStoreChanged::REFUSED => {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}You can't to set {}{}@whi@ to group {}{}{}",
                                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                                    group::get_staff_prefix(cx, player.get_world(cx)?, o.before(cx)?.rank(cx)?)?,
                                    o.before(cx)?.username(cx)?,
                                    group::get_staff_prefix(cx, player.get_world(cx)?, new_group)?,
                                    jstr(&new_group_name),
                                    (if player.is_dev(cx)? { format!(" ({})", new_group) } else { "".to_string() })
                                )),
                            )?;
                        }
                        _ => {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}Set {}{}@whi@ to group {}{}{}",
                                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                                    group::get_staff_prefix(cx, player.get_world(cx)?, new_group)?,
                                    o.before(cx)?.username(cx)?,
                                    group::get_staff_prefix(cx, player.get_world(cx)?, new_group)?,
                                    jstr(&new_group_name),
                                    (if player.is_dev(cx)? { format!(" ({})", new_group) } else { "".to_string() })
                                )),
                            )?;
                            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                                cx,
                                StaffLog::new(
                                    cx,
                                    player,
                                    23,
                                    Some(&format!(
                                        "{} has changed {}'s group to {} from {}",
                                        player.get_username(cx)?,
                                        o.before(cx)?.username(cx)?,
                                        jstr(&new_group_name),
                                        jstr(&group::group_names(cx)?.get(&o.before(cx)?.rank(cx)?))
                                    )),
                                )?
                                .into(),
                            )?;
                        }
                    }
                    Ok(())
                }
            },
        )?;
        Ok(())
    }
    pub async fn change_current_stat(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [level] OR ",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [level] OR ",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [level] [stat] OR",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [level] [stat]",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut stat_name: String = unset();
        let mut level: i32 = 0;
        let mut stat: i32 = 0;
        let mut other_player: Option<Player> = None;
        let caught28: Result<()> = 'try28: {
            if args.len() == 1 {
                level = tri!('try28, text::parse_int(&tri!('try28, nn(&tri!('try28, args.get(0))))));
                stat = -1;
                stat_name = "".to_string();
            } else {
                level = tri!('try28, text::parse_int(&tri!('try28, nn(&tri!('try28, args.get(0))))));
                let caught29: Result<()> = async {
                    stat = text::parse_int(&nn(&args.get(1)?)?)?;
                    Ok(())
                }
                .await;
                if let Err(ex) = caught29 {
                    if ex.is(Throwable::NumberFormatException) {
                        stat = tri!('try28, tri!('try28, tri!('try28, tri!('try28, tri!('try28, player.get_world(cx)).get_server(cx)).get_constants(cx)).get_skills(cx)).get_skill_index(cx, &fastrsc_java::string::to_lower_case(&tri!('try28, nn(&tri!('try28, args.get(1)))))));
                        if stat == (-1) {
                            tri!('try28, player.message(cx, Some(&format!("{}Invalid stat", jstr(&tri!('try28, cx.statics::<EventStatics>()).message_prefix.get())))));
                            return Ok(());
                        }
                    } else {
                        break 'try28 Err(ex);
                    }
                }
                let caught30: Result<()> = async {
                    stat_name = player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_constants(cx)?
                        .get_skills(cx)?
                        .get_skill_name(cx, stat)?;
                    Ok(())
                }
                .await;
                if let Err(ex) = caught30 {
                    if ex.is(Throwable::IndexOutOfBoundsException) {
                        tri!('try28, player.message(cx, Some(&format!("{}Invalid stat", jstr(&tri!('try28, cx.statics::<EventStatics>()).message_prefix.get())))));
                        return Ok(());
                    } else {
                        break 'try28 Err(ex);
                    }
                }
            }
            other_player = Some(player);
            Ok(())
        };
        if let Err(ex) = caught28 {
            if ex.is(Throwable::NumberFormatException) {
                other_player = player
                    .get_world(cx)?
                    .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
                if args.len() < 2 {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] [level] OR ",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [level] OR ",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] [level] [stat] OR",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [level] [stat]",
                            jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else if args.len() == 2 {
                    let caught31: Result<()> = async {
                        level = text::parse_int(&nn(&args.get(1)?)?)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught31 {
                        if e.is(Throwable::NumberFormatException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [level] OR ",
                                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [level] OR ",
                                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [level] [stat] OR",
                                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [level] [stat]",
                                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            return Ok(());
                        } else {
                            return Err(e);
                        }
                    }
                    stat = -1;
                    stat_name = "".to_string();
                } else {
                    let caught32: Result<()> = async {
                        level = text::parse_int(&nn(&args.get(1)?)?)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught32 {
                        if e.is(Throwable::NumberFormatException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [level] OR ",
                                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [level] OR ",
                                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [level] [stat] OR",
                                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [level] [stat]",
                                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            return Ok(());
                        } else {
                            return Err(e);
                        }
                    }
                    let caught33: Result<()> = async {
                        stat = text::parse_int(&nn(&args.get(2)?)?)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught33 {
                        if e.is(Throwable::NumberFormatException) {
                            stat = player
                                .get_world(cx)?
                                .get_server(cx)?
                                .get_constants(cx)?
                                .get_skills(cx)?
                                .get_skill_index(cx, &fastrsc_java::string::to_lower_case(&nn(&args.get(2)?)?))?;
                            if stat == (-1) {
                                player.message(
                                    cx,
                                    Some(&format!(
                                        "{}Invalid stat",
                                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                                    )),
                                )?;
                                return Ok(());
                            }
                        } else {
                            return Err(e);
                        }
                    }
                    let caught34: Result<()> = async {
                        stat_name = player
                            .get_world(cx)?
                            .get_server(cx)?
                            .get_constants(cx)?
                            .get_skills(cx)?
                            .get_skill_name(cx, stat)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught34 {
                        if e.is(Throwable::IndexOutOfBoundsException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}Invalid stat",
                                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                                )),
                            )?;
                            return Ok(());
                        } else {
                            return Err(e);
                        }
                    }
                }
            } else {
                return Err(ex);
            }
        }
        if other_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (!player.is_admin(cx)?) && (nn(&other_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not modify other players' stats.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if ((!nn(&other_player)?.is_default_user(cx)?)
            && (nn(&other_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && (player.get_group_id(cx)? >= nn(&other_player)?.get_group_id(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not modify stats of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if stat != (-1) {
            if level < 1 {
                level = 1;
            }
            if level > 255 {
                level = 255;
            }
            nn(&other_player)?.get_skills(cx)?.set_level(cx, stat, level)?;
            nn(&other_player)?.check_equipment(cx).await?;
            player.message(
                cx,
                Some(&format!(
                    "{}You have set {}'s effective {} level {}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    nn(&other_player)?.get_username(cx)?,
                    stat_name,
                    level
                )),
            )?;
            nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            if (nn(&other_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, other_player.map(Into::into))?)
            {
                nn(&other_player)?.message(
                    cx,
                    Some(&format!(
                        "{}Your effective {} level has been set to {} by a staff member",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        stat_name,
                        level
                    )),
                )?;
                nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            }
        } else {
            {
                let mut i: i32 = 0;
                while i < player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_constants(cx)?
                    .get_skills(cx)?
                    .get_skills_count(cx)?
                {
                    nn(&other_player)?.get_skills(cx)?.set_level(cx, i, level)?;
                    i += 1;
                }
            }
            nn(&other_player)?.check_equipment(cx).await?;
            player.message(
                cx,
                Some(&format!(
                    "{}You have set {}'s effective levels to {}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    nn(&other_player)?.get_username(cx)?,
                    level
                )),
            )?;
            nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            if (nn(&other_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, other_player.map(Into::into))?)
            {
                nn(&other_player)?.message(
                    cx,
                    Some(&format!(
                        "{}All of your stats' effective levels have been set to {} by a staff member",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        level
                    )),
                )?;
                nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            }
        }
        Ok(())
    }
    pub fn tell_bad_rf_tele(&self, cx: &Cx, player: Player, command: String) -> Result<()> {
        player.message(
            cx,
            Some(&format!(
                "{}{} [hXXYY] OR",
                jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                fastrsc_java::string::to_upper_case(&command)
            )),
        )?;
        player.message(
            cx,
            Some(&format!(
                "{}{} [hXXYY] [player]",
                jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                fastrsc_java::string::to_upper_case(&command)
            )),
        )?;
        player.message(
            cx,
            Some(&format!(
                "{}{} [hXXYY] [xxyy] OR",
                jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                fastrsc_java::string::to_upper_case(&command)
            )),
        )?;
        player.message(
            cx,
            Some(&format!(
                "{}{} [hXXYY] [xxyy] [player] OR ",
                jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                fastrsc_java::string::to_upper_case(&command)
            )),
        )?;
        Ok(())
    }
    pub fn group_teleport(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [town/player] OR ",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [x] [y] OR",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [town/player] [radius] OR",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [x] [y] [radius]",
                    jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut is_town_or_player: bool = false; // false if input is an X & Y coordinate.
        let mut town: Option<String> = Some("".to_string());
        let mut x: i32 = -1;
        let mut y: i32 = -1;
        let mut radius: i32 = 5;
        let mut original_location: Option<Point> = None;
        let mut teleport_to: Option<Point> = None;
        let is_summon: bool = fastrsc_java::string::to_lower_case(&command).ends_with("to");
        // determine if will be to town/player
        let caught35: Result<()> = 'try35: {
            x = tri!('try35, text::parse_int(&tri!('try35, nn(&tri!('try35, args.get(0))))));
            is_town_or_player = false;
            let mut missing_coord: bool = false;
            if args.len() < 2 {
                // y coordinate not supplied
                missing_coord = true;
            } else {
                let caught36: Result<()> = (|| -> Result<()> {
                    y = text::parse_int(&nn(&args.get(1)?)?)?;
                    Ok(())
                })();
                if let Err(ex1) = caught36 {
                    if ex1.is(Throwable::NumberFormatException) {
                        missing_coord = true;
                    } else {
                        break 'try35 Err(ex1);
                    }
                }
            }
            if missing_coord {
                tri!('try35, player.message(cx, Some(&format!("{}{} [x] [y] OR", jstr(&tri!('try35, cx.statics::<EventStatics>()).bad_syntax_prefix.get()), fastrsc_java::string::to_upper_case(&command)))));
                tri!('try35, player.message(cx, Some(&format!("{}{} [x] [y] [radius]", jstr(&tri!('try35, cx.statics::<EventStatics>()).bad_syntax_prefix.get()), fastrsc_java::string::to_upper_case(&command)))));
                return Ok(());
            }
            if args.len() > 2 {
                // grab radius
                let caught37: Result<()> = (|| -> Result<()> {
                    radius = text::parse_int(&nn(&args.get(2)?)?)?;
                    if radius < 0 {
                        radius = 0;
                    }
                    if radius > 16 {
                        radius = 16;
                    }
                    Ok(())
                })();
                if let Err(ex1) = caught37 {
                    if ex1.is(Throwable::NumberFormatException) {
                        // ignore, use default radius
                    } else {
                        break 'try35 Err(ex1);
                    }
                }
            }
            Ok(())
        };
        if let Err(ex) = caught35 {
            if ex.is(Throwable::NumberFormatException) {
                // town/player
                town = args.get(0)?;
                is_town_or_player = true;
                if args.len() > 1 {
                    // grab radius
                    let caught38: Result<()> = (|| -> Result<()> {
                        radius = text::parse_int(&nn(&args.get(1)?)?)?;
                        if radius < 0 {
                            radius = 0;
                        }
                        if radius > 16 {
                            radius = 16;
                        }
                        Ok(())
                    })();
                    if let Err(ex1) = caught38 {
                        if ex1.is(Throwable::NumberFormatException) {
                            // ignore, use default radius
                        } else {
                            return Err(ex1);
                        }
                    }
                }
            } else {
                return Err(ex);
            }
        }
        if is_town_or_player {
            // Check player first
            let tp_to: Option<Player> =
                player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, town.as_deref())?)?;
            if tp_to.is_none() {
                if (player.is_using38_compatible_client(cx)? || player.is_using39_compatible_client(cx)?)
                    || player.is_using69_compatible_client(cx)?
                {
                    teleport_to = cx
                        .statics::<EventStatics>()?
                        .town_locations_retro
                        .get()
                        .get(&fastrsc_java::string::to_lower_case(&nn(&town)?));
                } else {
                    teleport_to = cx
                        .statics::<EventStatics>()?
                        .town_locations
                        .get()
                        .get(&fastrsc_java::string::to_lower_case(&nn(&town)?));
                }
                if teleport_to.is_none() {
                    player.message(
                        cx,
                        Some(&format!("{}Invalid target", jstr(&cx.statics::<EventStatics>()?.message_prefix.get()))),
                    )?;
                    return Ok(());
                }
            } else {
                if nn(&tp_to)?.is_invisible_to(cx, Some(player.into()))? && (!player.is_admin(cx)?) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}You can not teleport group to an invisible player.",
                            jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                }
                teleport_to = nn(&tp_to)?.get_location(cx)?;
            }
        } else {
            teleport_to = Some(Point::new(cx, x, y)?);
        }
        if !player.get_world(cx)?.within_world(cx, nn(&teleport_to)?.get_x(cx)?, nn(&teleport_to)?.get_y(cx)?)? {
            player.message(
                cx,
                Some(&format!("{}Invalid coordinates", jstr(&cx.statics::<EventStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        if player.is_jailed(cx)? && (!player.is_admin(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not teleport while you are jailed.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        // for performance reasons only search within the players region
        let mut num_teleported: i32 = 0;
        // A copy, a deliberate deviation (design §2, U99): a player teleported within the region is moved and told once.
        for target_player in List::from_vec(player.get_region(cx)?.get_players(cx)?.to_vec()).to_vec() {
            // only teleport those near the staff player
            if !target_player.within_range_point_i32(cx, player.get_location(cx)?, radius)? {
                continue;
            }
            if target_player.equals(cx, Obj::from(player))? {
                continue;
            }
            if (!target_player.is_default_user(cx)?) && (player.get_group_id(cx)? >= target_player.get_group_id(cx)?) {
                // not able to teleport staff member of equal or greater rank
                continue;
            }
            // Same player and command usage, we want to set a return point in order to use either ::return or ::returngroup later
            if is_summon {
                target_player.set_summon_return_point(cx)?;
            }
            original_location = target_player.get_location(cx)?;
            target_player.teleport_i32_i32_bool(
                cx,
                nn(&teleport_to)?.get_x(cx)?,
                nn(&teleport_to)?.get_y(cx)?,
                true,
            )?;
            target_player.reset_following(cx)?;
            if ((target_player.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && (target_player.get_location(cx)? != original_location))
                && (!player.is_invisible_to(cx, Some(target_player.into()))?)
            {
                target_player.message(
                    cx,
                    Some(&format!(
                        "{}You have been teleported to {} from {}",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        match target_player.get_location(cx)? {
                            Some(x) => x.to_java_string(cx)?,
                            None => "null".to_string(),
                        },
                        match original_location {
                            Some(x) => x.to_java_string(cx)?,
                            None => "null".to_string(),
                        }
                    )),
                )?;
            }
            num_teleported += 1;
        }
        if num_teleported > 0 {
            if is_summon {
                player.set_summon_return_point(cx)?;
            }
            original_location = player.get_location(cx)?;
            player.teleport_i32_i32_bool(cx, nn(&teleport_to)?.get_x(cx)?, nn(&teleport_to)?.get_y(cx)?, true)?;
            player.reset_following(cx)?;
            player.message(
                cx,
                Some(&format!(
                    "{}You have teleported local group to {} from nearby {}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    match teleport_to {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    },
                    match original_location {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    }
                )),
            )?;
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    15,
                    Some(&format!(
                        "{} has teleported local group to {} from  nearby {}",
                        player.get_username(cx)?,
                        match teleport_to {
                            Some(x) => x.to_java_string(cx)?,
                            None => "null".to_string(),
                        },
                        match original_location {
                            Some(x) => x.to_java_string(cx)?,
                            None => "null".to_string(),
                        }
                    )),
                )?
                .into(),
            )?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}No nearby players within {} tiles were found in your region",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    radius
                )),
            )?;
        }
        Ok(())
    }
    pub fn return_group(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if !player.is_mod(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not return other players.",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let radius: i32 = 15;
        // for performance reasons only search within the players region
        let mut num_returned: i32 = 0;
        for target_player in player.get_region(cx)?.get_players(cx)?.to_vec() {
            // only return those near the staff player
            if !target_player.within_range_point_i32(cx, player.get_location(cx)?, radius)? {
                continue;
            }
            if target_player.equals(cx, Obj::from(player))? {
                continue;
            }
            if (!target_player.is_default_user(cx)?) && (player.get_group_id(cx)? >= target_player.get_group_id(cx)?) {
                // not able to return staff member of equal or greater rank
                continue;
            }
            if !target_player.was_summoned(cx)? {
                // player was not summoned
                continue;
            }
            target_player.return_from_summon(cx)?;
            if !player.is_invisible_to(cx, Some(target_player.into()))? {
                target_player.message(
                    cx,
                    Some(&format!(
                        "{}You have been returned by {}",
                        jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                        player.get_staff_name(cx)?
                    )),
                )?;
            }
            num_returned += 1;
        }
        if num_returned > 0 {
            let original_location: Option<Point> = player.get_location(cx)?;
            if !player.was_summoned(cx)? {
                // was not summoned
            } else {
                player.return_from_summon(cx)?;
            }
            player.message(
                cx,
                Some(&format!(
                    "{}You have returned local group from nearby {}",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    match original_location {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    }
                )),
            )?;
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    15,
                    Some(&format!(
                        "{} has returned local group from nearby {}",
                        player.get_username(cx)?,
                        match original_location {
                            Some(x) => x.to_java_string(cx)?,
                            None => "null".to_string(),
                        }
                    )),
                )?
                .into(),
            )?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}No nearby players within {} tiles were found in your region",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get()),
                    radius
                )),
            )?;
        }
        Ok(())
    }
    pub fn shuffle_pid(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if (!player.is_admin(cx)?) && (!player.get_config(cx)?.shuffle_pid_order(cx)?) {
            player.message(cx, Some("PID shuffling is administratively disabled!"))?;
            return Ok(());
        }
        if (args.len() == 0) || (!player.is_admin(cx)?) {
            player.get_config(cx)?.set_shuffle_pid_order(cx, true)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_pid_shuffler(cx)?)?.shuffle(cx)?;
            player.message(cx, Some("PID @ran@sHuffLeD"))?;
        }
        if (args.len() == 1) && player.is_admin(cx)? {
            if ((fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "on")
                || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "yes"))
                || (nn(&args.get(0)?)? == "1"))
                || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "true")
            {
                player.get_config(cx)?.set_shuffle_pid_order(cx, true)?;
                player.message(cx, Some("PID shuffling enabled"))?;
            } else if ((fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "off")
                || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "no"))
                || (nn(&args.get(0)?)? == "0"))
                || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "false")
            {
                player.get_config(cx)?.set_shuffle_pid_order(cx, false)?;
                player.message(cx, Some("PID shuffling disabled"))?;
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} (on/off)",
                        jstr(&cx.statics::<EventStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            }
        }
        Ok(())
    }
    pub fn npc_kills(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let target_player: Option<Player> = if args.len() > 0 {
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?
        } else {
            Some(player)
        };
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<EventStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        player.message(cx, Some(&format!("{}", nn(&target_player)?.get_npc_kills(cx)?)))?;
        Ok(())
    }
}
impl CommandTrigger for Event {
    fn block_command(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<bool> {
        // ::setgroup's change of a group asks the staff rules' MANAGE_RANKS too: a deliberate deviation (design §2, D-staff-rules-in-game).
        return Ok(staff_rank::reaches(cx, player, "Event", &command, args.clone(), player.is_event(cx)?)?);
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
            if cx.statics::<EventStatics>()?.message_prefix.get().is_none() {
                cx.statics::<EventStatics>()?.message_prefix.set(nn(&config(cx)?)?.message_prefix(cx)?);
            }
            if cx.statics::<EventStatics>()?.bad_syntax_prefix.get().is_none() {
                cx.statics::<EventStatics>()?.bad_syntax_prefix.set(nn(&config(cx)?)?.bad_syntax_prefix(cx)?);
            }
            if ((((((fastrsc_java::string::equals_ignore_case(&command, "teleport")
                || fastrsc_java::string::equals_ignore_case(&command, "tp"))
                || fastrsc_java::string::equals_ignore_case(&command, "tele"))
                || fastrsc_java::string::equals_ignore_case(&command, "town"))
                || fastrsc_java::string::equals_ignore_case(&command, "goto"))
                || fastrsc_java::string::equals_ignore_case(&command, "tpto"))
                || fastrsc_java::string::equals_ignore_case(&command, "teleportto"))
                || fastrsc_java::string::equals_ignore_case(&command, "tpat")
            {
                self.teleport_command(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "rftele")
                || fastrsc_java::string::equals_ignore_case(&command, "rtele"))
                || fastrsc_java::string::equals_ignore_case(&command, "ftele")
            {
                self.rftele_to_tp(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "return") {
                self.return_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "blink") {
                self.enable_left_click_teleport(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "invisible")
                || fastrsc_java::string::equals_ignore_case(&command, "invis")
            {
                self.enable_invisibility(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "norender")
                || fastrsc_java::string::equals_ignore_case(&command, "renderself")
            {
                self.set_no_render(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "invulnerable")
                || fastrsc_java::string::equals_ignore_case(&command, "invul")
            {
                self.enable_invulnerability(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "seers")
                || fastrsc_java::string::equals_ignore_case(&command, "toggleseers"))
                || fastrsc_java::string::equals_ignore_case(&command, "partyhall"))
                || fastrsc_java::string::equals_ignore_case(&command, "togglepartyhall")
            {
                self.toggle_seers_party(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "eventchest") {
                self.toggle_event_chest(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "stoppvpevent") {
                self.disable_pvp_event(cx, player, command.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setpvpevent")
                || fastrsc_java::string::equals_ignore_case(&command, "startpvpevent")
            {
                self.enable_pvp_event(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "setgroup")
                || fastrsc_java::string::equals_ignore_case(&command, "setrank"))
                || fastrsc_java::string::equals_ignore_case(&command, "group"))
                || fastrsc_java::string::equals_ignore_case(&command, "rank")
            {
                self.change_group_id(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "bank")
                || fastrsc_java::string::equals_ignore_case(&command, "quickbank"))
                && (!player.is_admin(cx)?))
                && (player.get_username_hash(cx)? == data_conversions::username_to_hash(cx, Some("shar"))?)
            {
                // "shar" character only bank access
                player.set_accessing_bank(cx, true)?;
                action_sender::show_bank(cx, player)?;
            } else if ((((((fastrsc_java::string::equals_ignore_case(&command, "currentstat")
                || fastrsc_java::string::equals_ignore_case(&command, "currentstats"))
                || fastrsc_java::string::equals_ignore_case(&command, "setcurrentstat"))
                || fastrsc_java::string::equals_ignore_case(&command, "setcurrentstats"))
                || fastrsc_java::string::equals_ignore_case(&command, "curstat"))
                || fastrsc_java::string::equals_ignore_case(&command, "curstats"))
                || fastrsc_java::string::equals_ignore_case(&command, "setcurstat"))
                || fastrsc_java::string::equals_ignore_case(&command, "setcurstats")
            {
                self.change_current_stat(cx, player, command.clone(), args.clone()).await?;
            } else if (((((((fastrsc_java::string::equals_ignore_case(&command, "possess")
                || fastrsc_java::string::equals_ignore_case(&command, "pos"))
                || fastrsc_java::string::equals_ignore_case(&command, "possessnpc"))
                || fastrsc_java::string::equals_ignore_case(&command, "pnpc"))
                || fastrsc_java::string::equals_ignore_case(&command, "posnpc"))
                || fastrsc_java::string::equals_ignore_case(&command, "pr"))
                || fastrsc_java::string::equals_ignore_case(&command, "possessrandom"))
                || fastrsc_java::string::equals_ignore_case(&command, "possessnext"))
                || fastrsc_java::string::equals_ignore_case(&command, "pn")
            {
                self.possess_mob(cx, player, command.clone(), args.clone())?;
            } else if (((fastrsc_java::string::equals_ignore_case(&command, "lain")
                || fastrsc_java::string::equals_ignore_case(&command, "leapaboutinstantnavigator"))
                || fastrsc_java::string::equals_ignore_case(&command, "hellonavi"))
                || fastrsc_java::string::equals_ignore_case(&command, "becomelain"))
                || fastrsc_java::string::equals_ignore_case(&command, "navi")
            {
                self.leap_about_instant_navigator(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "npctalk")
                || fastrsc_java::string::equals_ignore_case(&command, "npcsay")
            {
                self.npc_talk(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setpidless")
                || fastrsc_java::string::equals_ignore_case(&command, "setpidlesscatching")
            {
                self.set_pidless(cx, player, command.clone(), args.clone())?;
            } else if ((((fastrsc_java::string::equals_ignore_case(&command, "groupteleport")
                || fastrsc_java::string::equals_ignore_case(&command, "grouptele"))
                || fastrsc_java::string::equals_ignore_case(&command, "grouptp"))
                || fastrsc_java::string::equals_ignore_case(&command, "groupteleportto"))
                || fastrsc_java::string::equals_ignore_case(&command, "groupteleto"))
                || fastrsc_java::string::equals_ignore_case(&command, "grouptpto")
            {
                self.group_teleport(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "returngroup")
                || fastrsc_java::string::equals_ignore_case(&command, "grouptele"))
                || fastrsc_java::string::equals_ignore_case(&command, "grouptp")
            {
                self.return_group(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "shufflepid")
                || fastrsc_java::string::equals_ignore_case(&command, "pidshuffle")
            {
                self.shuffle_pid(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "npckills") {
                self.npc_kills(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "reset") {
                self.reset_command(cx, player, args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "weird")
                || fastrsc_java::string::equals_ignore_case(&command, "weirdplayer"))
                || fastrsc_java::string::equals_ignore_case(&command, "stay")
            {
                self.weird_command(cx, player, args.clone())?;
            }
            Ok(())
        })
    }
}
pub struct EventAnon1 {
    outer: Rc<Event>,
    new_object: GameObject,
    player: Player,
}
impl SingleEventHooks for EventAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        // TODO: Removing the chest should be a function on world.
        self.player.get_world(cx)?.unregister_game_object(cx, Some(self.new_object))?;
        self.player.get_world(cx)?.set_event_chest(cx, None)?;
        self.player.get_world(cx)?.set_event_chest_radius(cx, 4)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.Event$1"
    }
}
pub struct EventAnon2 {
    outer: Rc<Event>,
    new_object: GameObject,
    player: Player,
}
impl SingleEventHooks for EventAnon2 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        self.player.get_world(cx)?.unregister_game_object(cx, Some(self.new_object))?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.Event$2"
    }
}
// Karamja middle
// alias
// alias
// alias
// alias
// alias
// alias
// alias
// LAIN is omnipresent, existing everywhere.
