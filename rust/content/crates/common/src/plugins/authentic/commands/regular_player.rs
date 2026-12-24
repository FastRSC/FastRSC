// Translated from fastrsc/content/plugins/authentic/commands/RegularPlayer.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::free::shield_of_arrav::ShieldOfArrav;
use crate::plugins::custom::minigames::combat_odyssey::CombatOdyssey;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::content::clan::clan_invite;
use fastrsc_content_api::api::content::party::party_rank::PartyRank;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::chat_log::ChatLog;
use fastrsc_content_api::api::event::custom::holiday_drop_event::HolidayDropEvent;
use fastrsc_content_api::api::event::rsc::game_tick_event::GameTickEvent;
use fastrsc_content_api::api::external::npc_def::NPCDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::group;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::player::player_settings::BlockingMode;
use fastrsc_content_api::api::model::global_message::GlobalMessage;
use fastrsc_content_api::api::model::snapshot::chatlog::Chatlog;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::triggers::command_trigger::CommandTrigger;
use fastrsc_content_api::api::util::languages::preferred_language::PreferredLanguage;
use fastrsc_content_api::api::util::message_filter;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::java::util::date::Date;
use fastrsc_content_api::ext::java::util::random::Random;
use fastrsc_content_api::ext::org::apache::commons::lang::string_utils;
use fastrsc_content_api::ext::org::apache::commons::lang::word_utils;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

/// The static fields of `RegularPlayer` that are no constants, one set per world.
pub struct RegularPlayerStatics {
    pub logger: Field<Logger>,
    pub message_prefix: Field<Option<String>>,
    pub bad_syntax_prefix: Field<Option<String>>,
}
impl Statics for RegularPlayerStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"RegularPlayer".to_string())?;
        #[allow(unused_mut)]
        let mut st_message_prefix: Option<String> = None;
        #[allow(unused_mut)]
        let mut st_bad_syntax_prefix: Option<String> = None;
        Ok(RegularPlayerStatics {
            logger: Field::new(st_logger),
            message_prefix: Field::new(st_message_prefix),
            bad_syntax_prefix: Field::new(st_bad_syntax_prefix),
        })
    }
}
pub struct RegularPlayer {
    me: Weak<RegularPlayer>,
}
impl RegularPlayer {
    pub const PAGE_ZERO_COMMANDS: &'static [&'static str] = &[
        "@yel@Commands available: %",
        "@lre@Type :: before you enter your command, see the list below. %",
        " %",
        "@whi@::gameinfo - shows player and server information %",
        "@whi@::online - shows players currently online %",
        "@whi@::uniqueonline - shows number of unique IPs logged in %",
        "@whi@::onlinelist - shows players currently online in a list %",
        "@whi@::g <message> - to talk in @gr1@general @whi@global chat channel %",
        "@whi@::pk <message> - to talk in @or1@pking @whi@global chat channel %",
        "@whi@::c <message> - talk in clan chat %",
        "@whi@::p <message> - talk in party chat %",
        "@whi@::gang - shows if you are 'Phoenix' or 'Black arm' gang %",
        "@whi@::wilderness - shows the wilderness activity %",
        "@whi@::event - to enter an ongoing server event %",
        "@whi@::kills - shows kill counts of npcs %",
        "@whi@::qoloptout - opts you out of Quality of Life features %",
        "@whi@::certoptout - opts you out of the traditional 'cert' system %",
    ];
    pub const PAGE_ONE_COMMANDS: &'static [&'static str] = &[
        "@yel@Commands available: %",
        "@lre@Type :: before you enter your command, see the list below. %",
        " %",
        "@whi@::time - shows the current server time %",
        "@whi@::toggleglobalchat - toggle blocking Global$ messages %",
        "@whi@::toggleblockchat - toggle blocking all chat messages %",
        "@whi@::toggleblockprivate - toggle block all private messages %",
        "@whi@::toggleblocktrade - toggle blocking all trade requests %",
        "@whi@::toggleblockduel - toggle blocking all duel requests %",
        "@whi@::groups - shows available ranks on the server %",
        "@whi@::togglereceipts - toggle showing shop receipts %",
    ];
    pub fn new(cx: &Cx) -> Result<Rc<RegularPlayer>> {
        Ok(Rc::new_cyclic(|me| RegularPlayer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RegularPlayer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// The user's {@code map_hidden}: written to the user at the next tick boundary, on every world, and read by the world
    /// feed with the player's next sample.
    pub fn set_map_hidden(&self, cx: &Cx, player: Player, hidden: bool) -> Result<()> {
        player.set_map_hidden(cx, hidden)?;
        if hidden {
            player.player_server_message(cx, MessageType::QUEST, Some("You are now hidden from the world map."))?;
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You are now shown on the world map."))?;
        }
        Ok(())
    }
    pub fn global_chat_info(&self, cx: &Cx, player: Player) -> Result<()> {
        if (!nn(&config(cx)?)?.want_global_chat(cx)?) && (!nn(&config(cx)?)?.want_global_friend(cx)?) {
            player.message(cx, Some("Global chat is disabled on this world."))?;
            return Ok(());
        }
        let global_chat_info: StringBuilder = StringBuilder::new();
        global_chat_info.append("@yel@Global Chat %");
        global_chat_info.append(
            "@whi@Global Chat allows anyone participating to broadcast a message to everyone else on the server. % %",
        );
        if nn(&config(cx)?)?.want_global_friend(cx)? {
            global_chat_info.append("@whi@It is possible to opt-out of this feature by removing the @cya@Global@whi@ friend from your friends list, and to opt back in by adding @cya@Global@whi@ to your friends list. % %");
        }
        if nn(&config(cx)?)?.global_message_reading_total_level_req(cx)? > 0 {
            global_chat_info.append(&format!(
                "@whi@To read global chat, players must reach a skill total of at least {}. ",
                nn(&config(cx)?)?.global_message_reading_total_level_req(cx)?
            ));
        }
        if nn(&config(cx)?)?.global_message_total_level_req(cx)? > 0 {
            global_chat_info.append(&format!(
                "@whi@To send a message to global chat, players must reach a skill total of at least {}. ",
                nn(&config(cx)?)?.global_message_total_level_req(cx)?
            ));
        }
        if (nn(&config(cx)?)?.global_message_reading_total_level_req(cx)? > 0)
            || (nn(&config(cx)?)?.global_message_total_level_req(cx)? > 0)
        {
            global_chat_info.append(&format!("@whi@Your skill total is currently {}, ", player.get_total_level(cx)?));
            if player.get_total_level(cx)? >= nn(&config(cx)?)?.global_message_total_level_req(cx)? {
                global_chat_info.append("so you meet the requirements to both send & receive messages.");
            } else if player.get_total_level(cx)? >= nn(&config(cx)?)?.global_message_reading_total_level_req(cx)? {
                global_chat_info
                    .append("so you can @yel@see@whi@ global chat messages, but can't yet @yel@send@whi@ them.");
            } else {
                global_chat_info.append("so you aren't yet able to participate in global chat.");
            }
            global_chat_info.append(" % %");
        }
        global_chat_info.append("@whi@If you are muted, ");
        if player.is_muted(cx)? || player.is_global_muted(cx)? {
            global_chat_info.append("@red@(which you @dre@are@red@)@whi@");
        }
        global_chat_info.append("you will no longer be able to participate in global chat.");
        if nn(&config(cx)?)?.want_global_rules_agreement(cx)? {
            global_chat_info.append(" Make sure to read the rules by typing @cya@::globalrules@whi@ at any time. % %");
        }
        global_chat_info.append("Also, it is possible to change where global chat messages appear with the @cya@::gq@whi@ or @cya@::gp@whi@ commands. % %");
        global_chat_info.append("You can send a global chat message by sending a private message to @cya@Global$@whi@ or by typing @cya@::g@whi@ with your message.");
        if player.get_client_limitations(cx)?.supports_message_box(cx)? {
            action_sender::send_box(cx, Some(player), &jstr(&global_chat_info), true)?;
        } else {
            for info in text::split(&jstr(&global_chat_info), " %")?.to_vec() {
                self.no_message_box_print_line(cx, player, info.clone())?;
            }
        }
        Ok(())
    }
    pub fn rename_self(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if player.is_mod(cx)? {
            return Ok(());
        }
        // Not yet implemented
        player.message(cx, Some("Not yet implemented to rename self."))?;
        player.message(
            cx,
            Some("Message a moderator in game, on Discord, or through the forums, to request a name change."),
        )?;
        Ok(())
    }
    pub fn bank_pin_opt_in(&self, cx: &Cx, player: Player) -> Result<()> {
        if (!nn(&config(cx)?)?.want_bank_pins(cx)?) && (!nn(&config(cx)?)?.tolerate_bank_pins(cx)?) {
            return Ok(());
        }
        if nn(&config(cx)?)?.tolerate_bank_pins(cx)? {
            if player.get_bank_pin_opt_in(cx)? {
                player.player_server_message(cx, MessageType::QUEST, Some("You already have opted into bank pins!"))?;
            } else {
                player.get_cache(cx)?.store(cx, Some("bankpin_optin"), true)?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You have successfully opted into bank pins!"),
                )?;
            }
            player.player_server_message(cx, MessageType::QUEST, Some("Talk to a banker to get started."))?;
        } else if nn(&config(cx)?)?.want_bank_pins(cx)? {
            if player.get_bank_pin_opt_out(cx)? {
                player.get_cache(cx)?.remove(cx, Some("bankpin_optout"))?;
                if !player.get_bank_pin_opt_out(cx)? {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You can now talk to the banker about bank pins again!"),
                    )?;
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Something went wrong opting-in to bankpins."),
                    )?;
                    player.player_server_message(cx, MessageType::QUEST, Some("Please try opting-in again."))?;
                }
            } else {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("This server has bank pins enabled by default."),
                )?;
                player.player_server_message(cx, MessageType::QUEST, Some("Talk to a banker to get started."))?;
            }
        }
        Ok(())
    }
    pub fn bank_pin_opt_out(&self, cx: &Cx, player: Player) -> Result<()> {
        if (!nn(&config(cx)?)?.want_bank_pins(cx)?) && (!nn(&config(cx)?)?.tolerate_bank_pins(cx)?) {
            return Ok(());
        }
        if player.get_cache(cx)?.has_key(cx, Some("bank_pin"))? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You must first remove your bank pin to do that!"),
            )?;
            return Ok(());
        }
        if nn(&config(cx)?)?.tolerate_bank_pins(cx)? {
            if !player.get_cache(cx)?.has_key(cx, Some("bankpin_optin"))? {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You are already opted out of bank pins!"),
                )?;
                return Ok(());
            }
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You have successfully opted out of bank pins!"),
            )?;
            player.get_cache(cx)?.remove(cx, Some("bankpin_optin"))?;
        } else if nn(&config(cx)?)?.want_bank_pins(cx)? {
            if player.get_cache(cx)?.has_key(cx, Some("bankpin_optout"))? {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You are already opted out of bank pins!"),
                )?;
                return Ok(());
            }
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You have successfully opted out of bank pins!"),
            )?;
            player.get_cache(cx)?.store_str_i64(cx, Some("bankpin_optout"), 3)?;
        }
        Ok(())
    }
    pub fn toggle_npc_kc_messages(&self, cx: &Cx, player: Player) -> Result<()> {
        if nn(&config(cx)?)?.npc_kill_messages(cx)? {
            if player.get_cache(cx)?.has_key(cx, Some("npc_kc_messages"))? {
                let current_value: bool = player.get_cache(cx)?.get_boolean(cx, Some("npc_kc_messages"))?;
                player.get_cache(cx)?.store(cx, Some("npc_kc_messages"), !current_value)?;
                if current_value {
                    // Switching them off
                    player.message(
                        cx,
                        Some(&format!(
                            "{}You have turned @red@off @whi@NPC kill count messages",
                            jstr(&nn(&config(cx)?)?.message_prefix(cx)?)
                        )),
                    )?;
                } else {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}You have turned @gre@on @whi@NPC kill count messages",
                            jstr(&nn(&config(cx)?)?.message_prefix(cx)?)
                        )),
                    )?;
                }
            } else {
                player.get_cache(cx)?.store(cx, Some("npc_kc_messages"), true)?;
                player.message(
                    cx,
                    Some(&format!(
                        "{}You have turned @gre@on @whi@NPC kill count messages",
                        jstr(&nn(&config(cx)?)?.message_prefix(cx)?)
                    )),
                )?;
            }
        }
        Ok(())
    }
    pub fn accept_global_chat_rules(&self, cx: &Cx, player: Player) -> Result<()> {
        if (!nn(&config(cx)?)?.want_global_chat(cx)?) && (!nn(&config(cx)?)?.want_global_friend(cx)?) {
            return Ok(());
        }
        if !nn(&config(cx)?)?.want_global_rules_agreement(cx)? {
            return Ok(());
        }
        if player.get_cache(cx)?.has_key(cx, Some("accepted_global_rules"))? {
            player.message(
                cx,
                Some(&format!(
                    "{}You have already agreed to the global chat rules",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            if nn(&config(cx)?)?.want_global_friend(cx)? {
                player.message(cx, Some("You can use ::g or the Global$ friend to speak in global chat"))?;
            } else {
                player.message(cx, Some("You can use ::g to speak in global chat"))?;
            }
            player.message(
                cx,
                Some(
                    "If you wish to view the global chat rules again, you can use the @cya@::globalrules @whi@command",
                ),
            )?;
        } else {
            player.get_cache(cx)?.store(cx, Some("accepted_global_rules"), true)?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("Thank you for agreeing to the Global chat rules!"),
            )?;
            if nn(&config(cx)?)?.want_global_friend(cx)? {
                player.message(cx, Some("You can now use ::g or the Global$ friend to speak in global chat"))?;
            } else {
                player.message(cx, Some("You can now use ::g to speak in global chat"))?;
            }
        }
        Ok(())
    }
    pub fn display_global_rules(&self, cx: &Cx, player: Player) -> Result<()> {
        if (!nn(&config(cx)?)?.want_global_chat(cx)?) && (!nn(&config(cx)?)?.want_global_friend(cx)?) {
            return Ok(());
        }
        if !nn(&config(cx)?)?.want_global_rules_agreement(cx)? {
            return Ok(());
        }
        if player.get_client_limitations(cx)?.supports_message_box(cx)? {
            let rules_builder: StringBuilder = StringBuilder::new();
            for rule in nn(&nn(&config(cx)?)?.global_rules(cx)?)?.to_vec() {
                rules_builder.append(&rule);
                rules_builder.append(" %");
            }
            action_sender::send_box(cx, Some(player), &jstr(&rules_builder), true)?;
        } else {
            for rule in nn(&nn(&config(cx)?)?.global_rules(cx)?)?.to_vec() {
                self.no_message_box_print_line(cx, player, rule.clone())?;
            }
        }
        Ok(())
    }
    pub fn no_message_box_print_line(&self, cx: &Cx, player: Player, line: String) -> Result<()> {
        // Skip whitespace-only lines
        if fastrsc_java::string::trim(&line).to_string() == "" {
            return Ok(());
        }
        // We need to keep track of how many characters we've printed to the screen
        let mut char_count: i32 = 0;
        let line_builder: StringBuilder = StringBuilder::new();
        for word in text::split(&line, " ")?.to_vec() {
            // See how many characters will be on the screen if we were to add this word
            // Don't forget to add 1 for the space
            char_count += text::length(&word) + 1;
            // If it will be more than 85, then we will empty the buffer to the screen and move on to the next line
            if char_count >= 85 {
                player.player_server_message(cx, MessageType::QUEST, Some(&jstr(&line_builder)))?;
                char_count = text::length(&word) + 1;
                line_builder.set_length(0)?;
            }
            line_builder.append(&word);
            line_builder.append(" ");
        }
        // If there is anything left afterwards, dump it to the screen
        if line_builder.length() > 0 {
            player.player_server_message(cx, MessageType::QUEST, Some(&jstr(&line_builder)))?;
        }
        Ok(())
    }
    pub fn set_global_output(&self, cx: &Cx, player: Player, quest_or_private: MessageType) -> Result<()> {
        if (!nn(&config(cx)?)?.want_global_chat(cx)?) && (!nn(&config(cx)?)?.want_global_friend(cx)?) {
            return Ok(());
        }
        if quest_or_private == MessageType::QUEST {
            if player.get_cache(cx)?.has_key(cx, Some("private_message_global"))? {
                player.get_cache(cx)?.remove(cx, Some("private_message_global"))?;
                player
                    .message(cx, Some("@cya@Global messages now are received on the @whi@Quest history@cya@ tab."))?;
            } else {
                player.message(
                    cx,
                    Some("@cya@Global messages were already received on the @whi@Quest history@cya@ tab."),
                )?;
                player.message(cx, Some("@cya@Type @whi@::gp@cya@ to change this."))?;
            }
        } else if quest_or_private == MessageType::PRIVATE_RECIEVE {
            if !player.get_cache(cx)?.has_key(cx, Some("private_message_global"))? {
                player.get_cache(cx)?.store(cx, Some("private_message_global"), true)?;
                player
                    .message(cx, Some("@cya@Global messages now are received on the @whi@Private history@cya@ tab."))?;
            } else {
                player.message(
                    cx,
                    Some("@cya@Global messages were already received on the @whi@Private history@cya@ tab."),
                )?;
                player.message(cx, Some("@cya@Type @whi@::gq@cya@ to change this."))?;
            }
        }
        Ok(())
    }
    pub fn set_global_message_color(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if (!nn(&config(cx)?)?.want_global_chat(cx)?) && (!nn(&config(cx)?)?.want_global_friend(cx)?) {
            return Ok(());
        }
        if args.len() >= 1 {
            player.get_cache(cx)?.store_str_str(cx, Some("global_message_color"), args.get(0)?.as_deref())?;
            player
                .message(cx, Some(&format!("@cya@Global message color set to {}This color.", jstr(&args.get(0)?))))?;
        } else {
            if player.get_cache(cx)?.has_key(cx, Some("global_message_color"))? {
                player.get_cache(cx)?.remove(cx, Some("global_message_color"))?;
                player.message(cx, Some("@cya@Global message color reset."))?;
            }
        }
        Ok(())
    }
    pub fn query_max_players_per_ip(&self, cx: &Cx, player: Player) -> Result<()> {
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&text::format(
                "%sMax players per ip: %d",
                &[
                    Arg::Str(cx.statics::<RegularPlayerStatics>()?.message_prefix.get().as_deref().unwrap_or("null")),
                    Arg::Int(player.get_config(cx)?.max_players_per_ip(cx)?),
                ],
            )?),
        )?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&text::format(
                "%sYou have %d player(s) logged in.",
                &[
                    Arg::Str(cx.statics::<RegularPlayerStatics>()?.message_prefix.get().as_deref().unwrap_or("null")),
                    Arg::Int(
                        nn(&player.get_world(cx)?.get_server(cx)?.get_packet_filter(cx)?)?
                            .get_players_count(cx, player.get_current_ip(cx)?.as_deref())?,
                    ),
                ],
            )?),
        )?;
        Ok(())
    }
    pub fn tell_pidless_catching(&self, cx: &Cx, player: Player) -> Result<()> {
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!(
                "@ora@Pidless catching is currently @gre@{}",
                (if player.get_config(cx)?.pidless_catching(cx)? {
                    "Enabled".to_string()
                } else {
                    "Disabled".to_string()
                })
            )),
        )?;
        Ok(())
    }
    pub fn set_language(&self, cx: &Cx, command: String, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if args.len() < 1 {
            self.set_language_bad_syntax(cx, command.clone(), player)?;
            return Ok(());
        }
        let lang: PreferredLanguage = PreferredLanguage::get_by_locale_name(cx, args.get(0)?)?;
        if lang == PreferredLanguage::NONE_SET {
            self.set_language_bad_syntax(cx, command.clone(), player)?;
            return Ok(());
        }
        if player.is_mod(cx)? && (args.len() >= 2) {
            let target_player: Option<Player> = player
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(1)?.as_deref())?)?;
            if target_player.is_none() {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Invalid name or player is not online",
                        jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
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
                        "{}You can not change the language of a staff member of equal or greater rank.",
                        jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            nn(&target_player)?.set_preferred_language(cx, lang)?;
            nn(&target_player)?.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("Your language has been set to {}", lang.get_locale_name().to_string())),
            )?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "{} had their language set to @cya@{}",
                    nn(&target_player)?.get_username(cx)?,
                    lang.get_locale_name().to_string()
                )),
            )?;
        } else {
            player.set_preferred_language(cx, lang)?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("Your language has been set to @cya@{}", lang.get_locale_name().to_string())),
            )?;
        }
        Ok(())
    }
    pub fn set_language_bad_syntax(&self, cx: &Cx, command: String, player: Player) -> Result<()> {
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!(
                "{}{} [language name]",
                jstr(&cx.statics::<RegularPlayerStatics>()?.bad_syntax_prefix.get()),
                fastrsc_java::string::to_upper_case(&command)
            )),
        )?;
        player.player_server_message(cx, MessageType::QUEST, Some("Available language names are:"))?;
        player.player_server_message(cx, MessageType::QUEST, Some("@yel@\"@cya@en_UK_male@yel@\", \"@cya@en_UK_female@yel@\", \"@cya@en_UK_female_no_misgender@yel@\", and \"@cya@en_UK_gender_neutral@yel@\""))?;
        Ok(())
    }
    pub fn get_language(&self, cx: &Cx, command: String, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if player.is_mod(cx)? && (args.len() >= 1) {
            // args[0], the name the test asks for, a deliberate deviation (design §2, U80).
            let target_player: Option<Player> = player
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
            if target_player.is_none() {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Invalid name or player is not online",
                        jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let lang: PreferredLanguage = nn(&target_player)?.get_preferred_language(cx)?;
            if lang == PreferredLanguage::NONE_SET {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "{}has not set any custom language settings.",
                        nn(&target_player)?.get_username(cx)?
                    )),
                )?;
            } else {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "{} has their language set to @cya@{}",
                        nn(&target_player)?.get_username(cx)?,
                        lang.get_locale_name().to_string()
                    )),
                )?;
            }
        } else {
            let lang: PreferredLanguage = player.get_preferred_language(cx)?;
            if lang == PreferredLanguage::NONE_SET {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You have not set any custom language settings."),
                )?;
            } else {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!("Your language set to @cya@{}", lang.get_locale_name().to_string())),
                )?;
            }
        }
        Ok(())
    }
    pub fn query_gang(&self, cx: &Cx, player: Player) -> Result<()> {
        if ShieldOfArrav::is_black_arm_gang(cx, player)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You are a member of the Black Arm Gang",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
        } else if ShieldOfArrav::is_phoenix_gang(cx, player)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You are a member of the Phoenix Gang",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not in a gang - you need to start the shield of arrav quest",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
        }
        Ok(())
    }
    pub fn send_message_clan(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if player.get_clan(cx)?.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not in a clan.",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let mut message: String = "".to_string();
        for arg in args.to_vec().into_iter().flatten() {
            message = format!("{}{} ", message, arg);
        }
        nn(&player.get_clan(cx)?)?.message_chat(
            cx,
            player,
            &format!("@cya@{}:@whi@ {}", player.get_staff_name(cx)?, message),
        )?;
        Ok(())
    }
    pub fn accept_clan_invitation(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_active_clan_invite(cx)?.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}You have not been invited to a clan.",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        nn(&player.get_active_clan_invite(cx)?)?.accept(cx)?;
        player.message(
            cx,
            Some(&format!(
                "{}You have joined clan {}",
                jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                nn(&player.get_clan(cx)?)?.get_clan_name(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn accept_party_invitation(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_active_party_invite(cx)?.is_none() {
            //player.message(messagePrefix + "You have not been invited to a party.");
            return Ok(());
        }
        nn(&player.get_active_party_invite(cx)?)?.accept(cx)?;
        player.message(
            cx,
            Some(&format!(
                "{}You have joined the party",
                jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
            )),
        )?;
        Ok(())
    }
    pub fn send_clan_invitation(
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
                    jstr(&cx.statics::<RegularPlayerStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        let invite_player: i64 = data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?;
        let invited: Option<Player> = player.get_world(cx)?.get_player(cx, invite_player)?;
        // No clan returns, a deliberate deviation (design §2, U17).
        if player.get_clan(cx)?.is_none() {
            return Ok(());
        }
        if !nn(&player.get_clan(cx)?)?.is_allowed(cx, 1, player)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to invite into clan {}",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                    nn(&player.get_clan(cx)?)?.get_clan_name(cx)?
                )),
            )?;
            return Ok(());
        }
        if invited.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}Invalid name or player is not online",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        clan_invite::create_clan_invite(cx, player, invited)?;
        player.message(
            cx,
            Some(&format!(
                "{}{} has been invited into clan {}",
                jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                nn(&invited)?.get_username(cx)?,
                nn(&player.get_clan(cx)?)?.get_clan_name(cx)?
            )),
        )?;
        Ok(())
    }
    pub fn remove_player_from_clan(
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
                    jstr(&cx.statics::<RegularPlayerStatics>()?.bad_syntax_prefix.get()),
                    fastrsc_java::string::to_upper_case(&command)
                )),
            )?;
            return Ok(());
        }
        if player.get_clan(cx)?.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not in a clan.",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        let player_to_kick: String = nn(&args.get(0)?)?.replace("_", " ");
        let kicked_hash: i64 = data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?;
        let kicked: Option<Player> = player.get_world(cx)?.get_player(cx, kicked_hash)?;
        // The kick setting, index 0, a deliberate deviation (design §2, U16), as the clan interface's kick tests it
        // (InterfaceOptionHandler.java:437).
        if !nn(&player.get_clan(cx)?)?.is_allowed(cx, 0, player)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You are not allowed to kick that player.",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if nn(&nn(&player.get_clan(cx)?)?.get_leader(cx)?)?.get_username(cx)? == player_to_kick.as_str() {
            player.message(
                cx,
                Some(&format!(
                    "{}You can't kick the leader.",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        nn(&player.get_clan(cx)?)?.remove_player(cx, &player_to_kick)?;
        player.message(
            cx,
            Some(&format!(
                "{}{} has been kicked from clan {}",
                jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                player_to_kick,
                nn(&player.get_clan(cx)?)?.get_clan_name(cx)?
            )),
        )?;
        if kicked.is_some() {
            nn(&kicked)?.message(
                cx,
                Some(&format!(
                    "{}You have been kicked from clan {}",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                    nn(&player.get_clan(cx)?)?.get_clan_name(cx)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn query_player_info(&self, cx: &Cx, player: Player) -> Result<()> {
        let session_play: i64 = player.get_session_play(cx)?;
        let time_played: i64 = (if player.get_cache(cx)?.has_key(cx, Some("total_played"))? {
            player.get_cache(cx)?.get_long(cx, "total_played")?
        } else {
            0
        }) + session_play;
        let creation_date: i64 = player
            .get_world(cx)?
            .get_server(cx)?
            .get_database(cx)?
            .query_load_player_data_player(cx, player)?
            .creation_date(cx)?
            * 1000;
        if player.get_client_limitations(cx)?.supports_message_box(cx)? {
            action_sender::send_box(
                cx,
                Some(player),
                &format!(
                    "@lre@Player Information: % %@gre@Coordinates:@whi@ {} %@gre@Creation Date:@whi@ {} %@gre@Total Time Played:@whi@ {} %",
                    nn(&player.get_location(cx)?)?.to_string(cx)?,
                    data_conversions::date_format(cx, creation_date)?,
                    data_conversions::get_date_from_msec(cx, time_played)?
                ),
                true,
            )?;
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("@lre@Player Information:"))?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("@gre@Coordinates:@whi@ {}", nn(&player.get_location(cx)?)?.to_string(cx)?)),
            )?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("@gre@Creation Date:@whi@ {}", data_conversions::date_format(cx, creation_date)?)),
            )?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "@gre@Total Time Played:@whi@ {}",
                    data_conversions::get_date_from_msec(cx, time_played)?
                )),
            )?;
        }
        Ok(())
    }
    pub fn query_events(&self, cx: &Cx, player: Player) -> Result<()> {
        if !player.get_world(cx)?.event(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}There is no event running at the moment",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if nn(&player.get_location(cx)?)?.in_wilderness(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}Please move out of wilderness first",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        } else if player.is_jailed(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "{}You can't participate in events while you are jailed.",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
            return Ok(());
        }
        if (player.get_combat_level(cx)? > player.get_world(cx)?.event_combat_max(cx)?)
            || (player.get_combat_level(cx)? < player.get_world(cx)?.event_combat_min(cx)?)
        {
            player.message(
                cx,
                Some(&format!(
                    "{}This event is only for combat level range: {} - {}",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                    player.get_world(cx)?.event_combat_min(cx)?,
                    player.get_world(cx)?.event_combat_max(cx)?
                )),
            )?;
            return Ok(());
        }
        player.teleport(cx, player.get_world(cx)?.event_x(cx)?, player.get_world(cx)?.event_y(cx)?)?;
        Ok(())
    }
    pub fn send_message_global(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if (!nn(&config(cx)?)?.want_global_chat(cx)?) && (!nn(&config(cx)?)?.want_global_friend(cx)?) {
            return Ok(());
        }
        if !player.is_elligible_to_global_chat(cx)? {
            return Ok(());
        }
        let new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        if nn(&config(cx)?)?.want_global_chat(cx)? {
            let mut message: String = message_filter::filter(cx, Some(player), &jstr(&new_str), "global chat")?;
            let channel_prefix: String =
                if command == "g" { "@gr2@[General] ".to_string() } else { "@or1@[PKing] ".to_string() };
            let channel: i32 = if fastrsc_java::string::equals_ignore_case(&command, "g") { 1 } else { 2 };
            for p in player.get_world(cx)?.get_players(cx)?.to_vec() {
                if nn(&p.get_social(cx)?)?.is_ignoring(cx, player.get_username_hash(cx)?)? {
                    continue;
                }
                if (p.get_global_block(cx)? == 3) && (channel == 2) {
                    continue;
                }
                if (p.get_global_block(cx)? == 4) && (channel == 1) {
                    continue;
                }
                if p.get_global_block(cx)? != 2 {
                    let header: String = "".to_string();
                    if !p.is_using_custom_client(cx)? {
                        action_sender::send_message(
                            cx,
                            Some(p),
                            Some(player),
                            Some(MessageType::PRIVATE_RECIEVE),
                            Some(&format!(
                                "{}@whi@{}{}{}: {}{}",
                                channel_prefix,
                                (if player.get_clan(cx)?.is_some() {
                                    format!("@cla@<{}> @whi@", nn(&player.get_clan(cx)?)?.get_clan_tag(cx)?)
                                } else {
                                    "".to_string()
                                }),
                                header,
                                player.get_staff_name(cx)?,
                                (if channel == 1 { "@gr2@".to_string() } else { "@or1@".to_string() }),
                                message
                            )),
                            player.get_icon_authentic(cx)? as i32,
                            None,
                        )?;
                    } else {
                        action_sender::send_message(
                            cx,
                            Some(p),
                            Some(player),
                            Some(MessageType::GLOBAL_CHAT),
                            Some(&format!(
                                "{}@whi@{}{}{}: {}{}",
                                channel_prefix,
                                (if player.get_clan(cx)?.is_some() {
                                    format!("@cla@<{}> @whi@", nn(&player.get_clan(cx)?)?.get_clan_tag(cx)?)
                                } else {
                                    "".to_string()
                                }),
                                header,
                                player.get_staff_name(cx)?,
                                (if channel == 1 { "@gr2@".to_string() } else { "@or1@".to_string() }),
                                message
                            )),
                            player.get_icon(cx)?,
                            None,
                        )?;
                    }
                }
            }
            if fastrsc_java::string::equals_ignore_case(&command, "g") {
                player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                    cx,
                    ChatLog::new(
                        cx,
                        player.get_world(cx)?,
                        &player.get_username(cx)?,
                        &format!("(Global) {}", message),
                    )?
                    .into(),
                )?;
                player.get_world(cx)?.add_entry_to_snapshots(
                    cx,
                    Chatlog::new(cx, &player.get_username(cx)?, &format!("(Global) {}", message))?.into(),
                )?;
            } else {
                player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                    cx,
                    ChatLog::new(
                        cx,
                        player.get_world(cx)?,
                        &player.get_username(cx)?,
                        &format!("(PKing) {}", message),
                    )?
                    .into(),
                )?;
                player.get_world(cx)?.add_entry_to_snapshots(
                    cx,
                    Chatlog::new(cx, &player.get_username(cx)?, &format!("(PKing) {}", message))?.into(),
                )?;
            }
        } else if nn(&config(cx)?)?.want_global_friend(cx)? && fastrsc_java::string::equals_ignore_case(&command, "g") {
            // No text returns, a deliberate deviation (design §2, U17).
            if args.len() == 0 {
                return Ok(());
            }
            let mut message: String = data_conversions::upper_case_all_first(
                cx,
                &data_conversions::strip_bad_characters(cx, &jstr(&new_str))?,
            )?;
            message = message_filter::filter(cx, Some(player), &message, "global chat")?;
            player.get_world(cx)?.add_global_message(cx, GlobalMessage::new(cx, player, &message)?)?;
            player.get_world(cx)?.add_entry_to_snapshots(
                cx,
                Chatlog::new(cx, &player.get_username(cx)?, &format!("(Global) {}", jstr(&new_str)))?.into(),
            )?;
        }
        Ok(())
    }
    pub fn send_message_party(
        &self,
        cx: &Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> Result<()> {
        if player.is_muted(cx)? {
            if !player.is_shadow_muted(cx)? {
                player.message(
                    cx,
                    Some(&format!(
                        "{}You are {} muted, you cannot send messages",
                        jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                        (if player.get_mute_expires(cx)? == ((-1) as i64) {
                            "permanently".to_string()
                        } else {
                            "temporarily".to_string()
                        })
                    )),
                )?;
                if player.get_mute_expires(cx)? != ((-1) as i64) {
                    player.message(
                        cx,
                        Some(&format!("Your mute will expire in {} minutes.", player.get_minutes_mute_left(cx)?)),
                    )?;
                }
            }
            return Ok(());
        }
        if player.is_global_muted(cx)? && (command == "g") {
            let global_mute_delay: i64 = player.get_global_mute_expires(cx)?;
            player.message(
                cx,
                Some(&format!(
                    "{}You are {} from the ::g chat.",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                    (if global_mute_delay == ((-1) as i64) {
                        "permanently muted".to_string()
                    } else {
                        format!(
                            "temporary muted for {} minutes",
                            (((global_mute_delay - player.get_world(cx)?.wall_time(cx)?) / 1000) / 60) as i32
                        )
                    })
                )),
            )?;
            return Ok(());
        }
        let mut say_delay: i64 = 0;
        if player.get_cache(cx)?.has_key(cx, Some("say_delay"))? {
            say_delay = player.get_cache(cx)?.get_long(cx, "say_delay")?;
        }
        let mut wait_time: i64 = (nn(&config(cx)?)?.game_tick(cx)? * 2) as i64;
        if player.is_player_mod(cx)? {
            wait_time = 0;
        }
        if (player.get_world(cx)?.wall_time(cx)? - say_delay) < wait_time {
            player.message(
                cx,
                Some(&format!(
                    "{}You can only use this command every {} seconds",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                    (wait_time / 1000)
                )),
            )?;
            return Ok(());
        }
        if nn(&player.get_location(cx)?)?.on_tutorial_island(cx)? && (!player.is_mod(cx)?) {
            return Ok(());
        }
        if player.get_party(cx)?.is_none() {
            return Ok(());
        }
        player.get_cache(cx)?.store_str_i64(cx, Some("say_delay"), player.get_world(cx)?.wall_time(cx)?)?;
        let mut new_str: StringBuilder = StringBuilder::new();
        for arg in args.to_vec().into_iter().flatten() {
            new_str.append(&arg).append(" ");
        }
        new_str = StringBuilder::from(&jstr(&new_str).replace('~', (' ').encode_utf8(&mut [0; 4])));
        new_str = StringBuilder::from(&jstr(&new_str).replace('@', (' ').encode_utf8(&mut [0; 4])));
        let message: String =
            message_filter::filter(cx, Some(player), &jstr(&new_str), &format!("send party with command {}", command))?;
        let channel_prefix: String = "@whi@[@or1@Party@whi@] ".to_string();
        let channel: i32 = if fastrsc_java::string::equals_ignore_case(&command, "p") { 1 } else { 2 };
        for p in player.get_world(cx)?.get_players(cx)?.to_vec() {
            if nn(&p.get_social(cx)?)?.is_ignoring(cx, player.get_username_hash(cx)?)? {
                continue;
            }
            if p.get_party(cx)? == player.get_party(cx)? {
                action_sender::send_message(
                    cx,
                    Some(p),
                    Some(player),
                    Some(MessageType::CLAN_CHAT),
                    Some(&format!("{}{}: @or1@{}", channel_prefix, player.get_username(cx)?, message)),
                    player.get_icon(cx)?,
                    None,
                )?;
            }
        }
        if fastrsc_java::string::equals_ignore_case(&command, "g") {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                ChatLog::new(cx, player.get_world(cx)?, &player.get_username(cx)?, &format!("(Global) {}", message))?
                    .into(),
            )?;
            player.get_world(cx)?.add_entry_to_snapshots(
                cx,
                Chatlog::new(cx, &player.get_username(cx)?, &format!("(Global) {}", message))?.into(),
            )?;
        } else {
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                ChatLog::new(cx, player.get_world(cx)?, &player.get_username(cx)?, &format!("(PKing) {}", message))?
                    .into(),
            )?;
            player.get_world(cx)?.add_entry_to_snapshots(
                cx,
                Chatlog::new(cx, &player.get_username(cx)?, &format!("(PKing) {}", message))?.into(),
            )?;
        }
        Ok(())
    }
    pub fn query_online_player_count(&self, cx: &Cx, player: Player) -> Result<()> {
        let mut players: i32 = 0;
        for target_player in player.get_world(cx)?.get_players(cx)?.to_vec() {
            let elevated: bool = target_player.has_elevated_priveledges(cx)?;
            if target_player.is_default_user(cx)? && (!elevated) {
                players += 1;
            }
        }
        player.message(
            cx,
            Some(&format!(
                "{}Players Online: {}",
                jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                players
            )),
        )?;
        Ok(())
    }
    pub fn query_unique_online_player_count(&self, cx: &Cx, player: Player) -> Result<()> {
        crate::hand::authentic::commands::regular_player::query_unique_online_player_count(self, cx, player)
    }
    /*
     * The IPs of the players not elevated, each once, gathered in a set.
     */
    // uniqueIps is written by hand, in crate::hand::authentic::commands::regular_player.
    pub fn send_clan_request(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        // No name returns, a deliberate deviation (design §2, U17).
        if args.len() < 1 {
            return Ok(());
        }
        let clan_to_join: String = nn(&args.get(0)?)?.replace("_", " ");
        if nn(&player.get_world(cx)?.get_clan_manager(cx)?)?.get_clan(cx, &clan_to_join)?.is_some() {
            if nn(&nn(&player.get_world(cx)?.get_clan_manager(cx)?)?.get_clan(cx, &clan_to_join)?)?
                .get_allow_search_join(cx)?
                == 0
            {
                clan_invite::create_clan_join_request(
                    cx,
                    nn(&player.get_world(cx)?.get_clan_manager(cx)?)?.get_clan(cx, &clan_to_join)?,
                    player,
                )?;
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}This clan is not accepting join requests",
                        jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                    )),
                )?;
            }
        }
        Ok(())
    }
    pub fn toggle_loot_share(&self, cx: &Cx, player: Player) -> Result<()> {
        // No party returns, a deliberate deviation (design §2, U17).
        if player.get_party(cx)?.is_none() {
            return Ok(());
        }
        if nn(&nn(&player.get_party(cx)?)?.get_player(cx, &player.get_username(cx)?)?)?.get_rank(cx)?
            == PartyRank::LEADER
        {
            for m in nn(&player.get_party(cx)?)?.get_players(cx)?.to_vec() {
                if m.get_share_loot(cx)? > 0 {
                    m.set_share_loot(cx, 0)?;
                    nn(&m.get_player_reference(cx)?)?
                        .message(cx, Some("@whi@[@blu@Party@whi@] - @whi@Loot Sharing has been @red@Disabled"))?;
                    action_sender::send_party(cx, m.get_player_reference(cx)?)?;
                } else {
                    m.set_share_loot(cx, 1)?;
                    action_sender::send_party(cx, m.get_player_reference(cx)?)?;
                    nn(&m.get_player_reference(cx)?)?
                        .message(cx, Some("@whi@[@blu@Party@whi@] - @whi@Loot Sharing has been @gre@Enabled"))?;
                }
            }
        }
        Ok(())
    }
    pub fn toggle_experience_share(&self, cx: &Cx, player: Player) -> Result<()> {
        // No party returns, a deliberate deviation (design §2, U17).
        if player.get_party(cx)?.is_none() {
            return Ok(());
        }
        if nn(&nn(&player.get_party(cx)?)?.get_player(cx, &player.get_username(cx)?)?)?.get_rank(cx)?
            == PartyRank::LEADER
        {
            for m in nn(&player.get_party(cx)?)?.get_players(cx)?.to_vec() {
                if m.get_share_exp(cx)? > 0 {
                    m.set_share_exp(cx, 0)?;
                    nn(&m.get_player_reference(cx)?)?
                        .message(cx, Some("@whi@[@blu@Party@whi@] - @whi@Exp Sharing has been @red@Disabled"))?;
                    action_sender::send_party(cx, m.get_player_reference(cx)?)?;
                } else {
                    m.set_share_exp(cx, 1)?;
                    action_sender::send_party(cx, m.get_player_reference(cx)?)?;
                    nn(&m.get_player_reference(cx)?)?
                        .message(cx, Some("@whi@[@blu@Party@whi@] - @whi@Exp Sharing has been @gre@Enabled"))?;
                }
            }
        }
        Ok(())
    }
    pub fn query_online_players_player_strs_bool(
        cx: &Cx,
        player: Player,
        args: Arr<Option<String>>,
        want_locations: bool,
    ) -> Result<()> {
        if args.len() > 0 {
            if ((fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "all")
                || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "yes"))
                || (nn(&args.get(0)?)? == "1"))
                || fastrsc_java::string::equals_ignore_case(&nn(&args.get(0)?)?, "true")
            {
                RegularPlayer::query_online_players(cx, player, true, want_locations)?;
                return Ok(());
            }
        }
        RegularPlayer::query_online_players(cx, player, false, want_locations)?;
        Ok(())
    }
    pub fn query_online_players(
        cx: &Cx,
        player: Player,
        retro_client_lists_all: bool,
        want_locations: bool,
    ) -> Result<()> {
        let mut online: i32 = 0;
        let players: List<Player> = List::new();
        let locations: List<String> = List::new();
        if player.is_mod(cx)? && want_locations {
            for target_player in player.get_world(cx)?.get_players(cx)?.to_vec() {
                if target_player.get_group_id(cx)? >= player.get_group_id(cx)? {
                    players.add(target_player);
                    locations.add(nn(&target_player.get_location(cx)?)?.return_location_name(cx)?);
                    online += 1;
                }
            }
        } else {
            for target_player in player.get_world(cx)?.get_players(cx)?.to_vec() {
                let privacy: i8 = target_player.get_settings(cx)?.get_privacy_setting(
                    cx,
                    fastrsc_content_api::api::model::entity::player::player_settings::PRIVACY_BLOCK_PRIVATE_MESSAGES,
                    target_player.is_using_custom_client(cx)?,
                )?;
                let mut privacy_allows: bool = false;
                if (privacy as i32) == BlockingMode::None.id(cx)? {
                    privacy_allows = true;
                } else if ((privacy as i32) == BlockingMode::NonFriends.id(cx)?)
                    && nn(&target_player.get_social(cx)?)?.is_friends_with(cx, player.get_username_hash(cx)?)?
                {
                    // mods, pmods, admins, may only appear in the online list if their privacy block isn't set to block all
                    if player.is_default_user(cx)? {
                        privacy_allows = true;
                    }
                }
                if target_player.is_invisible_to(cx, Some(player.into()))? {
                    privacy_allows = false;
                }
                if privacy_allows || player.is_mod(cx)? {
                    players.add(target_player);
                    locations.add("".to_string());
                    // No locations.
                    online += 1;
                }
            }
        }
        action_sender::send_online_list(
            cx,
            player,
            players.clone(),
            locations.clone(),
            online,
            retro_client_lists_all,
        )?;
        Ok(())
    }
    pub fn confirm_qol_opt_out(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_qol_opt_out(cx)? {
            player.player_server_message(cx, MessageType::QUEST, Some("You are already opted out of QoL features."))?;
            return Ok(());
        }
        if player.get_qol_opt_out_warned(cx)? {
            player.set_qol_opt_out(cx)?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("@ran@Congratulations! @whi@You have successfully opted out of QoL features."),
            )?;
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("Please read the warning first with @lre@::qoloptout@whi@."),
            )?;
        }
        Ok(())
    }
    pub fn handle_qol_opt_out(&self, cx: &Cx, player: Player) -> Result<()> {
        if self.server_has_qol_enabled(cx)? {
            let qol_explanation: StringBuilder = StringBuilder::from("@lre@Quality of Life Opt-Out%");
            if player.get_qol_opt_out(cx)? {
                qol_explanation.append(" %@red@ Your account has been opted out of QoL features!% %");
            }
            qol_explanation.append("@yel@When opted out of QoL the following applies:%");
            let mut disablable_count: i32 = 0;
            if nn(&config(cx)?)?.right_click_bank(cx)? {
                disablable_count += 1;
                qol_explanation.append(&text::format(
                    "@lre@%d) @whi@Accessing the bank more quickly is disabled.%%",
                    &[Arg::Int(disablable_count)],
                )?);
            }
            if nn(&config(cx)?)?.right_click_trade(cx)? {
                disablable_count += 1;
                qol_explanation.append(&text::format(
                    "@lre@%d) @whi@Right click NPCs to trade with them is disabled.%%",
                    &[Arg::Int(disablable_count)],
                )?);
            }
            if nn(&config(cx)?)?.want_bank_notes(cx)? {
                disablable_count += 1;
                qol_explanation.append(&text::format(
                    "@lre@%d) @whi@Ability to withdraw items as bank notes is disabled.%%",
                    &[Arg::Int(disablable_count)],
                )?);
            }
            if nn(&config(cx)?)?.faster_yohnus(cx)? {
                disablable_count += 1;
                qol_explanation.append(&text::format(
                    "@lre@%d) @whi@Yohnus, who owns the shilo furnace, will not be faster.%%",
                    &[Arg::Int(disablable_count)],
                )?);
            }
            if nn(&config(cx)?)?.want_apothecary_qol(cx)? {
                disablable_count += 1;
                qol_explanation.append(&text::format(
                    "@lre@%d) @whi@The Apothecary will no longer offer to combine vials.%%",
                    &[Arg::Int(disablable_count)],
                )?);
            }
            if nn(&config(cx)?)?.want_better_jewelry_crafting(cx)? {
                disablable_count += 1;
                qol_explanation.append(&text::format(
                    "@lre@%d) @whi@Jewelry crafting will always show all options.%%",
                    &[Arg::Int(disablable_count)],
                )?);
            }
            if !player.get_qol_opt_out(cx)? {
                if disablable_count <= 5 {
                    // we have room to insert a newline if not every option is enabled.
                    qol_explanation.insert(text::length("@lre@Quality of Life Opt-Out%"), " %")?;
                }
            }
            // Warning: If more features are added to QoL opt out, you may have to remove some of the following lines to make room.
            // The entire box height is already filled with text. (6 optout options at time of writing this comment)
            // Alternatively, you can try to detect how many newlines are in qolExplanation & limit text displayed based off that.
            qol_explanation.append(" %@red@");
            qol_explanation
                .append(&(if player.get_qol_opt_out(cx)? { "Notice:".to_string() } else { "Warning:".to_string() }));
            qol_explanation
                .append("@lre@ you will not be able to opt back in%@lre@to QoL features without manual intervention ");
            qol_explanation.append("from an @or1@administrator@lre@, who may or may not fulfil your request%@lre@to opt back in to QoL features.% %");
            if !player.get_qol_opt_out(cx)? {
                qol_explanation.append("@whi@If you have read this warning and still wish to opt out,% type @lre@::qoloptoutconfirm @whi@to opt out.% %");
                qol_explanation.append("@red@If you don't wish to opt out,%@red@ you should @dre@log out now@red@ to avoid accidentally opting out.");
            }
            action_sender::send_box(cx, Some(player), &jstr(&qol_explanation), true)?;
            if player.get_qol_opt_out(cx)? {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@ran@Congratulations! @whi@Your account is already opted out of QoL features."),
                )?;
            } else {
                player.set_qol_opt_out_warned(cx, true)?;
            }
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("@lre@This server doesn't have any QoL features enabled."),
            )?;
        }
        Ok(())
    }
    pub fn server_has_qol_enabled(&self, cx: &Cx) -> Result<bool> {
        return Ok(((((nn(&config(cx)?)?.right_click_bank(cx)? || nn(&config(cx)?)?.right_click_trade(cx)?)
            || nn(&config(cx)?)?.want_bank_notes(cx)?)
            || nn(&config(cx)?)?.faster_yohnus(cx)?)
            || nn(&config(cx)?)?.want_apothecary_qol(cx)?)
            || nn(&config(cx)?)?.want_better_jewelry_crafting(cx)?);
    }
    pub fn confirm_cert_opt_out(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_cert_opt_out(cx)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You are already opted out of the traditional 'cert' system"),
            )?;
            return Ok(());
        }
        if player.get_cert_opt_out_warned(cx)? {
            player.set_cert_opt_out(cx)?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("@ran@Congratulations! @whi@You have successfully opted out of the traditional 'cert' system"),
            )?;
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("Please read the warning first with @lre@::certoptout@whi@."),
            )?;
        }
        Ok(())
    }
    pub fn handle_cert_opt_out(&self, cx: &Cx, player: Player) -> Result<()> {
        let cert_explanation: StringBuilder = StringBuilder::from("@lre@Traditional 'Cert' System Opt-Out%");
        if player.get_cert_opt_out(cx)? {
            cert_explanation.append(" %@red@ Your account has been opted out of the traditional 'cert' system!% %");
        }
        cert_explanation.append("@yel@When opted out of the traditional 'cert' system %@yel@the following applies:%");
        cert_explanation.append(&text::format("@lre@0) @whi@Converting items to certificates is disabled.%%", &[])?);
        cert_explanation.append(&text::format("@lre@1) @whi@Trading certificates is disabled.%%", &[])?);
        cert_explanation.append(&text::format(
            "@lre@2) @whi@Picking up certificates dropped by other players is disabled.%%",
            &[],
        )?);
        cert_explanation.append(" %@red@");
        cert_explanation
            .append(&(if player.get_cert_opt_out(cx)? { "Notice:".to_string() } else { "Warning:".to_string() }));
        cert_explanation.append("@lre@ you will not be able to opt back in%@lre@to the traditional 'cert' system without manual intervention ");
        cert_explanation.append("@lre@from an @or1@admin@lre@, who may or may not fulfil your request%@lre@to opt back in to 'cert' system.% %");
        if !player.get_cert_opt_out(cx)? {
            cert_explanation.append("@whi@If you have read this warning and still wish to opt out,% type @lre@::certoptoutconfirm @whi@to opt out.% %");
            cert_explanation.append("@red@If you don't wish to opt out,%@red@ you should @dre@log out now@red@ to avoid accidentally opting out.");
        }
        action_sender::send_box(cx, Some(player), &jstr(&cert_explanation), true)?;
        if player.get_cert_opt_out(cx)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("@ran@Congratulations! @whi@Your account is already opted out of the traditional 'cert' system."),
            )?;
        } else {
            player.set_cert_opt_out_warned(cx, true)?;
        }
        Ok(())
    }
    pub fn check_holiday_drop(&self, cx: &Cx, player: Player) -> Result<()> {
        let mut found_event: bool = false;
        let event_details: StringBuilder = StringBuilder::new();
        let events: List<GameTickEvent> =
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.get_events(cx)?;
        event_details.append("% %");
        for event in events.to_vec() {
            if !(cx.instance_of::<HolidayDropEvent>(event)) {
                continue;
            }
            found_event = true;
            let holiday_event: HolidayDropEvent = cx.cast::<HolidayDropEvent>(event)?;
            event_details.append("@yel@There is currently a Holiday Drop Event running:%");
            event_details
                .append(&format!("@lre@Occurs on minute @gre@{}@lre@ of each hour%", holiday_event.get_minute(cx)?));
            event_details.append(&format!(
                "@lre@Total Hours: @gre@{}@lre@, Elapsed Hours: @gre@{}@lre@, Hours Left: @gre@{}",
                holiday_event.get_life_time(cx)?,
                holiday_event.get_elapsed_hours(cx)?,
                holiday_event.get_life_time_left(cx)?.wrapping_abs()
            ));
            let item_names_builder: StringBuilder = StringBuilder::new();
            for item in holiday_event.get_items(cx)?.to_vec() {
                item_names_builder.append(&text::replace_all(
                    &nn(&Item::new(cx, item)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                    " ",
                    " @gre@",
                )?);
                item_names_builder.append(" @or3@(");
                item_names_builder.append(item);
                item_names_builder.append(")@lre@, @gre@");
            }
            let item_names: String =
                item_names_builder.substring(0, item_names_builder.length() - text::length("@lre@, @gre@"))?;
            event_details.append(&format!("%@lre@Items: @gre@{}", item_names));
            event_details.append("% %");
        }
        if found_event {
            action_sender::send_box(cx, Some(player), &jstr(&event_details), true)?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "{}There is no running Holiday Drop Event",
                    jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get())
                )),
            )?;
        }
        Ok(())
    }
    pub fn query_group_ids(&self, cx: &Cx, player: Player) -> Result<()> {
        let groups: List<String> = List::new();
        for entry in group::group_names(cx)?.entries() {
            groups.add(format!(
                "{}{}{}",
                group::get_staff_prefix(cx, player.get_world(cx)?, entry.0.clone())?,
                entry.1.clone(),
                (if player.is_dev(cx)? { format!(" ({})", entry.0.clone()) } else { "".to_string() })
            ));
        }
        action_sender::send_box(cx, Some(player), &format!("@whi@Server Groups:%{}", groups.to_vec().join("%")), true)?;
        Ok(())
    }
    pub fn query_minigame_log(&self, cx: &Cx, recipient: Player, args: Arr<Option<String>>) -> Result<()> {
        let mut target: Option<Player> = None;
        let no_data: String = "Invalid name or player is not online".to_string();
        if args.len() > 0 {
            target = recipient
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
        } else {
            target = Some(recipient);
        }
        if target.is_none() {
            recipient.message(cx, Some(&no_data))?;
            return Ok(());
        }
        let block_all: bool = (nn(&target)?.get_settings(cx)?.get_privacy_setting(
            cx,
            fastrsc_content_api::api::model::entity::player::player_settings::PRIVACY_BLOCK_PRIVATE_MESSAGES,
            nn(&target)?.is_using_custom_client(cx)?,
        )? as i32)
            == BlockingMode::All.id(cx)?;
        let block_non_friend: bool = (nn(&target)?.get_settings(cx)?.get_privacy_setting(
            cx,
            fastrsc_content_api::api::model::entity::player::player_settings::PRIVACY_BLOCK_PRIVATE_MESSAGES,
            nn(&target)?.is_using_custom_client(cx)?,
        )? as i32)
            == BlockingMode::NonFriends.id(cx)?;
        if !(recipient.get_username(cx)? == nn(&target)?.get_username(cx)?.as_str()) {
            if ((block_all
                || (block_non_friend
                    && (!nn(&nn(&target)?.get_social(cx)?)?.is_friends_with(cx, recipient.get_username_hash(cx)?)?)))
                || nn(&nn(&target)?.get_social(cx)?)?.is_ignoring(cx, recipient.get_username_hash(cx)?)?)
                && (!recipient.is_mod(cx)?)
            {
                recipient.message(cx, Some(&no_data))?;
                return Ok(());
            }
        }
        let sb: StringBuilder = StringBuilder::new();
        sb.append(&text::format("@yel@Minigame Log for %s", &[Arg::Str(&nn(&target)?.get_username(cx)?)])?);
        sb.append(" % %@whi@");
        if nn(&target)?.get_world(cx)?.can_yield(cx, Item::new(cx, ItemId::BAILING_BUCKET.id())?)? {
            let mut trawler_success: i32 = 0;
            let mut trawler_failures: i32 = 0;
            if nn(&target)?.get_cache(cx)?.has_key(cx, Some("fishing_trawler_success"))? {
                trawler_success = nn(&target)?.get_cache(cx)?.get_int(cx, "fishing_trawler_success")?;
            }
            if nn(&target)?.get_cache(cx)?.has_key(cx, Some("fishing_trawler_failures"))? {
                trawler_failures = nn(&target)?.get_cache(cx)?.get_int(cx, "fishing_trawler_failures")?;
            }
            sb.append(&text::format("Fishing Trawler - successful trips: %d%%", &[Arg::Int(trawler_success)])?);
            sb.append(&text::format("Fishing Trawler - failed trips: %d%%", &[Arg::Int(trawler_failures)])?);
            sb.append(" %");
        }
        if nn(&target)?.get_world(cx)?.can_yield(cx, Item::new(cx, ItemId::GNOME_BALL.id())?)? {
            let mut gnomeball_goals: i32 = 0;
            if nn(&target)?.get_cache(cx)?.has_key(cx, Some("gnomeball_total_goals"))? {
                gnomeball_goals = nn(&target)?.get_cache(cx)?.get_int(cx, "gnomeball_total_goals")?;
            }
            sb.append(&text::format("Gnomeball - total goals: %d%%", &[Arg::Int(gnomeball_goals)])?);
            sb.append(" %");
        }
        if nn(&target)?.get_world(cx)?.can_yield(cx, Item::new(cx, ItemId::GIANNE_COOK_BOOK.id())?)? {
            let mut gnome_restaurant_orders: i32 = 0;
            if nn(&target)?.get_cache(cx)?.has_key(cx, Some("gianne_jobs_completed"))? {
                gnome_restaurant_orders = nn(&target)?.get_cache(cx)?.get_int(cx, "gianne_jobs_completed")?;
            }
            sb.append(&text::format(
                "Gnome restaurant - orders delivered: %d%%",
                &[Arg::Int(gnome_restaurant_orders)],
            )?);
            sb.append(" %");
        }
        if nn(&target)?.get_world(cx)?.can_yield(cx, Item::new(cx, ItemId::GNOME_COCKTAIL_GUIDE.id())?)? {
            let mut gnome_bar_orders: i32 = 0;
            if nn(&target)?.get_cache(cx)?.has_key(cx, Some("blurberry_jobs_completed"))? {
                gnome_bar_orders = nn(&target)?.get_cache(cx)?.get_int(cx, "blurberry_jobs_completed")?;
            }
            sb.append(&text::format("Gnome bar - orders delivered: %d%%", &[Arg::Int(gnome_bar_orders)])?);
            sb.append(" %");
        }
        if nn(&target)?.get_world(cx)?.can_yield(cx, Item::new(cx, ItemId::KITTEN.id())?)? {
            let mut kittens_raised: i32 = 0;
            let mut kittens_released: i32 = 0;
            if nn(&target)?.get_cache(cx)?.has_key(cx, Some("kittens_raised"))? {
                kittens_raised = nn(&target)?.get_cache(cx)?.get_int(cx, "kittens_raised")?;
            }
            if nn(&target)?.get_cache(cx)?.has_key(cx, Some("kittens_released"))? {
                kittens_released = nn(&target)?.get_cache(cx)?.get_int(cx, "kittens_released")?;
            }
            sb.append(&text::format("Kittens - raised to adult cats: %d%%", &[Arg::Int(kittens_raised)])?);
            sb.append(&text::format("Kittens - released to the wild: %d%%", &[Arg::Int(kittens_released)])?);
            sb.append(" %");
        }
        if nn(&target)?.get_config(cx)?.want_combat_odyssey(cx)? {
            let odyssey_completions: i32 = CombatOdyssey::get_prestige(cx, target)?;
            sb.append(&text::format("Odyssey - completions: %d%%", &[Arg::Int(odyssey_completions)])?);
            sb.append(" %");
        }
        action_sender::send_box(cx, Some(recipient), &jstr(&sb), true)?;
        Ok(())
    }
    pub fn query_kill_list(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<()> {
        if player.get_config(cx)?.npc_kill_list_lookup_only(cx)? && (args.len() == 0) {
            player.message(
                cx,
                Some(&format!(
                    "{}{} [npc name]",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?),
                    fastrsc_java::string::to_lower_case(&command)
                )),
            )?;
            return Ok(());
        }
        if args.len() == 0 {
            let kills: StringBuilder =
                StringBuilder::from(&format!("NPC Kill List for {} % %", player.get_username(cx)?));
            //PreparedStatement statement = player.getWorld().getServer().getDatabaseConnection().prepareStatement(
            //	"SELECT * FROM `" + config().MYSQL_TABLE_PREFIX + "npckills` WHERE playerID = ? ORDER BY killCount DESC LIMIT 16");
            //statement.setInt(1, player.getDatabaseID());
            //ResultSet result = statement.executeQuery();
            let mut i: i32 = 1;
            for entry in player.get_kill_cache(cx)?.entries() {
                let npc: Option<NPCDef> =
                    player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, entry.0.clone())?;
                kills
                    .append(&nn(&npc)?.get_name(cx)?)
                    .append(" (level ")
                    .append(nn(&npc)?.combat_level(cx)?)
                    .append("): ")
                    .append(entry.1.clone())
                    .append(&(if (i % 2) == 0 { "%".to_string() } else { ", ".to_string() }));
                i += 1;
            }
            kills.append("Total Kills: ").append(player.get_npc_kills(cx)?);
            action_sender::send_box(cx, Some(player), &kills.substring(0, kills.length() - 2)?, true)?;
        } else {
            let npc_name: String = string_utils::replace_chars(
                cx,
                &args.to_vec().iter().map(jstr).collect::<Vec<_>>().join(" "),
                '_',
                ' ',
            )?;
            let npc_name_lower_case: String = fastrsc_java::string::to_lower_case(&npc_name);
            let mut found: bool = false;
            for entry in player.get_kill_cache(cx)?.entries() {
                let npc: Option<NPCDef> =
                    player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, entry.0.clone())?;
                if fastrsc_java::string::to_lower_case(&nn(&nn(&npc)?.get_name(cx)?)?) == npc_name_lower_case.as_str() {
                    let kill: StringBuilder = StringBuilder::new();
                    kill.append("NPC Kills for ")
                        .append(&nn(&npc)?.get_name(cx)?)
                        .append(" (level ")
                        .append(nn(&npc)?.combat_level(cx)?)
                        .append("): ")
                        .append(entry.1.clone());
                    player.message(cx, Some(&jstr(&kill)))?;
                    found = true;
                }
            }
            if !found {
                let kill: StringBuilder = StringBuilder::new();
                if player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_entity_handler(cx)?
                    .get_npc_name_lower_case(cx, &npc_name_lower_case)?
                    == npc_name_lower_case.as_str()
                {
                    found = true;
                }
                if found {
                    kill.append("NPC Kills for ")
                        .append(&word_utils::capitalize(cx, &npc_name)?)
                        .append(": ")
                        .append(0);
                    player.message(cx, Some(&jstr(&kill)))?;
                } else {
                    kill.append("The NPC named ").append(&npc_name).append(" could not be found.");
                    player.message(cx, Some(&jstr(&kill)))?;
                }
            }
        }
        Ok(())
    }
    pub fn pair_discord_id(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_cache(cx)?.has_key(cx, Some("discordID"))? {
            player.message(cx, Some("Your account is already paired. Please message a mod on discord to unpair."))?;
        } else {
            if player.get_cache(cx)?.has_key(cx, Some("pair_token"))? {
                player.message(
                    cx,
                    Some(&format!("Your pair token is: {}", player.get_cache(cx)?.get_string(cx, "pair_token")?)),
                )?;
            } else {
                let rand: Option<Random> = data_conversions::get_random(cx)?;
                let token_length: i32 = 10;
                let builder: StringBuilder = StringBuilder::new();
                for i in 0..token_length {
                    let is_character: bool = (nn(&rand)?.next_int_i32(cx, 2)?) == 1;
                    if is_character {
                        let is_caps: bool = (nn(&rand)?.next_int_i32(cx, 2)?) == 1;
                        if is_caps {
                            builder.append(
                                char::from_u32(((nn(&rand)?.next_int_i32(cx, 26)?) + 65) as u32).unwrap_or('\0'),
                            );
                        } else {
                            builder.append(
                                char::from_u32(((nn(&rand)?.next_int_i32(cx, 26)?) + 97) as u32).unwrap_or('\0'),
                            );
                        }
                    } else {
                        builder
                            .append(char::from_u32(((nn(&rand)?.next_int_i32(cx, 10)?) + 48) as u32).unwrap_or('\0'));
                    }
                }
                player.get_cache(cx)?.store_str_str(cx, Some("pair_token"), Some(&jstr(&builder)))?;
                let caught1: Result<()> = (|| -> Result<()> {
                    nn(&player.get_world(cx)?.get_server(cx)?.get_player_service(cx)?)?
                        .save_player_cache(cx, player)?;
                    player.message(cx, Some(&format!("Your pair token is: {}", jstr(&builder))))?;
                    Ok(())
                })();
                if let Err(ex) = caught1 {
                    if ex.is(Throwable::GameDatabaseException) {
                        cx.statics::<RegularPlayerStatics>()?.logger.get().catching(cx, ex.clone())?;
                        player.message(cx, Some("Error while saving token. Please try again or report in Discord."))?;
                    } else {
                        return Err(ex);
                    }
                }
            }
        }
        Ok(())
    }
    pub fn send_message_discord(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        if nn(&config(cx)?)?.want_discord_bot(cx)? {
            let message: String = args.to_vec().iter().map(jstr).collect::<Vec<_>>().join(" ");
            nn(&player.get_world(cx)?.get_server(cx)?.get_discord_service(cx)?)?
                .send_message(cx, &format!("[InGame] {}: {}", player.get_username(cx)?, message))?;
            for p in player.get_world(cx)?.get_players(cx)?.to_vec() {
                action_sender::send_message(
                    cx,
                    Some(p),
                    None,
                    Some(MessageType::GLOBAL_CHAT),
                    Some(&format!("@whi@[@gr2@G>D@whi@] @or1@{}@yel@: {}", player.get_username(cx)?, message)),
                    0,
                    None,
                )?;
            }
        } else {
            player.message(cx, Some("Discord bot disabled"))?;
        }
        Ok(())
    }
    pub async fn query_commands(&self, cx: &Cx, player: Player, page: i32) -> Result<()> {
        if page == 0 {
            if player.get_client_limitations(cx)?.supports_message_box(cx)? {
                action_sender::send_box(
                    cx,
                    Some(player),
                    &str_arr(RegularPlayer::PAGE_ZERO_COMMANDS).to_vec().join(""),
                    true,
                )?;
            } else {
                for command in str_arr(RegularPlayer::PAGE_ZERO_COMMANDS).to_vec() {
                    player.player_server_message(cx, MessageType::QUEST, Some(&command.replace("%", "")))?;
                    delay(cx, 2).await?;
                }
            }
            let cont: i32 = multi_player_strs(cx, player, &["continue reading", "finished reading"]).await?;
            if cont == 0 {
                Box::pin(self.query_commands(cx, player, 1)).await?;
            }
        } else if page == 1 {
            if player.get_client_limitations(cx)?.supports_message_box(cx)? {
                action_sender::send_box(
                    cx,
                    Some(player),
                    &str_arr(RegularPlayer::PAGE_ONE_COMMANDS).to_vec().join(""),
                    true,
                )?;
            } else {
                for command in str_arr(RegularPlayer::PAGE_ONE_COMMANDS).to_vec() {
                    player.player_server_message(cx, MessageType::QUEST, Some(&command.replace("%", "")))?;
                    delay(cx, 2).await?;
                }
            }
        }
        Ok(())
    }
    pub fn set_client_version(&self, cx: &Cx, player: Player, args: Arr<Option<String>>) -> Result<()> {
        let current_version: i32 = player.get_client_version(cx)?;
        let mut desired_version: i32 = 0;
        if (current_version > 14) && (current_version < 93) {
            if args.len() < 1 {
                player.message(
                    cx,
                    Some(&format!(
                        "{}setversion [clientVersion]",
                        jstr(&cx.statics::<RegularPlayerStatics>()?.bad_syntax_prefix.get())
                    )),
                )?;
                return Ok(());
            }
            let caught2: Result<()> = (|| -> Result<()> {
                desired_version = text::parse_int(&nn(&args.get(0)?)?)?;
                Ok(())
            })();
            if let Err(nfe) = caught2 {
                if nfe.is(Throwable::NumberFormatException) {
                    player.message(
                        cx,
                        Some(&format!(
                            "{}setversion [clientVersion]",
                            jstr(&cx.statics::<RegularPlayerStatics>()?.bad_syntax_prefix.get())
                        )),
                    )?;
                    return Ok(());
                } else {
                    return Err(nfe);
                }
            }
            if (desired_version > 14) && (desired_version < 93) {
                player.set_client_version(cx, desired_version)?;
                player
                    .message(cx, Some(&format!("The client version was successfully set to {}!", desired_version)))?;
                player.message(
                    cx,
                    Some("For best user experience, issue the setversion command when switching versions"),
                )?;
                player.get_cache(cx)?.set(cx, "client_version", desired_version)?;
            } else {
                player.message(
                    cx,
                    Some("The requested client version is out of bounds of what we think your client could be."),
                )?;
                player.message(cx, Some("Select a protocol version between 14 and 93."))?;
                // TODO: can probably restrict this narrower depending on what the detected version was
            }
        } else {
            player.message(cx, Some("Sorry this command is only for old clients"))?;
        }
        Ok(())
    }
    pub fn skip_tutorial(&self, cx: &Cx, player: Player) -> Result<()> {
        if nn(&player.get_location(cx)?)?.on_tutorial_island(cx)? {
            player.set_busy(cx, false)?;
            if !player.skip_tutorial(cx)? {
                player.message(cx, Some("Unable to skip tutorial at this time."))?;
            }
        }
        Ok(())
    }
    pub fn set_old_trade(&self, cx: &Cx, player: Player) -> Result<()> {
        player.get_cache(cx)?.store_str_i64(cx, Some("last_noconfirm"), player.get_world(cx)?.wall_time(cx)?)?;
        player.message(cx, Some("You have set trading to not require confirm"))?;
        player.message(cx, Some("This will last for 5 minutes"))?;
        Ok(())
    }
    pub fn tell_coordinates(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.is_dev(cx)? {
            return Ok(());
        }
        player.tell_coordinates(cx)?;
        Ok(())
    }
    pub fn toggle_receipts(&self, cx: &Cx, player: Player) -> Result<()> {
        let toggled_show: bool = !player.get_show_receipts(cx)?;
        if toggled_show {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You will now get receipts when selling/buying at the shop"),
            )?;
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You will no longer get receipts when selling/buying at the shop"),
            )?;
        }
        player.set_show_receipts(cx, toggled_show)?;
        Ok(())
    }
}
impl CommandTrigger for RegularPlayer {
    fn block_command(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<bool> {
        return Ok(player.get_config(cx)?.player_commands(cx)? || player.is_mod(cx)?);
    }
    fn on_command<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if cx.statics::<RegularPlayerStatics>()?.message_prefix.get().is_none() {
                cx.statics::<RegularPlayerStatics>()?.message_prefix.set(nn(&config(cx)?)?.message_prefix(cx)?);
            }
            if cx.statics::<RegularPlayerStatics>()?.bad_syntax_prefix.get().is_none() {
                cx.statics::<RegularPlayerStatics>()?.bad_syntax_prefix.set(nn(&config(cx)?)?.bad_syntax_prefix(cx)?);
            }
            if fastrsc_java::string::equals_ignore_case(&command, "gang") {
                self.query_gang(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "c") && nn(&config(cx)?)?.want_clans(cx)? {
                self.send_message_clan(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "clanaccept")
                && nn(&config(cx)?)?.want_clans(cx)?
            {
                self.accept_clan_invitation(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "partyaccept") {
                self.accept_party_invitation(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "claninvite")
                && nn(&config(cx)?)?.want_clans(cx)?
            {
                self.send_clan_invitation(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "clankick")
                && nn(&config(cx)?)?.want_clans(cx)?
            {
                self.remove_player_from_clan(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "gameinfo") {
                self.query_player_info(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "event") {
                self.query_events(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "g")
                || fastrsc_java::string::equals_ignore_case(&command, "pk")
            {
                self.send_message_global(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "p") {
                self.send_message_party(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "online") {
                self.query_online_player_count(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "uniqueonline") {
                self.query_unique_online_player_count(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "leaveparty") {
                // No party returns, a deliberate deviation (design §2, U17).
                if player.get_party(cx)?.is_none() {
                    return Ok(());
                }
                nn(&player.get_party(cx)?)?.remove_player(cx, &player.get_username(cx)?)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "joinclan") {
                self.send_clan_request(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "shareloot") {
                self.toggle_loot_share(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "shareexp") {
                self.toggle_experience_share(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "onlinelist") {
                RegularPlayer::query_online_players_player_strs_bool(cx, player, args.clone(), false)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "onlinelistlocs") {
                RegularPlayer::query_online_players_player_strs_bool(cx, player, args.clone(), true)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "groups")
                || fastrsc_java::string::equals_ignore_case(&command, "ranks")
            {
                self.query_group_ids(cx, player)?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "time")
                || fastrsc_java::string::equals_ignore_case(&command, "date"))
                || fastrsc_java::string::equals_ignore_case(&command, "datetime")
            {
                player.message(
                    cx,
                    Some(&format!(
                        "{} the current time/date is:@gre@ {}",
                        jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
                        Date::new(cx, player.get_world(cx)?.wall_time(cx)?)?.to_string(cx)?
                    )),
                )?;
            } else if nn(&config(cx)?)?.npc_kill_list(cx)?
                && (fastrsc_java::string::equals_ignore_case(&command, "kills")
                    || fastrsc_java::string::equals_ignore_case(&command, "kc"))
            {
                self.query_kill_list(cx, player, command.clone(), args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "pair") {
                self.pair_discord_id(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "d") {
                self.send_message_discord(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "commands") {
                self.query_commands(cx, player, 0).await?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "b")
                && nn(&config(cx)?)?.right_click_bank(cx)?
            {
                if !player.get_qol_opt_out(cx)? {
                    if nn(&player.get_location(cx)?)?.is_in_bank(cx, nn(&config(cx)?)?.based_map_data(cx)?)? {
                        nn(&player.get_bank(cx)?)?.quick_feature(cx, None, player, false).await?;
                    } else {
                        player.player_server_message(cx, MessageType::QUEST, Some("You are not inside a bank."))?;
                    }
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Quick banking is a QoL feature which you are opted out of."),
                    )?;
                }
            } else if fastrsc_java::string::equals_ignore_case(&command, "qoloptout") {
                self.handle_qol_opt_out(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "qoloptoutconfirm") {
                self.confirm_qol_opt_out(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "certoptout") {
                self.handle_cert_opt_out(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "certoptoutconfirm") {
                self.confirm_cert_opt_out(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "toggleglobalchat") {
                nn(&player.get_social(cx)?)?.toggle_global_friend(cx, player)?;
            } else if ((fastrsc_java::string::equals_ignore_case(&command, "getholidaydrop")
                || fastrsc_java::string::equals_ignore_case(&command, "checkholidaydrop"))
                || fastrsc_java::string::equals_ignore_case(&command, "checkholidayevent"))
                || fastrsc_java::string::equals_ignore_case(&command, "drop")
            {
                self.check_holiday_drop(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "toggleblockchat") {
                player.get_settings(cx)?.toggle_block_chat(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "toggleblockprivate") {
                player.get_settings(cx)?.toggle_block_private(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "toggleblocktrade") {
                player.get_settings(cx)?.toggle_block_trade(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "toggleblockduel") {
                player.get_settings(cx)?.toggle_block_duel(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "clientlimitations") {
                action_sender::send_box(cx, Some(player), &player.get_client_limitations(cx)?.to_string(cx)?, true)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setversion") {
                self.set_client_version(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "skiptutorial") {
                self.skip_tutorial(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "oldtrade")
                || fastrsc_java::string::equals_ignore_case(&command, "notradeconfirm")
            {
                self.set_old_trade(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "coords") {
                self.tell_coordinates(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setlanguage") {
                self.set_language(cx, command.clone(), player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "language") {
                self.get_language(cx, command.clone(), player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "togglereceipts") {
                self.toggle_receipts(cx, player)?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "getpidlesscatching")
                || fastrsc_java::string::equals_ignore_case(&command, "tellpidlesscatching"))
                || fastrsc_java::string::equals_ignore_case(&command, "pidless")
            {
                self.tell_pidless_catching(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "maxplayersperip")
                || fastrsc_java::string::equals_ignore_case(&command, "mppi")
            {
                self.query_max_players_per_ip(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "setglobalmessagecolor") {
                self.set_global_message_color(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "globalquest")
                || fastrsc_java::string::equals_ignore_case(&command, "gq")
            {
                self.set_global_output(cx, player, MessageType::QUEST)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "globalprivate")
                || fastrsc_java::string::equals_ignore_case(&command, "gp")
            {
                self.set_global_output(cx, player, MessageType::PRIVATE_RECIEVE)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "globalrules") {
                self.display_global_rules(cx, player)?;
            } else if ((fastrsc_java::string::equals_ignore_case(
                &command,
                "i_have_read_and_agree_to_the_global_chat_rules",
            ) || fastrsc_java::string::equals_ignore_case(
                &command,
                "i_have_read_and_agreed_to_the_global_chat_rules",
            )) || fastrsc_java::string::equals_ignore_case(
                &command,
                "ihavereadandagreetotheglobalchatrules",
            )) || fastrsc_java::string::equals_ignore_case(&command, "ihavereadandagreedtotheglobalchatrules")
            {
                self.accept_global_chat_rules(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "minigamelog") {
                self.query_minigame_log(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "togglenpckcmessages") {
                self.toggle_npc_kc_messages(cx, player)?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "bankpinoptin")
                || fastrsc_java::string::equals_ignore_case(&command, "bankpin_optin"))
                || fastrsc_java::string::equals_ignore_case(&command, "bank_pin_opt_in")
            {
                self.bank_pin_opt_in(cx, player)?;
            } else if (fastrsc_java::string::equals_ignore_case(&command, "bankpinoptout")
                || fastrsc_java::string::equals_ignore_case(&command, "bankpin_optout"))
                || fastrsc_java::string::equals_ignore_case(&command, "bank_pin_opt_out")
            {
                self.bank_pin_opt_out(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "rename") {
                self.rename_self(cx, player, args.clone())?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "globalchat")
                || fastrsc_java::string::equals_ignore_case(&command, "gc")
            {
                self.global_chat_info(cx, player)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "mapoptout") {
                // Commands of fastrsc's own, after upstream's last, a deliberate deviation (design §2, D-map-opt-out): upstream's
                // chain ends at globalchat (RegularPlayer.java:183-185) and no plugin takes these names, so it says nothing.
                self.set_map_hidden(cx, player, true)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "mapoptin") {
                self.set_map_hidden(cx, player, false)?;
            }
            Ok(())
        })
    }
}
// this adds a line of whitespace for readability
// this adds a line of whitespace for readability
