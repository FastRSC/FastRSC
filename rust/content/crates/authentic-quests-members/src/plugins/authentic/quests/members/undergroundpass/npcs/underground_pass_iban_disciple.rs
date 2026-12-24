// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassIbanDisciple.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addobject;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassIbanDisciple {
    me: Weak<UndergroundPassIbanDisciple>,
}
impl UndergroundPassIbanDisciple {
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassIbanDisciple>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassIbanDisciple { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassIbanDisciple> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl KillNpcTrigger for UndergroundPassIbanDisciple {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::IBAN_DISCIPLE.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::IBAN_DISCIPLE.id() {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == (-1) {
                    mes(cx, &["you search the diciples remains"])?;
                    delay(cx, 3).await?;
                    if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STAFF_OF_IBAN.id(), None)?)
                        && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::STAFF_OF_IBAN_BROKEN.id(),
                            None,
                        )?)
                    {
                        player.message(cx, Some("and find a staff of iban"))?;
                        give(cx, Some(player), ItemId::STAFF_OF_IBAN_BROKEN.id(), 1)?;
                    } else {
                        player.message(cx, Some("but find nothing"))?;
                    }
                } else {
                    addobject(cx, ItemId::ROBE_OF_ZAMORAK_TOP.id(), 1, player.get_x(cx)?, player.get_y(cx)?, player)?;
                    addobject(
                        cx,
                        ItemId::ROBE_OF_ZAMORAK_BOTTOM.id(),
                        1,
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        player,
                    )?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for UndergroundPassIbanDisciple {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["hi"]).await?;
            if (!player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::ROBE_OF_ZAMORAK_TOP.id())?)
                || (!player
                    .get_carried_items(cx)?
                    .get_equipment(cx)?
                    .has_equipped(cx, ItemId::ROBE_OF_ZAMORAK_BOTTOM.id())?)
            {
                npcsay(cx, Some(player), Some(n), &["an imposter....die scum"]).await?;
                n.start_combat(cx, Some(player.into()))?;
            } else {
                let selected: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 4)?;
                if selected == 0 {
                    // nothing
                } else if selected == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["hail the great one, my lord iban", "i die for you again and again"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["is that possible?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["under iban anything is possible", "death is only the beginning"],
                    )
                    .await?;
                } else if selected == 2 {
                    npcsay(cx, Some(player), Some(n), &["som molica aniul demonte"]).await?;
                    say(cx, Some(player), Some(n), &["pardon"]).await?;
                    npcsay(cx, Some(player), Some(n), &["som molica aniul demonte"]).await?;
                } else if selected == 3 {
                    npcsay(cx, Some(player), Some(n), &["iban is our father, our guide", "soon he will rule all life"])
                        .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::IBAN_DISCIPLE.id());
    }
}
