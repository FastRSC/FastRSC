// Translated from fastrsc/content/plugins/authentic/commands/Admins.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::chat_log::ChatLog;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::staff_log::StaffLog;
use fastrsc_content_api::api::database::struct_::player_login_data::PlayerLoginData;
use fastrsc_content_api::api::event::custom::holiday_drop_event::HolidayDropEvent;
use fastrsc_content_api::api::event::custom::hourly_npc_loot_event::HourlyNpcLootEvent;
use fastrsc_content_api::api::event::custom::hourly_reset_event::HourlyResetEvent;
use fastrsc_content_api::api::event::custom::npc_loot_event::NpcLootEvent;
use fastrsc_content_api::api::event::rsc::game_tick_event::GameTickEvent;
use fastrsc_content_api::api::event::rsc::handler::game_event_handler::GameEventHandler;
use fastrsc_content_api::api::event::rsc::impl_::projectile::projectile_event::ProjectileEvent;
use fastrsc_content_api::api::event::rsc::impl_::projectile::range_event_npc::RangeEventNpc;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::external::game_object_loc::GameObjectLoc;
use fastrsc_content_api::api::external::item_definition::ItemDefinition;
use fastrsc_content_api::api::external::item_loc::ItemLoc;
use fastrsc_content_api::api::external::npc_def::NPCDef;
use fastrsc_content_api::api::model::container::inventory::Inventory;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::model::entity::update::damage::Damage;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::model::snapshot::chatlog::Chatlog;
use fastrsc_content_api::api::model::struct_::equip_request::EquipRequest;
use fastrsc_content_api::api::model::struct_::equip_request::RequestType;
use fastrsc_content_api::api::model::struct_::unequip_request::UnequipRequest;
use fastrsc_content_api::api::model::world::region::tile_value::TileValue;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::npcattack;
use fastrsc_content_api::api::plugins::functions::random;
use fastrsc_content_api::api::plugins::triggers::command_trigger::CommandTrigger;
use fastrsc_content_api::api::util::elsewhere;
use fastrsc_content_api::api::util::message_filter;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::staff_rank;
use fastrsc_content_api::api::util::stored_writes;
use fastrsc_content_api::api::util::system_util;
use fastrsc_content_api::ext::java::lang::integer;
use fastrsc_content_api::ext::java::lang::system;
use fastrsc_content_api::ext::java::text::date_format;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

/// The static fields of `Admins` that are no constants, one set per world.
pub struct AdminsStatics {
    pub logger: Field<Logger>,
    pub message_prefix: Field<Option<String>>,
    pub bad_syntax_prefix: Field<Option<String>>,
}
impl Statics for AdminsStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"Admins".to_string())?;
        #[allow(unused_mut)]
        let mut st_message_prefix: Option<String> = None;
        #[allow(unused_mut)]
        let mut st_bad_syntax_prefix: Option<String> = None;
        Ok(AdminsStatics {
            logger: Field::new(st_logger),
            message_prefix: Field::new(st_message_prefix),
            bad_syntax_prefix: Field::new(st_bad_syntax_prefix),
        })
    }
}
pub struct Admins {
    me: Weak<Admins>,
    pub pet_owner_a: Field<Option<Player>>,
}
impl Admins {
    pub fn new(cx: &Cx) -> Result<Rc<Admins>> {
        #[allow(unused_mut)]
        let mut this_pet_owner_a: Option<Player> = None;
        Ok(Rc::new_cyclic(|me| Admins { me: me.clone(), pet_owner_a: Field::new(this_pet_owner_a) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Admins> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_random_location(&self, cx: &Cx, player: Player) -> Result<Point> {
        let location: Point =
            point::location(cx, data_conversions::random(cx, 48, 91)?, data_conversions::random(cx, 575, 717)?)?;
        if !formulae::is_f2_p_location(cx, location)? {
            return Ok(self.get_random_location(cx, player)?);
        }
        /*
         * TileValue tile = player.getWorld().getTile(location.getX(),
         * location.getY()); if (tile.) { return getRandomLocation(); }
         */
        let value: Option<TileValue> = player.get_world(cx)?.get_tile(cx, location.get_x(cx)?, location.get_y(cx)?)?;
        if ((((nn(&value)?.diag_wall_val(cx)? as i32) != 0) || ((nn(&value)?.horizontal_wall_val(cx)? as i32) != 0))
            || ((nn(&value)?.vertical_wall_val(cx)? as i32) != 0))
            || ((nn(&value)?.overlay(cx)? as i32) != 0)
        {
            return Ok(self.get_random_location(cx, player)?);
        }
        return Ok(location);
    }
    pub fn follow_player(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.remove_attribute(cx, "follow_target")?;
            player.message(
                cx,
                Some(&format!("{}Stopped following.", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        let target_name: Option<String> = args.get(0)?;
        player.set_attribute(cx, "follow_target", Obj::from(target_name.clone()))?;
        player.message(
            cx,
            Some(&format!(
                "{}Now following {} (teleporting when >10 tiles away).",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                jstr(&target_name)
            )),
        )?;
        Ok(())
    }
    pub fn sql_error_reporting_test(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        //It may seem pointless to have a test command for this, but, this is actually a really helpful and safe way of testing the error logging service. This is an admin command not a developer command, since this is used by admins for testing that the webhook works as expected.
        let caught1: Result<()> = (|| -> Result<()> {
            return Err(Fault::with(Throwable::RuntimeException, "This is just a test, please ignore:".to_string()));
            Ok(())
        })();
        if let Err(ex) = caught1 {
            if ex.is(Throwable::Exception) {
                if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some()
                    && player.get_config(cx)?.want_discord_general_logging(cx)?
                {
                    nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                        .error_log_stack_trace(cx, ex.clone())?;
                    player.message(cx, Some("Invoked sqlErrorReportingTest."))?;
                } else {
                    player.message(cx, Some("Discord service is null or WANT_DISCORD_GENERAL_LOGGING is false."))?;
                }
            } else {
                return Err(ex);
            }
        }
        Ok(())
    }
    pub fn set_downtime_report_millis(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut new_minimum_milliseconds_before_report: i32 = 1000;
        let caught2: Result<()> = (|| -> Result<()> {
            new_minimum_milliseconds_before_report = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught2 {
            if ex.is(Throwable::NumberFormatException) || ex.is(Throwable::ArrayIndexOutOfBoundsException) {
                player.message(cx, Some("give a number please."))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.get_config(cx)?.set_discord_downtime_reports_milliseconds_down_before_report(
            cx,
            new_minimum_milliseconds_before_report as i64,
        )?;
        player.message(
            cx,
            Some(&format!(
                "set player.getConfig().DISCORD_DOWNTIME_REPORTS_MILLISECONDS_DOWN_BEFORE_REPORT to {}",
                player.get_config(cx)?.discord_downtime_reports_milliseconds_down_before_report(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn set_monitor_timeout_millis(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut new_timeout_millis: i32 = 100;
        let caught3: Result<()> = (|| -> Result<()> {
            new_timeout_millis = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught3 {
            if ex.is(Throwable::NumberFormatException) || ex.is(Throwable::ArrayIndexOutOfBoundsException) {
                player.message(cx, Some("give a number please."))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.get_config(cx)?.set_monitor_ip_timeout(cx, new_timeout_millis)?;
        player.message(
            cx,
            Some(&format!(
                "set player.getConfig().MONITOR_IP_TIMEOUT to {}",
                player.get_config(cx)?.monitor_ip_timeout(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn set_downtime_monitor_ip(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() == 0 {
            player.message(
                cx,
                Some(&format!("The current MONITOR_IP is {}", jstr(&player.get_config(cx)?.monitor_ip(cx)?))),
            )?;
            return Ok(());
        }
        player.get_config(cx)?.set_monitor_ip(cx, args.get(0)?)?;
        player.message(cx, Some(&format!("Set MONITOR_IP to {}", jstr(&player.get_config(cx)?.monitor_ip(cx)?))))?;
        Ok(())
    }
    pub fn set_downtime_monitor_automatic_shutdown(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() == 0 {
            player.message(
                cx,
                Some(&format!(
                    "The current MONITOR_AUTOMATIC_SHUTDOWN is {}",
                    player.get_config(cx)?.monitor_automatic_shutdown(cx)?
                )),
            )?;
            return Ok(());
        }
        let input: String = fastrsc_java::string::to_lower_case(&nn(&args.get(0)?)?);
        let mut automatic_shutdown: bool = false;
        if (input == "true") || (input == "yes") {
            automatic_shutdown = true;
        } else if (input == "false") || (input == "no") {
            automatic_shutdown = false;
        } else {
            player.message(cx, Some("Invalid input. Please use true/false or yes/no."))?;
            return Ok(());
        }
        player.get_config(cx)?.set_monitor_automatic_shutdown(cx, automatic_shutdown)?;
        player.message(cx, Some(&format!("Set MONITOR_AUTOMATIC_SHUTDOWN to {}", automatic_shutdown)))?;
        Ok(())
    }
    pub fn set_pid_shuffling_schedule(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() == 1 {
            let caught4: Result<()> = 'try4: {
                let before: i32 = tri!('try4, tri!('try4, player.get_config(cx)).shuffle_pid_order_interval(cx));
                tri!('try4, tri!('try4, player.get_config(cx)).set_shuffle_pid_order_interval(cx, tri!('try4, text::parse_int(&tri!('try4, nn(&tri!('try4, args.get(0))))))));
                tri!('try4, player.message(cx, Some(&format!("PID shuffling interval set from {} to {}", before, tri!('try4, tri!('try4, player.get_config(cx)).shuffle_pid_order_interval(cx))))));
                return Ok(());
                Ok(())
            };
            if let Err(ignored) = caught4 {
                if ignored.is(Throwable::NumberFormatException) {
                } else {
                    return Err(ignored);
                }
            }
        }
        player.message(
            cx,
            Some(&format!(
                "{}{} [Number of ticks between shuffles]",
                jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                fastrsc_java::string::to_upper_case(&command)
            )),
        )?;
        Ok(())
    }
    pub fn set_max_players_per_ip(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut new_max_players: i32 = 10;
        let caught5: Result<()> = (|| -> Result<()> {
            new_max_players = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught5 {
            if ex.is(Throwable::NumberFormatException) || ex.is(Throwable::ArrayIndexOutOfBoundsException) {
                player.message(cx, Some("give a number please."))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.get_config(cx)?.set_max_players_per_ip(cx, new_max_players)?;
        player.message(
            cx,
            Some(&format!(
                "set player.getConfig().MAX_PLAYERS_PER_IP to {}",
                player.get_config(cx)?.max_players_per_ip(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn set_global_cooldown(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut new_max_players: i32 = 10;
        let caught6: Result<()> = (|| -> Result<()> {
            new_max_players = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught6 {
            if ex.is(Throwable::NumberFormatException) || ex.is(Throwable::ArrayIndexOutOfBoundsException) {
                player.message(cx, Some("give a number please."))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.get_config(cx)?.set_global_message_cooldown(cx, new_max_players)?;
        player.message(
            cx,
            Some(&format!(
                "set player.getConfig().GLOBAL_MESSAGE_COOLDOWN to {}",
                player.get_config(cx)?.global_message_cooldown(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn set_global_level_req(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut new_max_players: i32 = 10;
        let caught7: Result<()> = (|| -> Result<()> {
            new_max_players = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught7 {
            if ex.is(Throwable::NumberFormatException) || ex.is(Throwable::ArrayIndexOutOfBoundsException) {
                player.message(cx, Some("give a number please."))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.get_config(cx)?.set_global_message_total_level_req(cx, new_max_players)?;
        player.message(
            cx,
            Some(&format!(
                "set player.getConfig().GLOBAL_MESSAGE_TOTAL_LEVEL_REQ to {}",
                player.get_config(cx)?.global_message_total_level_req(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn set_max_connections_per_second(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut new_max_connections_per_second: i32 = 10;
        let caught8: Result<()> = (|| -> Result<()> {
            new_max_connections_per_second = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught8 {
            if ex.is(Throwable::NumberFormatException) || ex.is(Throwable::ArrayIndexOutOfBoundsException) {
                player.message(cx, Some("give a number please."))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.get_config(cx)?.set_max_connections_per_second(cx, new_max_connections_per_second)?;
        player.message(
            cx,
            Some(&format!(
                "set player.getConfig().MAX_CONNECTIONS_PER_SECOND to {}",
                player.get_config(cx)?.max_connections_per_second(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn set_max_connections_per_ip(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut new_max_connections_per_ip: i32 = 10;
        let caught9: Result<()> = (|| -> Result<()> {
            new_max_connections_per_ip = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught9 {
            if ex.is(Throwable::NumberFormatException) || ex.is(Throwable::ArrayIndexOutOfBoundsException) {
                player.message(cx, Some("give a number please."))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.get_config(cx)?.set_max_connections_per_ip(cx, new_max_connections_per_ip)?;
        player.message(
            cx,
            Some(&format!(
                "set player.getConfig().MAX_CONNECTIONS_PER_IP to {}",
                player.get_config(cx)?.max_connections_per_ip(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn save_all(&self, cx: &Cx, player: Player) -> Result<()> {
        let mut count: i32 = 0;
        for player_to_save in player.get_world(cx)?.get_players(cx)?.to_vec() {
            player_to_save.save(cx, false, true)?;
            count += 1;
        }
        player.message(
            cx,
            Some(&format!(
                "{}Saved {} players on server!",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                count
            )),
        )?;
        Ok(())
    }
    pub fn cabbage_halloween_drop(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if !nn(&config(cx)?)?.batch_progression(cx)? {
            // TODO: this should actually check if max item id allows halloween cracker
            player.message(cx, Some("This command is only for cabbage config."))?;
            return Ok(());
        }
        let events: List<GameTickEvent> =
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.get_events(cx)?;
        for event in events.to_vec() {
            if !(cx.instance_of::<HolidayDropEvent>(event)) {
                continue;
            }
            player.message(
                cx,
                Some(&format!(
                    "{}There is already a holiday drop running!",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        // Check syntax is OK
        if (args.len() < 2) || (args.len() > 3) {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [hours] [minute] (delay)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut count: i32 = 0;
        let caught10: Result<()> = (|| -> Result<()> {
            count = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught10 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [hours] [minute] (delay)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut minute: i32 = 0;
        let caught11: Result<()> = (|| -> Result<()> {
            minute = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught11 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [hours] [minute] (delay)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        // Run Holiday Events
        let new_args: Arr<Option<String>> = Arr::filled(3, None)?;
        new_args.set(0, args.get(0)?)?;
        new_args.set(1, args.get(1)?)?;
        new_args.set(2, Some("1289".to_string()))?;
        // Scythe
        self.start_holiday_drop(cx, player, command.clone(), new_args.clone(), true)?;
        let mut delay: i32 = 30;
        let caught12: Result<()> = (|| -> Result<()> {
            delay = text::parse_int(&nn(&args.get(2)?)?)?;
            if (delay < 0) || (delay > 60) {
                delay = 30;
                player.message(cx, Some("Bad value sent for delay. Using 30 minutes instead. ::stopholidaydrop if this is not acceptable."))?;
            }
            Ok(())
        })();
        if let Err(ex) = caught12 {
            if ex.is(Throwable::NumberFormatException) {
            } else if ex.is(Throwable::ArrayIndexOutOfBoundsException) {
            } else {
                return Err(ex);
            }
        }
        new_args.set(1, Some(text::format("%d", &[Arg::Int((minute + delay) % 60)])?))?;
        new_args.set(2, Some("1330".to_string()))?;
        // Halloween Cracker
        self.start_holiday_drop(cx, player, command.clone(), new_args.clone(), true)?;
        Ok(())
    }
    pub fn start_holiday_drop(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
        allow_multiple: bool,
    ) -> Result<()> {
        if args.len() < 3 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [hours] [minute] [item_id] ...",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut execution_count: i32 = 0;
        let caught13: Result<()> = (|| -> Result<()> {
            execution_count = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught13 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [hours] [minute] [item_id] ...",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut minute: i32 = 0;
        let caught14: Result<()> = (|| -> Result<()> {
            minute = text::parse_int(&nn(&args.get(1)?)?)?;
            if (minute < 0) || (minute > 60) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}The minute of the hour must be between 0 and 60",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
            }
            Ok(())
        })();
        if let Err(ex) = caught14 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [hours] [minute] [item_id] ...",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let items: List<i32> = List::new();
        for i in 2..args.len() {
            let mut item_id: i32 = 0;
            let caught15: Result<()> = (|| -> Result<()> {
                item_id = text::parse_int(&nn(&args.get(i)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught15 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [hours] [minute] [item_id] ...",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
            items.add(item_id);
        }
        let events: List<GameTickEvent> =
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.get_events(cx)?;
        if !allow_multiple {
            for event in events.to_vec() {
                if !(cx.instance_of::<HolidayDropEvent>(event)) {
                    continue;
                }
                player.message(
                    cx,
                    Some(&format!(
                        "{}There is already a holiday drop running!",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
        }
        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(HolidayDropEvent::new(cx, player.get_world(cx)?, execution_count, minute, items.clone())?.into()),
        )?;
        player.message(
            cx,
            Some(&format!("{}Starting holiday drop!", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
        )?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                21,
                Some(&format!("{}Started holiday drop", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn stop_holiday_drop(&self, cx: &Cx, player: Player) -> Result<()> {
        let events: List<GameTickEvent> =
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.get_events(cx)?;
        for event in events.to_vec() {
            if !(cx.instance_of::<HolidayDropEvent>(event)) {
                continue;
            }
            event.stop(cx)?;
            player.message(
                cx,
                Some(&format!("{}Stopping holiday drop!", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    21,
                    Some(&format!(
                        "{}Stopped holiday drop",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?
                .into(),
            )?;
        }
        Ok(())
    }
    pub fn fake_crystal_chest(&self, cx: &Cx, player: Player, args: Arr<String>) -> Result<()> {
        let mut loot: String;
        let all_loot: Map<String, i32> = Map::hash();
        let max_attempts: i32 = text::parse_int(&args.get(0)?)?;
        let mut percent: i32 = 0;
        for i in 0..max_attempts {
            loot = "None".to_string();
            percent = data_conversions::random(cx, 0, 100)?;
            if percent <= 70 {
                loot = "SpinachRollAnd2000Coins".to_string();
            }
            if percent < 60 {
                loot = "SwordfishCertsAnd1000Coins".to_string();
            }
            if percent < 30 {
                loot = "Runes".to_string();
            }
            if percent < 14 {
                loot = "CutRubyAndDiamond".to_string();
            }
            if percent < 12 {
                loot = "30IronCerts".to_string();
            }
            if percent < 10 {
                loot = "20CoalCerts".to_string();
            }
            if percent < 9 {
                loot = "3RuneBars".to_string();
            }
            if percent < 4 {
                if data_conversions::random(cx, 0, 1)? == 1 {
                    loot = "LoopHalfKeyAnd750Coins".to_string();
                } else {
                    loot = "TeethHalfKeyAnd750Coins".to_string();
                }
            }
            if percent < 2 {
                loot = "AddySquare".to_string();
            }
            if percent < 1 {
                loot = "RuneLegs".to_string();
            }
            if all_loot.get(&loot.clone()).is_none() {
                all_loot.put(loot.clone(), 1);
            } else {
                all_loot.put(loot.clone(), nn(&all_loot.get(&loot.clone()))? + 1);
            }
        }
        system::out(cx)?.println(cx, &jstr(&List::from_vec(all_loot.entries()).to_array()))?;
        Ok(())
    }
    pub fn spawn_ground_item(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if (args.len() < 1) || (args.len() == 4) {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id] (respawn_time) (amount) (x) (y)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let caught16: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught16 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id] (respawn_time) (amount) (x) (y)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut respawn_time: i32 = 0;
        if args.len() >= 3 {
            let caught17: Result<()> = (|| -> Result<()> {
                respawn_time = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught17 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] (respawn_time) (amount) (x) (y)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            respawn_time = 188000;
        }
        let mut amount: i32 = 0;
        if args.len() >= 3 {
            let caught18: Result<()> = (|| -> Result<()> {
                amount = text::parse_int(&nn(&args.get(2)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught18 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] (respawn_time) (amount) (x) (y)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            amount = 1;
        }
        let mut x: i32 = 0;
        if args.len() >= 4 {
            let caught19: Result<()> = (|| -> Result<()> {
                x = text::parse_int(&nn(&args.get(3)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught19 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] (respawn_time) (amount) (x) (y)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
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
        let mut y: i32 = 0;
        if args.len() >= 5 {
            let caught20: Result<()> = (|| -> Result<()> {
                y = text::parse_int(&nn(&args.get(4)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught20 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] (respawn_time) (amount) (x) (y)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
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
        let item_location: Point = Point::new(cx, x, y)?;
        if ((nn(&player.get_world(cx)?.get_tile_point(cx, Some(item_location))?)?.traversal_mask(cx)? as i32) & 64) != 0
        {
            player.message(
                cx,
                Some(&format!(
                    "{}Can not place a ground item here",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?.is_none() {
            player.message(
                cx,
                Some(&format!("{}Invalid item id", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        if !player.get_world(cx)?.within_world(cx, x, y)? {
            player.message(
                cx,
                Some(&format!("{}Invalid coordinates", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        let item: ItemLoc = ItemLoc::new(cx, id, x, y, amount, respawn_time)?;
        let caught21: Result<()> = (|| -> Result<()> {
            player.get_world(cx)?.get_server(cx)?.get_database(cx)?.add_item_spawn(cx, item)?;
            Ok(())
        })();
        if let Err(ex) = caught21 {
            if ex.is(Throwable::GameDatabaseException) {
                cx.statics::<AdminsStatics>()?.logger.get().catching(cx, ex.clone())?;
                player.message(cx, Some(&format!("Database Error! {}", jstr(&ex.get_message()))))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.get_world(cx)?.register_item(cx, GroundItem::new_world_item_loc(cx, player.get_world(cx)?, item)?)?;
        player.message(
            cx,
            Some(&format!(
                "{}Added ground item to database: {} with item ID {} at {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                nn(&player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_entity_handler(cx)?
                    .get_item_def(cx, item.get_id(cx)?)?)?
                .get_name(cx)?,
                item.get_id(cx)?,
                item_location.to_java_string(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn remove_ground_item(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() == 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (x) (y)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut x: i32 = -1;
        if args.len() >= 1 {
            let caught22: Result<()> = (|| -> Result<()> {
                x = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught22 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (x) (y)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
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
            let caught23: Result<()> = (|| -> Result<()> {
                y = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught23 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (x) (y)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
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
                Some(&format!("{}Invalid coordinates", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        let item_location: Point = Point::new(cx, x, y)?;
        let itemr: Option<GroundItem> = nn(&player.get_view_area(cx)?)?.get_ground_item(cx, item_location)?;
        if itemr.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}There is no ground item at coordinates {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    item_location.to_java_string(cx)?
                )),
            )?;
            return Ok(());
        }
        let caught24: Result<()> = (|| -> Result<()> {
            player.get_world(cx)?.get_server(cx)?.get_database(cx)?.remove_item_spawn(cx, nn(&itemr)?.get_loc(cx)?)?;
            Ok(())
        })();
        if let Err(ex) = caught24 {
            if ex.is(Throwable::GameDatabaseException) {
                cx.statics::<AdminsStatics>()?.logger.get().catching(cx, ex.clone())?;
                player.message(cx, Some(&format!("Database Error! {}", jstr(&ex.get_message()))))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.message(
            cx,
            Some(&format!(
                "{}Removed ground item from database: {} with item ID {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                nn(&nn(&itemr)?.get_def(cx)?)?.get_name(cx)?,
                nn(&itemr)?.get_id(cx)?
            )),
        )?;
        player.get_world(cx)?.unregister_item(cx, itemr)?;
        Ok(())
    }
    pub fn server_restart(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let mut seconds: i32 = 300;
        if args.len() > 0 {
            let caught25: Result<()> = (|| -> Result<()> {
                seconds = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught25 {
                if e.is(Throwable::NumberFormatException) {
                } else {
                    return Err(e);
                }
            }
        }
        seconds = if seconds < 30 { 30 } else { seconds };
        let _ = player.get_world(cx)?.get_server(cx)?.restart(cx, seconds)?;
        Ok(())
    }
    pub fn clear_ip_bans(&self, cx: &Cx, player: Player) -> Result<()> {
        let removed_ip_addresses: i32 = player.get_world(cx)?.get_server(cx)?.clear_all_ip_bans(cx)?;
        player.message(
            cx,
            Some(&format!(
                "{}Cleared {} from the Banned IP Table.",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                removed_ip_addresses
            )),
        )?;
        Ok(())
    }
    pub fn view_ip_ban(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (ip)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let ip_to_check: Option<String> = args.get(0)?;
        let ip_bans: Map<String, i64> =
            nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.get_ip_bans(cx)?;
        if ip_bans.contains_key(&nn(&ip_to_check)?) {
            let ban_timestamp: Option<i64> = ip_bans.get(&nn(&ip_to_check)?);
            let ban_date: String = if (ban_timestamp == Some((-1))) {
                "Never".to_string()
            } else {
                date_format::get_instance(cx)?.format(cx, Obj::from(ban_timestamp))?
            };
            player.message(
                cx,
                Some(&format!(
                    "{}IP {} is banned. Unban date: {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    jstr(&ip_to_check),
                    ban_date
                )),
            )?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}IP {} is not banned.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    jstr(&ip_to_check)
                )),
            )?;
        }
        Ok(())
    }
    pub fn view_ip_bans_list(&self, cx: &Cx, player: Player) -> Result<()> {
        let ip_bans: Map<String, i64> =
            nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.get_ip_bans(cx)?;
        if ip_bans.is_empty() {
            player.message(
                cx,
                Some(&format!(
                    "{}There are no banned IPs.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "{}The following IPs are currently banned: ",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
            )),
        )?;
        let mut sb: StringBuilder = StringBuilder::new();
        let mut count: i32 = 0;
        for ip in ip_bans.keys() {
            sb.append(&ip);
            count += 1;
            //Append a comma only if this is not the last IP in the group of three and not the last IP overall
            if ((count % 3) != 0) && (count != ip_bans.size()) {
                sb.append(", ");
            }
            if ((count % 3) == 0) || (count == ip_bans.size()) {
                player.message(cx, Some(&jstr(&sb)))?;
                sb = StringBuilder::new(); //Reset the StringBuilder for the next line
            }
        }
        Ok(())
    }
    pub fn view_ip_mute(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (ip)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let ip_to_check: Option<String> = args.get(0)?;
        let ip_mutes: Map<String, i64> =
            nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.get_ip_mutes(cx)?;
        if ip_mutes.contains_key(&nn(&ip_to_check)?) {
            let mute_timestamp: Option<i64> = ip_mutes.get(&nn(&ip_to_check)?);
            let mute_date: String = if (mute_timestamp == Some((-1))) {
                "Never".to_string()
            } else {
                date_format::get_instance(cx)?.format(cx, Obj::from(mute_timestamp))?
            };
            player.message(
                cx,
                Some(&format!(
                    "{}IP {} is muted. Unmute date: {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    jstr(&ip_to_check),
                    mute_date
                )),
            )?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}IP {} is not muted.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    jstr(&ip_to_check)
                )),
            )?;
        }
        Ok(())
    }
    pub fn view_ip_mutes_list(&self, cx: &Cx, player: Player) -> Result<()> {
        let ip_mutes: Map<String, i64> =
            nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.get_ip_mutes(cx)?;
        if ip_mutes.is_empty() {
            player.message(
                cx,
                Some(&format!("{}There are no muted IPs.", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "{}The following IPs are currently muted: ",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
            )),
        )?;
        let mut sb: StringBuilder = StringBuilder::new();
        let mut count: i32 = 0;
        for ip in ip_mutes.keys() {
            sb.append(&ip);
            count += 1;
            //Append a comma only if this is not the last IP in the group of three and not the last IP overall
            if ((count % 3) != 0) && (count != ip_mutes.size()) {
                sb.append(", ");
            }
            if ((count % 3) == 0) || (count == ip_mutes.size()) {
                player.message(cx, Some(&jstr(&sb)))?;
                sb = StringBuilder::new(); //Reset the StringBuilder for the next line
            }
        }
        Ok(())
    }
    pub fn clear_ip_mutes(&self, cx: &Cx, player: Player) -> Result<()> {
        let removed_ip_addresses: i32 = player.get_world(cx)?.get_server(cx)?.clear_all_ip_mutes(cx)?;
        player.message(
            cx,
            Some(&format!(
                "{}Cleared {} from the Muted IP Table.",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                removed_ip_addresses
            )),
        )?;
        Ok(())
    }
    pub fn recalc_logged_in_counts(&self, cx: &Cx, player: Player) -> Result<()> {
        let fixed_ips: i32 = player.get_world(cx)?.get_server(cx)?.recalculate_logged_in_counts(cx)?;
        player.message(
            cx,
            Some(&format!(
                "{}Fixed lingering loggedInCounts for {} IP address{}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                fixed_ips,
                (if fixed_ips != 1 { "es.".to_string() } else { ".".to_string() })
            )),
        )?;
        Ok(())
    }
    pub fn obtain_logged_in_counts(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let ip: Option<String> = if args.len() >= 1 { args.get(0)? } else { Some("127.0.0.1".to_string()) };
        let counts: i32 = player.get_world(cx)?.get_server(cx)?.get_players_count(cx, ip.as_deref())?;
        player.message(
            cx,
            Some(&format!(
                "{}Found {} players for IP address {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                counts,
                jstr(&ip)
            )),
        )?;
        Ok(())
    }
    pub fn server_shutdown(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let mut seconds: i32 = 300;
        if args.len() > 0 {
            let caught26: Result<()> = (|| -> Result<()> {
                seconds = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught26 {
                if e.is(Throwable::NumberFormatException) {
                } else {
                    return Err(e);
                }
            }
        }
        seconds = if seconds < 30 { 30 } else { seconds };
        cx.statics::<AdminsStatics>()?
            .logger
            .get()
            .info(cx, &format!("Server shutdown requested by Admin {}", player.get_username(cx)?))?;
        let _ = player.get_world(cx)?.get_server(cx)?.shutdown(cx, seconds)?;
        Ok(())
    }
    pub fn server_update(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let mut reason: StringBuilder = StringBuilder::new();
        let mut seconds: i32 = 300; // 5 minutes
        if args.len() > 0 {
            for i in 0..args.len() {
                if i == 0 {
                    let caught27: Result<()> = (|| -> Result<()> {
                        seconds = text::parse_int(&nn(&args.get(i)?)?)?;
                        Ok(())
                    })();
                    if let Err(e) = caught27 {
                        if e.is(Throwable::Exception) {
                            reason.append(&args.get(i)?).append(" ");
                        } else {
                            return Err(e);
                        }
                    }
                } else {
                    reason.append(&args.get(i)?).append(" ");
                }
            }
            if args.len() > 1 {
                reason = StringBuilder::from(&reason.substring(0, reason.length() - 1)?);
            }
        }
        let minutes: i32 = seconds / 60;
        let remainder: i32 = seconds % 60;
        let message: String = format!(
            "The server will be shutting down for updates in {}{}{}",
            (if minutes > 0 {
                format!("{} minute{} ", minutes, (if minutes > 1 { "s".to_string() } else { "".to_string() }))
            } else {
                "".to_string()
            }),
            (if remainder > 0 {
                format!("{} second{}", remainder, (if remainder > 1 { "s".to_string() } else { "".to_string() }))
            } else {
                "".to_string()
            }),
            (if jstr(&reason) == "" { "".to_string() } else { format!(": % % {}", jstr(&reason)) })
        );
        cx.statics::<AdminsStatics>()?
            .logger
            .get()
            .info(cx, &format!("Server update requested by Admin {}", player.get_username(cx)?))?;
        let _ = player.get_world(cx)?.get_server(cx)?.close_process(cx, seconds, &message)?;
        Ok(())
        // Services.lookup(DatabaseManager.class).addQuery(new
        // StaffLog(player, 7));
    }
    pub fn give_mod_tools(&self, cx: &Cx, player: Player) -> Result<()> {
        self.give_if_not_have(cx, player, ItemId::INFO_DOCUMENT)?;
        self.give_if_not_have(cx, player, ItemId::RESETCRYSTAL)?;
        self.give_if_not_have(cx, player, ItemId::SUPERCHISEL)?;
        self.give_if_not_have(cx, player, ItemId::BALL_OF_WOOL)?; // can be used on superchisel or fluffs
        self.give_if_not_have(cx, player, ItemId::GERTRUDES_CAT)?;
        self.give_if_not_have(cx, player, ItemId::DIGSITE_INFO)?;
        Ok(())
    }
    pub fn give_tools(&self, cx: &Cx, player: Player) -> Result<()> {
        self.give_if_not_have(cx, player, ItemId::RUNE_PICKAXE)?;
        self.give_if_not_have(cx, player, ItemId::RUNE_AXE)?;
        self.give_if_not_have(cx, player, ItemId::HARPOON)?;
        self.give_if_not_have(cx, player, ItemId::SLEEPING_BAG)?;
        Ok(())
    }
    pub fn give_if_not_have(&self, cx: &Cx, player: Player, item: ItemId) -> Result<()> {
        let i: Inventory = player.get_carried_items(cx)?.get_inventory(cx)?;
        {
            if !i.has_catalog_id(cx, item.id())? {
                let _ = i.add(cx, Some(Item::new_i32_i32(cx, item.id(), 1)?))?;
            }
        }
        Ok(())
    }
    pub fn get_item_id(&self, cx: &Cx, player: Player, arg: Option<String>) -> Result<i32> {
        let mut id: i32 = 0;
        let caught28: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&arg)?)?;
            Ok(())
        })();
        if let Err(ex) = caught28 {
            if ex.is(Throwable::NumberFormatException) {
                let item: ItemId = ItemId::get_by_name(cx, arg.clone())?;
                if item == ItemId::NOTHING {
                    return Err(Fault::with(Throwable::Exception, "Invalid item id".to_string()));
                } else {
                    id = item.id();
                }
            } else {
                return Err(ex);
            }
        }
        if player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?.is_none() {
            return Err(Fault::with(Throwable::Exception, "Invalid item id".to_string()));
        }
        return Ok(id);
    }
    pub fn spawn_item_inventory(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
        noted: bool,
    ) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id or ItemId name] (amount) (player)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let caught29: Result<()> = (|| -> Result<()> {
            id = self.get_item_id(cx, player, args.get(0)?)?;
            Ok(())
        })();
        if let Err(e) = caught29 {
            if e.is(Throwable::Exception) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id or ItemId name] (amount) (player)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        let mut amount: i32 = 0;
        if args.len() >= 2 {
            // An amount that is no number ends the command, a deliberate deviation (design §2, U80).
            let caught30: Result<()> = (|| -> Result<()> {
                amount = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught30 {
                if e.is(Throwable::NumberFormatException) {
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            amount = 1;
        }
        let mut p: Option<Player> = None;
        if args.len() >= 3 {
            p = player
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(2)?.as_deref())?)?;
        } else {
            p = Some(player);
        }
        if p.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut success_adding_item: bool = false;
        if nn(&nn(&p)?.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?)?
            .is_stackable(cx)?
        {
            success_adding_item =
                nn(&p)?.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new_i32_i32(cx, id, amount)?))?;
        } else if noted
            && nn(&nn(&p)?.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?)?
                .is_noteable(cx)?
        {
            success_adding_item = nn(&p)?
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new_i32_i32_bool(cx, id, amount, true)?))?;
        } else {
            {
                let mut i: i32 = 0;
                while i < amount {
                    if !nn(&nn(&p)?.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?)?
                        .is_stackable(cx)?
                    {
                        if amount > 30 {
                            // Prevents too many un-stackable items from being spawned and crashing clients in the local area.
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}Invalid amount specified. Please spawn 30 or less of that item.",
                                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                                )),
                            )?;
                            return Ok(());
                        }
                    }
                    success_adding_item = nn(&p)?
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32(cx, id, 1)?))?;
                    i += 1;
                }
            }
        }
        if success_adding_item {
            player.message(
                cx,
                Some(&format!(
                    "{}You have spawned {} {} to {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    amount,
                    nn(&nn(&p)?.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?)?
                        .get_name(cx)?,
                    nn(&p)?.get_username(cx)?
                )),
            )?;
            if (player.get_username_hash(cx)? != nn(&p)?.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, p.map(Into::into))?)
            {
                nn(&p)?.message(
                    cx,
                    Some(&format!(
                        "{}A staff member has given you {} {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        amount,
                        nn(&nn(&p)?.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?)?
                            .get_name(cx)?
                    )),
                )?;
            }
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}Something went wrong spawning {} {} to {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    amount,
                    nn(&nn(&p)?.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?)?
                        .get_name(cx)?,
                    nn(&p)?.get_username(cx)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn give_lemons(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let mut lemon_recipient: Option<Player> = None;
        if args.len() >= 1 {
            lemon_recipient = player
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        } else {
            lemon_recipient = Some(player);
        }
        if lemon_recipient.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let lemon_ids: Arr<i32> = arr![ItemId::LEMON.id(), ItemId::LEMON_SLICES.id(), ItemId::DICED_LEMON.id(),];
        let lemons: Arr<char> = arr!['L', 'E', 'M', 'O', 'N', 'S', '!',];
        let lemon_message: StringBuilder = StringBuilder::new();
        for i in 0..5 {
            for lemon_letter in lemons.to_vec() {
                if random(cx, 0, 4)? == 0 {
                    lemon_message.append("@ora@");
                } else {
                    lemon_message.append("@yel@");
                }
                lemon_message.append(lemon_letter);
            }
            lemon_message.append(" ");
        }
        if player.get_config(cx)?.based_map_data(cx)? >= 51 {
            // 51 should be the version of maps used 2002-12-12, when Lemons were released
            let lemons_to_give: i32 =
                nn(&lemon_recipient)?.get_carried_items(cx)?.get_inventory(cx)?.get_free_slots(cx)?;
            for i in 0..lemons_to_give {
                let _ = nn(&lemon_recipient)?
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new_i32_i32(cx, lemon_ids.get(random(cx, 0, 2)?)?, 1)?))?;
            }
        }
        player.player_server_message(cx, MessageType::QUEST, Some(&jstr(&lemon_message)))?;
        nn(&lemon_recipient)?.player_server_message(cx, MessageType::QUEST, Some(&jstr(&lemon_message)))?;
        Ok(())
    }
    pub fn spawn_item_bank(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id or ItemId name] (amount) (player)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let caught31: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught31 {
            if ex.is(Throwable::NumberFormatException) {
                let item: ItemId = ItemId::get_by_name(cx, args.get(0)?)?;
                if item == ItemId::NOTHING {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id or ItemId name] (amount) (player)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    id = item.id();
                }
            } else {
                return Err(ex);
            }
        }
        if player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?.is_none() {
            player.message(
                cx,
                Some(&format!("{}Invalid item id", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        let mut amount: i32 = 0;
        if args.len() >= 2 {
            let caught32: Result<()> = (|| -> Result<()> {
                amount = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught32 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id or ItemId name] (amount) (player)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            amount = 1;
        }
        let mut p: Option<Player> = None;
        if args.len() >= 3 {
            p = player
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(2)?.as_deref())?)?;
        } else {
            p = Some(player);
        }
        if p.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let _ = nn(&nn(&p)?.get_bank(cx)?)?.add(cx, Item::new_i32_i32(cx, id, amount)?)?;
        player.message(
            cx,
            Some(&format!(
                "{}You have spawned to bank {} {} to {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                amount,
                nn(&nn(&p)?.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?)?
                    .get_name(cx)?,
                nn(&p)?.get_username(cx)?
            )),
        )?;
        if (player.get_username_hash(cx)? != nn(&p)?.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, p.map(Into::into))?)
        {
            nn(&p)?.message(
                cx,
                Some(&format!(
                    "{}A staff member has added to your bank {} {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    amount,
                    nn(&nn(&p)?.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?)?
                        .get_name(cx)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn spawn_item_bank_fill(&self, cx: &Cx, player: Player) -> Result<()> {
        {
            let mut i: i32 = 0;
            while i
                < (if player.get_world(cx)?.get_server(cx)?.get_config(cx)?.want_custom_banks(cx)? {
                    ItemId::MAX_CUSTOM
                } else {
                    192
                })
            {
                let _ = nn(&player.get_bank(cx)?)?.add_item_bool(cx, Item::new_i32_i32(cx, i, 50)?, false)?;
                i += 1;
            }
        }
        player.message(cx, Some("Added bank items."))?;
        Ok(())
    }
    pub async fn remove_item_bank_all(
        &self,
        cx: &Cx,
        player: Player,
        mut target_player_name: Option<String>,
    ) -> Result<()> {
        let target_player: Option<Player> = player
            .get_world(cx)?
            .get_player(cx, data_conversions::username_to_hash(cx, target_player_name.as_deref())?)?;
        // Note: Admins are not prohibited from wiping the banks of anyone, even other Admins.
        // If this is a problem, please do not rank people you don't trust to become Admins.
        let mut success: bool = false;
        if target_player.is_some() {
            // player is currently online
            {
                while nn(&nn(&target_player)?.get_bank(cx)?)?.size(cx)? > 0 {
                    let item: Option<Item> = nn(&nn(&target_player)?.get_bank(cx)?)?.get(cx, 0)?;
                    let _ = nn(&nn(&target_player)?.get_bank(cx)?)?.remove_item_bool(cx, item, false)?;
                }
            }
            if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
            {
                nn(&target_player)?.message(
                    cx,
                    Some(&format!(
                        "{}Your bank has been wiped by an admin",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
            }
            success = true;
        } else {
            // player is offline
            target_player_name =
                Some(text::replace_all(&text::replace_all(&nn(&target_player_name)?, "\\.", " ")?, "_", " ")?);
            // A character online on another world is not offline: a deliberate deviation (design §2, D-stored-writes-held).
            if stored_writes::held_elsewhere(cx, player, target_player_name.as_deref())? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Could not find player; invalid name.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let mut bank: List<Item> = unset();
            let caught33: Result<()> = async {
                bank = nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                    .retrieve_player_bank(cx, target_player_name.as_deref())
                    .await?;
                Ok(())
            }
            .await;
            if let Err(e) = caught33 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Could not find player; invalid name.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            // delete items
            let caught34: Result<()> = async {
                for bank_item in bank.to_vec() {
                    player.get_world(cx)?.get_server(cx)?.get_database(cx)?.item_purge(cx, bank_item)?;
                }
                Ok(())
            }
            .await;
            if let Err(e) = caught34 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Database Error! Check the logs.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<AdminsStatics>()?.logger.get().error(cx, Obj::from(e.clone()))?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            // A removal the store refused, a world having taken the character since the check above, answers as that check does: a deliberate deviation (design §2, D-stored-writes-held).
            if stored_writes::removals_refused(cx, player, target_player_name.as_deref()).await? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Could not find player; invalid name.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            // verify success
            let caught35: Result<()> = async {
                let size_after: i32 = nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                    .retrieve_player_bank(cx, target_player_name.as_deref())
                    .await?
                    .size();
                if size_after == 0 {
                    success = true;
                } else {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Bank size changed from {} unique items to {} item slots still used.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                            bank.size(),
                            size_after
                        )),
                    )?;
                }
                Ok(())
            }
            .await;
            if let Err(e) = caught35 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Database Error! (Could not verify bank wipe). Check the logs.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<AdminsStatics>()?.logger.get().error(cx, Obj::from(e.clone()))?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        }
        if success {
            player.message(
                cx,
                Some(&format!(
                    "{}Wiped bank of {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    jstr(&target_player_name)
                )),
            )?;
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    22,
                    Some(&format!(
                        "{}Successfully wiped the bank of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?
                .into(),
            )?;
        } else {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    22,
                    Some(&format!(
                        "{}Unsuccessfully wiped the bank of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?
                .into(),
            )?;
        }
        Ok(())
    }
    pub fn open_auction_house(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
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
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        action_sender::send_open_auction_house(cx, target_player)?;
        Ok(())
    }
    pub fn spawn_item_best_in_slot(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.get_inventory(cx)?.full(cx)? {
            player.message(cx, Some("Need at least one free inventory space."))?;
        } else {
            let mut bis_list: List<Item>;
            let mut for_retro_config: bool = false;
            if nn(&config(cx)?)?.want_custom_sprites(cx)? && nn(&config(cx)?)?.want_equipment_tab(cx)? {
                bis_list = list![
                    Item::new(cx, ItemId::LARGE_DRAGON_HELMET.id())?,
                    if player.is_male(cx)? {
                        Item::new(cx, ItemId::DRAGON_PLATE_MAIL_BODY.id())?
                    } else {
                        Item::new(cx, ItemId::DRAGON_PLATE_MAIL_TOP.id())?
                    },
                    if player.is_male(cx)? {
                        Item::new(cx, ItemId::DRAGON_PLATE_MAIL_LEGS.id())?
                    } else {
                        Item::new(cx, ItemId::DRAGON_PLATED_SKIRT.id())?
                    },
                    Item::new(cx, ItemId::CHARGED_DRAGONSTONE_AMULET.id())?,
                    Item::new(cx, ItemId::ATTACK_CAPE.id())?,
                    Item::new(cx, ItemId::RING_OF_WEALTH.id())?,
                    Item::new(cx, ItemId::DRAGON_2_HANDED_SWORD.id())?,
                ];
            } else {
                if !player.get_config(cx)?.influence_instead_qp(cx)? {
                    bis_list = list![
                        Item::new(cx, ItemId::DRAGON_MEDIUM_HELMET.id())?,
                        if player.is_male(cx)? {
                            Item::new(cx, ItemId::RUNE_PLATE_MAIL_BODY.id())?
                        } else {
                            Item::new(cx, ItemId::RUNE_PLATE_MAIL_TOP.id())?
                        },
                        if player.is_male(cx)? {
                            Item::new(cx, ItemId::RUNE_PLATE_MAIL_LEGS.id())?
                        } else {
                            Item::new(cx, ItemId::RUNE_SKIRT.id())?
                        },
                        Item::new(cx, ItemId::CHARGED_DRAGONSTONE_AMULET.id())?,
                        Item::new(cx, ItemId::CAPE_OF_LEGENDS.id())?,
                        Item::new(cx, ItemId::DRAGON_AXE.id())?,
                        Item::new(cx, ItemId::DRAGON_SQUARE_SHIELD.id())?,
                    ];
                } else {
                    for_retro_config = true;
                    let supports_plate_tops: bool = ((player.get_config(cx)?.restrict_item_id(cx)? >= 313)
                        || (player.get_config(cx)?.restrict_item_id(cx)? == (-1)))
                        && (player.get_client_limitations(cx)?.max_item_id(cx)? >= 313);
                    // //
                    // assumption clients will be able to support metal skirts
                    // probably safe because was the case since Feb 2001 clients
                    // //
                    let supports_enchanted_amulets: bool = ((player.get_config(cx)?.restrict_item_id(cx)? >= 317)
                        || (player.get_config(cx)?.restrict_item_id(cx)? == (-1)))
                        && (player.get_client_limitations(cx)?.max_item_id(cx)? >= 317);
                    bis_list = list![
                        Item::new(cx, ItemId::LARGE_RUNE_HELMET.id())?,
                        if (player.is_male(cx)? || (!supports_plate_tops)) {
                            Item::new(cx, ItemId::ADAMANTITE_PLATE_MAIL_BODY.id())?
                        } else {
                            Item::new(cx, ItemId::ADAMANTITE_PLATE_MAIL_TOP.id())?
                        },
                        if player.is_male(cx)? {
                            Item::new(cx, ItemId::ADAMANTITE_PLATE_MAIL_LEGS.id())?
                        } else {
                            Item::new(cx, ItemId::ADAMANTITE_PLATED_SKIRT.id())?
                        },
                        if supports_enchanted_amulets {
                            Item::new(cx, ItemId::DIAMOND_AMULET_OF_POWER.id())?
                        } else {
                            Item::new(cx, ItemId::AMULET_OF_ACCURACY.id())?
                        },
                        Item::new(cx, ItemId::BLUE_CAPE.id())?,
                        Item::new(cx, ItemId::RUNE_BATTLE_AXE.id())?,
                        Item::new(cx, ItemId::ADAMANTITE_KITE_SHIELD.id())?,
                    ];
                }
            }
            let quests_to_complete: List<i32> = List::new();
            let skills_to_level: List<i32> = List::new();
            if !for_retro_config {
                quests_to_complete.add_all(&list![
                    fastrsc_content_api::api::constants::quests::LEGENDS_QUEST,
                    fastrsc_content_api::api::constants::quests::HEROS_QUEST,
                    fastrsc_content_api::api::constants::quests::DRAGON_SLAYER,
                ]);
            }
            skills_to_level.add_all(&list![
                skill::attack(cx)?.id(cx)?,
                skill::defense(cx)?.id(cx)?,
                skill::strength(cx)?.id(cx)?,
                skill::hits(cx)?.id(cx)?,
                skill::ranged(cx)?.id(cx)?,
            ]);
            if !player.get_config(cx)?.divided_good_evil(cx)? {
                skills_to_level.add_all(&list![skill::prayer(cx)?.id(cx)?, skill::magic(cx)?.id(cx)?,]);
            } else {
                skills_to_level.add_all(&list![
                    skill::praygood(cx)?.id(cx)?,
                    skill::prayevil(cx)?.id(cx)?,
                    skill::goodmagic(cx)?.id(cx)?,
                    skill::evilmagic(cx)?.id(cx)?,
                ]);
            }
            for skill in skills_to_level.to_vec() {
                if player.get_skills(cx)?.get_max_stat(cx, skill)?
                    < player.get_world(cx)?.get_server(cx)?.get_config(cx)?.player_level_limit(cx)?
                {
                    player.get_skills(cx)?.set_level_to(
                        cx,
                        skill,
                        player.get_world(cx)?.get_server(cx)?.get_config(cx)?.player_level_limit(cx)?,
                    )?;
                    player.get_skills(cx)?.set_level(
                        cx,
                        skill,
                        player.get_world(cx)?.get_server(cx)?.get_config(cx)?.player_level_limit(cx)?,
                    )?;
                }
            }
            for quest in quests_to_complete.to_vec() {
                if player.get_quest_stage(cx, quest)?
                    != fastrsc_content_api::api::constants::quests::QUEST_STAGE_COMPLETED
                {
                    player.update_quest_stage(
                        cx,
                        quest,
                        fastrsc_content_api::api::constants::quests::QUEST_STAGE_COMPLETED,
                    )?;
                    player.message(
                        cx,
                        Some(&text::format("Congratulations, you completed quest %s.", &[Arg::Int(quest)])?),
                    )?;
                    //TODO: use quest name instead
                }
            }
            for item in bis_list.to_vec() {
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(item))?;
                let get_item: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                    cx,
                    player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .get_last_index_by_id_i32(cx, item.get_catalog_id(cx)?)?,
                )?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_equipment(cx)?
                    .equip_item(cx, EquipRequest::new(cx, player, get_item, RequestType::FROM_INVENTORY, false)?)?;
            }
            player.play_sound(cx, "click")?;
        }
        Ok(())
    }
    pub fn restore_player_hits(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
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
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        nn(&target_player)?.get_update_flags(cx)?.set_damage(
            cx,
            Damage::new(
                cx,
                target_player.map(Into::into),
                nn(&target_player)?.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?
                    - nn(&target_player)?.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?,
            )?,
        )?;
        nn(&target_player)?.get_skills(cx)?.normalize(cx, skill::hits(cx)?.id(cx)?)?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}You have been healed by an admin",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}Healed: {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn restore_player_prayer(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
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
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        nn(&target_player)?.get_skills(cx)?.normalize(cx, skill::prayer(cx)?.id(cx)?)?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}Your prayer has been recharged by an admin",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}Recharged: {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn restore_player_hits2(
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
                    "{}{} [name] [hp]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_player: Option<Player> = if args.len() > 1 {
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?
        } else {
            Some(player)
        };
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    "{}You can not set hp of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut new_hits: i32 = 0;
        let caught36: Result<()> = (|| -> Result<()> {
            new_hits = text::parse_int(&nn(&args.get(if args.len() > 1 { 1 } else { 0 })?)?)?;
            Ok(())
        })();
        if let Err(e) = caught36 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} (name) [hp]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        if new_hits > nn(&target_player)?.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)? {
            new_hits = nn(&target_player)?.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?;
        }
        if new_hits < 0 {
            new_hits = 0;
        }
        nn(&target_player)?.get_update_flags(cx)?.set_damage(
            cx,
            Damage::new(
                cx,
                target_player.map(Into::into),
                nn(&target_player)?.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? - new_hits,
            )?,
        )?;
        nn(&target_player)?.get_skills(cx)?.set_level(cx, skill::hits(cx)?.id(cx)?, new_hits)?;
        if nn(&target_player)?.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? <= 0 {
            nn(&target_player)?.killed_by(cx, Some(player.into()))?;
        }
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}Your hits have been set to {} by an admin",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    new_hits
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}Set {}'s hits to {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                new_hits
            )),
        )?;
        Ok(())
    }
    pub fn restore_player_prayer2(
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
                    "{}{} [name] [prayer]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_player: Option<Player> = if args.len() > 1 {
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?
        } else {
            Some(player)
        };
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    "{}You can not set prayer of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut new_prayer: i32 = 0;
        let caught37: Result<()> = (|| -> Result<()> {
            new_prayer = text::parse_int(&nn(&args.get(if args.len() > 1 { 1 } else { 0 })?)?)?;
            Ok(())
        })();
        if let Err(e) = caught37 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} (name) [prayer]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        if new_prayer > nn(&target_player)?.get_skills(cx)?.get_max_stat(cx, skill::prayer(cx)?.id(cx)?)? {
            new_prayer = nn(&target_player)?.get_skills(cx)?.get_max_stat(cx, skill::prayer(cx)?.id(cx)?)?;
        }
        if new_prayer < 0 {
            new_prayer = 0;
        }
        nn(&target_player)?.get_skills(cx)?.set_level(cx, skill::prayer(cx)?.id(cx)?, new_prayer)?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}Your prayer has been set to {} by an admin",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    new_prayer
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}Set {}'s prayer to {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                new_prayer
            )),
        )?;
        Ok(())
    }
    pub fn kill_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    "{}You can not kill a staff member of equal or greater rank.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        nn(&target_player)?.get_update_flags(cx)?.set_damage(
            cx,
            Damage::new(
                cx,
                target_player.map(Into::into),
                nn(&target_player)?.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?,
            )?,
        )?;
        nn(&target_player)?.get_skills(cx)?.set_level(cx, skill::hits(cx)?.id(cx)?, 0)?;
        nn(&target_player)?.killed_by(cx, Some(player.into()))?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}You have been killed by an admin",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}Killed {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn damage_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name] [amount]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut damage: i32 = 0;
        let caught38: Result<()> = (|| -> Result<()> {
            damage = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        })();
        if let Err(e) = caught38 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [name] [amount]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        if ((!nn(&target_player)?.is_default_user(cx)?)
            && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && (player.get_group_id(cx)? >= nn(&target_player)?.get_group_id(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not damage a staff member of equal or greater rank.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        nn(&target_player)?
            .get_update_flags(cx)?
            .set_damage(cx, Damage::new(cx, target_player.map(Into::into), damage)?)?;
        nn(&target_player)?.get_skills(cx)?.subtract_level(cx, skill::hits(cx)?.id(cx)?, damage)?;
        if nn(&target_player)?.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? <= 0 {
            nn(&target_player)?.killed_by(cx, Some(player.into()))?;
        }
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}You have been taken {} damage from an admin",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    damage
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}Damaged {} {} hits",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                damage
            )),
        )?;
        Ok(())
    }
    pub async fn remove_item_bank(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() < 3 {
            player.message(
                cx,
                Some(&format!(
                    "{}{}  [id or ItemId name] [amount] [player] (alert)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id_to_remove: i32 = 0;
        let caught39: Result<()> = async {
            id_to_remove = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        }
        .await;
        if let Err(ex) = caught39 {
            if ex.is(Throwable::NumberFormatException) {
                let item: ItemId = ItemId::get_by_name(cx, args.get(0)?)?;
                if item == ItemId::NOTHING {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id or ItemId name] [amount] [player] (alert)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    id_to_remove = item.id();
                }
            } else {
                return Err(ex);
            }
        }
        let mut amount_to_remove: i32 = 0;
        let caught40: Result<()> = async {
            amount_to_remove = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        }
        .await;
        if let Err(ex) = caught40 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id or ItemId name] [amount] [player] (alert)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut success: bool = false;
        let mut removed_count: i32 = 0;
        let mut alert: bool = false;
        if args.len() == 4 {
            let caught41: Result<()> = async {
                alert = data_conversions::parse_boolean(cx, args.get(3)?.as_deref())?;
                Ok(())
            }
            .await;
            if let Err(ex) = caught41 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id or ItemId name] [amount] [player] (alert)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut target_player_name: Option<String> = args.get(2)?;
        let target_player: Option<Player> = player
            .get_world(cx)?
            .get_player(cx, data_conversions::username_to_hash(cx, target_player_name.as_deref())?)?;
        if target_player.is_some() {
            // player is online
            {
                let items: Option<List<Item>> = nn(&nn(&target_player)?.get_bank(cx)?)?.get_items(cx)?;
                let mut cur_item: Item;
                {
                    let mut i: i32 = nn(&items)?.size() - 1;
                    while i >= 0 {
                        cur_item = nn(&items)?.get(i)?;
                        if (cur_item.get_catalog_id(cx)? == id_to_remove) && (removed_count < amount_to_remove) {
                            let available: i32 = cur_item.get_amount(cx)?;
                            if available > 1 {
                                let to_remove: i32 = amount_to_remove.min(available);
                                if nn(&nn(&target_player)?.get_bank(cx)?)?
                                    .remove_item(cx, Item::new_i32_i32(cx, cur_item.get_catalog_id(cx)?, to_remove)?)?
                                {
                                    removed_count += to_remove;
                                }
                            } else {
                                if nn(&nn(&target_player)?.get_bank(cx)?)?.remove_item(cx, cur_item)? {
                                    removed_count += 1;
                                }
                            }
                        }
                        i -= 1;
                    }
                }
            }
            if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?) && alert {
                nn(&target_player)?.message(
                    cx,
                    Some(&format!(
                        "{}Your bank has had items removed by an admin",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
            }
            if removed_count > 0 {
                success = true;
            }
        } else {
            // player is offline
            let mut bank: List<Item> = unset();
            target_player_name =
                Some(text::replace_all(&text::replace_all(&nn(&target_player_name)?, "\\.", " ")?, "_", " ")?);
            // A character online on another world is not offline: a deliberate deviation (design §2, D-stored-writes-held).
            if stored_writes::held_elsewhere(cx, player, target_player_name.as_deref())? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Could not find player; invalid name.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let caught42: Result<()> = async {
                bank = nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                    .retrieve_player_bank(cx, target_player_name.as_deref())
                    .await?;
                Ok(())
            }
            .await;
            if let Err(e) = caught42 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Could not find player; invalid name.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            // delete items
            let caught43: Result<()> = 'try43: {
                let player_id: i32 = tri!('try43, tri!('try43, tri!('try43, tri!('try43, player.get_world(cx)).get_server(cx)).get_database(cx)).player_id_from_username(cx, target_player_name.as_deref()));
                if player_id == (-1) {
                    break 'try43 Err(Fault::with(Throwable::GameDatabaseException, "Admins".to_string()));
                }
                for cur_item in bank.to_vec() {
                    if removed_count >= amount_to_remove {
                        break;
                    }
                    if (tri!('try43, cur_item.get_catalog_id(cx)) == id_to_remove) && (removed_count < amount_to_remove)
                    {
                        let available: i32 = tri!('try43, cur_item.get_amount(cx));
                        let to_remove: i32 = (amount_to_remove - removed_count).min(available);
                        if available > 1 {
                            if amount_to_remove > (available - 1) {
                                tri!('try43, player.message(cx, Some(&format!("{}Could not remove partial stack of item from offline player.", jstr(&tri!('try43, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                                tri!('try43, player.message(cx, Some(&format!("{}Try setting the amount to remove to {} or less if you would like to continue.", jstr(&tri!('try43, cx.statics::<AdminsStatics>()).message_prefix.get()), available))));
                                return Ok(());
                            }
                            tri!('try43, tri!('try43, tri!('try43, tri!('try43, player.get_world(cx)).get_server(cx)).get_database(cx)).bank_remove_partial_stack(cx, player_id, cur_item, to_remove));
                            removed_count += to_remove;
                        } else if available == 1 {
                            tri!('try43, tri!('try43, tri!('try43, tri!('try43, player.get_world(cx)).get_server(cx)).get_database(cx)).bank_remove(cx, player_id, cur_item));
                            removed_count += to_remove;
                        }
                    }
                }
                Ok(())
            };
            if let Err(e) = caught43 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Database Error! Check the logs.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<AdminsStatics>()?.logger.get().error(cx, Obj::from(e.clone()))?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            // A removal the store refused, a world having taken the character since the check above, answers as that check does: a deliberate deviation (design §2, D-stored-writes-held).
            if stored_writes::removals_refused(cx, player, target_player_name.as_deref()).await? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Could not find player; invalid name.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            // verify success
            let caught44: Result<()> = async {
                let size_after: i32 = nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                    .retrieve_player_bank(cx, target_player_name.as_deref())
                    .await?
                    .size();
                if size_after == bank.size() {
                    success = false;
                } else {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Bank size changed from {} unique items to {} item slots still used.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                            bank.size(),
                            size_after
                        )),
                    )?;
                }
                if removed_count > 0 {
                    success = true;
                }
                Ok(())
            }
            .await;
            if let Err(e) = caught44 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Database Error! (Could not verify bank item removal). Check the logs.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<AdminsStatics>()?.logger.get().error(cx, Obj::from(e.clone()))?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        }
        if success {
            if removed_count < amount_to_remove {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Successfully removed {}/{} {} from the bank of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        removed_count,
                        amount_to_remove,
                        jstr(&args.get(0)?),
                        jstr(&target_player_name)
                    )),
                )?;
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Successfully removed {} {} from the bank of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        removed_count,
                        jstr(&args.get(0)?),
                        jstr(&target_player_name)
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
                        "{}Successfully removed items from bank of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?
                .into(),
            )?;
        } else {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    22,
                    Some(&format!(
                        "{}Unsuccessfully removed items from bank of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?
                .into(),
            )?;
        }
        Ok(())
    }
    pub async fn remove_item_inventory(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() < 3 {
            player.message(
                cx,
                Some(&format!(
                    "{}{}  [id or ItemId name] [amount] [player] (alert)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id_to_remove: i32 = 0;
        let caught45: Result<()> = async {
            id_to_remove = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        }
        .await;
        if let Err(ex) = caught45 {
            if ex.is(Throwable::NumberFormatException) {
                let item: ItemId = ItemId::get_by_name(cx, args.get(0)?)?;
                if item == ItemId::NOTHING {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id or ItemId name] [amount] [player] (alert)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    id_to_remove = item.id();
                }
            } else {
                return Err(ex);
            }
        }
        let mut amount_to_remove: i32 = 0;
        let caught46: Result<()> = async {
            amount_to_remove = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        }
        .await;
        if let Err(ex) = caught46 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id or ItemId name] [amount] [player] (alert)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut success: bool = false;
        let mut removed_count: i32 = 0;
        let mut alert: bool = false;
        if args.len() == 4 {
            let caught47: Result<()> = async {
                alert = data_conversions::parse_boolean(cx, args.get(3)?.as_deref())?;
                Ok(())
            }
            .await;
            if let Err(ex) = caught47 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id or ItemId name] [amount] [player] (alert)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut target_player_name: Option<String> = args.get(2)?;
        let target_player: Option<Player> = player
            .get_world(cx)?
            .get_player(cx, data_conversions::username_to_hash(cx, target_player_name.as_deref())?)?;
        if target_player.is_some() {
            // player is online
            {
                let items: List<Item> = nn(&target_player)?.get_carried_items(cx)?.get_inventory(cx)?.get_items(cx)?;
                let mut cur_item: Item;
                {
                    let mut i: i32 = items.size() - 1;
                    while i >= 0 {
                        cur_item = items.get(i)?;
                        if (cur_item.get_catalog_id(cx)? == id_to_remove) && (removed_count < amount_to_remove) {
                            let available: i32 = cur_item.get_amount(cx)?;
                            if available > 1 {
                                let to_remove: i32 = amount_to_remove.min(available);
                                let _ = nn(&target_player)?.get_carried_items(cx)?.remove(
                                    cx,
                                    Some(Item::new_i32_i32(cx, cur_item.get_catalog_id(cx)?, to_remove)?),
                                )?;
                                removed_count += to_remove;
                            } else {
                                let _ = nn(&target_player)?.get_carried_items(cx)?.remove(cx, Some(cur_item))?;
                                removed_count += 1;
                            }
                        }
                        i -= 1;
                    }
                }
            }
            if nn(&target_player)?.get_config(cx)?.want_equipment_tab(cx)? {
                {
                    {
                        let mut i: i32 = 0;
                        while i < fastrsc_content_api::api::model::container::equipment::SLOT_COUNT {
                            'next48: {
                                let equipped: Option<Item> =
                                    nn(&target_player)?.get_carried_items(cx)?.get_equipment(cx)?.get(cx, i)?;
                                if equipped.is_none() {
                                    break 'next48;
                                }
                                if (nn(&equipped)?.get_catalog_id(cx)? == id_to_remove)
                                    && (removed_count < amount_to_remove)
                                {
                                    let available: i32 = nn(&equipped)?.get_amount(cx)?;
                                    if available > 1 {
                                        let to_remove: i32 = amount_to_remove.min(available);
                                        if amount_to_remove >= available {
                                            let _ = nn(&target_player)?.get_carried_items(cx)?.get_equipment(cx)?.unequip_item(cx, UnequipRequest::new(cx, target_player, equipped, fastrsc_content_api::api::model::struct_::unequip_request::RequestType::FROM_EQUIPMENT, false)?, true)?;
                                        } else {
                                            let _ = nn(&target_player)?.get_carried_items(cx)?.remove(
                                                cx,
                                                Some(Item::new_i32_i32(
                                                    cx,
                                                    nn(&equipped)?.get_catalog_id(cx)?,
                                                    to_remove,
                                                )?),
                                            )?;
                                            removed_count += to_remove;
                                        }
                                    } else {
                                        let _ = nn(&target_player)?.get_carried_items(cx)?.get_equipment(cx)?.unequip_item(cx, UnequipRequest::new(cx, target_player, equipped, fastrsc_content_api::api::model::struct_::unequip_request::RequestType::FROM_EQUIPMENT, false)?, true)?;
                                        let _ = nn(&target_player)?.get_carried_items(cx)?.remove(cx, equipped)?;
                                        removed_count += 1;
                                    }
                                }
                            }
                            i += 1;
                        }
                    }
                }
            }
            if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?) && alert {
                nn(&target_player)?.message(
                    cx,
                    Some(&format!(
                        "{}Your inventory has had items removed by an admin",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
            }
            success = true;
        } else {
            // player is offline
            let mut inventory: List<Item> = unset();
            target_player_name =
                Some(text::replace_all(&text::replace_all(&nn(&target_player_name)?, "\\.", " ")?, "_", " ")?);
            // A character online on another world is not offline: a deliberate deviation (design §2, D-stored-writes-held).
            if stored_writes::held_elsewhere(cx, player, target_player_name.as_deref())? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Could not find player; invalid name.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let caught49: Result<()> = async {
                inventory = nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                    .retrieve_player_inventory(cx, target_player_name.as_deref())
                    .await?;
                Ok(())
            }
            .await;
            if let Err(e) = caught49 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Could not find player; invalid name.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            // delete items
            let caught50: Result<()> = 'try50: {
                let player_id: i32 = tri!('try50, tri!('try50, tri!('try50, tri!('try50, player.get_world(cx)).get_server(cx)).get_database(cx)).player_id_from_username(cx, target_player_name.as_deref()));
                if player_id == (-1) {
                    break 'try50 Err(Fault::with(Throwable::GameDatabaseException, "Admins".to_string()));
                }
                for cur_item in inventory.to_vec() {
                    if (tri!('try50, cur_item.get_catalog_id(cx)) == id_to_remove) && (removed_count < amount_to_remove)
                    {
                        let available: i32 = tri!('try50, cur_item.get_amount(cx));
                        let to_remove: i32 = amount_to_remove.min(available);
                        if available > 1 {
                            if amount_to_remove < available {
                                tri!('try50, player.message(cx, Some(&format!("{}Could not remove partial stack of item from offline player.", jstr(&tri!('try50, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                                tri!('try50, player.message(cx, Some(&format!("{}Try increasing the amount to remove to at least {} if you would like to continue.", jstr(&tri!('try50, cx.statics::<AdminsStatics>()).message_prefix.get()), available))));
                                return Ok(());
                            }
                        }
                        tri!('try50, tri!('try50, tri!('try50, tri!('try50, player.get_world(cx)).get_server(cx)).get_database(cx)).inventory_remove(cx, player_id, cur_item));
                        removed_count += to_remove;
                        if removed_count == amount_to_remove {
                            break;
                        }
                    }
                }
                Ok(())
            };
            if let Err(e) = caught50 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Database Error! Check the logs.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<AdminsStatics>()?.logger.get().error(cx, Obj::from(e.clone()))?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            // A removal the store refused, a world having taken the character since the check above, answers as that check does: a deliberate deviation (design §2, D-stored-writes-held).
            if stored_writes::removals_refused(cx, player, target_player_name.as_deref()).await? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Could not find player; invalid name.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            // verify success
            let caught51: Result<()> = async {
                let size_after: i32 = nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                    .retrieve_player_inventory(cx, target_player_name.as_deref())
                    .await?
                    .size();
                if size_after == inventory.size() {
                    success = false;
                } else {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Player still has {} items in their inventory.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                            size_after
                        )),
                    )?;
                }
                if removed_count > 0 {
                    success = true;
                }
                Ok(())
            }
            .await;
            if let Err(e) = caught51 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Database Error! (Could not verify inventory item removal). Check the logs.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<AdminsStatics>()?.logger.get().error(cx, Obj::from(e.clone()))?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        }
        if success {
            if removed_count < amount_to_remove {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Successfully removed {}/{} {} from the inventory of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        removed_count,
                        amount_to_remove,
                        jstr(&args.get(0)?),
                        jstr(&target_player_name)
                    )),
                )?;
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Successfully removed {} {} from the inventory of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        removed_count,
                        jstr(&args.get(0)?),
                        jstr(&target_player_name)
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
                        "{}Successfully removed items from inventory of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?
                .into(),
            )?;
        } else {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    22,
                    Some(&format!(
                        "{}Unsuccessfully removed items from inventory of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?
                .into(),
            )?;
        }
        Ok(())
    }
    pub async fn remove_item_inventory_all(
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
                    "{}{} [player]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut target_player_name: Option<String> = args.get(0)?;
        let mut success: bool = false;
        let target_player: Option<Player> = player
            .get_world(cx)?
            .get_player(cx, data_conversions::username_to_hash(cx, target_player_name.as_deref())?)?;
        if target_player.is_some() {
            // player is online
            {
                while nn(&target_player)?.get_carried_items(cx)?.get_inventory(cx)?.size(cx)? > 0 {
                    let item: Option<Item> =
                        nn(&target_player)?.get_carried_items(cx)?.get_inventory(cx)?.get(cx, 0)?;
                    let _ = nn(&target_player)?.get_carried_items(cx)?.remove(cx, item)?;
                }
            }
            if nn(&target_player)?.get_config(cx)?.want_equipment_tab(cx)? {
                {
                    {
                        let mut i: i32 = 0;
                        while i < fastrsc_content_api::api::model::container::equipment::SLOT_COUNT {
                            'next52: {
                                let equipped: Option<Item> =
                                    nn(&target_player)?.get_carried_items(cx)?.get_equipment(cx)?.get(cx, i)?;
                                if equipped.is_none() {
                                    break 'next52;
                                }
                                let _ = nn(&target_player)?.get_carried_items(cx)?.get_equipment(cx)?.unequip_item(cx, UnequipRequest::new(cx, target_player, equipped, fastrsc_content_api::api::model::struct_::unequip_request::RequestType::FROM_EQUIPMENT, false)?, true)?;
                                let _ = nn(&target_player)?.get_carried_items(cx)?.remove(
                                    cx,
                                    Some(Item::new_i32_i32(
                                        cx,
                                        nn(&equipped)?.get_catalog_id(cx)?,
                                        nn(&equipped)?.get_amount(cx)?,
                                    )?),
                                )?;
                            }
                            i += 1;
                        }
                    }
                }
            }
            if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
            {
                nn(&target_player)?.message(
                    cx,
                    Some(&format!(
                        "{}Your inventory has been wiped by an admin",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
            }
            success = true;
        } else {
            // player is offline
            let mut inventory: List<Item> = unset();
            target_player_name =
                Some(text::replace_all(&text::replace_all(&nn(&target_player_name)?, "\\.", " ")?, "_", " ")?);
            // A character online on another world is not offline: a deliberate deviation (design §2, D-stored-writes-held).
            if stored_writes::held_elsewhere(cx, player, target_player_name.as_deref())? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Could not find player; invalid name.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let caught53: Result<()> = async {
                inventory = nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                    .retrieve_player_inventory(cx, target_player_name.as_deref())
                    .await?;
                Ok(())
            }
            .await;
            if let Err(e) = caught53 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Could not find player; invalid name.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            // delete items
            let caught54: Result<()> = async {
                let player_id: i32 = player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_database(cx)?
                    .player_id_from_username(cx, target_player_name.as_deref())?;
                if player_id == (-1) {
                    return Err(Fault::with(Throwable::GameDatabaseException, "Admins".to_string()));
                }
                for inventory_item in inventory.to_vec() {
                    player.get_world(cx)?.get_server(cx)?.get_database(cx)?.inventory_remove(
                        cx,
                        player_id,
                        inventory_item,
                    )?;
                }
                Ok(())
            }
            .await;
            if let Err(e) = caught54 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Database Error! Check the logs.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<AdminsStatics>()?.logger.get().error(cx, Obj::from(e.clone()))?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            // A removal the store refused, a world having taken the character since the check above, answers as that check does: a deliberate deviation (design §2, D-stored-writes-held).
            if stored_writes::removals_refused(cx, player, target_player_name.as_deref()).await? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Could not find player; invalid name.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            // verify success
            let caught55: Result<()> = async {
                let size_after: i32 = nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                    .retrieve_player_inventory(cx, target_player_name.as_deref())
                    .await?
                    .size();
                if size_after == 0 {
                    success = true;
                } else {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Player still has {} items in their inventory. Fail.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                            size_after
                        )),
                    )?;
                }
                Ok(())
            }
            .await;
            if let Err(e) = caught55 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Database Error! (Could not verify inventory wipe). Check the logs.",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<AdminsStatics>()?.logger.get().error(cx, Obj::from(e.clone()))?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        }
        if success {
            if !player.is_invisible_to(cx, target_player.map(Into::into))? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Wiped inventory of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?;
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Silently wiped inventory of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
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
                        "{}Successfully wiped the inventory of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?
                .into(),
            )?;
        } else {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    22,
                    Some(&format!(
                        "{}Unsuccessfully wiped the inventory of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?
                .into(),
            )?;
        }
        Ok(())
    }
    pub fn swap_item_inventory(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() < 3 {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "{}{} [Inventory Slot # OR ItemId name] [Item Id OR ItemID name] [player]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.player_server_message(cx, MessageType::QUEST, Some("Inventory Slot # is zero-indexed. Recommended to use ritem or item commands if stackables are removed."))?;
            return Ok(());
        }
        let mut inventory_slot: i32 = -1;
        let mut id_to_remove: i32 = -1;
        let caught56: Result<()> = (|| -> Result<()> {
            inventory_slot = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught56 {
            if ex.is(Throwable::NumberFormatException) {
                let item: ItemId = ItemId::get_by_name(cx, args.get(0)?)?;
                if item == ItemId::NOTHING {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "{}{} [Inventory Slot # OR ItemId name] [Item Id OR ItemID name] [player]",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.player_server_message(cx, MessageType::QUEST, Some("Inventory Slot # is zero-indexed. Recommended to use ::ritem or ::item commands if stackables are removed."))?;
                    return Ok(());
                } else {
                    id_to_remove = item.id();
                }
            } else {
                return Err(ex);
            }
        }
        if inventory_slot > 29 {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "{}{} [Inventory Slot # OR ItemId name] [Item Id OR ItemID name] [player]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.player_server_message(cx, MessageType::QUEST, Some("Inventory Slot # is zero-indexed. Recommended to use ::ritem or ::item commands if stackables are removed."))?;
            return Ok(());
        }
        let mut id_to_add: i32 = 0;
        let caught57: Result<()> = (|| -> Result<()> {
            id_to_add = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught57 {
            if ex.is(Throwable::NumberFormatException) {
                let item: ItemId = ItemId::get_by_name(cx, args.get(1)?)?;
                if item == ItemId::NOTHING {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "{}{} [Inventory Slot # OR ItemId name] [Item Id OR ItemID name] [player]",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.player_server_message(cx, MessageType::QUEST, Some("Inventory Slot # is zero-indexed. Recommended to use ::ritem or ::item commands if stackables are removed."))?;
                    return Ok(());
                } else {
                    id_to_add = item.id();
                }
            } else {
                return Err(ex);
            }
        }
        let mut success: bool = false;
        let mut removed_item_id: i32 = -1;
        let target_player_name: Option<String> = args.get(2)?;
        let target_player: Option<Player> = player
            .get_world(cx)?
            .get_player(cx, data_conversions::username_to_hash(cx, target_player_name.as_deref())?)?;
        if target_player.is_some() {
            // player is online
            {
                let items: List<Item> = nn(&target_player)?.get_carried_items(cx)?.get_inventory(cx)?.get_items(cx)?;
                {
                    let mut i: i32 = 0;
                    while (i < items.size()) && (inventory_slot != (-1)) {
                        if items.get(i)?.get_catalog_id(cx)? == id_to_remove {
                            inventory_slot = i;
                            break;
                        }
                        i += 1;
                    }
                }
                if inventory_slot != (-1) {
                    if inventory_slot > items.size() {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("@red@Player is not currently holding that many items."),
                        )?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("@red@Please check their ::inventory before blindly replacing items!"),
                        )?;
                        return Ok(());
                    }
                    if nn(&items.get(inventory_slot)?.get_def(cx, player.get_world(cx)?)?)?.is_stackable(cx)? {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("@ora@This command does not support deleting stackable items."),
                        )?;
                        return Ok(());
                    }
                    if items.get(inventory_slot)?.is_wielded(cx)? {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("@ora@This command does not support swapping out item that are equipped."),
                        )?;
                        return Ok(());
                    }
                    removed_item_id = items.get(inventory_slot)?.get_catalog_id(cx)?;
                    if removed_item_id > 0 {
                        items.get(inventory_slot)?.set_catalog_id(cx, id_to_add)?;
                        success = true;
                    }
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Could not find an item on the player to remove."),
                    )?;
                    return Ok(());
                }
            }
            if (success && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
                && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
            {
                nn(&target_player)?.message(
                    cx,
                    Some(&format!(
                        "{}Your items have been modified by an admin",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
            }
        } else {
            // player is offline
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "{}Could not find player. They may be offline.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "{}::ritem and ::item commands support players offline, this command does not.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if success {
            let removed_string: String = format!(
                "Item ID @cya@{}@whi@ (aka @cya@{}@whi@) at inventory slot @cya@{}",
                removed_item_id,
                nn(&Item::new(cx, removed_item_id)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                inventory_slot
            );
            let added_string: String = format!(
                "was replaced by Item ID @mag@{}@whi@ (aka @mag@{}@whi@) for player @mag@{}",
                id_to_add,
                nn(&Item::new(cx, id_to_add)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                jstr(&target_player_name)
            );
            action_sender::send_inventory_update_item(cx, target_player, inventory_slot)?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("{}{}", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()), removed_string)),
            )?;
            player.player_server_message(cx, MessageType::QUEST, Some(&added_string))?;
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    22,
                    Some(&format!(
                        "{}{} {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        removed_string,
                        added_string
                    )),
                )?
                .into(),
            )?;
        } else {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    22,
                    Some(&format!(
                        "{}Unsuccessfully swapped an item in the inventory of {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        jstr(&target_player_name)
                    )),
                )?
                .into(),
            )?;
        }
        Ok(())
    }
    pub fn spawn_ground_item_worldwide(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id] [amount]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let caught58: Result<()> = (|| -> Result<()> {
            let id: i32 = text::parse_int(&nn(&args.get(0)?)?)?;
            let amount: i32 = text::parse_int(&nn(&args.get(1)?)?)?;
            let item_def: Option<ItemDefinition> =
                player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?;
            if item_def.is_some() {
                let mut x: i32 = 0;
                let mut y: i32 = 0;
                let base_x: i32 = player.get_x(cx)?;
                let base_y: i32 = player.get_y(cx)?;
                let mut next_x: i32 = 0;
                let mut next_y: i32 = 0;
                let mut d_x: i32 = 0;
                let mut d_y: i32 = 0;
                let mut min_x: i32 = 0;
                let mut min_y: i32 = 0;
                let mut max_x: i32 = 0;
                let mut max_y: i32 = 0;
                let mut scanned: i32 = 0;
                while scanned < amount {
                    scanned += 1;
                    if d_x < 0 {
                        x -= 1;
                        if x == min_x {
                            d_x = 0;
                            d_y = next_y;
                            if d_y < 0 {
                                min_y -= 1;
                            } else {
                                max_y += 1;
                            }
                            next_x = 1;
                        }
                    } else if d_x > 0 {
                        x += 1;
                        if x == max_x {
                            d_x = 0;
                            d_y = next_y;
                            if d_y < 0 {
                                min_y -= 1;
                            } else {
                                max_y += 1;
                            }
                            next_x = -1;
                        }
                    } else {
                        if d_y < 0 {
                            y -= 1;
                            if y == min_y {
                                d_y = 0;
                                d_x = next_x;
                                if d_x < 0 {
                                    min_x -= 1;
                                } else {
                                    max_x += 1;
                                }
                                next_y = 1;
                            }
                        } else if d_y > 0 {
                            y += 1;
                            if y == max_y {
                                d_y = 0;
                                d_x = next_x;
                                if d_x < 0 {
                                    min_x -= 1;
                                } else {
                                    max_x += 1;
                                }
                                next_y = -1;
                            }
                        } else {
                            min_y -= 1;
                            d_y = -1;
                            next_x = 1;
                        }
                    }
                    if player.get_world(cx)?.within_world(cx, base_x + x, base_y + y)? {
                        if ((nn(&player
                            .get_world(cx)?
                            .get_tile_point(cx, Some(Point::new(cx, base_x + x, base_y + y)?))?)?
                        .traversal_mask(cx)? as i32)
                            & 64)
                            == 0
                        {
                            player.get_world(cx)?.register_item(
                                cx,
                                GroundItem::new(cx, player.get_world(cx)?, id, base_x + x, base_y + y, amount, None)?,
                            )?;
                        }
                    }
                }
                player.message(
                    cx,
                    Some(&format!(
                        "{}Spawned {} {}",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        amount,
                        nn(&item_def)?.get_name(cx)?
                    )),
                )?;
            } else {
                player.message(
                    cx,
                    Some(&format!("{}Invalid ID", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
                )?;
            }
            Ok(())
        })();
        if let Err(e) = caught58 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id] [amount]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
            } else {
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn spawn_npc_worldwide(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if !player.get_config(cx)?.want_custom_sprites(cx)? {
            player.message(cx, Some("no fun allowed...!!"))?;
            player.message(cx, Some("It's really important to communicate that we aim for authenticity."))?;
            player.message(cx, Some("Worldwide NPC events tell newcomers that we are a private server."))?;
            return Ok(());
        }
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id] [amount] (duration_minutes)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let caught59: Result<()> = 'try59: {
            let id: i32 = tri!('try59, text::parse_int(&tri!('try59, nn(&tri!('try59, args.get(0))))));
            let amount: i32 = tri!('try59, text::parse_int(&tri!('try59, nn(&tri!('try59, args.get(1))))));
            let duration: i32 = if args.len() >= 3 {
                tri!('try59, text::parse_int(&tri!('try59, nn(&tri!('try59, args.get(2))))))
            } else {
                10
            };
            let npc_def: Option<NPCDef> = tri!('try59, tri!('try59, tri!('try59, tri!('try59, player.get_world(cx)).get_server(cx)).get_entity_handler(cx)).get_npc_def(cx, id));
            if npc_def.is_none() {
                tri!('try59, player.message(cx, Some(&format!("{}Invalid ID", jstr(&tri!('try59, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            if tri!('try59, tri!('try59, tri!('try59, tri!('try59, player.get_world(cx)).get_server(cx)).get_entity_handler(cx)).get_npc_def(cx, id)).is_some() {
let mut x: i32 = 0;
let mut y: i32 = 0;
let base_x: i32 = tri!('try59, player.get_x(cx));
let base_y: i32 = tri!('try59, player.get_y(cx));
let mut next_x: i32 = 0;
let mut next_y: i32 = 0;
let mut d_x: i32 = 0;
let mut d_y: i32 = 0;
let mut min_x: i32 = 0;
let mut min_y: i32 = 0;
let mut max_x: i32 = 0;
let mut max_y: i32 = 0;
for i in 0..amount {
if d_x < 0 {
x -= 1;
if x == min_x {
d_x = 0;
d_y = next_y;
if d_y < 0 {
min_y -= 1;
} else {
max_y += 1;
}
next_x = 1;
}
} else if d_x > 0 {
x += 1;
if x == max_x {
d_x = 0;
d_y = next_y;
if d_y < 0 {
min_y -= 1;
} else {
max_y += 1;
}
next_x = -1;
}
} else {
if d_y < 0 {
y -= 1;
if y == min_y {
d_y = 0;
d_x = next_x;
if d_x < 0 {
min_x -= 1;
} else {
max_x += 1;
}
next_y = 1;
}
} else if d_y > 0 {
y += 1;
if y == max_y {
d_y = 0;
d_x = next_x;
if d_x < 0 {
min_x -= 1;
} else {
max_x += 1;
}
next_y = -1;
}
} else {
min_y -= 1;
d_y = -1;
next_x = 1;
}
}
if tri!('try59, tri!('try59, player.get_world(cx)).within_world(cx, base_x + x, base_y + y)) {
if ((tri!('try59, tri!('try59, nn(&tri!('try59, tri!('try59, player.get_world(cx)).get_tile_point(cx, Some(tri!('try59, Point::new(cx, base_x + x, base_y + y))))))).traversal_mask(cx)) as i32) & 64) == 0 {
let n: Npc = tri!('try59, Npc::new_world_i32_i32_i32_i32_i32_i32_i32(cx, tri!('try59, player.get_world(cx)), id, base_x + x, base_y + y, (base_x + x) - 20, (base_x + x) + 20, (base_y + y) - 20, (base_y + y) + 20));
tri!('try59, n.set_should_respawn(cx, false));
tri!('try59, tri!('try59, player.get_world(cx)).register_npc(cx, n));
tri!('try59, tri!('try59, tri!('try59, tri!('try59, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try59, SingleEvent::new_with(cx, tri!('try59, player.get_world(cx)), None, duration * 60000, "Spawn Multi NPC Command", Rc::new(AdminsAnon1 {
outer: self.rc(),
n: n.clone(),
}))).into())));
}
}
}
}
            tri!('try59, player.message(cx, Some(&format!("{}Spawned {} {} for {} minutes", jstr(&tri!('try59, cx.statics::<AdminsStatics>()).message_prefix.get()), amount, jstr(&tri!('try59, tri!('try59, nn(&npc_def)).get_name(cx))), duration))));
            Ok(())
        };
        if let Err(e) = caught59 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id] [amount] (duration_minutes)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
            } else {
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn player_talk(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name] [msg]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let msg: StringBuilder = StringBuilder::new();
        for i in 1..args.len() {
            msg.append(&args.get(i)?).append(" ");
        }
        fastrsc_java::string::trim(&jstr(&msg)).to_string();
        let target_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    "{}You can not talk as a staff member of equal or greater rank.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut message: String =
            data_conversions::upper_case_all_first(cx, &data_conversions::strip_bad_characters(cx, &jstr(&msg))?)?;
        message = message_filter::filter(
            cx,
            target_player,
            &message,
            &format!("player possession by {}", player.get_username(cx)?),
        )?;
        let chat_message: ChatMessage = ChatMessage::new_player_str(cx, target_player, &message)?;
        // First of second call to updatePlayerAppearance is to send out messages generated by other server processes so they don't get overwritten
        for player_to_chat in nn(&nn(&target_player)?.get_view_area(cx)?)?.get_players_in_view(cx)?.to_vec() {
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?
                .update_player_appearances(cx, player_to_chat)?;
        }
        nn(&target_player)?.get_update_flags(cx)?.set_chat_message(cx, Some(chat_message))?;
        for player_to_chat in nn(&nn(&target_player)?.get_view_area(cx)?)?.get_players_in_view(cx)?.to_vec() {
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?
                .update_player_appearances(cx, player_to_chat)?;
        }
        nn(&target_player)?.get_update_flags(cx)?.set_chat_message(cx, None)?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            ChatLog::new(
                cx,
                nn(&target_player)?.get_world(cx)?,
                &nn(&target_player)?.get_username(cx)?,
                &chat_message.get_message_string(cx)?,
            )?
            .into(),
        )?;
        player.get_world(cx)?.add_entry_to_snapshots(
            cx,
            Chatlog::new(
                cx,
                &player.get_username(cx)?,
                &format!("(As {}) {}", nn(&target_player)?.get_username(cx)?, chat_message.get_message_string(cx)?),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn damage_npc(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc_id] (damage)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut damage: i32 = 0;
        let mut n: Option<Npc> = None;
        let caught60: Result<()> = 'try60: {
            id = tri!('try60, text::parse_int(&tri!('try60, nn(&tri!('try60, args.get(0))))));
            n = tri!('try60, tri!('try60, player.get_world(cx)).get_npc(cx, id, tri!('try60, player.get_x(cx)) - 10, tri!('try60, player.get_x(cx)) + 10, tri!('try60, player.get_y(cx)) - 10, tri!('try60, player.get_y(cx)) + 10));
            if n.is_none() {
                tri!('try60, player.message(cx, Some(&format!("{}Unable to find the specified NPC", jstr(&tri!('try60, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught60 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc_id] (damage)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        if args.len() >= 2 {
            let caught61: Result<()> = (|| -> Result<()> {
                damage = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught61 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [npc_id] (damage)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            damage = 9999;
        }
        let sara: GameObject = GameObject::new(cx, player.get_world(cx)?, nn(&n)?.get_location(cx)?, 1031, 0, 0)?;
        player.get_world(cx)?.register_game_object(cx, Some(sara))?;
        player.get_world(cx)?.delayed_remove_object(cx, sara, 600)?;
        nn(&n)?.get_update_flags(cx)?.set_damage(cx, Damage::new(cx, n.map(Into::into), damage)?)?;
        nn(&n)?.get_skills(cx)?.subtract_level(cx, skill::hits(cx)?.id(cx)?, damage)?;
        if nn(&n)?.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? < 1 {
            if nn(&n)?.killed(cx)? {
                // visible npc but killed flag is true
                // if ever occurs, reset it for damageNpc to work
                nn(&n)?.set_killed(cx, false)?;
            }
            nn(&n)?.killed_by(cx, Some(player.into()))?;
        }
        Ok(())
    }
    pub fn start_npc_event(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if !player.get_config(cx)?.want_custom_sprites(cx)? {
            player.message(cx, Some("no fun allowed...!!"))?;
            player.message(cx, Some("It's really important to communicate that we aim for authenticity."))?;
            player.message(cx, Some("NPC events tell newcomers that we are a private server."))?;
            return Ok(());
        }
        if args.len() < 3 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc_id] [npc_amount] [item_id] (item_amount) (duration)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut npc_id: i32 = 0;
        let mut npc_amt: i32 = 0;
        let mut item_id: i32 = 0;
        let mut item_amt: i32 = 0;
        let mut duration: i32 = 0;
        let mut item_def: Option<ItemDefinition> = None;
        let mut npc_def: Option<NPCDef> = None;
        let caught62: Result<()> = (|| -> Result<()> {
            npc_id = text::parse_int(&nn(&args.get(0)?)?)?;
            npc_amt = text::parse_int(&nn(&args.get(1)?)?)?;
            item_id = text::parse_int(&nn(&args.get(2)?)?)?;
            item_amt = if args.len() >= 4 { text::parse_int(&nn(&args.get(3)?)?)? } else { 1 };
            duration = if args.len() >= 5 { text::parse_int(&nn(&args.get(4)?)?)? } else { 10 };
            item_def = player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, item_id)?;
            npc_def = player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, npc_id)?;
            Ok(())
        })();
        if let Err(e) = caught62 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc_id] [npc_amount] [item_id] (item_amount) (duration)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        if item_def.is_none() {
            player.message(
                cx,
                Some(&format!("{}Invalid item_id", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        if npc_def.is_none() {
            player.message(
                cx,
                Some(&format!("{}Invalid npc_id", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                NpcLootEvent::new(
                    cx,
                    player.get_world(cx)?,
                    player.get_location(cx)?,
                    npc_id,
                    npc_amt,
                    item_id,
                    item_amt,
                    duration,
                )?
                .into(),
            ),
        )?;
        player.message(
            cx,
            Some(&format!(
                "{}Spawned {} {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                npc_amt,
                jstr(&nn(&npc_def)?.get_name(cx)?)
            )),
        )?;
        player.message(
            cx,
            Some(&format!(
                "{}Loot is {} {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                item_amt,
                nn(&item_def)?.get_name(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn start_chicken_event(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if !player.get_config(cx)?.want_custom_sprites(cx)? {
            player.message(cx, Some("no fun allowed...!!"))?;
            player.message(cx, Some("It's really important to communicate that we aim for authenticity."))?;
            player.message(cx, Some("The chicken event tells newcomers that we are a private server."))?;
            return Ok(());
        }
        let mut hours: i32 = 0;
        if args.len() >= 1 {
            let caught63: Result<()> = (|| -> Result<()> {
                hours = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught63 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (hours) (chicken_amount) (item_amount) (chicken_lifetime)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            hours = 24;
        }
        let mut npc_amount: i32 = 0;
        if args.len() >= 2 {
            let caught64: Result<()> = (|| -> Result<()> {
                npc_amount = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught64 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (hours) (chicken_amount) (item_amount) (chicken_lifetime)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            npc_amount = 50;
        }
        let mut item_amount: i32 = 0;
        if args.len() >= 3 {
            let caught65: Result<()> = (|| -> Result<()> {
                item_amount = text::parse_int(&nn(&args.get(2)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught65 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (hours) (chicken_amount) (item_amount) (chicken_lifetime)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            item_amount = 10000;
        }
        let mut npc_life_time: i32 = 0;
        if args.len() >= 4 {
            let caught66: Result<()> = (|| -> Result<()> {
                npc_life_time = text::parse_int(&nn(&args.get(3)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught66 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (hours) (chicken_amount) (item_amount) (chicken_lifetime)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            npc_life_time = 10;
        }
        let events: List<GameTickEvent> =
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.get_events(cx)?;
        for event in events.to_vec() {
            if !(cx.instance_of::<HourlyNpcLootEvent>(event)) {
                continue;
            }
            player.message(
                cx,
                Some(&format!(
                    "{}Hourly NPC Loot Event is already running",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                HourlyNpcLootEvent::new(
                    cx,
                    player.get_world(cx)?,
                    hours,
                    "Oh no! Chickens are invading Lumbridge!",
                    point::location(cx, 120, 648)?,
                    3,
                    npc_amount,
                    10,
                    item_amount,
                    npc_life_time,
                )?
                .into(),
            ),
        )?;
        player.message(
            cx,
            Some(&format!(
                "{}Chicken event started. Type ::stopnpcevent to halt.",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
            )),
        )?;
        Ok(())
    }
    pub fn stop_npc_event(&self, cx: &Cx, player: Player) -> Result<()> {
        let events: List<GameTickEvent> =
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.get_events(cx)?;
        for event in events.to_vec() {
            if !(cx.instance_of::<HourlyNpcLootEvent>(event)) {
                continue;
            }
            event.stop(cx)?;
            player.message(
                cx,
                Some(&format!(
                    "{}Stopping hourly npc event!",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        Ok(())
    }
    pub fn check_npc_event(&self, cx: &Cx, player: Player) -> Result<()> {
        let events: List<GameTickEvent> =
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.get_events(cx)?;
        for event in events.to_vec() {
            if !(cx.instance_of::<HourlyNpcLootEvent>(event)) {
                continue;
            }
            let loot_event: HourlyNpcLootEvent = cx.cast::<HourlyNpcLootEvent>(event)?;
            player.message(
                cx,
                Some(&format!(
                    "{}There is currently an Hourly Npc Loot Event running:",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}NPC: {} ({}) for {} minutes, At: {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    loot_event.get_npc_id(cx)?,
                    loot_event.get_npc_amount(cx)?,
                    loot_event.get_npc_lifetime(cx)?,
                    loot_event.get_location(cx)?.to_java_string(cx)?
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}Total Hours: {}, Elapsed Hours: {}, Hours Left: {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    loot_event.get_life_time(cx)?,
                    loot_event.get_elapsed_hours(cx)?,
                    loot_event.get_life_time_left(cx)?.wrapping_abs()
                )),
            )?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "{}There is no running Hourly Npc Loot Event",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
            )),
        )?;
        Ok(())
    }
    pub fn set_wilderness_rule(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() < 3 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [god/members] [startLevel] [endLevel]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let rule: Option<String> = args.get(0)?;
        let mut start_level: i32 = -1;
        let caught67: Result<()> = (|| -> Result<()> {
            start_level = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught67 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [god/members] [startLevel] [endLevel]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut end_level: i32 = -1;
        let caught68: Result<()> = (|| -> Result<()> {
            end_level = text::parse_int(&nn(&args.get(2)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught68 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [god/members] [startLevel] [endLevel]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        if fastrsc_java::string::equals_ignore_case(&nn(&rule)?, "god") {
            let start: i32 = text::parse_int(&nn(&args.get(1)?)?)?;
            let end: i32 = text::parse_int(&nn(&args.get(2)?)?)?;
            player.get_world(cx)?.set_god_spells_start(cx, start_level)?;
            player.get_world(cx)?.set_god_spells_max(cx, end_level)?;
            player.message(
                cx,
                Some(&format!(
                    "{}Wilderness rule for god spells set to [{} -> {}]",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    player.get_world(cx)?.god_spells_start(cx)?,
                    player.get_world(cx)?.god_spells_max(cx)?
                )),
            )?;
        } else if fastrsc_java::string::equals_ignore_case(&nn(&rule)?, "members") {
            let start: i32 = text::parse_int(&nn(&args.get(1)?)?)?;
            let end: i32 = text::parse_int(&nn(&args.get(2)?)?)?;
            player.get_world(cx)?.set_members_wild_start(cx, start_level)?;
            player.get_world(cx)?.set_members_wild_max(cx, end_level)?;
            player.message(
                cx,
                Some(&format!(
                    "{}Wilderness rule for members set to [{} -> {}]",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    player.get_world(cx)?.members_wild_start(cx)?,
                    player.get_world(cx)?.members_wild_max(cx)?
                )),
            )?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [god/members] [startLevel] [endLevel]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
        }
        Ok(())
    }
    pub fn freeze_experience(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] (boolean)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    "{}You can not freeze experience of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut freeze_xp: bool = false;
        let mut toggle: bool = false;
        if args.len() > 1 {
            let caught69: Result<()> = (|| -> Result<()> {
                freeze_xp = data_conversions::parse_boolean(cx, args.get(1)?.as_deref())?;
                toggle = false;
                Ok(())
            })();
            if let Err(ex) = caught69 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] (boolean)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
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
            freeze_xp = false;
        }
        let mut new_freeze_xp: bool = false;
        if toggle {
            new_freeze_xp = player.toggle_freeze_xp(cx)?;
        } else {
            new_freeze_xp = player.set_freeze_xp(cx, freeze_xp)?;
        }
        let freeze_message: String = if new_freeze_xp { "frozen".to_string() } else { "unfrozen".to_string() };
        if (player.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}Your experience has been {} by an admin",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    freeze_message
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}Experience has been {}: {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                freeze_message,
                player.get_username(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn npc_shoot_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc_id] (damage) (type)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut n: Option<Npc> = None;
        let mut damage: i32 = 1;
        let mut type_: i32 = 1;
        let caught70: Result<()> = 'try70: {
            id = tri!('try70, text::parse_int(&tri!('try70, nn(&tri!('try70, args.get(0))))));
            n = tri!('try70, tri!('try70, player.get_world(cx)).get_npc(cx, id, tri!('try70, player.get_x(cx)) - 5, tri!('try70, player.get_x(cx)) + 5, tri!('try70, player.get_y(cx)) - 10, tri!('try70, player.get_y(cx)) + 10));
            if n.is_none() {
                tri!('try70, player.message(cx, Some(&format!("{}Unable to find the specified NPC", jstr(&tri!('try70, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught70 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc_id] (damage) (type)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        // A deliberate deviation (design §2, U79): the damage and type are the second and third arguments, and no NPC 11
        // need stand near.
        if args.len() >= 2 {
            let caught71: Result<()> = (|| -> Result<()> {
                damage = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught71 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [npc_id] (damage) (type)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        }
        if args.len() >= 3 {
            let caught72: Result<()> = (|| -> Result<()> {
                type_ = text::parse_int(&nn(&args.get(2)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught72 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [npc_id] (damage) (type)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                } else {
                    return Err(e);
                }
            }
        }
        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                ProjectileEvent::new(cx, player.get_world(cx)?, n.map(Into::into), player.into(), damage, type_)?
                    .into(),
            ),
        )?;
        let message: String = format!("Die {}!", player.get_username(cx)?);
        for player_to_chat in nn(&nn(&n)?.get_view_area(cx)?)?.get_players_in_view(cx)?.to_vec() {
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?
                .update_npc_appearances(cx, player_to_chat)?; // First call is to flush any NPC chat that is generated by other server processes
            nn(&n)?.get_update_flags(cx)?.set_chat_message(
                cx,
                Some(ChatMessage::new(cx, n.map(Into::into), &message, Some(player_to_chat.into()))?),
            )?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?
                .update_npc_appearances(cx, player_to_chat)?;
            nn(&n)?.get_update_flags(cx)?.set_chat_message(cx, None)?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}{} has shot you",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                jstr(&nn(&nn(&n)?.get_def(cx)?)?.get_name(cx)?)
            )),
        )?;
        Ok(())
    }
    pub fn npc_shoot_npc(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [shooter_id] [victim_id]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut n: Option<Npc> = None;
        let mut j: Option<Npc> = None;
        let caught73: Result<()> = 'try73: {
            id = tri!('try73, text::parse_int(&tri!('try73, nn(&tri!('try73, args.get(0))))));
            n = tri!('try73, tri!('try73, player.get_world(cx)).get_npc(cx, id, tri!('try73, player.get_x(cx)) - 5, tri!('try73, player.get_x(cx)) + 5, tri!('try73, player.get_y(cx)) - 10, tri!('try73, player.get_y(cx)) + 10));
            // A deliberate deviation (design §2, U79): the shooter tested before it is read.
            if n.is_none() {
                tri!('try73, player.message(cx, Some(&format!("{}Unable to find the specified NPC", jstr(&tri!('try73, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            j = tri!('try73, tri!('try73, player.get_world(cx)).get_npc(cx, 11, tri!('try73, tri!('try73, nn(&n)).get_x(cx)) - 5, tri!('try73, tri!('try73, nn(&n)).get_x(cx)) + 5, tri!('try73, tri!('try73, nn(&n)).get_y(cx)) - 10, tri!('try73, tri!('try73, nn(&n)).get_y(cx)) + 10));
            if j.is_none() {
                tri!('try73, player.message(cx, Some(&format!("{}Unable to find the specified NPC", jstr(&tri!('try73, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught73 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [shooter_id] [victim_id]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        nn(&n)?.set_range_event_npc(cx, RangeEventNpc::new(cx, player.get_world(cx)?, n, j.map(Into::into))?)?;
        Ok(())
    }
    pub fn npc_fight_player_other(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [shooter_id] [victim_id]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut id2: i32 = 0;
        let mut n: Option<Npc> = None;
        let mut j: Option<Npc> = None;
        let caught74: Result<()> = 'try74: {
            id = tri!('try74, text::parse_int(&tri!('try74, nn(&tri!('try74, args.get(0))))));
            id2 = tri!('try74, text::parse_int(&tri!('try74, nn(&tri!('try74, args.get(1))))));
            n = tri!('try74, tri!('try74, player.get_world(cx)).get_npc(cx, id, tri!('try74, player.get_x(cx)) - 5, tri!('try74, player.get_x(cx)) + 5, tri!('try74, player.get_y(cx)) - 10, tri!('try74, player.get_y(cx)) + 10));
            // A deliberate deviation (design §2, U80): the first NPC tested before it is read.
            if n.is_none() {
                tri!('try74, player.message(cx, Some(&format!("{}Unable to find the specified NPC", jstr(&tri!('try74, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            j = tri!('try74, tri!('try74, player.get_world(cx)).get_npc(cx, id2, tri!('try74, tri!('try74, nn(&n)).get_x(cx)) - 5, tri!('try74, tri!('try74, nn(&n)).get_x(cx)) + 5, tri!('try74, tri!('try74, nn(&n)).get_y(cx)) - 10, tri!('try74, tri!('try74, nn(&n)).get_y(cx)) + 10));
            if j.is_none() {
                tri!('try74, player.message(cx, Some(&format!("{}Unable to find the specified NPC", jstr(&tri!('try74, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught74 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [shooter_id] [victim_id]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        npcattack(cx, n, j)?;
        Ok(())
    }
    pub fn npc_query_ranged_level(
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
                    "{}{} [npc id]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut n: Option<Npc> = None;
        let caught75: Result<()> = 'try75: {
            id = tri!('try75, text::parse_int(&tri!('try75, nn(&tri!('try75, args.get(0))))));
            n = tri!('try75, tri!('try75, player.get_world(cx)).get_npc(cx, id, tri!('try75, player.get_x(cx)) - 5, tri!('try75, player.get_x(cx)) + 5, tri!('try75, player.get_y(cx)) - 10, tri!('try75, player.get_y(cx)) + 10));
            if n.is_none() {
                tri!('try75, player.message(cx, Some(&format!("{}Unable to find the specified NPC", jstr(&tri!('try75, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught75 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [shooter_id] [victim_id]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        player.message(cx, Some(&format!("{}", nn(&nn(&n)?.get_def(cx)?)?.get_ranged(cx)?)))?;
        Ok(())
    }
    pub fn npc_query_stats(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc_id]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut j: Option<Npc> = None;
        // An id that is no number ends the command, a deliberate deviation (design §2, U80).
        let caught76: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(e) = caught76 {
            if e.is(Throwable::NumberFormatException) {
                return Ok(());
            } else {
                return Err(e);
            }
        }
        j = player.get_world(cx)?.get_npc(
            cx,
            id,
            player.get_x(cx)? - 5,
            player.get_x(cx)? + 5,
            player.get_y(cx)? - 10,
            player.get_y(cx)? + 10,
        )?;
        let caught77: Result<()> = 'try77: {
            if j.is_none() {
                tri!('try77, player.message(cx, Some(&format!("{}Unable to find the specified npc", jstr(&tri!('try77, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught77 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc_id]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        player.message(
            cx,
            Some(&format!(
                "{} {} {} {} ",
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)?,
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::defense(cx)?.id(cx)?)?,
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)?,
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?
            )),
        )?;
        player.message(cx, Some(&format!("{} cb", nn(&j)?.get_combat_level(cx)?)))?;
        Ok(())
    }
    pub fn npc_increase_strength(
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
                    "{}{} [npc id]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut j: Option<Npc> = None;
        // An id that is no number ends the command, a deliberate deviation (design §2, U80).
        let caught78: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(e) = caught78 {
            if e.is(Throwable::NumberFormatException) {
                return Ok(());
            } else {
                return Err(e);
            }
        }
        j = player.get_world(cx)?.get_npc(
            cx,
            id,
            player.get_x(cx)? - 5,
            player.get_x(cx)? + 5,
            player.get_y(cx)? - 10,
            player.get_y(cx)? + 10,
        )?;
        let caught79: Result<()> = 'try79: {
            if j.is_none() {
                tri!('try79, player.message(cx, Some(&format!("{}Unable to find the specified npc", jstr(&tri!('try79, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught79 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [shooter_id]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        //j.setStrPotEventNpc(new StrPotEventNpc(j));
        player.message(
            cx,
            Some(&format!(
                "{} {} {} {} ",
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)?,
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::defense(cx)?.id(cx)?)?,
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)?,
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?
            )),
        )?;
        player.message(cx, Some(&format!("{} cb", nn(&j)?.get_combat_level(cx)?)))?;
        Ok(())
    }
    pub fn npc_query_combat_style(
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
                    "{}{} [npc id]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut j: Option<Npc> = None;
        // An id that is no number ends the command, a deliberate deviation (design §2, U80).
        let caught80: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(e) = caught80 {
            if e.is(Throwable::NumberFormatException) {
                return Ok(());
            } else {
                return Err(e);
            }
        }
        j = player.get_world(cx)?.get_npc(
            cx,
            id,
            player.get_x(cx)? - 5,
            player.get_x(cx)? + 5,
            player.get_y(cx)? - 10,
            player.get_y(cx)? + 10,
        )?;
        let caught81: Result<()> = 'try81: {
            if j.is_none() {
                tri!('try81, player.message(cx, Some(&format!("{}Unable to find the specified npc", jstr(&tri!('try81, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught81 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [shooter_id]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        nn(&j)?.set_combat_style(cx, fastrsc_content_api::api::constants::skills::AGGRESSIVE_MODE)?;
        player.message(cx, Some(&format!("{} ", nn(&j)?.get_combat_style(cx)?)))?;
        Ok(())
    }
    pub fn player_query_combat_style(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() > 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} ",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        player.message(cx, Some(&format!("{} cb", player.get_combat_style(cx)?)))?;
        Ok(())
    }
    pub fn npc_set_stats(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 5 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc id] [att lvl] [def lvl] [str lvl] [hits lvl]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut att: i32 = 0;
        let mut def: i32 = 0;
        let mut str: i32 = 0;
        let mut hp: i32 = 0;
        let mut j: Option<Npc> = None;
        // An argument that is no number ends the command, a deliberate deviation (design §2, U80).
        let caught82: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            att = text::parse_int(&nn(&args.get(1)?)?)?;
            def = text::parse_int(&nn(&args.get(2)?)?)?;
            str = text::parse_int(&nn(&args.get(3)?)?)?;
            hp = text::parse_int(&nn(&args.get(4)?)?)?;
            Ok(())
        })();
        if let Err(e) = caught82 {
            if e.is(Throwable::NumberFormatException) {
                return Ok(());
            } else {
                return Err(e);
            }
        }
        j = player.get_world(cx)?.get_npc(
            cx,
            id,
            player.get_x(cx)? - 5,
            player.get_x(cx)? + 5,
            player.get_y(cx)? - 10,
            player.get_y(cx)? + 10,
        )?;
        let caught83: Result<()> = 'try83: {
            if j.is_none() {
                tri!('try83, player.message(cx, Some(&format!("{}Unable to find the specified npc", jstr(&tri!('try83, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught83 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc id] [att lvl] [def lvl] [str lvl] [hits lvl]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        nn(&j)?.get_skills(cx)?.set_level(cx, skill::attack(cx)?.id(cx)?, att)?;
        nn(&j)?.get_skills(cx)?.set_level(cx, skill::defense(cx)?.id(cx)?, def)?;
        nn(&j)?.get_skills(cx)?.set_level(cx, skill::strength(cx)?.id(cx)?, str)?;
        nn(&j)?.get_skills(cx)?.set_level(cx, skill::hits(cx)?.id(cx)?, hp)?;
        player.message(
            cx,
            Some(&format!(
                "{} {} {} {} ",
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)?,
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::defense(cx)?.id(cx)?)?,
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)?,
                nn(&j)?.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?
            )),
        )?;
        Ok(())
    }
    pub fn player_skull(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    "{}You can not skull a staff member of equal or greater rank.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let skull: bool = fastrsc_java::string::equals_ignore_case(&command, "skull");
        let mut skull_message: String = "".to_string();
        let was_skulled: bool = nn(&target_player)?.is_skulled(cx)?;
        if !skull {
            if was_skulled {
                nn(&target_player)?.remove_skull(cx)?;
                skull_message = "removed".to_string();
            }
        } else {
            nn(&target_player)?.add_skull(cx, (nn(&target_player)?.get_config(cx)?.game_tick(cx)? * 2000) as i64)?;
            nn(&target_player)?.get_cache(cx)?.store_str_i64(
                cx,
                Some("skull_remaining"),
                (nn(&target_player)?.get_config(cx)?.game_tick(cx)? * 2000) as i64,
            )?;
            // Saves the skull timer to the database if the player logs out before it expires
            nn(&target_player)?.get_cache(cx)?.store_str_i64(
                cx,
                Some("last_skull"),
                nn(&target_player)?.get_world(cx)?.wall_time(cx)?,
            )?;
            // Sets the last time a player had a skull
            if was_skulled {
                skull_message = "renewed".to_string();
            } else {
                skull_message = "added".to_string();
            }
        }
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            if !((!was_skulled) && (!skull)) {
                nn(&target_player)?.message(
                    cx,
                    Some(&format!(
                        "{}PK skull has been {} by a staff member",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        skull_message
                    )),
                )?;
            }
        }
        if (!was_skulled) && (!skull) {
            player.message(
                cx,
                Some(&format!(
                    "{}PK skull was already inactive: {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_username(cx)?
                )),
            )?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}PK skull has been {}: {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    skull_message,
                    nn(&target_player)?.get_username(cx)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn npc_ranged_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc_id]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let mut n: Option<Npc> = None;
        let caught84: Result<()> = 'try84: {
            id = tri!('try84, text::parse_int(&tri!('try84, nn(&tri!('try84, args.get(0))))));
            n = tri!('try84, tri!('try84, player.get_world(cx)).get_npc(cx, id, tri!('try84, player.get_x(cx)) - 7, tri!('try84, player.get_x(cx)) + 7, tri!('try84, player.get_y(cx)) - 10, tri!('try84, player.get_y(cx)) + 10));
            if n.is_none() {
                tri!('try84, player.message(cx, Some(&format!("{}Unable to find the specified NPC", jstr(&tri!('try84, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                return Ok(());
            }
            Ok(())
        };
        if let Err(e) = caught84 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc_id]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        nn(&n)?.set_range_event_npc(cx, RangeEventNpc::new(cx, player.get_world(cx)?, n, Some(player.into()))?)?;
        Ok(())
    }
    pub fn player_query_ip(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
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
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "{}{} IP address: {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                jstr(&nn(&target_player)?.get_current_ip(cx)?)
            )),
        )?;
        Ok(())
    }
    pub fn send_yoptin_screen(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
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
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (nn(&target_player)?.get_client_version(cx)? <= 75) && (nn(&target_player)?.get_client_version(cx)? >= 61) {
            player.message(
                cx,
                Some(&format!(
                    "{}{} has been sent the yoptin screen",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_username(cx)?
                )),
            )?;
            if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
            {
                nn(&target_player)?.message(
                    cx,
                    Some(&format!(
                        "{}A staff member has sent you to the prototype Yoptin signup screen",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
            }
            action_sender::send_yoptin_screen(cx, target_player)?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}That player is using client {}.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_client_version(cx)?
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}This command only works for clients between mudclient 61 and 75 inclusive.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
        }
        Ok(())
    }
    pub fn spawn_npc(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id] (radius) (time in minutes)",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = -1;
        let caught85: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught85 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [id] (radius) (time in minutes)",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut radius: i32 = -1;
        if args.len() >= 2 {
            let caught86: Result<()> = (|| -> Result<()> {
                radius = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught86 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] (radius) (time in minutes)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            radius = 1;
        }
        let mut time: i32 = -1;
        if args.len() >= 3 {
            let caught87: Result<()> = (|| -> Result<()> {
                time = text::parse_int(&nn(&args.get(2)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught87 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [id] (radius) (time in minutes)",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            time = 10;
        }
        if player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, id)?.is_none() {
            player.message(
                cx,
                Some(&format!("{}Invalid spawn npc id", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?;
            return Ok(());
        }
        let n: Npc = Npc::new_world_i32_i32_i32_i32_i32_i32_i32(
            cx,
            player.get_world(cx)?,
            id,
            player.get_x(cx)?,
            player.get_y(cx)?,
            player.get_x(cx)? - radius,
            player.get_x(cx)? + radius,
            player.get_y(cx)? - radius,
            player.get_y(cx)? + radius,
        )?;
        n.set_should_respawn(cx, false)?;
        player.get_world(cx)?.register_npc(cx, n)?;
        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                SingleEvent::new_with(
                    cx,
                    player.get_world(cx)?,
                    None,
                    time * 60000,
                    "Spawn NPC Command",
                    Rc::new(AdminsAnon2 { outer: self.rc(), n: n.clone() }),
                )?
                .into(),
            ),
        )?;
        player.message(
            cx,
            Some(&format!(
                "{}You have spawned {}, radius: {} for {} minutes",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                jstr(
                    &nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, id)?)?
                        .get_name(cx)?
                ),
                radius,
                time
            )),
        )?;
        Ok(())
    }
    pub fn winter_holiday_event(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if !nn(&config(cx)?)?.want_custom_sprites(cx)? {
            return Ok(());
        }
        let locs: Arr<GameObjectLoc> = arr![
            GameObjectLoc::new(cx, 1238, Point::new(cx, 127, 648)?, 1, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 123, 656)?, 2, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 126, 656)?, 2, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 126, 660)?, 2, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 123, 660)?, 2, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 127, 664)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 122, 664)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 122, 502)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 135, 505)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 133, 512)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 128, 511)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 126, 482)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 136, 482)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 131, 484)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 317, 541)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 317, 538)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 310, 541)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 310, 538)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 498, 462)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 493, 462)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 488, 467)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 502, 467)?, 0, 0)?,
            GameObjectLoc::new(cx, 1238, Point::new(cx, 497, 441)?, 0, 0)?,
        ];
        // Lumbridge
        // Varrock
        // Falador
        // Seers
        let existing_object: Option<GameObject> =
            nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, locs.get(0)?.get_location(cx)?)?;
        // Remove trees
        if existing_object.is_some() && (nn(&existing_object)?.get_id(cx)? == 1238) {
            for i in 0..locs.len() {
                let loc: GameObjectLoc = locs.get(i)?;
                let object: Option<GameObject> =
                    nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, loc.get_location(cx)?)?;
                if object.is_some() {
                    player.get_world(cx)?.unregister_game_object(cx, object)?;
                }
            }
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "{}Christmas trees have been disabled.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
        } else {
            // Spawn trees
            for i in 0..locs.len() {
                let loc: GameObjectLoc = locs.get(i)?;
                let object: Option<GameObject> =
                    nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, loc.get_location(cx)?)?;
                if object.is_some() {
                    player.get_world(cx)?.unregister_game_object(cx, object)?;
                }
                let new_object: GameObject = GameObject::new_world_game_object_loc(cx, player.get_world(cx)?, loc)?;
                player.get_world(cx)?.register_game_object(cx, Some(new_object))?;
            }
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "{}Christmas trees have been enabled.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
        }
        Ok(())
    }
    pub fn spawn_santa(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        let lumbridge_santa: Npc = Npc::new(cx, player.get_world(cx)?, NpcId::SANTA.id(), 124, 658, 0)?;
        lumbridge_santa.set_should_respawn(cx, false)?;
        player.get_world(cx)?.register_npc(cx, lumbridge_santa)?;
        let varrock_santa: Npc = Npc::new(cx, player.get_world(cx)?, NpcId::SANTA.id(), 131, 510, 0)?;
        lumbridge_santa.set_should_respawn(cx, false)?;
        player.get_world(cx)?.register_npc(cx, varrock_santa)?;
        let falador_santa: Npc = Npc::new(cx, player.get_world(cx)?, NpcId::SANTA.id(), 314, 541, 0)?;
        lumbridge_santa.set_should_respawn(cx, false)?;
        player.get_world(cx)?.register_npc(cx, falador_santa)?;
        player.message(cx, Some("Santa Claus has come to town(s)!"))?;
        Ok(())
    }
    pub fn spawn_stock_group_inventory(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
        noted: bool,
    ) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [id or ItemId name] (amount), [id or ItemId name] (amount), ...",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        // validate and set the list
        let list_items: List<(i32, i32)> = List::new();
        let mut id: i32 = 0;
        let mut amount: i32 = 1;
        let mut next_expected: i32 = 0; // 0 = item, 1 = amount
        let mut i: i32 = 0;
        let mut is_last_elem: bool = false;
        let mut elem: Option<String> = None;
        while i < args.len() {
            elem = args.get(i)?;
            is_last_elem = i == (args.len() - 1);
            if next_expected == 0 {
                if !nn(&elem)?.ends_with(",") {
                    next_expected = 1;
                } else {
                    elem = Some(text::substring(&nn(&elem)?, 0, text::last_index_of(&nn(&elem)?, ","))?);
                    amount = 1;
                }
                let caught88: Result<()> = (|| -> Result<()> {
                    id = self.get_item_id(cx, player, elem.clone())?;
                    Ok(())
                })();
                if let Err(e) = caught88 {
                    if e.is(Throwable::Exception) {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}{} [id or ItemId name] (amount), [id or ItemId name] (amount), ...",
                                jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                fastrsc_java::string::to_upper_case(&command)
                            )),
                        )?;
                        return Ok(());
                    } else {
                        return Err(e);
                    }
                }
            } else if next_expected == 1 {
                if !nn(&elem)?.ends_with(",") {
                    if !is_last_elem {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}{} [id or ItemId name] (amount), [id or ItemId name] (amount), ...",
                                jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                fastrsc_java::string::to_upper_case(&command)
                            )),
                        )?;
                        return Ok(());
                    }
                } else {
                    elem = Some(text::substring(&nn(&elem)?, 0, text::last_index_of(&nn(&elem)?, ","))?);
                    next_expected = 0;
                }
                let caught89: Result<()> = (|| -> Result<()> {
                    amount = text::parse_int(&nn(&elem)?)?;
                    amount = 0.max(amount);
                    Ok(())
                })();
                if let Err(e) = caught89 {
                    if e.is(Throwable::Exception) {
                        amount = 1;
                    } else {
                        return Err(e);
                    }
                }
            }
            if nn(&args.get(i)?)?.ends_with(",") || is_last_elem {
                // add to list
                list_items.add((id, amount));
            }
            i += 1;
        }
        let radius: i32 = 15;
        for target_player in player.get_region(cx)?.get_players(cx)?.to_vec() {
            // only stock those near the staff player
            if !target_player.within_range_point_i32(cx, player.get_location(cx)?, radius)? {
                continue;
            }
            if target_player.equals(cx, Obj::from(player))? {
                continue;
            }
            if target_player.has_elevated_priveledges(cx)? {
                // command only applies to non-staff accounts
                continue;
            }
            for item in list_items.to_vec() {
                self.spawn_item_inventory(cx, player, command.clone(), arr![Some(jstr(item.0.clone())), Some(jstr(item.1.clone())), Some(target_player.get_username(cx)?), ], false)?;
            }
        }
        Ok(())
    }
    pub fn start_reset_event(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [hours] [minute]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut execution_count: i32 = 0;
        let caught90: Result<()> = (|| -> Result<()> {
            execution_count = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught90 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [hours] [minute]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut minute: i32 = 0;
        let caught91: Result<()> = (|| -> Result<()> {
            minute = text::parse_int(&nn(&args.get(1)?)?)?;
            if (minute < 0) || (minute > 60) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}The minute of the hour must be between 0 and 60",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
            }
            Ok(())
        })();
        if let Err(ex) = caught91 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [hours] [minute]",
                        jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let event_handler: GameEventHandler = self.get_game_event_handler(cx, player)?;
        if event_handler.has_event(cx, &"HourlyResetEvent".to_string())? {
            player.message(
                cx,
                Some(&format!(
                    "{}There is already an hourly reset running!",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        event_handler
            .add(cx, Some(HourlyResetEvent::new(cx, player.get_world(cx)?, execution_count, minute)?.into()))?;
        player.message(
            cx,
            Some(&format!("{}Starting hourly reset!", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
        )?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                21,
                Some(&format!("{}Started reset event", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn stop_reset_event(&self, cx: &Cx, player: Player) -> Result<()> {
        stream::for_each(
            self.get_game_event_handler(cx, player)?.get_events_class(cx, &"HourlyResetEvent".to_string())?.to_vec(),
            |event: GameTickEvent| -> Result<_> {
                event.stop(cx)?;
                player.message(
                    cx,
                    Some(&format!(
                        "{}Stopping hourly reset!",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
                player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                    cx,
                    StaffLog::new(
                        cx,
                        player,
                        21,
                        Some(&format!(
                            "{}Stopped reset event",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                        )),
                    )?
                    .into(),
                )?;
                Ok(())
            },
        )?;
        Ok(())
    }
    pub fn get_game_event_handler(&self, cx: &Cx, player: Player) -> Result<GameEventHandler> {
        return Ok(player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?);
    }
    pub async fn change_stat_xp(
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
                    "{}{} [player] [experience] OR ",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [experience] OR ",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [experience] [stat] OR",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [experience] [stat]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut stat_name: String = unset();
        let mut should_zero: bool = false;
        let mut experience: i32 = 0;
        let mut typed: i64 = 0;
        let mut stat: i32 = 0;
        let mut other_player: Option<Player> = None;
        let caught92: Result<()> = 'try92: {
            if args.len() == 1 {
                if tri!('try92, text::parse_long(&tri!('try92, nn(&tri!('try92, args.get(0)))))) < 0 {
                    should_zero = true;
                }
                typed = tri!('try92, text::parse_long(&tri!('try92, nn(&tri!('try92, args.get(0))))));
                experience = typed as i32;
                stat = -1;
                stat_name = "".to_string();
            } else {
                if tri!('try92, text::parse_long(&tri!('try92, nn(&tri!('try92, args.get(0)))))) < 0 {
                    should_zero = true;
                }
                typed = tri!('try92, text::parse_long(&tri!('try92, nn(&tri!('try92, args.get(0))))));
                experience = typed as i32;
                let caught93: Result<()> = async {
                    stat = text::parse_int(&nn(&args.get(1)?)?)?;
                    Ok(())
                }
                .await;
                if let Err(ex) = caught93 {
                    if ex.is(Throwable::NumberFormatException) {
                        stat = tri!('try92, tri!('try92, tri!('try92, tri!('try92, tri!('try92, player.get_world(cx)).get_server(cx)).get_constants(cx)).get_skills(cx)).get_skill_index(cx, &fastrsc_java::string::to_lower_case(&tri!('try92, nn(&tri!('try92, args.get(1)))))));
                        if stat == (-1) {
                            tri!('try92, player.message(cx, Some(&format!("{}Invalid stat", jstr(&tri!('try92, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                            return Ok(());
                        }
                    } else {
                        break 'try92 Err(ex);
                    }
                }
                let caught94: Result<()> = async {
                    stat_name = player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_constants(cx)?
                        .get_skills(cx)?
                        .get_skill_name(cx, stat)?;
                    Ok(())
                }
                .await;
                if let Err(ex) = caught94 {
                    if ex.is(Throwable::IndexOutOfBoundsException) {
                        tri!('try92, player.message(cx, Some(&format!("{}Invalid stat", jstr(&tri!('try92, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                        return Ok(());
                    } else {
                        break 'try92 Err(ex);
                    }
                }
            }
            other_player = Some(player);
            Ok(())
        };
        if let Err(ex) = caught92 {
            if ex.is(Throwable::NumberFormatException) {
                other_player = player
                    .get_world(cx)?
                    .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
                if args.len() < 2 {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] [experience] OR ",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [experience] OR ",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] [experience] [stat] OR",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [experience] [stat]",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else if args.len() == 2 {
                    let caught95: Result<()> = async {
                        if text::parse_long(&nn(&args.get(1)?)?)? < 0 {
                            should_zero = true;
                        }
                        typed = text::parse_long(&nn(&args.get(1)?)?)?;
                        experience = typed as i32;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught95 {
                        if e.is(Throwable::NumberFormatException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [experience] OR ",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [experience] OR ",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [experience] [stat] OR",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [experience] [stat]",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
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
                    let caught96: Result<()> = async {
                        if text::parse_long(&nn(&args.get(1)?)?)? < 0 {
                            should_zero = true;
                        }
                        typed = text::parse_long(&nn(&args.get(1)?)?)?;
                        experience = typed as i32;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught96 {
                        if e.is(Throwable::NumberFormatException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [experience] OR ",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [experience] OR ",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [experience] [stat] OR",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [experience] [stat]",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            return Ok(());
                        } else {
                            return Err(e);
                        }
                    }
                    let caught97: Result<()> = async {
                        stat = text::parse_int(&nn(&args.get(2)?)?)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught97 {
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
                                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                                    )),
                                )?;
                                return Ok(());
                            }
                        } else {
                            return Err(e);
                        }
                    }
                    let caught98: Result<()> = async {
                        stat_name = player
                            .get_world(cx)?
                            .get_server(cx)?
                            .get_constants(cx)?
                            .get_skills(cx)?
                            .get_skill_name(cx, stat)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught98 {
                        if e.is(Throwable::IndexOutOfBoundsException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}Invalid stat",
                                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (!player.is_admin(cx)?) && (nn(&other_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not modify other players' stats.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if should_zero {
            experience = 0;
        }
        if player.get_world(cx)?.get_server(cx)?.get_config(cx)?.want_experience_cap(cx)?
            && ((experience as u32 as i64)
                >= (nn(&other_player)?.get_world(cx)?.get_server(cx)?.get_config(cx)?.experience_limit(cx)? as u32
                    as i64))
        {
            experience = nn(&other_player)?.get_world(cx)?.get_server(cx)?.get_config(cx)?.experience_limit(cx)?;
        }
        let mut experience_st: String = integer::to_unsigned_string(cx, experience)?;
        // Without want_experience_cap the count typed is set whole, no limit held to and no int to wrap in:
        // a deliberate deviation (design §2, D-uncapped-experience).
        let uncapped: bool = player.get_world(cx)?.engine(cx)?.uncapped_experience(cx)?;
        let uncapped_experience: i64 = if should_zero { 0 } else { typed };
        if uncapped {
            experience_st = jstr(uncapped_experience);
        }
        if stat != (-1) {
            if uncapped {
                nn(&other_player)?.get_skills(cx)?.set_experience_i32_i64(cx, stat, uncapped_experience)?;
            } else {
                nn(&other_player)?.get_skills(cx)?.set_experience(cx, stat, experience)?;
            }
            // The drain's count is kept, a deliberate deviation (design §2, U200).
            nn(&other_player)?.check_equipment(cx).await?;
            player.message(
                cx,
                Some(&format!(
                    "{}You have set {}'s {} to experience {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    nn(&other_player)?.get_username(cx)?,
                    stat_name,
                    experience_st
                )),
            )?;
            nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            if (player.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, other_player.map(Into::into))?)
            {
                nn(&other_player)?.message(
                    cx,
                    Some(&format!(
                        "{}Your {} has been set to experience {} by a staff member",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        stat_name,
                        experience_st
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
                    if uncapped {
                        nn(&other_player)?.get_skills(cx)?.set_experience_i32_i64(cx, i, uncapped_experience)?;
                    } else {
                        nn(&other_player)?.get_skills(cx)?.set_experience(cx, i, experience)?;
                    }
                    i += 1;
                }
            }
            // The drain's count is kept, a deliberate deviation (design §2, U200).
            nn(&other_player)?.check_equipment(cx).await?;
            player.message(
                cx,
                Some(&format!(
                    "{}You have set {}'s stats to experience {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    nn(&other_player)?.get_username(cx)?,
                    experience_st
                )),
            )?;
            nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            if player.get_party(cx)?.is_some() {
                nn(&player.get_party(cx)?)?.send_party(cx)?;
            }
            if nn(&other_player)?.get_username_hash(cx)? != player.get_username_hash(cx)? {
                if nn(&other_player)?.get_party(cx)?.is_some() {
                    nn(&nn(&other_player)?.get_party(cx)?)?.send_party(cx)?;
                }
                if !player.is_invisible_to(cx, other_player.map(Into::into))? {
                    nn(&other_player)?.message(
                        cx,
                        Some(&format!(
                            "{}All of your stats have been set to experience {} by a staff member",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                            experience_st
                        )),
                    )?;
                }
                nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            }
        }
        Ok(())
    }
    pub async fn change_max_stat(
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
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [level] OR ",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [level] [stat] OR",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "{}{} [level] [stat]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut stat_name: String = unset();
        let mut level: i32 = 0;
        let mut stat: i32 = 0;
        let mut other_player: Option<Player> = None;
        let caught99: Result<()> = 'try99: {
            if args.len() == 1 {
                level = tri!('try99, text::parse_int(&tri!('try99, nn(&tri!('try99, args.get(0))))));
                stat = -1;
                stat_name = "".to_string();
            } else {
                level = tri!('try99, text::parse_int(&tri!('try99, nn(&tri!('try99, args.get(0))))));
                let caught100: Result<()> = async {
                    stat = text::parse_int(&nn(&args.get(1)?)?)?;
                    Ok(())
                }
                .await;
                if let Err(ex) = caught100 {
                    if ex.is(Throwable::NumberFormatException) {
                        stat = tri!('try99, tri!('try99, tri!('try99, tri!('try99, tri!('try99, player.get_world(cx)).get_server(cx)).get_constants(cx)).get_skills(cx)).get_skill_index(cx, &fastrsc_java::string::to_lower_case(&tri!('try99, nn(&tri!('try99, args.get(1)))))));
                        if stat == (-1) {
                            tri!('try99, player.message(cx, Some(&format!("{}Invalid stat", jstr(&tri!('try99, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                            return Ok(());
                        }
                    } else {
                        break 'try99 Err(ex);
                    }
                }
                let caught101: Result<()> = async {
                    stat_name = player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_constants(cx)?
                        .get_skills(cx)?
                        .get_skill_name(cx, stat)?;
                    Ok(())
                }
                .await;
                if let Err(ex) = caught101 {
                    if ex.is(Throwable::IndexOutOfBoundsException) {
                        tri!('try99, player.message(cx, Some(&format!("{}Invalid stat", jstr(&tri!('try99, cx.statics::<AdminsStatics>()).message_prefix.get())))));
                        return Ok(());
                    } else {
                        break 'try99 Err(ex);
                    }
                }
            }
            other_player = Some(player);
            Ok(())
        };
        if let Err(ex) = caught99 {
            if ex.is(Throwable::NumberFormatException) {
                other_player = player
                    .get_world(cx)?
                    .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
                if args.len() < 2 {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] [level] OR ",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [level] OR ",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] [level] [stat] OR",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [level] [stat]",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else if args.len() == 2 {
                    let caught102: Result<()> = async {
                        level = text::parse_int(&nn(&args.get(1)?)?)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught102 {
                        if e.is(Throwable::NumberFormatException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [level] OR ",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [level] OR ",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [level] [stat] OR",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [level] [stat]",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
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
                    let caught103: Result<()> = async {
                        level = text::parse_int(&nn(&args.get(1)?)?)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught103 {
                        if e.is(Throwable::NumberFormatException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [level] OR ",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [level] OR ",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [player] [level] [stat] OR",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}{} [level] [stat]",
                                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                                    fastrsc_java::string::to_upper_case(&command)
                                )),
                            )?;
                            return Ok(());
                        } else {
                            return Err(e);
                        }
                    }
                    let caught104: Result<()> = async {
                        stat = text::parse_int(&nn(&args.get(2)?)?)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught104 {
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
                                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                                    )),
                                )?;
                                return Ok(());
                            }
                        } else {
                            return Err(e);
                        }
                    }
                    let caught105: Result<()> = async {
                        stat_name = player
                            .get_world(cx)?
                            .get_server(cx)?
                            .get_constants(cx)?
                            .get_skills(cx)?
                            .get_skill_name(cx, stat)?;
                        Ok(())
                    }
                    .await;
                    if let Err(e) = caught105 {
                        if e.is(Throwable::IndexOutOfBoundsException) {
                            player.message(
                                cx,
                                Some(&format!(
                                    "{}Invalid stat",
                                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (!player.is_admin(cx)?) && (nn(&other_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not modify other players' stats.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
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
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if level < 1 {
            level = 1;
        }
        if level > nn(&config(cx)?)?.player_level_limit(cx)? {
            level = nn(&config(cx)?)?.player_level_limit(cx)?;
        }
        if stat != (-1) {
            nn(&other_player)?.get_skills(cx)?.set_level_to(cx, stat, level)?;
            // The drain's count is kept, a deliberate deviation (design §2, U200).
            nn(&other_player)?.check_equipment(cx).await?;
            player.message(
                cx,
                Some(&format!(
                    "{}You have set {}'s {} to level {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    nn(&other_player)?.get_username(cx)?,
                    stat_name,
                    level
                )),
            )?;
            nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            if (player.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, other_player.map(Into::into))?)
            {
                nn(&other_player)?.message(
                    cx,
                    Some(&format!(
                        "{}Your {} has been set to level {} by a staff member",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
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
                    nn(&other_player)?.get_skills(cx)?.set_level_to(cx, i, level)?;
                    i += 1;
                }
            }
            // The drain's count is kept, a deliberate deviation (design §2, U200).
            nn(&other_player)?.check_equipment(cx).await?;
            player.message(
                cx,
                Some(&format!(
                    "{}You have set {}'s stats to level {}",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                    nn(&other_player)?.get_username(cx)?,
                    level
                )),
            )?;
            nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            if player.get_party(cx)?.is_some() {
                nn(&player.get_party(cx)?)?.send_party(cx)?;
            }
            if nn(&other_player)?.get_username_hash(cx)? != player.get_username_hash(cx)? {
                if nn(&other_player)?.get_party(cx)?.is_some() {
                    nn(&nn(&other_player)?.get_party(cx)?)?.send_party(cx)?;
                }
                if !player.is_invisible_to(cx, other_player.map(Into::into))? {
                    nn(&other_player)?.message(
                        cx,
                        Some(&format!(
                            "{}All of your stats have been set to level {} by a staff member",
                            jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                            level
                        )),
                    )?;
                }
                nn(&other_player)?.get_skills(cx)?.send_update_all(cx)?;
            }
        }
        Ok(())
    }
    pub fn copy_password(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        //Make sure we have a player to copy from and to.
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [fromPlayer] [toPlayer]",
                    jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let from_name: String = text::replace_all(&nn(&args.get(0)?)?, "[._]", " ")?;
        let to_name: String = text::replace_all(&nn(&args.get(1)?)?, "[._]", " ")?;
        let from_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, Some(&from_name))?)?;
        let to_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, Some(&to_name))?)?;
        // A player online on another world is online: a deliberate deviation (design §2, D-account-target-elsewhere).
        let from_online: bool = from_player.is_some() || elsewhere::online(cx, player, Some(&from_name))?;
        let to_online: bool = to_player.is_some() || elsewhere::online(cx, player, Some(&to_name))?;
        //Make sure that both players are offline first.
        if from_online || to_online {
            if from_online && to_online {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Both players '{}' and '{}' are currently online, please try again later.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        from_name,
                        to_name
                    )),
                )?;
            } else if from_online {
                player.message(
                    cx,
                    Some(&format!(
                        "{}The player '{}' is currently online, please try again later.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        from_name
                    )),
                )?;
            } else {
                //This one shouldn't happen, it means the target player is already online, which means they probably don't need their password reset?
                player.message(
                    cx,
                    Some(&format!(
                        "{}The player '{}' is currently online, please try again later.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        to_name
                    )),
                )?;
                cx.statics::<AdminsStatics>()?
                    .logger
                    .get()
                    .warn(cx, &format!("Warning: copy password target player {} is already online?", to_name))?;
            }
            return Ok(());
        }
        let from_player_data: Option<PlayerLoginData> =
            player.get_world(cx)?.get_server(cx)?.get_database(cx)?.get_player_login_data(cx, &from_name)?;
        let to_player_data: Option<PlayerLoginData> =
            player.get_world(cx)?.get_server(cx)?.get_database(cx)?.get_player_login_data(cx, &to_name)?;
        //Make sure both players exist.
        if from_player_data.is_none() || to_player_data.is_none() {
            if from_player_data.is_none() && to_player_data.is_none() {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Both players do not exist.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                    )),
                )?;
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} does not exist.",
                        jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                        (if (from_player_data.is_none()) { from_name.clone() } else { to_name.clone() })
                    )),
                )?;
            }
            return Ok(());
        }
        // An account of the issuer's rank or above is refused, as a staff member's stats are: a deliberate deviation (design §2, D-staff-rank-checks).
        if staff_rank::protects(cx, player, Some(&to_name))? {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not modify the password of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let caught106: Result<()> = (|| -> Result<()> {
            player.get_world(cx)?.get_server(cx)?.get_database(cx)?.query_copy_password(
                cx,
                &to_name,
                nn(&from_player_data)?.password(cx)?.as_deref(),
                nn(&from_player_data)?.salt(cx)?.as_deref(),
            )?;
            Ok(())
        })();
        if let Err(ex) = caught106 {
            if ex.is(Throwable::GameDatabaseException) {
                cx.statics::<AdminsStatics>()?.logger.get().catching(cx, ex.clone())?;
                player.message(cx, Some(&format!("Database error copying password: {}", jstr(&ex.get_message()))))?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.message(
            cx,
            Some(&format!(
                "{}The password for {} has been updated to the password from {}",
                jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()),
                to_name,
                from_name
            )),
        )?;
        Ok(())
    }
}
impl CommandTrigger for Admins {
    fn block_command(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<bool> {
        return Ok(player.is_admin(cx)?);
    }
    fn on_command<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if cx.statics::<AdminsStatics>()?.message_prefix.get().is_none() {
                cx.statics::<AdminsStatics>()?.message_prefix.set(nn(&config(cx)?)?.message_prefix(cx)?);
            }
            if cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get().is_none() {
                cx.statics::<AdminsStatics>()?.bad_syntax_prefix.set(nn(&config(cx)?)?.bad_syntax_prefix(cx)?);
            }
            if fastrsc_java::string::equals_ignore_case(&command, "saveall") {
                self.save_all(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "holidaydrop") {
                self.start_holiday_drop(cx, player, command.clone(), args.clone(), false)?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "stopholidaydrop")
                || fastrsc_java::string::equals_ignore_case(&command, "cancelholidaydrop"))
                || fastrsc_java::string::equals_ignore_case(&command, "christmasiscancelled")
            {
                self.stop_holiday_drop(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "cabbagehalloweendrop") {
                self.cabbage_halloween_drop(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "restart") {
                self.server_restart(cx, player, args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "gi")
                || fastrsc_java::string::equals_ignore_case(&command, "gitem"))
                || fastrsc_java::string::equals_ignore_case(&command, "grounditem")
            {
                self.spawn_ground_item(cx, player, command.clone(), args.clone())?;
            } else if ((((fastrsc_java::string::equals_ignore_case(&command, "rgi")
                || fastrsc_java::string::equals_ignore_case(&command, "rgitem"))
                || fastrsc_java::string::equals_ignore_case(&command, "rgrounditem"))
                || fastrsc_java::string::equals_ignore_case(&command, "removegi"))
                || fastrsc_java::string::equals_ignore_case(&command, "removegitem"))
                || fastrsc_java::string::equals_ignore_case(&command, "removegrounditem")
            {
                self.remove_ground_item(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "shutdown") {
                self.server_shutdown(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "update") {
                self.server_update(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "clearipbans") {
                self.clear_ip_bans(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "viewipban")
                || fastrsc_java::string::equals_ignore_case(&command, "checkipban")
            {
                self.view_ip_ban(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "viewipbanslist")
                || fastrsc_java::string::equals_ignore_case(&command, "viewipbanlist"))
                || fastrsc_java::string::equals_ignore_case(&command, "checkipbanslist"))
                || fastrsc_java::string::equals_ignore_case(&command, "checkipbanlist")
            {
                self.view_ip_bans_list(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "clearipmutes") {
                self.clear_ip_mutes(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "viewipmute")
                || fastrsc_java::string::equals_ignore_case(&command, "checkipmute")
            {
                self.view_ip_mute(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "viewipmuteslist")
                || fastrsc_java::string::equals_ignore_case(&command, "viewipmutelist"))
                || fastrsc_java::string::equals_ignore_case(&command, "checkipmuteslist"))
                || fastrsc_java::string::equals_ignore_case(&command, "checkipmutelist")
            {
                self.view_ip_mutes_list(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "fixloggedincount") {
                self.recalc_logged_in_counts(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "getloggedincount") {
                self.obtain_logged_in_counts(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "item") {
                self.spawn_item_inventory(cx, player, command.clone(), args.clone(), false)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "ritem") {
                self.remove_item_inventory(cx, player, command.clone(), args.clone()).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "rbitem") {
                self.remove_item_bank(cx, player, command.clone(), args.clone()).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "swapitem") {
                self.swap_item_inventory(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "certeditem") || (command == "noteditem") {
                self.spawn_item_inventory(cx, player, command.clone(), args.clone(), true)?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "bankitem")
                || fastrsc_java::string::equals_ignore_case(&command, "bitem"))
                || fastrsc_java::string::equals_ignore_case(&command, "addbank")
            {
                self.spawn_item_bank(cx, player, command.clone(), args.clone())?;
            } else if command == "fillbank" {
                self.spawn_item_bank_fill(cx, player)?;
            } else if command == "unfillbank" {
                self.remove_item_bank_all(cx, player, Some(player.get_username(cx)?)).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "quickauction") {
                self.open_auction_house(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "quickbank") {
                // Show the bank screen to yourself
                // warning: does not check UIM or bank PIN!
                player.set_accessing_bank(cx, true)?;
                action_sender::show_bank(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "beastmode") {
                self.spawn_item_best_in_slot(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "heal") {
                self.restore_player_hits(cx, player, args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "recharge")
                || fastrsc_java::string::equals_ignore_case(&command, "healprayer"))
                || fastrsc_java::string::equals_ignore_case(&command, "healp")
            {
                self.restore_player_prayer(cx, player, args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "hp")
                || fastrsc_java::string::equals_ignore_case(&command, "sethp"))
                || fastrsc_java::string::equals_ignore_case(&command, "hits"))
                || fastrsc_java::string::equals_ignore_case(&command, "sethits")
            {
                self.restore_player_hits2(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "prayer")
                || fastrsc_java::string::equals_ignore_case(&command, "setprayer")
            {
                self.restore_player_prayer2(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "kill") {
                self.kill_player(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "damage")
                || fastrsc_java::string::equals_ignore_case(&command, "dmg"))
            {
                self.damage_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "wipeinventory")
                || fastrsc_java::string::equals_ignore_case(&command, "wipeinv")
            {
                self.remove_item_inventory_all(cx, player, command.clone(), args.clone()).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "wipebank") {
                if args.len() < 1 {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player]",
                            jstr(&cx.statics::<AdminsStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                }
                self.remove_item_bank_all(cx, player, args.get(0)?).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "massitem") {
                self.spawn_ground_item_worldwide(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "massnpc") {
                self.spawn_npc_worldwide(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "playertalk") {
                self.player_talk(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "smitenpc")
                || fastrsc_java::string::equals_ignore_case(&command, "damagenpc"))
                || fastrsc_java::string::equals_ignore_case(&command, "dmgnpc"))
            {
                self.damage_npc(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "npcevent") {
                self.start_npc_event(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "chickenevent") {
                self.start_chicken_event(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "stopnpcevent")
                || fastrsc_java::string::equals_ignore_case(&command, "cancelnpcevent"))
                || fastrsc_java::string::equals_ignore_case(&command, "stopchickenevent")
            {
                self.stop_npc_event(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "getnpcevent")
                || fastrsc_java::string::equals_ignore_case(&command, "checknpcevent")
            {
                self.check_npc_event(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "wildrule") {
                self.set_wilderness_rule(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "freezexp")
                || fastrsc_java::string::equals_ignore_case(&command, "freezeexp"))
                || fastrsc_java::string::equals_ignore_case(&command, "freezeexperience")
            {
                self.freeze_experience(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "shootme") {
                self.npc_shoot_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "npcrangeevent") {
                self.npc_shoot_npc(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "npcfightevent") {
                self.npc_fight_player_other(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "npcrangedlvl") {
                self.npc_query_ranged_level(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "getnpcstats") {
                self.npc_query_stats(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "strpotnpc") {
                self.npc_increase_strength(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "combatstylenpc") {
                self.npc_query_combat_style(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "combatstyle") {
                self.player_query_combat_style(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setnpcstats") {
                self.npc_set_stats(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "skull")
                || fastrsc_java::string::equals_ignore_case(&command, "unskull"))
                || fastrsc_java::string::equals_ignore_case(&command, "rskull")
            {
                self.player_skull(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "npcrangeevent2") {
                self.npc_ranged_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "ip") {
                self.player_query_ip(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "yoptin") {
                self.send_yoptin_screen(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "spawnnpc") {
                self.spawn_npc(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "winterholidayevent")
                || fastrsc_java::string::equals_ignore_case(&command, "toggleholiday")
            {
                self.winter_holiday_event(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "santaclausiscomingtotown") {
                self.spawn_santa(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "resetevent") {
                self.start_reset_event(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "stopresetevent")
                || fastrsc_java::string::equals_ignore_case(&command, "cancelresetevent")
            {
                self.stop_reset_event(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "givemodtools") {
                self.give_mod_tools(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "givetools") {
                self.give_tools(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "lemons")
                || fastrsc_java::string::equals_ignore_case(&command, "lemon")
            {
                self.give_lemons(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setmaxplayersperip")
                || fastrsc_java::string::equals_ignore_case(&command, "smppi")
            {
                self.set_max_players_per_ip(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setmaxconnectionsperip")
                || fastrsc_java::string::equals_ignore_case(&command, "smcpi")
            {
                self.set_max_connections_per_ip(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setmaxconnectionspersecond")
                || fastrsc_java::string::equals_ignore_case(&command, "smcps")
            {
                self.set_max_connections_per_second(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "stockgroup") {
                self.spawn_stock_group_inventory(cx, player, command.clone(), args.clone(), false)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setpidshuffleinterval") {
                self.set_pid_shuffling_schedule(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "follow") && system_util::is_embedded(cx)? {
                self.follow_player(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "unhash") {
                // A hash missing or no number ends the command, a deliberate deviation (design §2, U80).
                let mut hash: i64 = 0;
                let caught107: Result<()> = async {
                    hash = text::parse_long(&nn(&args.get(0)?)?)?;
                    Ok(())
                }
                .await;
                if let Err(e) = caught107 {
                    if e.is(Throwable::ArrayIndexOutOfBoundsException) || e.is(Throwable::NumberFormatException) {
                        return Ok(());
                    } else {
                        return Err(e);
                    }
                }
                player.message(cx, Some(&data_conversions::hash_to_username(cx, hash)?))?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "hash") {
                player.message(
                    cx,
                    Some(&text::format(
                        "%d",
                        &[Arg::Long(data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)],
                    )?),
                )?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setglobalcooldown") {
                self.set_global_cooldown(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setgloballevelreq") {
                self.set_global_level_req(cx, player, command.clone(), args.clone())?;
            } else if (((fastrsc_java::string::equals_ignore_case(&command, "xpstat")
                || fastrsc_java::string::equals_ignore_case(&command, "xpstats"))
                || fastrsc_java::string::equals_ignore_case(&command, "setxpstat"))
                || fastrsc_java::string::equals_ignore_case(&command, "setxpstats"))
                || fastrsc_java::string::equals_ignore_case(&command, "setxp")
            {
                self.change_stat_xp(cx, player, command.clone(), args.clone()).await?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "stat")
                || fastrsc_java::string::equals_ignore_case(&command, "stats"))
                || fastrsc_java::string::equals_ignore_case(&command, "setstat"))
                || fastrsc_java::string::equals_ignore_case(&command, "setstats")
            {
                self.change_max_stat(cx, player, command.clone(), args.clone()).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "reloadworld")
                || fastrsc_java::string::equals_ignore_case(&command, "reloadland")
            {
                nn(&player.get_world(cx)?.get_world_loader(cx)?)?.load_world(cx)?;
                player.message(
                    cx,
                    Some(&format!("{}World Reloaded", jstr(&cx.statics::<AdminsStatics>()?.message_prefix.get()))),
                )?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "copypassword")
                || fastrsc_java::string::equals_ignore_case(&command, "copypass"))
                || fastrsc_java::string::equals_ignore_case(&command, "copypw")
            {
                self.copy_password(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "sddrmdbr")
                || fastrsc_java::string::equals_ignore_case(&command, "setdowntimereportmillis")
            {
                self.set_downtime_report_millis(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "smtm")
                || fastrsc_java::string::equals_ignore_case(&command, "setmonitortimeoutmillis")
            {
                self.set_monitor_timeout_millis(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "sqlerrorreportingtest") {
                self.sql_error_reporting_test(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "mip")
                || fastrsc_java::string::equals_ignore_case(&command, "smip"))
                || fastrsc_java::string::equals_ignore_case(&command, "setmonitorip"))
                || fastrsc_java::string::equals_ignore_case(&command, "monitorip")
            {
                self.set_downtime_monitor_ip(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "mas")
                || fastrsc_java::string::equals_ignore_case(&command, "smas"))
                || fastrsc_java::string::equals_ignore_case(&command, "setmonitorautomaticshutdown"))
                || fastrsc_java::string::equals_ignore_case(&command, "monitorautomaticshutdown")
            {
                self.set_downtime_monitor_automatic_shutdown(cx, player, command.clone(), args.clone())?;
            }
            Ok(())
            /*else if (command.equalsIgnoreCase("fakecrystalchest")) {
                fakeCrystalChest(player, args);
            } */
        })
    }
}
pub struct AdminsAnon1 {
    outer: Rc<Admins>,
    n: Npc,
}
impl SingleEventHooks for AdminsAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        self.n.remove(cx)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.Admins$1"
    }
}
pub struct AdminsAnon2 {
    outer: Rc<Admins>,
    n: Npc,
}
impl SingleEventHooks for AdminsAnon2 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        self.n.remove(cx)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.Admins$2"
    }
}
