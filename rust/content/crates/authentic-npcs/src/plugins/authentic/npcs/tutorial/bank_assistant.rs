// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/BankAssistant.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BankAssistant {
    me: Weak<BankAssistant>,
}
impl BankAssistant {
    pub fn new(cx: &Cx) -> Result<Rc<BankAssistant>> {
        Ok(Rc::new_cyclic(|me| BankAssistant { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BankAssistant> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for BankAssistant {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Hello welcome to the bank of runescape",
                    "You can deposit your items in banks",
                    "This allows you to own much more equipment",
                    "Than can be fitted in your inventory",
                    "It will also keep your items safe",
                    "So you won't lose them when you die",
                    "You can withdraw deposited items from any bank in the world",
                ],
            )
            .await?;
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 55)
            {
                say(cx, Some(player), Some(n), &["Can I access my bank account please?"]).await?;
                npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "BankersRegularCertainly")?)]).await?;
                player.set_accessing_bank(cx, true)?;
                action_sender::show_bank(cx, player)?;
                player.get_cache(cx)?.set(cx, "tutorial", 60)?;
            } else {
                npcsay(cx, Some(player), Some(n), &["Now proceed through the next door"]).await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["Can I access my bank account please?", "Okay thankyou for your help"],
                )
                .await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "BankersRegularCertainly")?)]).await?;
                    player.set_accessing_bank(cx, true)?;
                    action_sender::show_bank(cx, player)?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["Not a problem"]).await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BANK_ASSISTANT.id());
    }
}
/*
 * Tutorial island bank assistant
 */
