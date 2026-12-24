// Translated from fastrsc/content/plugins/authentic/misc/SpiritTrees.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SpiritTrees {
    me: Weak<SpiritTrees>,
}
impl SpiritTrees {
    pub const STRONGHOLD_SPIRIT_TREE: i32 = 661;
    pub const TREE_GNOME_VILLAGE_SPIRIT_TREE: i32 = 390;
    pub const YOUNG_SPIRIT_TREES: i32 = 391;
    pub fn new(cx: &Cx) -> Result<Rc<SpiritTrees>> {
        Ok(Rc::new_cyclic(|me| SpiritTrees { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SpiritTrees> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn break_plague_sample(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())? {
            player.message(cx, Some("the plague sample is too delicate..."))?;
            player.message(cx, Some("it disintegrates in the crossing"))?;
            while player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())? > 0 {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?))?;
            }
        }
        Ok(())
    }
}
impl OpLocTrigger for SpiritTrees {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == SpiritTrees::YOUNG_SPIRIT_TREES)
            || (obj.get_id(cx)? == SpiritTrees::TREE_GNOME_VILLAGE_SPIRIT_TREE))
            || (obj.get_id(cx)? == SpiritTrees::STRONGHOLD_SPIRIT_TREE));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            /* STRONGHOLD SPIRIT TREE
             *  NOTE: does not teleport you back to tree gnome village unless you have completed Grand Tree quest
             * **/
            if obj.get_id(cx)? == SpiritTrees::STRONGHOLD_SPIRIT_TREE {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)? == (-1) {
                    mes(cx, &["The tree talks in an old tired voice..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Spirit Tree: You friend of gnome people, you friend of mine"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Spirit Tree: Would you like me to take you somewhere?"])?;
                    delay(cx, 3).await?;
                    let tree_menu: i32 =
                        multi_player_strs(cx, player, &["No thanks old tree", "Where can i go?"]).await?;
                    if tree_menu == 0 {
                        say(cx, Some(player), None, &["no thanks old tree"]).await?;
                    } else if tree_menu == 1 {
                        say(cx, Some(player), None, &["where can i go?"]).await?;
                        mes(cx, &["The tree talks again.."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@yel@Spirit Tree: You can travel to the trees"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@yel@Spirit Tree: Which are related to myself"])?;
                        delay(cx, 3).await?;
                        let travel_menu: i32 = multi_player_strs(
                            cx,
                            player,
                            &["Battlefield of Khazard", "Forest north of Varrock", "the gnome tree village"],
                        )
                        .await?;
                        if (travel_menu >= 0) && (travel_menu <= 2) {
                            mes(cx, &["You place your hands on the dry tough bark of the spirit tree"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["and feel a surge of energy run through your veins"])?;
                            delay(cx, 3).await?;
                            self.break_plague_sample(cx, player)?;
                            if travel_menu == 0 {
                                player.teleport_i32_i32_bool(cx, 629, 629, false)?;
                            } else if travel_menu == 1 {
                                player.teleport_i32_i32_bool(cx, 161, 453, false)?;
                            } else if travel_menu == 2 {
                                player.teleport_i32_i32_bool(cx, 656, 694, false)?;
                            }
                        }
                    }
                } else {
                    player.message(cx, Some("the tree doesn't feel like talking"))?;
                }
            } else {
                /* GRAND SPIRIT TREE - TREE GNOME VILLAGE
                 *  NOTE: may be reached by completing Grand Tree but does not teleport you back there unless you have completed Tree Gnome Village quest
                 *  **/
                if obj.get_id(cx)? == SpiritTrees::TREE_GNOME_VILLAGE_SPIRIT_TREE {
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TREE_GNOME_VILLAGE)?
                        == (-1)
                    {
                        mes(cx, &["The tree talks in an old tired voice..."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@yel@Spirit Tree: You friend of gnome people, you friend of mine"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@yel@Spirit Tree: Would you like me to take you somewhere?"])?;
                        delay(cx, 3).await?;
                        let tree_menu: i32 =
                            multi_player_strs(cx, player, &["No thanks old tree", "Where can i go?"]).await?;
                        if tree_menu == 0 {
                            say(cx, Some(player), None, &["no thanks old tree"]).await?;
                        } else if tree_menu == 1 {
                            say(cx, Some(player), None, &["where can i go?"]).await?;
                            mes(cx, &["The tree talks again.."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@yel@Spirit Tree: You can travel to the trees"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@yel@Spirit Tree: Which are related to myself"])?;
                            delay(cx, 3).await?;
                            let travel_menu: i32 = multi_player_strs(
                                cx,
                                player,
                                &["Battlefield of Khazard", "Forest north of Varrock", "the gnome stronghold"],
                            )
                            .await?;
                            if (travel_menu >= 0) && (travel_menu <= 2) {
                                mes(cx, &["You place your hands on the dry tough bark of the spirit tree"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["and feel a surge of energy run through your veins"])?;
                                delay(cx, 3).await?;
                                self.break_plague_sample(cx, player)?;
                                if travel_menu == 0 {
                                    player.teleport_i32_i32_bool(cx, 629, 629, false)?;
                                } else if travel_menu == 1 {
                                    player.teleport_i32_i32_bool(cx, 161, 453, false)?;
                                } else if travel_menu == 2 {
                                    player.teleport_i32_i32_bool(cx, 703, 487, false)?;
                                }
                            }
                        }
                    } else {
                        player.message(cx, Some("The tree doesn't feel like talking"))?;
                    }
                } else {
                    /* EDGEVILLE VARROCK tree **/
                    /* Battle field of Khazard tree **/
                    if obj.get_id(cx)? == SpiritTrees::YOUNG_SPIRIT_TREES {
                        if player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TREE_GNOME_VILLAGE)?
                            == (-1)
                        {
                            player.message(cx, Some("The young spirit tree talks.."))?;
                            mes(cx, &["@yel@Young Spirit Tree: Hello gnome friend"])?;
                            delay(cx, 3).await?;
                            mes(
                                cx,
                                &["@yel@Young Spirit Tree: Would you like to travel to the home of the tree gnomes?"],
                            )?;
                            delay(cx, 3).await?;
                            let tree_menu: i32 = multi_player_strs(cx, player, &["No thank you", "Yes please"]).await?;
                            if tree_menu == 0 {
                                say(cx, Some(player), None, &["No thank you"]).await?;
                            } else if tree_menu == 1 {
                                say(cx, Some(player), None, &["Yes please"]).await?;
                                mes(cx, &["You place your hands on the dry tough bark of the spirit tree"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["and feel a surge of energy run through your veins"])?;
                                delay(cx, 3).await?;
                                self.break_plague_sample(cx, player)?;
                                player.teleport_i32_i32_bool(cx, 658, 695, false)?;
                            }
                        } else {
                            player.message(cx, Some("The tree doesn't feel like talking"))?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
