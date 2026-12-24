// Translated from fastrsc/content/plugins/authentic/quests/members/DwarfCannon.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::at_quest_stages;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::misc::cannon::Cannon;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct DwarfCannon {
    me: Weak<DwarfCannon>,
    pub shop: Field<Shop>,
}
impl DwarfCannon {
    pub fn new(cx: &Cx) -> Result<Rc<DwarfCannon>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            3000,
            100,
            70,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::DWARF_CANNON_BASE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::DWARF_CANNON_STAND.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::DWARF_CANNON_BARRELS.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::DWARF_CANNON_FURNACE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::INSTRUCTION_MANUAL.id(), 7)?,
                Item::new_i32_i32(cx, ItemId::CANNON_AMMO_MOULD.id(), 7)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| DwarfCannon { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DwarfCannon> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn rail(&self, cx: &Cx, player: Player, obj: GameObject) -> Result<()> {
        mes(cx, &["you search the railing"])?;
        delay(cx, 3).await?;
        mes(cx, &["one railing is broken and needs to be replaced"])?;
        delay(cx, 3).await?;
        let rail_menu: i32 = multi_player_strs(cx, player, &["try to replace railing", "leave it be"]).await?;
        if rail_menu == 0 {
            if self.fail_to_replace(cx)? {
                mes(cx, &["you attempt to replace the missing railing"])?;
                delay(cx, 3).await?;
                mes(cx, &["but you fail and cut yourself trying"])?;
                delay(cx, 3).await?;
                player.damage(cx, data_conversions::random(cx, 2, 3)?)?;
            } else {
                mes(cx, &["you attempt to replace the missing railing"])?;
                delay(cx, 3).await?;
                mes(cx, &["you replace the railing with no problems"])?;
                delay(cx, 3).await?;
                // The railing is never checked, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAILING_DWARF_CANNON.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                if obj.get_id(cx)? == 181 {
                    player.get_cache(cx)?.store(cx, Some("railone"), true)?;
                } else if obj.get_id(cx)? == 182 {
                    player.get_cache(cx)?.store(cx, Some("railtwo"), true)?;
                } else if obj.get_id(cx)? == 183 {
                    player.get_cache(cx)?.store(cx, Some("railthree"), true)?;
                } else if obj.get_id(cx)? == 184 {
                    player.get_cache(cx)?.store(cx, Some("railfour"), true)?;
                } else if obj.get_id(cx)? == 185 {
                    player.get_cache(cx)?.store(cx, Some("railfive"), true)?;
                } else if obj.get_id(cx)? == 186 {
                    player.get_cache(cx)?.store(cx, Some("railsix"), true)?;
                }
            }
        } else if rail_menu == 1 {
            // NOTHING
        }
        Ok(())
    }
    pub fn fail_to_replace(&self, cx: &Cx) -> Result<bool> {
        return Ok(data_conversions::random(cx, 0, 100)? > 75);
    }
    pub fn fail_to_multi_cannon(&self, cx: &Cx) -> Result<bool> {
        return Ok(data_conversions::random(cx, 0, 100)? > 60);
    }
}
impl AbstractShop for DwarfCannon {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl QuestInterface for DwarfCannon {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::DWARF_CANNON);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Dwarf Cannon (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.dwarf_cannon.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.dwarf_cannon.get().reward(cx)?;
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
            mes(cx, &["well done"])?;
            delay(cx, 3).await?;
            mes(cx, &["you have completed the dwarf cannon quest"])?;
            delay(cx, 3).await?;
            Ok(())
        })
    }
}
impl OpBoundTrigger for DwarfCannon {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((((((((obj.get_id(cx)? == 181) || (obj.get_id(cx)? == 182)) || (obj.get_id(cx)? == 183))
            || (obj.get_id(cx)? == 184))
            || (obj.get_id(cx)? == 185))
            || (obj.get_id(cx)? == 186))
            || (obj.get_id(cx)? == 194))
            || ((obj.get_id(cx)? == 197) && (obj.get_x(cx)? == 278)));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 193 {
                mes(cx, &["you search the railing"])?;
                delay(cx, 3).await?;
                mes(cx, &["but find nothing of interest"])?;
                delay(cx, 3).await?;
            } else if (obj.get_id(cx)? == 181) && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 1) {
                if player.get_cache(cx)?.has_key(cx, Some("railone"))? {
                    player.message(cx, Some("you have already fixed this railing"))?;
                    return Ok(());
                }
                self.rail(cx, player, obj).await?;
            } else if (obj.get_id(cx)? == 182) && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 1) {
                if player.get_cache(cx)?.has_key(cx, Some("railtwo"))? {
                    player.message(cx, Some("you have already fixed this railing"))?;
                    return Ok(());
                }
                self.rail(cx, player, obj).await?;
            } else if (obj.get_id(cx)? == 183) && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 1) {
                if player.get_cache(cx)?.has_key(cx, Some("railthree"))? {
                    player.message(cx, Some("you have already fixed this railing"))?;
                    return Ok(());
                }
                self.rail(cx, player, obj).await?;
            } else if (obj.get_id(cx)? == 184) && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 1) {
                if player.get_cache(cx)?.has_key(cx, Some("railfour"))? {
                    player.message(cx, Some("you have already fixed this railing"))?;
                    return Ok(());
                }
                self.rail(cx, player, obj).await?;
            } else if (obj.get_id(cx)? == 185) && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 1) {
                if player.get_cache(cx)?.has_key(cx, Some("railfive"))? {
                    player.message(cx, Some("you have already fixed this railing"))?;
                    return Ok(());
                }
                self.rail(cx, player, obj).await?;
            } else if (obj.get_id(cx)? == 186) && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 1) {
                if player.get_cache(cx)?.has_key(cx, Some("railsix"))? {
                    player.message(cx, Some("you have already fixed this railing"))?;
                    return Ok(());
                }
                self.rail(cx, player, obj).await?;
            } else if obj.get_id(cx)? == 194 {
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 4 {
                    do_door(cx, obj, player)?;
                } else {
                    player.message(cx, Some("the door is locked"))?;
                }
            } else if (obj.get_id(cx)? == 197) && (obj.get_x(cx)? == 278) {
                if at_quest_stages(cx, player, self.get_quest_id(cx)?, &[5, 6, -1])? {
                    player.message(cx, Some("you go through the door"))?;
                    do_door(cx, obj, player)?;
                } else {
                    player.message(cx, Some("the door is locked"))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for DwarfCannon {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((((((obj.get_id(cx)? == 982) && (obj.get_y(cx)? == 523))
            || ((obj.get_id(cx)? == 981) || (obj.get_id(cx)? == 985)))
            || (obj.get_id(cx)? == 994))
            || (obj.get_id(cx)? == 983))
            || (obj.get_id(cx)? == 986))
            || (obj.get_id(cx)? == 987));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 981 {
                player.message(cx, Some("you climb up the ladder"))?;
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                    player.message(cx, Some("but the trap door will not open"))?;
                    return Ok(());
                }
                player.teleport_i32_i32_bool(cx, 616, 1435, false)?;
            } else if obj.get_id(cx)? == 985 {
                player.message(cx, Some("you climb down the ladder"))?;
                player.teleport_i32_i32_bool(cx, 616, 493, false)?;
            } else if (obj.get_id(cx)? == 982) && (obj.get_y(cx)? == 523) {
                mes(cx, &["you cautiously enter the cave"])?;
                delay(cx, 3).await?;
                player.teleport_i32_i32_bool(cx, 578, 3356, false)?;
            } else if obj.get_id(cx)? == 983 {
                mes(cx, &["you climb the mudpile"])?;
                delay(cx, 3).await?;
                player.teleport_i32_i32_bool(cx, 578, 521, false)?;
            } else if obj.get_id(cx)? == 986 {
                mes(cx, &["you search the crate"])?;
                delay(cx, 3).await?;
                mes(cx, &["but it's empty"])?;
                delay(cx, 3).await?;
            } else if obj.get_id(cx)? == 987 {
                // only allow at quest stage and before being rescued
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 3)
                    && (!player.get_cache(cx)?.has_key(cx, Some("savedlollk"))?)
                {
                    mes(cx, &["you search the crate"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["inside you see a dwarf child tied up"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you untie the child"])?;
                    delay(cx, 3).await?;
                    let lollk: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::LOLLK.id(),
                        619,
                        3314,
                        TimeUnit::SECONDS.to_millis(cx, 60)? as i32,
                    )?;
                    npcsay(
                        cx,
                        Some(player),
                        lollk,
                        &["thank the heavens, you saved me", "i thought i'd be goblin lunch for sure"],
                    )
                    .await?;
                    say(cx, Some(player), lollk, &["are you ok?"]).await?;
                    npcsay(cx, Some(player), lollk, &["i think so, i'd better run of home"]).await?;
                    say(cx, Some(player), lollk, &["that's right , you get going, i'll catch up"]).await?;
                    npcsay(cx, Some(player), lollk, &["thanks again brave adventurer"]).await?;
                    mes(cx, &["the dwarf child runs off into the caverns"])?;
                    delay(cx, 3).await?;
                    player.get_cache(cx)?.store(cx, Some("savedlollk"), true)?;
                    nn(&lollk)?.remove(cx)?;
                } else {
                    mes(cx, &["you search the crate"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["but it's empty"])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == 994 {
                if player.get_cache(cx)?.has_key(cx, Some("cannon_complete"))? {
                    player.message(cx, Some("It's a strange dwarf contraption"))?;
                    return Ok(());
                }
                player.message(cx, Some("you inspect the multi cannon"))?;
                if ((player.get_cache(cx)?.has_key(cx, Some("pipe"))?
                    && player.get_cache(cx)?.has_key(cx, Some("barrel"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("axle"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("shaft"))?
                {
                    player.message(cx, Some("the cannon seems to be in complete working order"))?;
                    mes(cx, &["lawgof will be pleased"])?;
                    delay(cx, 3).await?;
                    player.get_cache(cx)?.store(cx, Some("cannon_complete"), true)?;
                    player.get_cache(cx)?.remove(cx, Some("pipe"))?;
                    player.get_cache(cx)?.remove(cx, Some("barrel"))?;
                    player.get_cache(cx)?.remove(cx, Some("axle"))?;
                    player.get_cache(cx)?.remove(cx, Some("shaft"))?;
                    return Ok(());
                }
                if self.fail_to_multi_cannon(cx)? {
                    player.message(cx, Some("you try, but can't quite find the problem"))?;
                    mes(cx, &["maybe you should inspect it again"])?;
                    delay(cx, 3).await?;
                } else {
                    player.message(cx, Some("you see that there are some damaged components"))?;
                    mes(cx, &["a pipe, a gun barrel, an axle and a shaft seem to be damaged"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["which part of the cannon will you attempt to fix?"])?;
                    delay(cx, 3).await?;
                    let cannon_menu: i32 =
                        multi(cx, player, None, &["Pipe", "Barrel", "Axle", "Shaft", "none"]).await?;
                    if cannon_menu == 0 {
                        if player.get_cache(cx)?.has_key(cx, Some("pipe"))? {
                            player.message(cx, Some("you've already fixed this part of the cannon"))?;
                            return Ok(());
                        }
                        mes(cx, &["you use your tool kit and attempt to fix the pipe"])?;
                        delay(cx, 3).await?;
                        thinkbubble(cx, Some(Item::new(cx, ItemId::TOOL_KIT.id())?))?;
                        if self.fail_to_multi_cannon(cx)? {
                            mes(cx, &["it's too hard, you fail to fix it"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["maybe you should try again"])?;
                            delay(cx, 3).await?;
                        } else {
                            mes(cx, &["after some tinkering you manage to fix it"])?;
                            delay(cx, 3).await?;
                            player.get_cache(cx)?.store(cx, Some("pipe"), true)?;
                            player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 5, true)?;
                        }
                    } else if cannon_menu == 1 {
                        if player.get_cache(cx)?.has_key(cx, Some("barrel"))? {
                            player.message(cx, Some("you've already fixed this part of the cannon"))?;
                            return Ok(());
                        }
                        mes(cx, &["you use your tool kit and attempt to fix the barrel"])?;
                        delay(cx, 3).await?;
                        thinkbubble(cx, Some(Item::new(cx, ItemId::TOOL_KIT.id())?))?;
                        if self.fail_to_multi_cannon(cx)? {
                            mes(cx, &["it's too hard, you fail to fix it"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["maybe you should try again"])?;
                            delay(cx, 3).await?;
                        } else {
                            mes(cx, &["after some tinkering you manage to fix it"])?;
                            delay(cx, 3).await?;
                            player.get_cache(cx)?.store(cx, Some("barrel"), true)?;
                            player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 5, true)?;
                        }
                    } else if cannon_menu == 2 {
                        if player.get_cache(cx)?.has_key(cx, Some("axle"))? {
                            player.message(cx, Some("you've already fixed this part of the cannon"))?;
                            return Ok(());
                        }
                        mes(cx, &["you use your tool kit and attempt to fix the axle"])?;
                        delay(cx, 3).await?;
                        thinkbubble(cx, Some(Item::new(cx, ItemId::TOOL_KIT.id())?))?;
                        if self.fail_to_multi_cannon(cx)? {
                            mes(cx, &["it's too hard, you fail to fix it"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["maybe you should try again"])?;
                            delay(cx, 3).await?;
                        } else {
                            mes(cx, &["after some tinkering you manage to fix it"])?;
                            delay(cx, 3).await?;
                            player.get_cache(cx)?.store(cx, Some("axle"), true)?;
                            player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 5, true)?;
                        }
                    } else if cannon_menu == 3 {
                        if player.get_cache(cx)?.has_key(cx, Some("shaft"))? {
                            player.message(cx, Some("you've already fixed this part of the cannon"))?;
                            return Ok(());
                        }
                        mes(cx, &["you use your tool kit and attempt to fix the shaft"])?;
                        delay(cx, 3).await?;
                        thinkbubble(cx, Some(Item::new(cx, ItemId::TOOL_KIT.id())?))?;
                        if self.fail_to_multi_cannon(cx)? {
                            mes(cx, &["it's too hard, you fail to fix it"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["maybe you should try again"])?;
                            delay(cx, 3).await?;
                        } else {
                            mes(cx, &["after some tinkering you manage to fix it"])?;
                            delay(cx, 3).await?;
                            player.get_cache(cx)?.store(cx, Some("shaft"), true)?;
                            player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 5, true)?;
                        }
                    } else if cannon_menu == 4 {
                        // nothing
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpNpcTrigger for DwarfCannon {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TakeObjTrigger for DwarfCannon {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(i.get_id(cx)? == ItemId::DWARF_REMAINS.id());
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::DWARF_REMAINS.id() {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DWARF_REMAINS.id(), Some(false))? {
                    player.message(cx, Some("carrying one 'dwarfs remains' is bad enough"))?;
                    return Ok(());
                }
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                    && (!player.get_cache(cx)?.has_key(cx, Some("grabed_dwarf_remains"))?)
                {
                    player.get_cache(cx)?.store(cx, Some("grabed_dwarf_remains"), true)?;
                }
                player.get_world(cx)?.unregister_item(cx, Some(i))?;
                give(cx, Some(player), ItemId::DWARF_REMAINS.id(), 1)?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for DwarfCannon {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(((npc.get_id(cx)? == NpcId::DWARF_COMMANDER.id())
            || (npc.get_id(cx)? == NpcId::DWARF_CANNON_ENGINEER.id()))
            || (npc.get_id(cx)? == NpcId::DWARF_NEAR_COMMANDER.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::DWARF_CANNON_ENGINEER.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    5 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["can i help you?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["the Dwarf commander sent me, he's having trouble with his cannon"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["of course, we forgot to send the ammo mould"]).await?;
                        say(cx, Some(player), Some(n), &["it fires a mould?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "don't be silly, the ammo's made by using a mould",
                                "here, take these to him, the instructions explain everthing",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["that's great, thanks"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["thank you adventurer, the dwarf black guard will remember this"],
                        )
                        .await?;
                        mes(cx, &["the Cannon engineer gives you some notes and a mould"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::NULODIONS_NOTES.id(), 1)?;
                        give(cx, Some(player), ItemId::CANNON_AMMO_MOULD.id(), 1)?;
                        player.get_cache(cx)?.store(cx, Some("spoken_nulodion"), true)?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 6)?;
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello again"]).await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::NULODIONS_NOTES.id(), None)? {
                            say(cx, Some(player), Some(n), &["i've lost the notes"]).await?;
                            npcsay(cx, Some(player), Some(n), &["here take these"]).await?;
                            mes(cx, &["the Cannon engineer gives you some more notes"])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::NULODIONS_NOTES.id(), 1)?;
                        }
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CANNON_AMMO_MOULD.id(), None)? {
                            say(cx, Some(player), Some(n), &["i've lost the cannon ball mould"]).await?;
                            npcsay(cx, Some(player), Some(n), &["deary me, you are trouble", "here take this one"])
                                .await?;
                            say(cx, Some(player), Some(n), &["the Cannon engineer gives you another mould"]).await?;
                            give(cx, Some(player), ItemId::CANNON_AMMO_MOULD.id(), 1)?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["so has the commander figured out how to work the cannon?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["not yet, but i'm sure he will"]).await?;
                        npcsay(cx, Some(player), Some(n), &["if you can get those items to him it'll help"]).await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello traveller, how's things?"]).await?;
                        say(cx, Some(player), Some(n), &["not bad thanks, yourself?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i'm good, just working hard as usual"]).await?;
                        let complete_menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "i was hoping you might sell me a cannon?",
                                "well, take care of yourself then",
                                "i want to know more about the cannon?",
                                "i've lost my cannon",
                            ],
                        )
                        .await?;
                        if complete_menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hmmm",
                                    "i shouldn't really, but as you helped us so much",
                                    "well, i could sort something out",
                                    "i'll warn you though, they don't come cheap",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["how much?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "for the full set up.. 750 000 coins",
                                    "or i can sell you the seperate parts for 200 000 each",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["that's not cheap"]).await?;
                            let cannon: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "ok, i'll take a cannon please",
                                    "can i look at the seperate parts please",
                                    "sorry, that's too much for me",
                                    "have you any ammo or instructions to sell?",
                                ],
                            )
                            .await?;
                            if cannon == 0 {
                                npcsay(cx, Some(player), Some(n), &["ok then, but keep it quiet.."]).await?;
                                npcsay(cx, Some(player), Some(n), &["this thing's top secret"]).await?;
                                if (((player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::DWARF_CANNON_BASE.id(),
                                    None,
                                )? || player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::DWARF_CANNON_STAND.id(),
                                    None,
                                )?) || player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::DWARF_CANNON_BARRELS.id(),
                                    None,
                                )?) || player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::DWARF_CANNON_FURNACE.id(),
                                    None,
                                )?) || player.get_cache(cx)?.has_key(cx, Some("has_cannon"))?
                                {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "wait a moment, our records show you already own some cannon equipment",
                                            "i'm afraid you can only have one set at a time",
                                        ],
                                    )
                                    .await?;
                                    return Ok(());
                                }
                                if player
                                    .get_carried_items(cx)?
                                    .get_inventory(cx)?
                                    .count_id_i32(cx, ItemId::COINS.id())?
                                    >= 750000
                                {
                                    mes(cx, &["you give the Cannon engineer 750 000 coins"])?;
                                    delay(cx, 3).await?;
                                    // The coins may be gone by the end of the handover, a deliberate deviation (design §2, U179).
                                    if player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 750000)?))?
                                        == ((-1) as i64)
                                    {
                                        return Ok(());
                                    }
                                    mes(cx, &["he gives you the four parts that make the cannon"])?;
                                    delay(cx, 3).await?;
                                    give(cx, Some(player), ItemId::DWARF_CANNON_BASE.id(), 1)?;
                                    give(cx, Some(player), ItemId::DWARF_CANNON_STAND.id(), 1)?;
                                    give(cx, Some(player), ItemId::DWARF_CANNON_BARRELS.id(), 1)?;
                                    give(cx, Some(player), ItemId::DWARF_CANNON_FURNACE.id(), 1)?;
                                    mes(cx, &["a ammo mould and an instruction manual"])?;
                                    delay(cx, 3).await?;
                                    give(cx, Some(player), ItemId::CANNON_AMMO_MOULD.id(), 1)?;
                                    give(cx, Some(player), ItemId::INSTRUCTION_MANUAL.id(), 1)?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["there you go, you be carefull with that thing"],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["will do, take care mate"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["take care adventurer"]).await?;
                                } else {
                                    say(cx, Some(player), Some(n), &["oops, i don't have enough money"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["sorry, i can't go any lower than that"])
                                        .await?;
                                }
                            } else if cannon == 1 {
                                npcsay(cx, Some(player), Some(n), &["of course!"]).await?;
                                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                            } else if cannon == 2 {
                                npcsay(cx, Some(player), Some(n), &["fair enough, it's too much for most of us"])
                                    .await?;
                            } else if cannon == 3 {
                                npcsay(cx, Some(player), Some(n), &["yes, of course"]).await?;
                                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                            }
                        } else if complete_menu == 1 {
                            // NOTHING
                        } else if complete_menu == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "there's only so much i can tell you adventurer",
                                    "we've been working on this little beauty for some time now",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["is it effective?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "in short bursts it's very effective, the most destructive weapon to date",
                                    "the cannon automatically targets monsters close by",
                                    "you just have to make the ammo and let rip",
                                ],
                            )
                            .await?;
                        } else if complete_menu == 3 {
                            if (player.get_cache(cx)?.has_key(cx, Some("cannon_stage"))?
                                && player.get_cache(cx)?.has_key(cx, Some("cannon_x"))?)
                                && player.get_cache(cx)?.has_key(cx, Some("cannon_y"))?
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["that's unfortunate...but don't worry, i can sort you out"],
                                )
                                .await?;
                                let cannon_x: i32 = player.get_cache(cx)?.get_int(cx, "cannon_x")?;
                                let cannon_y: i32 = player.get_cache(cx)?.get_int(cx, "cannon_y")?;
                                let cannon: Option<GameObject> = nn(&player.get_world(cx)?.get_region_manager(cx)?)?
                                    .get_region_i32_i32(cx, cannon_x, cannon_y)?
                                    .get_game_object(cx, Point::new(cx, cannon_x, cannon_y)?, player.into())?;
                                // does not exist or the object there is not a cannon.
                                if cannon.is_none()
                                    || (!data_conversions::in_array(
                                        cx,
                                        Some(Arr::of(Cannon::CANNON_OBJECT_IDS)),
                                        nn(&cannon)?.get_id(cx)?,
                                    )?)
                                {
                                    mes(cx, &["the dwarf gives you a new cannon"])?;
                                    delay(cx, 3).await?;
                                    npcsay(cx, Some(player), Some(n), &["keep that quite or i'll be in real trouble"])
                                        .await?;
                                    say(cx, Some(player), Some(n), &["thanks alot"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["no worries"]).await?;
                                    let cannon_stage: i32 = player.get_cache(cx)?.get_int(cx, "cannon_stage")?;
                                    match cannon_stage {
                                        1 => {
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_BASE.id())?))?;
                                        }
                                        2 => {
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_BASE.id())?))?;
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_STAND.id())?))?;
                                        }
                                        3 => {
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_BASE.id())?))?;
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_STAND.id())?))?;
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_BARRELS.id())?))?;
                                        }
                                        4 => {
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_BASE.id())?))?;
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_STAND.id())?))?;
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_BARRELS.id())?))?;
                                            let _ = player
                                                .get_carried_items(cx)?
                                                .get_inventory(cx)?
                                                .add(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_FURNACE.id())?))?;
                                        }
                                        _ => {}
                                    }
                                    player.get_cache(cx)?.remove(cx, Some("cannon_stage"))?;
                                    player.get_cache(cx)?.remove(cx, Some("cannon_x"))?;
                                    player.get_cache(cx)?.remove(cx, Some("cannon_y"))?;
                                    player.get_cache(cx)?.remove(cx, Some("has_cannon"))?;
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "oh dear, i'm only allowed to replace cannons...",
                                            "...that were stolen in action",
                                            "i'm sorry but you'll have to buy a new set",
                                        ],
                                    )
                                    .await?;
                                }
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["that's unfortunate...but don't worry, i can sort you out"],
                                )
                                .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "oh dear, i'm only allowed to replace cannons...",
                                        "...that were stolen in action",
                                        "i'm sorry but you'll have to buy a new set",
                                    ],
                                )
                                .await?;
                            }
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::DWARF_COMMANDER.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello traveller, i'm pleased to see you",
                                "we were hoping to find an extra pair of hands",
                                "that's if you don't mind helping?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["why, what's wrong?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "as part of the dwarven black guard..",
                                "...it is our duty to protect these mines",
                                "but we just don't have the man power",
                                "could you help?",
                            ],
                        )
                        .await?;
                        let first: i32 =
                            multi(cx, player, Some(n), &["i'm sorry, i'm too busy mining", "yeah, i'd love to help"])
                                .await?;
                        if first == 0 {
                            npcsay(cx, Some(player), Some(n), &["ok then, we'll have find someone else"]).await?;
                        } else if first == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "thankyou, we have no time to waste",
                                    "the goblins have been attacking from the forests to the south",
                                    "they manage to get through the broken railings",
                                    "could you please replace them with these new ones",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["sounds easy enough"]).await?;
                            mes(cx, &["the Dwarf commander gives you six railings"])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::RAILING_DWARF_CANNON.id(), 6)?;
                            npcsay(cx, Some(player), Some(n), &["let me know once you've fixed the railings"]).await?;
                            say(cx, Some(player), Some(n), &["ok , commander"]).await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                        }
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello again traveller", "how are you doing with those railings?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i'm getting there"]).await?;
                        if ((((player.get_cache(cx)?.has_key(cx, Some("railone"))?
                            && player.get_cache(cx)?.has_key(cx, Some("railtwo"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("railthree"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("railfour"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("railfive"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("railsix"))?
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["the goblins seemed to have stopped getting in", "i think you've done the job"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["good stuff"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "could you do me one more favour?",
                                    "i need you to go check up on a guard",
                                    "he should be in the black guard watch tower just to the south of here",
                                    "he should have reported in by now",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["ok, i'll see what i can find out"]).await?;
                            npcsay(cx, Some(player), Some(n), &["thanks traveller"]).await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                            // REMOVE AFTER DONE USING!!!"¤!#%"#¤%#!%&¤#&%
                            player.get_cache(cx)?.remove(cx, Some("railone"))?;
                            player.get_cache(cx)?.remove(cx, Some("railtwo"))?;
                            player.get_cache(cx)?.remove(cx, Some("railthree"))?;
                            player.get_cache(cx)?.remove(cx, Some("railfour"))?;
                            player.get_cache(cx)?.remove(cx, Some("railfive"))?;
                            player.get_cache(cx)?.remove(cx, Some("railsix"))?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["the goblins are still getting in", "so there must still be some broken railings"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["don't worry, i'll find them soon enough"]).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::RAILING_DWARF_CANNON.id(),
                                Some(false),
                            )? {
                                say(cx, Some(player), Some(n), &["but i'm out of railings"]).await?;
                                npcsay(cx, Some(player), Some(n), &["ok, we've got plenty"]).await?;
                                mes(cx, &["the Dwarf commander gives you another railing"])?;
                                delay(cx, 3).await?;
                                give(cx, Some(player), ItemId::RAILING_DWARF_CANNON.id(), 1)?;
                            }
                        }
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        // this could be just by going up the ladder maybe?
                        if player.get_cache(cx)?.has_key(cx, Some("grabed_dwarf_remains"))? {
                            npcsay(cx, Some(player), Some(n), &["have you been to the watch tower yet?"]).await?;
                            say(cx, Some(player), Some(n), &["yes, i went up but there was no one"]).await?;
                            npcsay(cx, Some(player), Some(n), &["that's strange, gilob never leaves his post"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::DWARF_REMAINS.id(),
                                Some(false),
                            )? {
                                say(cx, Some(player), Some(n), &["i may have some bad news for you commander"]).await?;
                                mes(cx, &["you show the Dwarf commander the remains"])?;
                                delay(cx, 3).await?;
                                npcsay(cx, Some(player), Some(n), &["what's this?, oh no , it can't be!"]).await?;
                                say(cx, Some(player), Some(n), &["i'm sorry, it looks like the goblins got him"])
                                    .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["noooo... those..those animals", "but where's gilobs son?, he was also there"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["the goblins must have taken him"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "please traveller, seek out the goblins base..",
                                        "...and return the lad to us",
                                        "they must sleep somewhere!",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["ok, i'll see if i can find their hide out"]).await?;
                                // The remains may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::DWARF_REMAINS.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                                player.get_cache(cx)?.remove(cx, Some("grabed_dwarf_remains"))?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "his son was also with him, its too strange",
                                        "can you return and look for clues?",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["ok then"]).await?;
                            }
                        } else {
                            npcsay(cx, Some(player), Some(n), &["hello, any news from the watch man?"]).await?;
                            say(cx, Some(player), Some(n), &["not yet"]).await?;
                            npcsay(cx, Some(player), Some(n), &["well, as quick as you can then"]).await?;
                        }
                    }
                    3 => {
                        if player.get_cache(cx)?.has_key(cx, Some("savedlollk"))? {
                            say(cx, Some(player), Some(n), &["hello, has lollk returned yet?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "he has, and i thank you from the bottom of my heart..",
                                    "...with out you he'd be goblin barbecue",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["always a pleasure to help"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "in that case i have one more favour to ask you",
                                    "as you've seen, our defences are too weak against those goblins",
                                    "the black guard have sent us a cannon to help the situation",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["sounds good"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "unfortunatly we're having trouble fixing the thing",
                                    "the cannon is stored in our shed",
                                    "if you could fix it, it would be a great help",
                                ],
                            )
                            .await?;
                            let gob_menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["ok, i'll see what i can do", "sorry, i've done enough for today"],
                            )
                            .await?;
                            if gob_menu == 0 {
                                npcsay(cx, Some(player), Some(n), &["that's great,you'll need this"]).await?;
                                mes(cx, &["the Dwarf commander gives you a tool kit"])?;
                                delay(cx, 3).await?;
                                give(cx, Some(player), ItemId::TOOL_KIT.id(), 1)?;
                                npcsay(cx, Some(player), Some(n), &["let me know how you get on"]).await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 4)?;
                                player.get_cache(cx)?.remove(cx, Some("savedlollk"))?;
                            } else if gob_menu == 1 {
                                npcsay(cx, Some(player), Some(n), &[" fair enough, take care traveller"]).await?;
                            }
                            return Ok(());
                        }
                        say(cx, Some(player), Some(n), &["hello again"]).await?;
                        npcsay(cx, Some(player), Some(n), &["traveller have you managed to find the goblins base?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["not yet i'm afraid, but i'll keep looking"]).await?;
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("cannon_complete"))? {
                            say(cx, Some(player), Some(n), &["hello again"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hello there traveller, how's things?"]).await?;
                            say(cx, Some(player), Some(n), &["well, i think i've done it, take a look"]).await?;
                            npcsay(cx, Some(player), Some(n), &["really!"]).await?;
                            mes(cx, &["the Dwarf commander pops into the shed to take a closer look"])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["well i don't believe it, it seems to be in working order"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["not bad for an adventurer"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "not bad at all, your effort is appreciated my friend",
                                    "now, if i could only figure what the thing uses as ammo",
                                    "the black guard forgot to send instructions",
                                    "i know i said that was the last favour..but..",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["what now?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i can't leave this post, could you go to the black guard..",
                                    "..base and find out what this thing actually shoots?",
                                ],
                            )
                            .await?;
                            let finale: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["sorry, i've really done enough", "ok then, just for you"],
                            )
                            .await?;
                            if finale == 0 {
                                npcsay(cx, Some(player), Some(n), &["fair enough"]).await?;
                            } else if finale == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "you're a good adventurer, we were lucky to find you",
                                        "the base is located just south of the ice mountain",
                                        "you'll need to speak to the dwarf Cannon engineer",
                                        "he's the weapons development chief for the black guard",
                                        "so if anyone knows how to fire that thing, it'll be him",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["ok, i'll see what i can do"]).await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 5)?;
                                player.get_cache(cx)?.remove(cx, Some("cannon_complete"))?;
                                // REMOVE AFTER
                                // USE!!!
                            }
                            return Ok(());
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "how are doing in there bold adventurer?",
                                "we've been trying our best with that thing",
                                "but i just haven't got the patience",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["it's not an easy job, but i'm getting there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "good stuff, let me know if you have any luck",
                                "if we manage to get that thing working...",
                                "those goblins will be know trouble at all",
                            ],
                        )
                        .await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TOOL_KIT.id(), Some(false))? {
                            say(cx, Some(player), Some(n), &["i'm afraid i lost the tool kit"]).await?;
                            npcsay(cx, Some(player), Some(n), &["that was silly, never mind, here you go"]).await?;
                            mes(cx, &["the Dwarf commander gives you another tool kit"])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::TOOL_KIT.id(), 1)?;
                        }
                    }
                    5 | 6 => {
                        if (player.get_cache(cx)?.has_key(cx, Some("spoken_nulodion"))?
                            && player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::NULODIONS_NOTES.id(),
                                Some(false),
                            )?)
                            && player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::CANNON_AMMO_MOULD.id(),
                                Some(false),
                            )?
                        {
                            say(cx, Some(player), Some(n), &["hi"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hello traveller, any word from the Cannon engineer?"])
                                .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["yes, i have spoken to him", "he gave me these to give to you"],
                            )
                            .await?;
                            mes(cx, &["you hand the Dwarf commander the mould and the notes"])?;
                            delay(cx, 3).await?;
                            // The notes or the mould may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                            if (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::NULODIONS_NOTES.id(),
                                Some(false),
                            )?) || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::CANNON_AMMO_MOULD.id(),
                                Some(false),
                            )?) {
                                return Ok(());
                            }
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::NULODIONS_NOTES.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::CANNON_AMMO_MOULD.id())?))?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "aah, of course, we make the ammo",
                                    "this is great, now we will be able to defend ourselves",
                                    "i don't know how to thank you",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["you could give me a cannon"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hah, you'd be lucky, those things are worth a fortune",
                                    "hmmm, now i think about it the Cannon engineer may be able to help",
                                    "he controls production of the cannons",
                                    "he won't be able to give you one",
                                    "but for the right price, i'm sure he'll sell one to you",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["hmmm, sounds interesting"]).await?;
                            npcsay(cx, Some(player), Some(n), &["take care of yourself traveller, and thanks again"])
                                .await?;
                            say(cx, Some(player), Some(n), &["you take care too"]).await?;
                            player.get_cache(cx)?.remove(cx, Some("spoken_nulodion"))?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::DWARF_CANNON)
                                .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("spoken_nulodion"))? {
                            say(cx, Some(player), Some(n), &["hi"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hello traveller, any word from the Cannon engineer?"])
                                .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "yes, i have spoken to him",
                                    "he gave me some items to give you...",
                                    "but i seem to have lost something",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["if you could go back and get another, i'd appreciate it"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["ok then"]).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["hi again"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["hello traveller", "any word from the Cannon engineer?"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["not yet"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the black guard camp is just south of the ice mountain",
                                    "the quicker we can get some ammo for this thing..",
                                    ".. the quicker those goblins will leave us be",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i'll get to it"]).await?;
                        }
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well, hello there, how you doing?"]).await?;
                        say(cx, Some(player), Some(n), &["not bad, yourself?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i'm great, the goblins can't get close with this cannon blasting at them"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::DWARF_NEAR_COMMANDER.id() {
                // TODO Audit replays to find where this guy should spawn. There isn't currently a spawn for this guy
                let selected: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 2)?;
                say(cx, Some(player), Some(n), &["hello\""]).await?;
                if selected == 0 {
                    npcsay(cx, Some(player), Some(n), &["blooming goblins, such dirty beasts"]).await?;
                    say(cx, Some(player), Some(n), &["really!"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i've spent the whole morning cleaning up their do'ings"])
                        .await?;
                    say(cx, Some(player), Some(n), &["yuck"]).await?;
                } else if selected == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["next goblin i catch sneeking around's..", "..gonna be hung on my wall, little green.."],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["yep..they can be troublesome"]).await?;
                }
            }
            Ok(())
        })
    }
}
pub struct RAILINGS {
    me: Weak<RAILINGS>,
}
impl RAILINGS {
    pub const RAIL: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<RAILINGS>> {
        Ok(Rc::new_cyclic(|me| RAILINGS { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RAILINGS> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
