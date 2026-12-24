// Translated from fastrsc/content/plugins/authentic/quests/members/SeaSlug.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::create_ground_item_delayed_remove;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct SeaSlug {
    me: Weak<SeaSlug>,
}
impl SeaSlug {
    pub fn new(cx: &Cx) -> Result<Rc<SeaSlug>> {
        Ok(Rc::new_cyclic(|me| SeaSlug { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SeaSlug> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn check_torch_crossing(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_TORCH.id(), Some(false))? {
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LIT_TORCH.id())?))?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::UNLIT_TORCH.id())?))?;
            mes(cx, &["your torch goes out on the crossing"])?;
            delay(cx, 3).await?;
        }
        Ok(())
    }
}
impl QuestInterface for SeaSlug {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::SEA_SLUG);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Sea Slug (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.sea_slug.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.sea_slug.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            player.message(cx, Some("well done, you have completed the sea slug quest"))?;
            Ok(())
        })
    }
}
impl OpBoundTrigger for SeaSlug {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 124);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 124 {
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 5 {
                    mes(cx, &["you kick the loose panel"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["the wood is rotten and crumbles away"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["leaving an opening big enough for kennith to climb through"])?;
                    delay(cx, 3).await?;
                    player.get_cache(cx)?.store(cx, Some("loose_panel"), true)?;
                } else {
                    mes(cx, &["you kick the loose panal"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["nothing interesting happens"])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for SeaSlug {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 458) || (obj.get_id(cx)? == 453));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 458 {
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? < 5 {
                    mes(cx, &["You climb up the ladder"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 494, 1561, false)?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 5 {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_TORCH.id(), Some(false))? {
                        let damage: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 1)? + 7;
                        player.message(cx, Some("You attempt to climb up the ladder"))?;
                        player.message(cx, Some("the fishermen approach you"))?;
                        player.message(cx, Some("and throw you back down the ladder"))?;
                        player.damage(cx, damage)?;
                        say(cx, Some(player), None, &["ouch"]).await?;
                    } else {
                        mes(cx, &["You climb up the ladder"])?;
                        delay(cx, 3).await?;
                        player.teleport_i32_i32_bool(cx, 494, 1561, false)?;
                        player.message(cx, Some("the fishermen seem afraid of your torch"))?;
                    }
                }
            } else if obj.get_id(cx)? == 453 {
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 5 {
                    mes(cx, &["you rotate the crane around"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["to the far platform"])?;
                    delay(cx, 3).await?;
                    let first_rotation: GameObject =
                        GameObject::new(cx, obj.get_world(cx)?, obj.get_location(cx)?, 453, 5, 0)?;
                    player.get_world(cx)?.replace_game_object(cx, Some(obj), Some(first_rotation))?;
                    delay_none(cx).await?;
                    let second_rotation: GameObject =
                        GameObject::new(cx, obj.get_world(cx)?, obj.get_location(cx)?, 453, 6, 0)?;
                    player.get_world(cx)?.replace_game_object(cx, Some(obj), Some(second_rotation))?;
                    say(cx, Some(player), None, &["jump on kennith!"]).await?;
                    player.message(cx, Some("kennith comes out through the broken panal"))?;
                    let third_rotation: GameObject =
                        GameObject::new(cx, obj.get_world(cx)?, obj.get_location(cx)?, 453, 5, 0)?;
                    player.get_world(cx)?.replace_game_object(cx, Some(obj), Some(third_rotation))?;
                    delay_none(cx).await?;
                    let fourth_rotation: GameObject =
                        GameObject::new(cx, obj.get_world(cx)?, obj.get_location(cx)?, 453, 4, 0)?;
                    player.get_world(cx)?.replace_game_object(cx, Some(obj), Some(fourth_rotation))?;
                    mes(cx, &["he climbs onto the fishing net"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you rotate the crane back around"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["and lower kennith to the row boat waiting below"])?;
                    delay(cx, 3).await?;
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 6)?;
                    player.get_cache(cx)?.remove(cx, Some("loose_panel"))?;
                    player.get_cache(cx)?.remove(cx, Some("lit_torch"))?;
                } else if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? > 0)
                    && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? < 5)
                {
                    mes(cx, &["you rotate the crane around"])?;
                    delay(cx, 3).await?;
                } else {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for SeaSlug {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(i.get_id(cx)? == ItemId::SEASLUG.id());
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::SEASLUG.id() {
                let damage: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 8)? + 1;
                player.message(cx, Some("you pick up the seaslug"))?;
                player.message(cx, Some("it sinks its teeth deep into you hand"))?;
                player.damage(cx, damage)?;
                say(cx, Some(player), None, &["ouch"]).await?;
                player.message(cx, Some("you drop the sea slug"))?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for SeaSlug {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::CAROLINE.id(),
                NpcId::HOLGART_LAND.id(),
                NpcId::HOLGART_PLATFORM.id(),
                NpcId::HOLGART_ISLAND.id(),
                NpcId::KENNITH.id(),
                NpcId::KENT.id(),
                NpcId::PLATFORM_FISHERMAN_GOLDEN.id(),
                NpcId::PLATFORM_FISHERMAN_PURPLE.id(),
                NpcId::PLATFORM_FISHERMAN_GRAY.id(),
                NpcId::BAILEY.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KENT.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    4 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["oh thank Saradomin", "i thought i would be left out here forever"],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["your wife sent me out to find you and your boy", "kennith's fine he's on the platform"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i knew the row boat wasn't sea worthy",
                                "i couldn't risk bringing him along but you must get him of that platform",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["what's going on on there?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "five days ago we pulled in huge catch",
                                "as well as fish we caught small slug like sea creatures, hundreds of them",
                                "that's when the fishermen began to act strange",
                                "it was the sea slugs, they attach themselves to your body",
                                "and somehow take over the mind of the carrier",
                                "i told Kennith to hide until i returned but i was washed up here",
                                "please go back and get my boy",
                                "you can send help for me later",
                                "traveler wait!",
                            ],
                        )
                        .await?;
                        mes(cx, &["kent reaches behind your neck"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["slooop"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["he pulls a sea slug from under your top"])?;
                        delay(cx, 3).await?;
                        //kent drops slug at 511, 636 and stays for about 12s
                        create_ground_item_delayed_remove(
                            cx,
                            GroundItem::new(
                                cx,
                                player.get_world(cx)?,
                                ItemId::SEASLUG.id(),
                                511,
                                636,
                                1,
                                Some(player),
                            )?,
                            12000,
                        )?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["a few more minutes and that thing would have full control you body"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["yuck..thanks kent"]).await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 5)?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["oh my", "i must get back to shore"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::KENNITH.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    3 => {
                        say(cx, Some(player), Some(n), &["are you okay young one?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["no i want my daddy"]).await?;
                        say(cx, Some(player), Some(n), &["Where is your father?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "he went to get help days ago",
                                "the nasty fisher men tried to throw me and daddy into the sea",
                                "so he told me to hide in here",
                            ],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["that's good advice", "you stay here and i'll go try and find your father"],
                        )
                        .await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 4)?;
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["are you okay?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i want to see daddy"]).await?;
                        say(cx, Some(player), Some(n), &["i'm working on it"]).await?;
                    }
                    5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("loose_panel"))? {
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["kennith i've made an opening in the wall", "you can come out there"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["are their any sea slugs on the other side?"]).await?;
                            say(cx, Some(player), Some(n), &["not one"]).await?;
                            npcsay(cx, Some(player), Some(n), &["how will i get down stairs"]).await?;
                            say(cx, Some(player), Some(n), &["i'll figure that out in a moment"]).await?;
                            npcsay(cx, Some(player), Some(n), &["okay, when you have i'll come out"]).await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(n), &["hello kennith", "are you okay?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["no i want my daddy"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "you'll be able to see him soon",
                                "first we need to get you back to land",
                                "come with me to the boat",
                            ],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["no"]).await?;
                        say(cx, Some(player), Some(n), &["what, why not?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i'm scared of those nasty sea slugs", "i won't go near them"],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["okay, you wait here and i'll figure another way to get you out"],
                        )
                        .await?;
                    }
                    6 | -1 => {
                        mes(cx, &["He doesn't seem interested in talking"])?;
                        delay(cx, 3).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::BAILEY.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    3 | 4 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well hello there", "what are you doing here?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["i'm trying to find out what happened to a boy named kennith"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["oh, you mean kent's son", "he's around somewhere, probably hiding"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["hiding from what?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["haven't you seen all those things out there?"]).await?;
                        say(cx, Some(player), Some(n), &["the sea slugs?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "ever since we pulled up that haul something strange has been going on",
                                "the fishermen spend all day pulling in hauls of fish",
                                "only to throw back the fish and keep those nasty sea slugs",
                                "what am i supposed to do with those",
                                "i haven't figured out how to kill one yet",
                                "if i put them near the stove they squirm and jump away",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i doubt they would taste too good"]).await?;
                    }
                    5 => {
                        if !player.get_cache(cx)?.has_key(cx, Some("lit_torch"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "oh thank god it's you",
                                    "they've all gone mad i tell you",
                                    "one of the fishermen tried to throw me into the sea",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["they're all being controlled by the sea slugs"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i figured as much"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["i need to get kennith of this platform but i can't get past the fishermen"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["the sea slugs are scared of heat", "i figured that out when i tried to cook them"],
                            )
                            .await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::UNLIT_TORCH.id(),
                                Some(false),
                            )? {
                                npcsay(cx, Some(player), Some(n), &["here"]).await?;
                                mes(cx, &["bailey gives you a torch"])?;
                                delay(cx, 3).await?;
                                give(cx, Some(player), ItemId::UNLIT_TORCH.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "i doubt the fishermen will come near you if you can get this torch to light",
                                        "the only problem is all the wood and flint is damp",
                                        "i can't light a thing",
                                    ],
                                )
                                .await?;
                            } else {
                                say(cx, Some(player), Some(n), &["i better figure a way to light this torch"]).await?;
                            }
                        } else {
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_TORCH.id(), Some(false))? {
                                say(cx, Some(player), Some(n), &["i've managed to light the torch"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "well done traveler",
                                        "you better get kennith out of here soon",
                                        "the fishermen are becoming stranger by the minute",
                                        "and they keep pulling up those blasted sea slugs",
                                    ],
                                )
                                .await?;
                            } else if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::UNLIT_TORCH.id(),
                                Some(false),
                            )? {
                                //nothing
                            } else {
                                say(cx, Some(player), Some(n), &["i've managed to lose my torch"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["that was silly, fortunately i have another", "here, take it"],
                                )
                                .await?;
                                give(cx, Some(player), ItemId::UNLIT_TORCH.id(), 1)?;
                            }
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello bailey"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello again",
                                "i saw you managed to get kennith of the platform",
                                "well done, he wasn't safe around these slugs",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["are you going to come back with us?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "no, these fishermen are my friends",
                                "i'm sure they can be saved",
                                "i'm going to stay and try to get rid of all these slugs",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["you're braver than most", "take care of yourself bailey"])
                            .await?;
                        npcsay(cx, Some(player), Some(n), &["you to traveler"]).await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello bailey"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["well hello again traveler", "what brings you back out here"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["just looking around"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well don't go touching any of those blasted slugs"])
                            .await?;
                    }
                    _ => {}
                }
            } else if (n.get_id(cx)? == NpcId::PLATFORM_FISHERMAN_PURPLE.id())
                || (n.get_id(cx)? == NpcId::PLATFORM_FISHERMAN_GRAY.id())
            {
                say(cx, Some(player), Some(n), &["hello there"]).await?;
                player.message(cx, Some("his eyes are fixated"))?;
                player.message(cx, Some("starring at the sea"))?;
                npcsay(cx, Some(player), Some(n), &["must find family"]).await?;
                say(cx, Some(player), Some(n), &["what?"]).await?;
                npcsay(cx, Some(player), Some(n), &["soon we'll all be together"]).await?;
                say(cx, Some(player), Some(n), &["are you okay?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["must find family", "they're all under the blue", "deep deep under the blue"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["ermm..i'll leave you to it then"]).await?;
            } else if n.get_id(cx)? == NpcId::PLATFORM_FISHERMAN_GOLDEN.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                player.message(cx, Some("his eyes are fixated"))?;
                player.message(cx, Some("starring at the sea"))?;
                npcsay(cx, Some(player), Some(n), &["keep away human", "leave or face the deep blue"]).await?;
                say(cx, Some(player), Some(n), &["pardon?"]).await?;
                npcsay(cx, Some(player), Some(n), &["you'll all end up in the blue", "deep deep under the blue"])
                    .await?;
            } else if n.get_id(cx)? == NpcId::CAROLINE.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["is there any chance you could help me?"]).await?;
                        say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "it's my husband, he works on a fishing platform",
                                "once a month he takes our son kennith out with him",
                                "they usually write to me regularly but i've heard nothing all week",
                                "it's very strange",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["maybe the post was lost!"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "maybe, but no one's heard from the other fishermen on the platform",
                                "their families are becoming quite concerned",
                                "is there any chance you could visit the platform and find out what's going on?",
                            ],
                        )
                        .await?;
                        let first_menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["i suppose so, how do i get there?", "i'm sorry i'm too busy"],
                        )
                        .await?;
                        if first_menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["that's very good of you traveller", "my friend holgart will take you there"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["okay i'll go and see if they're ok"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i will reward you for your time",
                                    "and it'll give me great piece of mind",
                                    "to know kennith and my husband kent are safe",
                                ],
                            )
                            .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                        } else if first_menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["thats a shame"]).await?;
                            say(cx, Some(player), Some(n), &["bye"]).await?;
                            npcsay(cx, Some(player), Some(n), &["bye"]).await?;
                        }
                    }
                    1 | 2 | 3 | 4 | 5 => {
                        say(cx, Some(player), Some(n), &["hello caroline"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["brave adventurer have you any news about my son and his father?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i'm working on it now caroline"]).await?;
                        npcsay(cx, Some(player), Some(n), &["please bring them back safe and sound"]).await?;
                        say(cx, Some(player), Some(n), &["i'll do my best"]).await?;
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "brave adventurer you've returned",
                                "kennith told me about the strange going ons on the platform",
                                "i had no idea it was so serious",
                                "i could have lost my son and my husband if it wasn't for you",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["we found kent stranded on a island"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "yes, holgart told me and sent a rescue party out",
                                "kent's back at home now, resting with kennith",
                                "i don't think he'll be doing any fishing for a while",
                                "here, take these oyster pearls as a reward",
                                "they're worth a fair bit",
                                "and can be used to make lethal crossbow bolts",
                            ],
                        )
                        .await?;
                        player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::SEA_SLUG).await?;
                        say(cx, Some(player), Some(n), &["thanks"]).await?;
                        npcsay(cx, Some(player), Some(n), &["thank you", "take care of yourself adventurer"]).await?;
                        give(cx, Some(player), ItemId::QUEST_OYSTER_PEARLS.id(), 1)?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello again"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello traveler", "how are you?"]).await?;
                        say(cx, Some(player), Some(n), &["not bad thanks, yourself?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i'm good", "busy as always looking after kent and kennith but no complaints"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if ((n.get_id(cx)? == NpcId::HOLGART_LAND.id()) || (n.get_id(cx)? == NpcId::HOLGART_PLATFORM.id()))
                || (n.get_id(cx)? == NpcId::HOLGART_ISLAND.id())
            {
                /* Holgart */
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well hello m'laddy", "beautiful day isn't it"]).await?;
                        say(cx, Some(player), Some(n), &["not bad i suppose"]).await?;
                        npcsay(cx, Some(player), Some(n), &["just smell that sea air... beautiful"]).await?;
                        say(cx, Some(player), Some(n), &["hmm...lovely!"]).await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello m'hearty"]).await?;
                        say(cx, Some(player), Some(n), &["i would like a ride on your boat to the fishing platform"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i'm afraid it isn't sea worthy, it's full of holes",
                                "to fill the holes i'll need some swamp paste",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["swamp paste?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["yes, swamp tar mixed with flour heated over a fire"])
                            .await?;
                        say(cx, Some(player), Some(n), &["where can i find swamp tar?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "unfortunately the only supply of swamp tar is in the swamps below lumbridge",
                                "it's too far for an old man like me to travel",
                                "if you can make me some swamp paste i will give you a ride on my boat",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i'll see what i can do"]).await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hello holgart"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello m'hearty", "did you manage to make some swamp paste?"],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SWAMP_PASTE.id())?))?
                            != ((-1) as i64)
                        {
                            say(cx, Some(player), Some(n), &["yes i have some here"]).await?;
                            player.message(cx, Some("you give holgart the swamp paste"))?;
                            npcsay(cx, Some(player), Some(n), &["superb, this looks great"]).await?;
                            player.message(cx, Some("holgart smears the paste over the under side of his boat"))?;
                            npcsay(cx, Some(player), Some(n), &["that's done the job, now we can go", "jump aboard"])
                                .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                            let boat_menu: i32 =
                                multi(cx, player, Some(n), &["i'll come back later", "okay, lets do it"]).await?;
                            if boat_menu == 0 {
                                npcsay(cx, Some(player), Some(n), &["okay then", "i'll wait here for you"]).await?;
                            } else if boat_menu == 1 {
                                npcsay(cx, Some(player), Some(n), &["hold on tight"]).await?;
                                mes(cx, &["you board the small row boat"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["you arrive at the fishing platform"])?;
                                delay(cx, 3).await?;
                                player.teleport_i32_i32_bool(cx, 495, 618, false)?;
                            }
                        } else {
                            say(cx, Some(player), Some(n), &["i'm afraid not"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "to make it you need swamp tar mixed with flour heated over a fire",
                                    "the only supply of swamp tar is in the swamps below lumbridge",
                                    "i can't fix the row boat without it",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["ok, i'll try to find some"]).await?;
                        }
                    }
                    3 => {
                        if nn(&player.get_location(cx)?)?.in_ardougne(cx)? {
                            say(cx, Some(player), Some(n), &["hello holgart"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello again land lover",
                                    "there's some strange going's on, on that platform i tell you",
                                ],
                            )
                            .await?;
                            let go_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["will you take me there?", "i'm keeping away from there"],
                            )
                            .await?;
                            //do not send over
                            if go_menu == 0 {
                                say(cx, Some(player), Some(n), &["will you take me back there?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["of course m'hearty", "if that's what you want"])
                                    .await?;
                                mes(cx, &["you board the small row boat"])?;
                                delay(cx, 3).await?;
                                self.check_torch_crossing(cx, player).await?;
                                mes(cx, &["you arrive at the fishing platform"])?;
                                delay(cx, 3).await?;
                                player.teleport_i32_i32_bool(cx, 495, 618, false)?;
                            } else if go_menu == 1 {
                                say(cx, Some(player), Some(n), &["i'm keeping away from there"]).await?;
                                npcsay(cx, Some(player), Some(n), &["fair enough m'hearty"]).await?;
                            }
                        } else {
                            say(cx, Some(player), Some(n), &["hey holgart"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["have you had enough of this place yet?", "it's scaring me"],
                            )
                            .await?;
                            let go_back: i32 =
                                multi(cx, player, Some(n), &["no, i'm going to stay a while", "okay, lets go back"])
                                    .await?;
                            if go_back == 0 {
                                npcsay(cx, Some(player), Some(n), &["okay, you're the boss"]).await?;
                            } else if go_back == 1 {
                                npcsay(cx, Some(player), Some(n), &["okay m'hearty jump on"]).await?;
                                mes(cx, &["you arrive back on shore"])?;
                                delay(cx, 3).await?;
                                player.teleport_i32_i32_bool(cx, 515, 613, false)?;
                            }
                        }
                    }
                    4 => {
                        if nn(&player.get_location(cx)?)?.in_platform_area(cx)? {
                            say(cx, Some(player), Some(n), &["holgart, something strange is going on here"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["you're telling me", "none of the sailors seem to remember who i am"],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["apparently kenniths father left for help a couple of days ago"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "that's a worry, no ones heard from him on shore",
                                    "come on, we better go look for him",
                                ],
                            )
                            .await?;
                            mes(cx, &["you board the row boat"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["you arrive on a small island"])?;
                            delay(cx, 3).await?;
                            player.teleport_i32_i32_bool(cx, 512, 639, false)?;
                        } else if nn(&player.get_location(cx)?)?.in_ardougne(cx)? {
                            say(cx, Some(player), Some(n), &["hello holgart"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello again land lover",
                                    "there's some strange going's on, on that platform i tell you",
                                ],
                            )
                            .await?;
                            let go_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["will you take me there?", "i'm keeping away from there"],
                            )
                            .await?;
                            //do not send over
                            if go_menu == 0 {
                                say(cx, Some(player), Some(n), &["will you take me back there?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["of course m'hearty", "if that's what you want"])
                                    .await?;
                                mes(cx, &["you board the small row boat"])?;
                                delay(cx, 3).await?;
                                self.check_torch_crossing(cx, player).await?;
                                mes(cx, &["you arrive at the fishing platform"])?;
                                delay(cx, 3).await?;
                                player.teleport_i32_i32_bool(cx, 495, 618, false)?;
                            } else if go_menu == 1 {
                                say(cx, Some(player), Some(n), &["i'm keeping away from there"]).await?;
                                npcsay(cx, Some(player), Some(n), &["fair enough m'hearty"]).await?;
                            }
                        } else {
                            //kents island
                            say(cx, Some(player), Some(n), &["where are we?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["someway of mainland still", "you better see if old matey's okay"],
                            )
                            .await?;
                        }
                    }
                    5 => {
                        if nn(&player.get_location(cx)?)?.in_platform_area(cx)? {
                            say(cx, Some(player), Some(n), &["hey holgart"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["have you had enough of this place yet?", "it's scaring me"],
                            )
                            .await?;
                            let go_back: i32 =
                                multi(cx, player, Some(n), &["no, i'm going to stay a while", "okay, lets go back"])
                                    .await?;
                            if go_back == 0 {
                                npcsay(cx, Some(player), Some(n), &["okay, you're the boss"]).await?;
                            } else if go_back == 1 {
                                npcsay(cx, Some(player), Some(n), &["okay m'hearty jump on"]).await?;
                                mes(cx, &["you arrive back on shore"])?;
                                delay(cx, 3).await?;
                                player.teleport_i32_i32_bool(cx, 515, 613, false)?;
                            }
                        } else if nn(&player.get_location(cx)?)?.in_ardougne(cx)? {
                            say(cx, Some(player), Some(n), &["hello holgart"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello again land lover",
                                    "there's some strange going's on, on that platform i tell you",
                                ],
                            )
                            .await?;
                            let go_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["will you take me there?", "i'm keeping away from there"],
                            )
                            .await?;
                            //do not send over
                            if go_menu == 0 {
                                say(cx, Some(player), Some(n), &["will you take me back there?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["of course m'hearty", "if that's what you want"])
                                    .await?;
                                mes(cx, &["you board the small row boat"])?;
                                delay(cx, 3).await?;
                                self.check_torch_crossing(cx, player).await?;
                                mes(cx, &["you arrive at the fishing platform"])?;
                                delay(cx, 3).await?;
                                player.teleport_i32_i32_bool(cx, 495, 618, false)?;
                            } else if go_menu == 1 {
                                say(cx, Some(player), Some(n), &["i'm keeping away from there"]).await?;
                                npcsay(cx, Some(player), Some(n), &["fair enough m'hearty"]).await?;
                            }
                        } else {
                            //kents island to fishing platform
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["we had better get back to the platform", "and see what's going on"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["you're right", "it all sounds pretty creepy"]).await?;
                            mes(cx, &["you arrive back at the fishing platform"])?;
                            delay(cx, 3).await?;
                            player.teleport_i32_i32_bool(cx, 495, 618, false)?;
                        }
                    }
                    6 => {
                        if nn(&player.get_location(cx)?)?.in_platform_area(cx)? {
                            say(cx, Some(player), Some(n), &["did you get the kid back to shore?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "yes, he's safe and sound with his parents",
                                    "your turn to return to land now adventurer",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["looking forward to it"]).await?;
                            player.message(cx, Some("you board the small row boat"))?;
                            player.message(cx, Some("you arrive back on shore"))?;
                            player.teleport_i32_i32_bool(cx, 515, 613, false)?;
                        } else {
                            say(cx, Some(player), Some(n), &["hello holgart"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello again land lover",
                                    "there's some strange going's on, on that platform i tell you",
                                ],
                            )
                            .await?;
                            let go_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["will you take me there?", "i'm keeping away from there"],
                            )
                            .await?;
                            //do not send over
                            if go_menu == 0 {
                                say(cx, Some(player), Some(n), &["will you take me back there?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["of course m'hearty", "if that's what you want"])
                                    .await?;
                                mes(cx, &["you board the small row boat"])?;
                                delay(cx, 3).await?;
                                self.check_torch_crossing(cx, player).await?;
                                mes(cx, &["you arrive at the fishing platform"])?;
                                delay(cx, 3).await?;
                                player.teleport_i32_i32_bool(cx, 495, 618, false)?;
                            } else if go_menu == 1 {
                                say(cx, Some(player), Some(n), &["i'm keeping away from there"]).await?;
                                npcsay(cx, Some(player), Some(n), &["fair enough m'hearty"]).await?;
                            }
                        }
                    }
                    -1 => {
                        if nn(&player.get_location(cx)?)?.in_ardougne(cx)? {
                            say(cx, Some(player), Some(n), &["hello again holgart"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "well hello again m'hearty",
                                    "your land loving legs getting bored?",
                                    "fancy some cold and wet underfoot?",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["pardon"]).await?;
                            npcsay(cx, Some(player), Some(n), &["fancy going out to sea?"]).await?;
                            let go_menu: i32 =
                                multi(cx, player, Some(n), &["i'll come back later", "okay lets do it"]).await?;
                            if go_menu == 0 {
                                npcsay(cx, Some(player), Some(n), &["okay then", "i'll wait here for you"]).await?;
                            }
                            if go_menu == 1 {
                                npcsay(cx, Some(player), Some(n), &["hold on tight"]).await?;
                                mes(cx, &["you board the small row boat"])?;
                                delay(cx, 3).await?;
                                self.check_torch_crossing(cx, player).await?;
                                mes(cx, &["you arrive at the fishing platform"])?;
                                delay(cx, 3).await?;
                                player.teleport_i32_i32_bool(cx, 495, 618, false)?;
                            }
                        } else {
                            say(cx, Some(player), Some(n), &["hey holgart"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["have you had enough of this place yet?", "it's scaring me"],
                            )
                            .await?;
                            let go_back: i32 =
                                multi(cx, player, Some(n), &["no, i'm going to stay a while", "okay, lets go back"])
                                    .await?;
                            if go_back == 0 {
                                npcsay(cx, Some(player), Some(n), &["okay, you're the boss"]).await?;
                            } else if go_back == 1 {
                                npcsay(cx, Some(player), Some(n), &["okay m'hearty jump on"]).await?;
                                mes(cx, &["you arrive back on shore"])?;
                                delay(cx, 3).await?;
                                player.teleport_i32_i32_bool(cx, 515, 613, false)?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
