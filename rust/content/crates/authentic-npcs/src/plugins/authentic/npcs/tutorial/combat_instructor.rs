// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/CombatInstructor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CombatInstructor {
    me: Weak<CombatInstructor>,
}
impl CombatInstructor {
    pub fn new(cx: &Cx) -> Result<Rc<CombatInstructor>> {
        Ok(Rc::new_cyclic(|me| CombatInstructor { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CombatInstructor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AttackNpcTrigger for CombatInstructor {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !((((!player.get_cache(cx)?.has_key(cx, Some("tutorial"))?)
                || (!nn(&player.get_location(cx)?)?.around_tutorial_rat_zone(cx)?))
                || (affectedmob.get_id(cx)? == NpcId::CHICKEN.id()))
                || ((affectedmob.get_id(cx)? == NpcId::RAT_TUTORIAL.id())
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 16)))
            {
                if player.get_cache(cx)?.get_int(cx, "tutorial")? < 16 {
                    mes(cx, &["Speak to the combat instructor before killing rats"])?;
                    delay(cx, 3).await?;
                } else {
                    mes(cx, &["That's enough rat killing for now"])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if (((!player.get_cache(cx)?.has_key(cx, Some("tutorial"))?)
            || (!nn(&player.get_location(cx)?)?.around_tutorial_rat_zone(cx)?))
            || (n.get_id(cx)? == NpcId::CHICKEN.id()))
            || ((n.get_id(cx)? == NpcId::RAT_TUTORIAL.id()) && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 16))
        {
            return Ok(false);
        }
        return Ok(true);
    }
}
impl KillNpcTrigger for CombatInstructor {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::RAT_TUTORIAL.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::RAT_TUTORIAL.id() {
                // GIVE NO XP ACCORDING TO YOUTUBE VIDEOS FOR COMBAT SINCE IT WAS HEAVILY ABUSED IN REAL RSC TO TRAIN ON THOSE RATS.
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 16)
                {
                    mes(cx, &["Well done you've killed the rat"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Now speak to the combat instructor again"])?;
                    delay(cx, 3).await?;
                    player.get_cache(cx)?.set(cx, "tutorial", 20)?;
                }
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for CombatInstructor {
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.on_attack_npc(cx, player, n).await?;
            Ok(())
        })
    }
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(self.block_attack_npc(cx, player, n)?);
    }
}
impl TalkNpcTrigger for CombatInstructor {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, mut n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WOODEN_SHIELD.id(), Some(false))?)
                && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_LONG_SWORD.id(), Some(false))?))
                && player.get_cache(cx)?.has_key(cx, Some("tutorial"))?)
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 15)
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Aha a new recruit",
                        "I'm here to teach you the basics of fighting",
                        "First of all you need weapons",
                    ],
                )
                .await?;
                give(cx, Some(player), ItemId::WOODEN_SHIELD.id(), 1)?; // Add wooden shield to the players inventory
                give(cx, Some(player), ItemId::BRONZE_LONG_SWORD.id(), 1)?; // Add bronze long sword to the players inventory
                mes(cx, &["The instructor gives you a sword and shield"])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "look after these well",
                        "These items will now have appeared in your inventory",
                        "You can access them by selecting the bag icon in the menu bar",
                        "which can be found in the top right hand corner of the screen",
                        "To wield your weapon and shield left click on them within your inventory",
                    ],
                )
                .await?;
                if nn(&config(cx)?)?.want_equipment_tab(cx)? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "they will then be added to your equipment tab",
                            "which you can view by clicking the Equipment button at the bottom of the inventory",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["their box will go red to show you are wearing them"]).await?;
                }
                player.message(cx, Some("When you have done this speak to the combat instructor again"))?;
                player.get_cache(cx)?.set(cx, "tutorial", 16)?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 16)
            {
                if ((!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::WOODEN_SHIELD.id())?)
                    || player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::WOODEN_SHIELD.id())?)
                    && ((!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BRONZE_LONG_SWORD.id())?)
                        || player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::BRONZE_LONG_SWORD.id())?)
                {
                    npcsay(cx, Some(player), Some(n), &["Today we're going to be killing giant rats"]).await?;
                    let mut rat: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::RAT_TUTORIAL.id(), 10)?;
                    if rat.is_none() {
                        // if no rat around releases one, see: https://youtu.be/33YvXfbHfnc?t=425
                        npcsay(cx, Some(player), Some(n), &["I'll just let out some rats for you"]).await?;
                        player.message(cx, Some("The combat instructor releases a rat"))?;
                        rat = addnpc_world_i32_i32_i32(cx, player.get_world(cx)?, NpcId::RAT_TUTORIAL.id(), 231, 735)?;
                    } else {
                        npcsay(cx, Some(player), rat, &["squeek"]).await?;
                        n = nn(&ifnearvisnpc(cx, Some(player), n.get_id(cx)?, 10)?)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "move your mouse over a rat you will see it is level 7",
                                "You will see that it's level is written in green",
                                "If it is green this means you have a strong chance of killing it",
                                "creatures with their name in red should probably be avoided",
                                "As this indicates they are tougher than you",
                                "left click on the rat to attack it",
                            ],
                        )
                        .await?;
                    }
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You need to wield your equipment",
                            "You can access it by selecting the bag icon",
                            "which can be found in the top right hand corner of the screen",
                            "To wield your weapon and shield left click on them",
                        ],
                    )
                    .await?;
                    if nn(&config(cx)?)?.want_equipment_tab(cx)? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "they will then be added to your equipment tab",
                                "which you can view by clicking the Equipment button at the bottom of the inventory",
                            ],
                        )
                        .await?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["their boxs will go red to show you are wearing them"])
                            .await?;
                    }
                    player.message(cx, Some("When you have done this speak to the combat instructor again"))?;
                }
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 20)
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well done you're a born fighter",
                        "As you kill things",
                        "Your combat experience will go up",
                        "this expereince will slowly cause you to get tougher",
                        "eventually you will be able to take on stronger enemies",
                        "Such as those found in dungeons",
                        "Now contine to the building to the northeast",
                    ],
                )
                .await?;
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 25)
                {
                    player.get_cache(cx)?.set(cx, "tutorial", 25)?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::COMBAT_INSTRUCTOR.id());
    }
}
/*
 * Tutorial island combat instructor
 * Level-7 rat not the regular rat!!!!!!!
 * YOUTUBE: NO XP GIVEN IN ANY COMBAT STAT BY KILLING THE RAT
 */
