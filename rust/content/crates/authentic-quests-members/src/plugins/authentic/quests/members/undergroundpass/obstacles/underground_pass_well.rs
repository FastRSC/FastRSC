// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassWell.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::at_quest_stages;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassWell {
    me: Weak<UndergroundPassWell>,
}
impl UndergroundPassWell {
    pub const WELL: i32 = 814;
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassWell>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassWell { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassWell> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for UndergroundPassWell {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == UndergroundPassWell::WELL);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == UndergroundPassWell::WELL {
                mes(cx, &["you climb into the well"])?;
                delay(cx, 3).await?;
                if (((player.get_cache(cx)?.has_key(cx, Some("orb_of_light1"))?
                    && player.get_cache(cx)?.has_key(cx, Some("orb_of_light2"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("orb_of_light3"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("orb_of_light4"))?)
                    || at_quest_stages(
                        cx,
                        player,
                        fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                        &[7, 8, -1],
                    )?
                {
                    mes(cx, &["you feel the grip of icy hands all around you..."])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 722, 3461)?;
                    delay_none(cx).await?;
                    display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, true)?;
                    player.message(cx, Some("..slowly dragging you futher down into the caverns"))?;
                } else {
                    player.damage(
                        cx,
                        ((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) * 0.2) as i32,
                    )?;
                    display_teleport_bubble(cx, player, obj.get_x(cx)?, obj.get_y(cx)?, false)?;
                    mes(cx, &["from below an icy blast of air chills you to your bones"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["a mystical force seems to blast you back out of the well"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("there must be a positive force near by!"))?;
                }
            }
            Ok(())
        })
    }
}
