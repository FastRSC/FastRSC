// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassDemons.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassDemons {
    me: Weak<UndergroundPassDemons>,
}
impl UndergroundPassDemons {
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassDemons>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassDemons { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassDemons> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn teleport_player(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if n.get_id(cx)? == NpcId::OTHAINIAN.id() {
            player.teleport(cx, 796, 3541)?;
        } else if n.get_id(cx)? == NpcId::DOOMION.id() {
            player.teleport(cx, 807, 3541)?;
        } else if n.get_id(cx)? == NpcId::HOLTHION.id() {
            player.teleport(cx, 807, 3528)?;
        }
        Ok(())
    }
}
impl KillNpcTrigger for UndergroundPassDemons {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[Obj::from(NpcId::OTHAINIAN.id()), Obj::from(NpcId::DOOMION.id()), Obj::from(NpcId::HOLTHION.id())],
        )?);
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array_object_objects(
                cx,
                Obj::from(n.get_id(cx)?),
                &[Obj::from(NpcId::OTHAINIAN.id()), Obj::from(NpcId::DOOMION.id()), Obj::from(NpcId::HOLTHION.id())],
            )? {
                if (!player.get_cache(cx)?.has_key(cx, Some("doll_of_iban"))?)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? != 6)
                {
                    player.message(cx, Some("the demon slumps to the floor"))?;
                    self.teleport_player(cx, player, n)?;
                } else {
                    self.teleport_player(cx, player, n)?;
                    mes(cx, &["the demon slumps to the floor"])?;
                    delay(cx, 3).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, n.get_id(cx)? + 364, None)? {
                        player.message(cx, Some("around it's neck you find a strange looking amulet"))?;
                        give(cx, Some(player), n.get_id(cx)? + 364, 1)?; // will give correct ammys for all.
                    }
                }
            }
            Ok(())
        })
    }
}
