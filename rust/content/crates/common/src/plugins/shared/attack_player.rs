// Translated from fastrsc/content/plugins/shared/AttackPlayer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::plugins::functions::delay;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct AttackPlayer {
    me: Weak<AttackPlayer>,
}
impl AttackPlayer {
    pub fn new(cx: &Cx) -> Result<Rc<AttackPlayer>> {
        Ok(Rc::new_cyclic(|me| AttackPlayer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<AttackPlayer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn attack_prevented(cx: &Cx, player: Player, affected_mob: Player) -> Result<bool> {
        let mut prevented: bool = false;
        if player.get_config(cx)?.uses_pk_mode(cx)? {
            if nn(&affected_mob.get_location(cx)?)?.is_in_bank(cx, player.get_config(cx)?.based_map_data(cx)?)? {
                player.message(cx, Some("You cannot attack other players inside the bank"))?;
                prevented = true;
            }
            let guard: Option<Npc> = AttackPlayer::ifnearvisnpc_(cx, player, NpcId::GUARD.id(), 3)?;
            if guard.is_some() {
                nn(&guard)?.get_update_flags(cx)?.set_chat_message(
                    cx,
                    Some(ChatMessage::new(cx, guard.map(Into::into), "Hey! No fighting!", Some(player.into()))?),
                )?;
                delay(cx, 2).await?;
                nn(&guard)?.start_combat(cx, Some(player.into()))?;
                prevented = true;
            }
        }
        return Ok(prevented);
    }
    // don't ask
    pub fn ifnearvisnpc_(cx: &Cx, player: Player, npc_id: i32, radius: i32) -> Result<Option<Npc>> {
        let npcs_in_view: List<Npc> = nn(&player.get_view_area(cx)?)?.get_npcs_in_view(cx)?;
        let mut closest_npc: Option<Npc> = None;
        for next in 0..radius {
            for n in npcs_in_view.to_vec() {
                if ((n.get_id(cx)? == npc_id) && n.within_range_point_i32(cx, player.get_location(cx)?, next)?)
                    && (!n.is_busy(cx)?)
                {
                    closest_npc = Some(n);
                }
            }
        }
        return Ok(closest_npc);
    }
}
