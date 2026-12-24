// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestSanTojalon.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_nezikchened::LegendsQuestNezikchened;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::escape_npc_trigger::EscapeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestSanTojalon {
    me: Weak<LegendsQuestSanTojalon>,
}
impl LegendsQuestSanTojalon {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestSanTojalon>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestSanTojalon { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestSanTojalon> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn attack_message(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if ((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_CHUNK_OF_CRYSTAL.id(), Some(false))?))
            && (!player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?)
        {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["You have entered the Viyeldi caves and  your bravery must be tested."],
            )
            .await?;
            n.set_chasing(cx, Some(player))?;
            npcsay(cx, Some(player), Some(n), &["Prepare yourself...San Tojalon will test your mettle."]).await?;
        }
        Ok(())
    }
}
impl AttackNpcTrigger for LegendsQuestSanTojalon {
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_CHUNK_OF_CRYSTAL.id(), Some(false))?))
            && (!player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?));
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
                && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_CHUNK_OF_CRYSTAL.id(), Some(false))?))
                && (!player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?)
            {
                self.attack_message(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
impl EscapeNpcTrigger for LegendsQuestSanTojalon {
    fn block_escape_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 8))
            && player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?);
    }
    fn on_escape_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 8))
                && player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?
            {
                n.remove(cx)?;
                mes(cx, &["As you try to make your escape,"])?;
                delay(cx, 2).await?;
                mes(cx, &["the Viyeldi fighter is recalled by the demon..."])?;
                delay(cx, 2).await?;
                mes(cx, &["@yel@Nezikchened : Ha, ha ha!"])?;
                delay(cx, 2).await?;
                mes(cx, &["@yel@Nezikchened : Run then fetid worm...and never touch my totem again..."])?;
                delay(cx, 2).await?;
            }
            Ok(())
        })
    }
}
impl KillNpcTrigger for LegendsQuestSanTojalon {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
            && (!player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?))
            || (((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 8))
                && player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?));
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 8))
                && player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?
            {
                n.remove(cx)?;
                if player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?
                    && (player.get_cache(cx)?.get_int(cx, "viyeldi_companions")? == 1)
                {
                    player.get_cache(cx)?.set(cx, "viyeldi_companions", 2)?;
                }
                mes(cx, &["A nerve tingling scream echoes around you as you slay the dead Hero."])?;
                delay(cx, 2).await?;
                mes(cx, &["@yel@San Tojalon: Ahhhggggh"])?;
                delay(cx, 2).await?;
                mes(cx, &["@yel@San Tojalon: Forever must I live in this torment till this beast is slain..."])?;
                delay(cx, 2).await?;
                delay_none(cx).await?;
                LegendsQuestNezikchened::demon_fight(cx, player).await?;
            }
            if (n.get_id(cx)? == NpcId::SAN_TOJALON.id())
                && (!player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?)
            {
                if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_CHUNK_OF_CRYSTAL.id(), Some(false))?
                    || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_RED_CRYSTAL.id(), Some(false))?)
                    || player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::A_GLOWING_RED_CRYSTAL.id(),
                        Some(false),
                    )?
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["A fearsome foe you are, and bettered me once have you done already."],
                    )
                    .await?;
                    player.message(cx, Some("Your opponent is retreating"))?;
                    n.remove(cx)?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["You have proved yourself of the honour.."]).await?;
                    player.reset_combat_event(cx)?;
                    n.reset_combat_event(cx)?;
                    player.message(cx, Some("Your opponent is retreating"))?;
                    npcsay(cx, Some(player), Some(n), &[""]).await?;
                    n.remove(cx)?;
                    mes(cx, &["A piece of crystal forms in midair and falls to the floor."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You place the crystal in your inventory."])?;
                    delay(cx, 2).await?;
                    give(cx, Some(player), ItemId::A_CHUNK_OF_CRYSTAL.id(), 1)?;
                }
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for LegendsQuestSanTojalon {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_CHUNK_OF_CRYSTAL.id(), Some(false))?))
            && (!player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?));
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
                && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_CHUNK_OF_CRYSTAL.id(), Some(false))?))
                && (!player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?)
            {
                self.attack_message(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for LegendsQuestSanTojalon {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_CHUNK_OF_CRYSTAL.id(), Some(false))?))
            && (!player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?));
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((n.get_id(cx)? == NpcId::SAN_TOJALON.id())
                && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_CHUNK_OF_CRYSTAL.id(), Some(false))?))
                && (!player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?)
            {
                self.attack_message(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
