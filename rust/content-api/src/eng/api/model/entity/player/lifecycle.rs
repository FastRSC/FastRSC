//! The facade Player's members over the player's life (model/entity/player/Player.java): its saves and its
//! unregister, its client version, its morphs into scenery and out of an NPC's look, the tutorial's skip and the check
//! of what it wears.

use crate::api::constants::item_id::ItemId;
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::container::item::Item;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::player::player::Player;
use crate::api::model::entity::unregister_forcefulness::UnregisterForcefulness;
use crate::api::model::menu_option_listener::MenuOptionListener;
use crate::api::model::struct_::unequip_request::UnequipRequest;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, FacadeRun, Run};
use crate::eng::api::model::container::equipment;
use crate::eng::api::model::entity::game_object as game_objects;
use crate::eng::api::model::entity::player::player as players;
use crate::eng::api::model::point;
use crate::eng::objects::WearRequest;
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result, Throwable};
use crate::handle::Handle;
use fastrsc_java::string as jstr;
use fastrsc_server::content::{Datum, Trigger, TriggerKind};
use fastrsc_server::model::player::player::Force;
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::persist::login_history::End;
use std::cell::Cell;
use std::rc::Rc;

/// `Player.save(logout, force)` (Player.java:2706-2716): none while one is queued, unless forced; the save queued at
/// once by the world's `queueSave` (`GameWorld::queue_save`), the engine's. A logout's save is the engine's own logout.
pub(crate) fn save(cx: &Cx, this: Player, logout: bool, force: bool) -> Result<()> {
    let p = handles::player_id(this)?;
    if logout {
        return Err(Fault::from(fastrsc_server::not_built::unreachable(
            "content saves only outside a logout (Admins.java:456); a logout's save is the engine's",
        )));
    }
    engine(cx, |w: &mut GameWorld| {
        let player = w.player_mut(p);
        if player.saving && !force {
            return Ok(());
        }
        player.saving = true;
        let queue = w.queue_save.clone();
        queue(w, p)
    })
}

/// `Player.unregister(force, reason)` (Player.java:972-978): one request at a time, decided at the tick's logout phase
/// as the engine's are; the reason is only logged (UnregisterRequest.java:46), and kept by the login history, whose
/// end it names by its words: a ban's or a kick's, else none known.
pub(crate) fn unregister(cx: &Cx, this: Player, force: UnregisterForcefulness, reason: &str) -> Result<()> {
    let p = handles::player_id(this)?;
    let force = match force {
        UnregisterForcefulness::FAIL_IN_COMBAT => Force::FailInCombat,
        UnregisterForcefulness::WAIT_UNTIL_COMBAT_ENDS => Force::WaitUntilCombatEnds,
        UnregisterForcefulness::FORCED => Force::Forced,
    };
    let words = jstr::to_lower_case(reason);
    let end = if words.contains("banned") {
        End::Banned
    } else if words.contains("kicked") {
        End::Kicked
    } else {
        End::Unknown
    };
    world(cx, |w: &mut GameWorld| w.player_mut(p).unregister_with(force, Some(end), Some(reason.to_string())));
    Ok(())
}

/// `Player.setClientVersion` (Player.java:3948-3950): the version, and with it the protocol the player is served in,
/// the engine's. A version of no protocol family is refused, a deliberate deviation (design §2, U116): the player is
/// told it is out of range, and the plugin ends there, so `::setversion` neither claims the switch nor stores the
/// version for the next login.
pub(crate) fn set_client_version(cx: &Cx, this: Player, cv: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    let set = engine(cx, |w| {
        let image = w.image.clone();
        w.player_mut(p).set_client_version(&image, cv)
    })?;
    if !set {
        this.message(cx, Some("The requested client version is out of bounds of what we think your client could be."))?;
        return Err(Fault::with(Throwable::ScriptEnd, "a client version of no protocol family"));
    }
    Ok(())
}

/// `Player.setSuspiciousPlayer` (Player.java:2185-2192): the flag and a log line; the IP ban after it is commented
/// out upstream.
pub(crate) fn set_suspicious_player(cx: &Cx, this: Player, suspicious: bool, reason: &str) -> Result<()> {
    let p = handles::player_id(this)?;
    let mut flagged = cx.content().suspicious.borrow_mut();
    if suspicious {
        flagged.insert(p);
    } else {
        flagged.remove(&p);
    }
    drop(flagged);
    let name = this.get_username(cx)?;
    world(cx, |w: &mut GameWorld| w.log(&format!("player {name} suspicious for {reason}")));
    Ok(())
}

/// `Player.getMenuHandler`: the open option menu, content's `MenuOptionListener` (the only menu there is), null for
/// none. Content only tells it from null (DemonSlayer.java:1275), so each call's view is a new object.
pub(crate) fn get_menu_handler(cx: &Cx, this: Player) -> Result<Option<MenuOptionListener>> {
    let p = handles::player_id(this)?;
    if !world(cx, |w: &mut GameWorld| w.player(p).menu_handler.is_some()) {
        return Ok(None);
    }
    Ok(Some(cx.content().heap.alloc(OpenMenu { owner: p })))
}

/// A view of a player's open menu.
struct OpenMenu {
    #[allow(dead_code)]
    owner: PlayerId,
}

/// `Player.exitMorph` (Player.java:4061-4086): the player's own look, then each worn item's sprite over it, from the
/// equipment tab or the inventory.
pub(crate) fn exit_morph(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| w.player_mut(p).impersonation.npc = None);
    for i in 0..12 {
        let sprite = world(cx, |w: &mut GameWorld| {
            let player = w.player(p);
            match i {
                0 => player.head_sprite,
                1 => player.body_sprite,
                2 => 3,
                _ => 0,
            }
        });
        players::player_update_worn_items_i32_i32(cx, this, i, sprite)?;
    }
    let tab = world(cx, |w: &mut GameWorld| w.config.custom.want_equipment_tab);
    let worn: Vec<(i32, i32, i32)> = engine(cx, |w| {
        let player = w.player(p);
        let items: Vec<_> = if tab {
            player.equipment.iter().flatten().cloned().collect()
        } else {
            player.inventory.iter().filter(|i| i.wielded()).cloned().collect()
        };
        let mut worn = Vec::new();
        for i in items {
            let d =
                fastrsc_server::player::items::def(w, i.id()).ok_or_else(fastrsc_server::fault::Fault::null_pointer)?;
            if !tab || d.worn_item_index < 12 {
                worn.push((d.worn_item_index, d.appearance_id, d.wearable_id));
            }
        }
        Ok(worn)
    })?;
    for (position, appearance, wearable) in worn {
        players::player_update_worn_items_i32_i32_i32_bool(cx, this, position, appearance, wearable, true)?;
    }
    world(cx, |w: &mut GameWorld| w.player_mut(p).appearance_changed = true);
    Ok(())
}

/// `Player.setSceneryMorph` (Player.java:4393-4400): the scenery the player walks as from now on, the engine's;
/// leaving it puts back the scenery the player stands on.
pub(crate) fn set_scenery_morph(cx: &Cx, this: Player, id: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| w.player_mut(p).scenery_morph = id);
    if id < 0 {
        let existing = standing_on(cx, this)?;
        if let Some(o) = existing
            && o.get_type(cx)? != 1
        {
            reset_scenery(cx, o)?;
        }
    }
    Ok(())
}

/// `Player.resetSceneryMorph` (Player.java:4402-4405).
pub(crate) fn reset_scenery_morph(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    if world(cx, |w: &mut GameWorld| w.player(p).scenery_morph) >= 0 {
        set_scenery_morph(cx, this, -1)?;
    }
    Ok(())
}

/// `getViewArea().getGameObject(getLocation())`.
fn standing_on(cx: &Cx, this: Player) -> Result<Option<GameObject>> {
    let area = this.get_view_area(cx)?.ok_or_else(Fault::null)?;
    area.get_game_object_point(cx, this.get_location(cx)?)
}

/// `Player.doSceneryMorphWalk` (Player.java:2970-2977), which the engine runs before a morphed player moves: the
/// scenery on the tile left put back, the morph's on the tile reached.
pub(crate) fn do_scenery_morph_walk(cx: &Cx, this: Player, x: i32, y: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    if let Some(morph) = standing_on(cx, this)? {
        reset_scenery(cx, morph)?;
    }
    let id = world(cx, |w: &mut GameWorld| w.player(p).scenery_morph);
    let w = this.get_world(cx)?;
    let made = game_objects::game_object_new(cx, w, Some(point::of(x, y)), id, 0, 0)?;
    w.register_game_object(cx, Some(made))
}

/// `Player.resetScenery` (Player.java:4407-4421): back to the scenery the world booted with on its tile, or gone where
/// it booted with none. A piece already as booted is left.
pub(crate) fn reset_scenery(cx: &Cx, o: GameObject) -> Result<()> {
    let loc = o.get_loc(cx)?;
    let (x, y) = (loc.get_x(cx)?, loc.get_y(cx)?);
    let initial = world(cx, |w: &mut GameWorld| scenery_loc(w, x, y));
    if initial != o.get_id(cx)? {
        let w = o.get_world(cx)?;
        if initial != -1 {
            let replace = game_objects::game_object_new(
                cx,
                w,
                o.get_location(cx)?,
                initial,
                o.get_direction(cx)?,
                o.get_type(cx)?,
            )?;
            crate::eng::api::plugins::functions::changeloc_game_object_game_object(cx, Some(o), Some(replace))?;
        } else {
            w.unregister_game_object(cx, Some(o))?;
        }
    }
    Ok(())
}

/// `World.getSceneryLoc` (World.java:631-641): the scenery (not boundary) the world booted with on the tile, the last
/// one its files name there; -1 for none.
fn scenery_loc(w: &GameWorld, x: i32, y: i32) -> i32 {
    w.image.spawns.scenery.iter().rfind(|o| o.r#type == 0 && o.x == x && o.y == y).map_or(-1, |o| o.id)
}

/// `Player.skipTutorial` (Player.java:4105-4139): off tutorial island where the skip is offered, out of combat and not
/// busy: the tutorial key gone, the respawn tile, the tutorial's items where the world gives them, the line, the
/// tutorial flag, and the global chat notice fifteen seconds on, an event of no one's.
pub(crate) fn skip_tutorial(cx: &Cx, this: Player) -> Result<bool> {
    let on = this.get_location(cx)?.ok_or_else(Fault::null)?.on_tutorial_island(cx)?;
    let (show, gives, rx, ry, tick) = world(cx, |w: &mut GameWorld| {
        let c = &w.config.custom;
        (
            c.show_tutorial_skip_option,
            c.skip_tutorial_gives_items,
            c.respawn_location_x,
            c.respawn_location_y,
            w.game_tick,
        )
    });
    if !(on && show) {
        return Ok(false);
    }
    if this.in_combat(cx)? {
        this.message(cx, Some("You cannot do that whilst fighting!"))?;
        return Ok(false);
    }
    if this.is_busy(cx)? {
        return Ok(false);
    }
    let cache = this.get_cache(cx)?;
    if cache.has_key(cx, Some("tutorial"))? {
        cache.remove(cx, Some("tutorial"))?;
    }
    this.teleport_i32_i32_bool(cx, rx, ry, false)?;
    if gives {
        give_tutorial_items(cx, this)?;
    }
    this.message(cx, Some("Skipped tutorial, welcome to Lumbridge"))?;
    crate::eng::api::net::rsc::action_sender::send_player_on_tutorial(cx, this)?;
    // A DelayedEvent of no one's: 15 s as ticks rounded up (DelayedEvent.java:15-17).
    let ticks = i64::from((15000.0 / f64::from(tick)).ceil() as i32);
    let made: GameTickEvent = event::make(
        cx,
        None,
        ticks,
        "TellAboutGlobalChat",
        DuplicationStrategy::ALLOW_MULTIPLE,
        Run::Facade(Rc::new(TellAboutGlobalChat { player: this })),
    )?;
    event::add(cx, made.0)?;
    Ok(true)
}

/// `Player$1` (Player.java:4127-4133), which keeps the player object that skipped.
struct TellAboutGlobalChat {
    player: Player,
}

impl FacadeRun for TellAboutGlobalChat {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.model.entity.player.Player$1"
    }

    fn rng_name(&self) -> &'static str {
        "TellAboutGlobalChat"
    }

    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        self.player
            .get_social(cx)?
            .ok_or_else(Fault::null)?
            .message_player_off_tutorial_if_they_are_eligible_for_global_chat(cx, Some(self.player))?;
        event::stop(cx, this)
    }
}

/// `Player.giveTutorialItems` (Player.java:4141-4202): each item the player has neither carried nor banked, the shrimp
/// beside the pickaxe, and the meat's sword, shield and burnt meat. A full pack drops the item at the player's feet
/// (Inventory.java:154-164).
fn give_tutorial_items(cx: &Cx, this: Player) -> Result<()> {
    let items = [
        (ItemId::BRONZE_AXE, 1),
        (ItemId::TINDERBOX, 1),
        (ItemId::COOKEDMEAT, 1),
        (ItemId::NET, 1),
        (ItemId::BRONZE_PICKAXE, 1),
        (ItemId::TIN_ORE, 1),
        (ItemId::AIR_RUNE, 12),
        (ItemId::MIND_RUNE, 8),
        (ItemId::WATER_RUNE, 3),
        (ItemId::EARTH_RUNE, 2),
        (ItemId::BODY_RUNE, 1),
        (ItemId::SLEEPING_BAG, 1),
    ];
    let inventory = this.get_carried_items(cx)?.get_inventory(cx)?;
    let bank = || this.get_bank(cx)?.ok_or_else(Fault::null);
    let has = |id: ItemId| -> Result<bool> { inventory.contains(cx, Item::new_i32_i32(cx, id.id(), 1)?) };
    let banked = |id: ItemId| -> Result<bool> { bank()?.has_item_id(cx, id.id()) };
    let add = |id: ItemId, amount: i32| -> Result<()> {
        inventory.add(cx, Some(Item::new_i32_i32(cx, id.id(), amount)?))?;
        Ok(())
    };
    for (id, amount) in items {
        if id == ItemId::BRONZE_PICKAXE {
            if !has(ItemId::SHRIMP)?
                && !has(ItemId::RAW_SHRIMP)?
                && !banked(ItemId::RAW_SHRIMP)?
                && !banked(ItemId::SHRIMP)?
            {
                add(ItemId::SHRIMP, 1)?;
            }
            if !has(id)? && !banked(id)? {
                add(id, amount)?;
            }
        } else if id == ItemId::COOKEDMEAT {
            let cooked = bank()?
                .count_id(cx, ItemId::COOKEDMEAT.id())?
                .wrapping_add(inventory.count_id_i32(cx, ItemId::COOKEDMEAT.id())?);
            let burnt = has(ItemId::BURNTMEAT)? || banked(ItemId::BURNTMEAT)?;
            if cooked <= 0 {
                add(ItemId::COOKEDMEAT, 1)?;
            }
            if !has(ItemId::WOODEN_SHIELD)? && !banked(ItemId::WOODEN_SHIELD)? {
                add(ItemId::WOODEN_SHIELD, amount)?;
            }
            if !has(ItemId::BRONZE_LONG_SWORD)? && !banked(ItemId::BRONZE_LONG_SWORD)? {
                add(ItemId::BRONZE_LONG_SWORD, amount)?;
            }
            if !burnt {
                add(ItemId::BURNTMEAT, 1)?;
            }
            if cooked < 2 {
                add(ItemId::COOKEDMEAT, 1)?;
            }
        } else if !has(id)? && !banked(id)? {
            add(id, amount)?;
        }
    }
    Ok(())
}

/// `Player.checkEquipment` (Player.java:1117-1171): nothing on a world with no level requirements to wield; on an
/// equipment tab world `checkEquipment2`; else each wielded inventory item whose requirements the max levels miss is
/// told of and taken off, with its sound. Taking an item off the inventory only clears its flag, so the slots stand as
/// upstream's iterator walks them.
pub(crate) fn check_equipment(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    let (none, tab) =
        world(cx, |w: &mut GameWorld| (w.config.retro.no_level_requirement_wield, w.config.custom.want_equipment_tab));
    if none {
        return Ok(());
    }
    if tab {
        return check_equipment2(cx, this, p);
    }
    let equipment = this.get_carried_items(cx)?.get_equipment(cx)?;
    for item in this.get_carried_items(cx)?.get_inventory(cx)?.get_items(cx)?.to_vec() {
        if item.is_wielded(cx)? && fails_wield_levels(cx, this, item, 0)? {
            let request = unequip_request(cx, this, item, 0, true, -1);
            equipment::equipment_unequip_item(cx, equipment, request, true)?;
        }
    }
    Ok(())
}

/// `Player.checkEquipment2` (Player.java:1047-1115): each worn slot's item whose requirements the max levels miss is
/// told of and taken off, to the bank when the inventory has no room; one still worn is dropped by the drop trigger,
/// given the slot -1, which the drop of a worn item never reads, a deliberate deviation (design §2, U167).
fn check_equipment2(cx: &Cx, this: Player, p: PlayerId) -> Result<()> {
    let equipment = this.get_carried_items(cx)?.get_equipment(cx)?;
    for slot in 0..fastrsc_server::model::player::player::EQUIPMENT_SLOTS as i32 {
        let Some(item) = equipment.get(cx, slot)? else { continue };
        if !fails_wield_levels(cx, this, item, 16)? {
            continue;
        }
        let request = unequip_request(cx, this, item, 1, false, slot);
        if !equipment::equipment_unequip_item(cx, equipment, request, true)? {
            // A bank that cannot take it leaves it worn, for the drop below (Player.java:1103-1111).
            let request = unequip_request(cx, this, item, 2, false, slot);
            equipment::equipment_unequip_item(cx, equipment, request, false)?;
        }
        if equipment.get(cx, slot)?.is_some() {
            let engine_item = crate::eng::objects::item(cx, item)?.item.clone();
            engine(cx, |w| {
                let data = [Datum::Int(-1), Datum::Item(engine_item), Datum::Bool(false)];
                w.dispatch(&Trigger { kind: TriggerKind::DropObj, player: p, data: &data })?;
                Ok(())
            })?;
        }
    }
    Ok(())
}

/// An `UnequipRequest` of `item` from `request_type` (`RequestType`'s ordinal), `slot` the equipment slot.
fn unequip_request(cx: &Cx, this: Player, item: Item, request_type: i32, sound: bool, slot: i32) -> UnequipRequest {
    cx.content().heap.alloc(WearRequest {
        player: Some(this),
        item: Some(item),
        sound: Cell::new(sound),
        request_type,
        inventory_slot: 0,
        other_slot: slot,
    })
}

/// `Player.failsWieldLevels` (Player.java:1052-1092, :1129-1168), its messages as it goes: the item's own requirement,
/// then a spear's, a throwing knife's, the Staff of Iban's and a battlestaff's on `optional_skill` (agility on a tab
/// world, attack otherwise); a poisoned dart, knife or spear passes unless the strict checks say not.
fn fails_wield_levels(cx: &Cx, this: Player, item: Item, optional_skill: i32) -> Result<bool> {
    let id = item.get_catalog_id(cx)?;
    let (required_level, required_skill, name, strict) = engine(cx, |w| {
        let d = fastrsc_server::player::items::def(w, id).ok_or_else(fastrsc_server::fault::Fault::null_pointer)?;
        let c = &w.config.checks;
        Ok((
            d.required_level,
            d.required_skill_index,
            d.name.clone(),
            (c.strict_check_all, c.strict_pdart_check, c.strict_pknife_check, c.strict_pspear_check),
        ))
    })?;
    let lower = jstr::to_lower_case(&name.ok_or_else(Fault::null)?);
    let (all, pdart, pknife, pspear) = strict;
    let bypass = !all
        && lower.starts_with("poisoned")
        && ((lower.ends_with("throwing dart") && !pdart)
            || (lower.ends_with("throwing knife") && !pknife)
            || (lower.ends_with("spear") && !pspear));
    let mut optional: Option<(i32, i32)> = None;
    if lower.ends_with("spear") || lower.ends_with("throwing knife") {
        optional =
            Some((if required_level <= 10 { required_level } else { required_level.wrapping_add(5) }, optional_skill));
    }
    if id == ItemId::STAFF_OF_IBAN.id() {
        optional = Some((required_level, optional_skill));
    }
    if lower.contains("battlestaff") {
        optional = Some((required_level, optional_skill));
    }
    let skills = this.get_skills(cx)?;
    let mut un_wield = false;
    if skills.get_max_stat(cx, required_skill)? < required_level && !bypass {
        this.message(cx, Some("You are not a high enough level to use this item"))?;
        let skill = skill_name(cx, required_skill)?;
        this.message(cx, Some(&format!("You need to have a {skill} level of {required_level}")))?;
        un_wield = true;
    }
    if let Some((level, skill)) = optional
        && skills.get_max_stat(cx, skill)? < level
        && !bypass
    {
        this.message(cx, Some("You are not a high enough level to use this item"))?;
        let name = skill_name(cx, skill)?;
        this.message(cx, Some(&format!("You need to have a {name} level of {level}")))?;
        un_wield = true;
    }
    Ok(un_wield)
}

/// `Skills.getSkillName` (Skills.java) of the server's constants.
fn skill_name(cx: &Cx, index: i32) -> Result<String> {
    world(cx, |w: &mut GameWorld| {
        let names = &w.skills.short_names;
        usize::try_from(index).ok().and_then(|i| names.get(i)).map(|n| n.to_string()).ok_or_else(|| {
            Fault::with(
                Throwable::ArrayIndexOutOfBoundsException,
                format!("Index {index} out of bounds for length {}", names.len()),
            )
        })
    })
}
