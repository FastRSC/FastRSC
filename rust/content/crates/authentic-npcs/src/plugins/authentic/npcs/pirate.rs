// Translated from fastrsc/content/plugins/authentic/npcs/Pirate.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Pirate {
    me: Weak<Pirate>,
}
impl Pirate {
    pub fn new(cx: &Cx) -> Result<Rc<Pirate>> {
        Ok(Rc::new_cyclic(|me| Pirate { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Pirate> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Pirate {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[Obj::from(NpcId::PIRATE_LVL27.id()), Obj::from(NpcId::PIRATE_LVL30.id())],
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mood: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 25)?;
            say(cx, Some(player), Some(n), &["Hello"]).await?;
            if mood == 0 {
                npcsay(cx, Some(player), Some(n), &["shiver me timbers"]).await?;
            } else if mood == 1 {
                npcsay(cx, Some(player), Some(n), &["I'm the scourge of the seven seas"]).await?;
            } else if mood == 2 {
                npcsay(cx, Some(player), Some(n), &["Arrrh ye lily livered landlubber"]).await?;
            } else if mood == 3 {
                npcsay(cx, Some(player), Some(n), &["Ahoy there"]).await?;
            } else if mood == 4 {
                npcsay(cx, Some(player), Some(n), &["Avast me hearties"]).await?;
            } else if mood == 5 {
                npcsay(cx, Some(player), Some(n), &["Arrh, I be in search of buried treasure"]).await?;
            } else if mood == 6 {
                npcsay(cx, Some(player), Some(n), &["Arrh be off with ye"]).await?;
            } else if mood == 7 {
                npcsay(cx, Some(player), Some(n), &["A pox on ye"]).await?;
            } else if mood == 8 {
                npcsay(cx, Some(player), Some(n), &["Keel haul them I say"]).await?;
            } else if mood == 9 {
                npcsay(cx, Some(player), Some(n), &["Yo ho ho me hearties"]).await?;
            } else if mood == 10 {
                npcsay(cx, Some(player), Some(n), &["Splice the mainbrace"]).await?;
            } else if mood == 11 {
                npcsay(cx, Some(player), Some(n), &["Avast behind"]).await?;
            } else if mood == 12 {
                npcsay(cx, Some(player), Some(n), &["Arrh ye scury sea dog"]).await?;
            } else if mood == 13 {
                npcsay(cx, Some(player), Some(n), &["3 days at port for resupply then out on the high sea"]).await?;
            } else if mood == 14 {
                npcsay(cx, Some(player), Some(n), &["Yo ho ho and bottle of alchopop"]).await?;
            } else if mood == 15 {
                npcsay(cx, Some(player), Some(n), &["Batton down the hatches there's a storm a brewin"]).await?;
            } else if mood == 16 {
                npcsay(cx, Some(player), Some(n), &["I think ye'll be taking a long walk off a short plank"]).await?;
                n.start_combat(cx, Some(player.into()))?;
            } else if mood == 17 {
                npcsay(cx, Some(player), Some(n), &["Arrh"]).await?;
            } else if mood == 18 {
                npcsay(cx, Some(player), Some(n), &["Good day to you my dear sir"]).await?;
            } else if mood == 19 {
                npcsay(cx, Some(player), Some(n), &["Yo ho ho and a bottle of a rum"]).await?;
            } else if mood == 20 {
                npcsay(cx, Some(player), Some(n), &["Great blackbeard's beard"]).await?;
            } else if mood == 21 {
                npcsay(cx, Some(player), Some(n), &["Arrh I'll keel haul ye"]).await?;
            } else if mood == 22 {
                npcsay(cx, Some(player), Some(n), &["Arrh arrh"]).await?;
            } else if mood == 23 {
                npcsay(cx, Some(player), Some(n), &["Man overboard"]).await?;
            } else if mood == 24 {
                npcsay(cx, Some(player), Some(n), &["avast behind"]).await?;
                say(cx, Some(player), Some(n), &["I'm not that fat"]).await?;
            }
            Ok(())
        })
    }
}
