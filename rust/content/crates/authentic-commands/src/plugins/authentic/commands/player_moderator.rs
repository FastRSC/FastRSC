// Translated from fastrsc/content/plugins/authentic/commands/PlayerModerator.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::appearance_id::AppearanceId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::staff_log;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::staff_log::StaffLog;
use fastrsc_content_api::api::database::struct_::linked_player::LinkedPlayer;
use fastrsc_content_api::api::database::struct_::player_ips::PlayerIps;
use fastrsc_content_api::api::event::rsc::immediate_event::ImmediateEvent;
use fastrsc_content_api::api::event::rsc::immediate_event::ImmediateEventHooks;
use fastrsc_content_api::api::external::npc_def::NPCDef;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::random;
use fastrsc_content_api::api::plugins::triggers::command_trigger::CommandTrigger;
use fastrsc_content_api::api::server::Server;
use fastrsc_content_api::api::util::elsewhere;
use fastrsc_content_api::api::util::rng::rng;
use fastrsc_content_api::api::util::rng::scope::Scope;
use fastrsc_content_api::api::util::rng::streams;
use fastrsc_content_api::api::util::rsc::appearance_retro_converter;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::rsc::string_util;
use fastrsc_content_api::api::util::staff_rank;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreChangeOutcome;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreChanged;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreFlag;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreFlagChange;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreFlagMode;
use fastrsc_content_api::ext::fastrsc::server::staff::sanction_reach;
use fastrsc_content_api::ext::fastrsc::server::staff::sanction_reach::SanctionReachKind;
use fastrsc_content_api::ext::java::lang::integer;
use fastrsc_content_api::ext::java::lang::system;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `PlayerModerator` that are no constants, one set per world.
pub struct PlayerModeratorStatics {
    pub logger: Field<Logger>,
    pub message_prefix: Field<Option<String>>,
    pub bad_syntax_prefix: Field<Option<String>>,
}
impl Statics for PlayerModeratorStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"PlayerModerator".to_string())?;
        #[allow(unused_mut)]
        let mut st_message_prefix: Option<String> = None;
        #[allow(unused_mut)]
        let mut st_bad_syntax_prefix: Option<String> = None;
        Ok(PlayerModeratorStatics {
            logger: Field::new(st_logger),
            message_prefix: Field::new(st_message_prefix),
            bad_syntax_prefix: Field::new(st_bad_syntax_prefix),
        })
    }
}
pub struct PlayerModerator {
    me: Weak<PlayerModerator>,
}
impl PlayerModerator {
    pub const REGULAR_MUTE: i32 = 0;
    pub const GLOBAL_MUTE: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<PlayerModerator>> {
        Ok(Rc::new_cyclic(|me| PlayerModerator { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PlayerModerator> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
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
    pub fn query_player_alternate_characters(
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
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_username: String = nn(&args.get(0)?)?.replace('.', (' ').encode_utf8(&mut [0; 4]));
        let target: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, Some(&target_username))?)?;
        player.get_world(cx)?.get_server(cx)?.submit_sql(cx, {
let player = player;
let target_username = target_username.clone();
let target = target;
let this = self.rc();
move |cx: &Cx| -> Result<_> {
let caught1: Result<()> = 'try1: {
let player_ips: Option<PlayerIps> = tri!('try1, tri!('try1, tri!('try1, tri!('try1, player.get_world(cx)).get_server(cx)).get_database(cx)).player_ips(cx, &target_username));
if player_ips.is_none() {
tri!('try1, tri!('try1, tri!('try1, tri!('try1, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try1, ImmediateEvent::new_with(cx, tri!('try1, player.get_world(cx)), "queryPlayerAlternateCharacters Player Message 1", Rc::new(PlayerModeratorAnon1 {
target_username: target_username.clone(),
player: player.clone(),
}))).into())));
return Ok(());
}
// Here we are going to get rid of localhost IP (127.0.0.1) because historically all webclient player shared that IP.
// We also want to get rid of 0.0.0.0 from the login IP, since that just means that the player has never logged in.
// First we need to get rid of the ports though
tri!('try1, tri!('try1, nn(&player_ips)).set_creation_ip(cx, tri!('try1, this.strip_port(cx, tri!('try1, tri!('try1, nn(&player_ips)).creation_ip(cx))))));
tri!('try1, tri!('try1, nn(&player_ips)).set_login_ip(cx, tri!('try1, this.strip_port(cx, tri!('try1, tri!('try1, nn(&player_ips)).login_ip(cx))))));
let local_creation_ip: bool = tri!('try1, nn(&tri!('try1, tri!('try1, nn(&player_ips)).creation_ip(cx)))) == "127.0.0.1";
let local_login_ip: bool = tri!('try1, nn(&tri!('try1, tri!('try1, nn(&player_ips)).login_ip(cx)))) == "127.0.0.1";
let never_logged_in: bool = tri!('try1, nn(&tri!('try1, tri!('try1, nn(&player_ips)).login_ip(cx)))) == "0.0.0.0";
if (local_creation_ip && local_login_ip) || (local_creation_ip && never_logged_in) {
tri!('try1, tri!('try1, tri!('try1, tri!('try1, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try1, ImmediateEvent::new_with(cx, tri!('try1, player.get_world(cx)), "queryPlayerAlternateCharacters Player Message 2", Rc::new(PlayerModeratorAnon2 {
target_username: target_username.clone(),
player: player.clone(),
}))).into())));
return Ok(());
} else if local_creation_ip {
tri!('try1, tri!('try1, nn(&player_ips)).set_creation_ip(cx, tri!('try1, tri!('try1, nn(&player_ips)).login_ip(cx))));
} else if local_login_ip || never_logged_in {
tri!('try1, tri!('try1, nn(&player_ips)).set_login_ip(cx, tri!('try1, tri!('try1, nn(&player_ips)).creation_ip(cx))));
}
let mut linked_players: List<LinkedPlayer> = unset();
let caught2: Result<()> = (|| -> Result<()> {
linked_players = List::from_vec(present(player.get_world(cx)?.get_server(cx)?.get_database(cx)?.linked_players(cx, nn(&player_ips)?.login_ip(cx)?.as_deref(), nn(&player_ips)?.creation_ip(cx)?.as_deref())?.to_vec())?);
Ok(())
})();
if let Err(ex) = caught2 {
if ex.is(Throwable::GameDatabaseException) {
tri!('try1, tri!('try1, tri!('try1, tri!('try1, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try1, ImmediateEvent::new_with(cx, tri!('try1, player.get_world(cx)), "queryPlayerAlternateCharacters Player Message 3", Rc::new(PlayerModeratorAnon3 {
ex: ex.clone(),
player: player.clone(),
}))).into())));
tri!('try1, tri!('try1, cx.statics::<PlayerModeratorStatics>()).logger.get().catching(cx, ex.clone()));
return Ok(());
} else {
break 'try1 Err(ex);
}
}
let no_box: bool = !tri!('try1, tri!('try1, player.get_client_limitations(cx)).supports_message_box(cx));
let builder: StringBuilder = StringBuilder::from(&(if target.is_none() { "@red@".to_string() } else { "@gre@".to_string() })).append(&fastrsc_java::string::to_upper_case(&target_username));
if target.is_some() {
builder.append(&format!(" ({},{})", tri!('try1, tri!('try1, nn(&target)).get_x(cx)), tri!('try1, tri!('try1, nn(&target)).get_y(cx))));
}
builder.append(" @whi@currently has ").append(&(if linked_players.size() > 0 { "@gre@".to_string() } else { "@red@".to_string() })).append(linked_players.size()).append(" @whi@registered characters.");
let characters: String = jstr(&builder);
if no_box {
tri!('try1, tri!('try1, tri!('try1, tri!('try1, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try1, ImmediateEvent::new_with(cx, tri!('try1, player.get_world(cx)), "queryPlayerAlternateCharacters Player Message 4", Rc::new(PlayerModeratorAnon4 {
characters: characters.clone(),
player: player.clone(),
}))).into())));
tri!('try1, builder.set_length(0));
}
// The staff rules' IP rank, a deliberate deviation (design §2, D-staff-ips): upstream's is the administrator.
if tri!('try1, staff_rank::sees_ips(cx, player)) {
if no_box {
tri!('try1, tri!('try1, tri!('try1, tri!('try1, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try1, ImmediateEvent::new_with(cx, tri!('try1, player.get_world(cx)), "queryPlayerAlternateCharacters Player Message 5", Rc::new(PlayerModeratorAnon5 {
player_ips: player_ips.clone(),
player: player.clone(),
}))).into())));
} else {
builder.append(" %Last Login IP Address: ").append(&tri!('try1, tri!('try1, nn(&player_ips)).login_ip(cx)));
}
}
if linked_players.size() > 0 {
if !no_box {
builder.append(" % % They are: ");
}
}
{
let mut i: i32 = 0;
while i < linked_players.size() {
builder.append("@yel@").append(&(if tri!('try1, tri!('try1, player.get_world(cx)).get_player(cx, tri!('try1, data_conversions::username_to_hash(cx, tri!('try1, tri!('try1, linked_players.get(i)).username(cx)).as_deref())))).is_some() { "@gre@".to_string() } else { "@red@".to_string() })).append(&tri!('try1, tri!('try1, linked_players.get(i)).username(cx)));
// Determine if the player is banned
let banned: i64 = tri!('try1, tri!('try1, linked_players.get(i)).banned(cx));
if banned == ((-1) as i64) {
builder.append(" (B -1)");
} else if banned > 0 {
let banned_for: i64 = banned - tri!('try1, tri!('try1, player.get_world(cx)).wall_time(cx));
if banned_for > 0 {
builder.append(" (B ").append(banned_for / 60000).append(")");
}
} else {
// Determine if the player is muted, but we don't care if they're already banned
let regular_muted: i64 = tri!('try1, tri!('try1, linked_players.get(i)).mute_expires(cx));
if regular_muted == ((-1) as i64) {
builder.append(" (M -1)");
} else if regular_muted > 0 {
let muted_for: i64 = regular_muted - tri!('try1, tri!('try1, player.get_world(cx)).wall_time(cx));
if muted_for > 0 {
builder.append(" (M ").append(muted_for / 60000).append(")");
}
} else {
// Check for a global mute. Again, we don't care about this if they're already banned or muted
let global_muted: i64 = tri!('try1, tri!('try1, linked_players.get(i)).global_mute(cx));
if global_muted == ((-1) as i64) {
builder.append(" (GM -1)");
} else if global_muted > 0 {
let muted_for: i64 = global_muted - tri!('try1, tri!('try1, player.get_world(cx)).wall_time(cx));
if muted_for > 0 {
builder.append(" (GM ").append(muted_for / 60000).append(")");
}
}
}
}
if i != (linked_players.size() - 1) {
builder.append("@whi@, ");
}
let character: String = jstr(&builder);
if no_box {
tri!('try1, tri!('try1, tri!('try1, tri!('try1, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try1, ImmediateEvent::new_with(cx, tri!('try1, player.get_world(cx)), "queryPlayerAlternateCharacters Player Message 6", Rc::new(PlayerModeratorAnon6 {
character: character.clone(),
player: player.clone(),
}))).into())));
tri!('try1, builder.set_length(0));
}
i += 1;
}
}
tri!('try1, tri!('try1, tri!('try1, tri!('try1, player.get_world(cx)).get_server(cx)).get_game_logger(cx)).add_query(cx, tri!('try1, StaffLog::new_player_i32_player(cx, player, 18, target)).into()));
if !no_box {
tri!('try1, tri!('try1, tri!('try1, tri!('try1, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try1, ImmediateEvent::new_with(cx, tri!('try1, player.get_world(cx)), "queryPlayerAlternateCharacters Player Message 7", Rc::new(PlayerModeratorAnon7 {
player: player.clone(),
builder: builder.clone(),
linked_players: linked_players.clone(),
}))).into())));
}
Ok(())
};
if let Err(ex) = caught1 {
if ex.is(Throwable::GameDatabaseException) {
cx.statics::<PlayerModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
} else {
return Err(ex);
}
}
Ok(())
}
})?;
        Ok(())
    }
    pub fn mute(
        &self,
        cx: &Cx,
        player: Player,
        target_player: Option<Player>,
        target_player_id: i32,
        target_player_username: String,
        duration: i32,
        shadow_mute: bool,
        reason: Option<String>,
        mute_type: i32,
    ) -> Result<()> {
        let mute_text: String =
            if mute_type == PlayerModerator::REGULAR_MUTE { " ".to_string() } else { " global chat ".to_string() };
        let minute_text: String =
            if duration == (-1) { "permanent".to_string() } else { format!("{} minute", duration) };
        // A player online on another world takes the online path, the lines once the mute is made: a deliberate deviation (design §2, D-account-target-elsewhere).
        if target_player.is_none() && elsewhere::online(cx, player, Some(&target_player_username))? {
            self.mute_elsewhere(
                cx,
                player,
                target_player_username.clone(),
                duration,
                shadow_mute,
                reason.clone(),
                mute_type,
                Some(player.get_group_id(cx)?),
            )?;
            return Ok(());
        }
        // Player offline mute
        if target_player.is_none() {
            let caught3: Result<()> = (|| -> Result<()> {
                self.persist_offline_mute(cx, player, target_player_id, duration, mute_type)?;
                // A regular mute also covers global chat (mirrors Player.setMuteExpires, which writes both keys),
                // so keep the global mute value in sync for offline regular mutes and unmutes too. Without this an
                // offline regular unmute would leave a stale global_mute behind, and the force-check below (which
                // reads global_mute) would then wrongly report the player as still muted.
                if mute_type == PlayerModerator::REGULAR_MUTE {
                    self.persist_offline_mute(cx, player, target_player_id, duration, PlayerModerator::GLOBAL_MUTE)?;
                }
                Ok(())
            })();
            if let Err(ex) = caught3 {
                if ex.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}A database error has occurred while muting the player.",
                            jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                        )),
                    )?;
                    player.message(cx, Some("You will likely need to try again."))?;
                    cx.statics::<PlayerModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            // The player is online
            if duration == 0 {
                // Handle unmute
                if !shadow_mute {
                    nn(&target_player)?.message(
                        cx,
                        Some(&format!("Your {}mute has been lifted. Happy Classic Scaping!", mute_text)),
                    )?;
                }
                if mute_type == PlayerModerator::REGULAR_MUTE {
                    nn(&target_player)?.set_mute_expires(cx, player.get_world(cx)?.wall_time(cx)?)?;
                } else {
                    nn(&target_player)?.set_global_mute_expires(cx, player.get_world(cx)?.wall_time(cx)?)?;
                }
            } else {
                // Handle muting
                if !shadow_mute {
                    nn(&target_player)?.message(
                        cx,
                        Some(&format!(
                            "{}You have received a {}{}mute.",
                            jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                            minute_text,
                            mute_text
                        )),
                    )?;
                }
                let end_time: i64 = if duration == (-1) {
                    (-1) as i64
                } else {
                    player.get_world(cx)?.wall_time(cx)? + ((duration as i64) * 60000_i64)
                };
                if mute_type == PlayerModerator::REGULAR_MUTE {
                    nn(&target_player)?.set_mute_expires(cx, end_time)?;
                } else {
                    nn(&target_player)?.set_global_mute_expires(cx, end_time)?;
                }
                nn(&target_player)?.set_shadow_mute(cx, shadow_mute)?;
            }
        }
        // The mute is the user's, so the user's other characters online are told the online path's line too, the target's
        // offline or not: a deliberate deviation (design §2, D-user-state).
        if !shadow_mute {
            elsewhere::tell_other_characters(
                cx,
                player,
                &target_player_username,
                list![if duration == 0 {
                    format!("Your {}mute has been lifted. Happy Classic Scaping!", mute_text)
                } else {
                    format!(
                        "{}You have received a {}{}mute.",
                        jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                        minute_text,
                        mute_text
                    )
                },],
            )?;
        }
        // Message the muter and log
        if duration == 0 {
            // Unmute
            player.message(
                cx,
                Some(&format!(
                    "{}You have lifted the{}mute of {}.",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                    mute_text,
                    target_player_username
                )),
            )?;
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new_player_i32_player_str(
                    cx,
                    player,
                    0,
                    target_player,
                    Some(&format!("{} had their {}mute lifted.", target_player_username, mute_text)),
                )?
                .into(),
            )?;
        } else {
            // Mute
            player.message(
                cx,
                Some(&format!(
                    "{}You have given {} a {}{}mute.",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                    target_player_username,
                    minute_text,
                    mute_text
                )),
            )?;
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new_player_i32_player_str(
                    cx,
                    player,
                    0,
                    target_player,
                    Some(&format!(
                        "{} was given a {}{}mute.{}",
                        target_player_username,
                        minute_text,
                        mute_text,
                        (if !(nn(&reason)? == "") { format!("Reason: {}", jstr(&reason)) } else { "".to_string() })
                    )),
                )?
                .into(),
            )?;
        }
        Ok(())
    }
    /// {@link #mute} for a player online on another world (PlayerModerator.java:293-371): the mutes its online path sets
    /// (Player.java:1358-1369) made the user's in the store, which tests the target's rank on its stored group against
    /// {@code issuerGroup} (null for none, as for {@code ::muteall}'s linked accounts), and the target told on its own world; the staff member's lines and the staff row once the mute is made. A deliberate deviation (design §2, D-account-target-elsewhere).
    pub fn mute_elsewhere(
        &self,
        cx: &Cx,
        player: Player,
        target_player_username: String,
        duration: i32,
        shadow_mute: bool,
        reason: Option<String>,
        mute_type: i32,
        issuer_group: Option<i32>,
    ) -> Result<()> {
        let mute_text: String =
            if mute_type == PlayerModerator::REGULAR_MUTE { " ".to_string() } else { " global chat ".to_string() };
        let minute_text: String =
            if duration == (-1) { "permanent".to_string() } else { format!("{} minute", duration) };
        let now: i64 = player.get_world(cx)?.wall_time(cx)?;
        let end: i64 = if duration == 0 {
            now
        } else {
            if duration == (-1) { (-1) as i64 } else { now + ((duration as i64) * 60000_i64) }
        };
        let keys: List<CharacterStoreFlagChange> = List::new();
        if mute_type == PlayerModerator::REGULAR_MUTE {
            keys.add(CharacterStoreFlagChange::new(
                cx,
                CharacterStoreFlag::MUTE_EXPIRES,
                Obj::from(end),
                CharacterStoreFlagMode::SET,
            )?);
        }
        keys.add(CharacterStoreFlagChange::new(
            cx,
            CharacterStoreFlag::GLOBAL_MUTE,
            Obj::from(end),
            CharacterStoreFlagMode::SET,
        )?);
        let lines: List<String> = List::new();
        if duration == 0 {
            if !shadow_mute {
                lines.add(format!("Your {}mute has been lifted. Happy Classic Scaping!", mute_text));
            }
        } else {
            if !shadow_mute {
                lines.add(format!(
                    "{}You have received a {}{}mute.",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                    minute_text,
                    mute_text
                ));
            }
            keys.add(CharacterStoreFlagChange::new(
                cx,
                CharacterStoreFlag::SHADOW_MUTE,
                Obj::from(shadow_mute),
                CharacterStoreFlagMode::SET,
            )?);
        }
        elsewhere::change(
            cx,
            player,
            elsewhere::command(
                cx,
                player,
                Some(&target_player_username),
                None,
                None,
                keys.clone(),
                false,
                "mute",
                issuer_group,
                false,
                lines.clone(),
            )?,
            {
                let player = player;
                let target_player_username = target_player_username.clone();
                let lines = lines.clone();
                let duration = duration;
                let mute_text = mute_text.clone();
                let minute_text = minute_text.clone();
                let reason = reason.clone();
                let this = self.rc();
                move |cx: &Cx, o: CharacterStoreChangeOutcome| -> Result<_> {
                    if o.changed(cx)? == CharacterStoreChanged::REFUSED {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}You can not mute a staff member of equal or greater rank.",
                                jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                            )),
                        )?;
                        return Ok(());
                    }
                    // The user's other characters online told the target's lines: a deliberate deviation (design §2, D-user-state).
                    elsewhere::tell_other_characters(cx, player, &target_player_username, lines.clone())?;
                    if duration == 0 {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}You have lifted the{}mute of {}.",
                                jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                                mute_text,
                                target_player_username
                            )),
                        )?;
                        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                            cx,
                            staff_log::elsewhere(
                                cx,
                                player,
                                0,
                                o,
                                Some(&format!("{} had their {}mute lifted.", target_player_username, mute_text)),
                            )?
                            .into(),
                        )?;
                    } else {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}You have given {} a {}{}mute.",
                                jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                                target_player_username,
                                minute_text,
                                mute_text
                            )),
                        )?;
                        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                            cx,
                            staff_log::elsewhere(
                                cx,
                                player,
                                0,
                                o,
                                Some(&format!(
                                    "{} was given a {}{}mute.{}",
                                    target_player_username,
                                    minute_text,
                                    mute_text,
                                    (if !(nn(&reason)? == "") {
                                        format!("Reason: {}", jstr(&reason))
                                    } else {
                                        "".to_string()
                                    })
                                )),
                            )?
                            .into(),
                        )?;
                    }
                    Ok(())
                }
            },
        )?;
        Ok(())
    }
    // Persists a single offline mute value, inserting the cache row if it does not yet exist or updating it otherwise.
    pub fn persist_offline_mute(
        &self,
        cx: &Cx,
        player: Player,
        target_player_id: i32,
        duration: i32,
        mute_type: i32,
    ) -> Result<()> {
        if player.get_world(cx)?.get_server(cx)?.get_database(cx)?.check_player_mute(cx, target_player_id, mute_type)?
            == (integer::min_value(cx)? as i64)
        {
            player.get_world(cx)?.get_server(cx)?.get_database(cx)?.insert_player_mute(
                cx,
                target_player_id,
                duration as i64,
                mute_type,
            )?;
        } else {
            player.get_world(cx)?.get_server(cx)?.get_database(cx)?.update_player_mute(
                cx,
                target_player_id,
                duration as i64,
                mute_type,
            )?;
        }
        Ok(())
    }
    // the player has never been muted of that type.
    pub fn current_mute_expiry(&self, cx: &Cx, pl: Option<Player>, mute_type: i32) -> Result<i64> {
        return Ok(if mute_type == PlayerModerator::GLOBAL_MUTE {
            nn(&pl)?.get_global_mute_expires(cx)?
        } else {
            nn(&pl)?.get_mute_expires(cx)?
        });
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
    pub fn setup_mute(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
        mute_type: i32,
        mute_all: bool,
    ) -> Result<()> {
        let target_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        let mut target_player_id: i32 = -1;
        let mut target_player_username: String = "".to_string();
        if target_player.is_some() {
            target_player_id = nn(&target_player)?.get_id(cx)?;
            target_player_username = nn(&target_player)?.get_username(cx)?;
            if target_player == Some(player) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You can't mute or unmute yourself",
                        jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            // The website's rank test of a sanction's target, shared (SanctionReach.protects).
            if sanction_reach::protects(cx, player.get_group_id(cx)?, nn(&target_player)?.get_group_id(cx)?)? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You can not mute a staff member of equal or greater rank.",
                        jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
        } else {
            // Get the targetPlayer's player ID since they aren't logged in
            target_player_username = nn(&args.get(0)?)?.replace('.', (' ').encode_utf8(&mut [0; 4]));
            // The rank test above, on the stored group of a target not online here: a deliberate deviation (design §2, U165).
            if staff_rank::protects(cx, player, Some(&target_player_username))? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You can not mute a staff member of equal or greater rank.",
                        jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let caught4: Result<()> = 'try4: {
                target_player_id = tri!('try4, tri!('try4, tri!('try4, tri!('try4, player.get_world(cx)).get_server(cx)).get_database(cx)).player_id_from_username(cx, Some(&target_player_username)));
                if target_player_id == (-1) {
                    tri!('try4, player.message(cx, Some(&format!("{}The player you have specified does not exist", jstr(&tri!('try4, cx.statics::<PlayerModeratorStatics>()).message_prefix.get())))));
                    return Ok(());
                }
                Ok(())
            };
            if let Err(ex) = caught4 {
                if ex.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}A database error has occurred while looking up the player.",
                            jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<PlayerModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        let mut minutes: i32 = -1;
        if args.len() >= 2 {
            let caught5: Result<()> = (|| -> Result<()> {
                minutes = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught5 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [name] [time in minutes, -1 for permanent, 0 to unmute] ...",
                            jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(cx, Some("... (Shadow mute) (Reason)"))?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        } else {
            minutes = if player.is_mod(cx)? { -1 } else { 60 };
        }
        if !player.is_mod(cx)? {
            if minutes == (-1) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You are not allowed to mute indefinitely.",
                        jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
        }
        if (!player.is_mod(cx)?) && (minutes > 10080) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to mute that user for more than a week (10,080 minutes).",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut shadow_mute: bool = false;
        if args.len() >= 3 {
            let caught6: Result<()> = (|| -> Result<()> {
                shadow_mute = data_conversions::parse_boolean(cx, args.get(2)?.as_deref())?;
                Ok(())
            })();
            if let Err(nfe) = caught6 {
                if nfe.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [name] [time in minutes, -1 for permanent, 0 to unmute] ...",
                            jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    player.message(cx, Some("... (Shadow mute) (Reason)"))?;
                    return Ok(());
                } else {
                    return Err(nfe);
                }
            }
        } else {
            shadow_mute = false;
        }
        let mut reason: Option<String> = None;
        if args.len() >= 4 {
            reason = args.get(3)?;
        } else {
            reason = Some("".to_string());
        }
        let mut force: bool = false;
        if (args.len() >= 5) && fastrsc_java::string::equals_ignore_case(&nn(&args.get(4)?)?, "f") {
            force = true;
        }
        // Check if the player is muted for longer
        if (!force) && ((minutes != (-1)) && (minutes != 0)) {
            let mut current_mute_expiration: i64 = 0;
            let caught7: Result<()> = (|| -> Result<()> {
                current_mute_expiration = player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_database(cx)?
                    .query_check_player_mute(cx, target_player_id, PlayerModerator::GLOBAL_MUTE)?;
                Ok(())
            })();
            if let Err(ex) = caught7 {
                if ex.is(Throwable::GameDatabaseException) {
                    cx.statics::<PlayerModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
                } else {
                    return Err(ex);
                }
            }
            // Checking if they aren't muted
            if (current_mute_expiration != 0) && (current_mute_expiration != (integer::min_value(cx)? as i64)) {
                let current_mute_duration: i64 =
                    (current_mute_expiration - player.get_world(cx)?.wall_time(cx)?) / 60000_i64;
                if (current_mute_duration > (minutes as i64)) || (current_mute_expiration == ((-1) as i64)) {
                    if current_mute_expiration != ((-1) as i64) {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "{} has already been muted and has {} minutes remaining",
                                target_player_username, current_mute_duration
                            )),
                        )?;
                    } else {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!("{} has already been permanently muted", target_player_username)),
                        )?;
                    }
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("If you would like to overwrite the current mute"),
                    )?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Repeat your previous command with an f at the end like so:"),
                    )?;
                    let mut prev_command: String = format!("::{} ", command);
                    prev_command = format!("{}{} ", prev_command.clone(), target_player_username);
                    prev_command = format!("{}{} ", prev_command.clone(), minutes);
                    prev_command = format!("{}{} ", prev_command.clone(), shadow_mute);
                    prev_command = format!("{}(reason) ", prev_command.clone());
                    prev_command = format!("{}f", prev_command.clone());
                    player.player_server_message(cx, MessageType::QUEST, Some(&prev_command))?;
                    return Ok(());
                }
            }
        }
        // A mute the staff member could not give is neither lifted nor shortened by them, forced or not, the named target's
        // on every path, ::muteall's too, read off the game thread and the mute made once it is read: a deliberate deviation (design §2, D-sanction-reach).
        let asked_end: i64 = if (minutes == (-1)) || (minutes == 0) {
            minutes as i64
        } else {
            player.get_world(cx)?.wall_time(cx)? + ((minutes as i64) * 60000_i64)
        };
        let target_id: i32 = target_player_id;
        let target_name: String = target_player_username.clone();
        let asked: i32 = minutes;
        staff_rank::mutes_out_of_reach(
            cx,
            player,
            list![target_name.clone(),],
            asked_end,
            {
                let player = player;
                let this = self.rc();
                move |cx: &Cx, line: String| -> Result<_> {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{}",
                            jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                            line
                        )),
                    )?;
                    Ok(())
                }
            },
            {
                let player = player;
                let target_name = target_name.clone();
                let target_player = target_player;
                let target_id = target_id;
                let asked = asked;
                let shadow_mute = shadow_mute;
                let reason = reason.clone();
                let mute_type = mute_type;
                let mute_all = mute_all;
                let this = self.rc();
                move |cx: &Cx, held: Set<String>| -> Result<_> {
                    if !held.is_empty() {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}{}",
                                jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                                sanction_reach::line(cx, &target_name, SanctionReachKind::MUTE)?
                            )),
                        )?;
                        return Ok(());
                    }
                    this.setup_mute_in_reach(
                        cx,
                        player,
                        target_player,
                        target_id,
                        target_name.clone(),
                        asked,
                        shadow_mute,
                        reason.clone(),
                        mute_type,
                        mute_all,
                    )?;
                    Ok(())
                }
            },
        )?;
        Ok(())
    }
    pub fn setup_mute_in_reach(
        &self,
        cx: &Cx,
        player: Player,
        issued_target: Option<Player>,
        issued_id: i32,
        target_player_username: String,
        minutes: i32,
        shadow_mute: bool,
        reason: Option<String>,
        mute_type: i32,
        mute_all: bool,
    ) -> Result<()> {
        // The target as the world holds it once the reach is read, online here or not: a deliberate deviation (design §2, D-sanction-reach).
        let target_player: Option<Player> = player
            .get_world(cx)?
            .get_player(cx, data_conversions::username_to_hash(cx, Some(&target_player_username))?)?;
        let mut target_player_id: i32 = 0;
        if target_player.is_some() {
            target_player_id = nn(&target_player)?.get_id(cx)?;
        } else if issued_target.is_none() {
            target_player_id = issued_id;
        } else {
            let caught8: Result<()> = (|| -> Result<()> {
                target_player_id = player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_database(cx)?
                    .player_id_from_username(cx, Some(&target_player_username))?;
                Ok(())
            })();
            if let Err(ex) = caught8 {
                if ex.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}A database error has occurred while looking up the player.",
                            jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<PlayerModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        // For a single mute we action the named target directly. For muteAll the target is processed together
        // with its related accounts below, so it is subject to the same "already covered" skip logic.
        if !mute_all {
            self.mute(
                cx,
                player,
                target_player,
                target_player_id,
                target_player_username.clone(),
                minutes,
                shadow_mute,
                reason.clone(),
                mute_type,
            )?;
        }
        if mute_all {
            let mute_expire_timestamp: i64 = if (minutes == (-1)) {
                (-1) as i64
            } else {
                (player.get_world(cx)?.wall_time(cx)? + ((minutes as i64) * 60000_i64))
            };
            let caught9: Result<()> = 'try9: {
                let player_ips: Option<PlayerIps> = tri!('try9, tri!('try9, tri!('try9, tri!('try9, player.get_world(cx)).get_server(cx)).get_database(cx)).player_ips(cx, &target_player_username));
                // Normalize localhost and fallback IPs
                tri!('try9, tri!('try9, nn(&player_ips)).set_creation_ip(cx, tri!('try9, self.strip_port(cx, tri!('try9, tri!('try9, nn(&player_ips)).creation_ip(cx))))));
                tri!('try9, tri!('try9, nn(&player_ips)).set_login_ip(cx, tri!('try9, self.strip_port(cx, tri!('try9, tri!('try9, nn(&player_ips)).login_ip(cx))))));
                let local_creation_ip: bool =
                    tri!('try9, nn(&tri!('try9, tri!('try9, nn(&player_ips)).creation_ip(cx)))) == "127.0.0.1";
                let local_login_ip: bool =
                    tri!('try9, nn(&tri!('try9, tri!('try9, nn(&player_ips)).login_ip(cx)))) == "127.0.0.1";
                let never_logged_in: bool =
                    tri!('try9, nn(&tri!('try9, tri!('try9, nn(&player_ips)).login_ip(cx)))) == "0.0.0.0";
                let target_player_username_lambda: String = target_player_username.clone();
                if (local_creation_ip && local_login_ip) || (local_creation_ip && never_logged_in) {
                    // No linkable IP, so there are no related accounts to process; action the named target directly.
                    tri!('try9, self.mute(cx, player, target_player, target_player_id, target_player_username.clone(), minutes, shadow_mute, reason.clone(), mute_type));
                    tri!('try9, tri!('try9, tri!('try9, tri!('try9, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try9, ImmediateEvent::new_with(cx, tri!('try9, player.get_world(cx)), "MuteAll Localhost Check", Rc::new(PlayerModeratorAnon8 {
outer: self.rc(),
target_player_username_lambda: target_player_username_lambda.clone(),
player: player.clone(),
}))).into())));
                    return Ok(());
                } else if local_creation_ip {
                    tri!('try9, tri!('try9, nn(&player_ips)).set_creation_ip(cx, tri!('try9, tri!('try9, nn(&player_ips)).login_ip(cx))));
                } else if local_login_ip || never_logged_in {
                    tri!('try9, tri!('try9, nn(&player_ips)).set_login_ip(cx, tri!('try9, tri!('try9, nn(&player_ips)).creation_ip(cx))));
                }
                let linked_players: List<LinkedPlayer> = List::from_vec(
                    tri!('try9, present(tri!('try9, tri!('try9, tri!('try9, tri!('try9, player.get_world(cx)).get_server(cx)).get_database(cx)).linked_players(cx, tri!('try9, tri!('try9, nn(&player_ips)).login_ip(cx)).as_deref(), tri!('try9, tri!('try9, nn(&player_ips)).creation_ip(cx)).as_deref())).to_vec())),
                );
                // linkedPlayers can return the same account more than once (it matches against both the login and
                // creation IP), so de-duplicate by username to avoid processing or listing the same player twice.
                let seen_usernames: Set<String> = Set::hash();
                let unique_usernames: List<String> = List::new();
                let skipped_staff_usernames: List<String> = List::new();
                for lp in linked_players.to_vec() {
                    if !seen_usernames
                        .add(fastrsc_java::string::to_lower_case(&tri!('try9, nn(&tri!('try9, lp.username(cx))))))
                    {
                        continue;
                    }
                    // Never action a staff account of the issuer's rank or above (a lower group_id is a higher rank).
                    // Equal rank is skipped as ::mute refuses it: a deliberate deviation (design §2, D-staff-rank-checks).
                    if tri!('try9, sanction_reach::protects(cx, tri!('try9, player.get_group_id(cx)), tri!('try9, lp.group_id(cx))))
                    {
                        skipped_staff_usernames.add(tri!('try9, nn(&tri!('try9, lp.username(cx)))));
                        continue;
                    }
                    unique_usernames.add(tri!('try9, nn(&tri!('try9, lp.username(cx)))));
                }
                let now: i64 = tri!('try9, tri!('try9, player.get_world(cx)).wall_time(cx));
                let affected_usernames: List<String> = List::new();
                let skipped_usernames: List<String> = List::new();
                // A linked account's mute the staff member could not give is neither lifted nor shortened by them, and is
                // skipped, read off the game thread and the rest made once it is read: a deliberate deviation (design §2, D-sanction-reach).
                tri!('try9, staff_rank::mutes_out_of_reach(cx, player, unique_usernames.clone(), mute_expire_timestamp, {
                let player = player;
                let this = self.rc();
                move |cx: &Cx, line: String| -> Result<_> {
                player.message(cx, Some(&format!("{}{}", jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()), line)))?;
                Ok(())
                }
                }, {
                let unique_usernames = unique_usernames.clone();
                let skipped_usernames = skipped_usernames.clone();
                let player = player;
                let mute_type = mute_type;
                let mute_expire_timestamp = mute_expire_timestamp;
                let now = now;
                let minutes = minutes;
                let shadow_mute = shadow_mute;
                let reason = reason.clone();
                let affected_usernames = affected_usernames.clone();
                let target_player_username = target_player_username.clone();
                let skipped_staff_usernames = skipped_staff_usernames.clone();
                let this = self.rc();
                move |cx: &Cx, out_of_reach: Set<String>| -> Result<_> {
                let caught10: Result<()> = 'try10: {
                tri!('try10, unique_usernames.remove_if(|username: &String| -> Result<_> {
                if out_of_reach.contains(&fastrsc_java::string::to_lower_case(&username)) {
                skipped_usernames.add(username.clone());
                return Ok(true);
                }
                return Ok(false);
                }));
                // Mute/unmute any related accounts that happen to be online, skipping those already covered by an
                // equal-or-stronger mute. Online mutes are applied to the live player; offline ones are batched below.
                let offline_usernames: List<String> = List::new();
                let elsewhere_usernames: List<String> = List::new();
                for username in unique_usernames.to_vec() {
                let pl: Option<Player> = tri!('try10, tri!('try10, player.get_world(cx)).get_player(cx, tri!('try10, data_conversions::username_to_hash(cx, Some(&username)))));
                // A linked account online on another world takes the online path there: a deliberate deviation (design §2, D-account-target-elsewhere).
                if pl.is_none() && tri!('try10, elsewhere::online(cx, player, Some(&username))) {
                elsewhere_usernames.add(username.clone());
                continue;
                }
                if pl.is_none() {
                offline_usernames.add(username.clone());
                continue;
                }
                let existing: i64 = tri!('try10, this.current_mute_expiry(cx, pl, mute_type));
                if tri!('try10, this.is_restriction_redundant(cx, existing, mute_expire_timestamp, now, minutes == 0)) {
                skipped_usernames.add(tri!('try10, tri!('try10, nn(&pl)).get_username(cx)));
                } else {
                tri!('try10, this.mute(cx, player, pl, tri!('try10, tri!('try10, nn(&pl)).get_database_id(cx)), tri!('try10, tri!('try10, nn(&pl)).get_username(cx)), minutes, shadow_mute, reason.clone(), mute_type));
                affected_usernames.add(tri!('try10, tri!('try10, nn(&pl)).get_username(cx)));
                }
                }
                let existing_mutes: Map<String, i64> = tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_database(cx)).query_check_player_mutes_by_usernames(cx, Some(offline_usernames.clone()), mute_type));
                // The linked accounts online on another world, each skipped on its stored mute or muted as one online,
                // its lines once the mute is made: a deliberate deviation (design §2, D-account-target-elsewhere).
                if !elsewhere_usernames.is_empty() {
                let elsewhere_mutes: Map<String, i64> = tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_database(cx)).query_check_player_mutes_by_usernames(cx, Some(elsewhere_usernames.clone()), mute_type));
                for username in elsewhere_usernames.to_vec() {
                let existing: Option<i64> = elsewhere_mutes.get(&fastrsc_java::string::to_lower_case(&username));
                if if minutes == 0 { existing.is_none() } else { existing.is_some() && tri!('try10, this.is_restriction_redundant(cx, tri!('try10, nn(&existing)), mute_expire_timestamp, now, false)) } {
                skipped_usernames.add(username.clone());
                } else {
                // No rank test but the loop's.
                tri!('try10, this.mute_elsewhere(cx, player, username.clone(), minutes, shadow_mute, reason.clone(), mute_type, None));
                affected_usernames.add(username.clone());
                }
                }
                }
                // Split the remaining (offline) accounts into those that need a mute row updated, those that need one
                // inserted, and those we skip because they are already covered by an equal-or-stronger mute.
                let update_usernames: List<String> = List::new();
                let insert_usernames: List<String> = List::new();
                for username in offline_usernames.to_vec() {
                let lower: String = fastrsc_java::string::to_lower_case(&username);
                if minutes == 0 {
                // Unmute: only lift accounts that actually have a mute stored.
                if existing_mutes.contains_key(&lower.clone()) {
                update_usernames.add(lower.clone());
                affected_usernames.add(username.clone());
                } else {
                skipped_usernames.add(username.clone());
                }
                continue;
                }
                if !existing_mutes.contains_key(&lower.clone()) {
                insert_usernames.add(lower.clone());
                affected_usernames.add(username.clone());
                continue;
                }
                if tri!('try10, this.is_restriction_redundant(cx, tri!('try10, nn(&existing_mutes.get(&lower.clone()))), mute_expire_timestamp, now, false)) {
                skipped_usernames.add(username.clone());
                } else {
                update_usernames.add(lower.clone());
                affected_usernames.add(username.clone());
                }
                }
                tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_database(cx)).batch_update_player_mutes(cx, Some(update_usernames.clone()), mute_expire_timestamp, mute_type));
                tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_database(cx)).query_batch_insert_player_mutes(cx, Some(insert_usernames.clone()), mute_expire_timestamp, mute_type));
                // A regular mute also covers global chat (mirrors Player.setMuteExpires, which writes both keys), so
                // keep the global mute value in sync for these offline accounts too. Otherwise an offline regular
                // unmute would leave a stale global_mute behind and the force-check (which reads global_mute) would
                // later report the player as still muted.
                if mute_type == PlayerModerator::REGULAR_MUTE {
                let changed_usernames: List<String> = List::new();
                changed_usernames.add_all(&update_usernames);
                changed_usernames.add_all(&insert_usernames);
                if !changed_usernames.is_empty() {
                let existing_global_mutes: Map<String, i64> = tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_database(cx)).query_check_player_mutes_by_usernames(cx, Some(changed_usernames.clone()), PlayerModerator::GLOBAL_MUTE));
                let global_update_usernames: List<String> = List::new();
                let global_insert_usernames: List<String> = List::new();
                for changed in changed_usernames.to_vec() {
                if existing_global_mutes.contains_key(&fastrsc_java::string::to_lower_case(&changed)) {
                global_update_usernames.add(fastrsc_java::string::to_lower_case(&changed));
                } else {
                global_insert_usernames.add(fastrsc_java::string::to_lower_case(&changed));
                }
                }
                tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_database(cx)).batch_update_player_mutes(cx, Some(global_update_usernames.clone()), mute_expire_timestamp, PlayerModerator::GLOBAL_MUTE));
                tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_database(cx)).query_batch_insert_player_mutes(cx, Some(global_insert_usernames.clone()), mute_expire_timestamp, PlayerModerator::GLOBAL_MUTE));
                }
                }
                tri!('try10, player.message(cx, Some(&format!("{}{} account(s) related to {} have been {}{}{}", jstr(&tri!('try10, cx.statics::<PlayerModeratorStatics>()).message_prefix.get()), affected_usernames.size(), target_player_username, (if minutes == 0 { "unmuted.".to_string() } else { "muted.".to_string() }), (if skipped_usernames.is_empty() { "".to_string() } else { format!(" ({} skipped)", skipped_usernames.size()) }), (if skipped_staff_usernames.is_empty() { "".to_string() } else { format!(" ({} staff skipped)", skipped_staff_usernames.size()) })))));
                let mute_text: String = if mute_type == PlayerModerator::GLOBAL_MUTE { " global ".to_string() } else { " ".to_string() };
                let minute_text: String = if minutes == (-1) { "permanent ".to_string() } else { if minutes == 0 { "".to_string() } else { format!("{} minute ", minutes) } };
                let action_text: String = if (minutes == 0) { format!(" had their{}mute lifted.", mute_text) } else { format!(" was given a {}{}mute.", minute_text, mute_text) };
                let suffix: String = if (reason.is_some() && (!tri!('try10, nn(&reason)).is_empty())) { format!(" Reason: {}", jstr(&reason)) } else { "".to_string() };
                // Log the full list to the console/file.
                tri!('try10, tri!('try10, cx.statics::<PlayerModeratorStatics>()).logger.get().info(cx, &format!("[MUTEALL] {} {} all related to {} Affected ({}): {}{}{}", tri!('try10, player.get_username(cx)), (if minutes == 0 { "unmuted".to_string() } else { "muted".to_string() }), target_player_username, affected_usernames.size(), jstr(&affected_usernames), (if skipped_usernames.is_empty() { "".to_string() } else { format!(" Skipped already {} ({}): {}", (if minutes == 0 { "unmuted".to_string() } else { "muted".to_string() }), skipped_usernames.size(), jstr(&skipped_usernames)) }), (if skipped_staff_usernames.is_empty() { "".to_string() } else { format!(" Skipped staff of equal or greater rank ({}): {}", skipped_staff_usernames.size(), jstr(&skipped_staff_usernames)) }))));
                // Log the full affected list to the staff commands Discord channel.
                let discord_msg: String = format!("{}{} account(s) related to {}{}{}{}{}", (if minutes == 0 { "unmuted ".to_string() } else { "muted ".to_string() }), affected_usernames.size(), target_player_username, (if mute_type == PlayerModerator::GLOBAL_MUTE { " (global)".to_string() } else { "".to_string() }), (if affected_usernames.is_empty() { "".to_string() } else { format!(" Affected: {}", affected_usernames.to_vec().join(", ")) }), (if skipped_usernames.is_empty() { "".to_string() } else { format!(" | Skipped already {}: {}", (if minutes == 0 { "unmuted".to_string() } else { "muted".to_string() }), skipped_usernames.to_vec().join(", ")) }), (if skipped_staff_usernames.is_empty() { "".to_string() } else { format!(" | Skipped staff: {}", skipped_staff_usernames.to_vec().join(", ")) }));
                if tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_discord_service(cx)).is_some() {
                tri!('try10, tri!('try10, nn(&tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_discord_service(cx)))).staff_action_log(cx, player, &discord_msg));
                }
                // Loop through each offline player and log individually (database row per player could get laggy, except we run the queries on the database logger thread so it should be fine)
                let all_logged: List<String> = List::new();
                all_logged.add_all(&update_usernames);
                all_logged.add_all(&insert_usernames);
                for username in all_logged.to_vec() {
                let msg: String = format!("{}{}{}", username, action_text, suffix);
                tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_game_logger(cx)).add_query(cx, tri!('try10, StaffLog::new_player_i32_player_str(cx, player, 0, None, Some(&msg))).into()));
                }
                let no_box: bool = !tri!('try10, tri!('try10, player.get_client_limitations(cx)).supports_message_box(cx));
                let builder: StringBuilder = StringBuilder::new();
                builder.append(&(if minutes == 0 { "@gre@Unmuted:@whi@ ".to_string() } else { "@red@Muted:@whi@ ".to_string() }));
                {
                let mut i: i32 = 0;
                while i < affected_usernames.size() {
                let name: String = tri!('try10, affected_usernames.get(i));
                builder.append(&name);
                if i != (affected_usernames.size() - 1) {
                builder.append("@whi@, ");
                }
                let msg: String = jstr(&builder);
                if no_box {
                tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try10, ImmediateEvent::new_with(cx, tri!('try10, player.get_world(cx)), "MuteAll Player List", Rc::new(PlayerModeratorAnon9 {
                msg: msg.clone(),
                player: player.clone(),
                }))).into())));
                tri!('try10, builder.set_length(0));
                }
                i += 1;
                }
                }
                if !no_box {
                tri!('try10, tri!('try10, tri!('try10, tri!('try10, player.get_world(cx)).get_server(cx)).get_game_event_handler(cx)).add(cx, Some(tri!('try10, ImmediateEvent::new_with(cx, tri!('try10, player.get_world(cx)), "MuteAll Box", Rc::new(PlayerModeratorAnon10 {
                player: player.clone(),
                builder: builder.clone(),
                affected_usernames: affected_usernames.clone(),
                }))).into())));
                }
                Ok(())
                };
                if let Err(ex) = caught10 {
                if ex.is(Throwable::GameDatabaseException) {
                player.message(cx, Some(&format!("{}A database error occurred while muting related accounts.", jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()))))?;
                cx.statics::<PlayerModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
                } else {
                return Err(ex);
                }
                }
                Ok(())
                }
                }));
                Ok(())
            };
            if let Err(ex) = caught9 {
                if ex.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}A database error occurred while muting related accounts.",
                            jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                        )),
                    )?;
                    cx.statics::<PlayerModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
                } else {
                    return Err(ex);
                }
            }
        }
        Ok(())
    }
    pub fn unmute_player_global(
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
                    "{}{} [name]",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        self.mute_player_global(cx, player, command.clone(), arr![args.get(0)?, Some("0".to_string()),])?;
        Ok(())
    }
    pub fn mute_player_global(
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
                    "{}{} [name] [time in minutes, -1 for permanent, 0 to unmute] ...",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(cx, Some("... (Shadow mute) (Reason)"))?;
            return Ok(());
        }
        self.setup_mute(cx, player, command.clone(), args.clone(), PlayerModerator::GLOBAL_MUTE, false)?;
        Ok(())
    }
    pub fn unmute_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name]",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        self.mute_player(cx, player, command.clone(), arr![args.get(0)?, Some("0".to_string()),])?;
        Ok(())
    }
    pub fn mute_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name] [time in minutes, -1 for permanent, 0 to unmute] ...",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(cx, Some("... (Shadow mute) (Reason)"))?;
            return Ok(());
        }
        self.setup_mute(cx, player, command.clone(), args.clone(), PlayerModerator::REGULAR_MUTE, false)?;
        Ok(())
    }
    pub fn mute_players_by_related_ips(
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
                    "{}{} [name] [time in minutes, -1 for permanent, 0 to unmute] ...",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(cx, Some("... (Shadow mute) (Reason)"))?;
            return Ok(());
        }
        self.setup_mute(cx, player, command.clone(), args.clone(), PlayerModerator::REGULAR_MUTE, true)?;
        Ok(())
    }
    pub fn unmute_players_by_related_ips(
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
                    "{}{} [name]",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        // Override args with time = 0 (unmute)
        let new_args: Arr<Option<String>> = arr![args.get(0)?, Some("0".to_string()),];
        self.setup_mute(cx, player, command.clone(), new_args.clone(), PlayerModerator::REGULAR_MUTE, true)?;
        Ok(())
    }
    pub fn show_player_alert_box(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let message: StringBuilder = StringBuilder::new();
        if args.len() > 0 {
            let target_player: Option<Player> = player
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
            if target_player.is_some() {
                for i in 1..args.len() {
                    message.append(&args.get(i)?).append(" ");
                }
                if nn(&target_player)?.get_client_limitations(cx)?.supports_message_box(cx)? {
                    action_sender::send_box(
                        cx,
                        target_player,
                        &format!("@yel@Alert from a Moderator:%@whi@ {}", jstr(&message)),
                        false,
                    )?;
                }
                nn(&target_player)?.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!("@gre@Moderator:@whi@ {}", jstr(&message))),
                )?;
                player.message(
                    cx,
                    Some(&format!(
                        "{}Alerted {}",
                        jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                        nn(&target_player)?.get_username(cx)?
                    )),
                )?;
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Invalid name or player is not online",
                        jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get())
                    )),
                )?;
            }
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name] [message]",
                    jstr(&cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
        }
        Ok(())
    }
    pub fn set_icon(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let mut icon: i32 = -1;
        let caught11: Result<()> = (|| -> Result<()> {
            icon = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(e) = caught11 {
            if e.is(Throwable::Exception) {
                player.message(cx, Some("Could not parse integer."))?;
                player.message(cx, Some("Usage: @mag@::set_icon [integer]"))?;
            } else {
                return Err(e);
            }
        }
        player.set_preferred_icon(cx, icon)?;
        Ok(())
    }
    pub fn set_red_hat(&self, cx: &Cx, player: Player) -> Result<()> {
        player.update_worn_items(cx, AppearanceId::ZAMORAK_WIZARDSHAT)?; // unobtainable zamorak hat sprite, used by gnomeish peoples
        player.update_worn_items(cx, AppearanceId::ZAMORAK_MONK_ROBE)?;
        player.update_worn_items(cx, AppearanceId::ZAMORAK_MONK_SKIRT)?;
        player.get_update_flags(cx)?.set_appearance_changed(cx, true)?;
        Ok(())
    }
    pub fn set_robes(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if args.len() == 0 {
            mes(cx, &["Usage: @mag@::setRobes [colour description] (username)"])?;
            // A deliberate deviation (design §2, U80): the usage alone.
            return Ok(());
        }
        let mut affected_player: Option<Player> = Some(player);
        if args.len() > 1 {
            if player.is_admin(cx)? {
                affected_player = player
                    .get_world(cx)?
                    .get_player(cx, data_conversions::username_to_hash(cx, args.get(1)?.as_deref())?)?;
                if affected_player.is_none() {
                    mes(cx, &["Couldn't find that player."])?;
                    return Ok(());
                }
            } else {
                mes(cx, &["Sorry, but only admins may bestow special robes for other players."])?;
                return Ok(());
            }
        }
        let colour_name: String =
            fastrsc_java::string::to_lower_case(&fastrsc_java::string::trim(&nn(&args.get(0)?)?).to_string());
        match colour_name.as_str() {
            "red" | "zamorak" | "zammy" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::ZAMORAK_WIZARDSHAT)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::ZAMORAK_MONK_ROBE)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::ZAMORAK_MONK_SKIRT)?;
            }
            "blue" | "wizard" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::WIZARDSHAT)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::WIZARDS_ROBE)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::BLUE_SKIRT)?;
            }
            "darkwizard" | "blackwizard" | "grey" | "gray" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::DARKWIZARDSHAT)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::DARKWIZARDS_ROBE)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::BLACK_SKIRT)?;
            }
            "monk" | "brown" | "sara" | "saradomin" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::BALD_HEAD)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::SARADOMIN_MONK_ROBE)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::SARADOMIN_MONK_SKIRT)?;
            }
            "pink" | "gnomepink" | "gnomered" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_PINK_GNOMESHAT)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_PINK_GNOME_TOP)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_PINK_GNOME_SKIRT)?;
            }
            "green" | "gnomegreen" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_GREEN_GNOMESHAT)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_GREEN_GNOME_TOP)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_GREEN_GNOME_SKIRT)?;
            }
            "purple" | "gnomeblue" | "gnomepurple" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_BLUE_GNOMESHAT)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_BLUE_GNOME_TOP)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_BLUE_GNOME_SKIRT)?;
            }
            "yellow" | "gnomeyellow" | "canary" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_YELLOW_GNOMESHAT)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_YELLOW_GNOME_TOP)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_YELLOW_GNOME_SKIRT)?;
            }
            "gnomelightblue" | "gnomecyan" | "gnometurquoise" | "lightblue" | "turquoise" | "cyan" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_CYAN_GNOMESHAT)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_CYAN_GNOME_TOP)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::PASTEL_CYAN_GNOME_SKIRT)?;
            }
            "fullwhite" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::CHEFS_HAT)?; // the only white hat, other than armour
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::DRUID_ROBE)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::DRUID_SKIRT)?;
            }
            "white" | "guthix" | "druid" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::DRUID_ROBE)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::DRUID_SKIRT)?;
            }
            "pitchblack" | "black" | "shadowwarrior" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::SHADOW_WARRIOR_ROBE)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::SHADOW_WARRIOR_SKIRT)?;
            }
            "mourner" => {
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::GAS_MASK)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::LEATHER_ARMOUR)?;
                nn(&affected_player)?.update_worn_items(cx, AppearanceId::MOURNER_LEGS)?;
            }
            "disable" | "none" | "reset" => {
                self.restore_humanity(cx, affected_player)?;
            }
            _ => {
                mes(cx, &["don't know that one, sorry."])?;
            }
        }
        nn(&affected_player)?.get_update_flags(cx)?.set_appearance_changed(cx, true)?;
        Ok(())
    }
    pub fn become_npc(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if args.len() == 0 {
            mes(cx, &["Usage: @mag@::becomeNpc [npc name] (position) (username)"])?;
            // A deliberate deviation (design §2, U80): the usage alone.
            return Ok(());
        }
        let npc_name: String =
            fastrsc_java::string::to_lower_case(&fastrsc_java::string::trim(&nn(&args.get(0)?)?).to_string());
        let mut pos: i32 = AppearanceId::SLOT_NPC;
        if args.len() > 1 {
            let caught13: Result<()> = (|| -> Result<()> {
                pos = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught13 {
                if e.is(Throwable::NumberFormatException) {
                    match fastrsc_java::string::to_lower_case(
                        &fastrsc_java::string::trim(&nn(&args.get(1)?)?).to_string(),
                    )
                    .as_str()
                    {
                        "head" => {
                            pos = AppearanceId::SLOT_HEAD;
                        }
                        "shirt" => {
                            pos = AppearanceId::SLOT_SHIRT;
                        }
                        "pants" => {
                            pos = AppearanceId::SLOT_PANTS;
                        }
                        "shield" => {
                            pos = AppearanceId::SLOT_SHIELD;
                        }
                        "weapon" => {
                            pos = AppearanceId::SLOT_WEAPON;
                        }
                        "hat" => {
                            pos = AppearanceId::SLOT_HAT;
                        }
                        "body" => {
                            pos = AppearanceId::SLOT_BODY;
                        }
                        "legs" => {
                            pos = AppearanceId::SLOT_LEGS;
                        }
                        "gloves" => {
                            pos = AppearanceId::SLOT_GLOVES;
                        }
                        "boots" => {
                            pos = AppearanceId::SLOT_BOOTS;
                        }
                        "amulet" => {
                            pos = AppearanceId::SLOT_AMULET;
                        }
                        "cape" => {
                            pos = AppearanceId::SLOT_CAPE;
                        }
                        _ => {}
                    }
                } else {
                    return Err(e);
                }
            }
        }
        let mut affected_player: Option<Player> = Some(player);
        if args.len() > 2 {
            if player.is_admin(cx)? {
                affected_player = player
                    .get_world(cx)?
                    .get_player(cx, data_conversions::username_to_hash(cx, args.get(2)?.as_deref())?)?;
                if affected_player.is_none() {
                    mes(cx, &["Couldn't find that player."])?;
                    return Ok(());
                }
            } else {
                mes(cx, &["Sorry, but only admins may bestow NPC appearances for other players."])?;
                return Ok(());
            }
        }
        match npc_name.as_str() {
            "rat" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::RAT, pos)?;
            }
            "demon" | "greaterdemon" | "lesserdemon" | "imp" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::DEMON, pos)?;
            }
            "spider" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::SPIDER, pos)?;
            }
            "redspider" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::RED_SPIDER, pos)?;
            }
            "camel" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::CAMEL, pos)?;
            }
            "cow" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::COW, pos)?;
            }
            "sheep" | "chomp" | "bheep" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::SHEEP, pos)?; // I think the only NPC without fighting animations
            }
            "unicorn" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::UNICORN, pos)?;
            }
            "bear" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::BEAR, pos)?;
            }
            "chicken" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::CHICKEN, pos)?;
            }
            "armedskeleton" => {
                player.update_worn_items(cx, AppearanceId::SKELETON_SCIMITAR_AND_SHIELD)?;
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::SKELETON, pos)?;
            }
            "skeleton" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::SKELETON, pos)?;
            }
            "armedzombie" => {
                player.update_worn_items(cx, AppearanceId::ZOMBIE_AXE)?;
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::ZOMBIE, pos)?;
            }
            "zombie" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::ZOMBIE, pos)?;
            }
            "ghost" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::GHOST, pos)?;
            }
            "bat" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::BAT, pos)?;
            }
            "armedgoblin" => {
                player.update_worn_items(cx, AppearanceId::GOBLIN_SPEAR)?;
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::GOBLIN, pos)?;
            }
            "goblin" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::GOBLIN, pos)?;
            }
            "redgoblin" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::GOBLIN_WITH_RED_ARMOUR, pos)?;
            }
            "greengoblin" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::GOBLIN_WITH_GREEN_ARMOUR, pos)?;
            }
            "scorpion" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::SCORPION, pos)?;
            }
            "elvarg" | "greendragon" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::ELVARG, pos)?;
            }
            "reddragon" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::RED_DRAGON, pos)?;
            }
            "bluedragon" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::BLUE_DRAGON, pos)?;
            }
            "whitewolf" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::WHITE_WOLF, pos)?;
            }
            "greywolf" | "graywolf" | "wolf" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::GREY_WOLF, pos)?;
            }
            "firebird" | "firechicken" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::FIREBIRD, pos)?;
            }
            "guarddog" | "brownwolf" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::GUARD_DOG, pos)?;
            }
            "icespider" | "bluespider" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::ICE_SPIDER, pos)?;
            }
            "blackdemon" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::BLACK_DEMON, pos)?;
            }
            "blackdragon" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::BLACK_DRAGON, pos)?;
            }
            "poisonspider" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::POISON_SPIDER, pos)?;
            }
            "shadowwolf" | "blackwolf" | "hellhound" | "marwolf" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::HELLHOUND, pos)?;
            }
            "blackunicorn" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::BLACK_UNICORN, pos)?;
            }
            "darkreddemon" | "chronozon" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::CHRONOZON, pos)?;
            }
            "shadowspider" | "blackspider" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::SHADOW_SPIDER, pos)?;
            }
            "dungeonrat" | "lightrat" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::DUNGEON_RAT, pos)?;
            }
            "junglespider" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::JUNGLE_SPIDER, pos)?;
            }
            "souless" | "soulless" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::SOULESS, pos)?;
            }
            "desertwolf" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::DESERT_WOLF, pos)?;
            }
            "junglewolf" | "karamjawolf" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::KARAMJA_WOLF, pos)?;
            }
            "oomliebird" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::OOMLIE_BIRD, pos)?;
            }
            "bigbunny" | "bigbun" | "bigrabbit" | "bigchungus" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::BUNNY, pos)?;
            }
            "duck" | "mallard" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::DUCK, pos)?;
            }
            "bunny" | "bun" | "rabbit" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::BUNNY_MORPH, pos)?;
            }
            "egg" => {
                self.update_appearance_to_npc(cx, affected_player, AppearanceId::EGG_MORPH, pos)?;
            }
            "logg" => {
                self.update_appearance_to_scenery(cx, affected_player, 8)?; // pile of logs
            }
            "kenix" => {
                self.update_appearance_to_scenery(cx, affected_player, 407)?; // scary tree
            }
            "disable" | "none" | "reset" => {
                self.restore_humanity(cx, affected_player)?;
            }
            _ => {
                // didn't match any special non-humanoid monsters
                let caught16: Result<()> = (|| -> Result<()> {
                    let npc_id: NpcId = NpcId::get_by_name(cx, npc_name.clone())?;
                    let mut id: i32 = npc_id.id();
                    if npc_id == NpcId::NOBODY {
                        id = text::parse_int(&npc_name)?;
                    }
                    if id > player.get_client_limitations(cx)?.max_npc_id(cx)? {
                        player.message(cx, Some("Your client might not support this NPC."))?;
                    }
                    // A deliberate deviation (design §2, U78): the definition alone; no NPC is made for it.
                    let the_npc: Option<NPCDef> =
                        player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, id)?;
                    player.message(cx, Some(&format!("Transforming into {}", jstr(&nn(&the_npc)?.get_name(cx)?))))?;
                    self.restore_humanity(cx, affected_player)?;
                    nn(&affected_player)?.get_settings(cx)?.get_appearance(cx)?.set_npc_appearance(cx, the_npc)?;
                    let mut swap_weapon_shield: bool = false;
                    for p in 0..12 {
                        if ((nn(&the_npc)?.get_sprite(cx, p)? + 1) >= 0)
                            && (nn(&the_npc)?.get_sprite(cx, p)?
                                <= player.get_client_limitations(cx)?.max_animation_id(cx)?)
                        {
                            // Some NPCs authentically have their weapon & shield sprites in the wrong positions.
                            // We can look up the animation IDs individually to see where they should go
                            let mut wield_position: i32 = p;
                            if (p == AppearanceId::SLOT_WEAPON) || (p == AppearanceId::SLOT_SHIELD) {
                                let appearance_id: AppearanceId =
                                    AppearanceId::get_by_id(cx, nn(&the_npc)?.get_sprite(cx, p)? + 1)?;
                                if appearance_id != AppearanceId::NOTHING {
                                    if appearance_id.get_suggested_wield_position() != p {
                                        swap_weapon_shield = true;
                                        wield_position = appearance_id.get_suggested_wield_position();
                                    }
                                }
                            }
                            // update worn items (if not overwriting weapon with shield that doesn't exist)
                            if !(((p == AppearanceId::SLOT_WEAPON) && swap_weapon_shield)
                                && (nn(&the_npc)?.get_sprite(cx, p)? == (-1)))
                            {
                                nn(&affected_player)?.update_worn_items_i32_i32(
                                    cx,
                                    wield_position,
                                    nn(&the_npc)?.get_sprite(cx, p)? + 1,
                                )?;
                            }
                        }
                    }
                    Ok(())
                })();
                if let Err(e) = caught16 {
                    if e.is(Throwable::Exception) {
                        player.message(cx, Some(&format!("Could not find an npc named {}", npc_name)))?;
                    } else {
                        return Err(e);
                    }
                }
            }
        }
        nn(&affected_player)?.get_update_flags(cx)?.set_appearance_changed(cx, true)?;
        Ok(())
    }
    pub fn update_appearance_to_scenery(
        &self,
        cx: &Cx,
        targeted_player: Option<Player>,
        scenery_id: i32,
    ) -> Result<()> {
        // match permission level of ::robject
        if !nn(&targeted_player)?.is_dev(cx)? {
            return Ok(());
        }
        // ::norender
        for i in 0..12 {
            nn(&targeted_player)?.update_worn_items_i32_i32(cx, i, 0)?;
        }
        // set sceneryId for use when moving
        nn(&targeted_player)?.set_scenery_morph(cx, scenery_id)?;
        // register scenery @ standing location (since targeted player has not moved yet)
        let existing_object: Option<GameObject> = nn(&nn(&targeted_player)?.get_view_area(cx)?)?
            .get_game_object_point(cx, nn(&targeted_player)?.get_location(cx)?)?;
        if existing_object.is_none() || (nn(&existing_object)?.get_type(cx)? == 0) {
            let new_object: GameObject = GameObject::new(
                cx,
                nn(&targeted_player)?.get_world(cx)?,
                nn(&targeted_player)?.get_location(cx)?,
                scenery_id,
                0,
                0,
            )?;
            nn(&targeted_player)?.get_world(cx)?.register_game_object(cx, Some(new_object))?;
        }
        Ok(())
    }
    pub fn update_appearance_to_npc(
        &self,
        cx: &Cx,
        player: Option<Player>,
        appearance_id: AppearanceId,
        wield_position: i32,
    ) -> Result<()> {
        if wield_position == AppearanceId::SLOT_ANY {
            mes(cx, &["Don't know where to wield it, sorry"])?;
            return Ok(());
        }
        let mut id: i32 = appearance_id.id();
        if nn(&player)?.is_using38_compatible_client(cx)? || nn(&player)?.is_using39_compatible_client(cx)? {
            id = appearance_retro_converter::convert(cx, appearance_id.id())?;
        }
        if (id > nn(&player)?.get_client_limitations(cx)?.max_animation_id(cx)?) || (id == 0) {
            mes(cx, &["Your client doesn't know about that NPC."])?;
            return Ok(());
        }
        nn(&player)?.reset_scenery_morph(cx)?;
        if wield_position == AppearanceId::SLOT_NPC {
            for pos in 0..12 {
                if pos != AppearanceId::SLOT_WEAPON {
                    nn(&player)?.update_worn_items_i32_appearance_id(cx, pos, AppearanceId::NOTHING)?;
                }
            }
            nn(&player)?.update_worn_items_i32_appearance_id(cx, AppearanceId::SLOT_BODY, appearance_id)?;
            return Ok(());
        }
        nn(&player)?.update_worn_items_i32_appearance_id(cx, wield_position, appearance_id)?;
        nn(&player)?.get_update_flags(cx)?.set_appearance_changed(cx, true)?;
        Ok(())
    }
    pub fn become_god(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.is_lain(cx)? {
            player.message(cx, Some("You are already god."))?;
            return Ok(());
        }
        // TODO: God could be more sophisticated
        for i in 0..12 {
            player.update_worn_items_i32_i32(cx, i, random(cx, 124, 180)?)?;
        }
        player.get_update_flags(cx)?.set_appearance_changed(cx, true)?;
        self.speak_tongues(cx, Some(player), 1)?;
        Ok(())
    }
    pub fn speak_tongues(&self, cx: &Cx, player: Option<Player>, state: i32) -> Result<()> {
        let last_tongues: bool = nn(&player)?.speak_tongues(cx)?;
        match state {
            0 => {
                nn(&player)?.set_speak_tongues(cx, false)?;
            }
            1 => {
                nn(&player)?.set_speak_tongues(cx, true)?;
            }
            _ => {
                nn(&player)?.set_speak_tongues(cx, !nn(&player)?.speak_tongues(cx)?)?;
            }
        }
        if nn(&player)?.speak_tongues(cx)? != last_tongues {
            if nn(&player)?.speak_tongues(cx)? {
                let mut tongue: String = unset();
                {
                    let scope: Scope = rng::scope(cx, streams::tongues(cx)?, player.map(Into::into))?;
                    let caught18: Result<()> = (|| -> Result<()> {
                        tongue =
                            data_conversions::speak_tongues(cx, "You are now speaking in the tongue of the gods.")?;
                        Ok(())
                    })();
                    scope.close(cx)?;
                    let rethrown = caught18;
                    rethrown?;
                }
                mes(cx, &[tongue.as_str()])?;
            } else {
                mes(cx, &["You are now speaking in the mortal tongue."])?;
            }
        }
        Ok(())
    }
    pub fn restore_humanity(&self, cx: &Cx, player: Option<Player>) -> Result<()> {
        self.speak_tongues(cx, player, 0)?;
        nn(&player)?.exit_morph(cx)?;
        nn(&player)?.reset_scenery_morph(cx)?;
        Ok(())
    }
    pub fn restore_humanity_player_strs(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if args.len() > 0 {
            if player.is_admin(cx)? {
                let affected_player: Option<Player> = player
                    .get_world(cx)?
                    .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
                if affected_player.is_none() {
                    mes(cx, &["Couldn't find that player."])?;
                    return Ok(());
                }
                self.restore_humanity(cx, affected_player)?;
            } else {
                mes(cx, &["Sorry, but you must be an admin to restore the humanity of others."])?;
            }
        } else {
            self.restore_humanity(cx, Some(player))?;
        }
        Ok(())
    }
    pub fn uptime(&self, cx: &Cx, player: Player) -> Result<()> {
        let server: Server = player.get_world(cx)?.get_server(cx)?;
        // A lockstep server's uptime is its game time since tick 0, which a replay reproduces.
        let uptime_in_millis: i64 = if server.get_config(cx)?.lockstep(cx)? {
            server.game_time(cx)? - server.get_game_epoch(cx)?
        } else {
            (system::nano_time(cx)? - server.get_server_started_time(cx)?) / 1000000
        };
        let formatted_uptime: String =
            string_util::convert_long_to_short_duration(cx, uptime_in_millis, player.is_admin(cx)?)?;
        player.message(cx, Some(&format!("The server has been online for {}", formatted_uptime)))?;
        Ok(())
    }
}
impl CommandTrigger for PlayerModerator {
    fn block_command(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<bool> {
        // A sanction command asks the staff rules' capability, the website's, in place of the plugin's test: a deliberate deviation (design §2, D-staff-rules-in-game).
        return Ok(staff_rank::reaches(
            cx,
            player,
            "PlayerModerator",
            &command,
            args.clone(),
            player.is_mod(cx)? || player.is_player_mod(cx)?,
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
            if cx.statics::<PlayerModeratorStatics>()?.message_prefix.get().is_none() {
                cx.statics::<PlayerModeratorStatics>()?.message_prefix.set(nn(&config(cx)?)?.message_prefix(cx)?);
            }
            if cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.get().is_none() {
                cx.statics::<PlayerModeratorStatics>()?.bad_syntax_prefix.set(nn(&config(cx)?)?.bad_syntax_prefix(cx)?);
            }
            if fastrsc_java::string::equals_ignore_case(&command, "gmute") {
                self.mute_player_global(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "ungmute") {
                self.unmute_player_global(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "mute") {
                self.mute_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "unmute") {
                self.unmute_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "muteall") {
                self.mute_players_by_related_ips(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "unmuteall") {
                self.unmute_players_by_related_ips(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "alert") {
                self.show_player_alert_box(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "set_icon") {
                self.set_icon(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "redhat")
                || fastrsc_java::string::equals_ignore_case(&command, "rhel")
            {
                self.set_red_hat(cx, player)?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "robe")
                || fastrsc_java::string::equals_ignore_case(&command, "setrobe"))
                || fastrsc_java::string::equals_ignore_case(&command, "setrobes")
            {
                self.set_robes(cx, player, args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "becomeNpc")
                || fastrsc_java::string::equals_ignore_case(&command, "morph"))
                || fastrsc_java::string::equals_ignore_case(&command, "morphNpc")
            {
                self.become_npc(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "becomegod") {
                self.become_god(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "speaktongues") {
                self.speak_tongues(cx, Some(player), 2)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "restorehumanity")
                || fastrsc_java::string::equals_ignore_case(&command, "resetappearance")
            {
                self.restore_humanity_player_strs(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "become") {
                if fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "god") {
                    self.become_god(cx, player)?;
                } else if fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "lain") {
                    if player.is_event(cx)? {
                        player.become_lain(cx, true, 5)?;
                    }
                } else {
                    self.become_npc(cx, player, args.clone())?;
                }
            } else if fastrsc_java::string::equals_ignore_case(&command, "check") {
                self.query_player_alternate_characters(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "uptime") {
                self.uptime(cx, player)?;
            }
            Ok(())
        })
    }
}
pub struct PlayerModeratorAnon1 {
    target_username: String,
    player: Player,
}
impl ImmediateEventHooks for PlayerModeratorAnon1 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.message(
            cx,
            Some(&format!(
                "{}No character named '{}' is online or was found in the database.",
                jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                self.target_username
            )),
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$1"
    }
}
pub struct PlayerModeratorAnon2 {
    target_username: String,
    player: Player,
}
impl ImmediateEventHooks for PlayerModeratorAnon2 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.message(
            cx,
            Some(&format!(
                "{}{} was a webclient-only player",
                jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                self.target_username
            )),
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$2"
    }
}
pub struct PlayerModeratorAnon3 {
    ex: Fault,
    player: Player,
}
impl ImmediateEventHooks for PlayerModeratorAnon3 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.message(
            cx,
            Some(&format!(
                "{}A MySQL error has occured! {}",
                jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                jstr(&self.ex.get_message())
            )),
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$3"
    }
}
pub struct PlayerModeratorAnon4 {
    characters: String,
    player: Player,
}
impl ImmediateEventHooks for PlayerModeratorAnon4 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.player_server_message(cx, MessageType::QUEST, Some(&self.characters))?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$4"
    }
}
pub struct PlayerModeratorAnon5 {
    player_ips: Option<PlayerIps>,
    player: Player,
}
impl ImmediateEventHooks for PlayerModeratorAnon5 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("IP Address: {}", jstr(&nn(&self.player_ips)?.login_ip(cx)?))),
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$5"
    }
}
pub struct PlayerModeratorAnon6 {
    character: String,
    player: Player,
}
impl ImmediateEventHooks for PlayerModeratorAnon6 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.player_server_message(cx, MessageType::QUEST, Some(&self.character))?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$6"
    }
}
pub struct PlayerModeratorAnon7 {
    player: Player,
    builder: StringBuilder,
    linked_players: List<LinkedPlayer>,
}
impl ImmediateEventHooks for PlayerModeratorAnon7 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        action_sender::send_box(cx, Some(self.player), &jstr(&self.builder), self.linked_players.size() >= 8)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$7"
    }
}
pub struct PlayerModeratorAnon8 {
    outer: Rc<PlayerModerator>,
    target_player_username_lambda: String,
    player: Player,
}
impl ImmediateEventHooks for PlayerModeratorAnon8 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.message(
            cx,
            Some(&format!(
                "{}{} was a webclient-only player.",
                jstr(&cx.statics::<PlayerModeratorStatics>()?.message_prefix.get()),
                self.target_player_username_lambda
            )),
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$8"
    }
}
pub struct PlayerModeratorAnon9 {
    msg: String,
    player: Player,
}
impl ImmediateEventHooks for PlayerModeratorAnon9 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        self.player.player_server_message(cx, MessageType::QUEST, Some(&self.msg))?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$9"
    }
}
pub struct PlayerModeratorAnon10 {
    player: Player,
    builder: StringBuilder,
    affected_usernames: List<String>,
}
impl ImmediateEventHooks for PlayerModeratorAnon10 {
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        action_sender::send_box(cx, Some(self.player), &jstr(&self.builder), self.affected_usernames.size() >= 8)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.commands.PlayerModerator$10"
    }
}
// Reads the current mute expiry for an online player for the given mute type. Returns 0 when
// Decides whether a ban/mute is redundant for a player who already has one. The stored value is 0 (none),
// -1 (permanent), or an epoch-millis expiry for a temp restriction. When lifting (unmute/unban) we only act
// on players who have something stored. When applying, we skip players already covered by an equal-or-longer
