// Translated from fastrsc/content/plugins/authentic/quests/members/watchtower/WatchTowerGorad.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WatchTowerGorad {
    me: Weak<WatchTowerGorad>,
}
impl WatchTowerGorad {
    pub fn new(cx: &Cx) -> Result<Rc<WatchTowerGorad>> {
        Ok(Rc::new_cyclic(|me| WatchTowerGorad { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WatchTowerGorad> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AttackNpcTrigger for WatchTowerGorad {
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GORAD.id());
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if affectedmob.get_id(cx)? == NpcId::GORAD.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(affectedmob),
                    &["Ho Ho! why would I want to fight a worm ?", "Get lost!"],
                )
                .await?;
            }
            Ok(())
        })
    }
}
impl KillNpcTrigger for WatchTowerGorad {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GORAD.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GORAD.id() {
                player.message(cx, Some("Gorad has gone"))?;
                player.message(cx, Some("He's dropped a tooth, I'll keep that!"))?;
                give(cx, Some(player), ItemId::OGRE_TOOTH.id(), 1)?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for WatchTowerGorad {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GORAD.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GORAD.id() {
                if player.get_cache(cx)?.has_key(cx, Some("ogre_grew"))? {
                    say(cx, Some(player), Some(n), &["I've come to knock your teeth out!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["How dare you utter that foul language in my prescence!", "You shall die quickly vermin"],
                    )
                    .await?;
                    n.start_combat(cx, Some(player.into()))?;
                } else if player.get_cache(cx)?.has_key(cx, Some("ogre_grew_p1"))?
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? > 0)
                {
                    say(cx, Some(player), Some(n), &["Hello"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Do you know who you are talking to ?"]).await?;
                    let menu: i32 =
                        multi(cx, player, Some(n), &["A big ugly brown creature...", "I don't know who you are"])
                            .await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["The impudence! take that..."]).await?;
                        player.damage(cx, 16)?;
                        say(cx, Some(player), Some(n), &["Ouch!"]).await?;
                        player.message(cx, Some("The ogre punched you hard in the face!"))?;
                    } else if menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I am Gorad - who you are dosen't matter", "Go now and you may live another day!"],
                        )
                        .await?;
                    }
                } else {
                    player.message(cx, Some("Gorad is busy, try again later"))?;
                }
            }
            Ok(())
        })
    }
}
