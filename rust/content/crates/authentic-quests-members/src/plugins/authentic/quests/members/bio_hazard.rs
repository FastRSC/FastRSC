// Translated from fastrsc/content/plugins/authentic/quests/members/BioHazard.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::do_gate_player_game_object;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat_player_i32_i32_i32_bool;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct BioHazard {
    me: Weak<BioHazard>,
}
impl BioHazard {
    // OBJECTS
    pub const ELENAS_DOOR: i32 = 152;
    pub const JERICOS_CUPBOARD_ONE_OPEN: i32 = 71;
    pub const JERICOS_CUPBOARD_ONE_CLOSED: i32 = 56;
    pub const JERICOS_CUPBOARD_TWO_OPEN: i32 = 500;
    pub const JERICOS_CUPBOARD_TWO_CLOSED: i32 = 499;
    pub const WATCH_TOWER: i32 = 494;
    pub const VISUAL_ROPELADDER: i32 = 498;
    pub const COOKING_POT: i32 = 502;
    pub const NURSE_SARAHS_CUPBOARD_OPEN: i32 = 510;
    pub const NURSE_SARAHS_CUPBOARD_CLOSED: i32 = 509;
    pub const GET_INTO_CRATES_GATE: i32 = 504;
    pub const DISTILLATOR_CRATE: i32 = 505;
    pub const OTHER_CRATE: i32 = 290;
    pub fn new(cx: &Cx) -> Result<Rc<BioHazard>> {
        Ok(Rc::new_cyclic(|me| BioHazard { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BioHazard> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    // All recreated/reconstructed
    pub async fn free_player_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if n.get_id(cx)? == NpcId::CHEMIST.id() {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "It's very nice that you've come",
                    "all the way down here",
                    "but I really don't have time to talk at the moment",
                    "Maybe if you come back later I'll be able to help",
                ],
            )
            .await?;
        } else if (n.get_id(cx)? == NpcId::DEVINCI.id()) || (n.get_id(cx)? == NpcId::DEVINCI_BAR.id()) {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Bah!",
                    "A great artist such as myself should not have to",
                    "suffer the HUMILIATION of spending time where the",
                    "likes of you wander everywhere!",
                ],
            )
            .await?;
        } else if (n.get_id(cx)? == NpcId::HOPS.id()) || (n.get_id(cx)? == NpcId::HOPS_BAR.id()) {
            npcsay(cx, Some(player), Some(n), &["Hops don't wanna talk now"]).await?;
        } else if (n.get_id(cx)? == NpcId::CHANCY.id()) || (n.get_id(cx)? == NpcId::CHANCY_BAR.id()) {
            say(cx, Some(player), Some(n), &["Hello!", "Playing solitaire?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Hush",
                    "I'm trying to perfect the art of",
                    "dealing off the bottom of the deck",
                    "Whatever you want",
                    "come back later and I'll speak to you then",
                ],
            )
            .await?;
        } else if n.get_id(cx)? == NpcId::GUIDORS_WIFE.id() {
            npcsay(cx, Some(player), Some(n), &["Oh dear! Oh dear!", "I don't have time to chat!"]).await?;
        }
        Ok(())
    }
    pub async fn rope_ladder_back_function(&self, cx: &Cx, player: Player) -> Result<()> {
        let rope_ladder: GameObject = GameObject::new(
            cx,
            player.get_world(cx)?,
            Some(point::location(cx, 622, 611)?),
            BioHazard::VISUAL_ROPELADDER,
            0,
            0,
        )?;
        player.get_world(cx)?.register_game_object(cx, Some(rope_ladder))?;
        mes(cx, &["you climb up the rope ladder"])?;
        delay(cx, 3).await?;
        player.teleport(cx, 622, 611)?;
        mes(cx, &["and drop down on the other side"])?;
        delay(cx, 3).await?;
        player.get_world(cx)?.unregister_game_object(cx, Some(rope_ladder))?;
        Ok(())
    }
    pub async fn rope_ladder_in_function(&self, cx: &Cx, player: Player) -> Result<()> {
        let rope_ladder: GameObject = GameObject::new(
            cx,
            player.get_world(cx)?,
            Some(point::location(cx, 622, 611)?),
            BioHazard::VISUAL_ROPELADDER,
            0,
            0,
        )?;
        player.get_world(cx)?.register_game_object(cx, Some(rope_ladder))?;
        mes(cx, &["you climb up the rope ladder"])?;
        delay(cx, 3).await?;
        player.teleport(cx, 624, 606)?;
        mes(cx, &["and drop down on the other side"])?;
        delay(cx, 3).await?;
        player.get_world(cx)?.unregister_game_object(cx, Some(rope_ladder))?;
        Ok(())
    }
}
impl QuestInterface for BioHazard {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::BIOHAZARD);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Biohazard (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.biohazard.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.biohazard.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat_player_i32_i32_i32_bool(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                    true,
                )?;
            }
            player.message(cx, Some("you have completed the biohazard quest"))?;
            Ok(())
        })
    }
}
impl KillNpcTrigger for BioHazard {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::MOURNER_ILL.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::MOURNER_ILL.id() {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BIOHAZARD_BRONZE_KEY.id(), None)? {
                    mes(cx, &["you search the mourner"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::BIOHAZARD_BRONZE_KEY.id(), 1)?;
                    if true {
                        nn(&n.get_behavior(cx)?)?.retreat(cx)?;
                        mes(cx, &["and find a key"])?;
                        delay_none(cx).await?;
                        n.remove(cx)?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for BioHazard {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(obj.get_id(cx)? == BioHazard::ELENAS_DOOR);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == BioHazard::ELENAS_DOOR {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? == (-1) {
                    do_door(cx, obj, player)?;
                    player.message(cx, Some("You go through the door"))?;
                } else {
                    player.message(cx, Some("the door is locked"))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for BioHazard {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                BioHazard::JERICOS_CUPBOARD_ONE_OPEN,
                BioHazard::JERICOS_CUPBOARD_ONE_CLOSED,
                BioHazard::JERICOS_CUPBOARD_TWO_OPEN,
                BioHazard::JERICOS_CUPBOARD_TWO_CLOSED,
                BioHazard::WATCH_TOWER,
                BioHazard::NURSE_SARAHS_CUPBOARD_OPEN,
                BioHazard::NURSE_SARAHS_CUPBOARD_CLOSED,
                BioHazard::GET_INTO_CRATES_GATE,
                BioHazard::DISTILLATOR_CRATE,
                BioHazard::OTHER_CRATE,
            ]),
            obj.get_id(cx)?,
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == BioHazard::JERICOS_CUPBOARD_ONE_OPEN)
                || (obj.get_id(cx)? == BioHazard::JERICOS_CUPBOARD_ONE_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, BioHazard::JERICOS_CUPBOARD_ONE_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, BioHazard::JERICOS_CUPBOARD_ONE_CLOSED)?;
                } else {
                    player.message(cx, Some("You search the cupboard, but find nothing"))?;
                }
            } else if (obj.get_id(cx)? == BioHazard::JERICOS_CUPBOARD_TWO_OPEN)
                || (obj.get_id(cx)? == BioHazard::JERICOS_CUPBOARD_TWO_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, BioHazard::JERICOS_CUPBOARD_TWO_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, BioHazard::JERICOS_CUPBOARD_TWO_CLOSED)?;
                } else {
                    player.message(cx, Some("you search the cupboard"))?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BIRD_FEED.id(), None)? {
                        player.message(cx, Some("and find some pigeon feed"))?;
                        give(cx, Some(player), ItemId::BIRD_FEED.id(), 1)?;
                    } else {
                        player.message(cx, Some("but find nothing of interest"))?;
                    }
                }
            } else if (obj.get_id(cx)? == BioHazard::NURSE_SARAHS_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == BioHazard::NURSE_SARAHS_CUPBOARD_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, BioHazard::NURSE_SARAHS_CUPBOARD_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, BioHazard::NURSE_SARAHS_CUPBOARD_CLOSED)?;
                } else {
                    player.message(cx, Some("you search the cupboard"))?;
                    if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DOCTORS_GOWN.id(), None)?)
                        && (((player.get_quest_stage_quest_interface(cx, self.rc())? == 4)
                            || (player.get_quest_stage_quest_interface(cx, self.rc())? == 5))
                            || nn(&config(cx)?)?.can_retrieve_post_quest_items(cx)?)
                    {
                        player.message(cx, Some("inside you find a doctor's gown"))?;
                        give(cx, Some(player), ItemId::DOCTORS_GOWN.id(), 1)?;
                    } else {
                        player.message(cx, Some("but find nothing of interest"))?;
                    }
                }
            } else if obj.get_id(cx)? == BioHazard::WATCH_TOWER {
                if fastrsc_java::string::equals_ignore_case(&command, "approach") {
                    let mourner_guard: Option<Npc> =
                        ifnearvisnpc(cx, Some(player), NpcId::MOURNER_BYENTRANCE2.id(), 15)?;
                    if mourner_guard.is_some() {
                        npcsay(cx, Some(player), mourner_guard, &["keep away civilian"]).await?;
                        say(cx, Some(player), mourner_guard, &["what's it to you?"]).await?;
                        npcsay(cx, Some(player), mourner_guard, &["the tower's here for your protection"]).await?;
                    }
                }
            } else if obj.get_id(cx)? == BioHazard::GET_INTO_CRATES_GATE {
                if player.get_x(cx)? <= 630 {
                    do_gate_player_game_object(cx, player, obj).await?;
                    player.message(cx, Some("you open the gate and pass through"))?;
                } else {
                    mes(cx, &["the gate is locked"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("you need a key"))?;
                }
            } else if (obj.get_id(cx)? == BioHazard::DISTILLATOR_CRATE) || (obj.get_id(cx)? == BioHazard::OTHER_CRATE) {
                if obj.get_id(cx)? == BioHazard::DISTILLATOR_CRATE {
                    mes(cx, &["you search the crate"])?;
                    delay(cx, 3).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DISTILLATOR.id(), None)? {
                        mes(cx, &["and find elena's distillator"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::DISTILLATOR.id(), 1)?;
                        if player.get_cache(cx)?.has_key(cx, Some("rotten_apples"))? {
                            player.get_cache(cx)?.remove(cx, Some("rotten_apples"))?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                        }
                    } else {
                        mes(cx, &["it's empty"])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    player.message(cx, Some("The crate is empty"))?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for BioHazard {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::ELENA_HOUSE.id(),
                NpcId::OMART.id(),
                NpcId::JERICO.id(),
                NpcId::KILRON.id(),
                NpcId::NURSE_SARAH.id(),
                NpcId::CHEMIST.id(),
                NpcId::CHANCY.id(),
                NpcId::HOPS.id(),
                NpcId::DEVINCI.id(),
                NpcId::KING_LATHAS.id(),
                NpcId::CHANCY_BAR.id(),
                NpcId::HOPS_BAR.id(),
                NpcId::DEVINCI_BAR.id(),
                NpcId::GUIDORS_WIFE.id(),
                NpcId::GUIDOR.id(),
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
            if n.get_id(cx)? == NpcId::ELENA_HOUSE.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["good to see you, elena"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "you too, thanks for freeing me",
                                "it's just a shame the mourners confiscated my equipment",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["what did they take?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "my distillator, I can't test any plague samples without it",
                                "they're holding it in the mourner quarters in west ardounge",
                                "i must somehow retrieve that distillator",
                                "if i am to find a cure for this awful affliction",
                            ],
                        )
                        .await?;
                        let menu: i32 =
                            multi(cx, player, Some(n), &["i'll try to retrieve it for you", "well, good luck"]).await?;
                        if menu == 0 {
                            /* *************************/
                            /* START BIOHAZARD QUEST! **/
                            /* *************************/
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i was hoping you would say that",
                                    "unfortunately they discovered the tunnel and filled it in",
                                    "we need another way over the wall",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["any ideas?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "my father's friend jerico is in communication with west ardounge",
                                    "he might be able to help",
                                    "he lives next to the chapel",
                                ],
                            )
                            .await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["thanks traveller"]).await?;
                        }
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello elena"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello brave adventurer", "any luck finding the distillator"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["no i'm afraid not"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["speak to jerico, he will help you to cross the wall", "he lives next to the chapel"],
                        )
                        .await?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hello elena, i've spoken to jerico"]).await?;
                        npcsay(cx, Some(player), Some(n), &["was he able to help?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "he has two friends who will help me cross the wall",
                                "but first i need to distract the watch tower",
                            ],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["hmmm, could be tricky"]).await?;
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["elena i've distracted the guards at the watch tower"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "yes, i saw",
                                "quickly meet with jerico's friends and cross the wall",
                                "before the pigeons fly off",
                            ],
                        )
                        .await?;
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["hello again"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you're back, did you find the distillator?"]).await?;
                        say(cx, Some(player), Some(n), &["i'm afraid not"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i can't test the samples without the distillator",
                                "please don't give up until you find it",
                            ],
                        )
                        .await?;
                    }
                    5 => {
                        npcsay(cx, Some(player), Some(n), &["so, have you managed to retrieve my distillator?"])
                            .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DISTILLATOR.id(), Some(false))? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You have - that's great!", "Now can you pass me those refraction agents please?"],
                            )
                            .await?;
                            mes(cx, &["You hand Elena the distillator and an assortment of vials"])?;
                            delay(cx, 3).await?;
                            // The distillator may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::DISTILLATOR.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            say(cx, Some(player), Some(n), &["These look pretty fancy"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well, yes and no. The liquid honey isn't worth so much",
                                    "But the others are- especially this colourless ethenea",
                                    "And be careful with the sulphuric broline- it's highly poisonous",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["You're not kidding- I can smell it from here"]).await?;
                            mes(cx, &["Elena puts the agents through the distillator"])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I don't understand...the touch paper hasn't changed colour at all",
                                    "You'll need to go and see my old mentor Guidor. He lives in Varrock",
                                    "Take these vials and this sample to him",
                                ],
                            )
                            .await?;
                            mes(cx, &["elena gives you three vials and a sample in a tin container"])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::LIQUID_HONEY.id(), 1)?;
                            give(cx, Some(player), ItemId::ETHENEA.id(), 1)?;
                            give(cx, Some(player), ItemId::SULPHURIC_BROLINE.id(), 1)?;
                            give(cx, Some(player), ItemId::PLAGUE_SAMPLE.id(), 1)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "But first you'll need some more touch-paper. Go and see the chemist in Rimmington",
                                    "Just don't get into any fights, and be careful who you speak to",
                                    "Those vials are fragile, and plague carriers don't tend to be too popular",
                                ],
                            )
                            .await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 6)?;
                        } else {
                            say(cx, Some(player), Some(n), &["i'm afraid not"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Oh, you haven't", "People may be dying even as we speak"],
                            )
                            .await?;
                        }
                    }
                    6 | 7 => {
                        npcsay(cx, Some(player), Some(n), &["what are you doing back here"]).await?;
                        let menu6: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "I just find it hard to say goodbye sometimes",
                                "I'm afraid I've lost some of the stuff that you gave me...",
                                "i've forgotten what i need to do",
                            ],
                        )
                        .await?;
                        //do not send over
                        if menu6 == 0 {
                            say(cx, Some(player), Some(n), &["I just find it hard to say goodbye sometimes"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Yes...I have feelings for you too...", "Now get to work!"],
                            )
                            .await?;
                        } else if menu6 == 1 {
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["I'm afraid I've you lost some of the stuff that you gave me"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["That's alright, I've got plenty"]).await?;
                            mes(cx, &["Elena replaces your items"])?;
                            delay(cx, 3).await?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::LIQUID_HONEY.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::LIQUID_HONEY.id())?))?;
                            let _ =
                                player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ETHENEA.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::ETHENEA.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::SULPHURIC_BROLINE.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::SULPHURIC_BROLINE.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?))?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "OK so that's the colourless ethenea...",
                                    "Some highly toxic sulphuric broline...",
                                    "And some bog-standard liquid honey...",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Great. I'll be on my way"]).await?;
                        } else if menu6 == 2 {
                            say(cx, Some(player), Some(n), &["i've forgotten what i need to do"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "go to rimmington and get some touch paper from the chemist",
                                    "use his errand boys to smuggle the vials into varrock",
                                    "then go to varrock and take the sample to guidor, my old mentor",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["ok, i'll get to it"]).await?;
                        }
                    }
                    8 => {
                        npcsay(cx, Some(player), Some(n), &["You're back! So what did Guidor say?"]).await?;
                        say(cx, Some(player), Some(n), &["Nothing"]).await?;
                        npcsay(cx, Some(player), Some(n), &["What?"]).await?;
                        say(cx, Some(player), Some(n), &["He said that there is no plague"]).await?;
                        npcsay(cx, Some(player), Some(n), &["So what, this thing has all been a big hoax?"]).await?;
                        say(cx, Some(player), Some(n), &["Or maybe we're about to uncover something huge"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Then I think this thing may be bigger than both of us"])
                            .await?;
                        say(cx, Some(player), Some(n), &["What do you mean?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I mean that you need to go right to the top",
                                "You need to see the King of east Ardougne",
                            ],
                        )
                        .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 9)?;
                    }
                    9 => {
                        say(cx, Some(player), Some(n), &["hello elena"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you must go to king lathas immediately"]).await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello elena"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hey, how are you?"]).await?;
                        say(cx, Some(player), Some(n), &["good thanks, yourself?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["not bad, let me know when you hear from king lathas again"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["will do"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::OMART.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello"]).await?;
                        say(cx, Some(player), Some(n), &["how are you?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["fine thanks"]).await?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["omart, jerico said you might be able to help me"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "he informed me of your problem traveller",
                                "i would be glad to help, i have a rope ladder",
                                "and my associate, kilron, is waiting on the other side",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["good stuff"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "unfortunately we can't risk it with the watch tower so close",
                                "so first we need to distract the guards in the tower",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["how?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "try asking jerico, if he's not too busy with his pigeons",
                                "I'll be waiting here for you",
                            ],
                        )
                        .await?;
                    }
                    3 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "well done, the guards are having real trouble with those birds",
                                "you must go now traveller, it's your only chance",
                            ],
                        )
                        .await?;
                        mes(cx, &["Omart calls to his associate"])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), Some(n), &["Kilron!"]).await?;
                        mes(cx, &["he throws one end of the rope ladder over the wall"])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), Some(n), &["go now traveller"]).await?;
                        let menu: i32 = multi(cx, player, Some(n), &["ok lets do it", "I'll be back soon"]).await?;
                        if menu == 0 {
                            self.rope_ladder_in_function(cx, player).await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 4)?;
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["don't take long", "the mourners will soon be rid of those birds"],
                            )
                            .await?;
                        }
                    }
                    4 | 5 => {
                        say(cx, Some(player), Some(n), &["hello omart"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello traveller", "the guards are still distracted if you wish to cross the wall"],
                        )
                        .await?;
                        let over_again: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["ok lets do it", "i'll be back soon"],
                        )
                        .await?;
                        //do not send over
                        if over_again == 0 {
                            say(cx, Some(player), Some(n), &["ok lets do it"]).await?;
                            self.rope_ladder_in_function(cx, player).await?;
                        } else if over_again == 1 {
                            say(cx, Some(player), Some(n), &["I'll be back soon"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["don't take long", "the mourners will soon be rid of those birds"],
                            )
                            .await?;
                        }
                    }
                    6 | 7 | 8 | 9 | -1 => {
                        say(cx, Some(player), Some(n), &["hello omart"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello adventurer",
                                "i'm afraid it's too risky to use the ladder again",
                                "but I believe that edmond's working on another tunnel",
                            ],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::JERICO.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["can i help you?"]).await?;
                        say(cx, Some(player), Some(n), &["just passing by"]).await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello jerico"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello, i've been expecting you", "elena tells me you need to cross the wall"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["that's right"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "my messenger pigeons help me communicate with friends over the wall",
                                "i have arranged for two friends to aid you with a rope ladder",
                                "omart is waiting for you at the southend of the wall",
                                "be careful, if the mourners catch you the punishment will be severe",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["thanks jerico"]).await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hello jerico"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello again",
                                "you'll need someway to distract the watch tower",
                                "otherwise you'll be caught for sure",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["any ideas?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["sorry, try asking omart", "i really must get back to feeding the messenger birds"],
                        )
                        .await?;
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["the guards are distracted by the birds", "you must go now", "quickly traveller"],
                        )
                        .await?;
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["hello again jerico"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["so you've returned traveller", "did you get what you wanted"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["not yet"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["omart will be waiting by the wall", "In case you need to cross again"],
                        )
                        .await?;
                    }
                    5 | 6 | 7 | 8 | 9 | -1 => {
                        player.message(cx, Some("jerico is busy looking for his bird feed"))?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::KILRON.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 3 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello"]).await?;
                        say(cx, Some(player), Some(n), &["how are you?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["busy"]).await?;
                    }
                    4 | 5 | 6 | 7 | 8 | 9 | -1 => {
                        say(cx, Some(player), Some(n), &["hello kilron"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello traveller", "do you need to go back over?"]).await?;
                        let menu: i32 = multi(cx, player, Some(n), &["not yet kilron", "yes i do"]).await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["okay, just give me the word"]).await?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["okay, quickly now"]).await?;
                            self.rope_ladder_back_function(cx, player).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::NURSE_SARAH.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    4 | 5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("rotten_apples"))? {
                            say(cx, Some(player), Some(n), &["hello nurse"]).await?;
                            npcsay(cx, Some(player), Some(n), &["oh hello there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "im afraid i can't stop and talk",
                                    "a group of mourners have became ill with food poisoning",
                                    "i need to go over and see what i can do",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["hmmm, strange that!"]).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["hello nurse"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i don't know how much longer i can cope here"])
                                .await?;
                            say(cx, Some(player), Some(n), &["what? is the plague getting to you?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "no, strangely enough the people here don't seem to be affected",
                                    "it's just the awful living conditions that are making people ill",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["i was under the impression that every one here was affected"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["me too, but it doesn't seem to be the case"]).await?;
                        }
                    }
                    _ => {
                        player.message(cx, Some("nurse sarah doesn't feel like talking"))?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::HOPS_BAR.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    if player.get_cache(cx)?.has_key(cx, Some("wrong_vial_hops"))? {
                        say(cx, Some(player), Some(n), &["Hello. How was your journey?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Pretty thirst-inducing actually..."]).await?;
                        say(cx, Some(player), Some(n), &["Please tell me that you haven't drunk the contents"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Of course I can tell you that I haven't drunk the contents",
                                "But I'd be lying",
                                "Sorry about that me old mucker- can I get you a drink?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["No, I think you've done enough for now"]).await?;
                        player.get_cache(cx)?.remove(cx, Some("wrong_vial_hops"))?;
                    } else if player.get_cache(cx)?.has_key(cx, Some("vial_hops"))? {
                        say(cx, Some(player), Some(n), &["Hello. How was your journey?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Pretty thirst-inducing actually..."]).await?;
                        say(cx, Some(player), Some(n), &["Please tell me that you haven't drunk the contents"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh the gods no! What do you take me for?",
                                "Besides, the smell kind of put me off ",
                                "Here's your vial anyway",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("He gives you the vial of sulphuric broline"))?;
                        give(cx, Some(player), ItemId::SULPHURIC_BROLINE.id(), 1)?;
                        say(cx, Some(player), Some(n), &["Thanks. I'll leave you to your drink now"]).await?;
                        player.get_cache(cx)?.remove(cx, Some("vial_hops"))?;
                    }
                } else {
                    player.message(cx, Some("Hops doesn't feel like talking"))?;
                }
            } else if n.get_id(cx)? == NpcId::DEVINCI_BAR.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    if player.get_cache(cx)?.has_key(cx, Some("wrong_vial_vinci"))? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello again", "I hope your journey was as pleasant as mine"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Yep. Anyway, I'll take the package off you now"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Package? That's a funny way to describe a liquid of such exquisite beauty"],
                        )
                        .await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["I'm getting a bad feeling about this", "Just give me the stuff now please"],
                        )
                        .await?;
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["You do still have it don't you?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Absolutely", "Its' just not stored in a vial anymore"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["What?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Instead it has been liberated",
                                    "And it now gleams from the canvas of my latest epic:",
                                    "The Majesty of Varrock",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "That's great",
                                    "Thanks to you I'll have to walk back to East Ardougne to get another vial",
                                ],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["Well you can't put a price on art"]).await?;
                            player.get_cache(cx)?.remove(cx, Some("wrong_vial_vinci"))?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["You do still have it don't you?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Absolutely", "Its' just not stored in a vial anymore"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["What?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Instead it has been liberated",
                                    "And it now gleams from the canvas of my latest epic:",
                                    "The Majesty of Varrock",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "That's great",
                                    "Now I'll have to walk all the way back to East Ardougne to get another vial",
                                ],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["Well you can't put a price on art"]).await?;
                            player.get_cache(cx)?.remove(cx, Some("wrong_vial_vinci"))?;
                        }
                    } else if player.get_cache(cx)?.has_key(cx, Some("vial_vinci"))? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello again", "I hope your journey was as pleasant as mine"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Well, it's always sunny in Runescape, as they say"]).await?;
                        npcsay(cx, Some(player), Some(n), &["OK. Here it is"]).await?;
                        mes(cx, &["He gives you the vial of ethenea"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::ETHENEA.id(), 1)?;
                        say(cx, Some(player), Some(n), &["Thanks. You've been a big help"]).await?;
                        player.get_cache(cx)?.remove(cx, Some("vial_vinci"))?;
                    }
                } else {
                    player.message(cx, Some("devinci doesn't feel like talking"))?;
                }
            } else if n.get_id(cx)? == NpcId::CHANCY_BAR.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    if player.get_cache(cx)?.has_key(cx, Some("wrong_vial_chancy"))? {
                        say(cx, Some(player), Some(n), &["Hi.Thanks for doing that"]).await?;
                        npcsay(cx, Some(player), Some(n), &["No problem. I've got some money for you actually"])
                            .await?;
                        say(cx, Some(player), Some(n), &["What do you mean?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well it turns out that that potion you gave me was quite valuable..."],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["What?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "And I know that I probably shouldn't have sold it...",
                                "But some friends and I were having a little wager- the odds were just too good",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["You sold my vial and gambled with the money?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Actually, yes... but praise be to Saradomin, because I won!",
                                "So all's well that ends well right?",
                            ],
                        )
                        .await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "No. Nothing could be further from the truth",
                                "You have no idea of what you have just done",
                            ],
                        )
                        .await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["Well there's no pleasing some people"]).await?;
                            player.get_cache(cx)?.remove(cx, Some("wrong_vial_chancy"))?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["Ignorance is bliss I'm afraid"]).await?;
                            player.get_cache(cx)?.remove(cx, Some("wrong_vial_chancy"))?;
                        }
                    } else if player.get_cache(cx)?.has_key(cx, Some("vial_chancy"))? {
                        say(cx, Some(player), Some(n), &["Hi.Thanks for doing that"]).await?;
                        npcsay(cx, Some(player), Some(n), &["No problem"]).await?;
                        player.message(cx, Some("He gives you the vial of liquid honey"))?;
                        give(cx, Some(player), ItemId::LIQUID_HONEY.id(), 1)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Next time give me something more valuable",
                                "I couldn't get anything for this on the blackmarket",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["That was the idea"]).await?;
                        player.get_cache(cx)?.remove(cx, Some("vial_chancy"))?;
                    }
                } else {
                    player.message(cx, Some("chancy doesn't feel like talking"))?;
                }
            } else if n.get_id(cx)? == NpcId::HOPS.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    if player.get_cache(cx)?.has_key(cx, Some("vial_hops"))?
                        || player.get_cache(cx)?.has_key(cx, Some("wrong_vial_hops"))?
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I suppose I'd better get going", "I'll meet you at the The dancing donkey inn"],
                        )
                        .await?;
                        return Ok(());
                    }
                    say(cx, Some(player), Some(n), &["Hi,I've got something for you to take to Varrock"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Sounds like pretty thirsty work"]).await?;
                    say(cx, Some(player), Some(n), &["Well, there's a pub in Varrock if you're desperate"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Don't worry, I'm a pretty resourceful fellow you know"])
                        .await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "You give him the vial of ethenea",
                            "You give him the vial of liquid honey",
                            "You give him the vial of sulphuric broline",
                        ],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ETHENEA.id(), Some(false))? {
                            if !player.get_cache(cx)?.has_key(cx, Some("wrong_vial_hops"))? {
                                player.get_cache(cx)?.store(cx, Some("wrong_vial_hops"), true)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::ETHENEA.id())?))?;
                                player.message(cx, Some("You give him the vial of ethenea"))?;
                                say(cx, Some(player), Some(n), &["OK. I'll see you in Varrock"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Sure. I'm a regular at the The dancing donkey inn as it happens"],
                                )
                                .await?;
                            }
                        } else {
                            player.message(cx, Some("You have no ethenea to give"))?;
                        }
                    } else if menu == 1 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIQUID_HONEY.id(), Some(false))? {
                            if !player.get_cache(cx)?.has_key(cx, Some("wrong_vial_hops"))? {
                                player.get_cache(cx)?.store(cx, Some("wrong_vial_hops"), true)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::LIQUID_HONEY.id())?))?;
                                player.message(cx, Some("You give him the vial of liquid honey"))?;
                                say(cx, Some(player), Some(n), &["OK. I'll see you in Varrock"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Sure. I'm a regular at the The dancing donkey inn as it happens"],
                                )
                                .await?;
                            }
                        } else {
                            player.message(cx, Some("You have no liquid honey to give"))?;
                        }
                    } else if menu == 2 {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SULPHURIC_BROLINE.id(),
                            Some(false),
                        )? {
                            if !player.get_cache(cx)?.has_key(cx, Some("vial_hops"))? {
                                player.get_cache(cx)?.store(cx, Some("vial_hops"), true)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::SULPHURIC_BROLINE.id())?))?;
                                player.message(cx, Some("You give him the vial of sulphuric broline"))?;
                                say(cx, Some(player), Some(n), &["OK. I'll see you in Varrock"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Sure. I'm a regular at the The dancing donkey inn as it happens"],
                                )
                                .await?;
                            }
                        } else {
                            player.message(cx, Some("You have no sulphuric broline to give"))?;
                        }
                    }
                } else {
                    player.message(cx, Some("He is not in a fit state to talk"))?;
                }
            } else if n.get_id(cx)? == NpcId::CHANCY.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    if player.get_cache(cx)?.has_key(cx, Some("vial_chancy"))?
                        || player.get_cache(cx)?.has_key(cx, Some("wrong_vial_chancy"))?
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "look, I've got your vial, but I'm not taking two",
                                "I always like to play the percentages",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                    say(cx, Some(player), Some(n), &["Hello, I've got a vial for you to take to Varrock"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Tssch... that chemist asks a lot for the wages he pays"])
                        .await?;
                    say(cx, Some(player), Some(n), &["Maybe you should ask him for more money"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Nah...I just use my initiative here and there"]).await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "You give him the vial of ethenea",
                            "You give him the vial of liquid honey",
                            "You give him the vial of sulphuric broline",
                        ],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ETHENEA.id(), Some(false))? {
                            if !player.get_cache(cx)?.has_key(cx, Some("wrong_vial_chancy"))? {
                                player.get_cache(cx)?.store(cx, Some("wrong_vial_chancy"), true)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::ETHENEA.id())?))?;
                                mes(cx, &["You give him the vial of ethenea"])?;
                                delay(cx, 3).await?;
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Right. I'll see you later in the dancing donkey inn"],
                                )
                                .await?;
                                npcsay(cx, Some(player), Some(n), &["Be lucky"]).await?;
                            }
                        } else {
                            player.message(cx, Some("You can't give him what you don't have"))?;
                        }
                    } else if menu == 1 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIQUID_HONEY.id(), Some(false))? {
                            if !player.get_cache(cx)?.has_key(cx, Some("vial_chancy"))? {
                                player.get_cache(cx)?.store(cx, Some("vial_chancy"), true)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::LIQUID_HONEY.id())?))?;
                                mes(cx, &["You give him the vial of liquid honey"])?;
                                delay(cx, 3).await?;
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Right. I'll see you later in the dancing donkey inn"],
                                )
                                .await?;
                                npcsay(cx, Some(player), Some(n), &["Be lucky"]).await?;
                            }
                        } else {
                            player.message(cx, Some("You can't give him what you don't have"))?;
                        }
                    } else if menu == 2 {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SULPHURIC_BROLINE.id(),
                            Some(false),
                        )? {
                            if !player.get_cache(cx)?.has_key(cx, Some("wrong_vial_chancy"))? {
                                player.get_cache(cx)?.store(cx, Some("wrong_vial_chancy"), true)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::SULPHURIC_BROLINE.id())?))?;
                                mes(cx, &["You give him the vial of sulphuric broline"])?;
                                delay(cx, 3).await?;
                                say(cx, Some(player), Some(n), &["Right.I'll see you later in the dancing donkey inn"])
                                    .await?;
                                npcsay(cx, Some(player), Some(n), &["Be lucky"]).await?;
                            }
                        } else {
                            player.message(cx, Some("You can't give him what you don't have"))?;
                        }
                    }
                } else {
                    player.message(cx, Some("Chancy doesn't feel like talking"))?;
                }
            } else if n.get_id(cx)? == NpcId::CHEMIST.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    say(cx, Some(player), Some(n), &["hello again"]).await?;
                    npcsay(cx, Some(player), Some(n), &["oh hello, do you need more touch paper?"]).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TOUCH_PAPER.id(), None)? {
                        say(cx, Some(player), Some(n), &["yes please"]).await?;
                        npcsay(cx, Some(player), Some(n), &["ok there you go"]).await?;
                        player.message(cx, Some("the chemist gives you some touch paper"))?;
                        give(cx, Some(player), ItemId::TOUCH_PAPER.id(), 1)?;
                    } else {
                        say(cx, Some(player), Some(n), &["no i just wanted to say hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["oh, ok then ... hello"]).await?;
                        say(cx, Some(player), Some(n), &["hi"]).await?;
                    }
                    return Ok(());
                } else if (((player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::PLAGUE_SAMPLE.id(),
                    Some(false),
                )? && player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::LIQUID_HONEY.id(),
                    Some(false),
                )?) && player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::SULPHURIC_BROLINE.id(),
                    Some(false),
                )?) && player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::ETHENEA.id(),
                    Some(false),
                )?) && (player.get_quest_stage_quest_interface(cx, self.rc())? == 6)
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Sorry, I'm afraid we're just closing now, you'll have to come back another time"],
                    )
                    .await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "This can't wait,I'm carrying a plague sample that desperately needs analysis",
                            "It's OK I'm Elena's friend",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You idiot! A plague sample should be confined to a lab",
                                "I'm taking it off you- I'm afraid it's the only responsible thing to do",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("He takes the plague sample from you"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?))?;
                    } else if menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh, well that's different then. Must be pretty important to come all this way",
                                "How's everyone doing there anyway? Wasn't there was some plague scare",
                            ],
                        )
                        .await?;
                        let last_menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "that's why I'm here: I need some more touch paper for this plague sample",
                                "Who knows... I just need some touch paper for a guy called Guidor",
                            ],
                        )
                        .await?;
                        if last_menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "You idiot! A plague sample should be confined to a lab",
                                    "I'm taking it off you- I'm afraid it's the only responsible thing to do",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("He takes the plague sample from you"))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?))?;
                        } else if last_menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Guidor? This one's on me then- the poor guy. Sorry about the interrogation",
                                    "It's just that there's been rumours of a man travelling with a plague on him",
                                    "They're even doing spot checks in Varrock: it's a pharmeceutical disaster",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["Oh right...so am I going to be OK carrying these three vials with me?"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "With touch paper as well? You're asking for trouble",
                                    "You'd be better using my errand boys outside- give them a vial each",
                                    "They're not the most reliable people in the world",
                                    "One's a painter, one's a gambler, and one's a drunk",
                                    "Still, if you pay peanuts you'll get monkeys, right?",
                                    "And it's better than entering Varrock with half a laborotory in your napsack",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["OK- thanks for your help, I know that Elena appreciates it"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Yes well don't stand around here gassing",
                                    "You'd better hurry if you want to see Guidor",
                                    "He won't be around for much longer",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("He gives you the touch paper"))?;
                            give(cx, Some(player), ItemId::TOUCH_PAPER.id(), 1)?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 7)?;
                        }
                    }
                } else {
                    player.message(cx, Some("The chemist is busy at the moment"))?;
                }
            } else if n.get_id(cx)? == NpcId::DEVINCI.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    if player.get_cache(cx)?.has_key(cx, Some("vial_vinci"))?
                        || player.get_cache(cx)?.has_key(cx, Some("wrong_vial_vinci"))?
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Oh, it's you again", "Please don't distract me now, I'm contemplating the sublime"],
                        )
                        .await?;
                        return Ok(());
                    }
                    say(cx, Some(player), Some(n), &["Hello.i hear you're an errand boy for the chemist"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well that's my day job yes",
                            "But I don't necessarily define my identity in such black and white terms",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Good for you", "Now can you take a vial to Varrock for me?"])
                        .await?;
                    npcsay(cx, Some(player), Some(n), &["Go on then"]).await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "You give him the vial of ethenea",
                            "You give him the vial of liquid honey",
                            "You give him the vial of sulphuric broline",
                        ],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ETHENEA.id(), Some(false))? {
                            if !player.get_cache(cx)?.has_key(cx, Some("vial_vinci"))? {
                                player.get_cache(cx)?.store(cx, Some("vial_vinci"), true)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::ETHENEA.id())?))?;
                                mes(cx, &["You give him the vial of ethenea"])?;
                                delay(cx, 3).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["OK. We're meeting at the dancing donkey in Varrock right?"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["That's right."]).await?;
                            }
                        } else {
                            player.message(cx, Some("You can't give him what you don't have"))?;
                        }
                    } else if menu == 1 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIQUID_HONEY.id(), Some(false))? {
                            if !player.get_cache(cx)?.has_key(cx, Some("wrong_vial_vinci"))? {
                                player.get_cache(cx)?.store(cx, Some("wrong_vial_vinci"), true)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::LIQUID_HONEY.id())?))?;
                                mes(cx, &["You give him the vial of liquid honey"])?;
                                delay(cx, 3).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["OK. We're meeting at the dancing donkey in Varrock right?"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["That's right."]).await?;
                            }
                        } else {
                            player.message(cx, Some("You can't give him what you don't have"))?;
                        }
                    } else if menu == 2 {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SULPHURIC_BROLINE.id(),
                            Some(false),
                        )? {
                            if !player.get_cache(cx)?.has_key(cx, Some("wrong_vial_vinci"))? {
                                player.get_cache(cx)?.store(cx, Some("wrong_vial_vinci"), true)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::SULPHURIC_BROLINE.id())?))?;
                                mes(cx, &["You give him the vial of sulphuric broline"])?;
                                delay(cx, 3).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["OK. We're meeting at the dancing donkey in Varrock right?"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["That's right."]).await?;
                            }
                        } else {
                            player.message(cx, Some("You can't give him what you don't have"))?;
                        }
                    }
                } else {
                    player.message(cx, Some("Devinci does not feel sufficiently moved to talk"))?;
                }
            } else if n.get_id(cx)? == NpcId::KING_LATHAS.id() {
                /* START UNDERGROUND PASS QUEST!!! **/
                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? {
                        0 | 1 | 2 => {
                            say(cx, Some(player), Some(n), &["hello king lathas"]).await?;
                            npcsay(cx, Some(player), Some(n), &["adventurer, thank saradomin for your arrival"])
                                .await?;
                            say(cx, Some(player), Some(n), &["have your scouts found a way though the mountains"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Not quite, we found a path to where we expected..",
                                    "..to find the 'well of voyage' an ancient portal to west runescape",
                                    "however over the past era's a cluster of cultists",
                                    "have settled there, run by a madman named iban",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["iban?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "a crazy loon who claims to be the son of zamorok",
                                    "go meet my main tracker koftik, he will help you",
                                    "he waits for you at the west side of west ardounge",
                                    "we must find a way through these caverns..",
                                    "if we are to stop my brother tyras",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i'll do my best lathas"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "a warning traveller the ungerground pass..",
                                    "is lethal, we lost many men exploring those caverns",
                                    "go preparred with food and armour or you won't last long",
                                ],
                            )
                            .await?;
                            if player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                                == 0
                            {
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                                    1,
                                )?;
                            }
                        }
                        3 | 4 | 5 | 6 | 7 => {
                            say(cx, Some(player), Some(n), &["hello king lanthas"]).await?;
                            npcsay(cx, Some(player), Some(n), &["traveller, how are you managing down there?"]).await?;
                            say(cx, Some(player), Some(n), &["it's a pretty nasty place but i'm ok"]).await?;
                            npcsay(cx, Some(player), Some(n), &["well keep up the good work"]).await?;
                        }
                        8 => {
                            npcsay(cx, Some(player), Some(n), &["the traveller returns..any news?"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "indeed, the quest is complete lathas",
                                    "i have defeated iban and his undead minions",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "incrediable, you are a truly awesome warrior",
                                    "now we can begin to restore the well of voyage",
                                    "once our mages have re-summoned the well",
                                    "i will send a band of troops led by yourself",
                                    "to head into west runescape and stop tryas",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i will be ready and waiting"]).await?;
                            npcsay(cx, Some(player), Some(n), &["your loyalty is appreiciated traveller"]).await?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)
                                .await?;
                        }
                        -1 => {
                            say(cx, Some(player), Some(n), &["hello king lathas"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "well hello there traveller",
                                    "the mages are still ressurecting the well of voyage",
                                    "but i'll have word sent to you as soon as its ready",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["ok then, take care"]).await?;
                            npcsay(cx, Some(player), Some(n), &["you too"]).await?;
                        }
                        _ => {}
                    }
                    return Ok(());
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == 9 {
                    say(cx, Some(player), Some(n), &["I assume that you are the King of east Ardougne?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["You assume correctly- but where do you get such impertinence?"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["I get it from finding out that the plague is a hoax"]).await?;
                    npcsay(cx, Some(player), Some(n), &["A hoax, I've never heard such a ridiculous thing..."]).await?;
                    say(cx, Some(player), Some(n), &["I have evidence- from Guidor in Varrock"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ah... I see. Well then you are right about the plague",
                            "But I did it for the good of my people",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["When is it ever good to lie to people like that?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["When it protects them from a far greater danger- a fear too big to fathom"],
                    )
                    .await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["I don't understand...", "Well I've wasted enough of my time here"],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Their King, tyras, journeyed out to the West, on a voyage of discovery",
                                "But he was captured by the Dark Lord",
                                "The Dark Lord agreed to spare his life, but only on one condition...",
                                "That he would drink from the chalice of eternity",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["So what happened?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "The chalice corrupted him. He joined forces with the Dark Lord...",
                                "...The embodiment of pure evil, banished all those years ago...",
                                "And so I erected this wall, not just to protect my people",
                                "But to protect all the people of Runescape",
                                "Because now, with the King of West Ardougne...",
                                "...The dark lord has an ally on the inside",
                                "So I'm sorry that I lied about the plague",
                                "I just hope that you can understand my reasons",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Well at least I know now. But what can we do about it?"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Nothing at the moment",
                                "I'm waiting for my scouts to come back",
                                "They will tell us how we can get through the mountains",
                                "When this happens, can I count on your support?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Absolutely"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Thank the gods. Let me give you this amulet",
                                "Think of it as a thank you, for all that you have done",
                                "...but know that one day it may turn red",
                                "...Be ready for this moment",
                                "And to help, I give you permission to use my training area",
                                "It's located just to the north west of ardounge",
                                "There you can prepare for the challenge ahead",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["OK. There's just one thing I don't understand"]).await?;
                        say(cx, Some(player), Some(n), &["How do you know so much about King Tyras"]).await?;
                        npcsay(cx, Some(player), Some(n), &["How could I not do?", "He was my brother"]).await?;
                        player.message(cx, Some("king lathas gives you a magic amulet"))?;
                        give(cx, Some(player), ItemId::KING_LATHAS_AMULET.id(), 1)?;
                        player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD).await?;
                    } else if menu == 1 {
                        npcsay(cx, Some(player), Some(n), &["No time is ever wasted- thanks for all you've done"])
                            .await?;
                    }
                    return Ok(());
                }
                player.message(cx, Some("the king is too busy to talk"))?;
            } else if n.get_id(cx)? == NpcId::GUIDORS_WIFE.id() {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 9)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["oh hello, i can't chat now", "i have to keep an eye on my husband", "he's very ill"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["i'm sorry to hear that"]).await?;
                    return Ok(());
                }
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 8 {
                    say(cx, Some(player), Some(n), &["hello again"]).await?;
                    npcsay(cx, Some(player), Some(n), &["hello there", "i fear guidor may not be long for this world"])
                        .await?;
                    return Ok(());
                }
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::PRIEST_ROBE.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::PRIEST_GOWN.id())?
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Father, thank heavens you're here. My husband is very ill",
                                "Perhaps you could go and perform his final ceremony",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["I'll see what I can do"]).await?;
                    } else {
                        say(cx, Some(player), Some(n), &["Hello, I'm a friend of Elena, here to see Guidor"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I'm afraid...(she sobs)... that Guidor is not long for this world",
                                "So I'm not letting people see him now",
                            ],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I'm really sorry to hear about Guidor...",
                                "but I do have some very important business to attend to",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You heartless rogue. What could be more important than Guidor's life?",
                                "...A life spent well, if not always wisely...",
                                "I just hope that Saradomin shows mercy on his soul",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Guidor is a religious man?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Oh god no. But I am", "if only i could get him to see a priest"],
                        )
                        .await?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::GUIDOR.id() {
                if ((player.get_quest_stage_quest_interface(cx, self.rc())? == 8)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == 9))
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    say(cx, Some(player), Some(n), &["hello again guidor"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["well hello traveller", "i still can't understand why they would lie about the plague"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["it's strange, anyway how are you doing?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i'm hanging in there"]).await?;
                    say(cx, Some(player), Some(n), &["good for you"]).await?;
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["Hello,you must be Guidor. I understand that you are unwell"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Is my wife asking priests to visit me now?",
                        "I'm a man of science, for god's sake!",
                        "Ever since she heard rumours of a plague carrier travelling from Ardougne",
                        "she's kept me under house arrest",
                        "Of course she means well, and I am quite frail now...",
                        "So what brings you here?",
                    ],
                )
                .await?;
                let menu: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "I've come to ask your assistance in stopping a plague that could kill thousands",
                        "Oh,nothing,I was just going to bless your room and I've done that now  Goodbye",
                    ],
                )
                .await?;
                //do not send over
                if menu == 0 {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well it's funny you should ask actually...",
                            "I've come to ask your assistance in stopping a plague that could kill thousands",
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["So you're the plague carrier!"]).await?;
                    let menu2: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "No! Well, yes... but not exactly. It's contained in a sealed unit from elena",
                            "I've been sent by your old pupil Elena, she's trying to halt the virus",
                        ],
                    )
                    .await?;
                    //both lead to the EXACT same dialogue
                    if (menu2 == 0) || (menu2 == 1) {
                        npcsay(cx, Some(player), Some(n), &["Elena eh?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["Yes. She wants you to analyse it", "You might be the only one that can help"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["Right then. Sounds like we'd better get to work!"])
                            .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PLAGUE_SAMPLE.id(), Some(false))? {
                            say(cx, Some(player), Some(n), &["I have the plague sample"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Now I'll be needing some liquid honey,some sulphuric broline,and then..."],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["...some ethenea?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Indeed!"]).await?;
                            if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ETHENEA.id(), Some(false))?
                                && player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::SULPHURIC_BROLINE.id(),
                                    Some(false),
                                )?)
                                && player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::LIQUID_HONEY.id(),
                                    Some(false),
                                )?
                            {
                                if player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::TOUCH_PAPER.id(),
                                    Some(false),
                                )? {
                                    player.message(cx, Some("You give him the vials and the touch paper"))?;
                                    // The sample may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                    if !player.get_carried_items(cx)?.has_catalog_id(
                                        cx,
                                        ItemId::PLAGUE_SAMPLE.id(),
                                        Some(false),
                                    )? {
                                        return Ok(());
                                    }
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::TOUCH_PAPER.id())?))?;
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?))?;
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::ETHENEA.id())?))?;
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::LIQUID_HONEY.id())?))?;
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::SULPHURIC_BROLINE.id())?))?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Now I'll just apply these to the sample and...",
                                            "I don't get it...the touch paper has remained the same",
                                        ],
                                    )
                                    .await?;
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 8)?;
                                    let menu3: i32 = multi(cx, player, Some(n), &["That's why Elena wanted you to do it- because she wasn't sure what was happening", "So what does that mean exactly?", ]).await?;
                                    if menu3 == 0 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Well that's just it.Nothing has happened",
                                                "I don't know what this sample is, but it certainly isn't toxic",
                                            ],
                                        )
                                        .await?;
                                        say(cx, Some(player), Some(n), &["So what about the plague?"]).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Don't you understand, there is no plague!",
                                                "I'm very sorry, I can see that you've worked hard for this...",
                                                "...but it seems that someone has been lying to you",
                                                "The only question is...",
                                                "...why?",
                                            ],
                                        )
                                        .await?;
                                    } else if menu3 == 1 {
                                        say(cx, Some(player), Some(n), &["That's why Elena wanted you to do it- because she wasn't sure what was happening", ]).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Well that's just it. Nothing has happened",
                                                "I don't know what this sample is, but it certainly isn't toxic",
                                            ],
                                        )
                                        .await?;
                                        say(cx, Some(player), Some(n), &["So what about the plague?"]).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Don't you understand, there is no plague!",
                                                "I'm very sorry, I can see that you've worked hard for this...",
                                                "...but it seems that someone has been lying to you",
                                                "The only question is...",
                                                "...why?",
                                            ],
                                        )
                                        .await?;
                                    }
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Oh. You don't have any touch-paper",
                                            "And so I won't be able to help you after all",
                                        ],
                                    )
                                    .await?;
                                }
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Look,I need all three reagents to test the plague sample",
                                        "Come back when you've got them",
                                    ],
                                )
                                .await?;
                            }
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Seems like you don't actually HAVE the plague sample",
                                    "It's a long way to come empty-handed...",
                                    "And quite a long way back too",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                } else if menu == 1 {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Oh, nothing, I was just going to bless your room, and I've done that now. Goodbye"],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for BioHazard {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((((item.get_catalog_id(cx)? == ItemId::BIRD_FEED.id())
            && (obj.get_id(cx)? == BioHazard::WATCH_TOWER))
            || ((item.get_catalog_id(cx)? == ItemId::ROTTEN_APPLES.id())
                && (obj.get_id(cx)? == BioHazard::COOKING_POT)))
            || ((item.get_catalog_id(cx)? == ItemId::BIOHAZARD_BRONZE_KEY.id())
                && (obj.get_id(cx)? == BioHazard::GET_INTO_CRATES_GATE)));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::BIRD_FEED.id()) && (obj.get_id(cx)? == BioHazard::WATCH_TOWER) {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 2 {
                    mes(cx, &["you throw a hand full of seeds onto the watch tower"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["the mourners do not seem to notice"])?;
                    delay(cx, 3).await?;
                    // The bird feed may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BIRD_FEED.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    if !player.get_cache(cx)?.has_key(cx, Some("bird_feed"))? {
                        player.get_cache(cx)?.store(cx, Some("bird_feed"), true)?;
                    }
                } else {
                    player.message(cx, Some("nothing interesting happens"))?;
                }
            } else if (item.get_catalog_id(cx)? == ItemId::ROTTEN_APPLES.id())
                && (obj.get_id(cx)? == BioHazard::COOKING_POT)
            {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 4)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == 5)
                {
                    mes(cx, &["you place the rotten apples in the pot"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["they quickly dissolve into the stew"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["that wasn't very nice"])?;
                    delay(cx, 3).await?;
                    // The apples may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::ROTTEN_APPLES.id())? {
                        return Ok(());
                    }
                    if !player.get_cache(cx)?.has_key(cx, Some("rotten_apples"))? {
                        player.get_cache(cx)?.store(cx, Some("rotten_apples"), true)?;
                    }
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROTTEN_APPLES.id())?))?;
                    return Ok(());
                }
                mes(cx, &["you place the rotten apples in the pot"])?;
                delay(cx, 3).await?;
                mes(cx, &["that wasn't very nice"])?;
                delay(cx, 3).await?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROTTEN_APPLES.id())?))?;
            } else if (item.get_catalog_id(cx)? == ItemId::BIOHAZARD_BRONZE_KEY.id())
                && (obj.get_id(cx)? == BioHazard::GET_INTO_CRATES_GATE)
            {
                mes(cx, &["the key fits the gate"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("you open it and pass through"))?;
                do_gate_player_game_object(cx, player, obj).await?;
            }
            Ok(())
        })
    }
}
/*
 * 1.Decided to add the door into Elena for starting the Biohazard quest in this template,
 * instead of doors class.
 **/
/*
 * BIG NOTE: START UNDERGROUND PASS ON KING LATHAS NPC IN THIS CLASS!
 **/
