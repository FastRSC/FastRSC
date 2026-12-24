// Translated from fastrsc/content/plugins/authentic/quests/members/WitchesHouse.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delnpc;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::do_gate_player_game_object;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct WitchesHouse {
    me: Weak<WitchesHouse>,
}
impl WitchesHouse {
    pub const WITCHES_HOUSE_CUPBOARD_OPEN: i32 = 259;
    pub const WITCHES_HOUSE_CUPBOARD_CLOSED: i32 = 258;
    //considerations: sq/kite shields, med/large helms, plate-bodies/plate-tops/chains, legs/skirts
    pub const METAL_ARMOURS: &'static [i32] = &[
        ItemId::BRONZE_PLATE_MAIL_BODY.id(),
        ItemId::IRON_PLATE_MAIL_BODY.id(),
        ItemId::STEEL_PLATE_MAIL_BODY.id(),
        ItemId::MITHRIL_PLATE_MAIL_BODY.id(),
        ItemId::ADAMANTITE_PLATE_MAIL_BODY.id(),
        ItemId::BLACK_PLATE_MAIL_BODY.id(),
        ItemId::RUNE_PLATE_MAIL_BODY.id(),
        ItemId::BRONZE_PLATE_MAIL_TOP.id(),
        ItemId::IRON_PLATE_MAIL_TOP.id(),
        ItemId::STEEL_PLATE_MAIL_TOP.id(),
        ItemId::MITHRIL_PLATE_MAIL_TOP.id(),
        ItemId::ADAMANTITE_PLATE_MAIL_TOP.id(),
        ItemId::BLACK_PLATE_MAIL_TOP.id(),
        ItemId::RUNE_PLATE_MAIL_TOP.id(),
        ItemId::BRONZE_CHAIN_MAIL_BODY.id(),
        ItemId::IRON_CHAIN_MAIL_BODY.id(),
        ItemId::STEEL_CHAIN_MAIL_BODY.id(),
        ItemId::MITHRIL_CHAIN_MAIL_BODY.id(),
        ItemId::ADAMANTITE_CHAIN_MAIL_BODY.id(),
        ItemId::BLACK_CHAIN_MAIL_BODY.id(),
        ItemId::RUNE_CHAIN_MAIL_BODY.id(),
        ItemId::DRAGON_SCALE_MAIL.id(),
        ItemId::BRONZE_CHAIN_MAIL_LEGS.id(),
        ItemId::IRON_CHAIN_MAIL_LEGS.id(),
        ItemId::STEEL_CHAIN_MAIL_LEGS.id(),
        ItemId::MITHRIL_CHAIN_MAIL_LEGS.id(),
        ItemId::ADAMANTITE_CHAIN_MAIL_LEGS.id(),
        ItemId::BLACK_CHAIN_MAIL_LEGS.id(),
        ItemId::RUNE_CHAIN_MAIL_LEGS.id(),
        ItemId::BRONZE_PLATE_MAIL_LEGS.id(),
        ItemId::IRON_PLATE_MAIL_LEGS.id(),
        ItemId::STEEL_PLATE_MAIL_LEGS.id(),
        ItemId::MITHRIL_PLATE_MAIL_LEGS.id(),
        ItemId::ADAMANTITE_PLATE_MAIL_LEGS.id(),
        ItemId::BLACK_PLATE_MAIL_LEGS.id(),
        ItemId::RUNE_PLATE_MAIL_LEGS.id(),
        ItemId::BRONZE_PLATED_SKIRT.id(),
        ItemId::IRON_PLATED_SKIRT.id(),
        ItemId::STEEL_PLATED_SKIRT.id(),
        ItemId::MITHRIL_PLATED_SKIRT.id(),
        ItemId::ADAMANTITE_PLATED_SKIRT.id(),
        ItemId::BLACK_PLATED_SKIRT.id(),
        ItemId::RUNE_SKIRT.id(),
        ItemId::MEDIUM_BRONZE_HELMET.id(),
        ItemId::MEDIUM_IRON_HELMET.id(),
        ItemId::MEDIUM_STEEL_HELMET.id(),
        ItemId::MEDIUM_MITHRIL_HELMET.id(),
        ItemId::MEDIUM_ADAMANTITE_HELMET.id(),
        ItemId::MEDIUM_BLACK_HELMET.id(),
        ItemId::MEDIUM_RUNE_HELMET.id(),
        ItemId::DRAGON_MEDIUM_HELMET.id(),
        ItemId::LARGE_BRONZE_HELMET.id(),
        ItemId::LARGE_IRON_HELMET.id(),
        ItemId::LARGE_STEEL_HELMET.id(),
        ItemId::LARGE_MITHRIL_HELMET.id(),
        ItemId::LARGE_ADAMANTITE_HELMET.id(),
        ItemId::LARGE_BLACK_HELMET.id(),
        ItemId::LARGE_RUNE_HELMET.id(),
        ItemId::BRONZE_SQUARE_SHIELD.id(),
        ItemId::IRON_SQUARE_SHIELD.id(),
        ItemId::STEEL_SQUARE_SHIELD.id(),
        ItemId::MITHRIL_SQUARE_SHIELD.id(),
        ItemId::ADAMANTITE_SQUARE_SHIELD.id(),
        ItemId::BLACK_SQUARE_SHIELD.id(),
        ItemId::RUNE_SQUARE_SHIELD.id(),
        ItemId::DRAGON_SQUARE_SHIELD.id(),
        ItemId::BRONZE_KITE_SHIELD.id(),
        ItemId::IRON_KITE_SHIELD.id(),
        ItemId::STEEL_KITE_SHIELD.id(),
        ItemId::MITHRIL_KITE_SHIELD.id(),
        ItemId::ADAMANTITE_KITE_SHIELD.id(),
        ItemId::BLACK_KITE_SHIELD.id(),
        ItemId::RUNE_KITE_SHIELD.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<WitchesHouse>> {
        Ok(Rc::new_cyclic(|me| WitchesHouse { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WitchesHouse> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn npc_message(&self, cx: &Cx, id: i32) -> Result<String> {
        if id == NpcId::SHAPESHIFTER_SPIDER.id() {
            return Ok("spider".to_string());
        } else if id == NpcId::SHAPESHIFTER_BEAR.id() {
            return Ok("bear".to_string());
        } else if id == NpcId::SHAPESHIFTER_WOLF.id() {
            return Ok("wolf".to_string());
        }
        return Ok("".to_string());
    }
    pub fn weaken_player(&self, cx: &Cx, player: Player) -> Result<()> {
        player.message(cx, Some("The shapeshifter glares at you"))?;
        //delay of about 2 ticks
        player.message(cx, Some("You feel slightly weakened"))?;
        let stats: Arr<i32> =
            arr![skill::attack(cx)?.id(cx)?, skill::defense(cx)?.id(cx)?, skill::strength(cx)?.id(cx)?,];
        let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
        for affected_stat in stats.to_vec() {
            /* How much to lower the stat */
            let lower_by: i32 =
                (((player.get_skills(cx)?.get_max_stat(cx, affected_stat)? - 4) as f64) / 15.0).ceil() as i32;
            /* New current level */
            let new_stat: i32 = 0.max(player.get_skills(cx)?.get_level(cx, affected_stat)? - lower_by);
            player.get_skills(cx)?.set_level_i32_i32_bool(cx, affected_stat, new_stat, send_update)?;
        }
        if !send_update {
            player.get_skills(cx)?.send_update_all(cx)?;
        }
        Ok(())
    }
    pub fn wearing_insulating_gloves(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::LEATHER_GLOVES.id())?
            || player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::ICE_GLOVES.id())?);
    }
    pub fn wearing_metal_armour(&self, cx: &Cx, player: Player) -> Result<bool> {
        if self.wearing_insulating_gloves(cx, player)? {
            return Ok(false);
        }
        let mut is_wearing_metal: bool = false;
        for item_id in Arr::of(WitchesHouse::METAL_ARMOURS).to_vec() {
            is_wearing_metal =
                is_wearing_metal | player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, item_id)?;
            if is_wearing_metal {
                break;
            }
        }
        return Ok(is_wearing_metal);
    }
}
impl QuestInterface for WitchesHouse {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::WITCHS_HOUSE);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Witch's house (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.witchs_house.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the Witches house quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.witchs_house.get().reward(cx)?;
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
            player.get_cache(cx)?.remove(cx, Some("witch_gone"))?;
            player.get_cache(cx)?.remove(cx, Some("shapeshifter"))?;
            player.get_cache(cx)?.remove(cx, Some("found_magnet"))?;
            Ok(())
        })
    }
}
impl AttackNpcTrigger for WitchesHouse {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (affectedmob.get_id(cx)? == NpcId::SHAPESHIFTER_HUMAN.id())
                && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
            {
                player.message(cx, Some("I have already done that quest"))?;
            }
            Ok(())
        })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if (n.get_id(cx)? == NpcId::SHAPESHIFTER_HUMAN.id())
            && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
impl DropObjTrigger for WitchesHouse {
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::CHEESE.id())
            && nn(&player.get_location(cx)?)?.in_bounds(cx, 356, 357, 494, 496)?);
    }
    // room inbounds : MIN X: 356 MAX X: 357 MIN Y: 494 MAX Y: 496
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::CHEESE.id())
                && nn(&player.get_location(cx)?)?.in_bounds(cx, 356, 357, 494, 496)?
            {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    say(cx, Some(player), None, &["I would rather eat it to be honest"]).await?;
                    return Ok(());
                }
                // The cheese may be gone by the plugin's first run, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHEESE.id())?))? == ((-1) as i64)
                {
                    return Ok(());
                }
                mes(cx, &["A rat appears from a hole and eats the cheese"])?;
                delay(cx, 3).await?;
                //if there's already a rat, it despawns them in 19 secs
                let old_rat: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::RAT_WITCHES_HOUSE.id(), 5)?;
                if old_rat.is_some() {
                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                        cx,
                        Some(
                            SingleEvent::new_with(
                                cx,
                                player.get_world(cx)?,
                                None,
                                nn(&config(cx)?)?.game_tick(cx)? * 30,
                                "Witches House Rat Delay",
                                Rc::new(WitchesHouseAnon1 { outer: self.rc(), old_rat: old_rat.clone() }),
                            )?
                            .into(),
                        ),
                    )?;
                }
                addnpc_world_i32_i32_i32(cx, player.get_world(cx)?, NpcId::RAT_WITCHES_HOUSE.id(), 356, 494)?;
            }
            Ok(())
        })
    }
}
impl KillNpcTrigger for WitchesHouse {
    fn block_kill_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::SHAPESHIFTER_HUMAN.id(),
                NpcId::SHAPESHIFTER_SPIDER.id(),
                NpcId::SHAPESHIFTER_BEAR.id(),
                NpcId::SHAPESHIFTER_WOLF.id(),
            ]),
            npc.get_id(cx)?,
        )?);
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npc.reset_combat_event(cx)?;
            if npc.get_id(cx)? >= NpcId::SHAPESHIFTER_WOLF.id() {
                player.message(cx, Some("You finally kill the shapeshifter once and for all"))?;
                if !player.get_cache(cx)?.has_key(cx, Some("shapeshifter"))? {
                    player.get_cache(cx)?.store(cx, Some("shapeshifter"), true)?;
                }
                return Ok(());
            }
            let next_shape: Option<Npc> =
                addnpc(cx, player.get_world(cx)?, npc.get_id(cx)? + 1, npc.get_x(cx)?, npc.get_y(cx)?, 300000)?;
            player.message(
                cx,
                Some(&format!("The shapeshifer turns into a {}!", self.npc_message(cx, nn(&next_shape)?.get_id(cx)?)?)),
            )?;
            nn(&next_shape)?.start_combat(cx, Some(player.into()))?;
            Ok(())
        })
    }
}
impl OpBoundTrigger for WitchesHouse {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(((((obj.get_id(cx)? == 69) || ((obj.get_id(cx)? == 70) && (obj.get_x(cx)? == 358)))
            || ((obj.get_id(cx)? == 71) && (obj.get_y(cx)? == 495)))
            || ((obj.get_id(cx)? == 73) && (obj.get_x(cx)? == 351)))
            || ((obj.get_id(cx)? == 72) && (obj.get_x(cx)? == 356)));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 69 {
                player.message(cx, Some("The door is locked"))?;
            } else if (obj.get_id(cx)? == 70) && (obj.get_x(cx)? == 358) {
                do_door(cx, obj, player)?;
            } else if (obj.get_id(cx)? == 71) && (obj.get_y(cx)? == 495) {
                if player.get_cache(cx)?.has_key(cx, Some("witch_spawned"))?
                    && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 2)
                {
                    // inside house for some reason
                    if player.get_x(cx)? > 355 {
                        do_door(cx, obj, player)?;
                    } else {
                        let witch: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::NORA_T_HAG.id(), 5)?;
                        if witch.is_some() {
                            nn(&witch)?.teleport(cx, 355, 494)?;
                            npcsay(cx, Some(player), witch, &["Oi what are you doing in my garden?"]).await?;
                            npcsay(cx, Some(player), witch, &["Get out you pesky intruder"]).await?;
                            mes(cx, &["Nora begins to cast a spell"])?;
                            delay(cx, 3).await?;
                            player.teleport_i32_i32_bool(cx, 347, 616, true)?;
                            delnpc(cx, witch, false)?;
                            player.get_cache(cx)?.remove(cx, Some("witch_spawned"))?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                            player.get_cache(cx)?.remove(cx, Some("found_magnet"))?;
                        } else {
                            do_door(cx, obj, player)?;
                            player.get_cache(cx)?.remove(cx, Some("witch_spawned"))?;
                        }
                    }
                    return Ok(());
                }
                if ((player.get_quest_stage_quest_interface(cx, self.rc())? > 1)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1)))
                    || (player.get_x(cx)? == 355)
                {
                    do_door(cx, obj, player)?;
                } else {
                    player.message(cx, Some("The door won't open"))?;
                }
            } else if (obj.get_id(cx)? == 73) && (obj.get_x(cx)? == 351) {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 3)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    do_door(cx, obj, player)?;
                    return Ok(());
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? < 2 {
                    mes(cx, &["The shed door is locked"])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
                let witch: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::NORA_T_HAG.id(), 10)?;
                // first time or witch went away
                if (!player.get_cache(cx)?.has_key(cx, Some("witch_spawned"))?) || witch.is_none() {
                    mes(cx, &["As you reach out to open the door you hear footsteps inside the house"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The footsteps approach the back door"])?;
                    delay(cx, 3).await?;
                    addnpc(cx, player.get_world(cx)?, NpcId::NORA_T_HAG.id(), 356, 495, 60000)?;
                    if !player.get_cache(cx)?.has_key(cx, Some("witch_spawned"))? {
                        player.get_cache(cx)?.store(cx, Some("witch_spawned"), true)?;
                    }
                } else {
                    mes(cx, &["The shed door is locked"])?;
                    delay(cx, 3).await?;
                    nn(&witch)?.teleport(cx, 355, 494)?;
                    npcsay(cx, Some(player), witch, &["Oi what are you doing in my garden?"]).await?;
                    npcsay(cx, Some(player), witch, &["Get out you pesky intruder"]).await?;
                    mes(cx, &["Nora begins to cast a spell"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 347, 616, true)?;
                    delnpc(cx, witch, false)?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                    player.get_cache(cx)?.remove(cx, Some("found_magnet"))?;
                }
            } else if (obj.get_id(cx)? == 72) && (obj.get_x(cx)? == 356) {
                let from_garden: bool = player.get_x(cx)? <= 355;
                do_door(cx, obj, player)?;
                let witch: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::NORA_T_HAG.id(), 5)?;
                if (from_garden && player.get_cache(cx)?.has_key(cx, Some("witch_spawned"))?) && witch.is_some() {
                    //witch.setBusy(true);
                    delay(cx, 3).await?;
                    player.message(cx, Some("Through a crack in the door, you see a witch enter the garden"))?;
                    nn(&witch)?.teleport(cx, 353, 492)?;
                    delay(cx, 4).await?;
                    nn(&witch)?.teleport(cx, 351, 491)?;
                    player.message(cx, Some("The witch disappears into the shed"))?;
                    npcsay(
                        cx,
                        Some(player),
                        witch,
                        &[
                            "How are you tonight my pretty?",
                            "Would you like some food?",
                            "Just wait there while I get some",
                        ],
                    )
                    .await?;
                    nn(&witch)?.teleport(cx, 353, 492)?;
                    nn(&witch)?.set_location_point_bool(cx, Some(point::location(cx, 353, 492)?), true)?;
                    mes(cx, &["The witch passes  back through the garden again"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Leaving the shed door unlocked"])?;
                    delay(cx, 3).await?;
                    delnpc(cx, witch, false)?;
                    player.get_cache(cx)?.remove(cx, Some("witch_spawned"))?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for WitchesHouse {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 255) || ((obj.get_id(cx)? == 256) && (obj.get_x(cx)? == 363)))
            || (((obj.get_id(cx)? == WitchesHouse::WITCHES_HOUSE_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == WitchesHouse::WITCHES_HOUSE_CUPBOARD_CLOSED))
                && (obj.get_y(cx)? == 3328)));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 255 {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FRONT_DOOR_KEY.id(), Some(false))? {
                    player.message(cx, Some("You find a key under the mat"))?;
                    give(cx, Some(player), ItemId::FRONT_DOOR_KEY.id(), 1)?;
                } else {
                    player.message(cx, Some("You find nothing interesting"))?;
                }
            } else if (obj.get_id(cx)? == 256) && (obj.get_x(cx)? == 363) {
                let mut should_shock: bool = false;
                if self.wearing_metal_armour(cx, player)? {
                    player.message(cx, Some("As your metal armour touches the gate you feel a shock"))?;
                    should_shock = true;
                } else if !self.wearing_insulating_gloves(cx, player)? {
                    player.message(cx, Some("As your bare hands touch the gate you feel a shock"))?;
                    should_shock = true;
                }
                if should_shock {
                    let mut damage: i32 = 0;
                    if player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? < 20 {
                        damage = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 9)? + 1;
                    } else {
                        damage = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 14)? + 1;
                    }
                    player.damage(cx, damage)?;
                } else {
                    do_gate_player_game_object(cx, player, obj).await?;
                }
            } else if ((obj.get_id(cx)? == WitchesHouse::WITCHES_HOUSE_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == WitchesHouse::WITCHES_HOUSE_CUPBOARD_CLOSED))
                && (obj.get_y(cx)? == 3328)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, WitchesHouse::WITCHES_HOUSE_CUPBOARD_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, WitchesHouse::WITCHES_HOUSE_CUPBOARD_CLOSED)?;
                } else {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAGNET.id(), Some(false))? {
                        player.message(cx, Some("You find a magnet in the cupboard"))?;
                        give(cx, Some(player), ItemId::MAGNET.id(), 1)?;
                        if player.get_quest_stage_quest_interface(cx, self.rc())? > 0 {
                            player.get_cache(cx)?.store(cx, Some("found_magnet"), true)?;
                        }
                    } else {
                        player.message(cx, Some("You search the cupboard, but find nothing"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for WitchesHouse {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        if ((i.get_id(cx)? == ItemId::BALL.id()) && (i.get_x(cx)? == 351)) && (i.get_y(cx)? == 491) {
            if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1) {
                return Ok(true);
            }
            if !player.get_cache(cx)?.has_key(cx, Some("shapeshifter"))? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !player.get_cache(cx)?.has_key(cx, Some("shapeshifter"))? {
                let shapeshifter: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SHAPESHIFTER_HUMAN.id(), 20)?;
                if shapeshifter.is_some() {
                    nn(&shapeshifter)?.start_combat(cx, Some(player.into()))?;
                    if data_conversions::random(cx, 0, 3)? == 0 {
                        self.weaken_player(cx, player)?;
                    }
                }
            } else if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1) {
                say(cx, Some(player), None, &["I'd better not take it, its not mine"]).await?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for WitchesHouse {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BOY.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::BOY.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["Hello young man"]).await?;
                        mes(cx, &["The boy sobs"])?;
                        delay(cx, 3).await?;
                        let first: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["What's the matter?", "Well if you're not going to answer, I'll go"],
                        )
                        .await?;
                        if first == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I've kicked my ball over that wall, into that garden",
                                    "The old lady who lives there is scary",
                                    "She's locked the ball in her wooden shed",
                                    "Can you get my ball back for me please",
                                ],
                            )
                            .await?;
                            let second: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Ok, I'll see what I can do", "Get it back yourself"],
                            )
                            .await?;
                            //do not send over
                            if second == 0 {
                                say(cx, Some(player), Some(n), &["Ok I'll see what I can do"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Thankyou"]).await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                            } else if second == 1 {
                                // NOTHING
                                say(cx, Some(player), Some(n), &["Get it back yourself"]).await?;
                            }
                        } else if first == 1 {
                            mes(cx, &["The boy sniffs slightly"])?;
                            delay(cx, 3).await?;
                        }
                    }
                    1 | 2 | 3 => {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BALL.id(), Some(false))? {
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["Hi I have got your ball back", "It was harder than I thought it would be"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["Thankyou very much"]).await?;
                            // The ball may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BALL.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WITCHS_HOUSE)?
                                == 3
                            {
                                player
                                    .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::WITCHS_HOUSE)
                                    .await?;
                            }
                        } else {
                            npcsay(cx, Some(player), Some(n), &["Have you got my ball back yet?"]).await?;
                            say(cx, Some(player), Some(n), &["Not yet"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Well it's in the shed in that garden"]).await?;
                        }
                    }
                    -1 => {
                        npcsay(cx, Some(player), Some(n), &["Thankyou for getting my ball back"]).await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for WitchesHouse {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(
            (item.get_catalog_id(cx)? == ItemId::MAGNET.id()) && (npc.get_id(cx)? == NpcId::RAT_WITCHES_HOUSE.id())
        );
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::MAGNET.id()) && (npc.get_id(cx)? == NpcId::RAT_WITCHES_HOUSE.id()) {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    return Ok(());
                }
                if !player.get_cache(cx)?.has_key(cx, Some("found_magnet"))? {
                    player.message(cx, Some("You need to get the magnet yourself to do this quest"))?;
                } else {
                    player.message(cx, Some("You put the magnet on the rat"))?;
                    //Npc rat = ifnearvisnpc(player, NpcId.RAT_WITCHES_HOUSE.id(), 2);
                    delnpc(cx, Some(npc), false)?;
                    mes(cx, &["The rat runs back into his hole"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You hear a click and whirr"])?;
                    delay(cx, 3).await?;
                    // The magnet may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MAGNET.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                }
            }
            Ok(())
        })
    }
}
pub struct WitchesHouseAnon1 {
    outer: Rc<WitchesHouse>,
    old_rat: Option<Npc>,
}
impl SingleEventHooks for WitchesHouseAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        nn(&self.old_rat)?.remove(cx)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.WitchesHouse$1"
    }
}
/*
 * INFORMATION Rat appears on coords: 356, 494 Dropping cheese in the whole
 * room and rat appears on the same coord Rat is never removed until you
 * use magnet room inbounds : MIN X: 356 MAX X: 357 MIN Y: 494 MAX Y: 496
 */
//plate bodies
//plate tops
//chain bodies
//chain legs
//plate legs
//plate skirts
//medium helmets
//large helmets
//square shields
//kite shields
