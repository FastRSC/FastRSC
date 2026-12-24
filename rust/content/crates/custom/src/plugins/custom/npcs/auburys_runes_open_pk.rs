// Translated from fastrsc/content/plugins/custom/npcs/AuburysRunesOpenPk.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::quests::members::rune_mysteries::RuneMysteries;

pub struct AuburysRunesOpenPk {
    me: Weak<AuburysRunesOpenPk>,
    pub shop: Field<Shop>,
}
impl AuburysRunesOpenPk {
    pub fn new(cx: &Cx) -> Result<Rc<AuburysRunesOpenPk>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            500,
            100,
            70,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::FIRE_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::WATER_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::AIR_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::EARTH_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::MIND_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::BODY_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::CHAOS_RUNE.id(), 50000)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| AuburysRunesOpenPk { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<AuburysRunesOpenPk> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for AuburysRunesOpenPk {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for AuburysRunesOpenPk {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let aubury: Option<Npc> = player.get_world(cx)?.get_npc(
                cx,
                n.get_id(cx)?,
                player.get_x(cx)? - 2,
                player.get_x(cx)? + 2,
                player.get_y(cx)? - 2,
                player.get_y(cx)? + 2,
            )?;
            if aubury.is_none() {
                return Ok(());
            }
            if (fastrsc_java::string::equals_ignore_case(&command, "Trade")
                || (fastrsc_java::string::to_lower_case(&command).contains("trade")
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)?
                        > (-1))))
                && nn(&config(cx)?)?.right_click_trade(cx)?
            {
                if !player.get_qol_opt_out(cx)? {
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Right click trading is a QoL feature which you are opted out of."),
                    )?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Consider using an original RSC client so that you don't see the option."),
                    )?;
                }
            } else {
                RuneMysteries::aubury_dialog(cx, player, n).await?;
            }
            Ok(())
        })
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        let runecraft: bool = player.get_config(cx)?.want_runecraft(cx)?
            && fastrsc_java::string::to_lower_case(&command).contains("teleport");
        let trade: bool = fastrsc_java::string::equals_ignore_case(&command, "Trade");
        return Ok((player.get_config(cx)?.want_openpk_points(cx)? && (n.get_id(cx)? == NpcId::AUBURY.id()))
            && (runecraft || trade));
    }
}
impl TalkNpcTrigger for AuburysRunesOpenPk {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(player.get_config(cx)?.want_openpk_points(cx)? && (n.get_id(cx)? == NpcId::AUBURY.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let menu: List<String> = List::new();
            menu.add("Yes please".to_string());
            menu.add("Oh it's a rune shop. No thank you, then.".to_string());
            if nn(&config(cx)?)?.want_runecraft(cx)? {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? == 2 {
                    menu.add("I've been sent here with a package for you.".to_string());
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? == 3
                {
                    menu.add("Rune mysteries".to_string());
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)?
                    == (-1)
                {
                    menu.add("Teleport to rune stone mine".to_string());
                }
            }
            npcsay(cx, Some(player), Some(n), &["Do you want to buy some runes?"]).await?;
            let opt: i32 = multi_player_npc_bool_strs(cx, player, Some(n), false, &menu.to_array().to_vec()).await?;
            if opt == 0 {
                say(cx, Some(player), Some(n), &["Yes Please"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if opt == 1 {
                say(cx, Some(player), Some(n), &["Oh it's a rune shop. No thank you, then"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Well if you find someone who does want runes,", "send them my way"],
                )
                .await?;
            } else if opt == 2 {
                RuneMysteries::aubury_dialog(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
