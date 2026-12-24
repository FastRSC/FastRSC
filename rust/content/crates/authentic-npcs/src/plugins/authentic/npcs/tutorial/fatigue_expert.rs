// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/FatigueExpert.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FatigueExpert {
    me: Weak<FatigueExpert>,
}
impl FatigueExpert {
    pub fn new(cx: &Cx) -> Result<Rc<FatigueExpert>> {
        Ok(Rc::new_cyclic(|me| FatigueExpert { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FatigueExpert> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for FatigueExpert {
    /// Tutorial island fatigue expert
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? <= 85)
            {
                if nn(&config(cx)?)?.want_fatigue(cx)? {
                    say(cx, Some(player), Some(n), &["Hi I'm feeling a little tired after all this learning"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Yes when you use your skills you will slowly get fatigued",
                            "If you look on your stats menu you will see a fatigue stat",
                            "When your fatigue reaches 100 percent then you will be very tired",
                            "You won't be able to concentrate enough to gain experience in your skills",
                            "To reduce your fatigue you will need to go to sleep",
                            "Click on the bed to go sleep",
                            "Then follow the instructions to wake up",
                            "When you have done that talk to me again",
                        ],
                    )
                    .await?;
                } else {
                    mes_npc_strs(cx, Some(n), &["You look at the Fatigue expert but he says nothing"])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), Some(n), &["Hi"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Hi"]).await?;
                    say(cx, Some(player), Some(n), &["...so what is fatigue?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I don't know"]).await?;
                    say(cx, Some(player), Some(n), &["But aren't you the fatigue expert?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I guess I am"]).await?;
                    say(cx, Some(player), Some(n), &["Then tell me about it!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I don't know what that is!",
                            "Oh I know",
                            "I'll tell you about sleeping instead",
                            "If for some reason you ever find yourself not wanting to gain experience...",
                            "...you can simply sleep in a bed to stop all experience gain",
                            "You can check your skills menu to see if your experience gain is currently on or off",
                            "Try toggling your experience gain off by sleeping in this bed",
                        ],
                    )
                    .await?;
                }
                player.get_cache(cx)?.set(cx, "tutorial", 85)?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 86)
            {
                if nn(&config(cx)?)?.want_fatigue(cx)? {
                    npcsay(cx, Some(player), Some(n), &["How are you feeling now?"]).await?;
                    say(cx, Some(player), Some(n), &["I feel much better rested now"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Tell you what, I'll give you this useful sleeping bag", "So you can rest anywhere"],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::SLEEPING_BAG.id(), 1)?;
                    player.message(cx, Some("The expert hands you a sleeping bag"))?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "This saves you the trouble of finding a bed",
                            "but you will need to sleep longer to restore your fatigue fully",
                            "You can now go through the next door\"",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "What did I tell you?",
                            "Do you notice that your experience gain is now showing as disabled in the skill menu?",
                            "Pretty nifty, right?",
                            "Tell you what, I'll give you this useful sleeping bag",
                            "So you can rest anywhere",
                        ],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::SLEEPING_BAG.id(), 1)?;
                    mes_npc_strs(cx, Some(n), &["The expert hands you a sleeping bag"])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "This saves you the trouble of finding a bed",
                            "You can now go through the next door\"",
                            "But remember!",
                            "Your experience gain is probably still off",
                            "You might want to sleep again to turn it back on!",
                        ],
                    )
                    .await?;
                }
                player.get_cache(cx)?.set(cx, "tutorial", 90)?;
            } else {
                if nn(&config(cx)?)?.want_fatigue(cx)? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "When you use your skills you will slowly get fatigued",
                            "If you look on your stats menu you will see a fatigue stat",
                            "When your fatigue reaches 100 percent then you will be very tired",
                            "You won't be able to concentrate enough to gain experience in your skills",
                            "To reduce your fatigue you can either eat some food or go to sleep",
                            "Click on a bed  or sleeping bag to go sleep",
                            "Then follow the instructions to wake up",
                            "You can now go through the next door\"",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "If for some reason you ever find yourself not wanting to gain experience...",
                            "...you can simply sleep in a bed or sleeping bag to stop all experience gain",
                            "When you want to turn your experience gain back on, just sleep again",
                            "You can check your skills menu to see if your experience gain is currently on or off",
                            "You can now go through the next door\"",
                        ],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FATIGUE_EXPERT.id());
    }
}
