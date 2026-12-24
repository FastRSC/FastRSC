// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestViyeldi.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestViyeldi {
    me: Weak<LegendsQuestViyeldi>,
}
impl LegendsQuestViyeldi {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestViyeldi>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestViyeldi { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestViyeldi> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn attack_viyeldi(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        if nn(&n)?.get_id(cx)? == NpcId::VIYELDI.id() {
            if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::DARK_DAGGER.id())? {
                mes_npc_strs(cx, n, &["Your attack passes straight through Viyeldi."])?;
                delay(cx, 2).await?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Take challenge with me is useless for I am impervious to your attack",
                        "Take your fight to someone else, and maybe then get back on track.",
                    ],
                )
                .await?;
            } else {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DARK_DAGGER.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::GLOWING_DARK_DAGGER.id())?))?;
                mes_npc_strs(cx, n, &["You thrust the Dark Dagger at Viyeldi..."])?;
                delay(cx, 2).await?;
                npcsay(cx, Some(player), n, &["So, you have fallen for the foul one's trick..."]).await?;
                mes_npc_strs(cx, n, &["You hit Viyeldi squarely with the Dagger ."])?;
                delay(cx, 2).await?;
                npcsay(cx, Some(player), n, &["AhhhhhhhhHH! The Pain!"]).await?;
                mes_npc_strs(cx, n, &["You see a flash as something travels from Viyeldi into the dagger."])?;
                delay(cx, 2).await?;
                mes_npc_strs(cx, n, &["The dagger seems to glow as Viyeldi crumpels to the floor."])?;
                delay_none(cx).await?;
                if n.is_some() {
                    nn(&n)?.remove(cx)?;
                }
                if !player.get_cache(cx)?.has_key(cx, Some("killed_viyeldi"))? {
                    player.get_cache(cx)?.store(cx, Some("killed_viyeldi"), true)?;
                }
            }
        }
        Ok(())
    }
}
impl AttackNpcTrigger for LegendsQuestViyeldi {
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::VIYELDI.id());
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::VIYELDI.id() {
                self.attack_viyeldi(cx, player, Some(n)).await?;
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for LegendsQuestViyeldi {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::VIYELDI.id());
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::VIYELDI.id() {
                self.attack_viyeldi(cx, player, Some(n)).await?;
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for LegendsQuestViyeldi {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::VIYELDI.id());
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::VIYELDI.id() {
                self.attack_viyeldi(cx, player, Some(n)).await?;
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for LegendsQuestViyeldi {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(
            ((i.get_id(cx)? == ItemId::A_BLUE_WIZARDS_HAT.id()) && (i.get_x(cx)? == 426)) && (i.get_y(cx)? == 3708)
        );
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((i.get_id(cx)? == ItemId::A_BLUE_WIZARDS_HAT.id()) && (i.get_x(cx)? == 426)) && (i.get_y(cx)? == 3708) {
                player.teleport(cx, i.get_x(cx)?, i.get_y(cx)?)?;
                mes(cx, &["Your hand passes through the hat as if it wasn't there."])?;
                delay(cx, 2).await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 8 {
                    return Ok(());
                }
                player.teleport(cx, i.get_x(cx)?, i.get_y(cx)? - 1)?;
                mes(cx, &["Instantly the clothes begin to animate and then walk towards you."])?;
                delay(cx, 2).await?;
                let mut n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::VIYELDI.id(), 3)?;
                if n.is_none() {
                    n = addnpc(cx, player.get_world(cx)?, NpcId::VIYELDI.id(), i.get_x(cx)?, i.get_y(cx)?, 60000)?;
                }
                if n.is_some() {
                    nn(&n)?.initialize_talk_script(cx, player)?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for LegendsQuestViyeldi {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::VIYELDI.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::VIYELDI.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    7 => {
                        mes_npc_strs(
                            cx,
                            Some(n),
                            &["The headless, spirit of Viyeldi animates and walks towards you."],
                        )?;
                        delay(cx, 2).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("killed_viyeldi"))? {
                            mes_npc_strs(cx, Some(n), &["And starts talking to you in a shrill, excited voice..."])?;
                            delay(cx, 2).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Beware adventurer, lest thee loses they head in search of source.",
                                    "Bravery has thee been tested and not found wanting..",
                                ],
                            )
                            .await?;
                            mes_npc_strs(cx, Some(n), &["The spirit wavers slightly and then stands proud..."])?;
                            delay(cx, 2).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "But perilous danger waits for thee,",
                                    "Tojalon, Senay and Devere makes three,",
                                    "None hold malice but will test your might,",
                                    "Pray that you do not lose this fight,",
                                    "If however, you win this day,",
                                    "Take heart that see the source you may,",
                                    "Through dragons eye will you gain new heart,",
                                    "To see the source and then depart.",
                                ],
                            )
                            .await?;
                        } else {
                            player.message(cx, Some("Viyeldi falls silent..."))?;
                            delay(cx, 11).await?;
                            player.message(cx, Some("...and the clothes slump to the floor."))?;
                            if true {
                                n.remove(cx)?;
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
