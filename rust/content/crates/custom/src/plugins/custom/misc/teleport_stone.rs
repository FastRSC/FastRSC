// Translated from fastrsc/content/plugins/custom/misc/TeleportStone.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct TeleportStone {
    me: Weak<TeleportStone>,
    // Pretty sure this item doesn't even exist.
    pub teleport_stone: Field<i32>,
}
impl TeleportStone {
    pub fn new(cx: &Cx) -> Result<Rc<TeleportStone>> {
        #[allow(unused_mut)]
        let mut this_teleport_stone: i32 = 2107;
        Ok(Rc::new_cyclic(|me| TeleportStone { me: me.clone(), teleport_stone: Field::new(this_teleport_stone) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TeleportStone> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for TeleportStone {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == self.teleport_stone.get());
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
            if item.get_catalog_id(cx)? == self.teleport_stone.get() {
                mes(cx, &["the stone starts shaking..."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("a magical portal opens up, where would you like to go?"))?;
                delay(cx, 4).await?;
                let tele_loc: Arr<Option<String>> = arr![
                    Some("Lumbridge".to_string()),
                    Some("Draynor".to_string()),
                    Some("Falador".to_string()),
                    Some("Edgeville".to_string()),
                    Some("Varrock".to_string()),
                    Some("Alkharid".to_string()),
                    Some("Karamja".to_string()),
                    Some("Yanille".to_string()),
                    Some("Ardougne".to_string()),
                    Some("Catherby".to_string()),
                    Some("Seers".to_string()),
                    Some("Gnome Stronghold".to_string()),
                    Some("Stay here".to_string()),
                ];
                let menu: i32 = multi_player_strs(cx, player, &tele_loc.to_vec()).await?;
                // The stone, which nothing checks before, may be gone by the end of the menu, a deliberate deviation (design §2, U182).
                if !ifheld(cx, player, self.teleport_stone.get(), 1)? {
                    return Ok(());
                }
                //if (p.getLocation().inWilderness() && System.currentTimeMillis() - p.getCombatTimer() < 10000) {
                //	p.message("You need to stay out of combat for 10 seconds before using a teleport.");
                //	return;
                //}
                if (((nn(&player.get_location(cx)?)?.wilderness_level(cx)? >= 30)
                    || nn(&player.get_location(cx)?)?.is_in_fisher_king_realm(cx)?)
                    || nn(&player.get_location(cx)?)?.is_inside_grand_tree_ground(cx)?)
                    || (nn(&player.get_location(cx)?)?.in_mod_room(cx)? && (!player.is_admin(cx)?))
                {
                    player.message(cx, Some("A mysterious force blocks your teleport!"))?;
                    player.message(cx, Some("You can't use this teleport after level 30 wilderness"))?;
                    return Ok(());
                }
                if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::ANA_IN_A_BARREL.id())? > 0
                {
                    mes(cx, &["You can't teleport while holding Ana,"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["It's just too difficult to concentrate."])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KARAMJA_RUM.id())?
                    && (nn(&player.get_location(cx)?)?.in_karamja(cx)?)
                {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KARAMJA_RUM.id())?))?;
                }
                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())? {
                    player.message(cx, Some("the plague sample is too delicate..."))?;
                    player.message(cx, Some("it disintegrates in the crossing"))?;
                    while player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())?
                        > 0
                    {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?))?;
                    }
                }
                match menu {
                    -1 => {
                        // stop them.
                        return Ok(());
                    }
                    0 => {
                        // lumb
                        player.teleport(cx, 125, 648)?;
                    }
                    1 => {
                        // dray
                        player.teleport(cx, 214, 632)?;
                    }
                    2 => {
                        // falla
                        player.teleport(cx, 304, 542)?;
                    }
                    3 => {
                        // edge
                        player.teleport(cx, 223, 447)?;
                    }
                    4 => {
                        // varrock
                        player.teleport(cx, 122, 509)?;
                    }
                    5 => {
                        // alkharid
                        player.teleport(cx, 85, 691)?;
                    }
                    6 => {
                        // Karamja
                        player.teleport(cx, 372, 706)?;
                    }
                    7 => {
                        // Yanille
                        player.teleport(cx, 583, 747)?;
                    }
                    8 => {
                        // Ardougne
                        player.teleport(cx, 557, 606)?;
                    }
                    9 => {
                        // Catherby
                        player.teleport(cx, 442, 503)?;
                    }
                    10 => {
                        // Seers
                        player.teleport(cx, 493, 456)?;
                    }
                    11 => {
                        // Gnome Stronghold
                        player.teleport(cx, 703, 481)?;
                    }
                    12 => {
                        return Ok(());
                    }
                    _ => {}
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, self.teleport_stone.get())?))?;
                delay_none(cx).await?;
                player.message(cx, Some(&format!("You landed in {}", jstr(&tele_loc.get(menu)?))))?;
            }
            Ok(())
        })
    }
}
