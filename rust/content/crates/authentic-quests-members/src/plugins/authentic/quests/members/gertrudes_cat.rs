// Translated from fastrsc/content/plugins/authentic/quests/members/GertrudesCat.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_obj_trigger::UseObjTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_lumbridge_carol::ALumbridgeCarol;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct GertrudesCat {
    me: Weak<GertrudesCat>,
}
impl GertrudesCat {
    pub fn new(cx: &Cx) -> Result<Rc<GertrudesCat>> {
        Ok(Rc::new_cyclic(|me| GertrudesCat { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GertrudesCat> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    // All recreated/reconstructed
    pub async fn free_player_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if n.get_id(cx)? == NpcId::GERTRUDE.id() {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Hello again, adventurer", "i'm a bit busy now", "come back another time, please"],
            )
            .await?;
        } else if (n.get_id(cx)? == NpcId::SHILOP.id()) || (n.get_id(cx)? == NpcId::WILOUGH.id()) {
            npcsay(cx, Some(player), Some(n), &["i'm busy", "don't bother me around"]).await?;
        } else if (n.get_id(cx)? == NpcId::KANEL.id()) || (n.get_id(cx)? == NpcId::PHILOP.id()) {
            // probably nothing
        }
        Ok(())
    }
}
impl QuestInterface for GertrudesCat {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::GERTRUDES_CAT);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Gertrude's Cat (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.gertrudes_cat.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.gertrudes_cat.get().reward(cx)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            player.message(cx, Some("well done, you have completed gertrudes cat quest"))?;
            Ok(())
        })
    }
}
impl DropObjTrigger for GertrudesCat {
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::KITTENS.id());
    }
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::KITTENS.id() {
                mes(cx, &["you drop the kittens"])?;
                delay(cx, 3).await?;
                mes(cx, &["they run back to the crate"])?;
                delay(cx, 3).await?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KITTENS.id())?))?;
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for GertrudesCat {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 199) && (obj.get_y(cx)? == 438));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 199) && (obj.get_y(cx)? == 438) {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GERTRUDES_CAT)? >= 2)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GERTRUDES_CAT)? == (-1))
                {
                    player.message(cx, Some("you find a crack in the fence"))?;
                    player.message(cx, Some("you walk through"))?;
                    if player.get_x(cx)? <= 50 {
                        player.teleport_i32_i32_bool(cx, 51, 438, false)?;
                    } else {
                        player.teleport_i32_i32_bool(cx, 50, 438, false)?;
                    }
                } else {
                    player.message(cx, Some("you search the fence"))?;
                    player.message(cx, Some("but can't see a way through"))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for GertrudesCat {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 1039) || (obj.get_id(cx)? == 1041)) || (obj.get_id(cx)? == 1040));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 1039 {
                mes(cx, &["you search the crate..."])?;
                delay(cx, 3).await?;
                mes(cx, &["...but find nothing..."])?;
                delay(cx, 3).await?;
                if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KITTENS.id(), None)?
                    || (!player.get_cache(cx)?.has_key(cx, Some("cat_sardine"))?))
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 3))
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    //nothing
                } else {
                    mes(cx, &["...you hear a cat's purring close by"])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == 1041 {
                mes(cx, &["you search the barrel..."])?;
                delay(cx, 3).await?;
                mes(cx, &["...but find nothing..."])?;
                delay(cx, 3).await?;
                if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KITTENS.id(), None)?
                    || (!player.get_cache(cx)?.has_key(cx, Some("cat_sardine"))?))
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 3))
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    //nothing
                } else {
                    mes(cx, &["...you hear a cat's purring close by"])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == 1040 {
                mes(cx, &["you search the crate..."])?;
                delay(cx, 3).await?;
                if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KITTENS.id(), None)?
                    || (!player.get_cache(cx)?.has_key(cx, Some("cat_sardine"))?))
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 3))
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    mes(cx, &["you find nothing..."])?;
                    delay(cx, 3).await?;
                } else {
                    mes(cx, &["...and find two kittens"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::KITTENS.id(), 1)?;
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for GertrudesCat {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok((i.get_id(cx)? == ItemId::GERTRUDES_CAT.id()) && (i.get_y(cx)? == 2327));
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (i.get_id(cx)? == ItemId::GERTRUDES_CAT.id()) && (i.get_y(cx)? == 2327) {
                let damage: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 2)? + 1;
                mes(cx, &["you attempt to pick up the cat"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("but the cat scratches you"))?;
                player.damage(cx, damage)?;
                say(cx, Some(player), None, &["ouch"]).await?;
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GERTRUDES_CAT)? >= 3)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GERTRUDES_CAT)? == (-1))
                {
                    return Ok(());
                }
                if player.get_cache(cx)?.has_key(cx, Some("cat_sardine"))?
                    && player.get_cache(cx)?.has_key(cx, Some("cat_milk"))?
                {
                    mes(cx, &["the cats seems afraid to leave"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["she keeps meowing"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["in the distance you hear kittens purring"])?;
                    delay(cx, 3).await?;
                }
                if !player.get_cache(cx)?.has_key(cx, Some("cat_milk"))? {
                    player.message(cx, Some("the cats seems to be thirsty"))?;
                }
                if player.get_cache(cx)?.has_key(cx, Some("cat_milk"))?
                    && (!player.get_cache(cx)?.has_key(cx, Some("cat_sardine"))?)
                {
                    player.message(cx, Some("the cats seems to be hungry"))?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for GertrudesCat {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::GERTRUDE.id(),
                NpcId::SHILOP.id(),
                NpcId::WILOUGH.id(),
                NpcId::KANEL.id(),
                NpcId::PHILOP.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)? {
                self.free_player_dialogue(cx, player, n).await?;
                return Ok(());
            }
            if (n.get_id(cx)? == NpcId::KANEL.id()) || (n.get_id(cx)? == NpcId::PHILOP.id()) {
                player.message(cx, Some("The boy's busy playing"))?;
            } else if n.get_id(cx)? == NpcId::GERTRUDE.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello, are you ok?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["do i look ok?...those kids drive me crazy", "...i'm sorry,  it's just, ive lost her"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["lost who?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["fluffs, poor fluffs, she never hurt anyone"]).await?;
                        say(cx, Some(player), Some(n), &["who's fluffs"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "my beloved feline friend fluffs",
                                "she's been purring by my side for almost a decade",
                                "please, could you go search for her...",
                                "...while i look over the kids?",
                            ],
                        )
                        .await?;
                        let first: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "well, i suppose i could",
                                "what's in it for me?",
                                "sorry, i'm too busy to play pet rescue",
                            ],
                        )
                        .await?;
                        if first == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "really?, thank you so much",
                                    "i really have no idea where she could be",
                                    "i think my sons, shilop and Wilough, saw the cat last",
                                    "they'll be out in the market place",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["alright then, i'll see what i can do"]).await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                        } else if first == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i'm sorry, i'm too poor to pay you anything",
                                    "the best i could offer is a warm meal",
                                    "so, can you help?",
                                ],
                            )
                            .await?;
                            let second: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["well, i suppose i could", "sorry, i'm too busy to play pet rescue"],
                            )
                            .await?;
                            if second == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "really?, thank you so much",
                                        "i really have no idea where she could be",
                                        "i think my sons, shilop and Wilough, saw the cat last",
                                        "they'll be out in the market place",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["alright then, i'll see what i can do"]).await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                            } else if second == 1 {
                                npcsay(cx, Some(player), Some(n), &[" well, ok then, i'll have to find someone else"])
                                    .await?;
                            }
                        } else if first == 2 {
                            npcsay(cx, Some(player), Some(n), &[" well, ok then, i'll have to find someone else"])
                                .await?;
                        }
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello gertrude"]).await?;
                        npcsay(cx, Some(player), Some(n), &["have you seen my poor fluffs?"]).await?;
                        say(cx, Some(player), Some(n), &["i'm afraid not"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what about shilop?"]).await?;
                        say(cx, Some(player), Some(n), &["no sign of him either"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hmmm...strange, he should be at the market"]).await?;
                    }
                    2 => {
                        if (!player.get_cache(cx)?.has_key(cx, Some("cat_milk"))?)
                            && (!player.get_cache(cx)?.has_key(cx, Some("cat_sardine"))?)
                        {
                            say(cx, Some(player), Some(n), &["hello gertrude"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello again, did you manage to find shilop?",
                                    "i can't keep an eye on him for the life of me",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["he does seem quite a handfull"]).await?;
                            npcsay(cx, Some(player), Some(n), &["you have no idea!.... did he help at all?"]).await?;
                            say(cx, Some(player), Some(n), &["i think so, i'm just going to look now"]).await?;
                            npcsay(cx, Some(player), Some(n), &["thanks again adventurer"]).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("cat_milk"))?
                            && (!player.get_cache(cx)?.has_key(cx, Some("cat_sardine"))?)
                        {
                            say(cx, Some(player), Some(n), &["hello again"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hello, how's it going?, any luck?"]).await?;
                            say(cx, Some(player), Some(n), &["yes, i've found fluffs"]).await?;
                            npcsay(cx, Some(player), Some(n), &["well well, you are clever, did you bring her back?"])
                                .await?;
                            say(cx, Some(player), Some(n), &["well, that's the thing, she refuses to leave"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "oh dear, oh dear, maybe she's just hungry",
                                    "she loves doogle sardines but i'm all out",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["doogle sardines?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "yes, raw sardines seasoned with doogle leaves",
                                    "unfortunatly i've used all my doogle leaves",
                                    "but you may find some in the woods out back",
                                ],
                            )
                            .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("cat_sardine"))? {
                            say(cx, Some(player), Some(n), &["hi"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hey traveller, did fluffs eat the sardines?"]).await?;
                            say(cx, Some(player), Some(n), &["yeah, she loved them, but she still won't leave"])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["well that is strange, there must be a reason!"])
                                .await?;
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello gertrude", "fluffs ran off with her two kittens"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "you're back , thank you, thank you",
                                "fluffs just came back, i think she was just upset...",
                                "...as she couldn't find her kittens",
                            ],
                        )
                        .await?;
                        mes(cx, &["gertrude gives you a hug"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["if you hadn't found her kittens they'd have died out there"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["that's ok, i like to do my bit"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i don't know how to thank you",
                                "I have no real material possessions..but i do have kittens",
                                "..i can only really look after one",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["well, if it needs a home"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i would sell it to my cousin in west ardounge..",
                                "i hear there's a rat epidemic there..but it's too far",
                                "here you go, look after her and thank you again",
                            ],
                        )
                        .await?;
                        mes(cx, &["gertrude gives you a kitten..."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["...and some food"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::KITTEN.id(), 1)?;
                        give(cx, Some(player), ItemId::CHOCOLATE_CAKE.id(), 1)?;
                        give(cx, Some(player), ItemId::STEW.id(), 1)?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::GERTRUDES_CAT)
                            .await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello again gertrude"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well hello adventurer, how are you?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KITTEN.id(), None)?
                            || nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::KITTEN.id())?
                        {
                            say(cx, Some(player), Some(n), &["pretty good thanks, yourself?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["same old, running after shilob most of the time"])
                                .await?;
                            say(cx, Some(player), Some(n), &["never mind, i'm sure he'll calm down with age"]).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["i'm ok, but i lost my kitten"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "that is a shame..as it goes fluffs just had more",
                                    "i'm selling them at 100 coins each...",
                                    "...it was shilop's idea",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["!"]).await?;
                            npcsay(cx, Some(player), Some(n), &["would you like one"]).await?;
                            let menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["yes please", "no thanks, i've paid that boy enough already"],
                            )
                            .await?;
                            if menu == 0 {
                                npcsay(cx, Some(player), Some(n), &["ok then, here you go"]).await?;
                                if player
                                    .get_carried_items(cx)?
                                    .get_inventory(cx)?
                                    .count_id_i32(cx, ItemId::COINS.id())?
                                    >= 100
                                {
                                    say(cx, Some(player), Some(n), &["thanks"]).await?;
                                    mes(cx, &["gertrude gives you another kitten"])?;
                                    delay(cx, 3).await?;
                                    // The coins may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                                    if player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 100)?))?
                                        == ((-1) as i64)
                                    {
                                        return Ok(());
                                    }
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .get_inventory(cx)?
                                        .add(cx, Some(Item::new(cx, ItemId::KITTEN.id())?))?;
                                } else {
                                    say(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["oops, looks like i'm a bit short", "i'll have to come back later"],
                                    )
                                    .await?;
                                }
                            } else if menu == 1 {
                                // NOTHING
                            }
                        }
                    }
                    _ => {}
                }
            } else {
                //shilop & wilough same dialogue
                if (n.get_id(cx)? == NpcId::SHILOP.id()) || (n.get_id(cx)? == NpcId::WILOUGH.id()) {
                    if nn(&config(cx)?)?.a_lumbridge_carol(cx)? && (n.get_id(cx)? == NpcId::SHILOP.id()) {
                        if ALumbridgeCarol::in_party_room(cx, n)? {
                            ALumbridgeCarol::party_dialogue(cx, player, n).await?;
                            return Ok(());
                        }
                        let stage: i32 = ALumbridgeCarol::get_stage(cx, player)?;
                        if (stage >= ALumbridgeCarol::FIND_SHILOP) && (stage <= ALumbridgeCarol::GET_SWORD) {
                            ALumbridgeCarol::shilop_dialogue(cx, player, n, stage).await?;
                            return Ok(());
                        }
                    }
                    match player.get_quest_stage_quest_interface(cx, self.rc())? {
                        0 => {
                            say(cx, Some(player), Some(n), &["hello youngster"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i don't talk to strange old people"]).await?;
                        }
                        1 => {
                            say(cx, Some(player), Some(n), &["hello there, i've been looking for you"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i didn't mean to take it!, i just forgot to pay"])
                                .await?;
                            say(cx, Some(player), Some(n), &["what?...i'm trying to help your mum find fluffs"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "ohh..., well, in that case i might be able to help",
                                    "fluffs followed me to my secret play area..",
                                    "i haven't seen him since",
                                ],
                            )
                            .await?;
                            // NOTE: misgendered fluffs; she's usually referred to as female.
                            say(cx, Some(player), Some(n), &["and where is this play area?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["if i told you that, it wouldn't be a secret"]).await?;
                            let first: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &[
                                    "tell me sonny, or i will hurt you",
                                    "what will make you tell me?",
                                    "well never mind, fluffs' loss",
                                ],
                            )
                            .await?;
                            //do not send over
                            if first == 0 {
                                say(cx, Some(player), Some(n), &["tell me sonny, or i will hurt you"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "w..w..what? y..you wouldn't, a young lad like me",
                                        "i'd have you behind bars before nightfall",
                                    ],
                                )
                                .await?;
                                mes(cx, &["you decide it's best not to hurt the boy"])?;
                                delay(cx, 3).await?;
                            } else if first == 1 {
                                say(cx, Some(player), Some(n), &["what will make you tell me?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["well...now you ask, i am a bit short on cash"])
                                    .await?;
                                say(cx, Some(player), Some(n), &["how much?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["100 coins should cover it"]).await?;
                                say(cx, Some(player), Some(n), &["100 coins!, why should i pay you?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "you shouldn't, but i won't help otherwise",
                                        "i never liked that cat any way, so what do you say?",
                                    ],
                                )
                                .await?;
                                let second: i32 =
                                    multi(cx, player, Some(n), &["i'm not paying you a penny", "ok then, i'll pay"])
                                        .await?;
                                if second == 0 {
                                    npcsay(cx, Some(player), Some(n), &["ok then, i find another way to make money"])
                                        .await?;
                                } else if second == 1 {
                                    if player
                                        .get_carried_items(cx)?
                                        .get_inventory(cx)?
                                        .count_id_i32(cx, ItemId::COINS.id())?
                                        >= 100
                                    {
                                        say(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["there you go, now where did you see fluffs?"],
                                        )
                                        .await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "i play at an abandoned lumber mill to the north..",
                                                "just beyond the jolly boar inn...",
                                                "i saw fluffs running around in there",
                                            ],
                                        )
                                        .await?;
                                        say(cx, Some(player), Some(n), &["anything else?"]).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "well, you'll have to find a broken fence to get in",
                                                "i'm sure you can manage that",
                                            ],
                                        )
                                        .await?;
                                        mes(cx, &["you give the lad 100 coins"])?;
                                        delay(cx, 3).await?;
                                        // The coins may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                        if player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 100)?))?
                                            == ((-1) as i64)
                                        {
                                            return Ok(());
                                        }
                                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                                    } else {
                                        say(cx, Some(player), Some(n), &["but i'll have to get some money first"])
                                            .await?;
                                        npcsay(cx, Some(player), Some(n), &["i'll be waiting"]).await?;
                                    }
                                }
                            } else if first == 2 {
                                say(cx, Some(player), Some(n), &["well, never mind, fluffs' loss"]).await?;
                                npcsay(cx, Some(player), Some(n), &["i'm sure my mum will get over it"]).await?;
                            }
                        }
                        2 | 3 => {
                            say(cx, Some(player), Some(n), &["where did you say you saw fluffs?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "weren't you listerning?, i saw the flee bag...",
                                    "...in the old lumber mill just north east of here",
                                    "just walk past the jolly boar inn and you should find it",
                                ],
                            )
                            .await?;
                        }
                        -1 => {
                            say(cx, Some(player), Some(n), &["hello again"]).await?;
                            npcsay(cx, Some(player), Some(n), &["you think you're tough do you?"]).await?;
                            say(cx, Some(player), Some(n), &["pardon?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i can beat anyone up"]).await?;
                            say(cx, Some(player), Some(n), &["really"]).await?;
                            mes(cx, &["the boy begins to jump around with his fists up"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["you decide it's best not to kill him just yet"])?;
                            delay(cx, 3).await?;
                        }
                        _ => {}
                    }
                }
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for GertrudesCat {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(compare_items_ids(cx, item1, item2, ItemId::RAW_SARDINE.id(), ItemId::DOOGLE_LEAVES.id())?);
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if compare_items_ids(cx, item1, item2, ItemId::RAW_SARDINE.id(), ItemId::DOOGLE_LEAVES.id())? {
                mes(cx, &["you rub the doogle leaves over the sardine"])?;
                delay(cx, 3).await?;
                // The leaves or the sardine may be gone by the end of the rub, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, ItemId::DOOGLE_LEAVES.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::RAW_SARDINE.id(), 1)?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DOOGLE_LEAVES.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAW_SARDINE.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::SEASONED_SARDINE.id())?))?;
            }
            Ok(())
        })
    }
}
impl UseObjTrigger for GertrudesCat {
    fn block_use_obj(&self, cx: &Cx, player: Player, item: GroundItem, my_item: Item) -> Result<bool> {
        return Ok((((my_item.get_catalog_id(cx)? == ItemId::MILK.id())
            || (my_item.get_catalog_id(cx)? == ItemId::SEASONED_SARDINE.id()))
            || (my_item.get_catalog_id(cx)? == ItemId::KITTENS.id()))
            && (item.get_id(cx)? == ItemId::GERTRUDES_CAT.id()));
    }
    fn on_use_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem, my_item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_quest_stage(cx, self.get_quest_id(cx)?)? != 2 {
                if (my_item.get_catalog_id(cx)? == ItemId::MILK.id())
                    && (item.get_id(cx)? == ItemId::GERTRUDES_CAT.id())
                {
                    player.message(cx, Some("the cat doesn't seem to be thirsty"))?;
                } else if (my_item.get_catalog_id(cx)? == ItemId::SEASONED_SARDINE.id())
                    && (item.get_id(cx)? == ItemId::GERTRUDES_CAT.id())
                {
                    player.message(cx, Some("the cat doesn't seem to be hungry"))?;
                } else if (my_item.get_catalog_id(cx)? == ItemId::KITTENS.id())
                    && (item.get_id(cx)? == ItemId::GERTRUDES_CAT.id())
                {
                    player.message(cx, Some("the cat doesn't seem to be lonely"))?;
                }
                return Ok(());
            }
            if (my_item.get_catalog_id(cx)? == ItemId::MILK.id()) && (item.get_id(cx)? == ItemId::GERTRUDES_CAT.id()) {
                mes(cx, &["you give the cat some milk"])?;
                delay(cx, 3).await?;
                mes(cx, &["she really enjoys it"])?;
                delay(cx, 3).await?;
                mes(cx, &["but she now seems to be hungry"])?;
                delay(cx, 3).await?;
                // The milk may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())? {
                    return Ok(());
                }
                player.get_cache(cx)?.store(cx, Some("cat_milk"), true)?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MILK.id())?))?;
            } else if (my_item.get_catalog_id(cx)? == ItemId::SEASONED_SARDINE.id())
                && (item.get_id(cx)? == ItemId::GERTRUDES_CAT.id())
            {
                if player.get_cache(cx)?.has_key(cx, Some("cat_milk"))? {
                    mes(cx, &["you give the cat the sardine"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["the cat gobbles it up"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["she still seems scared of leaving"])?;
                    delay(cx, 3).await?;
                    // The sardine may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SEASONED_SARDINE.id())? {
                        return Ok(());
                    }
                    player.get_cache(cx)?.store(cx, Some("cat_sardine"), true)?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::SEASONED_SARDINE.id())?))?;
                }
            } else if (my_item.get_catalog_id(cx)? == ItemId::KITTENS.id())
                && (item.get_id(cx)? == ItemId::GERTRUDES_CAT.id())
            {
                mes(cx, &["you place the kittens by their mother"])?;
                delay(cx, 3).await?;
                mes(cx, &["she purrs at you appreciatively"])?;
                delay(cx, 3).await?;
                mes(cx, &["and then runs off home with her kittens"])?;
                delay(cx, 3).await?;
                // The kittens may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KITTENS.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                player.get_cache(cx)?.remove(cx, Some("cat_milk"))?;
                player.get_cache(cx)?.remove(cx, Some("cat_sardine"))?;
                player.get_world(cx)?.unregister_item(cx, Some(item))?;
            }
            Ok(())
        })
    }
}
