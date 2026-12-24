// Translated from fastrsc/content/plugins/authentic/itemactions/Cactus.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Cactus {
    me: Weak<Cactus>,
}
impl Cactus {
    pub fn new(cx: &Cx) -> Result<Rc<Cactus>> {
        Ok(Rc::new_cyclic(|me| Cactus { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Cactus> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseLocTrigger for Cactus {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 35) && (item.get_catalog_id(cx)? == ItemId::KNIFE.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? != ItemId::KNIFE.id() {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
            player.message(cx, Some("You use your woodcutting skill to extract some water from the cactus."))?;
            let skins: Arr<i32> = arr![
                ItemId::WATER_SKIN_MOSTLY_FULL.id(),
                ItemId::WATER_SKIN_MOSTLY_EMPTY.id(),
                ItemId::WATER_SKIN_MOUTHFUL_LEFT.id(),
                ItemId::EMPTY_WATER_SKIN.id(),
            ];
            thinkbubble(cx, Some(item))?;
            delay(cx, 2).await?;
            for s in skins.to_vec() {
                let to_remove: Item = Item::new_i32_i32(cx, s, 1)?;
                if player.get_carried_items(cx)?.remove(cx, Some(to_remove))? > ((-1) as i64) {
                    let fail: bool = formulae::cut_cacti(cx)?;
                    if fail {
                        player.message(cx, Some("You make a mistake and fail to fill your waterskin."))?;
                        player.inc_exp(cx, skill::woodcutting(cx)?.id(cx)?, 4, true)?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new_i32_i32(cx, s, 1)?))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You collect some precious water in your waterskin."))?;
                    // Add new skin to inventory
                    let mut new_skin: i32 = ItemId::EMPTY_WATER_SKIN.id();
                    if s == ItemId::WATER_SKIN_MOSTLY_FULL.id() {
                        new_skin = ItemId::FULL_WATER_SKIN.id();
                    } else {
                        new_skin = s - 1; // More full is one less id number
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32(cx, new_skin, 1)?))?;
                    // Add dried cacti
                    let loc: Option<Point> = object.get_location(cx)?;
                    let cacti: Option<GameObject> = Some(GameObject::new(cx, player.get_world(cx)?, loc, 1028, 0, 0)?);
                    player.get_world(cx)?.register_game_object(cx, cacti)?;
                    // Remove healthy cacti
                    player.get_world(cx)?.unregister_game_object(cx, Some(object))?;
                    player.inc_exp(cx, skill::woodcutting(cx)?.id(cx)?, 100, true)?; // Woodcutting XP
                    // Swap cacti back after 30 seconds.
                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                        cx,
                        Some(
                            SingleEvent::new_with(
                                cx,
                                player.get_world(cx)?,
                                None,
                                nn(&config(cx)?)?.game_tick(cx)? * 50,
                                "Cactus Respawn",
                                Rc::new(CactusAnon1 {
                                    outer: self.rc(),
                                    cacti: cacti.clone(),
                                    player: player.clone(),
                                    loc: loc.clone(),
                                }),
                            )?
                            .into(),
                        ),
                    )?;
                } else {
                    continue; // None of this skin in the inventory, try next.
                }
                return Ok(()); // Completed action
            }
            player.message(cx, Some("You need to have a non-full waterskin to contain the fluid."))?;
            Ok(())
        })
    }
}
pub struct CactusAnon1 {
    outer: Rc<Cactus>,
    cacti: Option<GameObject>,
    player: Player,
    loc: Option<Point>,
}
impl SingleEventHooks for CactusAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        if self.cacti.is_some() {
            self.player
                .get_world(cx)?
                .register_game_object(cx, Some(GameObject::new(cx, self.player.get_world(cx)?, self.loc, 35, 0, 0)?))?;
            self.player.get_world(cx)?.unregister_game_object(cx, self.cacti)?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.itemactions.Cactus$1"
    }
}
