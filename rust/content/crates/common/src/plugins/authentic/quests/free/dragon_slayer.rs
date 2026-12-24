// Translated from fastrsc/content/plugins/authentic/quests/free/DragonSlayer.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::constants::quest::Quest;
use crate::plugins::shared::constants::quest::QuestStatics;
use crate::plugins::shared::model::quest_reward::QuestReward;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::close_generic_object;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::do_door_game_object_player_i32;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_generic_object;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DragonSlayer {
    me: Weak<DragonSlayer>,
}
impl DragonSlayer {
    pub const PORT_SARIM: i32 = 0;
    pub const CRANDOR: i32 = 1;
    pub const DWARVEN_CHEST_OPEN: i32 = 230;
    pub const DWARVEN_CHEST_CLOSED: i32 = 231;
    pub const MELZAR_CHEST_OPEN: i32 = 228;
    pub const MELZAR_CHEST_CLOSED: i32 = 229;
    pub const LUMBRIDGE_LADY_SARIM1: i32 = 224;
    pub const LUMBRIDGE_LADY_SARIM2: i32 = 225;
    pub const LUMBRIDGE_LADY_CRANDOR1: i32 = 233;
    pub const LUMBRIDGE_LADY_CRANDOR2: i32 = 234;
    pub const BOATS_LADDER: i32 = 227;
    pub fn new(cx: &Cx) -> Result<Rc<DragonSlayer>> {
        Ok(Rc::new_cyclic(|me| DragonSlayer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DragonSlayer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn oziach_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                2 => {
                    npcsay(cx, Some(player), Some(n), &["So how is thy quest going?"]).await?;
                    let map: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["So where can I find this dragon?", "Where can I get an antidragon shield?"],
                    )
                    .await?;
                    if map == 0 {
                        Box::pin(self.oziach_dialogue(cx, player, n, Oziach::FIND_DRAGON)).await?;
                    } else if map == 1 {
                        Box::pin(self.oziach_dialogue(cx, player, n, Oziach::ANTIDRAGON_SHIELD)).await?;
                    }
                }
                1 => {
                    npcsay(cx, Some(player), Some(n), &["Aye tiz a fair day my friend"]).await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Can you sell me some rune plate mail?", "I'm not your friend", "Yes it's a very nice day"],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["Soo how does thee know I 'ave some?"]).await?;
                        let sub_menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["The guildmaster of the champion guild told me", "I am a master detective"],
                        )
                        .await?;
                        if sub_menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well if you're worthy of his advise",
                                    "You must have something going for you",
                                    "He has been known to let some weeklin's into his guild though",
                                    "I don't want just any old pumpkinmush to have this armour",
                                    "Jus cos they have a large amount of cash",
                                ],
                            )
                            .await?;
                            Box::pin(self.oziach_dialogue(cx, player, n, Oziach::HERO)).await?;
                        } else if sub_menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["well however you found out about it"]).await?;
                            Box::pin(self.oziach_dialogue(cx, player, n, Oziach::HERO)).await?;
                        }
                    } else if menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I'd be suprised if your anyone's friend with that sort of manners"],
                        )
                        .await?;
                    } else if menu == 2 {
                        npcsay(cx, Some(player), Some(n), &["Aye may the Gods walk by your side"]).await?;
                    }
                }
                0 => {
                    npcsay(cx, Some(player), Some(n), &["Aye tiz a fair day my friend"]).await?;
                    let menu2: i32 =
                        multi(cx, player, Some(n), &["I'm not your friend", "Yes it's a very nice day"]).await?;
                    if menu2 == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I'd be suprised if your anyone's friend with that sort of manners"],
                        )
                        .await?;
                    } else if menu2 == 1 {
                        npcsay(cx, Some(player), Some(n), &["Aye may the Gods walk by your side"]).await?;
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        match c_id {
            Oziach::ANTIDRAGON_SHIELD => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I believe the Duke of Lumbridge Castle may have one in his armoury"],
                )
                .await?;
                let sub_menu4: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["So where can I find this dragon?", "Ok I'll try and get everything together"],
                )
                .await?;
                if sub_menu4 == 0 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::FIND_DRAGON)).await?;
                }
                if sub_menu4 == 1 {
                    npcsay(cx, Some(player), Some(n), &["Fare ye well"]).await?;
                }
            }
            Oziach::DRAGON_FUN => {
                npcsay(cx, Some(player), Some(n), &["Elvarg really is one of the most powerful dragons"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I really wouldn't recommend charging in without special equipment"],
                )
                .await?;
                npcsay(cx, Some(player), Some(n), &["Her breath is the main thing to watch out for"]).await?;
                npcsay(cx, Some(player), Some(n), &["You can get fried very fast"]).await?;
                npcsay(cx, Some(player), Some(n), &["Unless you have a special flameproof antidragon shield"]).await?;
                npcsay(cx, Some(player), Some(n), &["It won't totally protect you"]).await?;
                npcsay(cx, Some(player), Some(n), &["but it should prevent some of the damage to you"]).await?;
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                let funmenu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["So where can I find this dragon?", "Where can I get an antidragon shield?"],
                )
                .await?;
                if funmenu == 0 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::FIND_DRAGON)).await?;
                }
                if funmenu == 1 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::ANTIDRAGON_SHIELD)).await?;
                }
            }
            Oziach::HERO => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "This is armour fit for a hero to be sure",
                        "So you'll need to prove to me that you're a hero before you can buy some",
                    ],
                )
                .await?;
                let sub_menu2: i32 =
                    multi(cx, player, Some(n), &["So how am I meant to prove that?", "That's a pity, I'm not a hero"])
                        .await?;
                if sub_menu2 == 0 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::PROVE_THAT)).await?;
                }
            }
            Oziach::PROVE_THAT => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well if you want to prove yourself",
                        "You could try and defeat Elvarg the dragon of the Isle of Crandor",
                    ],
                )
                .await?;
                let sub_menu3: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "A dragon, that sounds like fun",
                        "And will i need anything to defeat this dragon",
                        "I may be a champion, but I don't think I'm up to dragon killing yet",
                    ],
                )
                .await?;
                if sub_menu3 == 0 {
                    say(cx, Some(player), Some(n), &["A dragon that sounds like fun"]).await?;
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::DRAGON_FUN)).await?;
                } else if sub_menu3 == 1 {
                    say(cx, Some(player), Some(n), &["And will I need anything to defeat this dragon?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["It's funny you shoud say that"]).await?;
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::DRAGON_FUN)).await?;
                } else if sub_menu3 == 2 {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["I may be a champion, but I don't think I'm up to dragon killing yet"],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["Yes I can understand that"]).await?;
                }
            }
            Oziach::FIND_DRAGON => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "That is a problem too yes",
                        "No one knows where the Isle of Crandor is located",
                        "There was a map",
                        "But it was torn up into three pieces",
                        "Which are now scattered across Asgarnia",
                        "You'll also struggle to find someone bold enough to take a ship to Crandor Island",
                    ],
                )
                .await?;
                let map: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Where is the first piece of map?",
                        "Where is the second piece of map?",
                        "Where is the third piece of map?",
                        "Where can I get an antidragon shield?",
                    ],
                )
                .await?;
                if map == 0 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::FIRST_PIECE)).await?;
                } else if map == 1 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::SECOND_PIECE)).await?;
                } else if map == 2 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::THIRD_PIECE)).await?;
                } else if map == 3 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::ANTIDRAGON_SHIELD)).await?;
                }
            }
            Oziach::FIRST_PIECE => {
                npcsay(cx, Some(player), Some(n), &["deep in a strange building known as Melzar's maze"]).await?;
                npcsay(cx, Some(player), Some(n), &["Located north west of Rimmington"]).await?;
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAZE_KEY.id(), Some(false))? {
                    npcsay(cx, Some(player), Some(n), &["You will need this to get in"]).await?;
                    npcsay(cx, Some(player), Some(n), &["This is the key to the front entrance to the maze"]).await?;
                    // The key and the menu with the line, a deliberate deviation (design §2, U216).
                    mes(cx, &["Oziach hands you a key"])?;
                    give(cx, Some(player), ItemId::MAZE_KEY.id(), 1)?;
                }
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Where can I get an antidragon shield?",
                        "Where is the second piece of map?",
                        "Where is the third piece of map?",
                        "Ok I'll try and get everything together",
                    ],
                )
                .await?;
                if menu == 0 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::ANTIDRAGON_SHIELD)).await?;
                } else if menu == 1 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::SECOND_PIECE)).await?;
                } else if menu == 2 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::THIRD_PIECE)).await?;
                } else if menu == 3 {
                    npcsay(cx, Some(player), Some(n), &["Fare ye well"]).await?;
                }
            }
            Oziach::SECOND_PIECE => {
                npcsay(cx, Some(player), Some(n), &["You will need to talk to the oracle on the ice mountain"]).await?;
                let menu2: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Where can I get an antidragon shield?",
                        "Where is the first piece of map?",
                        "Where is the third piece of map?",
                        "Ok I'll try and get everything together",
                    ],
                )
                .await?;
                if menu2 == 0 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::ANTIDRAGON_SHIELD)).await?;
                } else if menu2 == 1 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::FIRST_PIECE)).await?;
                } else if menu2 == 2 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::THIRD_PIECE)).await?;
                } else if menu2 == 3 {
                    npcsay(cx, Some(player), Some(n), &["Fare ye well"]).await?;
                }
            }
            Oziach::THIRD_PIECE => {
                npcsay(cx, Some(player), Some(n), &["That was stolen by one of the goblins from the goblin village"])
                    .await?;
                let menu3: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Where can I get an antidragon shield?",
                        "Where is the first piece of map?",
                        "Where is the second piece of map?",
                        "Ok I'll try and get everything together",
                    ],
                )
                .await?;
                if menu3 == 0 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::ANTIDRAGON_SHIELD)).await?;
                } else if menu3 == 1 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::FIRST_PIECE)).await?;
                } else if menu3 == 2 {
                    Box::pin(self.oziach_dialogue(cx, player, n, Oziach::SECOND_PIECE)).await?;
                } else if menu3 == 3 {
                    npcsay(cx, Some(player), Some(n), &["Fare ye well"]).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for DragonSlayer {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::DRAGON_SLAYER);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Dragon slayer".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.dragon_slayer.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the dragon slayer quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.dragon_slayer.get().reward(cx)?;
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
            player.teleport_i32_i32_bool(cx, 410, 3481, false)?;
            Ok(())
        })
    }
}
impl KillNpcTrigger for DragonSlayer {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::WORMBRAIN.id() {
                player.get_world(cx)?.register_item(
                    cx,
                    GroundItem::new(
                        cx,
                        player.get_world(cx)?,
                        ItemId::MAP_PIECE_1.id(),
                        n.get_x(cx)?,
                        n.get_y(cx)?,
                        1,
                        Some(player),
                    )?,
                )?;
            }
            if (n.get_id(cx)? == NpcId::DRAGON.id()) && (player.get_quest_stage_quest_interface(cx, self.rc())? == 3) {
                player.send_quest_complete(cx, self.get_quest_id(cx)?).await?;
            }
            Ok(())
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::WORMBRAIN.id(),
                NpcId::RAT_WMAZEKEY.id(),
                NpcId::GHOST_WMAZEKEY.id(),
                NpcId::SKELETON_WMAZEKEY.id(),
                NpcId::ZOMBIE_WMAZEKEY.id(),
                NpcId::MELZAR_THE_MAD.id(),
                NpcId::LESSER_DEMON_WMAZEKEY.id(),
                NpcId::DRAGON.id(),
            ]),
            npc.get_id(cx)?,
        )?);
    }
}
impl OpBoundTrigger for DragonSlayer {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((((obj.get_id(cx)? == 57) || (obj.get_id(cx)? == 58)) || (obj.get_id(cx)? == 59))
            || (obj.get_id(cx)? == 60));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 57 {
                //special door dwarven mine
                if ((((player.get_x(cx)? >= 259)
                    && player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::WIZARDS_MIND_BOMB.id(),
                        Some(false),
                    )?)
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SILK.id(), Some(false))?)
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOBSTER_POT.id(), Some(false))?)
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::UNFIRED_BOWL.id(), Some(false))?
                {
                    let location: Point = point::location(cx, player.get_x(cx)?, player.get_y(cx)?)?;
                    do_door(cx, obj, player)?;
                    if !nn(&player.get_location(cx)?)?.equals(cx, Obj::from(location))? {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::WIZARDS_MIND_BOMB.id())?))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SILK.id())?))?;
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LOBSTER_POT.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNFIRED_BOWL.id())?))?;
                        player.get_cache(cx)?.store(cx, Some("dwarven_unlocked"), true)?;
                    }
                } else if player.get_x(cx)? <= 258 {
                    do_door(cx, obj, player)?;
                } else {
                    player.message(cx, Some("the door is locked"))?;
                }
            } else if obj.get_id(cx)? == 58 {
                //from side of crandor
                if player.get_y(cx)? <= 3517 {
                    player.message(cx, Some("You just went through a secret door"))?;
                    if !player.get_cache(cx)?.has_key(cx, Some("crandor_shortcut"))? {
                        player.message(cx, Some("You remember where the door is for future use"))?;
                        player.get_cache(cx)?.store(cx, Some("crandor_shortcut"), true)?;
                    }
                    do_door_game_object_player_i32(cx, obj, player, 11)?;
                } else {
                    if player.get_cache(cx)?.has_key(cx, Some("crandor_shortcut"))? {
                        player.message(cx, Some("You just went through a secret door"))?;
                        do_door_game_object_player_i32(cx, obj, player, 11)?;
                    } else {
                        player.message(cx, Some("nothing interesting happens"))?;
                    }
                }
            } else {
                //Door of Elvarg chamber
                if obj.get_id(cx)? == 59 {
                    if (player.get_quest_stage_quest_interface(cx, self.rc())? == 3) || (player.get_x(cx)? >= 414) {
                        do_door(cx, obj, player)?;
                    } else {
                        player.player_server_message(cx, MessageType::QUEST, Some("the door is locked"))?;
                    }
                } else if obj.get_id(cx)? == 60 {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for DragonSlayer {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((((obj.get_y(cx)? == 643)
            && ((obj.get_id(cx)? == DragonSlayer::LUMBRIDGE_LADY_SARIM1)
                || (obj.get_id(cx)? == DragonSlayer::LUMBRIDGE_LADY_SARIM2)))
            || ((obj.get_y(cx)? == 641)
                && ((obj.get_id(cx)? == DragonSlayer::LUMBRIDGE_LADY_CRANDOR1)
                    || (obj.get_id(cx)? == DragonSlayer::LUMBRIDGE_LADY_CRANDOR2))))
            || (obj.get_id(cx)? == DragonSlayer::BOATS_LADDER))
            || ((((obj.get_y(cx)? == 3458) || (obj.get_y(cx)? == 3331))
                && ((obj.get_id(cx)? == DragonSlayer::MELZAR_CHEST_OPEN)
                    || (obj.get_id(cx)? == DragonSlayer::MELZAR_CHEST_CLOSED)))
                || ((obj.get_id(cx)? == DragonSlayer::DWARVEN_CHEST_OPEN)
                    || (obj.get_id(cx)? == DragonSlayer::DWARVEN_CHEST_CLOSED))));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                DragonSlayer::DWARVEN_CHEST_OPEN | DragonSlayer::DWARVEN_CHEST_CLOSED => {
                    if fastrsc_java::string::equals_ignore_case(&command, "open") {
                        open_generic_object(
                            cx,
                            obj,
                            player,
                            DragonSlayer::DWARVEN_CHEST_OPEN,
                            &["You open the chest"],
                        )?;
                    } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                        close_generic_object(
                            cx,
                            obj,
                            player,
                            DragonSlayer::DWARVEN_CHEST_CLOSED,
                            &["You close the chest"],
                        )?;
                    } else {
                        //kosher: could not "drop trick" easy, had to re-enter the door for another piece
                        if ((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAP_PIECE_3.id(), None)?)
                            && (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)?
                                == 2))
                            && player.get_cache(cx)?.has_key(cx, Some("dwarven_unlocked"))?
                        {
                            give(cx, Some(player), ItemId::MAP_PIECE_3.id(), 1)?;
                            player.message(cx, Some("You find a piece of map in the chest"))?;
                            player.get_cache(cx)?.remove(cx, Some("dwarven_unlocked"))?;
                        } else {
                            player.message(cx, Some("You find nothing in the chest"))?;
                        }
                    }
                }
                DragonSlayer::MELZAR_CHEST_OPEN | DragonSlayer::MELZAR_CHEST_CLOSED => {
                    if fastrsc_java::string::equals_ignore_case(&command, "open") {
                        open_generic_object(cx, obj, player, DragonSlayer::MELZAR_CHEST_OPEN, &["You open the chest"])?;
                    } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                        close_generic_object(
                            cx,
                            obj,
                            player,
                            DragonSlayer::MELZAR_CHEST_CLOSED,
                            &["You close the chest"],
                        )?;
                    } else {
                        //kosher: could not "drop trick" easy, had to re-enter the door for another piece
                        if ((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAP_PIECE_2.id(), None)?)
                            && (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)?
                                == 2))
                            && player.get_cache(cx)?.has_key(cx, Some("melzar_unlocked"))?
                        {
                            give(cx, Some(player), ItemId::MAP_PIECE_2.id(), 1)?;
                            player.message(cx, Some("You find a piece of map in the chest"))?;
                            player.get_cache(cx)?.remove(cx, Some("melzar_unlocked"))?;
                        } else {
                            player.message(cx, Some("You find nothing in the chest"))?;
                        }
                    }
                }
                //clicking boat triggers klarense if available
                DragonSlayer::LUMBRIDGE_LADY_SARIM1 | DragonSlayer::LUMBRIDGE_LADY_SARIM2 => {
                    if player.get_cache(cx)?.has_key(cx, Some("owns_ship"))? {
                        //cases: a) ship not repaired and ned not hired -> teleport 259,3472 (first case when bought)
                        //or player has enabled the crandor shortcut
                        //b)ship repaired and ned not hired -> teleport 259,3493
                        //c)ned hired and ship not repaired -> teleport 281,3472 (case when player is getting back)
                        //location in c shared by location of arrival to crandor
                        //d)ned hired and ship repaired -> teleport 281,3493
                        player.get_cache(cx)?.set(cx, "lumb_lady", DragonSlayer::PORT_SARIM)?;
                        if ((!player.get_cache(cx)?.has_key(cx, Some("ship_fixed"))?)
                            && (!player.get_cache(cx)?.has_key(cx, Some("ned_hired"))?))
                            || player.get_cache(cx)?.has_key(cx, Some("crandor_shortcut"))?
                        {
                            player.teleport_i32_i32_bool(cx, 259, 3472, false)?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("ship_fixed"))?
                            && (!player.get_cache(cx)?.has_key(cx, Some("ned_hired"))?)
                        {
                            player.teleport_i32_i32_bool(cx, 259, 3493, false)?;
                        } else if (!player.get_cache(cx)?.has_key(cx, Some("ship_fixed"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("ned_hired"))?
                        {
                            player.teleport_i32_i32_bool(cx, 281, 3472, false)?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("ship_fixed"))?
                            && player.get_cache(cx)?.has_key(cx, Some("ned_hired"))?
                        {
                            player.teleport_i32_i32_bool(cx, 281, 3493, false)?;
                        }
                    } else {
                        let klarense: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::KLARENSE.id(), 15)?;
                        if klarense.is_some() {
                            nn(&klarense)?.initialize_talk_script(cx, player)?;
                        } else {
                            player.message(cx, Some("You must talk to the owner about this."))?;
                        }
                    }
                }
                DragonSlayer::BOATS_LADDER => {
                    if player.get_cache(cx)?.has_key(cx, Some("lumb_lady"))?
                        && (player.get_cache(cx)?.get_int(cx, "lumb_lady")? == DragonSlayer::CRANDOR)
                    {
                        player.teleport_i32_i32_bool(cx, 409, 638, false)?;
                    } else {
                        player.teleport_i32_i32_bool(cx, 259, 641, false)?;
                    }
                    player.message(cx, Some("You leave the ship"))?;
                }
                DragonSlayer::LUMBRIDGE_LADY_CRANDOR1 | DragonSlayer::LUMBRIDGE_LADY_CRANDOR2 => {
                    player.get_cache(cx)?.set(cx, "lumb_lady", DragonSlayer::CRANDOR)?;
                    if player.get_cache(cx)?.has_key(cx, Some("crandor_shortcut"))? {
                        player.teleport_i32_i32_bool(cx, 259, 3472, false)?;
                    } else {
                        player.teleport_i32_i32_bool(cx, 281, 3472, false)?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for DragonSlayer {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::OZIACH.id()) && (player.get_quest_stage_quest_interface(cx, self.rc())? != (-1))
        );
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::OZIACH.id() {
                self.oziach_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for DragonSlayer {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![ItemId::MAP_PIECE_1.id(), ItemId::MAP_PIECE_2.id(), ItemId::MAP_PIECE_3.id(),]),
            item1.get_catalog_id(cx)?,
        )? && data_conversions::in_array(
            cx,
            Some(arr![ItemId::MAP_PIECE_1.id(), ItemId::MAP_PIECE_2.id(), ItemId::MAP_PIECE_3.id(),]),
            item2.get_catalog_id(cx)?,
        )?);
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
            if data_conversions::in_array(
                cx,
                Some(arr![ItemId::MAP_PIECE_1.id(), ItemId::MAP_PIECE_2.id(), ItemId::MAP_PIECE_3.id(),]),
                item1.get_catalog_id(cx)?,
            )? && data_conversions::in_array(
                cx,
                Some(arr![ItemId::MAP_PIECE_1.id(), ItemId::MAP_PIECE_2.id(), ItemId::MAP_PIECE_3.id(),]),
                item2.get_catalog_id(cx)?,
            )? {
                if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAP_PIECE_1.id(), Some(false))?
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAP_PIECE_2.id(), Some(false))?)
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAP_PIECE_3.id(), Some(false))?
                {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MAP_PIECE_1.id())?))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MAP_PIECE_2.id())?))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MAP_PIECE_3.id())?))?;
                    give(cx, Some(player), ItemId::MAP.id(), 1)?;
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for DragonSlayer {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 226) || (obj.get_id(cx)? == 232));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == 226) || (obj.get_id(cx)? == 232))
                && (item.get_catalog_id(cx)? == ItemId::PLANK.id())
            {
                // 226 hole of port sarim ship, 232 hole of crandor ship
                // however there are some odd teleports authentically and hence only viable check is with cache key
                if player.get_cache(cx)?.has_key(cx, Some("lumb_lady"))?
                    && (player.get_cache(cx)?.get_int(cx, "lumb_lady")? == DragonSlayer::CRANDOR)
                {
                    player.message(cx, Some("The ship doesn't seem easily repairable at the moment"))?;
                } else {
                    if player.get_cache(cx)?.has_key(cx, Some("crandor_shortcut"))? {
                        player.message(cx, Some("You don't need to mess about with broken ships"))?;
                        player.message(cx, Some("Now you have found that secret passage from Karamja"))?;
                    } else if ((!player.get_cache(cx)?.has_key(cx, Some("ship_repair"))?)
                        && ifheld(cx, player, ItemId::NAILS.id(), 4)?)
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PLANK.id(), Some(false))?
                    {
                        player.message(cx, Some("You hammer the plank over the hole"))?;
                        player.message(cx, Some("You still need more planks to close the hole completely"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::NAILS.id(), 4)?))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PLANK.id())?))?;
                        player.get_cache(cx)?.set(cx, "ship_repair", 1)?;
                    } else if ifheld(cx, player, ItemId::NAILS.id(), 4)?
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PLANK.id(), Some(false))?
                    {
                        let planks_added: i32 = player.get_cache(cx)?.get_int(cx, "ship_repair")?;
                        player.message(cx, Some("You hammer the plank over the hole"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::NAILS.id(), 4)?))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PLANK.id())?))?;
                        if (planks_added + 1) == 3 {
                            player.get_cache(cx)?.remove(cx, Some("ship_repair"))?;
                            player.get_cache(cx)?.store(cx, Some("ship_fixed"), true)?;
                            player.message(cx, Some("You board up the hole in the ship"))?;
                            player.teleport_i32_i32_bool(cx, 281, 3493, false)?;
                        } else {
                            player.get_cache(cx)?.set(cx, "ship_repair", planks_added + 1)?;
                            player.message(cx, Some("You still need more planks to close the hole completely"))?;
                        }
                    } else if !ifheld(cx, player, ItemId::NAILS.id(), 4)? {
                        player.message(cx, Some("You need 4 steel nails to attach the plank with"))?;
                    } else if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::HAMMER.id(), Some(false))? {
                        player.message(cx, Some("You need a hammer to hammer the nails in with"))?;
                    } else {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else {
                //only accept planks used
                if (obj.get_id(cx)? == 226) || (obj.get_id(cx)? == 232) {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
/*
 * Ship: -Arrived: 281, 3472
 *
 * Crandor: -409, 638
 */
pub struct Oziach {
    me: Weak<Oziach>,
}
impl Oziach {
    pub const THIRD_PIECE: i32 = 9;
    pub const SECOND_PIECE: i32 = 8;
    pub const FIRST_PIECE: i32 = 7;
    pub const DRAGON_FUN: i32 = 6;
    pub const ANTIDRAGON_SHIELD: i32 = 5;
    pub const FIND_DRAGON: i32 = 4;
    pub const WHAT_NEED: i32 = 3;
    pub const NOT_HERO: i32 = 2;
    pub const PROVE_THAT: i32 = 1;
    pub const HERO: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<Oziach>> {
        Ok(Rc::new_cyclic(|me| Oziach { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Oziach> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
