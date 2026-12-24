//! The duels' packets (`fastrsc.server.player.Duels`), `PlayerDuelHandler` (handlers/PlayerDuelHandler.java) for the
//! custom client: 103 (the request), 8 (the options), 33 (the stake), 176 (the first screen accepted), 197
//! (declined) and 77 (the confirm screen accepted), then the walk to the opponent and the fight; and
//! `Duel.dropOnDeath`, the stake to the winner.

use super::items::{self, message, quest_message};
use super::packets::Cx;
use super::trades::{at, by_index, is_iron, offer_add, shown};
use crate::action::{actions, movement, reach};
use crate::combat;
use crate::content::ItemSource;
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::player::duel::{NO_MAGIC, NO_PRAYER, NO_WEAPONS};
use crate::model::player::item::Item;
use crate::model::player::player::EQUIPMENT_SLOTS;
use crate::model::{GameWorld, MobRef, Player, PlayerId};
use crate::npc::npc_ai;
use crate::protocol::inbound::{self, Op};
use crate::protocol::outbound::{
    DuelAccept, DuelClose, DuelConfirm, DuelOpponentItems, DuelSettings, DuelWindow, Offered, PlaySound, PrayersActive,
    ServerMessage,
};
use crate::rng::purpose;
use crate::view;

/// `PlayerSettings.PRIVACY_BLOCK_DUEL_REQUESTS`.
const BLOCK_DUEL: usize = 3;
/// `MessageType.INVENTORY`.
const INVENTORY: i32 = 7;

/// `resolveOpcode` for 197 (PayloadCustomParser.java:325-333): a duel decline while the player is in a duel with
/// someone else, else a recovery request.
pub fn is_decline(world: &GameWorld, p: PlayerId) -> bool {
    let duel = &world.player(p).duel;
    duel.recipient.is_some_and(|other| other != p) && duel.active
}

/// `Duel.isDueling` (Duel.java:212-214) of the player's own duel: active, and both sides past the confirm screen.
pub fn dueling(world: &GameWorld, p: PlayerId) -> bool {
    let duel = &world.player(p).duel;
    duel.dueling(duel.recipient.map(|r| &world.player(r).duel))
}

/// `PlayerDuelHandler.busy` (PlayerDuelHandler.java:26-28).
fn busy(p: &Player) -> bool {
    p.mob.in_combat() || p.mob.busy || p.ranging() || p.accessing_bank || p.trade.active
}

fn unset(world: &mut GameWorld, p: PlayerId, affected: Option<PlayerId>) -> Result<(), Fault> {
    world.duel_reset_all(p)?;
    if let Some(affected) = affected {
        world.duel_reset_all(affected)?;
    }
    Ok(())
}

/// `PlayerDuelHandler.process` (PlayerDuelHandler.java:30-75): the tests every duel packet goes through first.
pub fn handle(world: &mut GameWorld, p: PlayerId, d: &inbound::PlayerDuel, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let affected = world.player(p).duel.recipient;
    if Some(p) == affected {
        return unset(world, p, affected);
    }
    if !world.config.game.member_world {
        return unset(world, p, affected);
    }
    if is_iron(world.player(p)) {
        message(world, p, "You are an Ironman. You stand alone.")?;
        return unset(world, p, affected);
    }
    if world.player(p).duel.confirm_accepted && affected.is_some_and(|a| world.player(a).duel.confirm_accepted) {
        return Ok(());
    }
    let player = world.player(p);
    if busy(player) || npc_ai::in_wilderness(player.mob.x, player.mob.y) {
        return unset(world, p, affected);
    }
    // Point.inModRoom (Point.java:264-266).
    if player.in_bounds(64, 1639, 80, 1643) {
        message(world, p, "You cannot duel in here!")?;
        return unset(world, p, affected);
    }
    match d.op {
        Op::PlayerDuel => request(world, p, d.target_player_id),
        Op::DuelFirstAccepted => accept_first(world, p),
        Op::DuelSecondAccepted => accept_second(world, p, cx),
        Op::DuelDeclined => decline(world, p),
        Op::DuelOfferItem => offer(world, p, d),
        Op::DuelFirstSettingsChanged => options(world, p, d),
        op => Err(Fault::illegal_argument(format!("not a duel packet: {}", op.name()))),
    }
}

/// PLAYER_DUEL (PlayerDuelHandler.java:77-145).
fn request(world: &mut GameWorld, p: PlayerId, index: i32) -> Result<(), Fault> {
    // World.getPlayer: an index past the list throws (PlayerDuelHandler.java:79, World.java:263-265).
    let affected = by_index(world, index)?.filter(|&a| {
        let (me, them) = (world.player(p), world.player(a));
        !(them.duel.active || !me.mob.within_range_of(&them.mob, 8) || me.duel.active)
    });
    let Some(affected) = affected else {
        world.set_duel_recipient(p, None);
        return world.duel_reset_all(p);
    };
    let (me, them) = (world.player(p), world.player(affected));
    if is_iron(them) {
        let line = format!("{} is an Ironman. {} stands alone.", them.username, if them.male { "He" } else { "She" });
        message(world, p, &line)?;
        return unset(world, p, Some(affected));
    }
    let setting = them.privacy_setting(BLOCK_DUEL, them.profile.custom_privacy_options);
    let block_all = setting == 2;
    let block_non_friends = setting == 1;
    if (block_all
        || (block_non_friends && !them.friends.contains_key(&me.username_hash))
        || them.ignores.contains(me.username_hash))
        && !me.is_mod()
    {
        return Ok(());
    }
    if !them.mob.within_range_of(&me.mob, 4)
        || !reach::can_reach_mob(world, me.mob.x, me.mob.y, them.mob.x, them.mob.y)?
    {
        message(world, p, "I'm not near enough")?;
        return world.duel_reset_all(p);
    }
    if !reach::path(world, me.mob.x, me.mob.y, them.mob.x, them.mob.y)? {
        message(world, p, "There is an obstacle in the way")?;
        return world.duel_reset_all(p);
    }
    world.set_duel_recipient(p, Some(affected));
    let (me, them) = (world.player(p), world.player(affected));
    if !me.duel.active && them.duel.recipient == Some(p) && !them.duel.active {
        actions::reset_path(world, p)?;
        world.player_mut(p).duel.active = true;
        world.player_mut(p).duel.clear_options();
        actions::reset_all_except_dueling(world, p)?;
        actions::reset_path(world, affected)?;
        world.player_mut(affected).duel.active = true;
        world.player_mut(affected).duel.clear_options();
        actions::reset_all_except_dueling(world, affected)?;
        let (mine, theirs) = (world.player(p).index, world.player(affected).index);
        items::send(world, p, DuelWindow { server_index: theirs })?;
        items::send(world, affected, DuelWindow { server_index: mine })
    } else {
        let text = if them.duel.active {
            format!("{} is already in a duel", them.username)
        } else {
            "Sending duel request".to_string()
        };
        items::send(world, p, ServerMessage { icon: 0, r#type: INVENTORY, message: text })?;
        let (me, them) = (world.player(p), world.player(affected));
        let p_level = view::combat_level(world, &me.max_level)?;
        let a_level = view::combat_level(world, &them.max_level)?;
        let wish = ServerMessage {
            icon: view::icon(world, me),
            r#type: INVENTORY,
            message: format!(
                "{} {}(level-{p_level})@whi@ wishes to duel with you",
                me.username,
                lvl_diff_colour(a_level - p_level)
            ),
        };
        items::send(world, affected, wish)
    }
}

/// `Formulae.getLvlDiffColour` (Formulae.java:483-502).
pub fn lvl_diff_colour(diff: i32) -> &'static str {
    if diff < -9 {
        "@red@"
    } else if diff < -6 {
        "@or3@"
    } else if diff < -3 {
        "@or2@"
    } else if diff < 0 {
        "@or1@"
    } else if diff > 9 {
        "@gre@"
    } else if diff > 6 {
        "@gr3@"
    } else if diff > 3 {
        "@gr2@"
    } else if diff > 0 {
        "@gr1@"
    } else {
        "@whi@"
    }
}

/// The recipient of a packet past the first screen's tests, none when the duel is reset instead.
fn other_side(world: &GameWorld, p: PlayerId) -> Option<PlayerId> {
    let affected = world.player(p).duel.recipient?;
    if busy(world.player(affected)) || !world.player(p).duel.active || !world.player(affected).duel.active {
        return None;
    }
    Some(affected)
}

/// DUEL_FIRST_ACCEPTED (PlayerDuelHandler.java:146-163).
fn accept_first(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(affected) = other_side(world, p) else { return world.duel_reset_all(p) };
    world.player_mut(p).duel.accepted = true;
    items::send(world, p, DuelAccept { other: false, accepted: true })?;
    items::send(world, affected, DuelAccept { other: true, accepted: true })?;
    if world.player(affected).duel.accepted {
        send_confirm(world, p)?;
        send_confirm(world, affected)?;
    }
    Ok(())
}

/// DUEL_SECOND_ACCEPTED (PlayerDuelHandler.java:164-308): the screens closed, the rules applied, the walk to the
/// opponent.
fn accept_second(world: &mut GameWorld, p: PlayerId, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    let affected = other_side(world, p).filter(|&a| world.player(p).duel.accepted && world.player(a).duel.accepted);
    let Some(affected) = affected else { return world.duel_reset_all(p) };
    world.player_mut(p).duel.confirm_accepted = true;
    if !world.player(affected).duel.confirm_accepted {
        return Ok(());
    }
    items::send(world, p, DuelClose {})?;
    items::send(world, affected, DuelClose {})?;
    message(world, p, "Commencing Duel!")?;
    message(world, affected, "Commencing Duel!")?;
    actions::reset_all_except_dueling(world, p)?;
    actions::reset_all_except_dueling(world, affected)?;
    if !check_duel_items(world.player(p))
        || !check_duel_items(world.player(affected))
        || !stake_held(world, world.player(p))
        || !stake_held(world, world.player(affected))
    {
        actions::reset_all(world, p)?;
        return actions::reset_all(world, affected);
    }
    if world.player(p).duel.options[NO_WEAPONS] {
        if world.config.custom.want_equipment_tab {
            if !unequip_all(world, p, affected)? || !unequip_all(world, affected, p)? {
                return Ok(());
            }
        } else {
            // The opponent's request names this player, which unequipItem never reads (Equipment.java:161-290).
            for side in [p, affected] {
                let carried: Vec<_> = world.player(side).inventory.iter().cloned().collect();
                for item in carried {
                    if item.wielded() {
                        // Each comes off whatever unequip answers (PlayerDuelHandler.java:224, :231).
                        let _ = items::unequip(world, side, &item, ItemSource::Inventory, true, false)?;
                    }
                }
            }
            for side in [p, affected] {
                items::send(world, side, PlaySound { name: "click".to_string() })?;
                world_entry::send_inventory(world, side)?;
                world_entry::send_equipment_stats(world, side)?;
            }
        }
    }
    if world.player(p).duel.options[NO_PRAYER] {
        reset_prayers(world, p)?;
        reset_prayers(world, affected)?;
    }
    world.player_mut(p).mob.busy = true;
    world.player_mut(affected).mob.busy = true;
    let (x, y) = (world.player(affected).mob.x, world.player(affected).mob.y);
    movement::walk_to_entity(world, MobRef::Player(p), x, y)?;
    let action =
        world.walk_to_mob(MobRef::Player(affected), 1, Box::new(move |world, player| arrived(world, player, affected)));
    world.set_walk_to_action(p, Some(action));
    Ok(())
}

/// The walk's end beside the opponent (PlayerDuelHandler.java:243-304).
fn arrived(world: &mut GameWorld, player: PlayerId, other: PlayerId) -> Result<(), Fault> {
    world.player_mut(player).mob.busy = false;
    world.player_mut(other).mob.busy = false;
    actions::reset_path(world, player)?;
    let (me, them) = (&world.player(player).mob, &world.player(other).mob);
    let (x, y) = (them.x, them.y);
    if !reach::can_reach_mob(world, me.x, me.y, x, y)? {
        return world.duel_reset_all(player);
    }
    actions::reset_path(world, other)?;
    actions::reset_all_except_dueling(world, player)?;
    actions::reset_all_except_dueling(world, other)?;
    let (x, y) = (world.player(other).mob.x, world.player(other).mob.y);
    movement::set_location(world, MobRef::Player(player), x, y)?;
    let now = world.game_time();
    world.player_mut(player).mob.set_sprite(9);
    world.set_opponent(MobRef::Player(player), Some(MobRef::Player(other)));
    world.player_mut(player).mob.combat_timer = now;
    world.player_mut(other).mob.set_sprite(8);
    world.set_opponent(MobRef::Player(other), Some(MobRef::Player(player)));
    world.player_mut(other).mob.combat_timer = now;
    // The lower combat level strikes first; at equal levels one draw on the pair's stream
    // (PlayerDuelHandler.java:283-296).
    let mine = view::combat_level(world, &world.player(player).max_level)?;
    let theirs = view::combat_level(world, &world.player(other).max_level)?;
    let (attacker, opponent) = if mine > theirs {
        (other, player)
    } else if theirs > mine {
        (player, other)
    } else {
        let pair = purpose::duel_pair(world.player(player).username_hash, world.player(other).username_hash);
        let s = world.streams.stream(purpose::DUEL_FIRST, pair);
        if world.streams.next_int_below(s, 2)? == 1 { (player, other) } else { (other, player) }
    };
    combat::start_duel_fight(world, attacker, opponent)
}

/// `Prayers.resetPrayers`: every one off, then all sent.
fn reset_prayers(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player_mut(p);
    player.prayers.fill(false);
    let active = player.prayers.clone();
    items::send(world, p, PrayersActive { active })
}

/// The tab's every slot taken off for no weapons; a full inventory calls the duel off
/// (PlayerDuelHandler.java:195-219).
fn unequip_all(world: &mut GameWorld, side: PlayerId, other: PlayerId) -> Result<bool, Fault> {
    for i in 0..EQUIPMENT_SLOTS {
        let Some(item) = world.player(side).equipment[i].clone() else { continue };
        if !items::unequip(world, side, &item, ItemSource::Equipment, true, false)? {
            world.duel_reset_all(side)?;
            message(world, side, "Your inventory is full and you can't unequip your items. Cancelling duel.")?;
            message(world, other, "Your opponent needs to clear his inventory. Cancelling duel.")?;
            return Ok(false);
        }
    }
    Ok(true)
}

/// `Duel.checkDuelItems` (Duel.java:158-167): each staked item still in the inventory's last stack of it.
fn check_duel_items(p: &Player) -> bool {
    p.duel.offer.iter().all(|i| {
        usize::try_from(items::last_index_by_id(p, i.id(), i.noted()))
            .ok()
            .is_some_and(|idx| p.inventory.iter().as_slice()[idx].amount() >= i.amount())
    })
}

/// Every stake of an id together against what the player holds of it: the inventory's stacks of that notedness, and
/// on a tab world the worn item for an un-noted one, which [`drop_on_death`] pays from.
/// A deliberate deviation (design §2, D-duel-stakes).
fn stake_held(world: &GameWorld, p: &Player) -> bool {
    let mut staked: Vec<((i32, bool), i64)> = Vec::new();
    for i in &p.duel.offer {
        let key = (i.id(), i.noted());
        match staked.iter_mut().find(|(k, _)| *k == key) {
            Some((_, sum)) => *sum += i64::from(i.amount()),
            None => staked.push((key, i64::from(i.amount()))),
        }
    }
    staked.into_iter().all(|((id, noted), amount)| {
        let mut held = i64::from(items::count_id(p, id, noted));
        if !noted
            && world.config.custom.want_equipment_tab
            && let Some(slot) = usize::try_from(items::equipment_slot_of(p, id)).ok()
        {
            held += i64::from(p.equipment[slot].as_ref().expect("the slot found").amount());
        }
        amount <= held
    })
}

/// DUEL_DECLINED (PlayerDuelHandler.java:309-319).
fn decline(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(affected) = other_side(world, p) else { return world.duel_reset_all(p) };
    message(world, affected, "Other player left duel screen")?;
    world.duel_reset_all(p)
}

/// DUEL_OFFER_ITEM (PlayerDuelHandler.java:320-402): the stake replaced, up to eight items, each refused as
/// upstream refuses it.
fn offer(world: &mut GameWorld, p: PlayerId, b: &inbound::PlayerDuel) -> Result<(), Fault> {
    let affected = other_side(world, p).filter(|&a| {
        let (d, o) = (&world.player(p).duel, &world.player(a).duel);
        !((d.accepted && o.accepted) || d.confirm_accepted || o.confirm_accepted)
    });
    let Some(affected) = affected else { return world.duel_reset_all(p) };
    for side in [p, affected] {
        let d = &mut world.player_mut(side).duel;
        d.accepted = false;
        d.confirm_accepted = false;
    }
    world.player_mut(p).duel.offer.clear();
    let item_count = b.duel_count.min(8);
    for i in 0..item_count.max(0) as usize {
        let id = at(&b.duel_catalog_ids, i)?;
        let amount = at(&b.duel_amounts, i)?;
        if amount < 1 {
            continue;
        }
        let noted = at(&b.duel_noted, i)?;
        if noted && !world.config.bank.want_bank_notes {
            message(world, p, "Notes can no longer be staked with other players.")?;
            message(world, p, "You may either deposit it in the bank or sell to a shop instead.")?;
            send_opponent_items(world, p)?;
            continue;
        }
        let d = items::def_of(world, id)?;
        let stackable = d.is_stackable;
        if d.is_untradable && !world.config.retro.can_offer_untradeables {
            message(world, p, "This object cannot be added to a duel offer")?;
            send_opponent_items(world, p)?;
            continue;
        }
        if id > world.player(affected).profile.max_item_id {
            message(world, p, "The other player is unable to receive the staked object")?;
            send_opponent_items(world, p)?;
            continue;
        }
        // The staker reads both lines; the other side reads neither (PlayerDuelHandler.java:366-375).
        let opted_out = world.player(p).cache.contains_key("cert_optout");
        let other_opted_out = world.player(affected).cache.contains_key("cert_optout");
        if items::is_cert(id) && (opted_out || other_opted_out) {
            if opted_out {
                message(world, p, "You have opted out of dueling certs with other players")?;
            }
            if other_opted_out {
                message(world, p, "The other player has opted out of dueling certs with players")?;
            }
            send_opponent_items(world, p)?;
            continue;
        }
        if is_rune(world, id)? && !world.player(p).duel.options[NO_MAGIC] {
            runes_staked(world, p, affected)?;
            send_settings(world, p)?;
            send_settings(world, affected)?;
            continue;
        }
        let inv_count = items::count_id(world.player(p), id, noted);
        let duel_count = world.player(p).duel.count_offered(id);
        // The worn copy stands in for one entry, once every copy carried is offered. A deliberate deviation (design §2, D-duel-stakes).
        if amount > inv_count.wrapping_sub(duel_count)
            && !(world.config.custom.want_equipment_tab
                && amount == 1
                && duel_count == inv_count
                && items::has_equipped(world, p, id))
        {
            return world.duel_reset_all(p);
        }
        offer_add(&mut world.player_mut(p).duel.offer, Item::new(id, amount, noted, false), stackable);
    }
    send_opponent_items(world, affected)?;
    send_opponent_items(world, p)
}

/// Whether the item's name has "-rune" in it, whatever its case.
fn is_rune(world: &GameWorld, id: i32) -> Result<bool, Fault> {
    let d = items::def_of(world, id)?;
    Ok(d.name.as_ref().ok_or_else(Fault::null_pointer)?.to_lowercase().contains("-rune"))
}

/// Runes staked forbid magic on both sides, and both are told.
fn runes_staked(world: &mut GameWorld, p: PlayerId, affected: PlayerId) -> Result<(), Fault> {
    world.player_mut(p).duel.options[NO_MAGIC] = true;
    world.player_mut(affected).duel.options[NO_MAGIC] = true;
    message(world, p, "When runes are staked, magic can't be used during the duel")?;
    message(world, affected, "When runes are staked, magic can't be used during the duel")
}

fn send_settings(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let options = world.player(p).duel.options.to_vec();
    items::send(world, p, DuelSettings { options })
}

/// DUEL_FIRST_SETTINGS_CHANGED (PlayerDuelHandler.java:403-452): both sides' options, runes staked forbidding
/// magic.
fn options(world: &mut GameWorld, p: PlayerId, b: &inbound::PlayerDuel) -> Result<(), Fault> {
    let affected = other_side(world, p)
        .filter(|&a| !(world.player(p).duel.confirm_accepted || world.player(a).duel.confirm_accepted));
    let Some(affected) = affected else { return world.duel_reset_all(p) };
    let sent = [b.disallow_retreat, b.disallow_magic, b.disallow_prayer, b.disallow_weapons];
    for side in [p, affected] {
        let d = &mut world.player_mut(side).duel;
        d.confirm_accepted = false;
        d.accepted = false;
        for (i, &flag) in sent.iter().enumerate() {
            d.options[i] = flag == 1;
        }
    }
    for side in [p, affected] {
        let staked = world.player(side).duel.offer.clone();
        for item in staked {
            if is_rune(world, item.id())? && !world.player(p).duel.options[NO_MAGIC] {
                runes_staked(world, p, affected)?;
            }
        }
    }
    send_settings(world, p)?;
    send_settings(world, affected)
}

/// `sendDuelOpponentItems` (ActionSender.java:345-376): the other side's stake, each id past the client's highest a
/// placeholder.
fn send_opponent_items(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(with) = world.player(p).duel.recipient else { return Ok(()) };
    let staked = world.player(with).duel.offer.clone();
    let mut items = Vec::with_capacity(staked.len());
    for i in &staked {
        let id = world_entry::safe_item_id(world, world.player(p), i.id(), i.noted())?;
        if i.noted() && !world.player(p).profile.noted_items {
            let line = format!(
                "@whi@Other player is staking @gre@{} @yel@{}",
                i.amount(),
                items::name(items::def_of(world, i.id())?)
            );
            quest_message(world, p, &line)?;
        }
        items.push(Offered { id, amount: i.amount(), noted: i.noted() });
    }
    let notes = world.config.bank.want_bank_notes;
    items::send(world, p, DuelOpponentItems { items, notes })
}

/// `sendDuelConfirmScreen` (ActionSender.java:258-312): an authentic client is told of each noted item staked
/// against it.
fn send_confirm(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(with) = world.player(p).duel.recipient else { return Ok(()) };
    let theirs = world.player(with).duel.offer.clone();
    if !world.player(p).profile.noted_items {
        for i in &theirs {
            if i.noted() {
                let line = format!(
                    "@ran@Please Confirm: @whi@Other player is staking @gre@{} @yel@{}",
                    i.amount(),
                    items::name(items::def_of(world, i.id())?)
                );
                quest_message(world, p, &line)?;
            }
        }
    }
    let me = world.player(p);
    let confirm = DuelConfirm {
        with: world.player(with).username.clone(),
        theirs: shown(&theirs),
        mine: shown(&me.duel.offer),
        notes: world.config.bank.want_bank_notes,
        options: me.duel.options.to_vec(),
    };
    items::send(world, p, confirm)
}

/// `NumberFormat.getNumberInstance(Locale.US).format(amount)`: the digits in groups of three.
fn grouped(amount: i32) -> String {
    let digits = i64::from(amount).abs().to_string();
    let mut out = String::new();
    if amount < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Each staked item from the inventory's last stack of it onto the tile, the opponent's. A stake no longer carried
/// is missing. The death log's row lists what dropped. Both saved.
///
/// On a tab world a stake worn since it was offered is taken from the worn item and dropped, whole stacks too.
/// A deliberate deviation (design §2, D-duel-stakes).
pub fn drop_on_death(world: &mut GameWorld, p: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let opponent = world.player(p).duel.recipient;
    let staked = world.player(p).duel.offer.clone();
    if opponent.is_none() && !staked.is_empty() {
        return Err(Fault::illegal_state("a duel with a stake has no opponent: both are cleared together"));
    }
    // Death.DeathLog: the killer as Player.toString (Player.java:2991-2993).
    let me = world.player(p);
    let by = match opponent.map(|o| world.player(o)) {
        None => "null".to_string(),
        Some(k) => format!("[Player:{}:{} @ ({}, {})]", k.index, k.username, k.mob.x, k.mob.y),
    };
    let head = format!("{} was killed (duel:true) by {by} on ({}, {}) and dropped ", me.username, me.mob.x, me.mob.y);
    let mut dropped = String::new();
    for item in &staked {
        let me = world.player(p);
        let (x, y) = (me.mob.x, me.mob.y);
        let carried = usize::try_from(items::last_index_by_id(me, item.id(), item.noted()))
            .ok()
            .map(|idx| me.inventory.iter().as_slice()[idx].clone())
            .filter(|carried| item.amount() <= carried.amount());
        let Some(carried) = carried else {
            let slot = if item.noted() || !world.config.custom.want_equipment_tab {
                None
            } else {
                usize::try_from(items::equipment_slot_of(me, item.id())).ok()
            };
            let worn = slot.and_then(|slot| me.equipment[slot].clone());
            if let Some(worn) = worn
                && worn.amount() >= item.amount()
                && items::equipment_remove(world, p, &worn, item.amount(), true)? != -1
            {
                let name = items::name(items::def_of(world, item.id())?).to_string();
                dropped.push_str(&format!("([id:{}] {name} x {}),", item.id(), grouped(item.amount())));
                let g = world.drop_item(item.id(), item.amount(), false, opponent, x, y, false, 200);
                world.left(g, p, crate::audit::audit_log::STAKE);
                continue;
            }
            world.log(&format!(
                "Missing staked item [{}, {}] from = {}; to = {};",
                item.id(),
                item.amount(),
                world.player(p).username,
                opponent.map_or("null".to_string(), |o| world.player(o).username.clone())
            ));
            continue;
        };
        items::remove_inventory_item(world, p, &carried, item.amount())?;
        let name = items::name(items::def_of(world, item.id())?).to_string();
        dropped.push_str(&format!("([id:{}] {name} x {}),", item.id(), grouped(item.amount())));
        let g = world.drop_item(item.id(), item.amount(), item.noted(), opponent, x, y, false, 200);
        world.left(g, p, crate::audit::audit_log::STAKE);
    }
    let line = format!("{head}{}", if dropped.is_empty() { "Nothing" } else { dropped.as_str() });
    cx.seams.generic_logged(world, p, &line)?;
    if let Some(opponent) = opponent {
        cx.seams.save_together(world, p, opponent)?;
    }
    Ok(())
}
