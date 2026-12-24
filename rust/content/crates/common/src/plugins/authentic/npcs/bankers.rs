// Translated from fastrsc/content/plugins/authentic/npcs/Bankers.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::bankpinoptout;
use fastrsc_content_api::api::plugins::functions::changebankpin;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::removebankpin;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::setbankpin;
use fastrsc_content_api::api::plugins::functions::validatebankpin;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

/// The static fields of `Bankers` that are no constants, one set per world.
pub struct BankersStatics {
    pub logger: Field<Logger>,
}
impl Statics for BankersStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"Bankers".to_string())?;
        Ok(BankersStatics { logger: Field::new(st_logger) })
    }
}
pub struct Bankers {
    me: Weak<Bankers>,
}
impl Bankers {
    pub const BANKERS: &'static [i32] = &[
        NpcId::BANKER.id(),
        NpcId::FAIRY_BANKER.id(),
        NpcId::BANKER_ALKHARID.id(),
        NpcId::GNOME_BANKER.id(),
        NpcId::JUNGLE_BANKER.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<Bankers>> {
        Ok(Rc::new_cyclic(|me| Bankers { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Bankers> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn quick_feature(&self, cx: &Cx, npc: Npc, player: Player, auction: bool) -> Result<()> {
        if player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
            player.message(cx, Some("As an Ultimate Ironman, you cannot use the bank."))?;
            return Ok(());
        }
        if validatebankpin(cx, player, Some(npc)).await? {
            if auction {
                nn(&player.get_world(cx)?.get_market(cx)?)?.add_player_collect_items_task(cx, player)?;
            } else {
                player.set_accessing_bank(cx, true)?;
                action_sender::show_bank(cx, player)?;
            }
        }
        Ok(())
    }
    pub async fn show_coin_bank(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        // Transaction Menu
        let transaction_type: i32 = self.transaction_menu(cx, player, npc).await?;
        let mut can_do_transaction: bool = true;
        if transaction_type == 0 {
            let max_bank: i32 = nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::COINS.id())?;
            if max_bank > 0 {
                player.message(cx, Some("How much would you like to withdraw?"))?;
            } else {
                can_do_transaction = false;
                player.message(cx, Some("There are no coins in your bank"))?;
                delay(cx, 2).await?;
            }
        } else if transaction_type == 1 {
            let max_held: i32 =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?;
            if max_held > 0 {
                player.message(cx, Some("How much would you like to deposit?"))?;
            } else {
                can_do_transaction = false;
                player.message(cx, Some("You do not have coins in your inventory"))?;
                delay(cx, 2).await?;
            }
        }
        let mut amount_choice: i32 = 0;
        let mut requested_amount: i32 = 0;
        // Amount
        if (transaction_type != 2) && can_do_transaction {
            amount_choice = self.amount_menu(cx, player, npc, transaction_type).await?;
            if amount_choice < 0 {
                return Ok(());
            }
            let possible_amounts: Arr<i32> = arr![1, 10, 50, 250, 2500,];
            requested_amount = possible_amounts.get(amount_choice)?;
        }
        // Perform transaction
        match transaction_type {
            0 => {
                // withdraw
                Box::pin(self.withdraw(cx, player, npc, requested_amount)).await?;
            }
            1 => {
                // deposit
                Box::pin(self.deposit(cx, player, npc, requested_amount)).await?;
            }
            2 => {
                // display balance
                Box::pin(self.balance(cx, player, npc)).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn transaction_menu(&self, cx: &Cx, player: Player, npc: Npc) -> Result<i32> {
        let options: List<String> = List::new();
        options.add_each(&[
            "I'd like to withdraw some gold".to_string(),
            "I'd like to deposit some gold".to_string(),
            "I'd like to see my banks balance".to_string(),
        ]);
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        return Ok(multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?);
    }
    pub async fn amount_menu(&self, cx: &Cx, player: Player, npc: Npc, transaction_type: i32) -> Result<i32> {
        if transaction_type == (-1) {
            return Ok(-1);
        }
        let options: List<String> = List::new();
        // early on there was no 1000 / 2500 option. 1000 option added in 12 June 2001, possible change to 2500 unmentioned hidden update
        // We will allow that option if world is item bank
        // per "thehate" the amounts of coin bank initially were 1/10/50
        options.add_each(&["1 gp".to_string()]);
        match transaction_type {
            0 => {
                // withdraw
                let max_bank: i32 = nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::COINS.id())?;
                if max_bank >= 10 {
                    options.add_each(&["10 gp".to_string()]);
                }
                if max_bank >= 50 {
                    options.add_each(&["50 gp".to_string()]);
                }
                if max_bank >= 250 {
                    options.add_each(&["250 gp".to_string()]);
                }
                if (max_bank >= 2500) && (!player.get_config(cx)?.coin_bank(cx)?) {
                    options.add_each(&["2500 gp".to_string()]);
                }
            }
            1 => {
                // deposit
                let max_held: i32 =
                    player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?;
                if max_held >= 10 {
                    options.add_each(&["10 gp".to_string()]);
                }
                if max_held >= 50 {
                    options.add_each(&["50 gp".to_string()]);
                }
                if max_held >= 250 {
                    options.add_each(&["250 gp".to_string()]);
                }
                if (max_held >= 2500) && (!player.get_config(cx)?.coin_bank(cx)?) {
                    options.add_each(&["2500 gp".to_string()]);
                }
            }
            _ => {}
        }
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        let selection: i32 = multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?;
        return Ok(if (selection >= 0) && (selection < final_options.len()) { selection } else { -1 });
    }
    pub async fn withdraw(&self, cx: &Cx, player: Player, npc: Npc, amount: i32) -> Result<()> {
        if amount > 0 {
            if nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::COINS.id())? >= amount {
                let _ = nn(&player.get_bank(cx)?)?.remove(cx, ItemId::COINS.id(), amount, false)?;
                give(cx, Some(player), ItemId::COINS.id(), amount)?;
            } else {
                player.message(cx, Some("Sorry you don't have enough balance to complete the transaction"))?;
            }
        }
        Box::pin(self.ask_another_transaction(cx, player, npc)).await?;
        Ok(())
    }
    pub async fn deposit(&self, cx: &Cx, player: Player, npc: Npc, amount: i32) -> Result<()> {
        if amount > 0 {
            if ifheld(cx, player, ItemId::COINS.id(), amount)? {
                // Coins the bank cannot take stay in the pack, with the bank interface's line (Bank.java:569-571), a deliberate deviation (design §2, U173).
                if !nn(&player.get_bank(cx)?)?.can_hold(cx, Item::new_i32_i32(cx, ItemId::COINS.id(), amount)?)? {
                    player.message(cx, Some("You don't have room for that in your bank"))?;
                } else if player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), amount)?))?
                    != ((-1) as i64)
                {
                    let _ = nn(&player.get_bank(cx)?)?.add(cx, Item::new_i32_i32(cx, ItemId::COINS.id(), amount)?)?;
                }
            } else {
                player.message(cx, Some("Sorry you don't have enough gold to complete the transaction"))?;
            }
        }
        Box::pin(self.ask_another_transaction(cx, player, npc)).await?;
        Ok(())
    }
    pub async fn balance(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        player.message(
            cx,
            Some(&format!(
                "Your current balance is: {} gp",
                nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::COINS.id())?
            )),
        )?;
        Box::pin(self.ask_another_transaction(cx, player, npc)).await?;
        Ok(())
    }
    pub async fn ask_another_transaction(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        player.message(cx, Some("Do you want to perform another transaction?"))?;
        let response: i32 = multi_player_strs(cx, player, &["Yes", "No"]).await?;
        if response == 0 {
            Box::pin(self.show_coin_bank(cx, player, npc)).await?;
        }
        Ok(())
    }
}
impl OpNpcTrigger for Bankers {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, n.get_id(cx)?, Some(Arr::of(Bankers::BANKERS)))? {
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
                if fastrsc_java::string::equals_ignore_case(&command, "Bank")
                    && nn(&config(cx)?)?.right_click_bank(cx)?
                {
                    if !player.get_qol_opt_out(cx)? {
                        self.quick_feature(cx, n, player, false).await?;
                    } else {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("Right click banking is a QoL feature which you are opted out of."),
                        )?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("Consider using an original RSC client so that you don't see the option."),
                        )?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "Collect")
                    && nn(&config(cx)?)?.spawn_auction_npcs(cx)?
                {
                    self.quick_feature(cx, n, player, true).await?;
                }
            }
            Ok(())
        })
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        if in_array(cx, n.get_id(cx)?, Some(Arr::of(Bankers::BANKERS)))?
            && fastrsc_java::string::equals_ignore_case(&command, "Bank")
        {
            return Ok(true);
        }
        if in_array(cx, n.get_id(cx)?, Some(Arr::of(Bankers::BANKERS)))?
            && fastrsc_java::string::equals_ignore_case(&command, "Collect")
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
impl TalkNpcTrigger for Bankers {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        if in_array(cx, npc.get_id(cx)?, Some(Arr::of(Bankers::BANKERS)))? {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::GNOME_BANKER.id() {
                say(cx, Some(player), Some(npc), &["hello"]).await?;
                npcsay(cx, Some(player), Some(npc), &[Some(player.get_text(cx, "BankersGnomeBankerGoodDay")?)]).await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[Some(format!(
                        "Good day{}, how may I help you?",
                        (if npc.get_id(cx)? == NpcId::JUNGLE_BANKER.id() {
                            " Bwana".to_string()
                        } else {
                            "".to_string()
                        })
                    ))],
                )
                .await?;
            }
            let mut menu: i32 = 0;
            if nn(&config(cx)?)?.spawn_auction_npcs(cx)? && player.get_bank_pin_option(cx)? {
                menu = multi(
                    cx,
                    player,
                    Some(npc),
                    &[
                        "I'd like to access my bank account please",
                        "What is this place?",
                        "I'd like to inquire about bank pins",
                        "I'd like to collect my items from auction",
                    ],
                )
                .await?;
            } else if player.get_bank_pin_option(cx)? {
                menu = multi(
                    cx,
                    player,
                    Some(npc),
                    &[
                        "I'd like to access my bank account please",
                        "What is this place?",
                        "I'd like to inquire about bank pins",
                    ],
                )
                .await?;
            } else if nn(&config(cx)?)?.spawn_auction_npcs(cx)? {
                menu = multi(
                    cx,
                    player,
                    Some(npc),
                    &[
                        "I'd like to access my bank account please",
                        "What is this place?",
                        "I'd like to collect my items from auction",
                    ],
                )
                .await?;
            } else {
                menu =
                    multi(cx, player, Some(npc), &["I'd like to access my bank account please", "What is this place?"])
                        .await?;
            }
            if menu == 0 {
                if player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
                    player.message(cx, Some("As an Ultimate Ironman, you cannot use the bank."))?;
                    return Ok(());
                }
                // bankers outside of bank should not allow you to open bank.
                if !nn(&npc.get_location(cx)?)?.is_in_bank(cx, nn(&config(cx)?)?.based_map_data(cx)?)? {
                    npc.walk_to_respawn(cx)?; // not known to be authentic.
                    return Ok(());
                }
                if validatebankpin(cx, player, Some(npc)).await? {
                    if npc.get_id(cx)? == NpcId::GNOME_BANKER.id() {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[Some(player.get_text(cx, "BankersGnomeBankerAbsolutely")?)],
                        )
                        .await?;
                    } else {
                        npcsay(cx, Some(player), Some(npc), &[Some(player.get_text(cx, "BankersRegularCertainly")?)])
                            .await?;
                    }
                    if (!nn(&config(cx)?)?.coin_bank(cx)?)
                        && player.get_client_limitations(cx)?.supports_item_bank(cx)?
                    {
                        player.set_accessing_bank(cx, true)?;
                        action_sender::show_bank(cx, player)?;
                    } else {
                        self.show_coin_bank(cx, player, npc).await?;
                    }
                }
            } else if menu == 1 {
                if npc.get_id(cx)? == NpcId::GNOME_BANKER.id() {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "well it's the tree gnome bank off course",
                            "a lot of custom passes through here",
                            "so a bank is essential in encouraging visitors",
                        ],
                    )
                    .await?;
                } else {
                    let is_bank_of_varrock: bool =
                        nn(&config(cx)?)?.coin_bank(cx)? || (player.get_client_version(cx)? < 119);
                    if is_bank_of_varrock {
                        npcsay(cx, Some(player), Some(npc), &["This is the bank of Varrock"]).await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["This is a branch of the bank of Runescape", "We have branches in many towns"],
                        )
                        .await?;
                    }
                    let options: List<String> = List::new();
                    options.add("And what do you do?".to_string());
                    if !is_bank_of_varrock {
                        options.add("Didn't you used to be called the bank of Varrock".to_string());
                    }
                    let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
                    let branch_menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(npc),
                        false,
                        &options.to_array_into(&final_options).to_vec(),
                    )
                    .await?; //do not send over
                    if branch_menu == 0 {
                        say(cx, Some(player), Some(npc), &["And what do you do?"]).await?;
                        if (!nn(&config(cx)?)?.coin_bank(cx)?)
                            && player.get_client_limitations(cx)?.supports_item_bank(cx)?
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "We will look after your items and money for you",
                                    "So leave your valuables with us if you want to keep them safe",
                                ],
                            )
                            .await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "We will look after your money for you",
                                    "So leave your valuable with us if you want to keep it safe",
                                ],
                            )
                            .await?;
                        }
                    } else if (branch_menu == 1) && (!is_bank_of_varrock) {
                        say(cx, Some(player), Some(npc), &["Didn't you used to be called the bank of Varrock?"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Yes we did, but people kept on coming into our branches outside of varrock",
                                "And telling us our signs were wrong",
                                "As if we didn't know what town we were in or something!",
                            ],
                        )
                        .await?;
                    }
                }
            } else if (menu == 2) && player.get_bank_pin_option(cx)? {
                let mut bank_pin_menu: i32 = 0;
                if nn(&config(cx)?)?.want_custom_sprites(cx)? || player.get_bank_pin_opt_in(cx)? {
                    bank_pin_menu =
                        multi_player_strs(cx, player, &["Set a bank pin", "Change bank pin", "Delete bank pin"])
                            .await?;
                } else {
                    bank_pin_menu = multi_player_strs(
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
                if bank_pin_menu == 0 {
                    if !player.is_using_custom_client(cx)? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["ok but i have to warn you that this is going to be pretty annoying."],
                        )
                        .await?;
                    }
                    let _ = setbankpin(cx, player, npc).await?;
                } else if bank_pin_menu == 1 {
                    let _ = changebankpin(cx, player, npc).await?;
                } else if bank_pin_menu == 2 {
                    let _ = removebankpin(cx, player, npc).await?;
                } else if ((bank_pin_menu == 3) && (!nn(&config(cx)?)?.want_custom_sprites(cx)?))
                    && (!player.get_bank_pin_opt_in(cx)?)
                {
                    if bankpinoptout(cx, player, npc, true).await? {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You have successfully opted out of even THE MENTION of a bank pin."),
                        )?;
                    }
                }
            } else if ((menu == 2) || (menu == 3)) && nn(&config(cx)?)?.spawn_auction_npcs(cx)? {
                if validatebankpin(cx, player, Some(npc)).await? {
                    nn(&player.get_world(cx)?.get_market(cx)?)?.add_player_collect_items_task(cx, player)?;
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for Bankers {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(((((!player.is_using_custom_client(cx)?)
            && in_array(cx, npc.get_id(cx)?, Some(Arr::of(Bankers::BANKERS)))?)
            && item.get_noted(cx)?)
            || ((in_array(cx, npc.get_id(cx)?, Some(Arr::of(Bankers::BANKERS)))?
                && player.get_world(cx)?.get_server(cx)?.get_config(cx)?.right_click_bank(cx)?)
                && (!fastrsc_java::string::to_lower_case(
                    &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                )
                .ends_with("cracker"))))
            || (in_array(cx, npc.get_id(cx)?, Some(Arr::of(Bankers::BANKERS)))?
                && fastrsc_java::string::to_lower_case(
                    &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                )
                .contains("key")));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_noted(cx)? && (!player.is_using_custom_client(cx)?) {
                npcsay(cx, Some(player), Some(npc), &["Is that a Shantay pass?"]).await?;
                npcsay(cx, Some(player), Some(npc), &["What do you want me to do with this?"]).await?;
                say(cx, Some(player), Some(npc), &["Yeah it is, but look at the back."]).await?;
                delay(cx, 1).await?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("The Banker flips the paper over to examine the other side."),
                )?;
                delay(cx, 4).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[Some(text::format(
                        "Ohhh, it's %d noted %s",
                        &[
                            Arg::Int(item.get_amount(cx)?),
                            Arg::Str(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?),
                        ],
                    )?)],
                )
                .await?;
                npcsay(cx, Some(player), Some(npc), &["I can take these from you."]).await?;
                say(cx, Some(player), Some(npc), &["Thankyou"]).await?;
                if nn(&player.get_bank(cx)?)?.can_hold(cx, item)? {
                    if player.get_carried_items(cx)?.remove(cx, Some(item))? > ((-1) as i64) {
                        if nn(&player.get_bank(cx)?)?.add_item_bool(cx, item, false)? {
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some(&format!(
                                    "The {} {}{}",
                                    item.get_amount(cx)?,
                                    nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                                    text::format(
                                        " %s added to your bank",
                                        &[Arg::Str(
                                            &(if item.get_amount(cx)? == 1 {
                                                "is".to_string()
                                            } else {
                                                "are".to_string()
                                            })
                                        ),]
                                    )?
                                )),
                            )?;
                        } else {
                            npcsay(cx, Some(player), Some(npc), &["..."]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["actually nevermind. idk what happened but i can't do it right now."],
                            )
                            .await?;
                            say(cx, Some(player), Some(npc), &["ok i understand. can I have my stuff back?"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["of course"]).await?;
                            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(item))?;
                        }
                    }
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["actually nevermind. Sorry, but you just don't have room for this right now."],
                    )
                    .await?;
                    delay(cx, 1).await?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Your bank seems to be too full to deposit these notes at this time."),
                    )?;
                }
            } else if fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
                .contains("key")
                && player.get_bank_pin_opt_out(cx)?
            {
                if !fastrsc_java::string::to_lower_case(&nn(&nn(&npc.get_def(cx)?)?.get_name(cx)?)?).contains("gundai")
                {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("There is a twinkle in the banker's eye"),
                    )?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), Some(npc), &["Ah, you want to re-enable bank pins!"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["I knew you had good common sense!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["We're very glad at the Bank of Runescape to offer this enhanced security feature to you."],
                    )
                    .await?;
                }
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
            } else if player.get_world(cx)?.get_server(cx)?.get_config(cx)?.right_click_bank(cx)? {
                if !player.get_qol_opt_out(cx)? {
                    self.quick_feature(cx, npc, player, false).await?;
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Using an item on a banker to open the bank is a QoL feature which you are opted out of."),
                    )?;
                }
            }
            Ok(())
        })
    }
}
