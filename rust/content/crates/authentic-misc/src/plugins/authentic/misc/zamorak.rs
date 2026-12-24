// Translated from fastrsc/content/plugins/authentic/misc/Zamorak.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::npc::npc_interaction::NpcInteraction;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc_player_i32_i32s;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Zamorak {
    me: Weak<Zamorak>,
}
impl Zamorak {
    pub fn new(cx: &Cx) -> Result<Rc<Zamorak>> {
        Ok(Rc::new_cyclic(|me| Zamorak { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Zamorak> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// a deliberate deviation (design §2, U220): Jagex's curse, as the recordings show it. The message 3 ticks after the
    /// line; attack, strength and defence each lowered by 1 + 6% of the current level, rounded down, in that order, then
    /// Hits damaged by 1 + 6% of the current Hits.
    pub async fn apply_curse(&self, cx: &Cx, player: Player, zam: Option<Npc>) -> Result<()> {
        nn(&zam)?.get_update_flags(cx)?.set_chat_message(
            cx,
            Some(ChatMessage::new(cx, zam.map(Into::into), "A curse be upon you", Some(player.into()))?),
        )?;
        delay(cx, 3).await?;
        player.message(cx, Some("You feel slightly weakened"))?;
        let stats: Arr<i32> =
            arr![skill::attack(cx)?.id(cx)?, skill::strength(cx)?.id(cx)?, skill::defense(cx)?.id(cx)?,];
        let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
        for affected_stat in stats.to_vec() {
            let level: i32 = player.get_skills(cx)?.get_level(cx, affected_stat)?;
            player.get_skills(cx)?.set_level_i32_i32_bool(
                cx,
                affected_stat,
                0.max(level - Zamorak::curse(cx, level)?),
                send_update,
            )?;
        }
        if !send_update {
            player.get_skills(cx)?.send_update_all(cx)?;
        }
        player.damage(cx, Zamorak::curse(cx, player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?)?)?;
        delay_none(cx).await?;
        nn(&zam)?.set_chasing(cx, Some(player))?;
        Ok(())
    }
    /// What the curse takes from a current level of {@code level}: 1 + 6% of it, rounded down.
    pub fn curse(cx: &Cx, level: i32) -> Result<i32> {
        return Ok(1 + ((level * 6) / 100));
    }
}
impl AttackNpcTrigger for Zamorak {
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK.id()) || (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK_MACE.id())
        );
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, zamorak: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (zamorak.get_id(cx)? == NpcId::MONK_OF_ZAMORAK.id())
                || (zamorak.get_id(cx)? == NpcId::MONK_OF_ZAMORAK_MACE.id())
            {
                self.apply_curse(cx, player, Some(zamorak)).await?;
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for Zamorak {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK.id()) || (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK_MACE.id())
        );
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, zamorak: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (zamorak.get_id(cx)? == NpcId::MONK_OF_ZAMORAK.id())
                || (zamorak.get_id(cx)? == NpcId::MONK_OF_ZAMORAK_MACE.id())
            {
                self.apply_curse(cx, player, Some(zamorak)).await?;
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for Zamorak {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK.id()) || (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK_MACE.id())
        );
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, zamorak: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (zamorak.get_id(cx)? == NpcId::MONK_OF_ZAMORAK.id())
                || (zamorak.get_id(cx)? == NpcId::MONK_OF_ZAMORAK_MACE.id())
            {
                self.apply_curse(cx, player, Some(zamorak)).await?;
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for Zamorak {
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, owner: Player, item: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let zam: Option<Npc> = ifnearvisnpc_player_i32_i32s(
                cx,
                owner,
                7,
                &[NpcId::MONK_OF_ZAMORAK.id(), NpcId::MONK_OF_ZAMORAK_MACE.id()],
            )?;
            if zam.is_some() && (!nn(&zam)?.in_combat(cx)?) {
                let interaction: NpcInteraction = NpcInteraction::NPC_TALK_TO;
                NpcInteraction::set_interactions(cx, zam, Some(owner), interaction)?;
                self.apply_curse(cx, owner, zam).await?;
            } else {
                let _ = owner.ground_item_take(cx, item)?;
            }
            Ok(())
        })
    }
    fn block_take_obj(&self, cx: &Cx, player: Player, item: GroundItem) -> Result<bool> {
        return Ok((((item.get_id(cx)? == ItemId::WINE_OF_ZAMORAK.id())
            || ((item.get_id(cx)? == ItemId::HALF_FULL_WINE_JUG.id())
                && (player.get_config(cx)?.based_map_data(cx)? <= 28)))
            && (item.get_x(cx)? == 333))
            && (item.get_y(cx)? == 434));
    }
}
impl TalkNpcTrigger for Zamorak {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK.id()) || (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK_MACE.id())
        );
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK.id()) || (n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK_MACE.id()) {
                if n.get_id(cx)? == NpcId::MONK_OF_ZAMORAK.id() {
                    npcsay(cx, Some(player), Some(n), &["Save your speech for the altar"]).await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Who are you to dare speak to the servants of Zamorak ?"])
                        .await?;
                }
                n.set_chasing(cx, Some(player))?;
            }
            Ok(())
        })
    }
}
