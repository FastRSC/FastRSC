// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/CookingInstructor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CookingInstructor {
    me: Weak<CookingInstructor>,
}
impl CookingInstructor {
    pub fn new(cx: &Cx) -> Result<Rc<CookingInstructor>> {
        Ok(Rc::new_cyclic(|me| CookingInstructor { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CookingInstructor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for CookingInstructor {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 25)
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "looks like you've been fighting",
                        "If you get hurt in a fight",
                        "You will slowly heal",
                        "Eating food will heal you much more quickly",
                        "I'm here to show you some simple cooking",
                    ],
                )
                .await?;
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RAW_RAT_MEAT.id())? {
                    give(cx, Some(player), ItemId::RAW_RAT_MEAT.id(), 1)?; // Add raw rat meat
                    npcsay(cx, Some(player), Some(n), &["First you need something to cook"]).await?;
                    player.message(cx, Some("the instructor gives you a piece of meat"))?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["I see you have bought your own meat", "good stuff"]).await?;
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "ok cook it on the range",
                        "To use an item you are holding",
                        "Open your inventory and click on the item you wish to use",
                        "Then click on whatever you wish to use it on",
                        "In this case use it on the range",
                    ],
                )
                .await?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 30)
            {
                say(cx, Some(player), Some(n), &["I burnt the meat"]).await?;
                npcsay(cx, Some(player), Some(n), &["Well I'm sure you'll get the hang of it soon", "Let's try again"])
                    .await?;
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RAW_RAT_MEAT.id())? {
                    npcsay(cx, Some(player), Some(n), &["Here's another piece of meat to cook"]).await?;
                    give(cx, Some(player), ItemId::RAW_RAT_MEAT.id(), 1)?; // Add raw rat meat again
                }
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 31)
            {
                say(cx, Some(player), Some(n), &["I've cooked the meat correctly this time"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Very well done",
                        "Now you can tell whether you need to eat or not",
                        "look in your stats menu",
                        "Click on bar graph icon in the menu bar",
                        "Your stats are low right now",
                        "As you use the various skills, these stats will increase",
                        "If you look at your hits you will see 2 numbers",
                        "The number on the right is your hits when you are at full health",
                        "The number on the left is your current hits",
                        "If the number on the left is lower eat some food to be healed",
                    ],
                )
                .await?;
                player.get_cache(cx)?.set(cx, "tutorial", 34)?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 34)
            {
                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::COOKEDMEAT.id())?
                    && (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? < 10)
                {
                    npcsay(cx, Some(player), Some(n), &["to eat the food left click on it in your inventory"]).await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "There are many other sorts of food you can cook",
                            "As your cooking level increases you will be able to cook even more",
                            "Some of these dishes are more complicated to prepare",
                            "If you want to know more about cookery",
                            "You could consult the online manual",
                            "Now proceed through the next door",
                        ],
                    )
                    .await?;
                }
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 35)
                {
                    player.get_cache(cx)?.set(cx, "tutorial", 35)?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::COOKING_INSTRUCTOR.id());
    }
}
/*
 * Tutorial island cooking instructor
 */
