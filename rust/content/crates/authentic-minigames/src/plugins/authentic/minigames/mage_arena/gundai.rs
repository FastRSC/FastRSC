// Translated from fastrsc/content/plugins/authentic/minigames/mage_arena/Gundai.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::bankpinoptout;
use fastrsc_content_api::api::plugins::functions::changebankpin;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::removebankpin;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::setbankpin;
use fastrsc_content_api::api::plugins::functions::validatebankpin;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `Gundai` that are no constants, one set per world.
pub struct GundaiStatics {
    pub logger: Field<Logger>,
}
impl Statics for GundaiStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"Gundai".to_string())?;
        Ok(GundaiStatics { logger: Field::new(st_logger) })
    }
}
pub struct Gundai {
    me: Weak<Gundai>,
}
impl Gundai {
    pub fn new(cx: &Cx) -> Result<Rc<Gundai>> {
        Ok(Rc::new_cyclic(|me| Gundai { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Gundai> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn quick_feature(&self, cx: &Cx, npc: Npc, player: Player, auction: bool) -> Result<()> {
        if player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
            player.message(cx, Some("As an Ultimate Ironman, you cannot use the bank."))?;
            return Ok(());
        }
        if validatebankpin(cx, player, Some(npc)).await? {
            if nn(&config(cx)?)?.spawn_auction_npcs(cx)? && auction {
                nn(&player.get_world(cx)?.get_market(cx)?)?.add_player_collect_items_task(cx, player)?;
            } else {
                player.set_accessing_bank(cx, true)?;
                action_sender::show_bank(cx, player)?;
            }
        }
        Ok(())
    }
}
impl OpNpcTrigger for Gundai {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GUNDAI.id() {
                let banker: Option<Npc> = player.get_world(cx)?.get_npc(
                    cx,
                    n.get_id(cx)?,
                    player.get_x(cx)? - 2,
                    player.get_x(cx)? + 2,
                    player.get_y(cx)? - 2,
                    player.get_y(cx)? + 2,
                )?;
                if banker.is_none() {
                    return Ok(());
                }
                if fastrsc_java::string::equals_ignore_case(&command, "Bank") {
                    self.quick_feature(cx, n, player, false).await?;
                } else if nn(&config(cx)?)?.spawn_auction_npcs(cx)?
                    && fastrsc_java::string::equals_ignore_case(&command, "Collect")
                {
                    self.quick_feature(cx, n, player, true).await?;
                }
            }
            Ok(())
        })
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        if (n.get_id(cx)? == NpcId::GUNDAI.id()) && fastrsc_java::string::equals_ignore_case(&command, "Bank") {
            return Ok(true);
        }
        if ((n.get_id(cx)? == NpcId::GUNDAI.id()) && player.get_config(cx)?.spawn_auction_npcs(cx)?)
            && fastrsc_java::string::equals_ignore_case(&command, "Collect")
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
impl TalkNpcTrigger for Gundai {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["hello, what are you doing out here?"]).await?;
            npcsay(cx, Some(player), Some(n), &["why i'm a banker, the only one around these dangerous parts"]).await?;
            let options: List<String> = List::new();
            let option_bank: String = "cool, I'd like to access my bank account please".to_string();
            options.add(option_bank.clone());
            let option_pin: String = "I'd like to inquire about bank pins".to_string();
            if player.get_bank_pin_option(cx)? {
                options.add(option_pin.clone());
            }
            let option_collect: String = "I'd like to collect my items from auction".to_string();
            if nn(&config(cx)?)?.spawn_auction_npcs(cx)? {
                options.add(option_collect.clone());
            }
            let option_goodbye: String = "Well, now i know".to_string();
            options.add(option_goodbye.clone());
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = multi(cx, player, Some(n), &options.to_array_into(&final_options).to_vec()).await?;
            if option == (-1) {
                return Ok(());
            }
            if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_bank) {
                if player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
                    player.message(cx, Some("As an Ultimate Ironman, you cannot use the bank."))?;
                    return Ok(());
                }
                // bankers outside of bank should not allow you to open bank.
                if !nn(&n.get_location(cx)?)?.is_in_bank(cx, nn(&config(cx)?)?.based_map_data(cx)?)? {
                    n.walk_to_respawn(cx)?; // not known to be authentic.
                    return Ok(());
                }
                if validatebankpin(cx, player, Some(n)).await? {
                    npcsay(cx, Some(player), Some(n), &["no problem"]).await?;
                    player.set_accessing_bank(cx, true)?;
                    action_sender::show_bank(cx, player)?;
                }
            } else if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_pin) {
                let mut menu: i32 = 0;
                if nn(&config(cx)?)?.want_custom_sprites(cx)? || player.get_bank_pin_opt_in(cx)? {
                    menu = multi_player_strs(cx, player, &["Set a bank pin", "Change bank pin", "Delete bank pin"])
                        .await?;
                } else {
                    // WANT_BANK_PIN on a non-cabbage server
                    menu = multi_player_strs(
                        cx,
                        player,
                        &[
                            "Set a bank pin",
                            "Change bank pin",
                            "Delete bank pin",
                            "Can you please never mention bank pins to me again?",
                        ],
                    )
                    .await?;
                }
                if menu == 0 {
                    if !player.is_using_custom_client(cx)? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["ok but i have to warn you that this is going to be pretty annoying."],
                        )
                        .await?;
                    }
                    let _ = setbankpin(cx, player, n).await?;
                } else if menu == 1 {
                    let _ = changebankpin(cx, player, n).await?;
                } else if menu == 2 {
                    let _ = removebankpin(cx, player, n).await?;
                } else if ((menu == 3) && (!nn(&config(cx)?)?.want_custom_sprites(cx)?))
                    && (!player.get_bank_pin_opt_in(cx)?)
                {
                    if bankpinoptout(cx, player, n, false).await? {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You have successfully opted out of even THE MENTION of a bank pin."),
                        )?;
                    }
                }
            } else if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_collect) {
                if validatebankpin(cx, player, Some(n)).await? {
                    nn(&player.get_world(cx)?.get_market(cx)?)?.add_player_collect_items_task(cx, player)?;
                }
            } else if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_goodbye) {
                npcsay(cx, Some(player), Some(n), &["knowledge is power my friend"]).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GUNDAI.id());
    }
}
