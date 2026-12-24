// Translated from fastrsc/content/plugins/authentic/npcs/grandtree/Trainers.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Trainers {
    me: Weak<Trainers>,
}
impl Trainers {
    pub fn new(cx: &Cx) -> Result<Rc<Trainers>> {
        Ok(Rc::new_cyclic(|me| Trainers { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Trainers> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Trainers {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::GNOME_TRAINER_ENTRANCE.id()),
                Obj::from(NpcId::GNOME_TRAINER_STARTINGNET.id()),
                Obj::from(NpcId::GNOME_TRAINER_PLATFORM.id()),
                Obj::from(NpcId::GNOME_TRAINER_ENDINGNET.id()),
            ],
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GNOME_TRAINER_ENTRANCE.id() {
                say(cx, Some(player), Some(n), &["hello, what is this place?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["this my friend, is where we train", "it improves our agility, an essential skill"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["looks easy enough"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "if you complete the course...",
                        "from the slippery log to the end",
                        "your agilty will increase much faster..",
                        ".. than repeating one obstical",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::GNOME_TRAINER_STARTINGNET.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["this isn't a granny's tea party", "let's see some sweat human", "go, go ,go ,go"],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::GNOME_TRAINER_PLATFORM.id() {
                say(cx, Some(player), Some(n), &["this is fun"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["this is training soldier", "if you want fun, go make some cocktails"],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::GNOME_TRAINER_ENDINGNET.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                npcsay(cx, Some(player), Some(n), &["hi"]).await?;
                say(cx, Some(player), Some(n), &["how are you?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "im amazed by how much you humans chat",
                        "the sign say's training area...",
                        "..not pointless conversation area",
                        "now move it soldier",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
}
