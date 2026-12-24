// Translated from fastrsc/content/plugins/authentic/commands/SuperModerator.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::database::impl_::mysql::queries::logging::staff_log::StaffLog;
use fastrsc_content_api::api::database::struct_::linked_player::LinkedPlayer;
use fastrsc_content_api::api::database::struct_::player_ips::PlayerIps;
use fastrsc_content_api::api::event::delayed_event::DelayedEvent;
use fastrsc_content_api::api::event::delayed_event::DelayedEventHooks;
use fastrsc_content_api::api::event::rsc::immediate_event::ImmediateEvent;
use fastrsc_content_api::api::event::rsc::immediate_event::ImmediateEventHooks;
use fastrsc_content_api::api::login::character_create_request::CharacterCreateRequest;
use fastrsc_content_api::api::login::login_request::LoginRequest;
use fastrsc_content_api::api::login::login_request::LoginRequestHooks;
use fastrsc_content_api::api::login::validated_login::ValidatedLogin;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::unregister_forcefulness::UnregisterForcefulness;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::triggers::command_trigger::CommandTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::rsc::string_util;
use fastrsc_content_api::api::util::staff_rank;
use fastrsc_content_api::ext::fastrsc::server::net::client_addresses;
use fastrsc_content_api::ext::fastrsc::server::staff::sanction_reach;
use fastrsc_content_api::ext::fastrsc::server::staff::sanction_reach::SanctionReachKind;
use fastrsc_content_api::ext::java::text::date_format;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

/// The static fields of `SuperModerator` that are no constants, one set per world.
pub struct SuperModeratorStatics {
    pub logger: Field<Logger>,
    pub message_prefix: Field<Option<String>>,
    pub bad_syntax_prefix: Field<Option<String>>,
}
impl Statics for SuperModeratorStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"SuperModerator".to_string())?;
        #[allow(unused_mut)]
        let mut st_message_prefix: Option<String> = None;
        #[allow(unused_mut)]
        let mut st_bad_syntax_prefix: Option<String> = None;
        Ok(SuperModeratorStatics {
            logger: Field::new(st_logger),
            message_prefix: Field::new(st_message_prefix),
            bad_syntax_prefix: Field::new(st_bad_syntax_prefix),
        })
    }
}
pub struct SuperModerator {
    me: Weak<SuperModerator>,
}
impl SuperModerator {
    pub fn new(cx: &Cx) -> Result<Rc<SuperModerator>> {
        Ok(Rc::new_cyclic(|me| SuperModerator { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SuperModerator> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn set_cache(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (name) [cache_key] [cache_value]",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let key_arg: i32 = if args.len() >= 3 { 1 } else { 0 };
        let val_arg: i32 = if args.len() >= 3 { 2 } else { 1 };
        let target_player: Option<Player> = if args.len() >= 3 {
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?
        } else {
            Some(player)
        };
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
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
                    "{}You can not modify cache of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if nn(&args.get(key_arg)?)? == "invisible" {
            player.message(
                cx,
                Some(&format!(
                    "{}Can not change that cache value. Use ::invisible instead.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if nn(&args.get(key_arg)?)? == "invulnerable" {
            player.message(
                cx,
                Some(&format!(
                    "{}Can not change that cache value. Use ::invulnerable instead.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        // The user's mutes and map opt-out are no cache keys: a deliberate deviation (design §2, D-user-flags).
        let flag_command: Option<String> = staff_rank::user_flag_command(cx, args.get(key_arg)?.as_deref())?;
        if flag_command.is_some() {
            player.message(
                cx,
                Some(&format!(
                    "{}Can not change that cache value. Use {} instead.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    jstr(&flag_command)
                )),
            )?;
            return Ok(());
        }
        if nn(&target_player)?.get_cache(cx)?.has_key(cx, args.get(key_arg)?.as_deref())? {
            player.message(
                cx,
                Some(&format!(
                    "{}{} already has that setting set.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_username(cx)?
                )),
            )?;
            return Ok(());
        }
        let caught1: Result<()> = (|| -> Result<()> {
            let value: i32 = text::parse_int(&nn(&args.get(val_arg)?)?)?;
            nn(&target_player)?.get_cache(cx)?.store_str_i64(cx, args.get(key_arg)?.as_deref(), value as i64)?;
            Ok(())
        })();
        if let Err(e) = caught1 {
            if e.is(Throwable::NumberFormatException) {
                let caught2: Result<()> = (|| -> Result<()> {
                    let value: bool = data_conversions::parse_boolean(cx, args.get(val_arg)?.as_deref())?;
                    nn(&target_player)?.get_cache(cx)?.store(cx, args.get(key_arg)?.as_deref(), value)?;
                    Ok(())
                })();
                if let Err(ex) = caught2 {
                    if ex.is(Throwable::NumberFormatException) {
                        nn(&target_player)?.get_cache(cx)?.store_str_str(
                            cx,
                            args.get(key_arg)?.as_deref(),
                            args.get(val_arg)?.as_deref(),
                        )?;
                    } else {
                        return Err(ex);
                    }
                }
            } else {
                return Err(e);
            }
        }
        player.message(
            cx,
            Some(&format!(
                "{}Added {} with value {} to {}'s cache",
                jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                jstr(&args.get(key_arg)?),
                jstr(&args.get(val_arg)?),
                nn(&target_player)?.get_username(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn remove_cache(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (name) [cache_key]",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let key_arg: i32 = if args.len() >= 2 { 1 } else { 0 };
        let target_player: Option<Player> = if args.len() >= 2 {
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?
        } else {
            Some(player)
        };
        if target_player.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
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
                    "{}You can not modify cache of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        // The user's mutes and map opt-out are no cache keys: a deliberate deviation (design §2, D-user-flags).
        let flag_command: Option<String> = staff_rank::user_flag_command(cx, args.get(key_arg)?.as_deref())?;
        if flag_command.is_some() {
            player.message(
                cx,
                Some(&format!(
                    "{}Can not change that cache value. Use {} instead.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    jstr(&flag_command)
                )),
            )?;
            return Ok(());
        }
        if !nn(&target_player)?.get_cache(cx)?.has_key(cx, args.get(key_arg)?.as_deref())? {
            player.message(
                cx,
                Some(&format!(
                    "{}{} does not have the cache key {} set",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_username(cx)?,
                    jstr(&args.get(key_arg)?)
                )),
            )?;
            return Ok(());
        }
        nn(&target_player)?.get_cache(cx)?.remove(cx, args.get(key_arg)?.as_deref())?;
        player.message(
            cx,
            Some(&format!(
                "{}Removed {}'s cache key {}",
                jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                jstr(&args.get(key_arg)?)
            )),
        )?;
        Ok(())
    }
    pub fn set_quest(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 3 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [questId] (stage)",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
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
                    "{}You can not modify quests of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut quest: i32 = 0;
        let caught3: Result<()> = (|| -> Result<()> {
            quest = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught3 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [player] [questId] (stage)",
                        jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut stage: i32 = 0;
        if args.len() >= 3 {
            let caught4: Result<()> = (|| -> Result<()> {
                stage = text::parse_int(&nn(&args.get(2)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught4 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [player] [questId] (stage)",
                            jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            stage = 0;
        }
        nn(&target_player)?.update_quest_stage(cx, quest, stage)?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}A staff member has changed your quest stage for QuestID {} to stage {}",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    quest,
                    stage
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}You have changed {}'s QuestID: {} to Stage: {}.",
                jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                quest,
                stage
            )),
        )?;
        Ok(())
    }
    pub async fn set_quest_complete(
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
                    "{}{} [player] [questId]",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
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
                    "{}You can not modify quests of a staff member of equal or greater rank.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut quest: i32 = 0;
        let caught5: Result<()> = async {
            quest = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        }
        .await;
        if let Err(ex) = caught5 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [player] [questId]",
                        jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        nn(&target_player)?.send_quest_complete(cx, quest).await?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}A staff member has changed your quest to completed for QuestID {}",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    quest
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}You have completed Quest ID {} for {}",
                jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                quest,
                nn(&target_player)?.get_username(cx)?
            )),
        )?;
        Ok(())
    }
    pub async fn complete_all_quests(&self, cx: &Cx, player: Player) -> Result<()> {
        for quest in player.get_world(cx)?.get_quests(cx)?.to_vec() {
            self.set_quest_complete(
                cx,
                player,
                "questcomplete".to_string(),
                arr![Some(player.get_username(cx)?), Some(jstr(quest.get_quest_id(cx)?)),],
            )
            .await?;
        }
        Ok(())
    }
    pub fn strip_port(&self, cx: &Cx, mut ip: Option<String>) -> Result<Option<String>> {
        // Sometimes we have slashes in IPs that need to be removed
        ip = Some(text::replace_all(&nn(&ip)?, "/", "")?);
        // IPv4
        if nn(&ip)?.contains(".") && nn(&ip)?.contains(":") {
            return Ok(Some(text::substring(&nn(&ip)?, 0, text::last_index_of(&nn(&ip)?, ":"))?));
        }
        return Ok(ip.clone());
    }
    // restriction, but never skip a temp restriction when upgrading to permanent.
    pub fn is_restriction_redundant(
        &self,
        cx: &Cx,
        existing: i64,
        new_expiry: i64,
        now: i64,
        lifting: bool,
    ) -> Result<bool> {
        if lifting {
            return Ok(existing == 0);
        }
        if existing == ((-1) as i64) {
            return Ok(true);
        }
        if new_expiry == ((-1) as i64) {
            return Ok(false);
        }
        return Ok((existing > now) && (existing >= new_expiry));
    }
    // connected from localhost (webclient-only). Follows the same login/creation IP preference as ::banall.
    pub fn resolve_ip_from_username(&self, cx: &Cx, player: Player, username: String) -> Result<Option<String>> {
        let player_ips: Option<PlayerIps> =
            player.get_world(cx)?.get_server(cx)?.get_database(cx)?.player_ips(cx, &username)?;
        if player_ips.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}No player found with the username {}.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    username
                )),
            )?;
            return Ok(None);
        }
        nn(&player_ips)?.set_creation_ip(cx, self.strip_port(cx, nn(&player_ips)?.creation_ip(cx)?)?)?;
        nn(&player_ips)?.set_login_ip(cx, self.strip_port(cx, nn(&player_ips)?.login_ip(cx)?)?)?;
        let local_creation_ip: bool = nn(&nn(&player_ips)?.creation_ip(cx)?)? == "127.0.0.1";
        let local_login_ip: bool = nn(&nn(&player_ips)?.login_ip(cx)?)? == "127.0.0.1";
        let never_logged_in: bool = nn(&nn(&player_ips)?.login_ip(cx)?)? == "0.0.0.0";
        if (local_creation_ip && local_login_ip) || (local_creation_ip && never_logged_in) {
            player.message(
                cx,
                Some(&format!(
                    "{}{} was a webclient-only player.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    username
                )),
            )?;
            return Ok(None);
        } else if local_creation_ip {
            return Ok(nn(&player_ips)?.login_ip(cx)?);
        } else if local_login_ip || never_logged_in {
            return Ok(nn(&player_ips)?.creation_ip(cx)?);
        }
        return Ok(nn(&player_ips)?.login_ip(cx)?);
    }
    pub fn unban_players_by_related_ips(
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
                    "{}{} [username]",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        self.ban_players_by_related_ips(cx, player, command.clone(), arr![args.get(0)?, Some("0".to_string()),])?;
        Ok(())
    }
    pub fn ban_players_by_related_ips(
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
                    "{}{} [username] [time in minutes, -1 for permanent, 0 to unban]",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_player_username: String = nn(&args.get(0)?)?.replace('.', (' ').encode_utf8(&mut [0; 4]));
        let mut minutes: i32 = 0;
        // Parse duration
        if args.len() >= 2 {
            let caught6: Result<()> = (|| -> Result<()> {
                minutes = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught6 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [username] (time in minutes, -1 for permanent, 0 to unban)",
                            jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            minutes = if player.is_admin(cx)? { -1 } else { 60 };
        }
        let caught7: Result<()> = 'try7: {
            if (minutes == 0) && (!tri!('try7, player.is_super_mod(cx))) {
                tri!('try7, player.message(cx, Some(&format!("{}You are not allowed to unban users.", jstr(&tri!('try7, cx.statics::<SuperModeratorStatics>()).message_prefix.get())))));
                return Ok(());
            }
            if (minutes == (-1)) && (!tri!('try7, player.is_super_mod(cx))) {
                tri!('try7, player.message(cx, Some(&format!("{}You are not allowed to permanently ban users.", jstr(&tri!('try7, cx.statics::<SuperModeratorStatics>()).message_prefix.get())))));
                return Ok(());
            }
            if (minutes > 1440) && (!tri!('try7, player.is_super_mod(cx))) {
                tri!('try7, player.message(cx, Some(&format!("{}You are not allowed to ban for more than a day.", jstr(&tri!('try7, cx.statics::<SuperModeratorStatics>()).message_prefix.get())))));
                return Ok(());
            }
            let player_ips: Option<PlayerIps> = tri!('try7, tri!('try7, tri!('try7, tri!('try7, player.get_world(cx)).get_server(cx)).get_database(cx)).player_ips(cx, &target_player_username));
            tri!('try7, tri!('try7, nn(&player_ips)).set_creation_ip(cx, tri!('try7, self.strip_port(cx, tri!('try7, tri!('try7, nn(&player_ips)).creation_ip(cx))))));
            tri!('try7, tri!('try7, nn(&player_ips)).set_login_ip(cx, tri!('try7, self.strip_port(cx, tri!('try7, tri!('try7, nn(&player_ips)).login_ip(cx))))));
            let local_creation_ip: bool =
                tri!('try7, nn(&tri!('try7, tri!('try7, nn(&player_ips)).creation_ip(cx)))) == "127.0.0.1";
            let local_login_ip: bool =
                tri!('try7, nn(&tri!('try7, tri!('try7, nn(&player_ips)).login_ip(cx)))) == "127.0.0.1";
            let never_logged_in: bool =
                tri!('try7, nn(&tri!('try7, tri!('try7, nn(&player_ips)).login_ip(cx)))) == "0.0.0.0";
            let target_player_username_lambda: String = target_player_username.clone();
            if (local_creation_ip && local_login_ip) || (local_creation_ip && never_logged_in) {
                tri!('try7, tri!('try7, tri!('try7, tri!('try7, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try7, ImmediateEvent::new_with(cx, tri!('try7, player.get_world(cx)), "BanAll Localhost Check", Rc::new(SuperModeratorAnon1 {
outer: self.rc(),
target_player_username_lambda: target_player_username_lambda.clone(),
player: player.clone(),
}))).into())));
                return Ok(());
            } else if local_creation_ip {
                tri!('try7, tri!('try7, nn(&player_ips)).set_creation_ip(cx, tri!('try7, tri!('try7, nn(&player_ips)).login_ip(cx))));
            } else if local_login_ip || never_logged_in {
                tri!('try7, tri!('try7, nn(&player_ips)).set_login_ip(cx, tri!('try7, tri!('try7, nn(&player_ips)).creation_ip(cx))));
            }
            let linked_players: List<LinkedPlayer> = List::from_vec(
                tri!('try7, present(tri!('try7, tri!('try7, tri!('try7, tri!('try7, player.get_world(cx)).get_server(cx)).get_database(cx)).linked_players(cx, tri!('try7, tri!('try7, nn(&player_ips)).login_ip(cx)).as_deref(), tri!('try7, tri!('try7, nn(&player_ips)).creation_ip(cx)).as_deref())).to_vec())),
            );
            // Decide who actually needs the ban applied. We skip accounts that are already covered by an
            // equal-or-stronger ban so we do not ban them twice, but temp bans are still upgraded to the new
            // (e.g. permanent) ban rather than being skipped, otherwise they would eventually expire (unban).
            let now: i64 = tri!('try7, tri!('try7, player.get_world(cx)).wall_time(cx));
            let new_ban_until: i64 = if (minutes == (-1)) {
                (-1) as i64
            } else {
                (tri!('try7, tri!('try7, player.get_world(cx)).wall_time(cx)) + ((minutes as i64) * 60000_i64))
            };
            let usernames_to_ban: List<String> = List::new();
            let skipped_usernames: List<String> = List::new();
            let skipped_staff_usernames: List<String> = List::new();
            // linkedPlayers can return the same account more than once (it matches against both the login and
            // creation IP), so de-duplicate by username to avoid banning or listing the same player twice.
            let seen_usernames: Set<String> = Set::hash();
            for lp in linked_players.to_vec() {
                if !seen_usernames
                    .add(fastrsc_java::string::to_lower_case(&tri!('try7, nn(&tri!('try7, lp.username(cx))))))
                {
                    continue;
                }
                // Never action a staff account of the issuer's rank or above (a lower group_id is a higher rank).
                // Equal rank is skipped as ::ban refuses it: a deliberate deviation (design §2, D-staff-rank-checks).
                if tri!('try7, sanction_reach::protects(cx, tri!('try7, player.get_group_id(cx)), tri!('try7, lp.group_id(cx))))
                {
                    skipped_staff_usernames.add(tri!('try7, nn(&tri!('try7, lp.username(cx)))));
                    continue;
                }
                if tri!('try7, self.is_restriction_redundant(cx, tri!('try7, lp.banned(cx)), new_ban_until, now, minutes == 0))
                {
                    skipped_usernames.add(tri!('try7, nn(&tri!('try7, lp.username(cx)))));
                } else {
                    usernames_to_ban.add(tri!('try7, nn(&tri!('try7, lp.username(cx)))));
                }
            }
            tri!('try7, tri!('try7, tri!('try7, tri!('try7, player.get_world(cx)).get_server(cx)).get_database(cx)).ban_players_by_usernames(cx, Some(usernames_to_ban.clone()), player, minutes));
            let action: String = if (minutes == 0) { "unbanned".to_string() } else { "banned".to_string() };
            let duration: String = if (minutes == (-1)) {
                " permanently.".to_string()
            } else {
                if minutes == 0 { ".".to_string() } else { format!(" for {} minutes.", minutes) }
            };
            // Send message to the moderator
            tri!('try7, player.message(cx, Some(&format!("{}{} account(s) related to {} have been {}{}{}{}", jstr(&tri!('try7, cx.statics::<SuperModeratorStatics>()).message_prefix.get()), usernames_to_ban.size(), target_player_username, action, duration, (if skipped_usernames.is_empty() { "".to_string() } else { format!(" ({} skipped)", skipped_usernames.size()) }), (if skipped_staff_usernames.is_empty() { "".to_string() } else { format!(" ({} staff skipped)", skipped_staff_usernames.size()) })))));
            // Log the full list to the console/file
            tri!('try7, tri!('try7, cx.statics::<SuperModeratorStatics>()).logger.get().info(cx, &format!("[BANALL] {} {} all related to {}{} Affected ({}): {}{}{}", tri!('try7, player.get_username(cx)), action, target_player_username, duration, usernames_to_ban.size(), jstr(&usernames_to_ban), (if skipped_usernames.is_empty() { "".to_string() } else { format!(" Skipped already {} ({}): {}", action, skipped_usernames.size(), jstr(&skipped_usernames)) }), (if skipped_staff_usernames.is_empty() { "".to_string() } else { format!(" Skipped staff of equal or greater rank ({}): {}", skipped_staff_usernames.size(), jstr(&skipped_staff_usernames)) }))));
            // Log the full affected list to the staff commands Discord channel.
            let discord_msg: String = format!(
                "{} {} account(s) related to {}{}{}{}{}",
                action,
                usernames_to_ban.size(),
                target_player_username,
                duration,
                (if usernames_to_ban.is_empty() {
                    "".to_string()
                } else {
                    format!(" Affected: {}", usernames_to_ban.to_vec().join(", "))
                }),
                (if skipped_usernames.is_empty() {
                    "".to_string()
                } else {
                    format!(" | Skipped already {}: {}", action, skipped_usernames.to_vec().join(", "))
                }),
                (if skipped_staff_usernames.is_empty() {
                    "".to_string()
                } else {
                    format!(" | Skipped staff: {}", skipped_staff_usernames.to_vec().join(", "))
                })
            );
            if tri!('try7, tri!('try7, tri!('try7, player.get_world(cx)).get_server(cx)).get_discord_service(cx))
                .is_some()
            {
                tri!('try7, tri!('try7, nn(&tri!('try7, tri!('try7, tri!('try7, player.get_world(cx)).get_server(cx)).get_discord_service(cx)))).staff_action_log(cx, player, &discord_msg));
            }
            //Database row per player could get laggy, except we run the queries on the database logger thread so it should be fine.
            for username in usernames_to_ban.to_vec() {
                let log_action: String =
                    if (minutes == 0) { "was unbanned by".to_string() } else { "was banned by".to_string() };
                let log_duration: String = if (minutes == (-1)) {
                    " permanently".to_string()
                } else {
                    if minutes == 0 { "".to_string() } else { format!(" for {} minutes", minutes) }
                };
                tri!('try7, tri!('try7, tri!('try7, tri!('try7, player.get_world(cx)).get_server(cx)).get_game_logger(cx)).add_query(cx, tri!('try7, StaffLog::new_player_i32_player_str(cx, player, 11, None, Some(&format!("{} {} {}{}", username, log_action, tri!('try7, player.get_username(cx)), log_duration)))).into()));
            }
            let no_box: bool = !tri!('try7, tri!('try7, player.get_client_limitations(cx)).supports_message_box(cx));
            let builder: StringBuilder = StringBuilder::new();
            builder.append(
                &(if minutes == 0 { "@gre@Unbanned:@whi@ ".to_string() } else { "@red@Banned:@whi@ ".to_string() }),
            );
            {
                let mut i: i32 = 0;
                while i < usernames_to_ban.size() {
                    let name: String = tri!('try7, usernames_to_ban.get(i));
                    builder.append(&name);
                    if i != (usernames_to_ban.size() - 1) {
                        builder.append("@whi@, ");
                    }
                    let msg: String = jstr(&builder);
                    if no_box {
                        tri!('try7, tri!('try7, tri!('try7, tri!('try7, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try7, ImmediateEvent::new_with(cx, tri!('try7, player.get_world(cx)), "BanAll Player List", Rc::new(SuperModeratorAnon2 {
outer: self.rc(),
msg: msg.clone(),
player: player.clone(),
}))).into())));
                        tri!('try7, builder.set_length(0));
                    }
                    i += 1;
                }
            }
            if !no_box {
                tri!('try7, tri!('try7, tri!('try7, tri!('try7, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try7, ImmediateEvent::new_with(cx, tri!('try7, player.get_world(cx)), "BanAll Box", Rc::new(SuperModeratorAnon3 {
outer: self.rc(),
player: player.clone(),
builder: builder.clone(),
usernames_to_ban: usernames_to_ban.clone(),
}))).into())));
            }
            Ok(())
        };
        if let Err(ex) = caught7 {
            if ex.is(Throwable::GameDatabaseException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}A database error occurred while banning related accounts.",
                        jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                    )),
                )?;
                cx.statics::<SuperModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
            } else {
                return Err(ex);
            }
        }
        Ok(())
    }
    pub fn query_ip_bans(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        let banned_ips: Map<String, i64> =
            nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.get_ip_bans(cx)?;
        // Each IP for the staff rules' IP rank alone, the rest of its line kept, a deliberate deviation (design §2, D-staff-ips).
        let sees_ips: bool = staff_rank::sees_ips(cx, player)?;
        if player.get_client_limitations(cx)?.supports_message_box(cx)? {
            let bans: StringBuilder = StringBuilder::from(&format!(
                "{} % %",
                text::format("Banned IPs (%d)", &[Arg::Int(banned_ips.size()),])?
            ));
            for entry in banned_ips.entries() {
                bans.append(&(if sees_ips { format!("IP: {} - ", entry.0.clone()) } else { "".to_string() }))
                    .append("Unban Date: ")
                    .append(
                        &(if (entry.1.clone() == ((-1) as i64)) {
                            "Never".to_string()
                        } else {
                            date_format::get_instance(cx)?.format(cx, Obj::from(entry.1.clone()))?
                        }),
                    )
                    .append("%");
            }
            action_sender::send_box(cx, Some(player), &jstr(&bans), true)?;
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&text::format("Banned IPs (%d)", &[Arg::Int(banned_ips.size())])?),
            )?;
            for entry in banned_ips.entries() {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "{}{}",
                        (if sees_ips { format!("IP: {} - ", entry.0.clone()) } else { "".to_string() }),
                        text::format(
                            "Unban Date: %s",
                            &[Arg::Str(
                                &(if (entry.1.clone() == ((-1) as i64)) {
                                    "Never".to_string()
                                } else {
                                    date_format::get_instance(cx)?.format(cx, Obj::from(entry.1.clone()))?
                                })
                            ),]
                        )?
                    )),
                )?;
            }
        }
        Ok(())
    }
    pub fn ban_player_ip(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [ip or username] [time in minutes, -1 for permanent, 0 to unban]",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let user_to_ban: i64 = data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?;
        let target_player: Option<Player> = player.get_world(cx)?.get_player(cx, user_to_ban)?;
        let mut ip_to_ban: Option<String> =
            if (target_player.is_some()) { nn(&target_player)?.get_current_ip(cx)? } else { Some("".to_string()) };
        let mut time: i32 = 0;
        if string_util::is_i_pv4_address(cx, args.get(0)?.as_deref())?
            || string_util::is_i_pv6_address(cx, args.get(0)?.as_deref())?
        {
            ip_to_ban = args.get(0)?;
        } else if nn(&ip_to_ban)? == "" {
            // Not a literal IP and not an online player, so resolve an offline player's username to their IP.
            // The rank test below, on the stored group of a target not online here: a deliberate deviation (design §2, U165).
            if staff_rank::protects(cx, player, Some(&nn(&args.get(0)?)?.replace('.', (' ').encode_utf8(&mut [0; 4]))))?
            {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You can not ban a staff member of equal or greater rank.",
                        jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let caught8: Result<()> = (|| -> Result<()> {
                ip_to_ban = self.resolve_ip_from_username(
                    cx,
                    player,
                    nn(&args.get(0)?)?.replace('.', (' ').encode_utf8(&mut [0; 4])),
                )?;
                Ok(())
            })();
            if let Err(ex) = caught8 {
                if ex.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}A database error occurred while looking up that player's IP.",
                            jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<SuperModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
            if ip_to_ban.is_none() {
                // resolveIpFromUsername already messaged the issuer with the reason.
                return Ok(());
            }
        }
        if nn(&ip_to_ban)? == "" {
            player.message(
                cx,
                Some(&format!(
                    "{}You must enter an IP address or username to ban.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if args.len() >= 2 {
            let caught9: Result<()> = (|| -> Result<()> {
                time = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught9 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [ip or username] (time in minutes, -1 for permanent, 0 to unban)",
                            jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            time = if player.is_admin(cx)? { -1 } else { 60 };
        }
        if (time == 0) && (!player.is_admin(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to unban users.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (time == (-1)) && (!player.is_admin(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to permanently ban users.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (time > 1440) && (!player.is_admin(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to ban for more than a day.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        // The website's rank test of a sanction's target, shared (SanctionReach.protects).
        if (target_player.is_some() && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && sanction_reach::protects(cx, player.get_group_id(cx)?, nn(&target_player)?.get_group_id(cx)?)?
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not ban a staff member of equal or greater rank.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        // A host's ban the staff member could not give is not shortened by them, read off the game thread and the ban made
        // once it is read: a deliberate deviation (design §2, D-sanction-reach).
        let banned_until: i64 = if ((time == (-1)) || (time == 0)) {
            time as i64
        } else {
            (player.get_world(cx)?.wall_time(cx)? + (((time * 60) * 1000) as i64))
        };
        let host: Option<String> = ip_to_ban.clone();
        let minutes: i32 = time;
        staff_rank::ip_out_of_reach(
            cx,
            player,
            SanctionReachKind::IP_BAN,
            host.as_deref(),
            banned_until,
            {
                let player = player;
                let this = self.rc();
                move |cx: &Cx, line: String| -> Result<_> {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{}",
                            jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                            line
                        )),
                    )?;
                    Ok(())
                }
            },
            {
                let args = args.clone();
                let player = player;
                let host = host.clone();
                let user_to_ban = user_to_ban;
                let minutes = minutes;
                let this = self.rc();
                move |cx: &Cx, held: bool| -> Result<_> {
                    if held {
                        let shown: String = if (string_util::is_i_pv4_address(cx, args.get(0)?.as_deref())?
                            || string_util::is_i_pv6_address(cx, args.get(0)?.as_deref())?)
                            || staff_rank::sees_ips(cx, player)?
                        {
                            format!("IP {}", jstr(&host))
                        } else {
                            "IP".to_string()
                        };
                        player.message(
                            cx,
                            Some(&format!(
                                "{}{}",
                                jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                                sanction_reach::line(cx, &shown, SanctionReachKind::IP_BAN)?
                            )),
                        )?;
                        return Ok(());
                    }
                    this.ban_player_ip_in_reach(
                        cx,
                        player,
                        args.clone(),
                        player.get_world(cx)?.get_player(cx, user_to_ban)?,
                        host.clone(),
                        minutes,
                    )?;
                    Ok(())
                }
            },
        )?;
        Ok(())
    }
    pub fn ban_player_ip_in_reach(
        &self,
        cx: &Cx,
        player: Player,
        args: Arr<Option<String>>,
        target_player: Option<Player>,
        ip_to_ban: Option<String>,
        time: i32,
    ) -> Result<()> {
        if target_player.is_some() {
            nn(&target_player)?.unregister(
                cx,
                UnregisterForcefulness::FORCED,
                &format!(
                    "You have been banned by {} {}",
                    player.get_username(cx)?,
                    (if time == (-1) { "permanently".to_string() } else { format!(" for {} minutes", time) })
                ),
            )?;
            let user_hash: Option<String> = args.get(0)?;
            let force_unregister: DelayedEvent = DelayedEvent::new_with(
                cx,
                player.get_world(cx)?,
                None,
                1000,
                "Manual Unregister Player",
                Rc::new(SuperModeratorAnon4 { outer: self.rc(), user_hash: user_hash.clone() }),
            )?;
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(cx, Some(force_unregister.into()))?;
        }
        if time == 0 {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new_player_i32_player_str(
                    cx,
                    player,
                    11,
                    target_player,
                    Some(&format!("{} was unbanned by {}", player.get_username(cx)?, player.get_username(cx)?)),
                )?
                .into(),
            )?;
        } else {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new_player_i32_player_str(
                    cx,
                    player,
                    11,
                    target_player,
                    Some(&format!(
                        "{} was banned by {} {}",
                        player.get_username(cx)?,
                        player.get_username(cx)?,
                        (if time == (-1) { "permanently".to_string() } else { format!(" for {} minutes", time) })
                    )),
                )?
                .into(),
            )?;
        }
        //player.message(messagePrefix + player.getWorld().getServer().getLoginExecutor().getPlayerDatabase().banPlayer(usernameToBan, time));
        nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.ip_ban_host(
            cx,
            ip_to_ban.as_deref(),
            if ((time == (-1)) || (time == 0)) {
                time as i64
            } else {
                (player.get_world(cx)?.wall_time(cx)? + (((time * 60) * 1000) as i64))
            },
            "by ipban command",
        )?;
        // An IP not typed is named to the staff rules' IP rank alone, a deliberate deviation (design §2, D-staff-ips).
        let shown_ban: String = if (string_util::is_i_pv4_address(cx, args.get(0)?.as_deref())?
            || string_util::is_i_pv6_address(cx, args.get(0)?.as_deref())?)
            || staff_rank::sees_ips(cx, player)?
        {
            format!("{} ", jstr(&ip_to_ban))
        } else {
            "".to_string()
        };
        if time == 0 {
            player.message(cx, Some(&format!("IP {}has been unbanned.", shown_ban)))?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "IP {}has been banned {}",
                    shown_ban,
                    (if time == (-1) { "permanently".to_string() } else { format!(" for {} minutes", time) })
                )),
            )?;
        }
        Ok(())
    }
    pub fn sync_ip_bans(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.reload_ip_bans(cx)?;
        player.message(cx, Some("IP bans reloaded!"))?;
        Ok(())
    }
    pub fn mute_player_ip(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        // An IP not typed is named to the staff rules' IP rank alone, a deliberate deviation (design §2, D-staff-ips).
        let show_mute: bool = ((args.len() > 0)
            && (string_util::is_i_pv4_address(cx, args.get(0)?.as_deref())?
                || string_util::is_i_pv6_address(cx, args.get(0)?.as_deref())?))
            || staff_rank::sees_ips(cx, player)?;
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [ip or username] [time in minutes, -1 for permanent, 0 to unmute]",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let user_to_mute: i64 = data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?;
        let target_player: Option<Player> = player.get_world(cx)?.get_player(cx, user_to_mute)?;
        let mut ip_to_mute: Option<String> =
            if (target_player.is_some()) { nn(&target_player)?.get_current_ip(cx)? } else { Some("".to_string()) };
        let mut time: i32 = 0;
        if string_util::is_i_pv4_address(cx, args.get(0)?.as_deref())?
            || string_util::is_i_pv6_address(cx, args.get(0)?.as_deref())?
        {
            ip_to_mute = args.get(0)?;
        } else if nn(&ip_to_mute)? == "" {
            // Not a literal IP and not an online player, so resolve an offline player's username to their IP.
            // The rank test below, on the stored group of a target not online here: a deliberate deviation (design §2, U165).
            if staff_rank::protects(cx, player, Some(&nn(&args.get(0)?)?.replace('.', (' ').encode_utf8(&mut [0; 4]))))?
            {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You can not mute a staff member of equal or greater rank.",
                        jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let caught10: Result<()> = (|| -> Result<()> {
                ip_to_mute = self.resolve_ip_from_username(
                    cx,
                    player,
                    nn(&args.get(0)?)?.replace('.', (' ').encode_utf8(&mut [0; 4])),
                )?;
                Ok(())
            })();
            if let Err(ex) = caught10 {
                if ex.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}A database error occurred while looking up that player's IP.",
                            jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<SuperModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
            if ip_to_mute.is_none() {
                // resolveIpFromUsername already messaged the issuer with the reason.
                return Ok(());
            }
        }
        if nn(&ip_to_mute)? == "" {
            player.message(
                cx,
                Some(&format!(
                    "{}You must enter an IP address or username to mute.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if args.len() >= 2 {
            let caught11: Result<()> = (|| -> Result<()> {
                time = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught11 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [ip or username] (time in minutes, -1 for permanent, 0 to unmute)",
                            jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            time = if player.is_admin(cx)? { -1 } else { 60 };
        }
        if (time == 0) && (!player.is_admin(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to unmute users.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (time == (-1)) && (!player.is_admin(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to permanently mute users.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (time > 1440) && (!player.is_admin(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to mute for more than a day.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        // The website's rank test of a sanction's target, shared (SanctionReach.protects).
        if (target_player.is_some() && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && sanction_reach::protects(cx, player.get_group_id(cx)?, nn(&target_player)?.get_group_id(cx)?)?
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not mute a staff member of equal or greater rank.",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        // A host's mute the staff member could not give is not shortened by them, read off the game thread and the mute made
        // once it is read: a deliberate deviation (design §2, D-sanction-reach).
        let host: Option<String> = ip_to_mute.clone();
        let minutes: i32 = time;
        staff_rank::ip_out_of_reach(
            cx,
            player,
            SanctionReachKind::IP_MUTE,
            host.as_deref(),
            if ((time == (-1)) || (time == 0)) {
                time as i64
            } else {
                (player.get_world(cx)?.wall_time(cx)? + (((time * 60) * 1000) as i64))
            },
            {
                let player = player;
                let this = self.rc();
                move |cx: &Cx, line: String| -> Result<_> {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{}",
                            jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                            line
                        )),
                    )?;
                    Ok(())
                }
            },
            {
                let player = player;
                let show_mute = show_mute;
                let host = host.clone();
                let user_to_mute = user_to_mute;
                let minutes = minutes;
                let this = self.rc();
                move |cx: &Cx, held: bool| -> Result<_> {
                    if held {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}{}",
                                jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                                sanction_reach::line(
                                    cx,
                                    &(if show_mute { format!("IP {}", jstr(&host)) } else { "IP".to_string() }),
                                    SanctionReachKind::IP_MUTE
                                )?
                            )),
                        )?;
                        return Ok(());
                    }
                    this.mute_player_ip_in_reach(
                        cx,
                        player,
                        show_mute,
                        player.get_world(cx)?.get_player(cx, user_to_mute)?,
                        host.clone(),
                        minutes,
                    )?;
                    Ok(())
                }
            },
        )?;
        Ok(())
    }
    pub fn mute_player_ip_in_reach(
        &self,
        cx: &Cx,
        player: Player,
        show_mute: bool,
        target_player: Option<Player>,
        ip_to_mute: Option<String>,
        time: i32,
    ) -> Result<()> {
        if time == 0 {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new_player_i32_player_str(
                    cx,
                    player,
                    12,
                    target_player,
                    Some(&format!("{} unmuted IP {}", player.get_username(cx)?, jstr(&ip_to_mute))),
                )?
                .into(),
            )?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.ip_mute_host(
                cx,
                ip_to_mute.as_deref(),
                0,
                "by ipmute command",
            )?;
            // The IP's players alone, a deliberate deviation (design §2, U109).
            let unmuted_ip: Option<String> = ip_to_mute.clone();
            stream::for_each(player.get_world(cx)?.get_players(cx)?.to_vec(), |p: Player| -> Result<_> {
                // Every player the mute held, an IPv6 one's /56, a deliberate deviation (design §2, D-ipv6-sanction-prefix).
                if client_addresses::same_hold(cx, unmuted_ip.as_deref(), p.get_current_ip(cx)?.as_deref())? {
                    p.set_mute_expires(cx, 0)?;
                }
                Ok(())
            })?;
            let message: String = player
                .get_world(cx)?
                .get_server(cx)?
                .get_database(cx)?
                .unmute_players_by_login_ip(cx, ip_to_mute.as_deref())?;
            player.message(
                cx,
                Some(&format!(
                    "IP {}has been unmuted: {}",
                    (if show_mute { format!("{} ", jstr(&ip_to_mute)) } else { "".to_string() }),
                    message
                )),
            )?;
        } else {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new_player_i32_player_str(
                    cx,
                    player,
                    12,
                    target_player,
                    Some(&format!(
                        "{} muted IP {} {}",
                        player.get_username(cx)?,
                        jstr(&ip_to_mute),
                        (if time == (-1) { "permanently".to_string() } else { format!(" for {} minutes", time) })
                    )),
                )?
                .into(),
            )?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.ip_mute_host(
                cx,
                ip_to_mute.as_deref(),
                if (time == (-1)) {
                    (-1) as i64
                } else {
                    (player.get_world(cx)?.wall_time(cx)? + (((time * 60) * 1000) as i64))
                },
                "by ipmute command",
            )?;
            player.message(
                cx,
                Some(&format!(
                    "IP {}has been muted {}",
                    (if show_mute { format!("{} ", jstr(&ip_to_mute)) } else { "".to_string() }),
                    (if time == (-1) { "permanently".to_string() } else { format!(" for {} minutes", time) })
                )),
            )?;
        }
        Ok(())
    }
    pub fn query_ip_mutes(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        let muted_ips: Map<String, i64> =
            nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.get_ip_mutes(cx)?;
        // Each IP for the staff rules' IP rank alone, the rest of its line kept, a deliberate deviation (design §2, D-staff-ips).
        let sees_ips: bool = staff_rank::sees_ips(cx, player)?;
        if player.get_client_limitations(cx)?.supports_message_box(cx)? {
            let mutes: StringBuilder = StringBuilder::from(&format!(
                "{} % %",
                text::format("Muted IPs (%d)", &[Arg::Int(muted_ips.size()),])?
            ));
            for entry in muted_ips.entries() {
                mutes
                    .append(&(if sees_ips { format!("IP: {} - ", entry.0.clone()) } else { "".to_string() }))
                    .append("Unmute Date: ")
                    .append(
                        &(if (entry.1.clone() == ((-1) as i64)) {
                            "Never".to_string()
                        } else {
                            date_format::get_instance(cx)?.format(cx, Obj::from(entry.1.clone()))?
                        }),
                    )
                    .append("%");
            }
            action_sender::send_box(cx, Some(player), &jstr(&mutes), true)?;
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&text::format("Muted IPs (%d)", &[Arg::Int(muted_ips.size())])?),
            )?;
            for entry in muted_ips.entries() {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "{}{}",
                        (if sees_ips { format!("IP: {} - ", entry.0.clone()) } else { "".to_string() }),
                        text::format(
                            "Unmute Date: %s",
                            &[Arg::Str(
                                &(if (entry.1.clone() == ((-1) as i64)) {
                                    "Never".to_string()
                                } else {
                                    date_format::get_instance(cx)?.format(cx, Obj::from(entry.1.clone()))?
                                })
                            ),]
                        )?
                    )),
                )?;
            }
        }
        Ok(())
    }
    pub fn sync_ip_mutes(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.reload_ip_mutes(cx)?;
        player.message(cx, Some("IP mutes reloaded!"))?;
        Ok(())
    }
    pub fn count_online_by_ip(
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
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut count: i32 = 0;
        for world_player in player.get_world(cx)?.get_players(cx)?.to_vec() {
            if nn(&target_player)?.get_current_ip(cx)?.as_deref() == Some(&nn(&world_player.get_current_ip(cx)?)?) {
                count += 1;
            }
        }
        // The IP for the staff rules' IP rank alone, a deliberate deviation (design §2, D-staff-ips).
        player.message(
            cx,
            Some(&format!(
                "{}{}{} has {} connections",
                jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                (if staff_rank::sees_ips(cx, player)? {
                    format!(" IP address: {}", jstr(&nn(&target_player)?.get_current_ip(cx)?))
                } else {
                    "".to_string()
                }),
                count
            )),
        )?;
        Ok(())
    }
    pub fn simulate_login_response(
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
                    "{}{} [name] [ip]",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let player_name: Option<String> = args.get(0)?;
        let ip: Option<String> = if (args.len() >= 2)
            && (string_util::is_i_pv4_address(cx, args.get(1)?.as_deref())?
                || string_util::is_i_pv6_address(cx, args.get(1)?.as_deref())?)
        {
            args.get(1)?
        } else {
            Some("1.1.1.1".to_string())
        };
        let request: LoginRequest = LoginRequest::new_with(
            cx,
            player.get_world(cx)?.get_server(cx)?,
            player_name.as_deref(),
            ip.as_deref(),
            235,
            Rc::new(SuperModeratorAnon5 { outer: self.rc() }),
        )?;
        let vl: ValidatedLogin = request.validate_login(cx)?;
        let code: i32 = vl.response_code(cx)?;
        player.message(
            cx,
            Some(&format!(
                "Simulated login for {} ({}) returned response code: {}",
                jstr(&player_name),
                jstr(&ip),
                code
            )),
        )?;
        Ok(())
    }
    pub fn simulate_register_response(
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
                    "{}{} [name] [ip]",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let player_name: Option<String> = args.get(0)?;
        let ip: Option<String> = if (args.len() >= 2)
            && (string_util::is_i_pv4_address(cx, args.get(1)?.as_deref())?
                || string_util::is_i_pv6_address(cx, args.get(1)?.as_deref())?)
        {
            args.get(1)?
        } else {
            Some("1.1.1.1".to_string())
        };
        let request: CharacterCreateRequest = CharacterCreateRequest::new(
            cx,
            player.get_world(cx)?.get_server(cx)?,
            player_name.as_deref(),
            ip.as_deref(),
            235,
        )?;
        let code: i32 = request.validate_register(cx)? as i32;
        player.message(
            cx,
            Some(&format!(
                "Simulated register for {} ({}) returned response code: {}",
                jstr(&player_name),
                jstr(&ip),
                code
            )),
        )?;
        Ok(())
    }
    pub fn clean_idle_connections(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        //This command causes networking issues like appearance issues after logging in, let's turn this command off for now as of Feb 2024.
        if true {
            player.message(cx, Some("This command has been temporarily disabled."))?;
            return Ok(());
        }
        if (args.len() < 1)
            || (!(string_util::is_i_pv4_address(cx, args.get(0)?.as_deref())?
                || string_util::is_i_pv6_address(cx, args.get(0)?.as_deref())?))
        {
            let num_cleared: i32 =
                nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?.clean_idle_connections(cx)?;
            player.message(
                cx,
                Some(&format!(
                    "{}Cleaned {} connections not associated to players online",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    num_cleared
                )),
            )?;
        } else {
            let ip: Option<String> = args.get(0)?;
            let num_cleared: i32 = nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?
                .clean_idle_connections_str(cx, ip.as_deref())?;
            player.message(
                cx,
                Some(&format!(
                    "{}Cleaned {} connections for {} not associated to players online",
                    jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                    num_cleared,
                    jstr(&ip)
                )),
            )?;
        }
        Ok(())
    }
}
impl CommandTrigger for SuperModerator {
    fn block_command(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<bool> {
        // A sanction or IP command asks the staff rules' capability, the website's, in place of the plugin's test: a deliberate deviation (design §2, D-staff-rules-in-game).
        return Ok(staff_rank::reaches(
            cx,
            player,
            "SuperModerator",
            &command,
            args.clone(),
            player.is_super_mod(cx)?,
        )?);
    }
    fn on_command<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if cx.statics::<SuperModeratorStatics>()?.message_prefix.get().is_none() {
                cx.statics::<SuperModeratorStatics>()?.message_prefix.set(nn(&config(cx)?)?.message_prefix(cx)?);
            }
            if cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.get().is_none() {
                cx.statics::<SuperModeratorStatics>()?.bad_syntax_prefix.set(nn(&config(cx)?)?.bad_syntax_prefix(cx)?);
            }
            if (fastrsc_java::string::equals_ignore_case(&command, "setcache")
                || fastrsc_java::string::equals_ignore_case(&command, "scache"))
                || fastrsc_java::string::equals_ignore_case(&command, "storecache")
            {
                self.set_cache(cx, player, command.clone(), args.clone())?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "deletecache")
                || fastrsc_java::string::equals_ignore_case(&command, "dcache"))
                || fastrsc_java::string::equals_ignore_case(&command, "removecache"))
                || fastrsc_java::string::equals_ignore_case(&command, "rcache")
            {
                self.remove_cache(cx, player, command.clone(), args.clone())?;
            } else if (((fastrsc_java::string::equals_ignore_case(&command, "setquest")
                || fastrsc_java::string::equals_ignore_case(&command, "queststage"))
                || fastrsc_java::string::equals_ignore_case(&command, "setqueststage"))
                || fastrsc_java::string::equals_ignore_case(&command, "resetquest"))
                || fastrsc_java::string::equals_ignore_case(&command, "resetq")
            {
                self.set_quest(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "questcomplete")
                || fastrsc_java::string::equals_ignore_case(&command, "questcom")
            {
                self.set_quest_complete(cx, player, command.clone(), args.clone()).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "completeallquests") {
                self.complete_all_quests(cx, player).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "viewipbans") {
                self.query_ip_bans(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "unbanall") {
                // This and ::banall in their turns in the world's sanction queue, as every sanction command: a deliberate deviation (design §2, D-sanction-reach).
                staff_rank::in_queue(cx, player, {
                    let player = player;
                    let command = command.clone();
                    let args = args.clone();
                    let this = self.rc();
                    move |cx: &Cx| -> Result<_> {
                        this.unban_players_by_related_ips(cx, player, command.clone(), args.clone())?;
                        Ok(())
                    }
                })?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "banall") {
                staff_rank::in_queue(cx, player, {
                    let player = player;
                    let command = command.clone();
                    let args = args.clone();
                    let this = self.rc();
                    move |cx: &Cx| -> Result<_> {
                        this.ban_players_by_related_ips(cx, player, command.clone(), args.clone())?;
                        Ok(())
                    }
                })?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "ipban")
                || fastrsc_java::string::equals_ignore_case(&command, "banip")
            {
                self.ban_player_ip(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "syncipbans")
                || fastrsc_java::string::equals_ignore_case(&command, "sip")
            {
                self.sync_ip_bans(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "viewipmutes") {
                self.query_ip_mutes(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "ipmute")
                || fastrsc_java::string::equals_ignore_case(&command, "muteip")
            {
                self.mute_player_ip(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "syncipmutes")
                || fastrsc_java::string::equals_ignore_case(&command, "sipm")
            {
                self.sync_ip_mutes(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "ipcount") {
                self.count_online_by_ip(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "simlogin") {
                self.simulate_login_response(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "simregister") {
                self.simulate_register_response(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "cleanidle")
                || fastrsc_java::string::equals_ignore_case(&command, "cleanidleconns"))
                || fastrsc_java::string::equals_ignore_case(&command, "cleanidleconnections")
            {
                self.clean_idle_connections(cx, player, command.clone(), args.clone())?;
            }
            Ok(())
        })
    }
}
pub struct SuperModeratorAnon1 {
    outer: Rc<SuperModerator>,
    target_player_username_lambda: String,
    player: Player,
}
impl ImmediateEventHooks for SuperModeratorAnon1 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.message(
            cx,
            Some(&format!(
                "{}{} was a webclient-only player.",
                jstr(&cx.statics::<SuperModeratorStatics>()?.message_prefix.get()),
                self.target_player_username_lambda
            )),
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.SuperModerator$1"
    }
}
pub struct SuperModeratorAnon2 {
    outer: Rc<SuperModerator>,
    msg: String,
    player: Player,
}
impl ImmediateEventHooks for SuperModeratorAnon2 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.player_server_message(cx, MessageType::QUEST, Some(&self.msg))?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.SuperModerator$2"
    }
}
pub struct SuperModeratorAnon3 {
    outer: Rc<SuperModerator>,
    player: Player,
    builder: StringBuilder,
    usernames_to_ban: List<String>,
}
impl ImmediateEventHooks for SuperModeratorAnon3 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        action_sender::send_box(cx, Some(self.player), &jstr(&self.builder), self.usernames_to_ban.size() >= 8)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.SuperModerator$3"
    }
}
pub struct SuperModeratorAnon4 {
    outer: Rc<SuperModerator>,
    user_hash: Option<String>,
}
impl DelayedEventHooks for SuperModeratorAnon4 {
    fn run(&self, cx: &Cx, this: DelayedEvent) -> Result<()> {
        let forced_player: Option<Player> =
            this.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, self.user_hash.as_deref())?)?;
        if forced_player.is_some() {
            this.get_world(cx)?.unregister_player(cx, forced_player)?;
        }
        this.set_running(cx, false)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.SuperModerator$4"
    }
}
pub struct SuperModeratorAnon5 {
    outer: Rc<SuperModerator>,
}
impl LoginRequestHooks for SuperModeratorAnon5 {
    fn login_validated(&self, cx: &Cx, this: LoginRequest, response: i32) -> Result<()> {
        Ok(())
    }
    fn loading_complete(&self, cx: &Cx, this: LoginRequest, loaded_player: Player) -> Result<()> {
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.SuperModerator$5"
    }
}
// Decides whether a ban/mute is redundant for a player who already has one. The stored value is 0 (none),
// -1 (permanent), or an epoch-millis expiry for a temp restriction. When lifting (unban/unmute) we only act
// on players who have something stored. When applying, we skip players already covered by an equal-or-longer
// Resolves an offline (or online) player's username to the single IP address we should ipban/ipmute.
// Returns null and messages the issuer with the reason if the username does not exist or only ever
