// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/west/Civillians.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Civillians {
    me: Weak<Civillians>,
}
impl Civillians {
    pub fn new(cx: &Cx) -> Result<Rc<Civillians>> {
        Ok(Rc::new_cyclic(|me| Civillians { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Civillians> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn civilian_want_cat_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let menu: i32 =
            multi(cx, player, Some(n), &["i have a cat that i could sell", "nope, they're not easy to get hold of"])
                .await?;
        if menu == 0 {
            npcsay(cx, Some(player), Some(n), &["you don't say, can i see it"]).await?;
            player.message(cx, Some("you reveal the cat in your satchel"))?;
            npcsay(cx, Some(player), Some(n), &["hmmm, not bad, not bad at all", "looks like it's a lively one"])
                .await?;
            say(cx, Some(player), Some(n), &["erm ...kind of!"]).await?;
            npcsay(cx, Some(player), Some(n), &["i don't have much in the way of money...", "but i do have these..."])
                .await?;
            player.message(cx, Some("the peasent shows you a sack of death runes"))?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "the dwarfs bring them from the mine for us",
                    "tell you what, i'll give you 25 death runes for the cat",
                ],
            )
            .await?;
            let sub_menu: i32 =
                multi(cx, player, Some(n), &["nope, i'm not parting for that", "ok then, you've got a deal"]).await?;
            if sub_menu == 0 {
                npcsay(cx, Some(player), Some(n), &["well, i'm not giving you anymore"]).await?;
            } else if sub_menu == 1 {
                player.message(cx, Some("you hand over the cat"))?;
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CAT.id())?))? != ((-1) as i64) {
                    player.message(cx, Some("you are given 25 death runes"))?;
                    give(cx, Some(player), ItemId::DEATH_RUNE.id(), 25)?;
                    npcsay(cx, Some(player), Some(n), &["great, thanks for that"]).await?;
                    say(cx, Some(player), Some(n), &["that's ok, take care"]).await?;
                }
            }
        } else if menu == 1 {
            // nothing
        }
        Ok(())
    }
    pub async fn civilian_show_kitten_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let menu: i32 =
            multi(cx, player, Some(n), &["i have a kitten that i could sell", "nope, they're not easy to get hold of"])
                .await?;
        if menu == 0 {
            npcsay(cx, Some(player), Some(n), &["really, lets have a look"]).await?;
            player.message(cx, Some("you reveal the kitten in your satchel"))?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["hah, that little thing won't catch any mice", "i need a fully grown cat"],
            )
            .await?;
        } else if menu == 1 {
            // nothing
        }
        Ok(())
    }
    pub async fn civilian_show_kardias_cat_dialogue(&self, cx: &Cx, player: Player, n: Npc, path: i32) -> Result<()> {
        say(
            cx,
            Some(player),
            Some(n),
            &[Some(format!("i have a cat..look{}", (if path == 1 { "!".to_string() } else { "".to_string() })))],
        )
        .await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["hmmm..doesn't look like it's seen daylight in years", "that's not going to catch any mice"],
        )
        .await?;
        Ok(())
    }
    //no known method to obtain gertrudes cat
    pub async fn civilian_show_gertrudes_cat_dialogue(&self, cx: &Cx, player: Player, n: Npc, path: i32) -> Result<()> {
        say(
            cx,
            Some(player),
            Some(n),
            &[Some(format!("i have a cat..look{}", (if path == 1 { "!".to_string() } else { "".to_string() })))],
        )
        .await?;
        npcsay(cx, Some(player), Some(n), &["hmmm..doesn't look like it belongs to you", "i cannot buy it"]).await?;
        Ok(())
    }
    //and kardias cat is wikified to have dialogue in OSRS
    pub async fn civilian_show_fluffs_kittens_dialogue(
        &self,
        cx: &Cx,
        player: Player,
        n: Npc,
        path: i32,
    ) -> Result<()> {
        say(
            cx,
            Some(player),
            Some(n),
            &[Some(format!("i have some kittens..look{}", (if path == 1 { "!".to_string() } else { "".to_string() })))],
        )
        .await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["hmmm..doesn't look like they are happy", "better return them where they were"],
        )
        .await?;
        Ok(())
    }
}
impl TalkNpcTrigger for Civillians {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let has_cat: bool = player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CAT.id())?;
            let has_kitten: bool = player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KITTEN.id())?;
            let has_kardias_cat: bool =
                player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KARDIA_CAT.id())?;
            let has_gertrudes_cat: bool =
                player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::GERTRUDES_CAT.id())?;
            let has_fluffs_kittens: bool =
                player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KITTENS.id())?;
            let has_any_cat: bool = (((has_cat || has_kitten) || has_kardias_cat) || has_gertrudes_cat)
                || (has_fluffs_kittens && nn(&config(cx)?)?.want_extended_cats_behavior(cx)?);
            match NpcId::get_by_id(cx, n.get_id(cx)?)? {
                NpcId::CIVILLIAN_APRON => {
                    say(cx, Some(player), Some(n), &["hi"]).await?;
                    npcsay(cx, Some(player), Some(n), &["good day to you traveller"]).await?;
                    say(cx, Some(player), Some(n), &["what are you up to?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["chasing mice as usual...", "...it's all i seem to do"])
                        .await?;
                    say(cx, Some(player), Some(n), &["you must waste alot of time"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["yep, but what can you do?", "it's not like there's many cats around here"],
                    )
                    .await?;
                    if !has_any_cat {
                        say(cx, Some(player), Some(n), &["no you're right, you don't see many around"]).await?;
                    } else {
                        if has_cat {
                            self.civilian_want_cat_dialogue(cx, player, n).await?;
                        } else if has_kitten {
                            self.civilian_show_kitten_dialogue(cx, player, n).await?;
                        } else if has_kardias_cat {
                            self.civilian_show_kardias_cat_dialogue(cx, player, n, 1).await?;
                        } else if has_gertrudes_cat {
                            self.civilian_show_gertrudes_cat_dialogue(cx, player, n, 1).await?;
                        } else if has_fluffs_kittens && nn(&config(cx)?)?.want_extended_cats_behavior(cx)? {
                            self.civilian_show_fluffs_kittens_dialogue(cx, player, n, 1).await?;
                        }
                    }
                }
                NpcId::CIVILLIAN_ATTACKABLE => {
                    say(cx, Some(player), Some(n), &["hello there"]).await?;
                    npcsay(cx, Some(player), Some(n), &["oh hello, i'm sorry, i'm a bit worn out"]).await?;
                    say(cx, Some(player), Some(n), &["busy day?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "oh, it's those bleeding mice, they're everywhere",
                            "what i really need is a cat, but they're hard to come by nowadays",
                        ],
                    )
                    .await?;
                    if !has_any_cat {
                        say(cx, Some(player), Some(n), &["no, you're right, you don't see many around"]).await?;
                    } else {
                        if has_cat {
                            self.civilian_want_cat_dialogue(cx, player, n).await?;
                        } else if has_kitten {
                            self.civilian_show_kitten_dialogue(cx, player, n).await?;
                        } else if has_kardias_cat {
                            self.civilian_show_kardias_cat_dialogue(cx, player, n, 0).await?;
                        } else if has_gertrudes_cat {
                            self.civilian_show_gertrudes_cat_dialogue(cx, player, n, 0).await?;
                        } else if has_fluffs_kittens && nn(&config(cx)?)?.want_extended_cats_behavior(cx)? {
                            self.civilian_show_fluffs_kittens_dialogue(cx, player, n, 0).await?;
                        }
                    }
                }
                NpcId::CIVILLIAN_PICKPOCKET => {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i'm a bit busy to talk, sorry"]).await?;
                    say(cx, Some(player), Some(n), &["what are you doing?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["i need to kill these blasted mice", "they're all over the place, i need a cat"],
                    )
                    .await?;
                    if !has_any_cat {
                        say(cx, Some(player), Some(n), &["no you're right, you don't see many around"]).await?;
                    } else {
                        if has_cat {
                            self.civilian_want_cat_dialogue(cx, player, n).await?;
                        } else if has_kitten {
                            self.civilian_show_kitten_dialogue(cx, player, n).await?;
                        } else if has_kardias_cat {
                            self.civilian_show_kardias_cat_dialogue(cx, player, n, 0).await?;
                        } else if has_gertrudes_cat {
                            self.civilian_show_gertrudes_cat_dialogue(cx, player, n, 0).await?;
                        } else if has_fluffs_kittens && nn(&config(cx)?)?.want_extended_cats_behavior(cx)? {
                            self.civilian_show_fluffs_kittens_dialogue(cx, player, n, 0).await?;
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::CIVILLIAN_APRON.id()),
                Obj::from(NpcId::CIVILLIAN_ATTACKABLE.id()),
                Obj::from(NpcId::CIVILLIAN_PICKPOCKET.id()),
            ],
        )?);
    }
}
//very likely did not trigger something, it does not appear to trigger dialogue in OSRS
