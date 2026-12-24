// Translated from fastrsc/content/plugins/custom/misc/PeelingTheOnionItems/OgreRecipes.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct OgreRecipes {
    me: Weak<OgreRecipes>,
}
impl OgreRecipes {
    pub fn new(cx: &Cx) -> Result<Rc<OgreRecipes>> {
        Ok(Rc::new_cyclic(|me| OgreRecipes { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<OgreRecipes> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for OgreRecipes {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            action_sender::send_box(cx, Some(player), &"@lre@Classic Ogre Recipes% %@yel@Weedrat stew:@whi@ First catch a weedrat. Boil entire rat in swamp water for 20 to 40 minutes with onions and swamp greens. Alternatively, rotisserie 40 to 60 minutes.%@yel@Spider cotton-candy:@whi@ Take a stick to a spiderweb and rotate until the spiderweb completely wraps around the stick several times. Best if spiders and their eggs in the web.%@yel@Swamplarva:@whi@ Turn over some rocks, you'll find delicious grubs. These should be eaten live.%@yel@Onions:@whi@ Always a great snack. These can be boiled in a stew or eaten raw.%@yel@Wormstuffed pumpkin:@whi@ Cut open the top of a pumpkin and stick some redvine worms inside. Enjoy.%@yel@Eyeballs:@whi@ All varieties are delicious. However, fish heads can be gathered in mass quantities near human settlements, as they usually waste them. It's also easily possible to catch your own fish, e.g. by farting underwater.%".to_string(), true)?;
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::OGRE_RECIPES.id());
    }
}
