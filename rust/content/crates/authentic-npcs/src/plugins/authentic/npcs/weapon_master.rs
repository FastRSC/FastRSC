// Translated from fastrsc/content/plugins/authentic/npcs/WeaponMaster.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::quests::free::shield_of_arrav::ShieldOfArrav;

pub struct WeaponMaster {
    me: Weak<WeaponMaster>,
}
impl WeaponMaster {
    pub fn new(cx: &Cx) -> Result<Rc<WeaponMaster>> {
        Ok(Rc::new_cyclic(|me| WeaponMaster { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WeaponMaster> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AttackNpcTrigger for WeaponMaster {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ShieldOfArrav::is_phoenix_gang(cx, player)? {
                say(cx, Some(player), Some(affectedmob), &["Nope, I'm not going to attack a fellow gang member"])
                    .await?;
                return Ok(());
            } else {
                player.start_combat(cx, Some(affectedmob.into()))?;
            }
            Ok(())
        })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::WEAPONSMASTER.id());
    }
}
impl TakeObjTrigger for WeaponMaster {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok((((i.get_x(cx)? == 107) || (i.get_x(cx)? == 105)) && (i.get_y(cx)? == 1476))
            && (i.get_id(cx)? == ItemId::PHOENIX_CROSSBOW.id()));
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (((i.get_x(cx)? == 107) || (i.get_x(cx)? == 105)) && (i.get_y(cx)? == 1476))
                && (i.get_id(cx)? == ItemId::PHOENIX_CROSSBOW.id())
            {
                let weapon_master: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WEAPONSMASTER.id(), 20)?;
                if weapon_master.is_none() {
                    player.get_world(cx)?.unregister_item(cx, Some(i))?;
                    give(cx, Some(player), ItemId::PHOENIX_CROSSBOW.id(), 1)?;
                    if player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))?
                        && ((player.get_cache(cx)?.get_int(cx, "arrav_mission")? & 1)
                            == ShieldOfArrav::BLACKARM_MISSION)
                    {
                        player.get_cache(cx)?.set(cx, "arrav_gang", ShieldOfArrav::BLACK_ARM)?;
                        player.update_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV,
                            4,
                        )?;
                        player.get_cache(cx)?.remove(cx, Some("arrav_mission"))?;
                        player.get_cache(cx)?.remove(cx, Some("spoken_tramp"))?;
                    }
                } else if (!player.get_cache(cx)?.has_key(cx, Some("arrav_gang"))?)
                    || ShieldOfArrav::is_black_arm_gang(cx, player)?
                {
                    npcsay(cx, Some(player), weapon_master, &["Hey thief!"]).await?;
                    nn(&weapon_master)?.set_chasing(cx, Some(player))?;
                } else if ShieldOfArrav::is_phoenix_gang(cx, player)? {
                    npcsay(
                        cx,
                        Some(player),
                        weapon_master,
                        &["Hey, that's Straven's", "He won't like you messing with that"],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for WeaponMaster {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::WEAPONSMASTER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (!player.get_cache(cx)?.has_key(cx, Some("arrav_gang"))?)
                || ShieldOfArrav::is_black_arm_gang(cx, player)?
            {
                say(cx, Some(player), Some(n), &["Hello"]).await?;
                npcsay(cx, Some(player), Some(n), &["Hey I don't know you", "You're not meant to be here"]).await?;
                n.set_chasing(cx, Some(player))?;
            } else if ShieldOfArrav::is_phoenix_gang(cx, player)? {
                npcsay(cx, Some(player), Some(n), &["Hello Fellow phoenix", "What are you after?"]).await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["I'm after a weapon or two", "I'm looking for treasure"]).await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Sure have a look around"]).await?;
                } else if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["We've not got any up here", "Go mug someone somewhere", "If you want some treasure"],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
}
