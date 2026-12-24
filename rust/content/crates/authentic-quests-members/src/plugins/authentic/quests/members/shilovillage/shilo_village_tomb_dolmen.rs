// Translated from fastrsc/content/plugins/authentic/quests/members/shilovillage/ShiloVillageTombDolmen.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct ShiloVillageTombDolmen {
    me: Weak<ShiloVillageTombDolmen>,
}
impl ShiloVillageTombDolmen {
    pub const TOMB_DOLMEN: i32 = 689;
    pub fn new(cx: &Cx) -> Result<Rc<ShiloVillageTombDolmen>> {
        Ok(Rc::new_cyclic(|me| ShiloVillageTombDolmen { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ShiloVillageTombDolmen> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl QuestInterface for ShiloVillageTombDolmen {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::SHILO_VILLAGE);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Shilo village (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.shilo_village.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            /* REMOVE CACHES AFTER QUEST COMPLETE THAT NO LONGER IS USED */
            if player.get_cache(cx)?.has_key(cx, Some("obtained_shilo_info"))? {
                player.get_cache(cx)?.remove(cx, Some("obtained_shilo_info"))?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("coins_shilo_cave"))? {
                player.get_cache(cx)?.remove(cx, Some("coins_shilo_cave"))?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("can_chisel_bone"))? {
                player.get_cache(cx)?.remove(cx, Some("can_chisel_bone"))?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("tomb_door_shilo"))? {
                player.get_cache(cx)?.remove(cx, Some("tomb_door_shilo"))?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("SV_DIG_LIT"))? {
                player.get_cache(cx)?.remove(cx, Some("SV_DIG_LIT"))?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("SV_DIG_ROPE"))? {
                player.get_cache(cx)?.remove(cx, Some("SV_DIG_ROPE"))?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("SV_DIG_BUMP"))? {
                player.get_cache(cx)?.remove(cx, Some("SV_DIG_BUMP"))?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("dolmen_zombie"))? {
                player.get_cache(cx)?.remove(cx, Some("dolmen_zombie"))?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("dolmen_skeleton"))? {
                player.get_cache(cx)?.remove(cx, Some("dolmen_skeleton"))?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("dolmen_ghost"))? {
                player.get_cache(cx)?.remove(cx, Some("dolmen_ghost"))?;
            }
            player.message(cx, Some("Well Done!"))?;
            player.message(cx, Some("You have completed the Shilo Village Quest."))?;
            player.message(cx, Some("You gain some experience in crafting."))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.shilo_village.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for ShiloVillageTombDolmen {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == ShiloVillageTombDolmen::TOMB_DOLMEN);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == ShiloVillageTombDolmen::TOMB_DOLMEN {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    player.message(cx, Some("You find nothing on the Dolmen."))?;
                    return Ok(());
                }
                if fastrsc_java::string::equals_ignore_case(&command, "Look") {
                    mes(cx, &["The Dolmen is intricately decorated with the family"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["symbol of two crossed palm trees ."])?;
                    delay(cx, 3).await?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == 8 {
                        player.message(cx, Some("There is nothing on the Dolmen."))?;
                        return Ok(());
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SWORD_POMMEL.id(), None)?
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCATING_CRYSTAL.id(), None)?
                    {
                        player.message(cx, Some("There is nothing on the Dolmen."))?;
                    } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SWORD_POMMEL.id(), None)?
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCATING_CRYSTAL.id(), None)?
                    {
                        player.message(cx, Some("You can see an item on the Dolmen"))?;
                    } else {
                        player.message(cx, Some("You can see that there are some items on the Dolmen."))?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    mes(cx, &["The Dolmen is intricately decorated with the symbol of"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["two crossed palm trees. It might be the family crest?"])?;
                    delay(cx, 3).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SWORD_POMMEL.id(), None)?
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCATING_CRYSTAL.id(), None)?
                    {
                        mes(cx, &["There is nothing on the Dolmen."])?;
                        delay(cx, 3).await?;
                    } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SWORD_POMMEL.id(), None)?
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCATING_CRYSTAL.id(), None)?
                    {
                        mes(cx, &["You can see an item on the Dolmen"])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["You can see that there are some items on the Dolmen."])?;
                        delay(cx, 3).await?;
                    }
                    if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SWORD_POMMEL.id(), None)?)
                        && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BONE_BEADS.id(), None)?)
                    {
                        // SWORD POMMEL
                        mes(cx, &["You find a rusty sword with an ivory pommel."])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("You take the pommel and place it into your inventory."))?;
                        give(cx, Some(player), ItemId::SWORD_POMMEL.id(), 1)?;
                        delay_none(cx).await?;
                    }
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCATING_CRYSTAL.id(), None)? {
                        // crystal
                        mes(cx, &["You find a Crystal Sphere "])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::LOCATING_CRYSTAL.id(), 1)?;
                    }
                    mes(cx, &["You find some writing on the dolmen,"])?;
                    delay(cx, 3).await?;
                    if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BERVIRIUS_TOMB_NOTES.id(), None)?)
                        && player.get_cache(cx)?.has_key(cx, Some("dropped_writing"))?
                    {
                        mes(cx, &["You would need some Papyrus and Charcoal"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("to take more notes from this Dolmen!"))?;
                    } else if (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::BERVIRIUS_TOMB_NOTES.id(),
                        None,
                    )?) && (!player.get_cache(cx)?.has_key(cx, Some("dropped_writing"))?)
                    {
                        mes(cx, &["you grab some nearby scraps of delicate paper together "])?;
                        delay(cx, 3).await?;
                        mes(cx, &["and copy the text as best you can and collect"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("them together as a scroll"))?;
                        give(cx, Some(player), ItemId::BERVIRIUS_TOMB_NOTES.id(), 1)?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for ShiloVillageTombDolmen {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(obj.get_id(cx)? == ShiloVillageTombDolmen::TOMB_DOLMEN);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == ShiloVillageTombDolmen::TOMB_DOLMEN {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::PAPYRUS => {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::BERVIRIUS_TOMB_NOTES.id(),
                            Some(false),
                        )? {
                            player.message(cx, Some("You already have Bervirius Tomb Notes in your inventory."))?;
                        } else {
                            mes(cx, &["You try to take some new notes on the delicate papyrus."])?;
                            delay(cx, 3).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::A_LUMP_OF_CHARCOAL.id(),
                                Some(false),
                            )? {
                                player.message(cx, Some("You need some charcoal to make notes."))?;
                                return Ok(());
                            }
                            mes(cx, &["You use the charcoal and the Papyrus to make some new notes."])?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("You collect the notes together as a scroll."))?;
                            // The papyrus or the charcoal may be gone by the end of the note-taking, a deliberate deviation (design §2, U179).
                            if (!ifheld(cx, player, ItemId::PAPYRUS.id(), 1)?)
                                || (!ifheld(cx, player, ItemId::A_LUMP_OF_CHARCOAL.id(), 1)?)
                            {
                                return Ok(());
                            }
                            let _ =
                                player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PAPYRUS.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::A_LUMP_OF_CHARCOAL.id())?))?;
                            give(cx, Some(player), ItemId::BERVIRIUS_TOMB_NOTES.id(), 1)?;
                        }
                    }
                    ItemId::RASHILIYA_CORPSE => {
                        // COMPLETE QUEST - RASHILIYIA CORPSE
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == 8
                        {
                            player.message(cx, Some("You carefully place Rashiliyia's remains on the Dolmen."))?;
                            delay(cx, 2).await?;
                            player.message(cx, Some("You feel a strange vibration in the air."))?;
                            let rash: Option<Npc> = addnpc(
                                cx,
                                player.get_world(cx)?,
                                NpcId::RASHILIYIA.id(),
                                player.get_x(cx)?,
                                player.get_y(cx)?,
                                TimeUnit::SECONDS.to_millis(cx, 60)? as i32,
                            )?;
                            if rash.is_some() {
                                nn(&rash)?.teleport(cx, nn(&rash)?.get_x(cx)? + 1, nn(&rash)?.get_y(cx)?)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    rash,
                                    &[
                                        "You have my gratitude for releasing my spirit.",
                                        "I have suffered a vengeful and evil existence.",
                                        "I was tricked by Zamorak. He returned my son to me as an undead Creature.",
                                        "My hatred and bitterness corrupted me.",
                                        "I tried too destroy all life...now I am released.",
                                        "And am grateful to contemplate eternal rest...",
                                    ],
                                )
                                .await?;
                                mes(cx, &["Without warning the spirit of Rashiliyia disapears."])?;
                                delay(cx, 3).await?;
                                nn(&rash)?.remove(cx)?;
                            }
                            // The remains may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::RASHILIYA_CORPSE.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)
                                .await?;
                        }
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
