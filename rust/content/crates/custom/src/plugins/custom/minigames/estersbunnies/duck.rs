// Translated from fastrsc/content/plugins/custom/minigames/estersbunnies/Duck.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Duck {
    me: Weak<Duck>,
}
impl Duck {
    pub fn new(cx: &Cx) -> Result<Rc<Duck>> {
        Ok(Rc::new_cyclic(|me| Duck { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Duck> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Duck {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if self.block_talk_npc(cx, player, npc)? {
                rune_script::nodefault(cx)?;
                let stage: i32 = player.get_cache(cx)?.get_int(cx, "esters_bunnies")?;
                rune_script::npcsay(cx, &["Hello, my friend"]).await?;
                rune_script::npcsay(cx, &["How can I be of assistance?"]).await?;
                let options: List<String> = List::new();
                options.add("Please impart me your wisdom".to_string());
                if nn(&config(cx)?)?.esters_bunnies_event(cx)? {
                    if stage == 5 {
                        options.add("I need one of your eggs".to_string());
                        options.add("Prithee bestow upon me one of thine eggs".to_string());
                    } else if (stage == 6) && (!rune_script::ifheld(cx, ItemId::EASTER_EGG.id(), 1)?) {
                        options.add("I need another one of your eggs".to_string());
                        options.add("Prithee bestow upon me another of thine eggs".to_string());
                    }
                }
                let mut option: i32 = rune_script::multi(cx, &options.to_array().to_vec()).await?;
                // Avoid packet manipulation
                if (!nn(&config(cx)?)?.esters_bunnies_event(cx)?) && (option > 0) {
                    option = 0;
                }
                if option == 0 {
                    let wisdom: i32 = data_conversions::random(cx, 0, 9)?;
                    match wisdom {
                        0 => {
                            rune_script::npcsay(cx, &["The unexamined life is not worth living"]).await?;
                        }
                        1 => {
                            rune_script::npcsay(cx, &["I think therefore I am"]).await?;
                        }
                        2 => {
                            rune_script::npcsay(cx, &["What is rational is actual and what is actual is rational"])
                                .await?;
                        }
                        3 => {
                            rune_script::npcsay(cx, &["One cannot step twice in the same river"]).await?;
                        }
                        4 => {
                            rune_script::npcsay(cx, &["To be is to be perceived"]).await?;
                        }
                        5 => {
                            rune_script::npcsay(cx, &["Liberty consists in doing what one desires"]).await?;
                        }
                        6 => {
                            rune_script::npcsay(cx, &["Even while they teach, men learn"]).await?;
                        }
                        7 => {
                            rune_script::npcsay(cx, &["There is only one good, knowledge, and one evil, ignorance"])
                                .await?;
                        }
                        8 => {
                            rune_script::npcsay(cx, &["Leisure is the mother of philosophy"]).await?;
                        }
                        9 => {
                            rune_script::npcsay(
                                cx,
                                &["We are what we repeatedly do. Excellence, then, is not an act, but a habit"],
                            )
                            .await?;
                        }
                        _ => {}
                    }
                    rune_script::say(cx, &["intersting, thank you"]).await?;
                } else if option == 1 {
                    rune_script::npcsay(
                        cx,
                        &[
                            "I am disinclined to acquiesce to your request",
                            "Prithee return when you have mastered your tongue",
                        ],
                    )
                    .await?;
                } else if option == 2 {
                    if (stage == 6) && player.get_config(cx)?.esters_bunnies_stingy_duck(cx)? {
                        rune_script::npcsay(
                            cx,
                            &[
                                "You are well-spoken",
                                "Alas I must not acquiesce to your request",
                                "It would be inappropriate in these circumstances",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                    rune_script::npcsay(cx, &["You are well-spoken", "I am inclined to acquiesce to your request"])
                        .await?;
                    rune_script::mes(cx, &["The duck gets a funny look on his face"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::say(cx, &["Are you okay?"]).await?;
                    rune_script::mes(cx, &["The duck holds up a wing to silence you"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["With a pop, the duck is now sitting on a magic-looking egg"])?;
                    rune_script::setcoord(cx, npc.get_location(cx)?)?;
                    rune_script::addobject(cx, ItemId::EASTER_EGG.id(), 1, 200)?;
                    player.get_cache(cx)?.set(cx, "esters_bunnies", 6)?;
                    rune_script::npcsay(cx, &["There you are", "Try not to eat it on your way back"]).await?;
                    if player.get_config(cx)?.esters_bunnies_stingy_duck(cx)? {
                        rune_script::npcsay(
                            cx,
                            &["You mustn't lose it", "For such an egg, it is only proper to be laid once a year"],
                        )
                        .await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(((npc.get_id(cx)? == NpcId::DUCK.id())
            && player.get_cache(cx)?.has_key(cx, Some("esters_bunnies"))?)
            && ((player.get_cache(cx)?.get_int(cx, "esters_bunnies")? > 4)
                || (player.get_cache(cx)?.get_int(cx, "esters_bunnies")? == (-1))));
    }
}
