// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/boatman.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::event::delayed_event::DelayedEvent;
use fastrsc_content_api::api::event::delayed_event::DelayedEventHooks;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct boatman {
    me: Weak<boatman>,
}
impl boatman {
    pub fn new(cx: &Cx) -> Result<Rc<boatman>> {
        Ok(Rc::new_cyclic(|me| boatman { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<boatman> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for boatman {
    /// Tutorial island boat man - last npc before main land (Lumbridge)
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Hello my job is to take you to the main game area",
                    "It's only a short row",
                    "I shall take you to the small town of Lumbridge",
                    "In the kingdom of Misthalin",
                ],
            )
            .await?;
            let menu: i32 = multi(cx, player, Some(n), &["Ok I'm ready to go", "I'm not done here yet"]).await?;
            if menu == 0 {
                npcsay(cx, Some(player), Some(n), &["Lets go then"]).await?;
                player.message(cx, Some("You have completed the tutorial"))?;
                player.teleport_i32_i32_bool(
                    cx,
                    player.get_config(cx)?.respawn_location_x(cx)?,
                    player.get_config(cx)?.respawn_location_y(cx)?,
                    false,
                )?;
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))? {
                    player.get_cache(cx)?.remove(cx, Some("tutorial"))?;
                }
                delay(cx, 3).await?;
                player.message(cx, Some("The boat arrives in Lumbridge"))?;
                player.get_world(cx)?.send_world_announcement(
                    cx,
                    &format!("New adventurer @gre@{}@whi@ has arrived in lumbridge!", player.get_username(cx)?),
                )?;
                action_sender::send_player_on_tutorial(cx, player)?;
                player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        DelayedEvent::new_with(
                            cx,
                            player.get_world(cx)?,
                            None,
                            15000,
                            "TellAboutGlobalChat",
                            Rc::new(boatmanAnon1 { outer: self.rc(), player: player.clone() }),
                        )?
                        .into(),
                    ),
                )?;
            } else if menu == 1 {
                npcsay(cx, Some(player), Some(n), &["Ok come back when you are ready"]).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BOATMAN.id());
    }
}
pub struct boatmanAnon1 {
    outer: Rc<boatman>,
    player: Player,
}
impl DelayedEventHooks for boatmanAnon1 {
    fn run(&self, cx: &Cx, this: DelayedEvent) -> Result<()> {
        nn(&self.player.get_social(cx)?)?
            .message_player_off_tutorial_if_they_are_eligible_for_global_chat(cx, Some(self.player))?;
        this.stop(cx)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.npcs.tutorial.boatman$1"
    }
}
