// Translated from fastrsc/content/plugins/custom/npcs/ToddSandyman.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_bone_to_pick::ABoneToPick;

pub struct ToddSandyman {
    me: Weak<ToddSandyman>,
}
impl ToddSandyman {
    pub fn new(cx: &Cx) -> Result<Rc<ToddSandyman>> {
        Ok(Rc::new_cyclic(|me| ToddSandyman { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ToddSandyman> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for ToddSandyman {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::npcsay(cx, &["Hey, get out of here!", "You'll just get yourself hurt"]).await?;
            let options: List<String> = List::new();
            options.add("Alright fine!".to_string());
            options.add("Can you make some planks for me?".to_string());
            if (nn(&config(cx)?)?.a_bone_to_pick(cx)?
                && (ABoneToPick::get_stage(cx, player)? == ABoneToPick::TALKED_TO_ODDENSTEIN))
                && (!rune_script::ifheld(cx, ItemId::WOODEN_BOX.id(), 1)?)
            {
                options.add("Can you help me make a wooden box?".to_string());
            }
            let choice: i32 = rune_script::multi(cx, &options.to_array().to_vec()).await?;
            if choice == 1 {
                rune_script::npcsay(cx, &["I'm not set up yet to just take random orders"]).await?;
            } else if (choice == 2) && nn(&config(cx)?)?.a_bone_to_pick(cx)? {
                let has_planks: bool = rune_script::ifheld(cx, ItemId::PLANK.id(), 5)?;
                let has_logs: bool = rune_script::ifheld(cx, ItemId::LOGS.id(), 5)?;
                if has_logs || has_planks {
                    let word: String = if has_logs { "logs".to_string() } else { "planks".to_string() };
                    let id: i32 = if has_logs { ItemId::LOGS.id() } else { ItemId::PLANK.id() };
                    rune_script::say(cx, &[Some(format!("I have the {} you asked for", word))]).await?;
                    rune_script::mes(cx, &[format!("Todd takes the {} from you", word).as_str()])?;
                    // The logs or planks may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                    if !rune_script::ifheld(cx, id, 5)? {
                        return Ok(());
                    }
                    rune_script::remove(cx, id, 5)?;
                    rune_script::delay(cx, 3).await?;
                    if has_logs {
                        rune_script::mes(cx, &["Todd runs the logs through the mill to convert them into planks"])?;
                        rune_script::delay(cx, 3).await?;
                    }
                    rune_script::mes(cx, &["Todd arranges the planks and hammers some nails into them"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["You don't really understand what he's doing"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["After a minute, Todd hands you a wooden box"])?;
                    rune_script::give(cx, ItemId::WOODEN_BOX.id(), 1)?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "You really should learn a thing or two about carpentry",
                            "Imagine not knowing how to make something as simple as a box",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "A wooden box you say?",
                        "If it'll get you out of here sure",
                        "Should be pretty simple",
                        "Surprised you can't figure it out for yourself",
                        "I assume you don't know much about carpentry then",
                        "All you'll need is a hammer, some nails, and 5 planks",
                        "I've already got some nails and a hammer",
                        "If you bring me 5 logs or 5 planks I can make the box for you",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::TODD_SANDYMAN.id());
    }
}
