// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/east/Gunnjorn.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Gunnjorn {
    me: Weak<Gunnjorn>,
}
impl Gunnjorn {
    pub fn new(cx: &Cx) -> Result<Rc<Gunnjorn>> {
        Ok(Rc::new_cyclic(|me| Gunnjorn { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Gunnjorn> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Gunnjorn {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GUNNJORN.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? != NpcId::GUNNJORN.id() {
                return Ok(());
            }
            rune_script::npcsay(
                cx,
                &[
                    "Haha welcome to my obstacle course",
                    "Have fun, but remember this isn't a child's playground",
                    "People have died here",
                    "The best way to train",
                    "Is to go round the course in a clockwise direction",
                ],
            )
            .await?;
            // Skillcape
            if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                if rune_script::multi(cx, &["Do barbarians often wear capes?", "Thank you"]).await? == 0 {
                    rune_script::npcsay(cx, &["Not usually", "But this cape is worn by only the most agile warriors"])
                        .await?;
                    if player.get_skills(cx)?.get_max_stat(cx, skill::agility(cx)?.id(cx)?)? >= 99 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "You definitely look like someone who's worthy of this cape",
                                "I can sell you one for 99,000 gold",
                                "This cape will give you superhuman balance",
                                "And also allow you to travel to the Yanille agility dungeon",
                                "Do you want one?",
                            ],
                        )
                        .await?;
                        if rune_script::multi(cx, &["Yes", "No thankyou"]).await? == 0 {
                            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?
                                >= 99000
                            {
                                mes(cx, &["Gunnjorn takes your coins"])?;
                                delay(cx, 3).await?;
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                                    > ((-1) as i64)
                                {
                                    mes(cx, &["And hands you an Agility cape"])?;
                                    delay(cx, 3).await?;
                                    give(cx, Some(player), ItemId::AGILITY_CAPE.id(), 1)?;
                                    rune_script::npcsay(cx, &["Wear it with pride"]).await?;
                                }
                            } else {
                                rune_script::npcsay(cx, &["You don't have enough coins on you!"]).await?;
                            }
                        }
                    } else {
                        rune_script::npcsay(cx, &["You'd better get back to running the course if you ever want one"])
                            .await?;
                    }
                }
            }
            Ok(())
        })
    }
}
