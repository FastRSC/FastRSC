// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassSlaves.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassSlaves {
    me: Weak<UndergroundPassSlaves>,
}
impl UndergroundPassSlaves {
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassSlaves>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassSlaves { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassSlaves> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for UndergroundPassSlaves {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::SLAVE_1.id()),
                Obj::from(NpcId::SLAVE_2.id()),
                Obj::from(NpcId::SLAVE_3.id()),
                Obj::from(NpcId::SLAVE_4.id()),
                Obj::from(NpcId::SLAVE_5.id()),
                Obj::from(NpcId::SLAVE_6.id()),
                Obj::from(NpcId::SLAVE_7.id()),
            ],
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array_object_objects(
                cx,
                Obj::from(n.get_id(cx)?),
                &[
                    Obj::from(NpcId::SLAVE_1.id()),
                    Obj::from(NpcId::SLAVE_2.id()),
                    Obj::from(NpcId::SLAVE_3.id()),
                    Obj::from(NpcId::SLAVE_4.id()),
                    Obj::from(NpcId::SLAVE_5.id()),
                    Obj::from(NpcId::SLAVE_6.id()),
                    Obj::from(NpcId::SLAVE_7.id()),
                ],
            )? {
                player.message(cx, Some("the man seems to be in a weak state of mind"))?;
                match NpcId::get_by_id(cx, n.get_id(cx)?)? {
                    NpcId::SLAVE_1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Eating me...they keep eating me!",
                                "Eating me from the inside. Please stop  them eating me",
                                "... I can feel them wriggling around inside me right now",
                                "... please  stop them!",
                            ],
                        )
                        .await?;
                        n.start_combat(cx, Some(player.into()))?;
                    }
                    NpcId::SLAVE_2 => {
                        say(cx, Some(player), Some(n), &["hi"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Blood, blood... never enough blood to go round",
                                "When I lift up my arm like this,it all pours back into my body",
                                "I hope it remembers to go back inside my arm",
                                "And don't even ask me about my legs..",
                                "how much blood are they going to need?",
                                "Blood is important",
                                "We must offer it to Zamorak every day as proof of our devotion",
                                "I just hope I don't run out.",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("the prisoner has clearly been here too long"))?;
                    }
                    NpcId::SLAVE_3 => {
                        say(cx, Some(player), Some(n), &["hello, are you ok?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh yes, you're a fine one. Nice red cheeks, shiny hair",
                                "Let's see now, some potatoes, some cabbage,",
                                "maybe half a clove of garlic",
                                "...yes  I think you'd  make a fine soup",
                                "You don't mind do you?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["actually i do"]).await?;
                        npcsay(cx, Some(player), Some(n), &["You're welcome to have some with me of course."]).await?;
                        n.start_combat(cx, Some(player.into()))?;
                    }
                    NpcId::SLAVE_4 => {
                        say(cx, Some(player), Some(n), &["hi"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Mwaarrr fnnntchh. Gbpp dng sktd delp?"]).await?;
                        say(cx, Some(player), Some(n), &["pardon?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Kjp lar falut: Gbpp dng sktd delp?"]).await?;
                        say(cx, Some(player), Some(n), &["sorry, i dont under.."]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Mwaarrr fnnntchh. Gbpp dng sktd delp?", "GBPP DNG SKTD DELP! GBPP DNG SKTD DELP!"],
                        )
                        .await?;
                        n.start_combat(cx, Some(player.into()))?;
                    }
                    NpcId::SLAVE_5 => {
                        say(cx, Some(player), Some(n), &["hi"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Kill the villagers, burn them all- every last one",
                                "I want nothing to survive: nothing but the sweet smell of burning flesh",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["you're ill"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "What's that - you've never smelt it before",
                                "Well, let's just say that it's an acquired taste",
                            ],
                        )
                        .await?;
                        n.start_combat(cx, Some(player.into()))?;
                    }
                    NpcId::SLAVE_6 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Danger, everywhere danger! But not from man nor beast-",
                                "no this is the danger that is inside you.",
                                "Bring it out, nurture it, cherish it",
                                "Stroke it like you would stroke a wounded bird-",
                                "then strangle it before it takes hold of your very being",
                                "Don't say I didn't warn you",
                            ],
                        )
                        .await?;
                    }
                    NpcId::SLAVE_7 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "What's that...is that a dagger I see before me?",
                                "Why should I bear the slings and arrows of outrageous fortune",
                                "for what is a man but this quintessence of dust?",
                                "And so I say goodnight sweet prince. The rest is silence.",
                            ],
                        )
                        .await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
