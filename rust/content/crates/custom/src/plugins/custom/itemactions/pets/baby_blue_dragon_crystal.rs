// Translated from fastrsc/content/plugins/custom/itemactions/pets/BabyBlueDragonCrystal.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::ext::java::lang::system;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BabyBlueDragonCrystal {
    me: Weak<BabyBlueDragonCrystal>,
    pub pet_owner_a: Field<Option<Player>>,
}
impl BabyBlueDragonCrystal {
    pub fn new(cx: &Cx) -> Result<Rc<BabyBlueDragonCrystal>> {
        #[allow(unused_mut)]
        let mut this_pet_owner_a: Option<Player> = None;
        Ok(Rc::new_cyclic(|me| BabyBlueDragonCrystal { me: me.clone(), pet_owner_a: Field::new(this_pet_owner_a) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BabyBlueDragonCrystal> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn handle_baby_blue_dragon(&self, cx: &Cx, player: Player, item: Item, command: String) -> Result<()> {
        if nn(&config(cx)?)?.debug(cx)? {
            system::out(cx)?.println(cx, "Pet spawn attempt")?;
        }
        if nn(&config(cx)?)?.want_pets(cx)? {
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::A_RED_CRYSTAL.id())? {
                if fastrsc_java::string::equals_ignore_case(&command, "inspect") {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::A_GLOWING_RED_CRYSTAL.id())? {
                        player.message(cx, Some("You may only summon one pet at a time!"))?;
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }
    pub fn block_player_login(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(true);
    }
}
impl OpInvTrigger for BabyBlueDragonCrystal {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(fastrsc_java::string::equals_ignore_case(&command, "inspect"));
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            //if (getConfig().DEBUG)
            system::out(cx)?.println(cx, "Pet item clicked")?;
            let id: i32 = item.get_catalog_id(cx)?;
            if id == ItemId::A_RED_CRYSTAL.id() {
                if nn(&config(cx)?)?.want_pets(cx)? {
                    self.handle_baby_blue_dragon(cx, player, item, command.clone())?;
                } else {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
//public class BabyBlueDragonCrystal implements OpInvTrigger, PlayerLoginTrigger {
/*@Override
public void onPlayerLogin(Player player) {
    if (player.getCarriedItems().hasCatalogID(ItemId.A_GLOWING_RED_CRYSTAL.id())) {
        if (player.getCarriedItems().remove(new Item(ItemId.A_GLOWING_RED_CRYSTAL.id())) != -1) {
            player.getCarriedItems().remove(new Item(ItemId.A_GLOWING_RED_CRYSTAL.id()));
            player.getCarriedItems().getInventory().add(new Item(ItemId.A_RED_CRYSTAL.id()));
        }
    }
}*/
