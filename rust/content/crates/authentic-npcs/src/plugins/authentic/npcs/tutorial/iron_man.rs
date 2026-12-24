// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/IronMan.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifbankorheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::setbankpin;
use fastrsc_content_api::api::plugins::functions::validatebankpin;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

/// The static fields of `IronMan` that are no constants, one set per world.
pub struct IronManStatics {
    pub logger: Field<Logger>,
}
impl Statics for IronManStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"IronMan".to_string())?;
        Ok(IronManStatics { logger: Field::new(st_logger) })
    }
}
pub struct IronMan {
    me: Weak<IronMan>,
    pub ironman_armour_pieces: Field<Arr<i32>>,
}
impl IronMan {
    pub const IRON_MAN: i32 = NpcId::IRONMAN.id();
    pub const ULTIMATE_IRON_MAN: i32 = NpcId::ULTIMATE_IRONMAN.id();
    pub const HARDCORE_IRON_MAN: i32 = NpcId::HARDCORE_IRONMAN.id();
    pub fn new(cx: &Cx) -> Result<Rc<IronMan>> {
        #[allow(unused_mut)]
        let mut this_ironman_armour_pieces: Arr<i32> = arr![
            ItemId::IRONMAN_HELM.id(),
            ItemId::IRONMAN_PLATEBODY.id(),
            ItemId::IRONMAN_PLATE_TOP.id(),
            ItemId::IRONMAN_PLATELEGS.id(),
            ItemId::IRONMAN_PLATED_SKIRT.id(),
            ItemId::ULTIMATE_IRONMAN_HELM.id(),
            ItemId::ULTIMATE_IRONMAN_PLATEBODY.id(),
            ItemId::ULTIMATE_IRONMAN_PLATE_TOP.id(),
            ItemId::ULTIMATE_IRONMAN_PLATELEGS.id(),
            ItemId::ULTIMATE_IRONMAN_PLATED_SKIRT.id(),
            ItemId::HARDCORE_IRONMAN_HELM.id(),
            ItemId::HARDCORE_IRONMAN_PLATEBODY.id(),
            ItemId::HARDCORE_IRONMAN_PLATE_TOP.id(),
            ItemId::HARDCORE_IRONMAN_PLATELEGS.id(),
            ItemId::HARDCORE_IRONMAN_PLATED_SKIRT.id(),
        ];
        Ok(Rc::new_cyclic(|me| IronMan {
            me: me.clone(),
            ironman_armour_pieces: Field::new(this_ironman_armour_pieces),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<IronMan> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn armour_option(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if (!player.is_iron_man(cx, IronmanMode::Ironman.id())?)
            && ((!player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                && (!player.is_iron_man(cx, IronmanMode::Hardcore.id())?))
        {
            npcsay(cx, Some(player), Some(n), &["You're not an Ironman.", "Our armour is only for them."]).await?;
        } else {
            if nn(&player.get_location(cx)?)?.on_tutorial_island(cx)? {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["We'll give you your armour once you're off this island.", "Come and see us in Lumbridge."],
                )
                .await?;
            } else {
                if self.missing_armour(cx, player, ArmourPart::ANY)? {
                    if self.missing_armour(cx, player, ArmourPart::HELM)? {
                        let mut item_id: i32 = self.get_armour_id(cx, ArmourPart::HELM, player.get_iron_man(cx)?)?;
                        give(cx, Some(player), item_id, 1)?;
                        mes(
                            cx,
                            &[format!(
                                "{} gives you a {}",
                                jstr(&nn(&n.get_def(cx)?)?.get_name(cx)?),
                                nn(&Item::new(cx, item_id)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                            .as_str()],
                        )?;
                        delay(cx, 3).await?;
                    }
                    if self.missing_armour(cx, player, ArmourPart::BODY)? {
                        let mut item_id: i32 = 0;
                        if !player.is_male(cx)? {
                            npcsay(cx, Some(player), Some(n), &["Would you prefer a platebody or a plate top?"])
                                .await?;
                            let option: i32 =
                                multi(cx, player, Some(n), &["Platebody please", "Plate top please"]).await?;
                            if option == 0 {
                                item_id = self.get_armour_id(cx, ArmourPart::BODY, player.get_iron_man(cx)?)?;
                            } else if option == 1 {
                                item_id = self.get_armour_id(cx, ArmourPart::TOP, player.get_iron_man(cx)?)?;
                            } else {
                                return Ok(());
                            }
                        } else {
                            item_id = self.get_armour_id(cx, ArmourPart::BODY, player.get_iron_man(cx)?)?;
                        }
                        give(cx, Some(player), item_id, 1)?;
                        mes(
                            cx,
                            &[format!(
                                "{} gives you a {}",
                                jstr(&nn(&n.get_def(cx)?)?.get_name(cx)?),
                                nn(&Item::new(cx, item_id)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                            .as_str()],
                        )?;
                        delay(cx, 3).await?;
                    }
                    if self.missing_armour(cx, player, ArmourPart::LEGS)? {
                        let mut item_id: i32 = 0;
                        npcsay(cx, Some(player), Some(n), &["Would you prefer platelegs or a plated skirt?"]).await?;
                        let option: i32 =
                            multi(cx, player, Some(n), &["Platelegs please", "Plated skirt please"]).await?;
                        if option == 0 {
                            item_id = self.get_armour_id(cx, ArmourPart::LEGS, player.get_iron_man(cx)?)?;
                        } else if option == 1 {
                            item_id = self.get_armour_id(cx, ArmourPart::SKIRT, player.get_iron_man(cx)?)?;
                        } else {
                            return Ok(());
                        }
                        give(cx, Some(player), item_id, 1)?;
                        mes(
                            cx,
                            &[format!(
                                "{} gives you a {}",
                                jstr(&nn(&n.get_def(cx)?)?.get_name(cx)?),
                                nn(&Item::new(cx, item_id)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                            .as_str()],
                        )?;
                        delay(cx, 3).await?;
                    }
                    npcsay(cx, Some(player), Some(n), &["There you go. Wear it with pride."]).await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["I think you've already got the whole set."]).await?;
                }
            }
        }
        Ok(())
    }
    pub fn missing_armour(&self, cx: &Cx, player: Player, part: ArmourPart) -> Result<bool> {
        let mut missing_helm: bool = false;
        let mut missing_body: bool = false;
        let mut missing_legs: bool = false;
        if (part == ArmourPart::HELM) || (part == ArmourPart::ANY) {
            missing_helm =
                !ifbankorheld(cx, player, self.get_armour_id(cx, ArmourPart::HELM, player.get_iron_man(cx)?)?)?;
        }
        if (part == ArmourPart::BODY) || (part == ArmourPart::ANY) {
            missing_body =
                (!ifbankorheld(cx, player, self.get_armour_id(cx, ArmourPart::BODY, player.get_iron_man(cx)?)?)?)
                    && (!ifbankorheld(cx, player, self.get_armour_id(cx, ArmourPart::TOP, player.get_iron_man(cx)?)?)?);
        }
        if (part == ArmourPart::LEGS) || (part == ArmourPart::ANY) {
            missing_legs =
                (!ifbankorheld(cx, player, self.get_armour_id(cx, ArmourPart::LEGS, player.get_iron_man(cx)?)?)?)
                    && (!ifbankorheld(
                        cx,
                        player,
                        self.get_armour_id(cx, ArmourPart::SKIRT, player.get_iron_man(cx)?)?,
                    )?);
        }
        return Ok((missing_helm || missing_body) || missing_legs);
    }
    pub fn get_armour_id(&self, cx: &Cx, part: ArmourPart, ironman_mode: i32) -> Result<i32> {
        match part {
            ArmourPart::HELM => {
                if ironman_mode == IronmanMode::Ironman.id() {
                    return Ok(ItemId::IRONMAN_HELM.id());
                } else if ironman_mode == IronmanMode::Ultimate.id() {
                    return Ok(ItemId::ULTIMATE_IRONMAN_HELM.id());
                } else if ironman_mode == IronmanMode::Hardcore.id() {
                    return Ok(ItemId::HARDCORE_IRONMAN_HELM.id());
                }
            }
            ArmourPart::BODY => {
                if ironman_mode == IronmanMode::Ironman.id() {
                    return Ok(ItemId::IRONMAN_PLATEBODY.id());
                } else if ironman_mode == IronmanMode::Ultimate.id() {
                    return Ok(ItemId::ULTIMATE_IRONMAN_PLATEBODY.id());
                } else if ironman_mode == IronmanMode::Hardcore.id() {
                    return Ok(ItemId::HARDCORE_IRONMAN_PLATEBODY.id());
                }
            }
            ArmourPart::TOP => {
                if ironman_mode == IronmanMode::Ironman.id() {
                    return Ok(ItemId::IRONMAN_PLATE_TOP.id());
                } else if ironman_mode == IronmanMode::Ultimate.id() {
                    return Ok(ItemId::ULTIMATE_IRONMAN_PLATE_TOP.id());
                } else if ironman_mode == IronmanMode::Hardcore.id() {
                    return Ok(ItemId::HARDCORE_IRONMAN_PLATE_TOP.id());
                }
            }
            ArmourPart::LEGS => {
                if ironman_mode == IronmanMode::Ironman.id() {
                    return Ok(ItemId::IRONMAN_PLATELEGS.id());
                } else if ironman_mode == IronmanMode::Ultimate.id() {
                    return Ok(ItemId::ULTIMATE_IRONMAN_PLATELEGS.id());
                } else if ironman_mode == IronmanMode::Hardcore.id() {
                    return Ok(ItemId::HARDCORE_IRONMAN_PLATELEGS.id());
                }
            }
            ArmourPart::SKIRT => {
                if ironman_mode == IronmanMode::Ironman.id() {
                    return Ok(ItemId::IRONMAN_PLATED_SKIRT.id());
                } else if ironman_mode == IronmanMode::Ultimate.id() {
                    return Ok(ItemId::ULTIMATE_IRONMAN_PLATED_SKIRT.id());
                } else if ironman_mode == IronmanMode::Hardcore.id() {
                    return Ok(ItemId::HARDCORE_IRONMAN_PLATED_SKIRT.id());
                }
            }
            _ => {}
        }
        return Ok(-1);
    }
}
impl OpNpcTrigger for IronMan {
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        return Ok(((n.get_id(cx)? == IronMan::IRON_MAN) || (n.get_id(cx)? == IronMan::ULTIMATE_IRON_MAN))
            || ((n.get_id(cx)? == IronMan::HARDCORE_IRON_MAN)
                && fastrsc_java::string::equals_ignore_case(&command, "Armour")));
    }
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !nn(&config(cx)?)?.spawn_iron_man_npcs(cx)? {
                return Ok(());
            }
            if ((n.get_id(cx)? == IronMan::IRON_MAN) || (n.get_id(cx)? == IronMan::ULTIMATE_IRON_MAN))
                || ((n.get_id(cx)? == IronMan::HARDCORE_IRON_MAN)
                    && fastrsc_java::string::equals_ignore_case(&command, "Armour"))
            {
                self.armour_option(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for IronMan {
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if data_conversions::in_array(cx, Some(self.ironman_armour_pieces.get()), item.get_id(cx)?)? {
                player.message(cx, Some("I'd better speak to an Ironman Npc for a replacement"))?;
            }
            Ok(())
        })
    }
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(data_conversions::in_array(cx, Some(self.ironman_armour_pieces.get()), i.get_id(cx)?)?);
    }
}
impl TalkNpcTrigger for IronMan {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !player.get_config(cx)?.spawn_iron_man_npcs(cx)? {
                player.set_suspicious_player(cx, true, "trying to talk to ironman npc when config is disabled.")?;
                return Ok(());
            }
            if nn(&player.get_attribute::<bool>(cx, "ironman_delete", Some(false))?)? {
                // Change mode/status
                player.set_attribute(cx, "ironman_delete", Obj::from(false))?;
                if player.get_cache(cx)?.has_key(cx, Some("bank_pin"))? {
                    mes_npc_strs(cx, Some(npc), &["Enter your Bank PIN to downgrade your Ironman status."])?;
                    delay(cx, 2).await?;
                    if !validatebankpin(cx, player, Some(npc)).await? {
                        action_sender::send_iron_man_interface(cx, player)?;
                        return Ok(());
                    }
                }
                let mode: i32 = nn(&player.get_attribute_str::<_>(cx, "ironman_mode_new")?)?;
                if mode == (-1) {
                    return Ok(());
                }
                mes(cx, &["Are you sure you wish to downgrade your Ironman status?"])?;
                // Confirmation for downgrading Ironman status
                let confirmation: i32 = multi_player_strs(
                    cx,
                    player,
                    &[
                        "Yes, I am sure, please downgrade my Ironman status.",
                        "No, I changed my mind, keep my Ironman status.",
                    ],
                )
                .await?;
                // 0
                // 1
                match confirmation {
                    0 => {
                        // Confirm downgrade
                        player.set_iron_man(cx, mode)?;
                        player.set_attribute(cx, "ironman_mode", Obj::from(mode))?;
                        player.message(cx, Some("You have downgraded your Ironman status."))?;
                    } // Cancel downgrade
                    _ => {
                        player.message(cx, Some("You have chosen to keep your current Ironman status."))?;
                    }
                }
                return Ok(());
            }
            if nn(&player.get_attribute::<bool>(cx, "ironman_pin", Some(false))?)? {
                // Change deactivation status
                player.set_attribute(cx, "ironman_pin", Obj::from(false))?;
                mes_npc_strs(cx, Some(npc), &["You'll need to set a Bank PIN for that."])?;
                delay(cx, 2).await?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Okay, let me set a PIN.", "No, I don't want a Bank PIN."]).await?;
                // 0
                // 1
                match menu {
                    0 => {
                        if !setbankpin(cx, player, npc).await? {
                            return Ok(());
                        }
                        player.set_iron_man_restriction(cx, 0)?;
                        action_sender::send_iron_man_mode(cx, player)?;
                        action_sender::send_iron_man_interface(cx, player)?;
                    }
                    1 => {
                        action_sender::send_iron_man_interface(cx, player)?;
                    }
                    _ => {}
                }
                return Ok(());
            }
            let mut greeting: String;
            if player.is_iron_man(cx, IronmanMode::Ironman.id())? {
                greeting = "Hail, Ironman!".to_string();
            } else if player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
                greeting = "Hail, Ultimate Ironman!".to_string();
            } else if player.is_iron_man(cx, IronmanMode::Hardcore.id())? {
                greeting = "Hail, Hardcore Ironman!".to_string();
            } else {
                greeting =
                    text::format("Hello, %s. We're the Ironman tutors.", &[Arg::Str(&player.get_username(cx)?)])?;
            }
            npcsay(cx, Some(player), Some(npc), &[Some(greeting.clone())]).await?;
            npcsay(cx, Some(player), Some(npc), &["What can we do for you?"]).await?;
            let menu: i32 = multi(
                cx,
                player,
                Some(npc),
                &[
                    Some("Tell me about Iron Men.".to_string()),
                    Some(format!(
                        "I'd like to {} my Ironman mode.",
                        (if nn(&player.get_location(cx)?)?.on_tutorial_island(cx)? {
                            "change".to_string()
                        } else {
                            "review".to_string()
                        })
                    )),
                    Some("Have you any armour for me, please?".to_string()),
                    Some("I'm fine, thanks.".to_string()),
                ],
            )
            .await?;
            // 0
            // 1
            // 2
            // 3
            match menu {
                0 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "When you play as an Ironman, you do everything",
                            "for yourself. You don't trade with other players, or take",
                            "their items, or accept their help.",
                            "As an Ironman, you choose to have these restrictions",
                            "imposed on you, so everyone knows you're doing it",
                            "properly.",
                            "If you think you have what it takes, you can choose to",
                            "become a Hardcore Ironman",
                            "In addition to the standard restrictions,",
                            "Hardcore Iron Men only have one life.",
                            "In the event of a dangerious death, your Hardcore Iron Men status",
                            "will be downgraded to that of a standard Ironman, and your",
                            "stats will be frozen on the Hardcore Ironman hiscores.",
                            "For the ultimate challenge, you can choose to become",
                            "an Ultimate Ironman.",
                            "In addition to the standard restrictions, Ultimate Iron",
                            "Men are blocked from using the bank, and they drop all",
                            "their items when they die.",
                            "While you're on Tutorial Island, you can switch freely",
                            "between being a standard Ironman, an Ultimate Ironman,",
                            "a Hardcore Ironman or a normal player.",
                            "Once you've left this island, you'll be able to find us in",
                            "Lumbridge, but we'll only let you switch your",
                            "restrictions downwards, not upwards.",
                            "So we will let Hardcore Iron Men or Ultimate Iron Men",
                            "downgrade to a standard Iron Men,",
                            "and we'll let either Ironman types of Ironman become normal players.",
                        ],
                    )
                    .await?;
                }
                1 => {
                    action_sender::send_iron_man_interface(cx, player)?;
                }
                2 => {
                    self.armour_option(cx, player, npc).await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == IronMan::IRON_MAN) || (n.get_id(cx)? == IronMan::ULTIMATE_IRON_MAN))
            || (n.get_id(cx)? == IronMan::HARDCORE_IRON_MAN));
    }
}
java_enum!(ArmourPart { ANY, HELM, BODY, TOP, LEGS, SKIRT });
impl ArmourPart {}
