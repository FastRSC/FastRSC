// Translated from fastrsc/content/plugins/authentic/defaults/Default.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::defaults::door_action::DoorAction;
use crate::plugins::authentic::defaults::ladders::Ladders;
use fastrsc_content_api::api::constants::spells::Spells;
use fastrsc_content_api::api::external::spell_def::SpellDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::struct_::equip_request::EquipRequest;
use fastrsc_content_api::api::model::struct_::unequip_request::UnequipRequest;
use fastrsc_content_api::api::plugins::default_handler::DefaultHandler;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::attack_player_trigger::AttackPlayerTrigger;
use fastrsc_content_api::api::plugins::triggers::cat_growth_trigger::CatGrowthTrigger;
use fastrsc_content_api::api::plugins::triggers::command_trigger::CommandTrigger;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::escape_npc_trigger::EscapeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_death_trigger::PlayerDeathTrigger;
use fastrsc_content_api::api::plugins::triggers::player_killed_player_trigger::PlayerKilledPlayerTrigger;
use fastrsc_content_api::api::plugins::triggers::player_login_trigger::PlayerLoginTrigger;
use fastrsc_content_api::api::plugins::triggers::player_logout_trigger::PlayerLogoutTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_player_trigger::PlayerRangePlayerTrigger;
use fastrsc_content_api::api::plugins::triggers::remove_obj_trigger::RemoveObjTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_inv_trigger::SpellInvTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_loc_trigger::SpellLocTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_player_trigger::SpellPlayerTrigger;
use fastrsc_content_api::api::plugins::triggers::startup_trigger::StartupTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::timed_event_trigger::TimedEventTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_obj_trigger::UseObjTrigger;
use fastrsc_content_api::api::plugins::triggers::use_player_trigger::UsePlayerTrigger;
use fastrsc_content_api::api::plugins::triggers::wear_obj_trigger::WearObjTrigger;
use fastrsc_content_api::api::plugins::triggers::wine_ferment_trigger::WineFermentTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::attack_player::AttackPlayer;
use fastrsc_content_common::plugins::shared::drop_object::DropObject;

/*
 * We do not need to block, as everything that is not handled has a default here
 */
/// The static fields of `Default` that are no constants, one set per world.
pub struct DefaultStatics {
    pub doors: Field<Rc<DoorAction>>,
    pub ladders: Field<Rc<Ladders>>,
}
impl Statics for DefaultStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_doors: Rc<DoorAction> = DoorAction::new(cx)?;
        #[allow(unused_mut)]
        let mut st_ladders: Rc<Ladders> = Ladders::new(cx)?;
        Ok(DefaultStatics { doors: Field::new(st_doors), ladders: Field::new(st_ladders) })
    }
}
pub struct Default {
    me: Weak<Default>,
}
impl Default {
    pub fn new(cx: &Cx) -> Result<Rc<Default>> {
        Ok(Rc::new_cyclic(|me| Default { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Default> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl DefaultHandler for Default {}
impl AttackNpcTrigger for Default {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.set_last_tile_clicked(cx, None)?;
            player.start_combat(cx, Some(affectedmob.into()))?;
            if nn(&config(cx)?)?.want_parties(cx)? {
                if player.get_party(cx)?.is_some() {
                    nn(&player.get_party(cx)?)?.send_party(cx)?;
                }
            }
            Ok(())
        })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, affectedmob: Npc) -> Result<bool> {
        return Ok(false);
    }
}
impl AttackPlayerTrigger for Default {
    fn on_attack_player<'a>(&'a self, cx: &'a Cx, player: Player, affected_mob: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&affected_mob.get_location(cx)?)?.in_bounds(cx, 220, 107, 224, 111)? {
                // mage arena block real rsc.
                player.message(cx, Some("Here kolodion protects all from your attack"))?;
                player.face(cx, Some(affected_mob.into()))?; // TODO: not necessary to do this if the walk handler would do it for us.
                return Ok(());
            }
            if AttackPlayer::attack_prevented(cx, player, affected_mob).await? {
                return Ok(());
            }
            player.start_combat(cx, Some(affected_mob.into()))?;
            if nn(&config(cx)?)?.want_parties(cx)? {
                if player.get_party(cx)?.is_some() {
                    nn(&player.get_party(cx)?)?.send_party(cx)?;
                }
            }
            Ok(())
        })
    }
    fn block_attack_player(&self, cx: &Cx, player: Player, affected_mob: Player) -> Result<bool> {
        return Ok(false);
    }
}
impl CatGrowthTrigger for Default {
    fn on_cat_growth<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_cat_growth(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
impl CommandTrigger for Default {
    fn on_command<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        cmd: String,
        args: Arr<Option<String>>,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_command(&self, cx: &Cx, player: Player, cmd: String, args: Arr<Option<String>>) -> Result<bool> {
        return Ok(false);
    }
}
impl DropObjTrigger for Default {
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // TODO: For runescript compatibility, all of the calls to getCurrentAction/setCurrentAction should be done in the drop handler.
            // Get the amount to drop from our temporary item construct.
            let amount_to_drop: i32 = item.get_amount(cx)?;
            DropObject::batch_drop(cx, player, Some(item), from_inventory, amount_to_drop, amount_to_drop, inv_index)
                .await?;
            Ok(())
        })
    }
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(false);
    }
}
impl EscapeNpcTrigger for Default {
    fn on_escape_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_escape_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(false);
    }
}
impl KillNpcTrigger for Default {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(false);
    }
}
impl OpBoundTrigger for Default {
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if cx.statics::<DefaultStatics>()?.doors.get().block_wall_object_action(cx, obj, click, player)? {
                cx.statics::<DefaultStatics>()?.doors.get().on_wall_object_action(cx, obj, click, player).await?;
            } else {
                player.message(cx, Some("Nothing interesting happens"))?;
            }
            Ok(())
        })
    }
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(false);
    }
}
impl OpInvTrigger for Default {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Nothing interesting happens"))?;
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(false);
    }
}
impl OpLocTrigger for Default {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if cx.statics::<DefaultStatics>()?.doors.get().block_object_action(cx, obj, command.clone(), player)? {
                cx.statics::<DefaultStatics>()?.doors.get().on_object_action(cx, obj, command.clone(), player).await?;
            } else if cx.statics::<DefaultStatics>()?.ladders.get().block_object_action(
                cx,
                obj,
                command.clone(),
                player,
            )? {
                cx.statics::<DefaultStatics>()?
                    .ladders
                    .get()
                    .on_object_action(cx, obj, command.clone(), player)
                    .await?;
            } else {
                player.message(cx, Some("Nothing interesting happens"))?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(false);
    }
}
impl OpNpcTrigger for Default {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        return Ok(false);
    }
}
impl PlayerDeathTrigger for Default {
    fn on_player_death<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_player_death(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
impl PlayerKilledPlayerTrigger for Default {
    fn on_player_killed_player<'a>(&'a self, cx: &'a Cx, killer: Player, killed: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_player_killed_player(&self, cx: &Cx, killer: Player, killed: Player) -> Result<bool> {
        return Ok(false);
    }
}
impl PlayerLoginTrigger for Default {
    fn on_player_login<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_player_login(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
impl PlayerLogoutTrigger for Default {
    fn on_player_logout<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_player_logout(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
impl PlayerRangeNpcTrigger for Default {
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(false);
    }
}
impl PlayerRangePlayerTrigger for Default {
    fn on_player_range_player<'a>(&'a self, cx: &'a Cx, player: Player, affected_mob: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_player_range_player(&self, cx: &Cx, player: Player, affected_mob: Player) -> Result<bool> {
        return Ok(false);
    }
}
impl RemoveObjTrigger for Default {
    fn on_remove_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        request: UnequipRequest,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let _ = nn(&request.player(cx)?)?
                .get_carried_items(cx)?
                .get_equipment(cx)?
                .unequip_item_unequip_request(cx, request)?;
            Ok(())
        })
    }
    fn block_remove_obj(&self, cx: &Cx, player: Player, inv_index: i32, request: UnequipRequest) -> Result<bool> {
        return Ok(false);
    }
}
impl SpellInvTrigger for Default {
    fn on_spell_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item_id: i32,
        spell_enum: Spells,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_spell_inv(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item_id: i32,
        spell_enum: Spells,
    ) -> Result<bool> {
        return Ok(false);
    }
}
impl SpellLocTrigger for Default {
    fn on_spell_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        obj: GameObject,
        spell: SpellDef,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_spell_loc(&self, cx: &Cx, player: Player, obj: GameObject, spell: SpellDef) -> Result<bool> {
        return Ok(false);
    }
}
impl SpellNpcTrigger for Default {
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(false);
    }
}
impl SpellPlayerTrigger for Default {
    fn on_spell_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        affected_player: Player,
        spell_enum: Spells,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_spell_player(&self, cx: &Cx, player: Player, affected_player: Player, spell_enum: Spells) -> Result<bool> {
        return Ok(false);
    }
}
impl StartupTrigger for Default {
    fn on_startup<'a>(&'a self, cx: &'a Cx) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_startup(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
}
impl TakeObjTrigger for Default {
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.set_last_tile_clicked(cx, None)?;
            let _ = player.ground_item_take(cx, i)?;
            Ok(())
        })
    }
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(false);
    }
}
impl TalkNpcTrigger for Default {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(
                cx,
                Some(&format!(
                    "The {} does not appear interested in talking",
                    jstr(&nn(&n.get_def(cx)?)?.get_name(cx)?)
                )),
            )?;
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(false);
    }
}
impl TimedEventTrigger for Default {
    fn on_timed_event<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default action
        })
    }
    fn block_timed_event(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
impl UseBoundTrigger for Default {
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, owner: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if cx.statics::<DefaultStatics>()?.doors.get().block_inv_use_on_wall_object(
                cx,
                object,
                Some(item),
                owner,
            )? {
                cx.statics::<DefaultStatics>()?.doors.get().on_inv_use_on_wall_object(cx, object, item, owner).await?;
            } else {
                owner.message(cx, Some("Nothing interesting happens"))?;
            }
            Ok(())
        })
    }
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(false);
    }
}
impl UseInvTrigger for Default {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Nothing interesting happens"))?;
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(false);
    }
}
impl UseLocTrigger for Default {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, owner: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if cx.statics::<DefaultStatics>()?.doors.get().block_inv_use_on_wall_object(
                cx,
                object,
                Some(item),
                owner,
            )? {
                cx.statics::<DefaultStatics>()?.doors.get().on_inv_use_on_wall_object(cx, object, item, owner).await?;
            } else {
                owner.message(cx, Some("Nothing interesting happens"))?;
                //System.out.println("InvUseOnObject unhandled: item " + item.getID() + " used with object: " + object.getID());
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(false);
    }
}
impl UseNpcTrigger for Default {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Nothing interesting happens"))?;
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(false);
    }
}
impl UseObjTrigger for Default {
    fn on_use_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem, my_item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Nothing interesting happens"))?;
            Ok(())
        })
    }
    fn block_use_obj(&self, cx: &Cx, player: Player, item: GroundItem, my_item: Item) -> Result<bool> {
        return Ok(false);
    }
}
impl UsePlayerTrigger for Default {
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        other_player: Player,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Nothing interesting happens"))?;
            Ok(())
        })
    }
    fn block_use_player(&self, cx: &Cx, player: Player, other_player: Player, item: Item) -> Result<bool> {
        return Ok(false);
    }
}
impl WearObjTrigger for Default {
    fn on_wear_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        request: EquipRequest,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let _ = nn(&request.player(cx)?)?.get_carried_items(cx)?.get_equipment(cx)?.equip_item(cx, request)?;
            Ok(())
        })
    }
    fn block_wear_obj(&self, cx: &Cx, player: Player, inv_index: i32, request: EquipRequest) -> Result<bool> {
        return Ok(false);
    }
}
impl WineFermentTrigger for Default {
    fn on_wine_ferment<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // No default actions
        })
    }
    fn block_wine_ferment(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
