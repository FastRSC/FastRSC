// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Auctioneers.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::npc::npc_interaction::NpcInteraction;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::validatebankpin;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `Auctioneers` that are no constants, one set per world.
pub struct AuctioneersStatics {
    pub logger: Field<Logger>,
}
impl Statics for AuctioneersStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"Auctioneers".to_string())?;
        Ok(AuctioneersStatics { logger: Field::new(st_logger) })
    }
}
pub struct Auctioneers {
    me: Weak<Auctioneers>,
}
impl Auctioneers {
    pub const AUCTIONEER: i32 = NpcId::AUCTIONEER.id();
    pub const AUCTION_CLERK: i32 = NpcId::AUCTION_CLERK.id();
    pub fn new(cx: &Cx) -> Result<Rc<Auctioneers>> {
        Ok(Rc::new_cyclic(|me| Auctioneers { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Auctioneers> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpNpcTrigger for Auctioneers {
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        if (n.get_id(cx)? == Auctioneers::AUCTIONEER) && fastrsc_java::string::equals_ignore_case(&command, "Auction") {
            return Ok(true);
        }
        if (n.get_id(cx)? == Auctioneers::AUCTION_CLERK)
            && (fastrsc_java::string::equals_ignore_case(&command, "Teleport")
                || fastrsc_java::string::equals_ignore_case(&command, "Auction"))
        {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_total_level(cx)? < 100 {
                player.message(cx, Some("You must have over 100 total skill to use the auction house."))?;
                return Ok(());
            }
            if n.get_id(cx)? == Auctioneers::AUCTIONEER {
                let auctioneer: Option<Npc> = player.get_world(cx)?.get_npc(
                    cx,
                    Auctioneers::AUCTIONEER,
                    player.get_x(cx)? - 2,
                    player.get_x(cx)? + 2,
                    player.get_y(cx)? - 2,
                    player.get_y(cx)? + 2,
                )?;
                if auctioneer.is_none() {
                    return Ok(());
                }
                if fastrsc_java::string::equals_ignore_case(&command, "Auction") {
                    if ((player.is_iron_man(cx, IronmanMode::Ironman.id())?
                        || player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                        || player.is_iron_man(cx, IronmanMode::Hardcore.id())?)
                        || player.is_iron_man(cx, IronmanMode::Transfer.id())?
                    {
                        player.message(cx, Some("As an Ironman, you cannot use the Auction."))?;
                        return Ok(());
                    }
                    if validatebankpin(cx, player, Some(n)).await? {
                        player.message(
                            cx,
                            Some(&format!(
                                "Welcome to the auction house {}!",
                                (if player.is_male(cx)? { "Sir".to_string() } else { "Miss".to_string() })
                            )),
                        )?;
                        player.set_attribute(cx, "auctionhouse", Obj::from(true))?;
                        action_sender::send_open_auction_house(cx, Some(player))?;
                    }
                }
            } else if n.get_id(cx)? == Auctioneers::AUCTION_CLERK {
                let auction_clerk: Option<Npc> = player.get_world(cx)?.get_npc(
                    cx,
                    Auctioneers::AUCTION_CLERK,
                    player.get_x(cx)? - 2,
                    player.get_x(cx)? + 2,
                    player.get_y(cx)? - 2,
                    player.get_y(cx)? + 2,
                )?;
                if auction_clerk.is_none() {
                    return Ok(());
                }
                if fastrsc_java::string::equals_ignore_case(&command, "Auction") {
                    if ((player.is_iron_man(cx, IronmanMode::Ironman.id())?
                        || player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                        || player.is_iron_man(cx, IronmanMode::Hardcore.id())?)
                        || player.is_iron_man(cx, IronmanMode::Transfer.id())?
                    {
                        player.message(cx, Some("As an Ironman, you cannot use the Auction."))?;
                        return Ok(());
                    }
                    if validatebankpin(cx, player, Some(n)).await? {
                        player.message(
                            cx,
                            Some(&format!(
                                "Welcome to the auction house {}!",
                                (if player.is_male(cx)? { "Sir".to_string() } else { "Miss".to_string() })
                            )),
                        )?;
                        player.set_attribute(cx, "auctionhouse", Obj::from(true))?;
                        action_sender::send_open_auction_house(cx, Some(player))?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "Teleport") {
                    let interaction: NpcInteraction = NpcInteraction::NPC_TALK_TO;
                    NpcInteraction::set_interactions(cx, Some(n), Some(player), interaction)?;
                    mes_npc_strs(cx, Some(n), &["Would you like to be teleport to Varrock centre for 1000 gold?"])?;
                    delay(cx, 2).await?;
                    let yes_or_no: i32 = multi_player_strs(cx, player, &["Yes please!", "No thanks."]).await?;
                    if yes_or_no == 0 {
                        if ifheld(cx, player, ItemId::COINS.id(), 1000)? {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 1000)?))?;
                            player.teleport(cx, 133, 508)?;
                            player.message(cx, Some("You have been teleported to the Varrock Centre"))?;
                        } else {
                            player.message(cx, Some("You don't seem to have enough coins"))?;
                        }
                    } else if yes_or_no == 1 {
                        player.message(cx, Some("You decide to stay where you are located."))?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for Auctioneers {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        if npc.get_id(cx)? == Auctioneers::AUCTIONEER {
            return Ok(true);
        }
        if npc.get_id(cx)? == Auctioneers::AUCTION_CLERK {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(npc), &["Hello"]).await?;
            let mut menu: i32 = 0;
            if npc.get_id(cx)? == Auctioneers::AUCTION_CLERK {
                menu = multi(
                    cx,
                    player,
                    Some(npc),
                    &["I'd like to browse the auction house", "Can you teleport me to Varrock Centre"],
                )
                .await?;
            } else {
                menu = multi(cx, player, Some(npc), &["I'd like to browse the auction house"]).await?;
            }
            if menu == 0 {
                if ((player.is_iron_man(cx, IronmanMode::Ironman.id())?
                    || player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                    || player.is_iron_man(cx, IronmanMode::Hardcore.id())?)
                    || player.is_iron_man(cx, IronmanMode::Transfer.id())?
                {
                    player.message(cx, Some("As an Ironman, you cannot use the Auction."))?;
                    return Ok(());
                }
                if player.get_total_level(cx)? < 100 {
                    npcsay(cx, Some(player), Some(npc), &["Sorry, you don't seem trustworthy enough yet."]).await?;
                    delay_none(cx).await?;
                    mes(cx, &["You must have over 100 total skill to use the auction house."])?;
                    return Ok(());
                }
                if validatebankpin(cx, player, Some(npc)).await? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[Some(format!(
                            "Certainly {}",
                            (if player.is_male(cx)? { "Sir".to_string() } else { "Miss".to_string() })
                        ))],
                    )
                    .await?;
                    player.set_attribute(cx, "auctionhouse", Obj::from(true))?;
                    action_sender::send_open_auction_house(cx, Some(player))?;
                }
            } else if menu == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        Some(format!(
                            "Yes of course {}",
                            (if player.is_male(cx)? { "Sir".to_string() } else { "Miss".to_string() })
                        )),
                        Some("the costs is 1,000 coins".to_string()),
                    ],
                )
                .await?;
                let t_menu: i32 = multi(cx, player, Some(npc), &["Teleport me", "I'll stay here"]).await?;
                if t_menu == 0 {
                    if ifheld(cx, player, ItemId::COINS.id(), 1000)? {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 1000)?))?;
                        player.teleport(cx, 133, 508)?;
                    } else {
                        player.message(cx, Some("You don't seem to have enough coins"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
