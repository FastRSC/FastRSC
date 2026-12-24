// Translated from fastrsc/content/plugins/authentic/misc/Necromancer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Necromancer {
    me: Weak<Necromancer>,
    /// A global zombie counter for all necromancers.
    /// The counter is incremented and a zombie is spawned up to a max total of 7.
    /// When a necromancer is killed the global counter resets.
    /// This enables an authentic bug whereby a player may spawn "infinite" zombies.
    /// <p>
    /// From video description https://www.youtube.com/watch?v=YJX7RJkvYek:
    /// Steps:
    /// 1. Attempt to mage the Necromancer on the first floor 7 times.
    /// 2. Go upstairs without killing any of the zombies.
    /// 3. Kill the Necromancer on the second floor.
    /// 4. Go down stairs and repeat steps 1- 4 until you've spawned 120+ Zombies
    pub zombie_counter: Field<i32>,
}
impl Necromancer {
    pub const MAX_ZOMBIE_COUNT: i32 = 7;
    pub const ZOMBIE_RADIUS: i32 = 10;
    pub fn new(cx: &Cx) -> Result<Rc<Necromancer>> {
        #[allow(unused_mut)]
        let mut this_zombie_counter: i32 = 0;
        Ok(Rc::new_cyclic(|me| Necromancer { me: me.clone(), zombie_counter: Field::new(this_zombie_counter) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Necromancer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn can_block(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(
            self.is_necromancer(cx, npc)? && (self.can_spawn_zombie(cx)? || self.is_zombie_in_range(cx, player)?)
        );
    }
    pub fn is_necromancer(&self, cx: &Cx, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::NECROMANCER.id());
    }
    pub fn is_zombie_in_range(&self, cx: &Cx, player: Player) -> Result<bool> {
        for npc in nn(&player.get_view_area(cx)?)?.get_npcs_in_view(cx)?.to_vec() {
            if (self.is_zombie(cx, npc)? && (!npc.is_busy(cx)?))
                && player.within_range_entity_i32(cx, Some(npc.into()), Necromancer::ZOMBIE_RADIUS)?
            {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    pub fn is_zombie(&self, cx: &Cx, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::ZOMBIE_INVOKED.id());
    }
    pub async fn attack_necromancer(&self, cx: &Cx, player: Player, necromancer: Npc) -> Result<()> {
        if self.can_spawn_zombie(cx)? {
            self.zombie_counter.set(self.zombie_counter.get() + 1);
            npcsay(cx, Some(player), Some(necromancer), &["I summon the undead to smite you down"]).await?;
            let zombie: Option<Npc> = addnpc_world_i32_i32_i32(
                cx,
                necromancer.get_world(cx)?,
                NpcId::ZOMBIE_INVOKED.id(),
                necromancer.get_x(cx)?,
                necromancer.get_y(cx)?,
            )?;
            delay(cx, 3).await?;
            nn(&zombie)?.set_chasing(cx, Some(player))?;
        } else {
            let zombie: Option<Npc> =
                ifnearvisnpc(cx, Some(player), NpcId::ZOMBIE_INVOKED.id(), Necromancer::ZOMBIE_RADIUS)?;
            if zombie.is_none() {
                return Ok(()); // This condition should not be true
            }
            npcsay(cx, Some(player), zombie, &["Raargh"]).await?;
            nn(&zombie)?.set_chasing(cx, Some(player))?;
        }
        Ok(())
    }
    pub fn can_spawn_zombie(&self, cx: &Cx) -> Result<bool> {
        return Ok(self.zombie_counter.get() < Necromancer::MAX_ZOMBIE_COUNT);
    }
}
impl AttackNpcTrigger for Necromancer {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.attack_necromancer(cx, player, npc).await?;
            Ok(())
        })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(self.can_block(cx, player, npc)?);
    }
}
impl KillNpcTrigger for Necromancer {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, necromancer: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.zombie_counter.set(0);
            let zombie: Option<Npc> = addnpc_world_i32_i32_i32(
                cx,
                player.get_world(cx)?,
                NpcId::ZOMBIE_INVOKED.id(),
                player.get_x(cx)?,
                player.get_y(cx)?,
            )?;
            nn(&zombie)?.start_combat(cx, Some(player.into()))?;
            Ok(())
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(self.is_necromancer(cx, npc)?);
    }
}
impl PlayerRangeNpcTrigger for Necromancer {
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.attack_necromancer(cx, player, npc).await?;
            Ok(())
        })
    }
    fn block_player_range_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(self.can_block(cx, player, npc)?);
    }
}
impl SpellNpcTrigger for Necromancer {
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.attack_necromancer(cx, player, npc).await?;
            Ok(())
        })
    }
    fn block_spell_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(self.can_block(cx, player, npc)?);
    }
}
impl TalkNpcTrigger for Necromancer {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("Invrigar the necromancer is not interested in talking"),
            )?;
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(self.is_necromancer(cx, npc)?);
    }
}
