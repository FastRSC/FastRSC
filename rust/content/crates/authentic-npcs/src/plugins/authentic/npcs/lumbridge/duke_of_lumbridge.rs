// Translated from fastrsc/content/plugins/authentic/npcs/lumbridge/DukeOfLumbridge.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_lumbridge_carol::ALumbridgeCarol;
use fastrsc_content_common::plugins::custom::quests::members::rune_mysteries::RuneMysteries;

pub struct DukeOfLumbridge {
    me: Weak<DukeOfLumbridge>,
}
impl DukeOfLumbridge {
    pub fn new(cx: &Cx) -> Result<Rc<DukeOfLumbridge>> {
        Ok(Rc::new_cyclic(|me| DukeOfLumbridge { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DukeOfLumbridge> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for DukeOfLumbridge {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.a_lumbridge_carol(cx)? && ALumbridgeCarol::in_party_room(cx, n)? {
                ALumbridgeCarol::party_dialogue(cx, player, n).await?;
                return Ok(());
            }
            npcsay(cx, Some(player), Some(n), &["Greetings welcome to my castle"]).await?;
            let menu: List<String> = List::new();
            let quests: String = "Have you any quests for me?".to_string();
            let money: String = "Where can I find money?".to_string();
            let rune_mysteries: String = "Rune mysteries".to_string();
            let anti_dragon_breath_shield: String =
                "I seek a shield that will protect me from dragon breath".to_string();
            let mut christmas: String = "".to_string();
            menu.add(quests.clone());
            menu.add(money.clone());
            if nn(&config(cx)?)?.want_runecraft(cx)? {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? > 0 {
                    menu.add(rune_mysteries.clone());
                }
            }
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? >= 2)
                || ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? < 0)
                    && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::ANTI_DRAGON_BREATH_SHIELD.id(),
                        None,
                    )?))
            {
                menu.add_at(0, anti_dragon_breath_shield.clone())?;
            }
            if nn(&config(cx)?)?.a_lumbridge_carol(cx)? {
                let stage: i32 = ALumbridgeCarol::get_stage(cx, player)?;
                if stage == ALumbridgeCarol::NOT_STARTED {
                    christmas = "You look like you haven't slept".to_string();
                } else if stage == ALumbridgeCarol::GHOST_STORY {
                    christmas = "What did the spirits want?".to_string();
                } else if stage == ALumbridgeCarol::READ_BOOK {
                    christmas = "I read your journal".to_string();
                } else if stage == ALumbridgeCarol::RECEIVED_PARCHMENT {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::APOLOGY_LETTER.id())? {
                        christmas = "I have finished writing the letter".to_string();
                    } else if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::DUKE_PARCHMENT.id())? {
                        christmas = "I lost the parchment you gave me".to_string();
                    }
                } else if stage == ALumbridgeCarol::LETTER_DELIVERY {
                    christmas = "About the apology letter...".to_string();
                } else if stage == ALumbridgeCarol::DELIVERED_LETTER {
                    christmas = "I delivered your letter".to_string();
                } else if stage == ALumbridgeCarol::FIND_TRAMP {
                    christmas = "What am I doing again?".to_string();
                } else if (stage == ALumbridgeCarol::FOUND_TRAMP) || (stage == ALumbridgeCarol::HELPED_TRAMP) {
                    christmas = "I found your old cook".to_string();
                } else if stage == ALumbridgeCarol::FIND_SHILOP {
                    christmas = "What am I doing again?".to_string();
                } else if stage == ALumbridgeCarol::HELPED_SHILOP {
                    christmas = "I helped out Shilop".to_string();
                } else if stage == ALumbridgeCarol::PARTY_TIME {
                    christmas = "Where is the Christmas party again?".to_string();
                }
                if !(christmas == "") {
                    menu.add(christmas.clone());
                }
            }
            let choice: i32 = multi_player_npc_bool_strs(cx, player, Some(n), false, &menu.to_array().to_vec()).await?;
            if choice == (-1) {
                return Ok(());
            } else if menu.get(choice)? == anti_dragon_breath_shield.as_str() {
                say(cx, Some(player), Some(n), &["I seek a shield that will protect me from dragon's breath"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["A knight going on a dragon quest hmm?", "A most worthy cause", "Guard this well my friend"],
                )
                .await?;
                mes(cx, &["The duke hands you a shield"])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::ANTI_DRAGON_BREATH_SHIELD.id(), 1)?;
            } else if menu.get(choice)? == quests.as_str() {
                say(cx, Some(player), Some(n), &["Have you any quests for me?"]).await?;
                if !nn(&config(cx)?)?.want_runecraft(cx)? {
                    npcsay(cx, Some(player), Some(n), &["All is well for me"]).await?;
                    return Ok(());
                }
                RuneMysteries::duke_dialog(
                    cx,
                    player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)?,
                    player,
                    n,
                )
                .await?;
            } else if menu.get(choice)? == money.as_str() {
                say(cx, Some(player), Some(n), &["Where can I find money?"]).await?;
                npcsay(cx, Some(player), Some(n), &["I've heard the blacksmiths are prosperous amoung the peasantry"])
                    .await?;
                npcsay(cx, Some(player), Some(n), &["Maybe you could try your hand at that"]).await?;
            } else if menu.get(choice)? == rune_mysteries.as_str() {
                RuneMysteries::duke_dialog(
                    cx,
                    player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)?,
                    player,
                    n,
                )
                .await?;
            } else if menu.get(choice)? == christmas.as_str() {
                ALumbridgeCarol::duke_dialogue(cx, player, n, christmas.clone()).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::DUKE_OF_LUMBRIDGE.id());
    }
}
