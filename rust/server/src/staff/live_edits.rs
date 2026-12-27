//! `fastrsc.server.staff.LiveEdits`: a staff edit from the website made to a player in this world
//! (docs/staff-edits.md §4), at a tick boundary, through the paths the staff commands take: the containers' adds and
//! removes, `::setstat`'s levels, `::teleport`'s move, `::setquest`'s stage, the cache, `::fatigue`'s fatigue; the
//! player told what the command tells it. An open interface never refuses an item edit: an offer screen is declined
//! and the bank or a shop closed as the player's own click would, then the edit made; only a staked item during a
//! duel's fight is refused. Each edit is whole or refused: nothing is taken unless its destination has room, and
//! nothing ever lands on the ground but a drop; a batch is made whole or refused whole, at one tick boundary, a
//! deliberate deviation (design §2, D-staff-edits).
//!
//! An edit's movements are the staff's in the audit log (LiveEdits.java:64-86).

use super::staff_edit::{self, Box_, Json, StaffEdit};
use super::stored_edits::{self, StoredEdits};
use crate::action::{actions, following};
use crate::content::ItemSource;
use crate::fault::Fault;
use crate::login::{skill_table, world_entry};
use crate::model::player::duel::NO_WEAPONS;
use crate::model::player::player::EQUIPMENT_SLOTS;
use crate::model::player::{CacheValue, ItemRef};
use crate::model::{GameWorld, MobRef, Player, PlayerId};
use crate::persist::character_row::{Appearance, CharacterRow, Counts, IronMan, JavaKey, Settings, Slot};
use crate::persist::character_store::UserFlags;
use crate::player::packets::{self, Cx};
use crate::player::wield_staff::{Held, PlayerWearer, Wield};
use crate::player::{duels, items, walking, xp};
use crate::protocol::inbound::{self, Inbound, Op};
use crate::protocol::outbound;
use crate::social::staff_order::CharacterEdit;
use fastrsc_world::map::world_area;

/// `ServerConfiguration.MESSAGE_PREFIX` (ServerConfiguration.java:34).
pub const PREFIX: &str = "@gre@System message:@whi@ ";
const PRAYER: usize = 5;

/// What an edit did: what it read and left (JSON objects) and its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub before: String,
    pub after: String,
    pub line: String,
}

/// `LiveEdits.Made`: what an edit did, or why it was refused.
pub type Tried = Result<Made, String>;

/// `o`'s edit made to `p`, which holds the session it was posted to.
pub fn apply(world: &mut GameWorld, p: PlayerId, o: &CharacterEdit, cx: &mut Cx<'_>) -> Result<Tried, Fault> {
    let e = &o.edit;
    // The group the edit was posted with: the website's, from the issuer's stored rank and ban under the locks of
    // the post's transaction. This world keeps no view of users' ranks or bans to check them again; it checks the
    // group against its own rules, and the commands' rank test (Moderator.java:1289, SuperModerator.java:185,
    // Admins.java:3263) against the player in play.
    let no = match staff_edit::not_allowed(&world.staff_rules, &o.issuer_name, o.issuer_group, e)? {
        Some(no) => Some(no),
        None => staff_edit::outranked(o.issuer_group, o.own, world.player(p).group_id).map(str::to_string),
    };
    if let Some(no) = no {
        return Ok(Err(no));
    }
    let scope = world.audit.scope.replace(std::borrow::Cow::Borrowed(crate::audit::audit_log::STAFF));
    crate::restore::restoring(world, |w| made(w, p, e, cx), |w| w.audit.scope = scope)
}

/// [`apply`]'s edit, allowed.
fn made(world: &mut GameWorld, p: PlayerId, e: &StaffEdit, cx: &mut Cx<'_>) -> Result<Tried, Fault> {
    if let StaffEdit::Batch { edits } = e {
        return batch(world, p, e, edits, cx);
    }
    let mut closed = Vec::new();
    if e.items() {
        if let Some(refused) = item_refusal(world, p, e) {
            return Ok(Err(refused));
        }
        close(world, p, &mut closed, cx)?;
    }
    let m = one(world, p, e, false, cx)?;
    if closed.is_empty() {
        return Ok(m);
    }
    let first = closed.join(", ");
    Ok(match m {
        Err(refused) => Err(format!("{first}; {refused}")),
        Ok(m) => Ok(Made { before: m.before, after: m.after, line: format!("{first}; {}", m.line) }),
    })
}

/// The one edit made, through its command's path. `in_batch`: a batch is being made, whose edits leave the
/// equipment's level check to its end.
fn one(world: &mut GameWorld, p: PlayerId, e: &StaffEdit, in_batch: bool, cx: &mut Cx<'_>) -> Result<Tried, Fault> {
    match e {
        StaffEdit::Remove { .. } => remove(world, p, e),
        StaffEdit::Spawn { .. } => spawn(world, p, e),
        StaffEdit::Move { .. } => move_(world, p, e),
        StaffEdit::Drop { .. } => drop(world, p, e),
        StaffEdit::Stat { .. } => stat(world, p, e, in_batch, cx),
        StaffEdit::Experience { .. } => experience(world, p, e, in_batch, cx),
        StaffEdit::Location { .. } => location(world, p, e),
        StaffEdit::Quest { .. } => quest(world, p, e),
        StaffEdit::Cache { .. } => cache(world, p, e),
        StaffEdit::Fatigue { .. } => fatigue(world, p, e),
        StaffEdit::Equip { .. } => equip(world, p, e),
        StaffEdit::Unequip { .. } => unequip(world, p, e),
        StaffEdit::Batch { .. } => Err(Fault::illegal_argument("a batch holds no batch")),
    }
}

/// Why an item edit is refused before anything is closed for it: a slot of an equipment tab the realm lacks, a
/// stake.
fn item_refusal(world: &GameWorld, p: PlayerId, e: &StaffEdit) -> Option<String> {
    if !world.config.custom.want_equipment_tab
        && matches!(
            e,
            StaffEdit::Remove { from: Box_::Equipment, .. } | StaffEdit::Unequip { from: Box_::Equipment, .. }
        )
    {
        return Some("this realm has no equipment tab".to_string());
    }
    staked(world, p, e)
}

/// The batch made whole, in one go: refused before anything is made where any edit would be. Each edit is tried
/// first, in order, on the player as a row ([`StoredEdits`], `playing`), each on what the ones before it left, after
/// what only play refuses (a slot of a missing tab, a stake, a busy player's equip); then the interfaces an item
/// edit acts behind are closed, and each made through its command's path. The levels' equipment check runs once, at
/// the end. An edit refused in play that the row let through is the rules and the engine disagreeing: thrown, a
/// programming bug.
fn batch(
    world: &mut GameWorld,
    p: PlayerId,
    b: &StaffEdit,
    edits: &[StaffEdit],
    cx: &mut Cx<'_>,
) -> Result<Tried, Fault> {
    let mut moved = false;
    for (i, e) in edits.iter().enumerate() {
        let mut no = if e.items() { item_refusal(world, p, e) } else { None };
        if no.is_none() && matches!(e, StaffEdit::Equip { .. } | StaffEdit::Unequip { .. }) {
            no = pass_check(world, p);
            // A teleport before it ends the fight that lets a busy player's equip through.
            if no.is_none() && moved && world.player(p).mob.busy {
                no = Some("the player is busy".to_string());
            }
        }
        moved |= matches!(e, StaffEdit::Location { .. });
        if let Some(no) = no {
            return Ok(Err(stored_edits::numbered(i, &no)));
        }
    }
    let tried = {
        let uncapped = xp::uncapped(&world.config);
        let rules = StoredEdits {
            defs: &world.image.definitions,
            bank_size: items::max_bank_size(&world.config),
            restrict_item_id: world.config.game.restrict_item_id,
            level_limit: world.config.game.player_level_limit,
            uncapped_experience: uncapped,
            experience_cap: stored_edits::experience_cap(&world.config, uncapped),
            fatigue: world.config.game.want_fatigue,
            quests: !world.config.custom.want_openpk_points,
            skills: &world.skills.names,
            wield: Wield::of(world),
            max_item_id: world.player(p).profile.max_item_id,
            playing: true,
        };
        rules.apply(&row(world.player(p)), b)?
    };
    if let Err(refused) = tried {
        return Ok(Err(refused));
    }
    let mut closed = Vec::new();
    if b.items() {
        close(world, p, &mut closed, cx)?;
    }
    let mut before = Vec::new();
    let mut after = Vec::new();
    let mut lines = Vec::new();
    let mut levels = false;
    for (i, e) in edits.iter().enumerate() {
        match one(world, p, e, true, cx)? {
            Err(refused) => {
                return Err(Fault::illegal_state(format!(
                    "edit {} of a batch the rules let through was refused: {refused}",
                    i + 1
                )));
            }
            Ok(m) => {
                before.push(m.before);
                after.push(m.after);
                lines.push(m.line);
            }
        }
        levels |= matches!(e, StaffEdit::Stat { .. } | StaffEdit::Experience { .. });
    }
    if levels {
        cx.seams.as_entry().check_equipment(world, p)?;
    }
    let head = if closed.is_empty() { String::new() } else { format!("{}\n", closed.join(", ")) };
    Ok(Ok(Made {
        before: staff_edit::array(&before),
        after: staff_edit::array(&after),
        line: format!("{head}{}", lines.join("\n")),
    }))
}

/// The player as the rules of a stored row read it: its containers, levels, tile, quests, cache, fatigue and look.
/// The kills, the counts and the settings, which no edit reads, are a row's of none.
pub fn row(p: &Player) -> CharacterRow {
    let slot = |i: usize, it: &ItemRef, wielded: bool| Slot {
        slot: i as i32,
        id: it.id(),
        amount: it.amount(),
        noted: it.noted(),
        wielded,
    };
    CharacterRow {
        id: p.database_id(),
        username: p.username.clone(),
        password: String::new(),
        group_id: p.group_id,
        x: p.mob.x,
        y: p.mob.y,
        created_at: 0,
        last_login: 0,
        last_ip: String::new(),
        fatigue: p.fatigue,
        combat_style: p.combat_style,
        quest_points: p.quest_points,
        level: p.level.clone(),
        max_level: p.max_level.clone(),
        xp: p.xp.clone(),
        inventory: p.inventory.iter().enumerate().map(|(i, it)| slot(i, it, it.wielded())).collect(),
        equipment: p
            .equipment
            .iter()
            .enumerate()
            .filter_map(|(i, it)| it.as_ref().map(|it| slot(i, it, true)))
            .collect(),
        bank: p.bank.iter().enumerate().map(|(i, it)| slot(i, it, false)).collect(),
        cache: p.cache.iter().map(|(k, v)| (JavaKey(k.to_string()), v.clone())).collect(),
        // A `TreeMap` of the stages: by quest id.
        quests: p.quests().iter().map(|(id, stage)| (*id, *stage)).collect(),
        kills: Vec::new(),
        appearance: Appearance {
            hair_colour: p.hair_colour,
            top_colour: p.top_colour,
            trouser_colour: p.trouser_colour,
            skin_colour: p.skin_colour,
            head_sprite: p.head_sprite,
            body_sprite: p.body_sprite,
            male: p.male,
        },
        counts: Counts { pk_kills: 0, pk_deaths: 0, npc_kills: 0 },
        settings: Settings::DEFAULT,
        iron_man: Some(IronMan {
            mode: p.iron_man,
            restriction: p.iron_man_restriction,
            hc_death: p.iron_man_hc_death,
        }),
        friends: Vec::new(),
        ignores: Vec::new(),
        presets: None,
        exp_caps: Some(p.exp_caps.clone()),
        account_version: p.account_version,
        account_banned: 0,
        user_flags: UserFlags::NONE,
        recovery_change_set: 0,
        socials: Default::default(),
    }
}

/// Why an item edit is refused during a duel's fight: it takes away, puts on or takes off an item of an id staked,
/// which the fight's end hands over; none otherwise.
fn staked(world: &GameWorld, p: PlayerId, e: &StaffEdit) -> Option<String> {
    if !duels::dueling(world, p) {
        return None;
    }
    let taken = match e {
        StaffEdit::Remove { from, item, .. } | StaffEdit::Move { from, item, .. } if *from != Box_::Bank => *item,
        StaffEdit::Drop { item, .. } | StaffEdit::Equip { item, .. } | StaffEdit::Unequip { item, .. } => *item,
        _ => -1,
    };
    (taken >= 0 && world.player(p).duel.count_offered(taken) > 0)
        .then(|| "the item is staked in a duel being fought".to_string())
}

/// The interfaces an item edit would act behind, closed as the player's own click closes them: a trade's or a duel's
/// offer screens declined (`PLAYER_DECLINED_TRADE`, `DUEL_DECLINED`), each side's offer back in its inventory as it
/// never left it; the bank closed (`BANK_CLOSE`); a shop closed (`SHOP_CLOSE`).
fn close(world: &mut GameWorld, p: PlayerId, closed: &mut Vec<String>, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let trade = &world.player(p).trade;
    if trade.active || trade.recipient.is_some() {
        let open = trade.active;
        let declined = Inbound::PlayerTrade(inbound::PlayerTrade {
            op: Op::PlayerDeclinedTrade,
            target_player_id: -1,
            trade_count: 0,
            trade_catalog_ids: None,
            trade_amounts: None,
            trade_noted: None,
            trade_accepted: 0,
        });
        packets::handle(world, p, &declined, cx)?;
        let trade = &world.player(p).trade;
        if trade.active || trade.recipient.is_some() {
            world.trade_reset_all(p)?;
        }
        if open {
            closed.push("declined the trade".to_string());
        }
    }
    let duel = &world.player(p).duel;
    if !duels::dueling(world, p) && (duel.active || duel.recipient.is_some()) {
        let open = duel.active;
        let declined = Inbound::PlayerDuel(inbound::PlayerDuel {
            op: Op::DuelDeclined,
            target_player_id: -1,
            duel_count: 0,
            duel_catalog_ids: None,
            duel_amounts: None,
            duel_noted: None,
            disallow_retreat: 0,
            disallow_magic: 0,
            disallow_prayer: 0,
            disallow_weapons: 0,
        });
        packets::handle(world, p, &declined, cx)?;
        let duel = &world.player(p).duel;
        if duel.active || duel.recipient.is_some() {
            world.duel_reset_all(p)?;
        }
        if open {
            closed.push("declined the duel".to_string());
        }
    }
    if world.player(p).accessing_bank {
        actions::reset_bank(world, p)?;
        closed.push("closed the bank".to_string());
    }
    if world.player(p).shop.is_some() {
        actions::reset_shop(world, p)?;
        closed.push("closed the shop".to_string());
    }
    Ok(())
}

// ---- items ----

/// The item in the slot named, if it still holds what the page saw; else none.
fn holding(p: &Player, box_: Box_, slot: i32, item: i32, noted: bool, expected: i32) -> Option<ItemRef> {
    let slot = usize::try_from(slot).ok()?;
    let at = match box_ {
        Box_::Inventory => p.inventory.iter().nth(slot),
        Box_::Bank => p.bank.iter().nth(slot),
        Box_::Equipment => p.equipment.get(slot).and_then(Option::as_ref),
    }?;
    (at.id() == item && at.noted() == noted && at.amount() == expected).then(|| at.clone())
}

fn gone(box_: Box_) -> String {
    format!("the {} slot no longer holds what the page showed", box_.key())
}

/// The item's name in a string concatenation: "null" for a definition with none.
fn name(world: &GameWorld, id: i32) -> String {
    match items::def(world, id) {
        None => format!("item {id}"),
        Some(d) => items::name(d).to_string(),
    }
}

/// The amounts of the items `keep` keeps, summed.
fn total<'a>(l: impl Iterator<Item = &'a ItemRef>, keep: impl Fn(&ItemRef) -> bool) -> i64 {
    l.filter(|i| keep(i)).map(|i| i64::from(i.amount())).sum()
}

fn counts(p: &Player, id: i32) -> String {
    let of = |i: &ItemRef| i.id() == id;
    Json::new()
        .i("inventory", total(p.inventory.iter(), of))
        .i("bank", total(p.bank.iter(), of))
        .i("equipment", total(p.equipment.iter().flatten(), of))
        .done()
}

/// `amount` of the slot's item taken: through the container's own remove.
fn take(world: &mut GameWorld, p: PlayerId, box_: Box_, slot: i32, it: &ItemRef, amount: i32) -> Result<(), Fault> {
    match box_ {
        Box_::Inventory => items::remove_inventory_item(world, p, it, amount),
        Box_::Bank => items::bank_remove_at(world, p, slot as usize, amount, false),
        Box_::Equipment => {
            if items::equipment_remove(world, p, it, amount, true)? == -1 {
                return Err(Fault::illegal_state("the worn item checked just now could not be taken off"));
            }
            items::send_equipment_slot(world, p, slot)?;
            world.player_mut(p).appearance_changed = true;
            Ok(())
        }
    }
}

/// Whether the item is one `p`'s containers may be given ([`items::known`]).
fn known(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    items::known(items::def(world, id), id, world.config.game.restrict_item_id, world.player(p).profile.max_item_id)
}

/// Why `to` does not take `amount` of the item: none a container may be given ([`items::known`]), or no room
/// ([`items::inventory_takes`], [`items::bank_takes`]); none when it does.
fn room(world: &GameWorld, p: PlayerId, to: Box_, id: i32, amount: i32, noted: bool) -> Option<String> {
    if !known(world, p, id) {
        return Some(stored_edits::UNKNOWN_ITEM.to_string());
    }
    let fits = if to == Box_::Inventory {
        items::inventory_takes(world, p, id, amount, noted)
    } else {
        items::bank_takes(world, p, id)
    };
    (!fits).then(|| format!("the {} has no room for it", to.key()))
}

/// `amount` of the item put in `to`, which [`room`] found room in: one at a time where it does not stack.
fn put(world: &mut GameWorld, p: PlayerId, to: Box_, id: i32, amount: i32, noted: bool) -> Result<(), Fault> {
    if to == Box_::Bank {
        if !items::bank_add(world, p, id, amount, false)? {
            return Err(Fault::illegal_state("the bank refused an item it had room for"));
        }
        return Ok(());
    }
    let stacks = noted || items::def_of(world, id)?.is_stackable;
    for _ in 0..(if stacks { 1 } else { amount }) {
        if !items::inventory_add(world, p, id, if stacks { amount } else { 1 }, noted, true)? {
            return Err(Fault::illegal_state("the inventory refused an item it had room for"));
        }
    }
    Ok(())
}

fn remove(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Remove { from, slot, item, noted, expected, amount } = *e else { unreachable!() };
    let Some(it) = holding(world.player(p), from, slot, item, noted, expected) else {
        return Ok(Err(gone(from)));
    };
    let before = counts(world.player(p), item);
    take(world, p, from, slot, &it, amount)?;
    tell(
        world,
        p,
        match from {
            Box_::Inventory => "Your inventory has had items removed by an admin",
            Box_::Bank => "Your bank has had items removed by an admin",
            Box_::Equipment => "Your items have been modified by an admin",
        },
    )?;
    Ok(Ok(Made {
        before,
        after: counts(world.player(p), item),
        line: format!("removed {amount} {} from the {}", name(world, item), from.key()),
    }))
}

fn spawn(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Spawn { to, item, noted, amount } = *e else { unreachable!() };
    if noted && items::def(world, item).is_some_and(|d| !items::noteable(d)) {
        return Ok(Err(format!("{} has no note", name(world, item))));
    }
    if let Some(room) = room(world, p, to, item, amount, noted) {
        return Ok(Err(room));
    }
    let before = counts(world.player(p), item);
    put(world, p, to, item, amount, noted)?;
    let told = if to == Box_::Inventory {
        format!("A staff member has given you {amount} {}", name(world, item))
    } else {
        format!("A staff member has added to your bank {amount} {}", name(world, item))
    };
    tell(world, p, &told)?;
    Ok(Ok(Made {
        before,
        after: counts(world.player(p), item),
        line: format!("made {amount} {} in the {}", name(world, item), to.key()),
    }))
}

fn move_(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Move { from, slot, item, noted, expected, amount, to } = *e else { unreachable!() };
    let Some(it) = holding(world.player(p), from, slot, item, noted, expected) else {
        return Ok(Err(gone(from)));
    };
    // Source and destination differ, so the slot the take frees is never the room the put needs: checked first,
    // nothing is taken that cannot be put. A withdrawal from the bank is never noted.
    if let Some(room) = room(world, p, to, item, amount, false) {
        return Ok(Err(room));
    }
    let before = counts(world.player(p), item);
    take(world, p, from, slot, &it, amount)?;
    put(world, p, to, item, amount, false)?;
    tell(world, p, "Your items have been modified by an admin")?;
    Ok(Ok(Made {
        before,
        after: counts(world.player(p), item),
        line: format!("moved {amount} {} from the {} to the {}", name(world, item), from.key(), to.key()),
    }))
}

fn drop(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Drop { slot, item, noted, expected, amount } = *e else { unreachable!() };
    let Some(it) = holding(world.player(p), Box_::Inventory, slot, item, noted, expected) else {
        return Ok(Err(gone(Box_::Inventory)));
    };
    let before = counts(world.player(p), item);
    items::remove_inventory_item(world, p, &it, amount)?;
    // The player's own, on its tile, for as long as a drop of its own lies there (DropObject.java:86).
    let (x, y) = (world.player(p).mob.x, world.player(p).mob.y);
    let g = world.drop_item(item, amount, noted, Some(p), x, y, false, 300);
    world.left(g, p, crate::audit::audit_log::STAFF);
    tell(world, p, "Your items have been modified by an admin")?;
    let mut after = counts(world.player(p), item);
    after.pop();
    after.push_str(&format!(",\"ground\":{amount}}}"));
    Ok(Ok(Made { before, after, line: format!("dropped {amount} {} at ({x}, {y})", name(world, item)) }))
}

/// How much of an id the player holds in a container, as [`stored_edits::moved_counts`] reads it.
fn counter(p: &Player) -> impl Fn(&str, i32) -> i64 + '_ {
    move |box_, id| {
        let held =
            |i: &ItemRef| i.id() == id && (box_ != "inventory" || !i.wielded()) && (box_ != "worn" || i.wielded());
        match box_ {
            "inventory" | "worn" => total(p.inventory.iter(), held),
            "bank" => total(p.bank.iter(), held),
            _ => total(p.equipment.iter().flatten(), held),
        }
    }
}

fn held(it: &ItemRef) -> Held {
    Held { id: it.id(), amount: it.amount(), noted: it.noted(), wielded: it.wielded() }
}

/// The inventory slot's item put on through the game's own wield, `Default.onWearObj`'s, and so its sound, stats,
/// slot, appearance and inventory as a player's own equip sends them. Refused first, whole, for anything the
/// player's equip would refuse or the wield would let fall (`Wield.staffRefusal`); a forced equip passes the quest
/// requirements only, a deliberate deviation (design §2, D-staff-edits).
fn equip(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Equip { slot, item, noted, expected, force } = *e else { unreachable!() };
    let Some(it) = holding(world.player(p), Box_::Inventory, slot, item, noted, expected) else {
        return Ok(Err(gone(Box_::Inventory)));
    };
    if let Some(pass) = pass_check(world, p) {
        return Ok(Err(pass));
    }
    let (on, moves, before) = {
        let wield = Wield::of(world);
        let player = world.player(p);
        let inv: Vec<Held> = player.inventory.iter().map(held).collect();
        let worn = items::worn_ids(player);
        let mut worn_amount = [0; EQUIPMENT_SLOTS];
        for (s, worn) in player.equipment.iter().enumerate() {
            worn_amount[s] = worn.as_ref().map_or(0, |i| i.amount());
        }
        let wearer = PlayerWearer { world, p };
        let no =
            wield.staff_refusal(&wearer, &inv, &worn, &worn_amount, slot as usize, force, &|id| known(world, p, id))?;
        if let Some(no) = no {
            return Ok(Err(no));
        }
        let on = wield.put_on(item, player.male);
        let moves = wield.equip_moves(player.male, &inv, &worn, slot as usize)?;
        let before = stored_edits::moved_counts(&moves, &counter(player));
        (on, moves, before)
    };
    if !items::equip_skipping(world, p, &it, ItemSource::Inventory, true, true, force)? {
        return Err(Fault::illegal_state("the wield refused an equip its rules let through"));
    }
    tell(world, p, "Your items have been modified by an admin")?;
    let after = stored_edits::moved_counts(&moves, &counter(world.player(p)));
    Ok(Ok(Made { before, after, line: format!("equipped {}{}", name(world, on), if force { ", forced" } else { "" }) }))
}

/// `ItemEquip.passCheck` (ItemEquip.java:84-93), which the equip and unequip packets both pass: the packet dropped
/// while the player is busy out of combat, refused with its line in a duel without weapons; none when it passes.
fn pass_check(world: &GameWorld, p: PlayerId) -> Option<String> {
    let player = world.player(p);
    if player.mob.busy && !player.mob.in_combat() {
        return Some("the player is busy".to_string());
    }
    if player.duel.active && player.duel.options[NO_WEAPONS] {
        return Some("No extra items may be worn during this duel!".to_string());
    }
    None
}

/// The worn item taken off through the game's own unwield, `Default.onRemoveObj`'s: whole, the equipment tab's into
/// the inventory as the chain body a top comes off as, an inventory item unwielded in place; its sound, stats, slot,
/// appearance and inventory as a player's own unequip sends them. Refused first, whole, for anything the player's
/// unequip would refuse or hand to a quest's scene, or the add would let fall (`Wield.staffUnequipRefusal`).
fn unequip(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Unequip { from, slot, item, noted, expected } = *e else { unreachable!() };
    let Some(it) = holding(world.player(p), from, slot, item, noted, expected) else {
        return Ok(Err(gone(from)));
    };
    if let Some(pass) = pass_check(world, p) {
        return Ok(Err(pass));
    }
    let from_tab = from == Box_::Equipment;
    let (moves, before) = {
        let wield = Wield::of(world);
        let player = world.player(p);
        let wearer = PlayerWearer { world, p };
        let no = wield.staff_unequip_refusal(
            &wearer,
            from_tab,
            held(&it),
            player.inventory.len(),
            &|id| known(world, p, id),
            player.mob.x,
            player.mob.y,
        )?;
        if let Some(no) = no {
            return Ok(Err(no));
        }
        let moves = wield.unequip_moves(item);
        let before = stored_edits::moved_counts(&moves, &counter(player));
        (moves, before)
    };
    let source = if from_tab { ItemSource::Equipment } else { ItemSource::Inventory };
    if !items::unequip(world, p, &it, source, true, true)? {
        return Err(Fault::illegal_state("the unwield refused an unequip its rules let through"));
    }
    tell(world, p, "Your items have been modified by an admin")?;
    let after = stored_edits::moved_counts(&moves, &counter(world.player(p)));
    Ok(Ok(Made { before, after, line: format!("unequipped {}", name(world, item)) }))
}

// ---- the rest ----

/// The skill's index where the player and the realm both have it.
fn skill_of(world: &GameWorld, p: PlayerId, skill: i32) -> Option<usize> {
    usize::try_from(skill).ok().filter(|&s| s < world.player(p).level.len() && s < world.skills.count())
}

fn send_stats(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let stats = world_entry::stats(&world.config, world.player(p))?;
    items::send(world, p, stats)
}

fn stat(world: &mut GameWorld, p: PlayerId, e: &StaffEdit, in_batch: bool, cx: &mut Cx<'_>) -> Result<Tried, Fault> {
    let StaffEdit::Stat { skill, current, max } = *e else { unreachable!() };
    let Some(s) = skill_of(world, p, skill) else { return Ok(Err("no such skill on this realm".to_string())) };
    let max = max.max(1).min(world.config.game.player_level_limit);
    let player = world.player(p);
    let before = stored_edits::skill_json(player.level[s], player.max_level[s], player.xp[s]);
    let name = world.skills.names[s];
    if max != player.max_level[s] {
        // Skills.setLevelTo (Skills.java:368-381), as ::setstat sets it; the save that carries the edit stores it.
        let set = xp::from_int(xp::uncapped(&world.config), skill_table::experience_for_level(max));
        let player = world.player_mut(p);
        player.xp[s] = set;
        player.max_level[s] = max;
        player.level[s] = max;
        tell(world, p, &format!("Your {name} has been set to level {max} by a staff member"))?;
    }
    if current != world.player(p).level[s] {
        // Skills.setLevel (Skills.java:106-122), as ::setcurstat sets it.
        world.player_mut(p).level[s] = current;
        if s != PRAYER && s != skill_table::HITS {
            let now = world.game_time();
            if let Some(restore) = world.player_mut(p).stat_restore.as_mut() {
                restore.try_resync_stat(now);
            }
        }
        tell(world, p, &format!("Your effective {name} level has been set to {current} by a staff member"))?;
    }
    if !in_batch {
        cx.seams.as_entry().check_equipment(world, p)?;
    }
    send_stats(world, p)?;
    let player = world.player(p);
    Ok(Ok(Made {
        before,
        after: stored_edits::skill_json(player.level[s], player.max_level[s], player.xp[s]),
        line: format!("set {name} to {}/{}", player.level[s], player.max_level[s]),
    }))
}

/// `Skills.setExperience` (Skills.java:132-151), as `::setxp` sets it: both levels moved by what the maximum moves;
/// the save that carries the edit stores the maximum. The command tells the player nothing (Admins.java:3283).
fn experience(
    world: &mut GameWorld,
    p: PlayerId,
    e: &StaffEdit,
    in_batch: bool,
    cx: &mut Cx<'_>,
) -> Result<Tried, Fault> {
    let StaffEdit::Experience { skill, xp: whole } = *e else { unreachable!() };
    let Some(s) = skill_of(world, p, skill) else { return Ok(Err("no such skill on this realm".to_string())) };
    let uncapped = xp::uncapped(&world.config);
    let Some(set) =
        stored_edits::experience_set(uncapped, stored_edits::experience_cap(&world.config, uncapped), whole)
    else {
        return Ok(Err(stored_edits::experience_refusal()));
    };
    let limit = world.config.game.player_level_limit;
    let player = world.player_mut(p);
    let before = stored_edits::skill_json(player.level[s], player.max_level[s], player.xp[s]);
    player.xp[s] = set;
    let moved = stored_edits::level_for_experience(set, limit).wrapping_sub(player.max_level[s]);
    if moved != 0 {
        // The prayer drain's count is kept, a deliberate deviation (design §2, U200).
        player.level[s] = player.level[s].wrapping_add(moved);
        player.max_level[s] = player.max_level[s].wrapping_add(moved);
        player.appearance_changed = true;
    }
    if !in_batch {
        cx.seams.as_entry().check_equipment(world, p)?;
    }
    send_stats(world, p)?;
    let player = world.player(p);
    Ok(Ok(Made {
        before,
        after: stored_edits::skill_json(player.level[s], player.max_level[s], player.xp[s]),
        line: stored_edits::experience_line(world.skills.names[s], player.xp[s], player.level[s], player.max_level[s]),
    }))
}

fn location(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Location { x, y } = *e else { unreachable!() };
    if !world_area::within_world(x, y) {
        return Ok(Err("Invalid coordinates".to_string()));
    }
    let (from_x, from_y) = (world.player(p).mob.x, world.player(p).mob.y);
    walking::teleport(world, p, x, y, true)?;
    following::reset(world, MobRef::Player(p))?;
    let (now_x, now_y) = (world.player(p).mob.x, world.player(p).mob.y);
    let from = format!("({from_x}, {from_y})");
    let to = format!("({now_x}, {now_y})");
    if now_x != from_x || now_y != from_y {
        tell(world, p, &format!("You have been teleported to {to} from {from}"))?;
    }
    Ok(Ok(Made {
        before: stored_edits::tile(from_x, from_y),
        after: stored_edits::tile(now_x, now_y),
        line: format!("moved to {to} from {from}"),
    }))
}

fn quest(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Quest { quest, stage } = *e else { unreachable!() };
    if world.config.custom.want_openpk_points {
        return Ok(Err("this realm keeps no quest stages".to_string()));
    }
    let was = world.player(p).quests().get(&quest).copied();
    // Player.updateQuestStage (Player.java:2851-2857): the stage and its packet; quest points as they are.
    world.player_mut(p).set_quest_stage(quest, stage)?;
    world_entry::send_quest_info(world, p, quest, stage)?;
    tell(world, p, &format!("A staff member has changed your quest stage for QuestID {quest} to stage {stage}"))?;
    Ok(Ok(Made {
        before: stored_edits::stage(was),
        after: stored_edits::stage(Some(stage)),
        line: format!("set quest {quest} to stage {stage}"),
    }))
}

fn cache(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Cache { key, value, .. } = e else { unreachable!() };
    if let Some(no) = stored_edits::cache_refusal(key) {
        return Ok(Err(no));
    }
    let was = world.player(p).cache.get(key).cloned();
    let typed = match value {
        None => {
            if was.as_ref().is_none_or(|v| *v == CacheValue::Null) {
                return Ok(Err(format!("no cache key {key}")));
            }
            world.player_mut(p).cache.remove(key);
            None
        }
        Some(_) => {
            let typed = e.cache_typed()?;
            world.player_mut(p).cache.put(key.clone(), typed.clone());
            Some(typed)
        }
    };
    let line = match value {
        None => format!("removed cache key {key}"),
        Some(v) => format!("set cache key {key} to {v}"),
    };
    Ok(Ok(Made {
        before: stored_edits::cache_value(was.as_ref()),
        after: stored_edits::cache_value(typed.as_ref()),
        line,
    }))
}

fn fatigue(world: &mut GameWorld, p: PlayerId, e: &StaffEdit) -> Result<Tried, Fault> {
    let StaffEdit::Fatigue { percent } = *e else { unreachable!() };
    if !world.config.game.want_fatigue {
        return Ok(Err("this realm has no fatigue".to_string()));
    }
    let was = world.player(p).fatigue;
    // Player.setFatigue (Player.java:1286-1293), as ::fatigue sets it (Moderator.java:1306).
    let now = percent * 1500;
    world.player_mut(p).fatigue = now;
    items::send(world, p, outbound::Fatigue { server_fatigue: now })?;
    tell(world, p, &format!("Your fatigue has been set to {percent}% by a staff member"))?;
    Ok(Ok(Made {
        before: stored_edits::fatigue_json(was),
        after: stored_edits::fatigue_json(now),
        line: format!("set fatigue to {percent}%"),
    }))
}

fn tell(world: &mut GameWorld, p: PlayerId, line: &str) -> Result<(), Fault> {
    items::send(world, p, outbound::ServerMessage { icon: 0, r#type: 0, message: format!("{PREFIX}{line}") })
}
