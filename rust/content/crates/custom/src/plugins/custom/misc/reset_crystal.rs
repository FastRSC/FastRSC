// Translated from fastrsc/content/plugins/custom/misc/ResetCrystal.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::damage::Damage;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::staff_rank;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ResetCrystal {
    me: Weak<ResetCrystal>,
}
impl ResetCrystal {
    pub fn new(cx: &Cx) -> Result<Rc<ResetCrystal>> {
        Ok(Rc::new_cyclic(|me| ResetCrystal { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ResetCrystal> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn smite_npc(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let mut scenery_of_destruction: i32 = 97; // fire
        let mut smite_duration: i32 = 1200;
        if player.get_client_limitations(cx)?.max_scenery_id(cx)? >= 1031 {
            scenery_of_destruction = 1031; // saradomin strike
            smite_duration = 600;
        }
        let sara: GameObject =
            GameObject::new(cx, player.get_world(cx)?, npc.get_location(cx)?, scenery_of_destruction, 0, 0)?;
        let damage: i32 = 9999;
        player.get_world(cx)?.register_game_object(cx, Some(sara))?;
        player.get_world(cx)?.delayed_remove_object(cx, sara, smite_duration)?;
        npc.get_update_flags(cx)?.set_damage(cx, Damage::new(cx, Some(npc.into()), damage)?)?;
        npc.get_skills(cx)?.subtract_level(cx, skill::hits(cx)?.id(cx)?, damage)?;
        if npc.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? < 1 {
            if npc.killed(cx)? {
                // visible npc but killed flag is true
                // if ever occurs, reset it for damageNpc to work
                npc.set_killed(cx, false)?;
            }
            npc.killed_by(cx, Some(player.into()))?;
        }
        Ok(())
    }
    pub async fn do_reset_crystal(cx: &Cx, player: Player, is_crystal: bool) -> Result<()> {
        // staff_item_resetcrystal off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
        if (!player.has_elevated_priveledges(cx)?) || (!staff_rank::item(cx, player, "resetcrystal")?) {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "{} Only administrators can use this command",
                    jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?)
                )),
            )?;
            return Ok(());
        }
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some("@ora@You can smite or reset scenery to their initial state"),
        )?;
        player.player_server_message(cx, MessageType::QUEST, Some("@ora@Near your view area"))?;
        if is_crystal {
            delay(cx, 2).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("@ora@To apply the action just for a particular npc or scenery"),
            )?;
            player.player_server_message(cx, MessageType::QUEST, Some("@ora@Use the crystal on them"))?;
        }
        let opt: i32 = multi_player_strs(cx, player, &["Smite Npcs", "Reset Sceneries", "Cancel"]).await?;
        if opt == 0 {
            let mut smitten: i32 = 0;
            for npc in nn(&player.get_view_area(cx)?)?.get_npcs_in_view(cx)?.to_vec() {
                ResetCrystal::smite_npc(cx, player, npc)?;
                smitten += 1;
            }
            player.message(cx, Some("NPCs around view area were smited"))?;
            // Its staff row, a deliberate deviation (design §2, D-staff-audit).
            staff_rank::used(
                cx,
                player,
                "resetcrystal",
                None,
                &[
                    Obj::from("smite".to_string()),
                    Obj::from("npcs".to_string()),
                    Obj::from("in".to_string()),
                    Obj::from("view".to_string()),
                    Obj::from(smitten),
                ],
            )?;
        } else if opt == 1 {
            for obj in nn(&player.get_view_area(cx)?)?.get_game_objects_in_view(cx)?.to_vec() {
                if obj.get_type(cx)? == 0 {
                    // only for scenery
                    player.reset_scenery(cx, Some(obj))?;
                }
            }
            player.message(cx, Some("Sceneries around view area were reset"))?;
            // Its staff row, a deliberate deviation (design §2, D-staff-audit).
            staff_rank::used(
                cx,
                player,
                "resetcrystal",
                None,
                &[
                    Obj::from("reset".to_string()),
                    Obj::from("sceneries".to_string()),
                    Obj::from("in".to_string()),
                    Obj::from("view".to_string()),
                ],
            )?;
        }
        Ok(())
    }
}
impl OpInvTrigger for ResetCrystal {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            ResetCrystal::do_reset_crystal(cx, player, true).await?;
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        // staff_item_resetcrystal off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
        return Ok((player.has_elevated_priveledges(cx)? && staff_rank::item(cx, player, "resetcrystal")?)
            && (item.get_catalog_id(cx)? == ItemId::RESETCRYSTAL.id()));
    }
}
impl UseLocTrigger for ResetCrystal {
    fn on_use_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        game_object: GameObject,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("Scenery id: {}", game_object.get_id(cx)?)),
            )?;
            let opt: i32 = multi_player_strs(cx, player, &["Reset scenery", "Cancel"]).await?;
            if opt == 0 {
                player.reset_scenery(cx, Some(game_object))?;
                player.message(cx, Some("The scenery was reset"))?;
                // Its staff row, a deliberate deviation (design §2, D-staff-audit).
                staff_rank::used(
                    cx,
                    player,
                    "resetcrystal",
                    None,
                    &[
                        Obj::from("reset".to_string()),
                        Obj::from("scenery".to_string()),
                        Obj::from(game_object.get_id(cx)?),
                        Obj::from(game_object.get_x(cx)?),
                        Obj::from(game_object.get_y(cx)?),
                    ],
                )?;
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, game_object: GameObject, item: Item) -> Result<bool> {
        // staff_item_resetcrystal off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
        return Ok((player.has_elevated_priveledges(cx)? && staff_rank::item(cx, player, "resetcrystal")?)
            && (item.get_catalog_id(cx)? == ItemId::RESETCRYSTAL.id()));
    }
}
impl UseNpcTrigger for ResetCrystal {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.player_server_message(cx, MessageType::QUEST, Some(&format!("NPC id: {}", npc.get_id(cx)?)))?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("NPC instance id: {}", npc.get_index(cx)?)),
            )?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "NPC UUID: {}",
                    match npc.get_uuid(cx)? {
                        Some(x) => x.to_java_string(cx)?,
                        None => "null".to_string(),
                    }
                )),
            )?;
            let opt: i32 = multi_player_strs(cx, player, &["Smite", "Cancel"]).await?;
            if opt == 0 {
                ResetCrystal::smite_npc(cx, player, npc)?;
                player.message(cx, Some("The npc was smited"))?;
                // Its staff row, a deliberate deviation (design §2, D-staff-audit).
                staff_rank::used(
                    cx,
                    player,
                    "resetcrystal",
                    None,
                    &[
                        Obj::from("smite".to_string()),
                        Obj::from("npc".to_string()),
                        Obj::from(npc.get_id(cx)?),
                        Obj::from(npc.get_index(cx)?),
                    ],
                )?;
            }
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        // staff_item_resetcrystal off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
        return Ok((player.has_elevated_priveledges(cx)? && staff_rank::item(cx, player, "resetcrystal")?)
            && (item.get_catalog_id(cx)? == ItemId::RESETCRYSTAL.id()));
    }
}
