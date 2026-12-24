// Translated from fastrsc/content/plugins/authentic/commands/Moderator.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::database::impl_::mysql::queries::logging::staff_log;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::staff_log::StaffLog;
use fastrsc_content_api::api::database::struct_::player_data::PlayerData;
use fastrsc_content_api::api::database::struct_::player_friend::PlayerFriend;
use fastrsc_content_api::api::database::struct_::username_change_type::UsernameChangeType;
use fastrsc_content_api::api::event::delayed_event::DelayedEvent;
use fastrsc_content_api::api::event::delayed_event::DelayedEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::group;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::unregister_forcefulness::UnregisterForcefulness;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::net::rsc_packet_filter::RSCPacketFilter;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::command_trigger::CommandTrigger;
use fastrsc_content_api::api::util::elsewhere;
use fastrsc_content_api::api::util::message_filter;
use fastrsc_content_api::api::util::random_username;
use fastrsc_content_api::api::util::rsc::captcha_generator;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::staff_rank;
use fastrsc_content_api::api::util::username_change;
use fastrsc_content_api::api::util::username_change::UsernameChange;
use fastrsc_content_api::ext::fastrsc::server::login::admin_only_names;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreChangeOutcome;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreChanged;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreRename;
use fastrsc_content_api::ext::fastrsc::server::persist::character_store::CharacterStoreRenamed;
use fastrsc_content_api::ext::fastrsc::server::social::backbone::BackboneAccount;
use fastrsc_content_api::ext::fastrsc::server::staff::sanction_reach;
use fastrsc_content_api::ext::java::io::file::File;
use fastrsc_content_api::ext::java::util::random::Random;
use fastrsc_content_api::ext::org::apache::commons::lang3::tuple::triple::Triple;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

/// The static fields of `Moderator` that are no constants, one set per world.
pub struct ModeratorStatics {
    pub logger: Field<Logger>,
    pub message_prefix: Field<Option<String>>,
    pub bad_syntax_prefix: Field<Option<String>>,
}
impl Statics for ModeratorStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"Moderator".to_string())?;
        #[allow(unused_mut)]
        let mut st_message_prefix: Option<String> = None;
        #[allow(unused_mut)]
        let mut st_bad_syntax_prefix: Option<String> = None;
        Ok(ModeratorStatics {
            logger: Field::new(st_logger),
            message_prefix: Field::new(st_message_prefix),
            bad_syntax_prefix: Field::new(st_bad_syntax_prefix),
        })
    }
}
pub struct Moderator {
    me: Weak<Moderator>,
}
impl Moderator {
    // about 30 days and 10 hours, 1/12th of a year.
    pub const SECONDS_IN_A_MONTH: i32 = 2629722;
    pub fn new(cx: &Cx) -> Result<Rc<Moderator>> {
        Ok(Rc::new_cyclic(|me| Moderator { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Moderator> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_tutorial(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_config(cx)?.show_tutorial_skip_option(cx)? {
            player.message(cx, Some("Players are able to skip tutorial island."))?;
        } else {
            player.message(cx, Some("Players are NOT able to skip tutorial island."))?;
        }
        Ok(())
    }
    pub fn toggle_tutorial(&self, cx: &Cx, player: Player) -> Result<()> {
        player
            .get_config(cx)?
            .set_show_tutorial_skip_option(cx, !player.get_config(cx)?.show_tutorial_skip_option(cx)?)?;
        if player.get_config(cx)?.show_tutorial_skip_option(cx)? {
            player.message(cx, Some("Players are now able to skip tutorial island."))?;
        } else {
            player.message(cx, Some("Players are NO LONGER able to skip tutorial island."))?;
        }
        Ok(())
    }
    pub fn toggle_space_filtering(&self, cx: &Cx, player: Player) -> Result<()> {
        player.get_config(cx)?.set_server_sided_word_space_filtering(
            cx,
            !player.get_config(cx)?.server_sided_word_space_filtering(cx)?,
        )?;
        player.message(
            cx,
            Some(&format!(
                "set player.getConfig().SERVER_SIDED_WORD_SPACE_FILTERING to {}",
                player.get_config(cx)?.server_sided_word_space_filtering(cx)?
            )),
        )?;
        if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some() {
            nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                .report_space_filtering_config_change_to_discord(cx, player)?;
        }
        Ok(())
    }
    pub fn set_baby_mode_level_threshold(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let previous_threshold: i32 = player.get_config(cx)?.baby_mode_level_threshold(cx)?;
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [\"on\"/\"off\"/[level]]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        if fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "off") {
            if previous_threshold != 0 {
                player.get_config(cx)?.set_baby_mode_level_threshold(cx, 0)?;
                player.message(cx, Some("Baby mode has been disabled."))?;
                if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some() {
                    nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                        .report_baby_mode_change_to_discord(cx, player)?;
                }
            } else {
                player.message(cx, Some("Baby mode was already disabled."))?;
            }
            return Ok(());
        }
        let mut level_req: i32 = 0;
        if fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "on") {
            if previous_threshold != 100 {
                level_req = 100;
            } else {
                player.message(cx, Some("Baby mode was already set to a total level 100 requirement."))?;
                return Ok(());
            }
        } else {
            let caught1: Result<()> = 'try1: {
                level_req = tri!('try1, text::parse_int(&tri!('try1, nn(&tri!('try1, args.get(0))))));
                if previous_threshold == level_req {
                    tri!('try1, player.message(cx, Some(&format!("Baby mode was already set to a total level {} requirement.", level_req))));
                    return Ok(());
                }
                Ok(())
            };
            if let Err(ex) = caught1 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [\"on\"/\"off\"/[level]]",
                            jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
        }
        player.get_config(cx)?.set_baby_mode_level_threshold(cx, level_req)?;
        player.message(
            cx,
            Some(&format!(
                "Set Baby Mode threshold to at least {} total level.",
                player.get_config(cx)?.baby_mode_level_threshold(cx)?
            )),
        )?;
        if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some() {
            nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                .report_baby_mode_change_to_discord(cx, player)?;
        }
        Ok(())
    }
    pub fn reload_goodword_badwords(&self, cx: &Cx, player: Player) -> Result<()> {
        let loaded_counts: Triple = message_filter::load_good_and_bad_words_from_disk(cx)?;
        player.message(
            cx,
            Some(&format!(
                "Loaded {} goodwords, {} badwords, and {} alertwords from disk.",
                loaded_counts.get_left::<i32>(cx)?,
                loaded_counts.get_right::<i32>(cx)?,
                loaded_counts.get_middle::<i32>(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn add_alertword(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [alertword]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        let new_alertword: String = fastrsc_java::string::trim(&jstr(&new_str)).to_string();
        if message_filter::badwords_contains(cx, &new_alertword)? {
            player.message(cx, Some(&format!("@red@badwords already contains the word: @dre@{}", new_alertword)))?;
            return Ok(());
        }
        if message_filter::alertwords_contains(cx, &new_alertword)? {
            player.message(cx, Some(&format!("@red@alertwords already contains the word: @dre@{}", new_alertword)))?;
            return Ok(());
        }
        if text::length(&new_alertword) < 3 {
            player.message(cx, Some("@red@alertword must be at least 3 characters long."))?;
            return Ok(());
        }
        self.reload_goodword_badwords(cx, player)?;
        if message_filter::add_alert_word(cx, &new_alertword)? {
            message_filter::sync_alertwords_to_disk(cx)?;
            if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some() {
                nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                    .report_naughty_word_changed_to_discord(
                        cx,
                        player,
                        &new_alertword,
                        fastrsc_content_api::api::util::message_filter_type::ALERTWORD,
                        true,
                    )?;
            }
            player.message(cx, Some(&format!("@whi@Added @red@{}@whi@ to the alertwords list.", new_alertword)))?;
        } else {
            player.message(
                cx,
                Some(&format!("@red@Not able to add @dre@{}@red@ to the alertwords list.", new_alertword)),
            )?;
        }
        Ok(())
    }
    pub fn remove_alertword(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [old alertword]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        let old_alertword: String = fastrsc_java::string::trim(&jstr(&new_str)).to_string();
        if !message_filter::alertwords_contains(cx, &old_alertword)? {
            player.message(cx, Some(&format!("@red@alertwords already lacked the word: @gre@{}", old_alertword)))?;
            return Ok(());
        }
        self.reload_goodword_badwords(cx, player)?;
        if message_filter::remove_alert_word(cx, &old_alertword)? {
            message_filter::sync_alertwords_to_disk(cx)?;
            if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some() {
                nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                    .report_naughty_word_changed_to_discord(
                        cx,
                        player,
                        &old_alertword,
                        fastrsc_content_api::api::util::message_filter_type::ALERTWORD,
                        false,
                    )?;
            }
            player.message(cx, Some(&format!("@whi@Removed @gre@{}@whi@ from the alertwords list.", old_alertword)))?;
        } else {
            player.message(
                cx,
                Some(&format!("@red@Not able to remove @gr1@{}@red@ from the alertwords list.", old_alertword)),
            )?;
        }
        Ok(())
    }
    pub fn add_badword(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [badword]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        let new_bad_word: String = fastrsc_java::string::trim(&jstr(&new_str)).to_string();
        if message_filter::badwords_contains(cx, &new_bad_word)? {
            player.message(cx, Some(&format!("@red@badwords already contains the word: @dre@{}", new_bad_word)))?;
            return Ok(());
        }
        if message_filter::goodwords_contains(cx, &new_bad_word)? {
            player.message(cx, Some(&format!("@red@goodwords already contains the word: @dre@{}", new_bad_word)))?;
            return Ok(());
        }
        if text::length(&new_bad_word) < 3 {
            player.message(cx, Some("@red@badword must be at least 3 characters long."))?;
            return Ok(());
        }
        self.reload_goodword_badwords(cx, player)?;
        if message_filter::add_bad_word(cx, &new_bad_word)? {
            message_filter::sync_badwords_to_disk(cx)?;
            if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some() {
                nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                    .report_naughty_word_changed_to_discord(
                        cx,
                        player,
                        &new_bad_word,
                        fastrsc_content_api::api::util::message_filter_type::BADWORD,
                        true,
                    )?;
            }
            player.message(cx, Some(&format!("@whi@Added @red@{}@whi@ to the badwords list.", new_bad_word)))?;
        } else {
            player
                .message(cx, Some(&format!("@red@Not able to add @dre@{}@red@ to the badwords list.", new_bad_word)))?;
        }
        Ok(())
    }
    pub fn remove_badword(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [old badword]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        let old_bad_word: String = fastrsc_java::string::trim(&jstr(&new_str)).to_string();
        if !message_filter::badwords_contains(cx, &old_bad_word)? {
            player.message(cx, Some(&format!("@red@badwords already lacked the word: @gre@{}", old_bad_word)))?;
            return Ok(());
        }
        self.reload_goodword_badwords(cx, player)?;
        if message_filter::remove_bad_word(cx, &old_bad_word)? {
            message_filter::sync_badwords_to_disk(cx)?;
            if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some() {
                nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                    .report_naughty_word_changed_to_discord(
                        cx,
                        player,
                        &old_bad_word,
                        fastrsc_content_api::api::util::message_filter_type::BADWORD,
                        false,
                    )?;
            }
            player.message(cx, Some(&format!("@whi@Removed @gre@{}@whi@ from the badwords list.", old_bad_word)))?;
        } else {
            player.message(
                cx,
                Some(&format!("@red@Not able to remove @gr1@{}@red@ from the badwords list.", old_bad_word)),
            )?;
        }
        Ok(())
    }
    pub fn add_goodword(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [goodword]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        let new_goodword: String = fastrsc_java::string::trim(&jstr(&new_str)).to_string();
        if message_filter::badwords_contains(cx, &new_goodword)? {
            player.message(cx, Some(&format!("@red@badwords already contains the word: @dre@{}", new_goodword)))?;
            return Ok(());
        }
        if message_filter::goodwords_contains(cx, &new_goodword)? {
            player.message(cx, Some(&format!("@red@goodwords already contains the word: @dre@{}", new_goodword)))?;
            return Ok(());
        }
        if text::length(&new_goodword) < 3 {
            player.message(cx, Some("@red@goodword must be at least 3 characters long."))?;
            return Ok(());
        }
        self.reload_goodword_badwords(cx, player)?;
        if message_filter::add_good_word(cx, &new_goodword)? {
            message_filter::sync_goodwords_to_disk(cx)?;
            if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some() {
                nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                    .report_naughty_word_changed_to_discord(
                        cx,
                        player,
                        &new_goodword,
                        fastrsc_content_api::api::util::message_filter_type::GOODWORD,
                        true,
                    )?;
            }
            player.message(cx, Some(&format!("@whi@Added @red@{}@whi@ to the goodwords list.", new_goodword)))?;
        } else {
            player.message(
                cx,
                Some(&format!("@red@Not able to add @dre@{}@red@ to the goodwords list.", new_goodword)),
            )?;
        }
        Ok(())
    }
    pub fn remove_goodword(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [old goodword]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        let old_goodword: String = fastrsc_java::string::trim(&jstr(&new_str)).to_string();
        if !message_filter::goodwords_contains(cx, &old_goodword)? {
            player.message(cx, Some(&format!("@red@goodwords already lacked the word: @gre@{}", old_goodword)))?;
            return Ok(());
        }
        self.reload_goodword_badwords(cx, player)?;
        if message_filter::remove_good_word(cx, &old_goodword)? {
            message_filter::sync_goodwords_to_disk(cx)?;
            if player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?.is_some() {
                nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                    .report_naughty_word_changed_to_discord(
                        cx,
                        player,
                        &old_goodword,
                        fastrsc_content_api::api::util::message_filter_type::GOODWORD,
                        false,
                    )?;
            }
            player.message(cx, Some(&format!("@whi@Removed @gre@{}@whi@ from the goodwords list.", old_goodword)))?;
        } else {
            player.message(
                cx,
                Some(&format!("@red@Not able to remove @gr1@{}@red@ from the goodwords list.", old_goodword)),
            )?;
        }
        Ok(())
    }
    pub async fn free_name(cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() != 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [UsernameToFree]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(cx, Some("(underscores will become spaces)"))?;
            return Ok(());
        }
        let desirable_username: String = text::replace_all(&nn(&args.get(0)?)?, "_", " ")?;
        // Check the database to see if the username is actually in use by different player.
        let usernames_player_data: Option<PlayerData> =
            player.get_world(cx)?.get_server(cx)?.get_database(cx)?.query_load_player_data(cx, &desirable_username)?;
        if usernames_player_data.is_none() {
            player.message(cx, Some(&format!("The name \"{}\" is already not in use!", desirable_username)))?;
            return Ok(());
        }
        if Moderator::username_is_considered_abandoned(cx, player, desirable_username.clone(), usernames_player_data)? {
            let released_user_placeholder_name: String =
                random_username::get_random_unused_username(cx, player.get_world(cx)?.get_server(cx)?)?;
            UsernameChange::new(
                cx,
                player,
                player.get_world(cx)?.get_server(cx)?,
                nn(&usernames_player_data)?.player_id(cx)?,
                nn(&usernames_player_data)?.former_name(cx)?.as_deref(),
                nn(&usernames_player_data)?.username(cx)?.as_deref(),
                Some(&released_user_placeholder_name),
                UsernameChangeType::RELEASED,
                &text::format(
                    "Had been logged out for %d days.",
                    &[Arg::Long(
                        ((player.get_world(cx)?.wall_time(cx)? / 1000) - nn(&usernames_player_data)?.login_date(cx)?)
                            / 86400,
                    )],
                )?,
            )?
            .do_change_username(cx)
            .await?;
        // command user
        // server
        // database id
        // formerFormerName
        // formerName
        // newName
        // usernameChangeType
        // reason
        } else {
            player.message(cx, Some("That name is not currently eligible for release."))?;
        }
        Ok(())
    }
    pub async fn remove_former_name(cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() != 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [Username To Remove Former Name from]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            player.message(cx, Some("(underscores will become spaces)"))?;
            return Ok(());
        }
        let player_to_remove_former_name_from: String = text::replace_all(&nn(&args.get(0)?)?, "_", " ")?;
        // Check the database to see if the username is actually in use by different player.
        let usernames_player_data: Option<PlayerData> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_database(cx)?
            .query_load_player_data(cx, &player_to_remove_former_name_from)?;
        if usernames_player_data.is_none() {
            player.message(cx, Some("Could not find that account."))?;
            return Ok(());
        }
        UsernameChange::new(
            cx,
            player,
            player.get_world(cx)?.get_server(cx)?,
            nn(&usernames_player_data)?.player_id(cx)?,
            nn(&usernames_player_data)?.former_name(cx)?.as_deref(),
            nn(&usernames_player_data)?.username(cx)?.as_deref(),
            nn(&usernames_player_data)?.username(cx)?.as_deref(),
            UsernameChangeType::REMOVE_FORMER_NAME,
            &text::format(
                &format!("Removing former name: {}", jstr(&nn(&usernames_player_data)?.former_name(cx)?)),
                &[],
            )?,
        )?
        .do_change_username(cx)
        .await?;
        // command user
        // server
        // database id
        // formerFormerName
        // formerName
        // newName
        // usernameChangeType
        // reason
        player.message(cx, Some("... And they had their former name removed!"))?;
        Ok(())
    }
    pub fn username_is_considered_abandoned(
        cx: &Cx,
        player: Player,
        username: String,
        mut usernames_player_data: Option<PlayerData>,
    ) -> Result<bool> {
        if usernames_player_data.is_none() {
            usernames_player_data =
                player.get_world(cx)?.get_server(cx)?.get_database(cx)?.query_load_player_data(cx, &username)?;
        }
        // pmods / mods / admins, can't be considered abandoned.
        if nn(&usernames_player_data)?.group_id(cx)? != fastrsc_content_api::api::model::entity::player::group::USER {
            return Ok(false);
        }
        if nn(&nn(&usernames_player_data)?.username(cx)?)?.starts_with("Mod ") {
            return Ok(false);
        }
        let seconds_since_last_login: i64 =
            (player.get_world(cx)?.wall_time(cx)? / 1000) - nn(&usernames_player_data)?.login_date(cx)?;
        // We will hold any name for 3 months.
        let mut abandoned_time_threshold: i32 = Moderator::SECONDS_IN_A_MONTH * 3;
        // time to "inactive" scales with player's investment in the server.
        if nn(&usernames_player_data)?.total_level(cx)? >= 1000 {
            // players that reach at least 1000 total can never have their names automatically released.
            return Ok(false);
        } else if nn(&usernames_player_data)?.total_level(cx)? >= 850 {
            // 5 years
            abandoned_time_threshold = (Moderator::SECONDS_IN_A_MONTH * 12) * 5;
        } else if nn(&usernames_player_data)?.total_level(cx)? >= 675 {
            // 4 years
            abandoned_time_threshold = (Moderator::SECONDS_IN_A_MONTH * 12) * 4;
        } else if nn(&usernames_player_data)?.total_level(cx)? >= 500 {
            // 3 years
            abandoned_time_threshold = (Moderator::SECONDS_IN_A_MONTH * 12) * 3;
        } else if nn(&usernames_player_data)?.total_level(cx)? >= 300 {
            // 2 years
            abandoned_time_threshold = (Moderator::SECONDS_IN_A_MONTH * 12) * 2;
        } else if nn(&usernames_player_data)?.total_level(cx)? >= 100 {
            // 1 year
            abandoned_time_threshold = Moderator::SECONDS_IN_A_MONTH * 12;
        } else if nn(&usernames_player_data)?.total_level(cx)? >= 50 {
            // 6 months
            abandoned_time_threshold = Moderator::SECONDS_IN_A_MONTH * 6;
        }
        return Ok(seconds_since_last_login > (abandoned_time_threshold as i64));
    }
    pub async fn bad_name(cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        // Make sure we have received all arguments
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [Offensive username] [Reason]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let constructed_args: Arr<Option<String>> = Arr::filled(args.len() + 2, None)?;
        constructed_args.set(0, args.get(0)?)?; // oldName
        constructed_args
            .set(1, Some(random_username::get_random_unused_username(cx, player.get_world(cx)?.get_server(cx)?)?))?; // newName
        constructed_args.set(2, Some("1".to_string()))?;
        // inappropriate
        {
            let mut i: i32 = 3;
            while i < (args.len() + 2) {
                // reason
                constructed_args.set(i, args.get(i - 2)?)?;
                i += 1;
            }
        }
        Moderator::rename_player(cx, player, command.clone(), constructed_args.clone(), true).await?;
        Ok(())
    }
    /// {@link #renamePlayer}'s online path for a player online on another world (Moderator.java:603-618): the rename
    /// parked with that world, which tells its player and renames it after its final save, and the staff member's line
    /// once it is parked; a player gone by then is renamed at once, with the offline path's lines; the new name taken
    /// meanwhile, or the account gone, upstream's lines for them (:583-585, :623-625); a world holding the player that is
    /// down or stale, nothing parked and the staff member told so. A deliberate deviation (design §2, D-account-target-elsewhere).
    pub fn rename_player_elsewhere(
        cx: &Cx,
        player: Player,
        typed: Option<String>,
        new_username: String,
        change_type: UsernameChangeType,
        reason: String,
    ) -> Result<()> {
        let target: Option<PlayerFriend> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_database(cx)?
            .get_proper_username_capitalization(cx, &text::replace_all(&nn(&typed)?, "[._]", " ")?)?;
        if target.is_none() {
            player.message(
                cx,
                Some(&format!("The player \"{}\" does not exist", text::replace_all(&nn(&typed)?, "[._]", " ")?)),
            )?;
            return Ok(());
        }
        let target_player_id: i32 = player
            .get_world(cx)?
            .get_server(cx)?
            .get_database(cx)?
            .player_id_from_username(cx, nn(&target)?.player_name(cx)?.as_deref())?;
        let r: CharacterStoreRename = username_change::rename(
            cx,
            target_player_id,
            nn(&target)?.former_name(cx)?.as_deref(),
            nn(&target)?.player_name(cx)?.as_deref(),
            Some(&new_username),
            change_type,
            player.get_world(cx)?.wall_time(cx)? / 1000,
            &player.get_username(cx)?,
            &reason,
        )?;
        let lines: List<String> = if change_type == UsernameChangeType::INAPPROPRIATE {
            list![
                "@whi@Your username was deemed inappropriate by a moderator.".to_string(),
                format!("@whi@Your account will be renamed to @cya@{}@whi@ next login.", new_username),
                format!("@whi@Use your new account name, @mag@{}@whi@ to log in.", new_username),
            ]
        } else {
            list![
                format!(
                    "@whi@You will be renamed from @cya@{}@whi@ to @cya@{}@whi@ next login!",
                    jstr(&typed),
                    new_username
                ),
                format!("@whi@Use your new account name, @mag@{}@whi@ to log in.", new_username),
            ]
        };
        elsewhere::rename(cx, player, r, lines.clone(), {
            let player = player;
            let typed = typed.clone();
            let new_username = new_username.clone();
            let r = r;
            let target = target;
            move |cx: &Cx, o: CharacterStoreRenamed| -> Result<_> {
                match o {
                    CharacterStoreRenamed::PARKED => {
                        player.message(
                            cx,
                            Some(&format!(
                                "@whi@Player @cya@{}@whi@ will be renamed to @cya@{}@whi@ next login.",
                                jstr(&typed),
                                new_username
                            )),
                        )?;
                    }
                    CharacterStoreRenamed::MADE => {
                        username_change::renamed_here(cx, player.get_world(cx)?.engine(cx)?, r)?;
                        player.message(
                            cx,
                            Some(&format!(
                                "@red@{}@whi@ was successfully renamed to @cya@{}",
                                r.old_name(cx)?,
                                new_username
                            )),
                        )?;
                        player.message(
                            cx,
                            Some(&format!(
                                "{} has been renamed to {}.",
                                jstr(&nn(&target)?.player_name(cx)?),
                                new_username
                            )),
                        )?;
                    }
                    CharacterStoreRenamed::TAKEN => {
                        player.message(cx, Some(&format!("The name \"{}\" is already in use.", new_username)))?;
                    }
                    CharacterStoreRenamed::STALE => {
                        player.message(
                            cx,
                            Some(&format!(
                                "@whi@Player @cya@{}@whi@'s world is not answering: try the rename again later.",
                                jstr(&typed)
                            )),
                        )?;
                    }
                    _ => {
                        player.message(
                            cx,
                            Some(&format!(
                                "The player \"{}\" does not exist",
                                text::replace_all(&nn(&typed)?, "[._]", " ")?
                            )),
                        )?;
                    }
                }
                Ok(())
            }
        })?;
        Ok(())
    }
    pub async fn rename_player(
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
        called_from_bad_name: bool,
    ) -> Result<()> {
        // Make sure we have received all arguments
        if args.len() < 4 {
            if called_from_bad_name {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [Offensive username] [Reason]",
                        jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [CurrentName] [NewName] [Inappropriate (yes/no)] [Reason]",
                        jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
            }
            return Ok(());
        }
        // parse args
        let target_player_username: String = text::replace_all(&nn(&args.get(0)?)?, "[._]", " ")?;
        let new_username: String = text::replace_all(&nn(&args.get(1)?)?, "[._]", " ")?;
        if text::length(&new_username) > 12 {
            player.message(cx, Some("Cannot have a username with more than 12 characters."))?;
            return Ok(());
        }
        // A name only an Admin gives is refused to staff below Admin, a deliberate deviation (design §2, D-admin-only-names).
        if (!player.is_admin(cx)?) && admin_only_names::holds(cx, &new_username)? {
            player.message(cx, Some(&format!("The name \"{}\" can only be given by an admin.", new_username)))?;
            return Ok(());
        }
        let mut inappropriate: bool = false;
        let caught3: Result<()> = async {
            inappropriate = data_conversions::parse_boolean(cx, args.get(2)?.as_deref())?;
            Ok(())
        }
        .await;
        if let Err(ex) = caught3 {
            if ex.is(Throwable::NumberFormatException) {
                if called_from_bad_name {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [Offensive username] [Reason]",
                            jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                } else {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [CurrentName] [NewName] [Inappropriate (yes/no)] [Reason]",
                            jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                }
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let reason_builder: StringBuilder = StringBuilder::new();
        for i in 3..args.len() {
            reason_builder.append(&args.get(i)?).append(" ");
        }
        // Check the database to see if the new name is already in use by different player.
        // Allow a player to be renamed to a different capitalization of the same name.
        let proper_username: Option<PlayerFriend> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_database(cx)?
            .get_proper_username_capitalization(cx, &new_username)?;
        if proper_username.is_some()
            && (!fastrsc_java::string::equals_ignore_case(
                &nn(&nn(&proper_username)?.player_name(cx)?)?,
                &target_player_username,
            ))
        {
            player.message(cx, Some(&format!("The name \"{}\" is already in use.", new_username)))?;
            return Ok(());
        }
        // determine changeType
        let mut change_type: UsernameChangeType = UsernameChangeType::VOLUNTARY;
        if inappropriate {
            // moderator has flagged as inappropriate
            change_type = UsernameChangeType::INAPPROPRIATE;
        } else {
            // new username is the same as the old, capitalization change
            if fastrsc_java::string::equals_ignore_case(&new_username, &target_player_username) {
                change_type = UsernameChangeType::CAPITALIZATION;
            }
        }
        // Get the player whose name we are going to change.
        let target_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        // A player online on another world is renamed there at its logout: a deliberate deviation (design §2, D-account-target-elsewhere).
        if target_player.is_none() && elsewhere::online(cx, player, args.get(0)?.as_deref())? {
            Moderator::rename_player_elsewhere(
                cx,
                player,
                args.get(0)?,
                new_username.clone(),
                change_type,
                jstr(&reason_builder),
            )?;
            return Ok(());
        }
        if target_player.is_some() {
            // online player rename
            nn(&target_player)?.set_username_change_pending(
                cx,
                Some(UsernameChange::new(
                    cx,
                    player,
                    player.get_world(cx)?.get_server(cx)?,
                    nn(&target_player)?.get_database_id(cx)?,
                    Some(&nn(&target_player)?.get_former_name(cx)?),
                    Some(&nn(&target_player)?.get_username(cx)?),
                    Some(&new_username),
                    change_type,
                    &jstr(&reason_builder),
                )?),
            )?;
            player.message(
                cx,
                Some(&format!(
                    "@whi@Player @cya@{}@whi@ will be renamed to @cya@{}@whi@ next login.",
                    jstr(&args.get(0)?),
                    new_username
                )),
            )?;
            if change_type == UsernameChangeType::INAPPROPRIATE {
                nn(&target_player)?.message(cx, Some("@whi@Your username was deemed inappropriate by a moderator."))?;
                nn(&target_player)?.message(
                    cx,
                    Some(&format!("@whi@Your account will be renamed to @cya@{}@whi@ next login.", new_username)),
                )?;
                nn(&target_player)?.message(
                    cx,
                    Some(&format!("@whi@Use your new account name, @mag@{}@whi@ to log in.", new_username)),
                )?;
            } else {
                nn(&target_player)?.message(
                    cx,
                    Some(&format!(
                        "@whi@You will be renamed from @cya@{}@whi@ to @cya@{}@whi@ next login!",
                        jstr(&args.get(0)?),
                        new_username
                    )),
                )?;
                nn(&target_player)?.message(
                    cx,
                    Some(&format!("@whi@Use your new account name, @mag@{}@whi@ to log in.", new_username)),
                )?;
            }
            return Ok(());
        } else {
            // offline player rename
            let caught4: Result<()> = 'try4: {
                // determine if this rename is likely intended to just Free the name
                let player_data: Option<PlayerData> = tri!('try4, tri!('try4, tri!('try4, tri!('try4, player.get_world(cx)).get_server(cx)).get_database(cx)).query_load_player_data(cx, &target_player_username));
                if player_data.is_none() {
                    tri!('try4, player.message(cx, Some(&format!("The player \"{}\" does not exist", target_player_username))));
                    return Ok(());
                }
                let login_date: i64 = tri!('try4, tri!('try4, nn(&player_data)).login_date(cx));
                let seconds_since_last_login: i64 =
                    (tri!('try4, tri!('try4, player.get_world(cx)).wall_time(cx)) / 1000) - login_date;
                if (change_type != UsernameChangeType::INAPPROPRIATE)
                    && (seconds_since_last_login > ((Moderator::SECONDS_IN_A_MONTH / 2) as i64))
                {
                    tri!('try4, player.message(cx, Some(&format!("The name \"{}\" belongs to a user that has not logged in in the past 2 weeks.", target_player_username))));
                    tri!('try4, player.message(cx, Some("@whi@To release a stagnant username for re-use, it is necessary to use the @mag@::releasename@whi@ command.")));
                    return Ok(());
                }
                let target_player_id: i32 = tri!('try4, tri!('try4, tri!('try4, tri!('try4, player.get_world(cx)).get_server(cx)).get_database(cx)).player_id_from_username(cx, Some(&target_player_username)));
                let old_username_proper_spelling: Option<PlayerFriend> = tri!('try4, tri!('try4, tri!('try4, tri!('try4, player.get_world(cx)).get_server(cx)).get_database(cx)).get_proper_username_capitalization(cx, &target_player_username));
                tri!('try4, tri!('try4, UsernameChange::new(cx, player, tri!('try4, tri!('try4, player.get_world(cx)).get_server(cx)), target_player_id, tri!('try4, tri!('try4, nn(&old_username_proper_spelling)).former_name(cx)).as_deref(), tri!('try4, tri!('try4, nn(&old_username_proper_spelling)).player_name(cx)).as_deref(), Some(&new_username), change_type, &jstr(&reason_builder))).do_change_username(cx).await); // command user
                // server
                // database id
                // formerFormerName
                // formerName
                // newName
                // usernameChangeTypeID
                // reason
                tri!('try4, player.message(cx, Some(&format!("{} has been renamed to {}.", target_player_username, new_username))));
                Ok(())
            };
            if let Err(ex) = caught4 {
                if ex.is(Throwable::GameDatabaseException) {
                    player.message(cx, Some("A database error has occurred."))?;
                    cx.statics::<ModeratorStatics>()?.logger.get().catching(cx, ex.clone())?;
                } else {
                    return Err(ex);
                }
            }
        }
        Ok(())
    }
    pub fn check_quest(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [questId]",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut quest: i32 = 0;
        let caught5: Result<()> = (|| -> Result<()> {
            quest = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught5 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [player] [questId]",
                        jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        player.message(
            cx,
            Some(&format!(
                "{}{} has stage {} for quest {}",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                nn(&target_player)?.get_quest_stage(cx, quest)?,
                quest
            )),
        )?;
        Ok(())
    }
    pub fn tp_npc(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        // teleportation of a monster
        if (args.len() < 1) || (args.len() == 2) {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc instance id] (x) (y)",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let mut npc_instance_id: i32 = 0;
        let caught6: Result<()> = (|| -> Result<()> {
            npc_instance_id = text::parse_int(&nn(&args.get(0)?)?)?;
            Ok(())
        })();
        if let Err(e) = caught6 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [npc instance id] (x) (y)",
                        jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
        } else {
            let mut target_x: i32 = player.get_x(cx)?;
            let mut target_y: i32 = player.get_y(cx)?;
            if args.len() > 1 {
                let caught7: Result<()> = (|| -> Result<()> {
                    target_x = text::parse_int(&nn(&args.get(1)?)?)?;
                    Ok(())
                })();
                if let Err(e) = caught7 {
                    if e.is(Throwable::NumberFormatException) {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}{} [npc instance id] (x) (y)",
                                jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                                fastrsc_java::string::to_upper_case(&command)
                            )),
                        )?;
                        return Ok(());
                    } else {
                        return Err(e);
                    }
                }
                let caught8: Result<()> = (|| -> Result<()> {
                    target_y = text::parse_int(&nn(&args.get(2)?)?)?;
                    Ok(())
                })();
                if let Err(e) = caught8 {
                    if e.is(Throwable::NumberFormatException) {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}{} [npc instance id] (x) (y)",
                                jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                                fastrsc_java::string::to_upper_case(&command)
                            )),
                        )?;
                        return Ok(());
                    } else {
                        return Err(e);
                    }
                }
            }
            nn(&target_npc)?.teleport(cx, target_x, target_y)?;
            player.message(
                cx,
                Some(&format!(
                    "{}The {} has been teleported to ({}, {})",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                    jstr(&nn(&nn(&target_npc)?.get_def(cx)?)?.get_name(cx)?),
                    target_x,
                    target_y
                )),
            )?;
        }
        Ok(())
    }
    pub fn define_slot(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        // parse slot #
        let slot_str: String = command.replace("defineslot", "");
        let mut slot: i32 = -1;
        let caught9: Result<()> = (|| -> Result<()> {
            slot = text::parse_int(&slot_str)?;
            Ok(())
        })();
        if let Err(ignored) = caught9 {
            if ignored.is(Throwable::NumberFormatException) {
            } else {
                return Err(ignored);
            }
        }
        if slot == (-1) {
            player.message(cx, Some("Couldn't parse slot number."))?;
            player.message(
                cx,
                Some("Usage: @mag@::defineslotX [full command]@whi@ where X is the slot # you would like to change."),
            )?;
            player.message(cx, Some("Call @mag@::defineslotX@whi@ with no argument to unset the saved command."))?;
            return Ok(());
        }
        // parse & sanitize command to save
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        let mut command_to_save: String = fastrsc_java::string::trim(&jstr(&new_str)).to_string();
        if command_to_save.starts_with("::") {
            command_to_save = text::substring_from(&command_to_save, 2)?;
        }
        if command_to_save == "" {
            command_to_save = "(unset)".to_string();
        }
        // get old command
        let mut old_saved_command: String = "".to_string();
        if player.get_cache(cx)?.has_key(cx, Some(&format!("savedcommand{}", slot)))? {
            old_saved_command = player.get_cache(cx)?.get_string(cx, &format!("savedcommand{}", slot))?;
        }
        // save new command
        player.get_cache(cx)?.store_str_str(cx, Some(&format!("savedcommand{}", slot)), Some(&command_to_save))?;
        // tell player what happened
        if (!(old_saved_command == "")) && (!(old_saved_command == "(unset)")) {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("Old command removed from slot @mag@{}@whi@: @mag@{}", slot, old_saved_command)),
            )?;
        }
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("New command saved to slot @mag@{}@whi@: @mag@{}", slot, command_to_save)),
        )?;
        Ok(())
    }
    pub fn force_global_message(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        player
            .get_world(cx)?
            .get_server(cx)?
            .get_game_logger(cx)?
            .add_query(cx, StaffLog::new(cx, player, 13, Some(&jstr(&new_str)))?.into())?;
        new_str.insert(0, &format!("{}: @yel@", player.get_staff_name(cx)?))?;
        for player_to_update in player.get_world(cx)?.get_players(cx)?.to_vec() {
            if !player_to_update.is_using_custom_client(cx)? {
                action_sender::send_message(
                    cx,
                    Some(player_to_update),
                    None,
                    Some(MessageType::QUEST),
                    Some(&jstr(&new_str)),
                    player.get_icon(cx)?,
                    None,
                )?;
            } else {
                action_sender::send_message(
                    cx,
                    Some(player_to_update),
                    Some(player),
                    Some(MessageType::GLOBAL_CHAT),
                    Some(&jstr(&new_str)),
                    player.get_icon(cx)?,
                    None,
                )?;
            }
        }
        Ok(())
    }
    pub fn summon_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name]",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if ((!nn(&target_player)?.is_default_user(cx)?)
            && (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?))
            && (player.get_group_id(cx)? > nn(&target_player)?.get_group_id(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not summon a staff member of greater rank.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if nn(&player.get_location(cx)?)?.in_wilderness(cx)? && (!player.is_super_mod(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not summon players into the wilderness.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let original_location: Option<Point> = nn(&target_player)?.summon(cx, player)?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                15,
                Some(&format!(
                    "{} has summoned {} to {} from {}",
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
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!(
                "{}You have summoned {} to {} from {}",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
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
            nn(&target_player)?.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "{}You have been summoned by {}",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                    player.get_staff_name(cx)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn query_player_information(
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let session_play: i64 = nn(&target_player)?.get_session_play(cx)?;
        let time_played: i64 = (if nn(&target_player)?.get_cache(cx)?.has_key(cx, Some("total_played"))? {
            nn(&target_player)?.get_cache(cx)?.get_long(cx, "total_played")?
        } else {
            0
        }) + session_play;
        let time_moved: i64 = player.get_world(cx)?.game_time(cx)? - nn(&target_player)?.get_last_moved(cx)?;
        let time_online: i64 = player.get_world(cx)?.game_time(cx)? - nn(&target_player)?.get_current_login(cx)?;
        let filter: Option<RSCPacketFilter> = player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?;
        let sees_ips: bool = staff_rank::sees_ips(cx, player)?;
        let player_info: Map<String, String> = {
            let made = Map::linked();
            made.put("@gre@Name:@whi@".to_string(), nn(&target_player)?.get_username(cx)?);
            made.put("@gre@Group:@whi@".to_string(), jstr(nn(&target_player)?.get_group_id(cx)?));
            made.put(
                "@gre@Group ID:@whi@".to_string(),
                format!(
                    "{} ({})",
                    jstr(&group::group_names(cx)?.get(&nn(&target_player)?.get_group_id(cx)?)),
                    nn(&target_player)?.get_group_id(cx)?
                ),
            );
            if player.get_config(cx)?.want_fatigue(cx)? {
                made.put("@gre@Fatigue:@whi@".to_string(), jstr((nn(&target_player)?.get_fatigue(cx)? / 1500)));
            }
            made.put(
                "@gre@Busy:@whi@".to_string(),
                if nn(&target_player)?.is_busy(cx)? { "true".to_string() } else { "false".to_string() },
            );
            made.put(
                "@gre@Logged In:@whi@".to_string(),
                if nn(&target_player)?.is_logged_in(cx)? { "true".to_string() } else { "false".to_string() },
            );
            made.put(
                "@gre@Unregistering:@whi@".to_string(),
                if nn(&target_player)?.is_unregistering(cx)? { "true".to_string() } else { "false".to_string() },
            );
            // The IP and last IP for the staff rules' IP rank alone, a deliberate deviation (design §2, D-staff-ips): upstream
            // shows them to every moderator.
            if sees_ips {
                made.put("@gre@IP:@whi@".to_string(), nn(&nn(&target_player)?.get_current_ip(cx)?)?);
                if !(nn(&target_player)?.get_current_ip(cx)?.as_deref() == Some(&nn(&target_player)?.get_last_ip(cx)?))
                {
                    made.put("@gre@Last IP:@whi@".to_string(), nn(&target_player)?.get_last_ip(cx)?);
                }
            }
            made.put(
                "@gre@Last Login:@whi@".to_string(),
                format!("{} days ago", nn(&target_player)?.get_days_since_last_login(cx)?),
            );
            made.put("@gre@Coordinates:@whi@".to_string(), nn(&nn(&target_player)?.get_location(cx)?)?.to_string(cx)?);
            made.put("@gre@Last Moved:@whi@".to_string(), data_conversions::get_date_from_msec(cx, time_moved)?);
            made.put("@gre@Time Logged In:@whi@".to_string(), data_conversions::get_date_from_msec(cx, time_online)?);
            made.put(
                "@gre@Total Time Played:@whi@".to_string(),
                data_conversions::get_date_from_msec(cx, time_played)?,
            );
            made.put(
                "@gre@Connections/s:@whi@".to_string(),
                jstr(nn(&filter)?.get_connections_per_second(cx, nn(&target_player)?.get_current_ip(cx)?.as_deref())?),
            );
            made.put(
                "@gre@Connection Count:@whi@".to_string(),
                jstr(nn(&filter)?.get_connection_count(cx, nn(&target_player)?.get_current_ip(cx)?.as_deref())?),
            );
            made.put(
                "@gre@Login Count:@whi@".to_string(),
                jstr(nn(&filter)?.get_players_count(cx, nn(&target_player)?.get_current_ip(cx)?.as_deref())?),
            );
            made
        };
        if player.get_client_limitations(cx)?.supports_message_box(cx)? {
            let info_string: String =
                stream::map(List::from_vec(player_info.entries()).to_vec(), |entry| -> Result<_> {
                    Ok(format!("{} {} %", entry.0.clone(), entry.1.clone()))
                })?
                .join("");
            //stream each entry, map it to string value
            action_sender::send_box(cx, Some(player), &format!("@lre@Player Information: % %{}", info_string), true)?;
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("@lre@Player Information:"))?;
            let mut count_in_line: i32 = 0;
            let mut message: String = "".to_string();
            let mut entry_string: String;
            for entry in player_info.entries() {
                entry_string = format!("{} {} ; ", entry.0.clone(), entry.1.clone());
                if ((text::length(&message) + text::length(&entry_string)) < 80)
                    && ({
                        count_in_line += 1;
                        count_in_line
                    } < 4)
                {
                    message = format!("{}{}", message.clone(), entry_string);
                } else {
                    player.player_server_message(cx, MessageType::QUEST, Some(&message))?;
                    message = entry_string.clone();
                    count_in_line = 0;
                }
            }
            player.player_server_message(cx, MessageType::QUEST, Some(&message))?;
        }
        Ok(())
    }
    pub async fn query_player_inventory(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut target_offline: bool = false;
        let mut username: Option<String> = None;
        let mut target_player: Option<Player> = None;
        if args.len() > 0 {
            username = args.get(0)?;
            target_player =
                player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, username.as_deref())?)?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (username) (want item ids)",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            username = Some(player.get_username(cx)?);
            target_player = Some(player);
        }
        let show_id: bool = args.len() > 1; // don't care what the second arg is
        if target_player.is_none() {
            target_offline = true;
        }
        let mut inventory: List<Item> = unset();
        if target_offline {
            let caught10: Result<()> = async {
                username = Some(text::replace_all(&nn(&username)?, "\\.", " ")?);
                inventory = nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                    .retrieve_player_inventory(cx, username.as_deref())
                    .await?;
                Ok(())
            }
            .await;
            if let Err(e) = caught10 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Could not find player; invalid name.",
                            jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            // use the online player if they are online, because it will be more up-to-date than the database
            username = Some(nn(&target_player)?.get_username(cx)?); // can fix capitalization easy enough
            inventory = nn(&target_player)?.get_carried_items(cx)?.get_inventory(cx)?.get_items(cx)?;
        }
        let item_strings: List<String> = List::new();
        {
            for inv_item in inventory.to_vec() {
                let item: StringBuilder = StringBuilder::new();
                item.append("@gre@")
                    .append(inv_item.get_amount(cx)?)
                    .append(" @whi@")
                    .append(&nn(&inv_item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
                if show_id {
                    item.append(" @yel@(").append(inv_item.get_catalog_id(cx)?).append(")");
                }
                item_strings.add(jstr(&item));
            }
        }
        action_sender::send_box(
            cx,
            Some(player),
            &format!("@lre@Inventory of {}:%@whi@{}", jstr(&username), item_strings.to_vec().join(", ")),
            true,
        )?;
        Ok(())
    }
    pub async fn query_player_bank(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut target_offline: bool = false;
        let mut username: Option<String> = None;
        let mut target_player: Option<Player> = None;
        if args.len() > 0 {
            username = args.get(0)?;
            target_player =
                player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, username.as_deref())?)?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (username) (want box) (want item ids)",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            username = Some(player.get_username(cx)?);
            target_player = Some(player);
        }
        let show_box: bool = args.len() > 1; // don't care what the second arg is
        let show_id: bool = args.len() > 2; // don't care what the third arg is
        if target_player.is_none() {
            target_offline = true;
        }
        let mut bank: Option<List<Item>> = None;
        if target_offline {
            let caught11: Result<()> = async {
                username = Some(text::replace_all(&nn(&username)?, "\\.", " ")?);
                bank = Some(
                    nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                        .retrieve_player_bank(cx, username.as_deref())
                        .await?,
                );
                Ok(())
            }
            .await;
            if let Err(e) = caught11 {
                if e.is(Throwable::GameDatabaseException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}Could not find player; invalid name.",
                            jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
        } else {
            // use the online player if they are online, because it will be more up-to-date than the database
            username = Some(nn(&target_player)?.get_username(cx)?); // can fix capitalization easy enough
            bank = nn(&nn(&target_player)?.get_bank(cx)?)?.get_items(cx)?;
        }
        if show_box {
            let item_strings: List<String> = List::new();
            {
                for bank_item in nn(&bank)?.to_vec() {
                    let item: StringBuilder = StringBuilder::new();
                    item.append("@gre@")
                        .append(bank_item.get_amount(cx)?)
                        .append(" @whi@")
                        .append(&nn(&bank_item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
                    if show_id {
                        item.append(" @yel@(").append(bank_item.get_catalog_id(cx)?).append(")");
                    }
                    item_strings.add(jstr(&item));
                }
            }
            action_sender::send_box(
                cx,
                Some(player),
                &format!("@lre@Bank of {}:%@whi@{}", jstr(&username), item_strings.to_vec().join(", ")),
                true,
            )?;
        } else {
            // TODO: would be neat to set mode to be able to deposit/withdraw from other player's bank.
            mes(cx, &[format!("@whi@Bank of @lre@{}@whi@ shown.", jstr(&username)).as_str()])?;
            mes(cx, &["@whi@Note that your own inventory items may be shown as well."])?;
            {
                action_sender::show_bank_other(cx, player, bank.clone())?;
            }
        }
        Ok(())
    }
    pub fn send_announcement(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() == 0 {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("Just put all the words you want to say after the \"{}\" command", command)),
            )?;
            return Ok(());
        }
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        player
            .get_world(cx)?
            .get_server(cx)?
            .get_game_logger(cx)?
            .add_query(cx, StaffLog::new(cx, player, 13, Some(&jstr(&new_str)))?.into())?;
        for player_to_update in player.get_world(cx)?.get_players(cx)?.to_vec() {
            if !player_to_update.is_using_custom_client(cx)? {
                action_sender::send_message(
                    cx,
                    Some(player_to_update),
                    None,
                    Some(MessageType::QUEST),
                    Some(&format!("@ran@ANNOUNCEMENT: @cya@{}:@yel@ {}", player.get_staff_name(cx)?, jstr(&new_str))),
                    player.get_icon_authentic(cx)? as i32,
                    None,
                )?;
            } else {
                action_sender::send_message(
                    cx,
                    Some(player_to_update),
                    Some(player),
                    Some(MessageType::GLOBAL_CHAT),
                    Some(&format!("ANNOUNCEMENT: {}:@yel@ {}", player.get_staff_name(cx)?, jstr(&new_str))),
                    player.get_icon(cx)?,
                    None,
                )?;
            }
        }
        Ok(())
    }
    pub fn show_system_message_box(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if args.len() == 0 {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("Just put all the words you want to say after the \"{}\" command", command)),
            )?;
            return Ok(());
        }
        let system_message_prefix: String = "@yel@System message: @whi@".to_string();
        let message: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            message.append(&arg).append(" ");
        }
        player
            .get_world(cx)?
            .get_server(cx)?
            .get_game_logger(cx)?
            .add_query(cx, StaffLog::new(cx, player, 13, Some(&jstr(&message)))?.into())?;
        for player_to_update in player.get_world(cx)?.get_players(cx)?.to_vec() {
            if player_to_update.get_client_limitations(cx)?.supports_message_box(cx)? {
                action_sender::send_box(
                    cx,
                    Some(player_to_update),
                    &format!("{}{}", system_message_prefix, jstr(&message)),
                    false,
                )?;
            } else {
                player_to_update.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!("{}{}", system_message_prefix, jstr(&message))),
                )?;
            }
        }
        player.message(
            cx,
            Some(&format!("{}System message sent", jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()))),
        )?;
        Ok(())
    }
    pub fn kick_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player]",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let target_player: Option<Player> =
            player.get_world(cx)?.get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        if target_player.is_none() {
            // A player online on another world is kicked there: a deliberate deviation (design §2, D-account-target-elsewhere).
            if elsewhere::online(cx, player, args.get(0)?.as_deref())? {
                self.kick_player_elsewhere(cx, player, args.get(0)?)?;
                return Ok(());
            }
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        /* Commented out as it may be useful to kick self/others if the account gets stuck for some reason
        if (targetPlayer == player) {
            player.message(messagePrefix + "You can't kick yourself");
            return;
        }
        if (!targetPlayer.isDefaultUser() && targetPlayer.getUsernameHash() != player.getUsernameHash() && player.getGroupID() >= targetPlayer.getGroupID()) {
            player.message(messagePrefix + "You can not kick a staff member of equal or greater rank.");
            return;
        }
        */
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new_player_i32_player_str(
                cx,
                player,
                6,
                target_player,
                Some(&format!(
                    "{} has been kicked by {}",
                    nn(&target_player)?.get_username(cx)?,
                    player.get_username(cx)?
                )),
            )?
            .into(),
        )?;
        nn(&target_player)?.unregister(
            cx,
            UnregisterForcefulness::FORCED,
            &format!("You have been kicked by {}", player.get_username(cx)?),
        )?;
        let user_hash: Option<String> = args.get(0)?;
        let force_unregister: DelayedEvent = DelayedEvent::new_with(
            cx,
            player.get_world(cx)?,
            None,
            1000,
            "Manual Unregister Player",
            Rc::new(ModeratorAnon1 { outer: self.rc(), user_hash: user_hash.clone() }),
        )?;
        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(cx, Some(force_unregister.into()))?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("{} has been kicked.", nn(&target_player)?.get_username(cx)?)),
        )?;
        Ok(())
    }
    /// {@link #kickPlayer} for a player online on another world (Moderator.java:1032-1068): a kick of the session where it
    /// is held, the staff member's line once it is made, and upstream's not-online line when no world held the session by
    /// then. A deliberate deviation (design §2, D-account-target-elsewhere).
    pub fn kick_player_elsewhere(&self, cx: &Cx, player: Player, name: Option<String>) -> Result<()> {
        let target: Option<BackboneAccount> = elsewhere::account(cx, player, name.as_deref())?;
        let username: Option<String> = if target.is_none() { name.clone() } else { Some(nn(&target)?.username(cx)?) };
        elsewhere::change(
            cx,
            player,
            elsewhere::command(
                cx,
                player,
                username.as_deref(),
                None,
                None,
                list![],
                true,
                "kick",
                None,
                true,
                list![],
            )?,
            {
                let player = player;
                let this = self.rc();
                move |cx: &Cx, o: CharacterStoreChangeOutcome| -> Result<_> {
                    if o.changed(cx)? != CharacterStoreChanged::MADE {
                        player.message(
                            cx,
                            Some(&format!(
                                "{}Invalid name or player is not online",
                                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                            )),
                        )?;
                        return Ok(());
                    }
                    player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                        cx,
                        staff_log::elsewhere(
                            cx,
                            player,
                            6,
                            o,
                            Some(&format!(
                                "{} has been kicked by {}",
                                nn(&o.state(cx)?)?.username(cx)?,
                                player.get_username(cx)?
                            )),
                        )?
                        .into(),
                    )?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!("{} has been kicked.", nn(&o.state(cx)?)?.username(cx)?)),
                    )?;
                    Ok(())
                }
            },
        )?;
        Ok(())
    }
    pub fn query_wilderness_state(&self, cx: &Cx, player: Player) -> Result<()> {
        let mut total_players_in_wilderness: i32 = 0;
        let mut players_in_f2_p_wild: i32 = 0;
        let mut players_in_p2_p_wild: i32 = 0;
        let mut edge_dungeon: i32 = 0;
        for p in player.get_world(cx)?.get_players(cx)?.to_vec() {
            if nn(&p.get_location(cx)?)?.in_wilderness(cx)? {
                total_players_in_wilderness += 1;
            }
            if nn(&p.get_location(cx)?)?.in_free_wild(cx)?
                && (!nn(&p.get_location(cx)?)?.in_bounds(cx, 195, 3206, 234, 3258)?)
            {
                players_in_f2_p_wild += 1;
            }
            if ((nn(&p.get_location(cx)?)?.wilderness_level(cx)? >= 48)
                && (nn(&p.get_location(cx)?)?.wilderness_level(cx)? <= 56))
            {
                players_in_p2_p_wild += 1;
            }
            if nn(&p.get_location(cx)?)?.in_bounds(cx, 195, 3206, 234, 3258)? {
                edge_dungeon += 1;
            }
        }
        action_sender::send_box(
            cx,
            Some(player),
            &format!(
                "There are currently @red@{} @whi@player{} in wilderness % %F2P wilderness(Wild Lvl. 1-48) : @dre@{}@whi@ player{} %P2P wilderness(Wild Lvl. 48-56) : @dre@{}@whi@ player{} %Edge dungeon wilderness(Wild Lvl. 1-9) : @dre@{}@whi@ player{} %",
                total_players_in_wilderness,
                (if total_players_in_wilderness == 1 { "".to_string() } else { "s".to_string() }),
                players_in_f2_p_wild,
                (if players_in_f2_p_wild == 1 { "".to_string() } else { "s".to_string() }),
                players_in_p2_p_wild,
                (if players_in_p2_p_wild == 1 { "".to_string() } else { "s".to_string() }),
                edge_dungeon,
                (if edge_dungeon == 1 { "".to_string() } else { "s".to_string() })
            ),
            false,
        )?;
        Ok(())
    }
    pub fn queue_sleepword(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 2 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] [index] (special)",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut id: i32 = 0;
        let caught12: Result<()> = (|| -> Result<()> {
            id = text::parse_int(&nn(&args.get(1)?)?)?;
            Ok(())
        })();
        if let Err(ex) = caught12 {
            if ex.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [player] [index or name]",
                        jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(ex);
            }
        }
        let mut special: bool = false;
        if args.len() >= 3 {
            if fastrsc_java::string::equals_ignore_case(&nn(&args.get(2)?)?, "true") || (nn(&args.get(2)?)? == "1") {
                special = true;
            }
        }
        if (command == "qss") || (command == "queuesleepwordspecial") {
            special = true;
        }
        if special {
            if !captcha_generator::using_prerendered_sleepwords_special(cx)? {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("Server is not using special prerendered sleepwords."),
                )?;
                return Ok(());
            }
            nn(&target_player)?
                .set_queued_sleepword(cx, Some(captcha_generator::prerendered_sleepwords_special(cx)?.get(id)?))?;
        } else {
            if !captcha_generator::using_prerendered_sleepwords(cx)? {
                player.message(cx, Some("Server is not using prerendered sleepwords."))?;
                return Ok(());
            }
            nn(&target_player)?
                .set_queued_sleepword(cx, Some(captcha_generator::prerendered_sleepwords(cx)?.get(id)?))?;
        }
        nn(&target_player)?.set_queued_sleepword_sender(cx, Some(player))?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!(
                "@whi@{}'s next sleepword will be @cya@{}@whi@ with correct guess: @cya@{}",
                nn(&target_player)?.get_username(cx)?,
                jstr(&nn(&nn(&target_player)?.queued_sleepword(cx)?)?.filename(cx)?),
                jstr(
                    &(if nn(&nn(&target_player)?.queued_sleepword(cx)?)?.know_the_correct_word(cx)? {
                        nn(&nn(&target_player)?.queued_sleepword(cx)?)?.correct_word(cx)?
                    } else {
                        Some("-null-".to_string())
                    })
                )
            )),
        )?;
        Ok(())
    }
    pub fn list_special_sleepwords(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let sb: StringBuilder = StringBuilder::new();
        let mut fn_: Option<String> = None;
        {
            let mut i: i32 = 0;
            while i < captcha_generator::prerendered_sleepwords_special_size(cx)? {
                fn_ = captcha_generator::prerendered_sleepwords_special(cx)?.get(i)?.filename(cx)?;
                if nn(&fn_)?.starts_with("sleep_") {
                    fn_ = Some(text::substring_from(&nn(&fn_)?, text::length("sleep_"))?);
                }
                if nn(&fn_)?.starts_with("!ACCEPTANY!") {
                    fn_ = Some(text::substring_from(&nn(&fn_)?, text::length("!ACCEPTANY!"))?);
                }
                if nn(&fn_)?.ends_with(".png") {
                    fn_ = Some(text::substring(&nn(&fn_)?, 0, text::length(&nn(&fn_)?) - 4)?);
                }
                if nn(&fn_)?.ends_with("__special") {
                    fn_ = Some(text::substring(&nn(&fn_)?, 0, text::length(&nn(&fn_)?) - text::length("__special"))?);
                }
                sb.append(&format!("@mag@{}@whi@ {}%", i, jstr(&fn_)));
                i += 1;
            }
        }
        action_sender::send_box(cx, Some(player), &jstr(&sb), true)?;
        Ok(())
    }
    pub fn force_sleep(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player]",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if nn(&target_player)?.get_config(cx)?.based_map_data(cx)? < 49 {
            // approximately what the map version should be when fatigue was added
            player.message(
                cx,
                Some(&format!(
                    "{}Fatigue is not supported on this server",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        action_sender::send_enter_sleep(cx, target_player)?;
        nn(&target_player)?.start_sleep_event(cx, false)?;
        player.message(
            cx,
            Some(&format!(
                "{} {} was put to sleep. Zzzzzz",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn unban_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name]",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        self.ban_player(cx, player, command.clone(), arr![args.get(0)?, Some("0".to_string()),])?;
        Ok(())
    }
    pub fn ban_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name] [time in minutes, -1 for permanent, 0 to unban]",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let user_to_ban: i64 = data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?;
        let username_to_ban: String = data_conversions::hash_to_username(cx, user_to_ban)?;
        let target_player: Option<Player> = player.get_world(cx)?.get_player(cx, user_to_ban)?;
        if target_player == Some(player) {
            player.message(
                cx,
                Some(&format!(
                    "{}You can't ban or unban yourself",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut time: i32 = 0;
        if args.len() >= 2 {
            let caught13: Result<()> = (|| -> Result<()> {
                time = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(ex) = caught13 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} [name] (time in minutes, -1 for permanent, 0 to unban)",
                            jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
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
        if (time == 0) && (!player.is_mod(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to unban users.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (time == (-1)) && (!player.is_mod(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to permanently ban users.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (time > 10080) && (!player.is_mod(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to ban for more than a week (10,080 minutes).",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if target_player.is_some() {
            // The website's rank test of a sanction's target, shared (SanctionReach.protects).
            if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
                && sanction_reach::protects(cx, player.get_group_id(cx)?, nn(&target_player)?.get_group_id(cx)?)?
            {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You can not ban a staff member of equal or greater rank.",
                        jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
        }
        // A player online on another world takes the online path, the reply once the ban is made: a deliberate deviation (design §2, D-account-target-elsewhere).
        if target_player.is_none() && elsewhere::online(cx, player, Some(&username_to_ban))? {
            elsewhere::ban(cx, player, &username_to_ban, time as i64, {
                let player = player;
                let this = self.rc();
                move |cx: &Cx, reply: String| -> Result<_> {
                    player.message(
                        cx,
                        Some(&format!("{}{}", jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()), reply)),
                    )?;
                    Ok(())
                }
            })?;
            return Ok(());
        }
        player.get_world(cx)?.get_server(cx)?.get_database(cx)?.ban_player(
            cx,
            &username_to_ban,
            player,
            time as i64,
            {
                let player = player;
                let this = self.rc();
                move |cx: &Cx, reply: String| -> Result<_> {
                    player.message(
                        cx,
                        Some(&format!("{}{}", jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()), reply)),
                    )?;
                    Ok(())
                }
            },
        )?;
        Ok(())
    }
    pub fn check_cache(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (name) [cache_key]",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        // The user's mutes and map opt-out are no cache keys, so none is found here: a deliberate deviation (design §2, D-user-flags).
        if !nn(&target_player)?.get_cache(cx)?.has_key(cx, args.get(key_arg)?.as_deref())? {
            player.message(
                cx,
                Some(&format!(
                    "{}{} does not have the cache key {} set",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_username(cx)?,
                    jstr(&args.get(key_arg)?)
                )),
            )?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "{}{} has value {} for cache key {}",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                nn(&nn(&target_player)?.get_cache(cx)?.get_cache_map(cx)?.get(&nn(&args.get(key_arg)?)?))?
                    .to_string(cx)?,
                jstr(&args.get(key_arg)?)
            )),
        )?;
        Ok(())
    }
    pub fn set_fatigue(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [player] (percentage)",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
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
                    "{}You can not fatigue a staff member of equal or greater rank.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut fatigue: i32 = 0;
        let caught14: Result<()> = (|| -> Result<()> {
            fatigue = if args.len() > 1 { text::parse_int(&nn(&args.get(1)?)?)? } else { 100 };
            Ok(())
        })();
        if let Err(e) = caught14 {
            if e.is(Throwable::NumberFormatException) {
                player.message(
                    cx,
                    Some(&format!(
                        "{}{} [player] [amount]",
                        jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                        fastrsc_java::string::to_upper_case(&command)
                    )),
                )?;
                return Ok(());
            } else {
                return Err(e);
            }
        }
        if fatigue < 0 {
            fatigue = 0;
        }
        if fatigue > 100 {
            fatigue = 100;
        }
        nn(&target_player)?.set_fatigue(cx, fatigue * 1500)?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}Your fatigue has been set to {}% by a staff member",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                    (((nn(&target_player)?.get_fatigue(cx)? / 25) * 100) / 1500)
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}{}'s fatigue has been set to {}%",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?,
                ((((nn(&target_player)?.get_fatigue(cx)? / 25) * 100) / 1500) / 4)
            )),
        )?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new_player_i32_player_str(
                cx,
                player,
                12,
                target_player,
                Some(&format!(
                    "{}'s fatigue percentage was set to {}% by {}",
                    nn(&target_player)?.get_username(cx)?,
                    fatigue,
                    player.get_username(cx)?
                )),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn send_appearance_screen(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (nn(&target_player)?.get_total_level(cx)? > 150) && (!player.is_admin(cx)?) {
            player.message(
                cx,
                Some(&format!(
                    "{}You must be an admin to help players over total level 150 change appearance.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!(
                "{}{} has been sent the change appearance screen",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                nn(&target_player)?.get_username(cx)?
            )),
        )?;
        if (nn(&target_player)?.get_username_hash(cx)? != player.get_username_hash(cx)?)
            && (!player.is_invisible_to(cx, target_player.map(Into::into))?)
        {
            nn(&target_player)?.message(
                cx,
                Some(&format!(
                    "{}A staff member has sent you the change appearance screen",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
        }
        nn(&target_player)?.set_changing_appearance(cx, true)?;
        action_sender::send_appearance_screen(cx, target_player)?;
        Ok(())
    }
    pub fn summon_all_players(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        let mut players_online: i32 = 0;
        for online_players in player.get_world(cx)?.get_players(cx)?.to_vec() {
            players_online += 1;
        }
        if players_online > player.get_config(cx)?.summon_all_player_limit(cx)? {
            player.message(cx, Some("There's actually a lot of people online."))?;
            player.message(cx, Some("Probably you should not summon everyone."))?;
            return Ok(());
        }
        if args.len() == 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} (width) (height)",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        if args.len() == 0 {
            for player_to_summon in player.get_world(cx)?.get_players(cx)?.to_vec().into_iter().map(Some) {
                if player_to_summon.is_none() {
                    continue;
                }
                if (!nn(&player_to_summon)?.is_default_user(cx)?) && (!nn(&player_to_summon)?.is_player_mod(cx)?) {
                    continue;
                }
                nn(&player_to_summon)?.summon(cx, player)?;
                nn(&player_to_summon)?.message(
                    cx,
                    Some(&format!(
                        "{}You have been summoned by {}",
                        jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                        player.get_staff_name(cx)?
                    )),
                )?;
            }
        } else if args.len() >= 2 {
            let mut width: i32 = 0;
            let mut height: i32 = 0;
            let caught15: Result<()> = (|| -> Result<()> {
                width = text::parse_int(&nn(&args.get(0)?)?)?;
                height = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            })();
            if let Err(e) = caught15 {
                if e.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}{} (width) (height)",
                            jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
                            fastrsc_java::string::to_upper_case(&command)
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(e);
                }
            }
            let rand: Option<Random> = data_conversions::get_random(cx)?;
            for player_to_summon in player.get_world(cx)?.get_players(cx)?.to_vec() {
                if player_to_summon != player {
                    let mut x: i32 = nn(&rand)?.next_int_i32(cx, width)?;
                    let mut y: i32 = nn(&rand)?.next_int_i32(cx, height)?;
                    let x_modifier: bool = nn(&rand)?.next_int_i32(cx, 2)? == 0;
                    let y_modifier: bool = nn(&rand)?.next_int_i32(cx, 2)? == 0;
                    if x_modifier {
                        x = -x;
                    }
                    if y_modifier {
                        y = -y;
                    }
                    let summon_location: Point = Point::new(cx, x, y)?;
                    player_to_summon.summon_point(cx, Some(summon_location))?;
                    player_to_summon.message(
                        cx,
                        Some(&format!(
                            "{}You have been summoned by {}",
                            jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                            player.get_staff_name(cx)?
                        )),
                    )?;
                }
            }
        }
        player.message(
            cx,
            Some(&format!(
                "{}You have summoned all players to {}",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                match player.get_location(cx)? {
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
                    "{} has summoned all players to {}",
                    player.get_username(cx)?,
                    match player.get_location(cx)? {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    }
                )),
            )?
            .into(),
        )?;
        Ok(())
    }
    pub fn return_all_players(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        for player_to_summon in player.get_world(cx)?.get_players(cx)?.to_vec().into_iter().map(Some) {
            if player_to_summon.is_none() {
                continue;
            }
            if (!nn(&player_to_summon)?.is_default_user(cx)?) && (!nn(&player_to_summon)?.is_player_mod(cx)?) {
                continue;
            }
            nn(&player_to_summon)?.return_from_summon(cx)?;
            nn(&player_to_summon)?.message(
                cx,
                Some(&format!(
                    "{}You have been returned by {}",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                    player.get_staff_name(cx)?
                )),
            )?;
        }
        player.message(
            cx,
            Some(&format!(
                "{}All players who have been summoned were returned",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
            )),
        )?;
        Ok(())
    }
    pub fn jail_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if args.len() != 1 {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [name]",
                    jstr(&cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get()),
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if nn(&target_player)?.is_jailed(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not jail a player who has already been jailed.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if nn(&target_player)?.has_elevated_priveledges(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not jail a staff member.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let original_location: Option<Point> = nn(&target_player)?.jail(cx)?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                5,
                Some(&format!(
                    "{} has summoned {} to {} from {}",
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
                "{}You have jailed {} to {} from {}",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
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
                    "{}You have been jailed to {} from {} by {}",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                    match nn(&target_player)?.get_location(cx)? {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    },
                    match original_location {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    },
                    player.get_staff_name(cx)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn release_player(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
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
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if nn(&target_player)?.has_elevated_priveledges(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You can not release a staff member.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if !nn(&target_player)?.is_jailed(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}{} has not been jailed.",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                    nn(&target_player)?.get_username(cx)?
                )),
            )?;
            return Ok(());
        }
        let original_location: Option<Point> = nn(&target_player)?.release_from_jail(cx)?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            StaffLog::new(
                cx,
                player,
                5,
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
                "{}You have released {} from jail to {} from {}",
                jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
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
                    "{}You have been released from jail to {} from {} by {}",
                    jstr(&cx.statics::<ModeratorStatics>()?.message_prefix.get()),
                    match nn(&target_player)?.get_location(cx)? {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    },
                    match original_location {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    },
                    player.get_staff_name(cx)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn reload_ssl_cert(&self, cx: &Cx, player: Player) -> Result<()> {
        if !player.get_config(cx)?.want_feature_websockets(cx)? {
            player.message(cx, Some("Websockets are currently not listening...!"))?;
            return Ok(());
        }
        if fastrsc_java::string::trim(&nn(&player.get_config(cx)?.ssl_server_cert_path(cx)?)?).to_string().is_empty()
            && fastrsc_java::string::trim(&nn(&player.get_config(cx)?.ssl_server_key_path(cx)?)?).to_string().is_empty()
        {
            player.message(
                cx,
                Some("Websocket certificate & private key file paths are not configured in connections.conf"),
            )?;
            return Ok(());
        }
        if fastrsc_java::string::trim(&nn(&player.get_config(cx)?.ssl_server_cert_path(cx)?)?).to_string().is_empty() {
            player.message(cx, Some("Websocket certificate file path is not configured in connections.conf"))?;
            return Ok(());
        }
        if fastrsc_java::string::trim(&nn(&player.get_config(cx)?.ssl_server_key_path(cx)?)?).to_string().is_empty() {
            player.message(cx, Some("Websocket private key file path is not configured in connections.conf"))?;
            return Ok(());
        }
        if !File::new(
            cx,
            &fastrsc_java::string::trim(&nn(&player.get_config(cx)?.ssl_server_cert_path(cx)?)?).to_string(),
        )?
        .exists(cx)?
        {
            player.message(
                cx,
                Some(&format!(
                    "Websocket certificate file does not exist at {}",
                    jstr(&player.get_config(cx)?.ssl_server_cert_path(cx)?)
                )),
            )?;
            return Ok(());
        }
        if !File::new(
            cx,
            &fastrsc_java::string::trim(&nn(&player.get_config(cx)?.ssl_server_key_path(cx)?)?).to_string(),
        )?
        .exists(cx)?
        {
            player.message(
                cx,
                Some(&format!(
                    "Websocket private key file does not exist at {}",
                    jstr(&player.get_config(cx)?.ssl_server_key_path(cx)?)
                )),
            )?;
            return Ok(());
        }
        let caught16: Result<()> = (|| -> Result<()> {
            player.get_world(cx)?.get_server(cx)?.refresh_websocket_ssl_context(cx, player)?;
            Ok(())
        })();
        if let Err(cert_expired_ex) = caught16 {
            if cert_expired_ex.is(Throwable::CertificateExpiredException) {
                player.message(cx, Some("New certificate is expired...! Make sure you've replaced it."))?;
            } else if cert_expired_ex.is(Throwable::CertificateNotYetValidException) {
                let cert_not_yet_valid_ex = cert_expired_ex.clone();
                player.message(cx, Some("New certificate is not yet valid...! Unable to use."))?;
            } else if cert_expired_ex.is(Throwable::SSLException) || cert_expired_ex.is(Throwable::CertificateException)
            {
                let sslex = cert_expired_ex.clone();
                player.message(cx, Some("New certificate could not be parsed as a valid X.509 certificate file."))?;
            } else if cert_expired_ex.is(Throwable::Exception) {
                let ex = cert_expired_ex.clone();
                player.message(cx, Some("Generic error occurred while reloading websocket sslcontext."))?;
                player.message(
                    cx,
                    Some(&format!("Cert path: {}", jstr(&player.get_config(cx)?.ssl_server_cert_path(cx)?))),
                )?;
                player.message(
                    cx,
                    Some(&format!("Key path: {}", jstr(&player.get_config(cx)?.ssl_server_key_path(cx)?))),
                )?;
                player.message(cx, Some("Check server logs for more information."))?;
            } else {
                return Err(cert_expired_ex);
            }
        }
        Ok(())
    }
}
impl CommandTrigger for Moderator {
    fn block_command(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<bool> {
        // A sanction or word list command asks the staff rules' capability, the website's, in place of the plugin's test: a deliberate deviation (design §2, D-staff-rules-in-game).
        return Ok(staff_rank::reaches(cx, player, "Moderator", &command, args.clone(), player.is_mod(cx)?)?);
    }
    fn on_command<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if cx.statics::<ModeratorStatics>()?.message_prefix.get().is_none() {
                cx.statics::<ModeratorStatics>()?.message_prefix.set(nn(&config(cx)?)?.message_prefix(cx)?);
            }
            if cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.get().is_none() {
                cx.statics::<ModeratorStatics>()?.bad_syntax_prefix.set(nn(&config(cx)?)?.bad_syntax_prefix(cx)?);
            }
            if fastrsc_java::string::equals_ignore_case(&command, "say") {
                // SAY is not configged out for mods.
                self.force_global_message(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "summon") {
                self.summon_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "info")
                || fastrsc_java::string::equals_ignore_case(&command, "about")
            {
                self.query_player_information(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "inventory") {
                self.query_player_inventory(cx, player, command.clone(), args.clone()).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "bank") {
                self.query_player_bank(cx, player, command.clone(), args.clone()).await?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "announcement")
                || fastrsc_java::string::equals_ignore_case(&command, "announce"))
                || fastrsc_java::string::equals_ignore_case(&command, "anouncement"))
                || fastrsc_java::string::equals_ignore_case(&command, "anounce")
            {
                self.send_announcement(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "systemmessage")
                || fastrsc_java::string::equals_ignore_case(&command, "sysmes")
            {
                self.show_system_message_box(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "kick") {
                self.kick_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "stayin") {
                player.toggle_deny_all_logout_requests(cx)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "wilderness") {
                self.query_wilderness_state(cx, player)?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "queuesleepword")
                || fastrsc_java::string::equals_ignore_case(&command, "qs"))
                || fastrsc_java::string::equals_ignore_case(&command, "queuesleepwordspecial"))
                || fastrsc_java::string::equals_ignore_case(&command, "qss")
            {
                self.queue_sleepword(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "qssls")
                || fastrsc_java::string::equals_ignore_case(&command, "lsqss"))
                || fastrsc_java::string::equals_ignore_case(&command, "listspecialsleepwords")
            {
                self.list_special_sleepwords(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "forcesleep") {
                self.force_sleep(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::to_lower_case(&command).starts_with("defineslot") {
                self.define_slot(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::to_lower_case(&command).starts_with("tpnpc") {
                self.tp_npc(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "ban") {
                self.ban_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "unban") {
                self.unban_player(cx, player, command.clone(), args.clone())?;
            } else if (((((fastrsc_java::string::equals_ignore_case(&command, "renameplayer")
                || fastrsc_java::string::equals_ignore_case(&command, "rename"))
                || fastrsc_java::string::equals_ignore_case(&command, "rp"))
                || fastrsc_java::string::equals_ignore_case(&command, "rn"))
                || fastrsc_java::string::equals_ignore_case(&command, "ren"))
                || fastrsc_java::string::equals_ignore_case(&command, "renameuser"))
                || fastrsc_java::string::equals_ignore_case(&command, "renamechar")
            {
                Moderator::rename_player(cx, player, command.clone(), args.clone(), false).await?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "offensivename")
                || fastrsc_java::string::equals_ignore_case(&command, "inappropriatename"))
                || fastrsc_java::string::equals_ignore_case(&command, "badname")
            {
                Moderator::bad_name(cx, player, command.clone(), args.clone()).await?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "releasename")
                || fastrsc_java::string::equals_ignore_case(&command, "freeusername"))
                || fastrsc_java::string::equals_ignore_case(&command, "freename")
            {
                Moderator::free_name(cx, player, command.clone(), args.clone()).await?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "quest")
                || fastrsc_java::string::equals_ignore_case(&command, "getquest"))
                || fastrsc_java::string::equals_ignore_case(&command, "checkquest")
            {
                self.check_quest(cx, player, command.clone(), args.clone())?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "getcache")
                || fastrsc_java::string::equals_ignore_case(&command, "gcache"))
                || fastrsc_java::string::equals_ignore_case(&command, "checkcache")
            {
                self.check_cache(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "fatigue") {
                self.set_fatigue(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "removeFormerName") {
                Moderator::remove_former_name(cx, player, command.clone(), args.clone()).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "appearance")
                || fastrsc_java::string::equals_ignore_case(&command, "changeappearance")
            {
                self.send_appearance_screen(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "summonall") {
                self.summon_all_players(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "returnall") {
                self.return_all_players(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "jail") {
                self.jail_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "release") {
                self.release_player(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "addbadword") {
                self.add_badword(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "removebadword") {
                self.remove_badword(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "addgoodword") {
                self.add_goodword(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "removegoodword") {
                self.remove_goodword(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "syncgoodwordsbadwords")
                || fastrsc_java::string::equals_ignore_case(&command, "sgb")
            {
                self.reload_goodword_badwords(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "addalertword") {
                self.add_alertword(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "removealertword") {
                self.remove_alertword(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "togglespacefiltering") {
                self.toggle_space_filtering(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "gettutorial") {
                self.get_tutorial(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "toggletutorial") {
                self.toggle_tutorial(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "babymode") {
                self.set_baby_mode_level_threshold(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "reloadsslcert")
                || fastrsc_java::string::equals_ignore_case(&command, "refreshsslcert")
            {
                self.reload_ssl_cert(cx, player)?;
            }
            Ok(())
        })
    }
}
pub struct ModeratorAnon1 {
    outer: Rc<Moderator>,
    user_hash: Option<String>,
}
impl DelayedEventHooks for ModeratorAnon1 {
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
        "fastrsc.content.plugins.authentic.commands.Moderator$2"
    }
}
