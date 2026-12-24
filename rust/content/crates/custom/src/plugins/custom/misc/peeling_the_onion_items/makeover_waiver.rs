// Translated from fastrsc/content/plugins/custom/misc/PeelingTheOnionItems/MakeoverWaiver.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::quests::free::peeling_the_onion::PeelingTheOnion;

pub struct MakeoverWaiver {
    me: Weak<MakeoverWaiver>,
}
impl MakeoverWaiver {
    pub fn new(cx: &Cx) -> Result<Rc<MakeoverWaiver>> {
        Ok(Rc::new_cyclic(|me| MakeoverWaiver { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MakeoverWaiver> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_signature(&self, cx: &Cx, player: Player) -> Result<String> {
        let queststage: i32 =
            player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?;
        let empty_line: String = "__________________________________".to_string();
        if (queststage >= PeelingTheOnion::STATE_SIGNED_WAIVER) || (queststage == PeelingTheOnion::STATE_COMPLETE) {
            let sb: StringBuilder = StringBuilder::from("__");
            sb.append("@cya@ ");
            sb.append(&player.get_username(cx)?);
            sb.append(" @yel@");
            {
                let mut i: i32 = 4 + text::length(&player.get_username(cx)?);
                while i < text::length(&empty_line) {
                    sb.append("_");
                    i += 1;
                }
            }
            return Ok(jstr(&sb));
        } else {
            return Ok(empty_line.clone());
        }
    }
}
impl OpInvTrigger for MakeoverWaiver {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            action_sender::send_box(
                cx,
                Some(player),
                &format!(
                    "@lre@Make Over Mage Liability Waiver%@whi@You agree that you are undergoing an experimental and unproven procedure. While we will attempt to ensure the safety of all participants, we cannot guarantee it. Please note that your clothes may become permanently stained. By signing this waiver you agree not to hold the Make Over Mage (henceforth referred to as \"The Mage\") responsible for any intended or unintended consequences of the procedure. You agree to bring The Mage a cooked chicken at christmas. You further agree to forfeit your rights to claim damages in a civil suit. You will not hold any other person or entity responsible under the same terms as written both above and below. This procedure could lead to symptoms including but not limited to: insomnia, increased risk of harmful gallstones, high blood pressure, emphysema, mesothelioma, monotheism, incontinence, and dry eye. Rarely: loss of limb, blindness, sudden inability to speak, and death have occurred.% @yel@And no complaining either!% % Sign here:   {}",
                    self.get_signature(cx, player)?
                ),
                true,
            )?;
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?
                == PeelingTheOnion::STATE_MAKE_OVER_MAGE_GAVE_WAIVER
            {
                rune_script::mes(cx, &["Would you like to sign the waiver?"])?;
                let mut sign: i32 = -1;
                while sign == (-1) {
                    sign = rune_script::multi(cx, &["Sign the waiver", "Do not sign the waiver"]).await?;
                }
                if sign == 0 {
                    player.set_quest_stage(
                        cx,
                        fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                        PeelingTheOnion::STATE_SIGNED_WAIVER,
                    )?;
                    rune_script::mes(cx, &["great job signing the waiver"])?;
                // lmao idiot
                } else {
                    rune_script::mes(cx, &["Let's not"])?;
                }
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::MAKEOVER_WAIVER.id());
    }
}
