// Translated from fastrsc/content/plugins/authentic/quests/members/HerosQuest.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::rsc::duplication_strategy::DuplicationStrategy;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::close_generic_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::do_door_game_object_player_i32;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::open_generic_object;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::zonefirstnearvisnpc;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::util::concurrent::atomic::atomic_reference::AtomicReference;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::quests::free::shield_of_arrav::ShieldOfArrav;
use fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct HerosQuest {
    me: Weak<HerosQuest>,
    /// One per server, as upstream's static is (each upstream server loads its plugins in a class loader of
    /// its own, PluginJarLoader.java:37): embedded servers share the plugin classes, so a static would be one
    /// slot for every world.
    pub grip_return_event: Field<AtomicReference>,
}
impl HerosQuest {
    pub const GRIPS_CUPBOARD_OPEN: i32 = 264;
    pub const GRIPS_CUPBOARD_CLOSED: i32 = 263;
    pub const CANDLESTICK_CHEST_OPEN: i32 = 265;
    pub const CANDLESTICK_CHEST_CLOSED: i32 = 266;
    pub fn new(cx: &Cx) -> Result<Rc<HerosQuest>> {
        #[allow(unused_mut)]
        let mut this_grip_return_event: AtomicReference = AtomicReference::new(cx)?;
        Ok(Rc::new_cyclic(|me| HerosQuest { me: me.clone(), grip_return_event: Field::new(this_grip_return_event) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HerosQuest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn duties_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "You'll have various guard duty shifts",
                "I may have specific tasks to give you as they come up",
                "If anything happens to me you need to take over as head guard",
                "You'll find Important keys to the treasure room and Pete's quarters",
                "Inside my jacket",
            ],
        )
        .await?;
        let sub_menu2: i32 = multi(
            cx,
            player,
            Some(n),
            &[
                "So can I guard the treasure room please",
                "Well I'd better sort my new room out",
                "Anything I can do now?",
            ],
        )
        .await?;
        if sub_menu2 == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Well I might post you outside it sometimes",
                    "I prefer to be the only one allowed inside though",
                    "There's some pretty valuable stuff in there",
                    "Those keys stay only with the head guard and with Scarface Pete",
                ],
            )
            .await?;
        } else if sub_menu2 == 1 {
            npcsay(cx, Some(player), Some(n), &["Yeah I'll give you time to settle in"]).await?;
        } else if sub_menu2 == 2 {
            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MISCELLANEOUS_KEY.id(), None)? {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Hmm well you could find out what this key does",
                        "Apparantly it's to something in this building",
                        "Though I don't for the life of me know what",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Grip hands you a key"]).await?;
                give(cx, Some(player), ItemId::MISCELLANEOUS_KEY.id(), 1)?;
            } else {
                npcsay(cx, Some(player), Some(n), &["Can't think of anything right now"]).await?;
            }
        }
        Ok(())
    }
    pub async fn treasure_room_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Well I might post you outside it sometimes",
                "I prefer to be the only one allowed inside though",
                "There's some pretty valuable stuff in there",
                "Those keys stay only with the head guard and with Scarface Pete",
            ],
        )
        .await?;
        let sub_menu: i32 =
            multi(cx, player, Some(n), &["So what do my duties involve?", "Well I'd better sort my new room out"])
                .await?;
        if sub_menu == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "You'll have various guard duty shifts",
                    "I may have specific tasks to give you as they come up",
                    "If anything happens to me you need to take over as head guard",
                    "You'll find Important keys to the treasure room and Pete's quarters",
                    "Inside my jacket",
                ],
            )
            .await?;
            let sub_menu2: i32 = multi(
                cx,
                player,
                Some(n),
                &[
                    "So can I guard the treasure room please",
                    "Well I'd better sort my new room out",
                    "Anything I can do now?",
                ],
            )
            .await?;
            if sub_menu2 == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well I might post you outside it sometimes",
                        "I prefer to be the only one allowed inside though",
                        "There's some pretty valuable stuff in there",
                        "Those keys stay only with the head guard and with Scarface Pete",
                    ],
                )
                .await?;
            } else if sub_menu2 == 1 {
                npcsay(cx, Some(player), Some(n), &["Yeah I'll give you time to settle in"]).await?;
            } else if sub_menu2 == 2 {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MISCELLANEOUS_KEY.id(), None)? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmm well you could find out what this key does",
                            "Apparantly it's to something in this building",
                            "Though I don't for the life of me know what",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Grip hands you a key"]).await?;
                    give(cx, Some(player), ItemId::MISCELLANEOUS_KEY.id(), 1)?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Can't think of anything right now"]).await?;
                }
            }
        } else if sub_menu == 1 {
            npcsay(cx, Some(player), Some(n), &["Yeah I'll give you time to settle in"]).await?;
        }
        Ok(())
    }
    pub async fn garv_inspect_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        say(cx, Some(player), n, &["Hi, I'm Hartigen", "I've come to work here"]).await?;
        if (player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BLACK_PLATE_MAIL_LEGS.id())?
            && player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::LARGE_BLACK_HELMET.id())?)
            && player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BLACK_PLATE_MAIL_BODY.id())?
        {
            npcsay(cx, Some(player), n, &["So have you got your i.d paper?"]).await?;
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ID_PAPER.id(), Some(false))? {
                npcsay(cx, Some(player), n, &["You had better come in then", "Grip will want to talk to you"]).await?;
                player.get_cache(cx)?.store(cx, Some("garv_door"), true)?;
            } else {
                say(cx, Some(player), n, &["No I must have left it in my other suit of armour"]).await?;
            }
        } else {
            npcsay(
                cx,
                Some(player),
                n,
                &["Hartigen the black knight?", "I don't think so - he doesn't dress like that"],
            )
            .await?;
        }
        Ok(())
    }
    pub fn can_buy_cape(&self, cx: &Cx, player: Player) -> Result<bool> {
        if nn(&config(cx)?)?.want_custom_sprites(cx)?
            && (get_max_level(cx, Some(player), skill::strength(cx)?.id(cx)?)? >= 99)
        {
            return Ok(true);
        }
        return Ok(false);
    }
    pub async fn skillcape(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Yes indeed",
                "I see that you have the strength of a hero",
                "I'd be willing to sell you a cape for 99,000 gold",
            ],
        )
        .await?;
        if multi(cx, player, Some(n), &["Alright then", "No thank you"]).await? == 0 {
            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? >= 99000 {
                mes(cx, &["Achetties takes your coins"])?;
                delay(cx, 3).await?;
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                    > ((-1) as i64)
                {
                    mes(cx, &["And hands you a Strength cape"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::STRENGTH_CAPE.id(), 1)?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Here you go",
                            "This cape will help increase your combat efficiency",
                            "By allowing you to perform critical hits",
                        ],
                    )
                    .await?;
                }
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Heroes usually have more coins than that", "You don't have enough"],
                )
                .await?;
            }
        }
        Ok(())
    }
    pub fn remove_return_event_if_present(&self, cx: &Cx, player: Player) -> Result<()> {
        if self.grip_return_event.get().get::<SingleEvent>(cx)?.is_some() {
            player
                .get_world(cx)?
                .get_server(cx)?
                .get_game_event_handler(cx)?
                .remove(cx, self.grip_return_event.get().get::<SingleEvent>(cx)?.map(Into::into))?;
            self.grip_return_event.get().set::<SingleEvent>(cx, None)?;
        }
        Ok(())
    }
}
impl QuestInterface for HerosQuest {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::HEROS_QUEST);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Hero's quest (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.heros_quest.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the hero guild entry quest"))?;
            player.get_cache(cx)?.remove(cx, Some("talked_grip"))?;
            player.get_cache(cx)?.remove(cx, Some("killed_grip"))?;
            //phoenix gang did their part to kill grip
            player.get_cache(cx)?.remove(cx, Some("looted_grip"))?;
            //black arm gang did their part to loot grip's chest
            player.get_cache(cx)?.remove(cx, Some("grip_keys"))?;
            player.get_cache(cx)?.remove(cx, Some("hq_impersonate"))?;
            player.get_cache(cx)?.remove(cx, Some("talked_alf"))?;
            player.get_cache(cx)?.remove(cx, Some("talked_grubor"))?;
            player.get_cache(cx)?.remove(cx, Some("blackarm_mission"))?;
            player.get_cache(cx)?.remove(cx, Some("garv_door"))?;
            player.get_cache(cx)?.remove(cx, Some("armband"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.heros_quest.get().reward(cx)?;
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
impl AttackNpcTrigger for HerosQuest {
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GRIP.id());
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GRIP.id() {
                if !nn(&player.get_location(cx)?)?.in_hero_quest_range_room(cx)? {
                    say(
                        cx,
                        Some(player),
                        None,
                        &[
                            "I can't attack the head guard here",
                            "There are too many witnesses to see me do it",
                            "I'd have the whole of Brimhaven after me",
                            "Besides if he dies I want to have the chance of being promoted",
                        ],
                    )
                    .await?;
                    player.message(cx, Some("Maybe you need another player's help"))?;
                }
            }
            Ok(())
        })
    }
}
impl KillNpcTrigger for HerosQuest {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GRIP.id() {
                let keys: GroundItem = GroundItem::new(
                    cx,
                    player.get_world(cx)?,
                    ItemId::BUNCH_OF_KEYS.id(),
                    n.get_x(cx)?,
                    n.get_y(cx)?,
                    1,
                    None,
                )?;
                keys.set_attribute(cx, "fromGrip", Obj::from(true))?;
                player.get_world(cx)?.register_item(cx, keys)?;
                if (!player.get_cache(cx)?.has_key(cx, Some("killed_grip"))?)
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? >= 1)
                {
                    player.get_cache(cx)?.store(cx, Some("killed_grip"), true)?;
                }
                self.remove_return_event_if_present(cx, player)?;
            }
            Ok(())
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GRIP.id());
    }
}
impl OpBoundTrigger for HerosQuest {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(((((((((obj.get_id(cx)? == 78) && (obj.get_x(cx)? == 448)) && (obj.get_y(cx)? == 682))
            || (((obj.get_id(cx)? == 76) && (obj.get_x(cx)? == 439)) && (obj.get_y(cx)? == 694)))
            || (((obj.get_id(cx)? == 75) && (obj.get_x(cx)? == 463)) && (obj.get_y(cx)? == 681)))
            || (((obj.get_id(cx)? == 77) && (obj.get_x(cx)? == 463)) && (obj.get_y(cx)? == 676)))
            || (obj.get_id(cx)? == 79))
            || (((obj.get_id(cx)? == 80) && (obj.get_x(cx)? == 459)) && (obj.get_y(cx)? == 674)))
            || (((obj.get_id(cx)? == 81) && (obj.get_x(cx)? == 472)) && (obj.get_y(cx)? == 674)));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == 78) && (obj.get_x(cx)? == 448)) && (obj.get_y(cx)? == 682) {
                if player.get_cache(cx)?.has_key(cx, Some("talked_alf"))?
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    player.message(cx, Some("you open the door"))?;
                    player.message(cx, Some("You go through the door"))?;
                    do_door(cx, obj, player)?;
                } else {
                    let alf: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::ALFONSE_THE_WAITER.id(), 10)?;
                    if alf.is_some() {
                        npcsay(cx, Some(player), alf, &["Hey you can't go through there, that's private"]).await?;
                    }
                }
            } else if ((obj.get_id(cx)? == 76) && (obj.get_x(cx)? == 439)) && (obj.get_y(cx)? == 694) {
                let grubor: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GRUBOR.id(), 10)?;
                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    if grubor.is_some() {
                        npcsay(cx, Some(player), grubor, &["Yes? what do you want?"]).await?;
                        let mem: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            grubor,
                            false,
                            &[
                                "Would you like to have your windows refitting?",
                                "I want to come in",
                                "Do you want to trade?",
                            ],
                        )
                        .await?;
                        //do not send over
                        if mem == 0 {
                            say(cx, Some(player), grubor, &["Would you like to have your windows refitting?"]).await?;
                            npcsay(cx, Some(player), grubor, &["Don't be daft, we don't have any windows"]).await?;
                        } else if mem == 1 {
                            say(cx, Some(player), grubor, &["I want to come in"]).await?;
                            npcsay(cx, Some(player), grubor, &["No, go away"]).await?;
                        } else if mem == 2 {
                            say(cx, Some(player), grubor, &["Do you want to trade"]).await?;
                            npcsay(cx, Some(player), grubor, &["No I'm busy"]).await?;
                        }
                    }
                    return Ok(());
                }
                if player.get_cache(cx)?.has_key(cx, Some("blackarm_mission"))? {
                    if player.get_cache(cx)?.has_key(cx, Some("talked_grubor"))? {
                        player.message(cx, Some("you open the door"))?;
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        if grubor.is_some() {
                            npcsay(cx, Some(player), grubor, &["Yes? what do you want?"]).await?;
                            let menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                grubor,
                                false,
                                &["Rabbit's foot", "four leaved clover", "Lucky Horseshoe", "Black cat"],
                            )
                            .await?;
                            //do not send over
                            if menu == 1 {
                                say(cx, Some(player), grubor, &["Four leaved clover"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    grubor,
                                    &["Oh you're one of the gang are you", "Just a second I'll let you in"],
                                )
                                .await?;
                                player.message(cx, Some("You here the door being unbarred"))?;
                                player.get_cache(cx)?.store(cx, Some("talked_grubor"), true)?;
                                return Ok(());
                            }
                            if menu == 0 {
                                say(cx, Some(player), grubor, &["Rabbit's foot"]).await?;
                            } else if menu == 2 {
                                say(cx, Some(player), grubor, &["Lucky Horseshoe"]).await?;
                            } else if menu == 3 {
                                say(cx, Some(player), grubor, &["Black cat"]).await?;
                            }
                            npcsay(cx, Some(player), grubor, &["What are you on about", "Go away"]).await?;
                            return Ok(());
                        }
                    }
                } else {
                    player.message(cx, Some("The door won't open"))?;
                }
            } else if ((obj.get_id(cx)? == 75) && (obj.get_x(cx)? == 463)) && (obj.get_y(cx)? == 681) {
                let garv: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GARV.id(), 12)?;
                if player.get_cache(cx)?.has_key(cx, Some("garv_door"))?
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    player.message(cx, Some("you open the door"))?;
                    player.message(cx, Some("You go through the door"))?;
                    do_door(cx, obj, player)?;
                    return Ok(());
                }
                if garv.is_some() {
                    npcsay(cx, Some(player), garv, &["Where do you think you're going?"]).await?;
                    if ShieldOfArrav::is_black_arm_gang(cx, player)?
                        && player.get_cache(cx)?.has_key(cx, Some("hq_impersonate"))?
                    {
                        self.garv_inspect_dialogue(cx, player, garv).await?;
                    }
                }
            } else if ((obj.get_id(cx)? == 77) && (obj.get_x(cx)? == 463)) && (obj.get_y(cx)? == 676) {
                if player.get_cache(cx)?.has_key(cx, Some("talked_grip"))?
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    let grip: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GRIP.id(), 15)?;
                    // grip exits if he is not in combat and player opens from inside the room
                    let move_grip: bool = ((((player.get_y(cx)? <= 675) && grip.is_some())
                        && (nn(&grip)?.get_y(cx)? <= 675))
                        && (!nn(&grip)?.is_chasing(cx)?));
                    player.message(cx, Some("you open the door"))?;
                    player.message(cx, Some("You go through the door"))?;
                    if move_grip {
                        nn(&grip)?.walk(cx, 463, 675)?;
                    }
                    do_door(cx, obj, player)?;
                    if move_grip {
                        self.remove_return_event_if_present(cx, player)?;
                        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                            cx,
                            Some(
                                SingleEvent::new_world_player_i32_str_duplication_strategy_with(
                                    cx,
                                    player.get_world(cx)?,
                                    None,
                                    nn(&config(cx)?)?.game_tick(cx)? * 2,
                                    "Heroes Quest Grip through door",
                                    DuplicationStrategy::ALLOW_MULTIPLE,
                                    Rc::new(HerosQuestAnon1 { outer: self.rc(), grip: grip.clone() }),
                                )?
                                .into(),
                            ),
                        )?;
                    }
                } else {
                    player.message(cx, Some("You can't get through the door"))?;
                    player.message(cx, Some("You need to speak to grip first"))?;
                }
            } else if obj.get_id(cx)? == 79 {
                // strange panel - 11
                player.play_sound(cx, "secretdoor")?;
                player.message(cx, Some("You just went through a secret door"))?;
                do_door_game_object_player_i32(cx, obj, player, 11)?;
            } else if ((obj.get_id(cx)? == 80) && (obj.get_x(cx)? == 459)) && (obj.get_y(cx)? == 674) {
                player.message(cx, Some("The door is locked"))?;
                say(
                    cx,
                    Some(player),
                    None,
                    &[
                        "This room isn't a lot of use on it's own",
                        "Maybe I can get extra help from the inside somehow",
                        "I wonder if any of the other players have found a way in",
                    ],
                )
                .await?;
            } else if ((obj.get_id(cx)? == 81) && (obj.get_x(cx)? == 472)) && (obj.get_y(cx)? == 674) {
                player.message(cx, Some("The door is locked"))?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for HerosQuest {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((obj.get_id(cx)? == HerosQuest::GRIPS_CUPBOARD_OPEN)
            || (obj.get_id(cx)? == HerosQuest::GRIPS_CUPBOARD_CLOSED))
            || (obj.get_id(cx)? == HerosQuest::CANDLESTICK_CHEST_OPEN))
            || (obj.get_id(cx)? == HerosQuest::CANDLESTICK_CHEST_CLOSED));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // a deliberate deviation (design §2, U227): Jagex's pick here, the lowest index in the player's own zone, else the
            // lowest outside it, within 8 tiles, as the recordings show.
            let guard: Option<Npc> = zonefirstnearvisnpc(cx, player, NpcId::GUARD_PIRATE.id(), 8)?;
            let grip: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GRIP.id(), 15)?;
            if (obj.get_id(cx)? == HerosQuest::GRIPS_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == HerosQuest::GRIPS_CUPBOARD_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open")
                    || fastrsc_java::string::equals_ignore_case(&command, "search")
                {
                    if guard.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            guard,
                            &["I don't think Mr Grip will like you opening that up", "That's his drinks cabinet"],
                        )
                        .await?;
                        let menu: i32 =
                            multi(cx, player, guard, &["He won't notice me having a quick look", "Ok I'll leave it"])
                                .await?;
                        if menu == 0 {
                            if grip.is_some() {
                                if nn(&grip)?.get_y(cx)? <= 675 {
                                    nn(&grip)?.walk(cx, 463, 673)?;
                                } else {
                                    nn(&grip)?.teleport(cx, 463, 673)?;
                                    // delayed event to prevent grip being trapped if player had invoked him
                                    self.grip_return_event.get().set(
                                        cx,
                                        Some(SingleEvent::new_world_player_i32_str_duplication_strategy_with(
                                            cx,
                                            player.get_world(cx)?,
                                            None,
                                            nn(&config(cx)?)?.game_tick(cx)? * 1000,
                                            "Heroes Quest Delayed Return Grip",
                                            DuplicationStrategy::ALLOW_MULTIPLE,
                                            Rc::new(HerosQuestAnon2 { outer: self.rc(), grip: grip.clone() }),
                                        )?),
                                    )?;
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        self.grip_return_event.get().get::<SingleEvent>(cx)?.map(Into::into),
                                    )?;
                                }
                                npcsay(
                                    cx,
                                    Some(player),
                                    grip,
                                    &["Hey what are you doing there", "That's my drinks cabinet get away from it"],
                                )
                                .await?;
                            } else {
                                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                                    open_cupboard(cx, obj, player, HerosQuest::GRIPS_CUPBOARD_OPEN)?;
                                } else {
                                    player.message(cx, Some("You find a bottle of whisky in the cupboard"))?;
                                    give(cx, Some(player), ItemId::DRAYNOR_WHISKY.id(), 1)?;
                                }
                            }
                        }
                    } else {
                        player.message(cx, Some("The guard is busy at the moment"))?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, HerosQuest::GRIPS_CUPBOARD_CLOSED)?;
                }
            } else if (obj.get_id(cx)? == HerosQuest::CANDLESTICK_CHEST_OPEN)
                || (obj.get_id(cx)? == HerosQuest::CANDLESTICK_CHEST_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_generic_object(cx, obj, player, HerosQuest::CANDLESTICK_CHEST_OPEN, &["You open the chest"])?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_generic_object(
                        cx,
                        obj,
                        player,
                        HerosQuest::CANDLESTICK_CHEST_CLOSED,
                        &["You close the chest"],
                    )?;
                } else {
                    if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CANDLESTICK.id(), None)?)
                        && (player.get_cache(cx)?.has_key(cx, Some("grip_keys"))?
                            || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1)))
                    {
                        give(cx, Some(player), ItemId::CANDLESTICK.id(), 2)?;
                        mes(cx, &["You find two candlesticks in the chest"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["So that will be one for you"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["And one to the person who killed grip for you"])?;
                        delay(cx, 3).await?;
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 1 {
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                        }
                        if (!player.get_cache(cx)?.has_key(cx, Some("looted_grip"))?)
                            && (player.get_quest_stage_quest_interface(cx, self.rc())? >= 1)
                        {
                            player.get_cache(cx)?.store(cx, Some("looted_grip"), true)?;
                        }
                    } else {
                        player.message(cx, Some("The chest is empty"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for HerosQuest {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::GRIP.id()) && (!nn(&player.get_location(cx)?)?.in_hero_quest_range_room(cx)?)
        );
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::GRIP.id()) && (!nn(&player.get_location(cx)?)?.in_hero_quest_range_room(cx)?) {
                say(
                    cx,
                    Some(player),
                    None,
                    &[
                        "I can't attack the head guard here",
                        "There are too many witnesses to see me do it",
                        "I'd have the whole of Brimhaven after me",
                        "Besides if he dies I want to have the chance of being promoted",
                    ],
                )
                .await?;
                player.message(cx, Some("Maybe you need another player's help"))?;
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for HerosQuest {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::GRIP.id()) && (!nn(&player.get_location(cx)?)?.in_hero_quest_range_room(cx)?)
        );
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::GRIP.id()) && (!nn(&player.get_location(cx)?)?.in_hero_quest_range_room(cx)?) {
                say(
                    cx,
                    Some(player),
                    None,
                    &[
                        "I can't attack the head guard here",
                        "There are too many witnesses to see me do it",
                        "I'd have the whole of Brimhaven after me",
                        "Besides if he dies I want to have the chance of being promoted",
                    ],
                )
                .await?;
                player.message(cx, Some("Maybe you need another player's help"))?;
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for HerosQuest {
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::RED_FIREBIRD_FEATHER.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? <= 0 {
                    say(cx, Some(player), None, &["It looks dangerously hot"]).await?;
                    say(cx, Some(player), None, &["And I have no reason to take it"]).await?;
                } else if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::ICE_GLOVES.id())? {
                    player.message(cx, Some("Ouch that is too hot to take"))?;
                    player.message(cx, Some("I need something cold to pick it up with"))?;
                    let damage: i32 = fastrsc_java::number::round(
                        ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.15,
                    ) as i32;
                    player.damage(cx, damage)?;
                }
            } else if i.get_id(cx)? == ItemId::BUNCH_OF_KEYS.id() {
                if nn(&i.get_attribute::<bool>(cx, "fromGrip", Some(false))?)? {
                    if (!player.get_cache(cx)?.has_key(cx, Some("grip_keys"))?)
                        && (player.get_quest_stage_quest_interface(cx, self.rc())? >= 1)
                    {
                        player.get_cache(cx)?.store(cx, Some("grip_keys"), true)?;
                    }
                }
                player.get_world(cx)?.unregister_item(cx, Some(i))?;
                give(cx, Some(player), ItemId::BUNCH_OF_KEYS.id(), 1)?;
            }
            Ok(())
        })
    }
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        if i.get_id(cx)? == ItemId::RED_FIREBIRD_FEATHER.id() {
            if (player.get_quest_stage_quest_interface(cx, self.rc())? <= 0)
                || (!player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::ICE_GLOVES.id())?)
            {
                return Ok(true);
            }
        } else if i.get_id(cx)? == ItemId::BUNCH_OF_KEYS.id() {
            return Ok(true);
        }
        return Ok(false);
    }
}
impl TalkNpcTrigger for HerosQuest {
    /// 457, 377
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::ACHETTIES.id(),
                NpcId::GRUBOR.id(),
                NpcId::TROBERT.id(),
                NpcId::GRIP.id(),
                NpcId::GARV.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GARV.id() {
                npcsay(cx, Some(player), Some(n), &["Hello, what do you want?"]).await?;
                if (ShieldOfArrav::is_black_arm_gang(cx, player)?
                    && player.get_cache(cx)?.has_key(cx, Some("hq_impersonate"))?)
                    && (!player.get_cache(cx)?.has_key(cx, Some("garv_door"))?)
                {
                    self.garv_inspect_dialogue(cx, player, Some(n)).await?;
                } else {
                    let opts: i32 = multi(cx, player, Some(n), &["Can I go in there?", "I want for nothing"]).await?;
                    if opts == 0 {
                        npcsay(cx, Some(player), Some(n), &["No in there is private"]).await?;
                    } else if opts == 1 {
                        npcsay(cx, Some(player), Some(n), &["You're one of a very lucky few then"]).await?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::GRIP.id() {
                if player.get_cache(cx)?.has_key(cx, Some("talked_grip"))?
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "So can I guard the treasure room please",
                            "So what do my duties involve?",
                            "Well I'd better sort my new room out",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        self.treasure_room_dialogue(cx, player, n).await?;
                    } else if menu == 1 {
                        self.duties_dialogue(cx, player, n).await?;
                    } else if menu == 2 {
                        npcsay(cx, Some(player), Some(n), &["Yeah I'll give you time to settle in"]).await?;
                    }
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["Hi I am Hartigen", "I've come to take the job as your deputy"])
                    .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Ah good at last, you took you're time getting here",
                        "Now let me see",
                        "Your quarters will be that room nearest the sink",
                        "I'll get your hours of duty sorted in a bit",
                        "Oh and have you got your I.D paper",
                        "Internal security is almost as important as external security for a guard",
                    ],
                )
                .await?;
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ID_PAPER.id(), Some(false))? {
                    say(cx, Some(player), Some(n), &["Oh dear I don't have that with me any more"]).await?;
                } else {
                    player.message(cx, Some("You hand your I.D paper to grip"))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ID_PAPER.id())?))?;
                    player.get_cache(cx)?.store(cx, Some("talked_grip"), true)?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "So can I guard the treasure room please",
                            "So what do my duties involve?",
                            "Well I'd better sort my new room out",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        self.treasure_room_dialogue(cx, player, n).await?;
                    } else if menu == 1 {
                        self.duties_dialogue(cx, player, n).await?;
                    } else if menu == 2 {
                        npcsay(cx, Some(player), Some(n), &["Yeah I'll give you time to settle in"]).await?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::TROBERT.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    return Ok(());
                }
                if player.get_cache(cx)?.has_key(cx, Some("hq_impersonate"))? {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ID_PAPER.id(), None)? {
                        return Ok(());
                    } else {
                        say(cx, Some(player), Some(n), &["I have lost Hartigen's I.D paper"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["That was careless", "He had a spare fortunatley", "Here it is"],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::ID_PAPER.id(), 1)?;
                        npcsay(cx, Some(player), Some(n), &["Be more careful this time"]).await?;
                    }
                    return Ok(());
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Hi, welcome to our Brimhaven headquarters", "I'm Trobert and I'm in charge here"],
                )
                .await?;
                let menu: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["So can you help me get Scarface Pete's candlesticks?", "pleased to meet you"],
                )
                .await?;
                //do not send over
                if menu == 0 {
                    say(cx, Some(player), Some(n), &["So can you help me get Scarface Pete's candlesticks?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well we have made some progress there",
                            "We know one of the keys to Pete's treasure room is carried by Grip the head guard",
                            "So we thought it might be good to get close to the head guard",
                            "Grip was taking on a new deputy called Hartigen",
                            "Hartigen was an Asgarnian black knight",
                            "However he was deserting the black knight fortress and seeking new employment",
                            "We managed to waylay him on the way here",
                            "We now have his i.d paper",
                            "Next we need someone to impersonate the black knight",
                        ],
                    )
                    .await?;
                    let sec_menu: i32 =
                        multi(cx, player, Some(n), &["I volunteer to undertake that mission", "Well good luck then"])
                            .await?;
                    if sec_menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["Well here's the I.d"]).await?;
                        give(cx, Some(player), ItemId::ID_PAPER.id(), 1)?;
                        player.get_cache(cx)?.store(cx, Some("hq_impersonate"), true)?;
                        npcsay(cx, Some(player), Some(n), &["Take that to the guard room at Scarface Pete's mansion"])
                            .await?;
                    }
                } else if menu == 1 {
                    say(cx, Some(player), Some(n), &["Pleased to meet you"]).await?;
                }
            } else if n.get_id(cx)? == NpcId::GRUBOR.id() {
                say(cx, Some(player), Some(n), &["Hi"]).await?;
                npcsay(cx, Some(player), Some(n), &["Hi, I'm a little busy right now"]).await?;
            } else if n.get_id(cx)? == NpcId::ACHETTIES.id() {
                let choices: List<String> = List::new();
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Greetings welcome to the hero's guild",
                                "Only the foremost hero's of the land can enter here",
                            ],
                        )
                        .await?;
                        choices.add("I'm a hero, may I apply to join?".to_string());
                        choices.add("Good for the foremost hero's of the land".to_string());
                        if self.can_buy_cape(cx, player)? {
                            choices.add("Is your cape also only for the foremost hero's of the land?".to_string());
                        }
                        let opt: i32 = multi(cx, player, Some(n), &choices.to_array().to_vec()).await?;
                        if opt == 0 {
                            if ((((player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LOST_CITY)?
                                == (-1))
                                && ((player.get_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV,
                                )? == (-1))
                                    || (player.get_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV,
                                    )? == (-2))))
                                && (player.get_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL,
                                )? == (-1)))
                                && (player
                                    .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)?
                                    == (-1)))
                                && (player.get_config(cx)?.influence_instead_qp(cx)?
                                    || (player.get_quest_points(cx)? >= 55))
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Ok you may begin the tasks for joining the hero's guild",
                                        "You need the feather of an Entrana firebird",
                                        "A master thief armband",
                                        "And a cooked lava eel",
                                    ],
                                )
                                .await?;
                                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                                let opt2: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &[
                                        "Any hints on getting the armband?",
                                        "Any hints on getting the feather?",
                                        "Any hints on getting the eel?",
                                        "I'll start looking for all those things then",
                                    ],
                                )
                                .await?;
                                //do not send over
                                if opt2 == 0 {
                                    say(cx, Some(player), Some(n), &["Any hints on getting the thieves armband?"])
                                        .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["I'm sure you have relevant contacts to find out about that"],
                                    )
                                    .await?;
                                } else if opt2 == 1 {
                                    say(cx, Some(player), Some(n), &["Any hints on getting the feather?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Not really - Entrana firebirds live on Entrana"],
                                    )
                                    .await?;
                                } else if opt2 == 2 {
                                    say(cx, Some(player), Some(n), &["Any hints on getting the eel?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Maybe go and find someone who knows a lot about fishing?"],
                                    )
                                    .await?;
                                }
                            } else {
                                npcsay(cx, Some(player), Some(n), &["You're a hero?, I've never heard of you"]).await?;
                                mes(cx, &["You need to have 55 quest points to file for an application"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["You also need to have completed the following quests"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["The shield of arrav, the lost city"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Merlin's crystal and dragon slayer\""])?;
                                delay(cx, 3).await?;
                            }
                        } else if self.can_buy_cape(cx, player)? && (opt == 2) {
                            self.skillcape(cx, player, n).await?;
                        }
                    }
                    1 | 2 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Greetings welcome to the hero's guild", "How goes thy quest?"],
                        )
                        .await?;
                        if (player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::MASTER_THIEF_ARMBAND.id(),
                            Some(false),
                        )? && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::LAVA_EEL.id(),
                            Some(false),
                        )?) && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::RED_FIREBIRD_FEATHER.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["I have all the things needed"]).await?;
                            // The armband, the eel or the feather may be gone by the end of the line, a deliberate deviation (design §2, U182).
                            if ((!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::MASTER_THIEF_ARMBAND.id(),
                                Some(false),
                            )?) || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::LAVA_EEL.id(),
                                Some(false),
                            )?)) || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::RED_FIREBIRD_FEATHER.id(),
                                Some(false),
                            )?) {
                                return Ok(());
                            }
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::MASTER_THIEF_ARMBAND.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::LAVA_EEL.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::RED_FIREBIRD_FEATHER.id())?))?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)
                                .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["It's tough, I've not done it yet"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Remember you need the feather of an Entrana firebird",
                                    "A master thief armband",
                                    "And a cooked lava eel",
                                ],
                            )
                            .await?;
                            choices.add("Any hints on getting the armband?".to_string());
                            choices.add("Any hints on getting the feather?".to_string());
                            choices.add("Any hints on getting the eel?".to_string());
                            let cape_dialog: String = "Any hints on getting a cape like yours?".to_string();
                            if self.can_buy_cape(cx, player)? {
                                choices.add(cape_dialog.clone());
                            }
                            choices.add("I'll start looking for all those things then".to_string());
                            let opt2: i32 =
                                multi_player_npc_bool_strs(cx, player, Some(n), false, &choices.to_array().to_vec())
                                    .await?; //do not send over
                            if opt2 == 0 {
                                say(cx, Some(player), Some(n), &["Any hints on getting the thieves armband?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["I'm sure you have relevant contacts to find out about that"],
                                )
                                .await?;
                            } else if opt2 == 1 {
                                say(cx, Some(player), Some(n), &["Any hints on getting the feather?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Not really - Entrana firebirds live on Entrana"])
                                    .await?;
                            } else if opt2 == 2 {
                                say(cx, Some(player), Some(n), &["Any hints on getting the eel?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Maybe go and find someone who knows a lot about fishing?"],
                                )
                                .await?;
                            } else if self.can_buy_cape(cx, player)?
                                && fastrsc_java::string::equals_ignore_case(&choices.get(opt2)?, &cape_dialog)
                            {
                                say(cx, Some(player), Some(n), &[Some(cape_dialog.clone())]).await?;
                                self.skillcape(cx, player, n).await?;
                            }
                        }
                    }
                    -1 => {
                        if (nn(&config(cx)?)?.want_combat_odyssey(cx)?
                            && (CombatOdyssey::get_current_tier(cx, player)? == 8))
                            && CombatOdyssey::is_tier_completed(cx, player)?
                        {
                            if CombatOdyssey::biggum_missing(cx).await? {
                                return Ok(());
                            }
                            let new_tier: i32 = 9;
                            CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                            say(cx, Some(player), Some(n), &["Sigbert sent me here for Radimus' quest"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Yes he asked me to give you this"]).await?;
                            CombatOdyssey::give_rewards(cx, player, n).await?;
                            npcsay(cx, Some(player), Some(n), &["For me you have to kill the following"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                                    .get_tasks_and_counts(cx)?
                                    .to_vec(),
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["If you manage to do that then go speak to Radimus himself"],
                            )
                            .await?;
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(n), &["Greetings welcome to the hero's guild"]).await?;
                        if self.can_buy_cape(cx, player)? {
                            if multi(cx, player, Some(n), &["Could I get a heroic cape like yours?", "Thank you"])
                                .await?
                                == 0
                            {
                                self.skillcape(cx, player, n).await?;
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
impl UseBoundTrigger for HerosQuest {
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 80) || (obj.get_id(cx)? == 81));
    }
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 80 {
                if item.get_catalog_id(cx)? == ItemId::MISCELLANEOUS_KEY.id() {
                    thinkbubble(cx, Some(item))?;
                    player.message(cx, Some("You unlock the door"))?;
                    player.message(cx, Some("You go through the door"))?;
                    do_door(cx, obj, player)?;
                }
            } else if obj.get_id(cx)? == 81 {
                if item.get_catalog_id(cx)? == ItemId::BUNCH_OF_KEYS.id() {
                    player.message(cx, Some("You open the door"))?;
                    player.message(cx, Some("You go through the door"))?;
                    do_door(cx, obj, player)?;
                }
            }
            Ok(())
        })
    }
}
pub struct HerosQuestAnon1 {
    outer: Rc<HerosQuest>,
    grip: Option<Npc>,
}
impl SingleEventHooks for HerosQuestAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        nn(&self.grip)?.teleport(cx, 463, 676)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.HerosQuest$1"
    }
}
pub struct HerosQuestAnon2 {
    outer: Rc<HerosQuest>,
    grip: Option<Npc>,
}
impl SingleEventHooks for HerosQuestAnon2 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        if self.grip.is_some() && (nn(&self.grip)?.get_y(cx)? <= 675) {
            nn(&self.grip)?.teleport(cx, 463, 677)?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.HerosQuest$2"
    }
}
