// Translated from fastrsc/content/plugins/authentic/misc/SewerValve.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SewerValve {
    me: Weak<SewerValve>,
}
impl SewerValve {
    pub const SEWER_VALVE_1: i32 = 412;
    pub const SEWER_VALVE_2: i32 = 413;
    pub const SEWER_VALVE_3: i32 = 414;
    pub const SEWER_VALVE_4: i32 = 415;
    pub const SEWER_VALVE_5: i32 = 416;
    pub const LOG_RAFT: i32 = 432;
    pub const LOG_RAFT_BACK: i32 = 433;
    pub fn new(cx: &Cx) -> Result<Rc<SewerValve>> {
        Ok(Rc::new_cyclic(|me| SewerValve { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SewerValve> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for SewerValve {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((((obj.get_id(cx)? == SewerValve::SEWER_VALVE_1) || (obj.get_id(cx)? == SewerValve::SEWER_VALVE_2))
                || (obj.get_id(cx)? == SewerValve::SEWER_VALVE_3))
                || (obj.get_id(cx)? == SewerValve::SEWER_VALVE_4))
                || (obj.get_id(cx)? == SewerValve::SEWER_VALVE_5)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "turn left") {
                    player.message(cx, Some("you turn the large metal"))?;
                    player.message(cx, Some("valve to the left"))?;
                    player.message(cx, Some("beneath the soil you can"))?;
                    player.message(cx, Some("hear the gushing of water"))?;
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_1)
                        && player.get_cache(cx)?.has_key(cx, Some("VALVE_1_RIGHT"))?
                    {
                        player.get_cache(cx)?.remove(cx, Some("VALVE_1_RIGHT"))?;
                    }
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_2)
                        && (!player.get_cache(cx)?.has_key(cx, Some("VALVE_2_LEFT"))?)
                    {
                        player.get_cache(cx)?.store(cx, Some("VALVE_2_LEFT"), true)?;
                    }
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_3)
                        && player.get_cache(cx)?.has_key(cx, Some("VALVE_3_RIGHT"))?
                    {
                        player.get_cache(cx)?.remove(cx, Some("VALVE_3_RIGHT"))?;
                    }
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_4)
                        && player.get_cache(cx)?.has_key(cx, Some("VALVE_4_RIGHT"))?
                    {
                        player.get_cache(cx)?.remove(cx, Some("VALVE_4_RIGHT"))?;
                    }
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_5)
                        && (!player.get_cache(cx)?.has_key(cx, Some("VALVE_5_LEFT"))?)
                    {
                        player.get_cache(cx)?.store(cx, Some("VALVE_5_LEFT"), true)?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "turn right") {
                    player.message(cx, Some("you turn the large metal"))?;
                    player.message(cx, Some("valve to the right"))?;
                    player.message(cx, Some("beneath the soil you can"))?;
                    player.message(cx, Some("hear the gushing of water"))?;
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_1)
                        && (!player.get_cache(cx)?.has_key(cx, Some("VALVE_1_RIGHT"))?)
                    {
                        player.get_cache(cx)?.store(cx, Some("VALVE_1_RIGHT"), true)?;
                    }
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_2)
                        && player.get_cache(cx)?.has_key(cx, Some("VALVE_2_LEFT"))?
                    {
                        player.get_cache(cx)?.remove(cx, Some("VALVE_2_LEFT"))?;
                    }
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_3)
                        && (!player.get_cache(cx)?.has_key(cx, Some("VALVE_3_RIGHT"))?)
                    {
                        player.get_cache(cx)?.store(cx, Some("VALVE_3_RIGHT"), true)?;
                    }
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_4)
                        && (!player.get_cache(cx)?.has_key(cx, Some("VALVE_4_RIGHT"))?)
                    {
                        player.get_cache(cx)?.store(cx, Some("VALVE_4_RIGHT"), true)?;
                    }
                    if (obj.get_id(cx)? == SewerValve::SEWER_VALVE_5)
                        && player.get_cache(cx)?.has_key(cx, Some("VALVE_5_LEFT"))?
                    {
                        player.get_cache(cx)?.remove(cx, Some("VALVE_5_LEFT"))?;
                    }
                }
            }
            if obj.get_id(cx)? == SewerValve::LOG_RAFT {
                mes(cx, &["you carefully board the small raft"])?;
                delay(cx, 3).await?;
                if (((player.get_cache(cx)?.has_key(cx, Some("VALVE_1_RIGHT"))?
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_2_LEFT"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_3_RIGHT"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_4_RIGHT"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_5_LEFT"))?
                {
                    player.teleport(cx, 587, 3411)?;
                    player.message(cx, Some("the raft washes up the sewer, the sewer passages end here"))?;
                } else if ((player.get_cache(cx)?.has_key(cx, Some("VALVE_1_RIGHT"))?
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_2_LEFT"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_3_RIGHT"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_4_RIGHT"))?
                {
                    player.teleport(cx, 600, 3409)?;
                    player.message(cx, Some("the raft washes up the sewer, and stops at the fifth island"))?;
                    player.message(cx, Some("You need to find the right combination"))?;
                    player.message(cx, Some("of the 5 sewer valves above to get further"))?;
                } else if (player.get_cache(cx)?.has_key(cx, Some("VALVE_1_RIGHT"))?
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_2_LEFT"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_3_RIGHT"))?
                {
                    player.teleport(cx, 622, 3410)?;
                    player.message(cx, Some("the raft washes up the sewer, and stops at the fourth island"))?;
                    player.message(cx, Some("You need to find the right combination"))?;
                    player.message(cx, Some("of the 5 sewer valves above to get further"))?;
                } else if player.get_cache(cx)?.has_key(cx, Some("VALVE_1_RIGHT"))?
                    && player.get_cache(cx)?.has_key(cx, Some("VALVE_2_LEFT"))?
                {
                    player.teleport(cx, 622, 3422)?;
                    player.message(cx, Some("the raft washes up the sewer, and stops at the third island"))?;
                    player.message(cx, Some("You need to find the right combination"))?;
                    player.message(cx, Some("of the 5 sewer valves above to get further"))?;
                } else if player.get_cache(cx)?.has_key(cx, Some("VALVE_1_RIGHT"))? {
                    player.teleport(cx, 622, 3434)?;
                    player.message(cx, Some("the raft washes up the sewer, and stops at the second island"))?;
                    player.message(cx, Some("You need to find the right combination"))?;
                    player.message(cx, Some("of the 5 sewer valves above to get further"))?;
                } else {
                    player.teleport(cx, 621, 3465)?;
                    player.message(cx, Some("the raft washes up the sewer, and stops at the first island"))?;
                    player.message(cx, Some("You need to find the right combination"))?;
                    player.message(cx, Some("of the 5 sewer valves above to get further"))?;
                }
            }
            if obj.get_id(cx)? == SewerValve::LOG_RAFT_BACK {
                player.message(cx, Some("the raft floats down the sewers"))?;
                player.message(cx, Some("to the cave entrance"))?;
                player.teleport(cx, 620, 3478)?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((((((obj.get_id(cx)? == SewerValve::SEWER_VALVE_1)
            || (obj.get_id(cx)? == SewerValve::SEWER_VALVE_2))
            || (obj.get_id(cx)? == SewerValve::SEWER_VALVE_3))
            || (obj.get_id(cx)? == SewerValve::SEWER_VALVE_4))
            || (obj.get_id(cx)? == SewerValve::SEWER_VALVE_5))
            || (obj.get_id(cx)? == SewerValve::LOG_RAFT))
            || (obj.get_id(cx)? == SewerValve::LOG_RAFT_BACK));
    }
}
