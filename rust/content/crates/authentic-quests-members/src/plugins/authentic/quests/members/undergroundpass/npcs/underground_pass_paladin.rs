// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassPaladin.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassPaladin {
    me: Weak<UndergroundPassPaladin>,
}
impl UndergroundPassPaladin {
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassPaladin>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassPaladin { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassPaladin> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn give_food(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        player.message(cx, Some("the paladin gives you some food"))?;
        give(cx, Some(player), ItemId::MEAT_PIE.id(), 2)?;
        give(cx, Some(player), ItemId::STEW.id(), 1)?;
        give(cx, Some(player), ItemId::BREAD.id(), 2)?;
        give(cx, Some(player), ItemId::TWO_ATTACK_POTION.id(), 1)?;
        give(cx, Some(player), ItemId::TWO_RESTORE_PRAYER_POTION.id(), 1)?;
        player.get_cache(cx)?.store(cx, Some("paladin_food"), true)?;
        Ok(())
    }
}
impl KillNpcTrigger for UndergroundPassPaladin {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::PALADIN_UNDERGROUND_BEARD.id())
            || (n.get_id(cx)? == NpcId::PALADIN_UNDERGROUND.id()));
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::PALADIN_UNDERGROUND_BEARD.id() {
                mes(cx, &["the paladin slumps to the floor"])?;
                delay(cx, 3).await?;
                mes(cx, &["you search his body"])?;
                delay(cx, 3).await?;
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::COAT_OF_ARMS_RED.id(), None)? {
                    give(cx, Some(player), ItemId::COAT_OF_ARMS_RED.id(), 1)?;
                    player.message(cx, Some("and find a paladin coat of arms"))?;
                } else {
                    player.message(cx, Some("but find nothing"))?;
                }
            } else if n.get_id(cx)? == NpcId::PALADIN_UNDERGROUND.id() {
                mes(cx, &["the paladin slumps to the floor"])?;
                delay(cx, 3).await?;
                mes(cx, &["you search his body"])?;
                delay(cx, 3).await?;
                if !ifheld(cx, player, ItemId::COAT_OF_ARMS_BLUE.id(), 2)? {
                    give(cx, Some(player), ItemId::COAT_OF_ARMS_BLUE.id(), 1)?;
                    player.message(cx, Some("and find a paladin coat of arms"))?;
                } else {
                    player.message(cx, Some("but find nothing"))?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for UndergroundPassPaladin {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::PALADIN_UNDERGROUND_BEARD.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? {
                4 => {
                    say(cx, Some(player), Some(n), &["hello paladin"]).await?;
                    let rand: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 2)?;
                    if rand == 0 {
                        if !player.get_cache(cx)?.has_key(cx, Some("paladin_food"))? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["you've done well to get this far traveller, here eat"],
                            )
                            .await?;
                            self.give_food(cx, player, n)?;
                            say(cx, Some(player), Some(n), &["thanks"]).await?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "you should leave this place now traveller",
                                "i heard the crashing of rocks further down the cavern",
                                "iban must be restless",
                                "i have no doubt that zamorak still controls these caverns",
                                "a little further on lies the great door of iban",
                                "we've tried everything, but it will not let us enter",
                                "leave now before iban awakes and it's too late",
                            ],
                        )
                        .await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["traveller, what are you doing in this most unholy place?"],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["i'm looking for safe route through the caverns", "under order of king lathas"],
                        )
                        .await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("paladin_food"))? {
                            npcsay(cx, Some(player), Some(n), &["you've done well to come this far, here eat"]).await?;
                            self.give_food(cx, player, n)?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "There's no doubt Iban still controls these caverns..",
                                "we've also been looking for a passage through..",
                                "a little further on lies the great door of iban..",
                                "we've tried everything, but it will not let us enter..",
                                "leave now before iban awakes and it's too late",
                            ],
                        )
                        .await?;
                    }
                }
                5 | 6 | 7 | 8 | -1 => {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(cx, Some(player), Some(n), &["you again, die zamorakian scum"]).await?;
                    n.start_combat(cx, Some(player.into()))?;
                }
                _ => {}
            }
            Ok(())
        })
    }
}
