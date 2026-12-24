// Translated from fastrsc/content/plugins/authentic/quests/free/BlackKnightsFortress.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::event::rsc::impl_::combat::aggro_event::AggroEvent;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

/// The static fields of `BlackKnightsFortress` that are no constants, one set per world.
pub struct BlackKnightsFortressStatics {
    pub door_location: Field<Point>,
    pub door2_location: Field<Point>,
    pub door3_location: Field<Point>,
}
impl Statics for BlackKnightsFortressStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_door_location: Point = point::location(cx, 271, 441)?;
        #[allow(unused_mut)]
        let mut st_door2_location: Point = point::location(cx, 275, 439)?;
        #[allow(unused_mut)]
        let mut st_door3_location: Point = point::location(cx, 278, 443)?;
        Ok(BlackKnightsFortressStatics {
            door_location: Field::new(st_door_location),
            door2_location: Field::new(st_door2_location),
            door3_location: Field::new(st_door3_location),
        })
    }
}
pub struct BlackKnightsFortress {
    me: Weak<BlackKnightsFortress>,
}
impl BlackKnightsFortress {
    /// GameObjects associated with this quest;
    pub const LISTEN_GRILL: i32 = 148;
    pub const DOOR_ENTRANCE: i32 = 38;
    pub const HOLE: i32 = 154;
    pub fn new(cx: &Cx) -> Result<Rc<BlackKnightsFortress>> {
        Ok(Rc::new_cyclic(|me| BlackKnightsFortress { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BlackKnightsFortress> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_sir_amik_varze(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            0 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I am the leader of the white knights of Falador", "Why do you seek my audience?"],
                )
                .await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["I seek a quest", "I don't I'm just looking around"]).await?;
                if menu == 0 {
                    if (!player.get_config(cx)?.influence_instead_qp(cx)?) && (player.get_quest_points(cx)? < 12) {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well I do have a task, but it is very dangerous",
                                "and it's critical to us that no mistakes are made",
                                "I couldn't possibly let an unexperienced quester like yourself go",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("You need 12 quest points to start this quest"))?;
                        return Ok(());
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well I need some spy work doing",
                            "It's quite dangerous",
                            "You will need to go into the Black Knight's fortress",
                        ],
                    )
                    .await?;
                    let sub_menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["I laugh in the face of danger", "I go and cower in a corner at the first sign of danger"],
                    )
                    .await?;
                    if sub_menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well that's good",
                                "Don't get too overconfident though",
                                "You've come along just right actually",
                                "All of my knights are known to the black knights already",
                                "Subtlety isn't exactly our strong point",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["So what needs doing?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well the black knights have started making strange threats to us",
                                "Demanding large amounts of money and land",
                                "And threataning to invade Falador if we don't pay",
                                "Now normally this wouldn't be a problem",
                                "But they claim to have a powerful new secret weapon",
                                "What I want you to do is get inside their fortress",
                                "Find out what their secret weapon is",
                                "And then sabotage it",
                                "You will be well paid",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["OK I'll give it a try"]).await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                    } else if sub_menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Err", "Well", "spy work does involve a little hiding in corners I suppose"],
                        )
                        .await?;
                        let sub: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Oh I suppose I'll give it a go then", "No I'm not convinced"],
                        )
                        .await?;
                        if sub == 0 {
                            say(cx, Some(player), Some(n), &["So what needs doing?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well the black knights have started making strange threats to us",
                                    "Demanding large amounts of money and land",
                                    "And threataning to invade Falador if we don't pay",
                                    "Now normally this wouldn't be a problem",
                                    "But they claim to have a powerful new secret weapon",
                                    "What I want you to do is get inside their fortress",
                                    "Find out what their secret weapon is",
                                    "And then sabotage it",
                                    "You will be well paid",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["OK I'll give it a try"]).await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                        }
                    }
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["Ok, don't break anything"]).await?;
                }
            }
            1 => {
                npcsay(cx, Some(player), Some(n), &["How's the mission going?"]).await?;
                say(cx, Some(player), Some(n), &["I haven't managed to find what the secret weapon is yet."]).await?;
            }
            2 => {
                npcsay(cx, Some(player), Some(n), &["How's the mission going?"]).await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["I've found out what the black knight's secret weapon is.", "It's a potion of invincibility."],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["That is bad news.", "If you can sabotage it somehow, you will be paid well."],
                )
                .await?;
            }
            3 => {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I have ruined the black knight's invincibilty potion.",
                        "That should put a stop to your problem.",
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Yes we have just received a message from the black knights.",
                        "Saying they withdraw their demands.",
                        "Which confirms your story",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["You said you were going to pay me"]).await?;
                npcsay(cx, Some(player), Some(n), &["Yes that's right"]).await?;
                player
                    .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::BLACK_KNIGHTS_FORTRESS)
                    .await?;
            }
            -1 => {
                say(cx, Some(player), Some(n), &["Hello Sir Amik"]).await?;
                npcsay(cx, Some(player), Some(n), &["Hello friend"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for BlackKnightsFortress {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::BLACK_KNIGHTS_FORTRESS);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Black knight's fortress".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.black_knights_fortress.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // The completion 3 ticks after the hand-over and the coins 3 after that,
            // a deliberate deviation (design §2, U216).
            player.message(cx, Some("Sir Amik hands you 2500 coins"))?;
            delay(cx, 3).await?;
            if player.get_config(cx)?.influence_instead_qp(cx)? {
                player.message(cx, Some("Well done.You have completed the spy quest"))?;
            } else {
                player.message(cx, Some("Well done.You have completed the Black Knights fortress quest"))?;
            }
            delay(cx, 3).await?;
            give(cx, Some(player), ItemId::COINS.id(), 2500)?;
            let reward: Option<Rc<QuestReward>> =
                cx.statics::<QuestStatics>()?.black_knights_fortress.get().reward(cx)?;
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
            Ok(())
        })
    }
}
impl OpBoundTrigger for BlackKnightsFortress {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        if (obj.get_id(cx)? == 38)
            && nn(&obj.get_location(cx)?)?
                .equals(cx, Obj::from(cx.statics::<BlackKnightsFortressStatics>()?.door_location.get()))?
        {
            return Ok(true);
        }
        if (obj.get_id(cx)? == 39)
            && nn(&obj.get_location(cx)?)?
                .equals(cx, Obj::from(cx.statics::<BlackKnightsFortressStatics>()?.door2_location.get()))?
        {
            return Ok(true);
        }
        if (obj.get_id(cx)? == 40)
            && nn(&obj.get_location(cx)?)?
                .equals(cx, Obj::from(cx.statics::<BlackKnightsFortressStatics>()?.door3_location.get()))?
        {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                BlackKnightsFortress::DOOR_ENTRANCE => {
                    if nn(&obj.get_location(cx)?)?
                        .equals(cx, Obj::from(cx.statics::<BlackKnightsFortressStatics>()?.door_location.get()))?
                        && (player.get_x(cx)? <= 270)
                    {
                        if (player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::IRON_CHAIN_MAIL_BODY.id())?
                            || player
                                .get_carried_items(cx)?
                                .get_equipment(cx)?
                                .has_equipped(cx, ItemId::IRON_CHAIN_MAIL_TOP.id())?)
                            && player
                                .get_carried_items(cx)?
                                .get_equipment(cx)?
                                .has_equipped(cx, ItemId::MEDIUM_BRONZE_HELMET.id())?
                        {
                            do_door(cx, obj, player)?;
                            player.teleport_i32_i32_bool(cx, 271, 441, false)?;
                        } else {
                            let guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GUARD_FORTRESS.id(), 20)?;
                            if guard.is_some() {
                                npcsay(
                                    cx,
                                    Some(player),
                                    guard,
                                    &["Heh you can't come in here", "This is a high security military installation"],
                                )
                                .await?;
                                let option: i32 = multi(
                                    cx,
                                    player,
                                    guard,
                                    &["Yes but I work here", "Oh sorry", "So who does it belong to?"],
                                )
                                .await?;
                                if option == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        guard,
                                        &[
                                            "Well this is the guards entrance",
                                            "And I might be new here",
                                            "But I can tell you're not a guard",
                                            "You're not even wearing proper guards uniform",
                                        ],
                                    )
                                    .await?;
                                    let sub_menu: i32 =
                                        multi(cx, player, guard, &["Pleaasse let me in", "So what is this uniform?"])
                                            .await?;
                                    if sub_menu == 0 {
                                        npcsay(cx, Some(player), guard, &["Go away, you're getting annoying"]).await?;
                                    } else if sub_menu == 1 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            guard,
                                            &[
                                                "Well you can see me wearing it",
                                                "It's iron chain mail and a medium bronze helmet",
                                            ],
                                        )
                                        .await?;
                                    }
                                } else if option == 1 {
                                    npcsay(cx, Some(player), guard, &["Don't let it happen again"]).await?;
                                } else if option == 2 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        guard,
                                        &["This fortress belongs to the order of black knights known as the Kinshra"],
                                    )
                                    .await?;
                                }
                            }
                        }
                    } else {
                        do_door(cx, obj, player)?;
                    }
                }
                39 => {
                    if nn(&obj.get_location(cx)?)?
                        .equals(cx, Obj::from(cx.statics::<BlackKnightsFortressStatics>()?.door2_location.get()))?
                        && (player.get_x(cx)? <= 274)
                    {
                        let guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GUARD_FORTRESS.id(), 20)?;
                        if guard.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                guard,
                                &[
                                    "I wouldn't go in there if I woz you",
                                    "Those black knights are in an important meeting",
                                    "They said they'd kill anyone who went in there",
                                ],
                            )
                            .await?;
                            let option: i32 =
                                multi(cx, player, guard, &["Ok I won't", "I don't care I'm going in anyway"]).await?;
                            if option == 1 {
                                do_door(cx, obj, player)?;
                                let n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BLACK_KNIGHT.id(), 7)?;
                                if n.is_some() && (!nn(&n)?.is_chasing(cx)?) {
                                    nn(&n)?.set_chasing(cx, Some(player))?;
                                    AggroEvent::new(cx, nn(&n)?.get_world(cx)?, n, player.into())?;
                                }
                            }
                        }
                    } else if nn(&obj.get_location(cx)?)?
                        .equals(cx, Obj::from(cx.statics::<BlackKnightsFortressStatics>()?.door2_location.get()))?
                        && (player.get_x(cx)? <= 275)
                    {
                        do_door(cx, obj, player)?;
                    }
                }
                40 => {
                    if nn(&obj.get_location(cx)?)?
                        .equals(cx, Obj::from(cx.statics::<BlackKnightsFortressStatics>()?.door3_location.get()))?
                        && (player.get_y(cx)? <= 442)
                    {
                        let npc: Option<Npc> = ifnearvisnpc(cx, Some(player), 5, NpcId::BLACK_KNIGHT.id())?;
                        let count_not_able_chase: i32 = 0;
                        if npc.is_none() {
                            do_door(cx, obj, player)?;
                        } else {
                            if !nn(&npc)?.is_chasing(cx)? {
                                nn(&npc)?.set_chasing(cx, Some(player))?;
                                AggroEvent::new(cx, nn(&npc)?.get_world(cx)?, npc, player.into())?;
                            } else {
                                do_door(cx, obj, player)?;
                            }
                        }
                    } else if nn(&obj.get_location(cx)?)?
                        .equals(cx, Obj::from(cx.statics::<BlackKnightsFortressStatics>()?.door3_location.get()))?
                        && (player.get_y(cx)? <= 443)
                    {
                        do_door(cx, obj, player)?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for BlackKnightsFortress {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == BlackKnightsFortress::LISTEN_GRILL);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                BlackKnightsFortress::LISTEN_GRILL => {
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 1 {
                        let black_knight: Option<Npc> =
                            ifnearvisnpc(cx, Some(player), NpcId::BLACK_KNIGHT_FORTRESS.id(), 20)?;
                        let witch: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WITCH_FORTRESS.id(), 20)?;
                        let greldo: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GRELDO.id(), 20)?;
                        if (witch.is_none() || black_knight.is_none()) || greldo.is_none() {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), black_knight, &["So how's the secret weapon coming along?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            witch,
                            &[
                                "The invincibility potion is almost ready",
                                "It's taken me five years but it's almost ready",
                                "Greldo the Goblin here",
                                "Is just going to fetch the last ingredient for me",
                                "It's a specially grown cabbage",
                                "Grown by my cousin Helda who lives in Draynor Manor",
                                "The soil there is slightly magical",
                                "And it gives the cabbages slight magic properties",
                                "Not to mention the trees",
                                "Now remember Greldo only a Draynor Manor cabbage will do",
                                "Don't get lazy and bring any old cabbage",
                                "That would entirely wreck the potion",
                            ],
                        )
                        .await?;
                        npcsay(cx, Some(player), greldo, &["Yeth Mithreth"]).await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                    } else {
                        player.message(cx, Some("I can't hear much right now"))?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for BlackKnightsFortress {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::SIR_AMIK_VARZE.id() {
                self.handle_sir_amik_varze(cx, player, n).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SIR_AMIK_VARZE.id());
    }
}
impl UseLocTrigger for BlackKnightsFortress {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                BlackKnightsFortress::HOLE => {
                    if (item.get_catalog_id(cx)? == ItemId::CABBAGE.id())
                        && (player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                    {
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CABBAGE.id())?))?
                            != ((-1) as i64)
                        {
                            mes(cx, &["You drop a cabbage down the hole."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The cabbage lands in the cauldron below."])?;
                            // 5 ticks to the froth and to the groan, a deliberate deviation (design §2, U216).
                            delay(cx, 5).await?;
                            mes(cx, &["The mixture in the cauldron starts to froth and bubble."])?;
                            delay(cx, 5).await?;
                            mes(cx, &["You hear the witch groan in dismay."])?;
                            delay(cx, 3).await?;
                            say(
                                cx,
                                Some(player),
                                None,
                                &["Right I think that's successfully sabotaged the secret weapon."],
                            )
                            .await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                        }
                    } else if (item.get_catalog_id(cx)? == ItemId::SPECIAL_DEFENSE_CABBAGE.id())
                        && (player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                    {
                        mes(cx, &["This is the wrong sort of cabbage!"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You are meant to be hindering the witch."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Not helping her."])?;
                        delay(cx, 3).await?;
                    } else {
                        say(cx, Some(player), None, &["Why would I want to do that?"]).await?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(obj.get_id(cx)? == BlackKnightsFortress::HOLE);
    }
}
