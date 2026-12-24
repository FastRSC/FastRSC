// Translated from fastrsc/content/plugins/authentic/quests/members/watchtower/WatchTowerShaman.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delnpc;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WatchTowerShaman {
    me: Weak<WatchTowerShaman>,
}
impl WatchTowerShaman {
    pub fn new(cx: &Cx) -> Result<Rc<WatchTowerShaman>> {
        Ok(Rc::new_cyclic(|me| WatchTowerShaman { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WatchTowerShaman> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for WatchTowerShaman {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::OGRE_SHAMAN.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::OGRE_SHAMAN.id() {
                npcsay(cx, Some(player), Some(n), &["Grr! how dare you talk to us", "We will destroy you!"]).await?;
                player.message(cx, Some("A magic blast comes from the shaman"))?;
                n.display_npc_teleport_bubble(cx, n.get_x(cx)?, n.get_y(cx)?)?;
                player.damage(
                    cx,
                    (((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) * 0.2) + 10.0) as i32,
                )?;
                player.message(cx, Some("You are badly injured by the blast"))?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for WatchTowerShaman {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::OGRE_SHAMAN.id())
            && ((item.get_catalog_id(cx)? == ItemId::MAGIC_OGRE_POTION.id())
                || (item.get_catalog_id(cx)? == ItemId::OGRE_POTION.id())));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::OGRE_SHAMAN.id())
                && (item.get_catalog_id(cx)? == ItemId::MAGIC_OGRE_POTION.id())
            {
                if get_current_level(cx, Some(player), skill::magic(cx)?.id(cx)?)? < 14 {
                    player.message(cx, Some("You need a level of 14 magic first"))?;
                    return Ok(());
                }
                player.message(cx, Some("There is a bright flash"))?;
                player.message(cx, Some("The ogre dissolves into spirit form"))?;
                display_teleport_bubble(cx, player, n.get_x(cx)?, n.get_y(cx)?, true)?;
                delnpc(cx, Some(n), true)?;
                if player.get_cache(cx)?.has_key(cx, Some("shaman_count"))? {
                    let shaman_done: i32 = player.get_cache(cx)?.get_int(cx, "shaman_count")?;
                    if player.get_cache(cx)?.get_int(cx, "shaman_count")? < 6 {
                        player.get_cache(cx)?.set(cx, "shaman_count", shaman_done + 1)?;
                    }
                    if shaman_done == 1 {
                        say(cx, Some(player), None, &["Thats the second one gone..."]).await?;
                    } else if shaman_done == 2 {
                        say(cx, Some(player), None, &["Thats the next one dealt with..."]).await?;
                    } else if shaman_done == 3 {
                        say(cx, Some(player), None, &["There goes another one..."]).await?;
                    } else if shaman_done == 4 {
                        say(cx, Some(player), None, &["Thats five, only one more left now..."]).await?;
                    } else if (shaman_done == 5) || (player.get_cache(cx)?.get_int(cx, "shaman_count")? == 6) {
                        player.message(cx, Some("You hear a scream..."))?;
                        player.message(cx, Some("The shaman dissolves before your eyes!"))?;
                        player.message(cx, Some("A crystal drops from the hand of the dissappearing ogre!"))?;
                        player.message(cx, Some("You snatch it up quickly"))?;
                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::MAGIC_OGRE_POTION.id())?))?;
                        give(cx, Some(player), ItemId::EMPTY_VIAL.id(), 1)?;
                        give(cx, Some(player), ItemId::POWERING_CRYSTAL3.id(), 1)?;
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 8 {
                            player.update_quest_stage(
                                cx,
                                fastrsc_content_api::api::constants::quests::WATCHTOWER,
                                9,
                            )?;
                        }
                    }
                } else {
                    player.get_cache(cx)?.set(cx, "shaman_count", 1)?;
                    say(cx, Some(player), None, &["Thats one destroyed..."]).await?;
                }
            } else if (n.get_id(cx)? == NpcId::OGRE_SHAMAN.id())
                && (item.get_catalog_id(cx)? == ItemId::OGRE_POTION.id())
            {
                player.message(cx, Some("There is a small flash"))?;
                player.message(cx, Some("But the potion was ineffective"))?;
                say(cx, Some(player), None, &["Oh no! I better go back to the wizards about this"]).await?;
            }
            Ok(())
        })
    }
}
