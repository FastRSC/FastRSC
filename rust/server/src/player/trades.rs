//! The trades' packets (`fastrsc.server.player.Trades`), `PlayerTradeHandler` (handlers/PlayerTradeHandler.java):
//! the custom client's 142 (trade request), 55 (first screen accepted), 230 (declined), 46 (offer) and 104 (second
//! screen accepted), and the item transfer that ends a trade. Both clients of a custom world can confirm, so the
//! second screen always comes before the transfer.

use super::items::{self, message, quest_message};
use super::packets::Cx;
use crate::action::{actions, reach};
use crate::content::ItemSource;
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::pid_order::SLOTS;
use crate::model::player::item::{Item, ItemRef};
use crate::model::player::player::INVENTORY_SIZE;
use crate::model::player::player_cache::CacheValue;
use crate::model::player::trade::OFFER_SLOTS;
use crate::model::{GameWorld, MobRef, Player, PlayerId};
use crate::protocol::inbound::{self, Op};
use crate::protocol::outbound::{
    Offered, ServerMessage, TradeAccept, TradeConfirm, TradeItems, TradeRequest, TradeWindow,
};

/// `PlayerSettings.PRIVACY_BLOCK_TRADE_REQUESTS`.
const BLOCK_TRADE: usize = 2;
/// `AuditLog.TRADE`.
const TRADE: &str = "trade";

/// `i -> playerSlots[i]`: the player at a server index, none for a free slot; an index past the list throws
/// (World.java:263-265).
pub fn by_index(world: &GameWorld, index: i32) -> Result<Option<PlayerId>, Fault> {
    if index < 0 || index as usize >= SLOTS {
        return Err(Fault::index_out_of_bounds(format!("Index {index} out of bounds for length {SLOTS}")));
    }
    Ok(world.roster.slot(index))
}

/// The server's `online`: in the world list and not removed.
pub fn online(world: &GameWorld, p: PlayerId) -> bool {
    !world.player(p).mob.removed && world.roster.has(&world.players, p)
}

/// An array a packet may lack, read at `i`.
pub fn at<T: Copy>(array: &Option<Vec<T>>, i: usize) -> Result<T, Fault> {
    let array = array.as_ref().ok_or_else(Fault::null_pointer)?;
    array
        .get(i)
        .copied()
        .ok_or_else(|| Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", array.len())))
}

/// `Player.isIronMan` for the four modes that may not trade.
pub fn is_iron(p: &Player) -> bool {
    (1..=4).contains(&p.iron_man)
}

/// `PlayerTradeHandler.busy` (PlayerTradeHandler.java:25-27).
fn busy(p: &Player) -> bool {
    p.mob.busy || p.ranging() || p.accessing_bank || p.duel.active || p.mob.in_combat()
}

/// `Trades.handle`.
pub fn handle(world: &mut GameWorld, p: PlayerId, t: &inbound::PlayerTrade, cx: &mut Cx<'_>) -> Result<(), Fault> {
    if world.config.retro.no_confirm_trades {
        return Err(Fault::not_built("no_confirm_trades is not modelled"));
    }
    if busy(world.player(p)) {
        return world.trade_reset_all(p);
    }
    // Any trade packet past the busy test interrupts the player's plugins (PlayerTradeHandler.java:47).
    world.interrupt_plugins(p);
    match t.op {
        Op::PlayerInitTradeRequest => request(world, p, t.target_player_id),
        Op::PlayerAcceptedInitTradeRequest => accept_first(world, p, t.trade_accepted, cx),
        Op::PlayerAddedItemsToTradeOffer => offer(world, p, t),
        Op::PlayerDeclinedTrade => decline(world, p),
        Op::PlayerAcceptedTrade => accept_second(world, p, cx),
        op => Err(Fault::illegal_argument(format!("not a trade packet: {}", op.name()))),
    }
}

/// `PlayerTradeHandler.process`, PLAYER_INIT_TRADE_REQUEST (PlayerTradeHandler.java:55-182).
fn request(world: &mut GameWorld, p: PlayerId, target_index: i32) -> Result<(), Fault> {
    // World.getPlayer: an index past the list throws (PlayerTradeHandler.java:57, World.java:263-265).
    let Some(other) = by_index(world, target_index)? else { return Ok(()) };
    if is_iron(world.player(p)) {
        message(world, p, "You are an Ironman. You stand alone.")?;
        return world.trade_reset_all(p);
    }
    if is_iron(world.player(other)) {
        let line = format!("{} is an Ironman. They stand alone.", world.player(other).username);
        message(world, p, &line)?;
        return world.trade_reset_all(p);
    }
    if world.player(other).trade.active {
        return message(world, p, "That person is already trading");
    }
    if world.player(other).duel.active || world.player(p).trade.active {
        return world.trade_reset_all(p);
    }
    if p == other {
        return world.trade_reset_all(p);
    }
    let (me, them) = (world.player(p), world.player(other));
    let setting = them.privacy_setting(BLOCK_TRADE, them.profile.custom_privacy_options);
    let block_all = setting == 2;
    let block_non_friends = setting == 1;
    if (block_all
        || (block_non_friends && !them.friends.contains_key(&me.username_hash))
        || them.ignores.contains(me.username_hash))
        && !me.is_mod()
    {
        return Ok(());
    }
    if !them.mob.within_range_of(&me.mob, 4) {
        message(world, p, "I'm not near enough")?;
        return world.trade_reset_all(p);
    }
    if !reach::path(world, me.mob.x, me.mob.y, them.mob.x, them.mob.y)? {
        message(world, p, "There is an obstacle in the way")?;
        world.trade_reset_all(p)?;
        return actions::reset_path(world, p);
    }
    world.set_trade_recipient(p, Some(other));
    let (me, them) = (world.player(p), world.player(other));
    if !me.trade.active && them.trade.recipient == Some(p) && !them.trade.active {
        world.player_mut(p).trade.active = true;
        actions::reset_path(world, p)?;
        actions::reset_all_except_trading(world, p)?;
        world.player_mut(other).trade.active = true;
        actions::reset_path(world, other)?;
        actions::reset_all_except_trading(world, other)?;
        let (mine, theirs) = (world.player(p).index, world.player(other).index);
        items::send(world, p, TradeWindow { server_index: theirs })?;
        items::send(world, other, TradeWindow { server_index: mine })?;
        remind_of_confirm(world, p, other)
    } else {
        let text = if them.trade.active {
            format!("{} is already in a trade", them.username)
        } else {
            "Sending trade request".to_string()
        };
        let request = TradeRequest { icon: crate::view::icon(world, me), sender: me.username.clone() };
        items::send(world, p, ServerMessage { icon: 0, r#type: 7, message: text })?;
        items::send(world, other, request)
    }
}

/// The reminders at a trade window's opening on a world that confirms trades, when one client has no confirm screen
/// (PlayerTradeHandler.java:125-170).
fn remind_of_confirm(world: &mut GameWorld, p: PlayerId, other: PlayerId) -> Result<(), Fault> {
    let p_cannot = !world.player(p).profile.trade_confirm_screen;
    let other_cannot = !world.player(other).profile.trade_confirm_screen;
    if p_cannot == other_cannot {
        return Ok(());
    }
    let (cannot, can) = if p_cannot { (p, other) } else { (other, p) };
    message(world, cannot, "Reminder: This world requires confirm trades")?;
    message(world, cannot, "Other player may only finish trade if they use ::oldtrade")?;
    if !no_trade_confirm(world, can, 1) {
        message(world, can, "The other player will not be able to complete trade")?;
        message(world, can, "To overcome this use ::oldtrade to temporary disable confirm trade")
    } else {
        let time_since = ((world.wall_time() - no_trade_confirm_time(world.player(can))) / 60000) as i32;
        message(world, can, "The other player cannot confirm trades")?;
        message(world, can, &format!("You still have {} minutes for no confirm trade", 1.max(5 - time_since)))?;
        message(world, can, "You can renew the time with ::oldtrade")
    }
}

/// `Player.hasNoTradeConfirm` (Player.java:1575-1581): `::oldtrade` was said within 5 minutes less these.
fn no_trade_confirm(world: &GameWorld, p: PlayerId, at_least_minutes: i64) -> bool {
    world.wall_time() - no_trade_confirm_time(world.player(p)) < 0.max(5 - at_least_minutes) * 60000
}

/// `Player.getNoTradeConfirmTime` (Player.java:1583-1588), the cache's `last_noconfirm`.
fn no_trade_confirm_time(p: &Player) -> i64 {
    match p.cache.get("last_noconfirm") {
        Some(CacheValue::Long(t)) => *t,
        _ => 0,
    }
}

/// `PLAYER_ACCEPTED_INIT_TRADE_REQUEST` (PlayerTradeHandler.java:183-219): a client with no confirm screen accepts
/// by its flag, and the trade is done at once when neither player confirms.
fn accept_first(world: &mut GameWorld, p: PlayerId, flag: i32, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let Some(other) = world.player(p).trade.recipient else { return world.trade_reset_all(p) };
    if busy(world.player(other)) || !world.player(p).trade.active || !world.player(other).trade.active {
        return world.trade_reset_all(p);
    }
    let p_screen = world.player(p).profile.trade_confirm_screen;
    let other_screen = world.player(other).profile.trade_confirm_screen;
    let accepted = p_screen || flag == 1;
    world.player_mut(p).trade.accepted = accepted;
    items::send(world, other, TradeAccept { other: true, accepted })?;
    let p_no_confirm = !p_screen || no_trade_confirm(world, p, 0);
    let other_no_confirm = !other_screen || no_trade_confirm(world, other, 0);
    if !world.player(other).trade.accepted {
        return Ok(());
    }
    if p_screen && other_screen {
        send_second_screen(world, p)?;
        send_second_screen(world, other)
    } else if p_no_confirm && other_no_confirm {
        perform_trade(world, p, other, cx)
    } else {
        world.trade_reset_all(p)?;
        world.trade_reset_all(other)?;
        message(world, p, "Trade could not complete")?;
        message(world, other, "Trade could not complete")
    }
}

/// `PLAYER_ADDED_ITEMS_TO_TRADE_OFFER` (PlayerTradeHandler.java:220-309).
fn offer(world: &mut GameWorld, p: PlayerId, b: &inbound::PlayerTrade) -> Result<(), Fault> {
    let Some(other) = world.player(p).trade.recipient else { return world.trade_reset_all(p) };
    let (t, o) = (&world.player(p).trade, &world.player(other).trade);
    if busy(world.player(other))
        || !t.active
        || !o.active
        || (t.accepted && o.accepted)
        || t.confirm_accepted
        || o.confirm_accepted
    {
        return world.trade_reset_all(p);
    }
    if t.accepted {
        world.player_mut(p).trade.accepted = false;
        items::send(world, p, TradeAccept { other: false, accepted: false })?;
    }
    if world.player(other).trade.accepted {
        world.player_mut(other).trade.accepted = false;
        items::send(world, other, TradeAccept { other: false, accepted: false })?;
    }
    world.player_mut(p).trade.confirm_accepted = false;
    world.player_mut(other).trade.confirm_accepted = false;
    world.player_mut(p).trade.offer.clear();
    let notes = world.config.bank.want_bank_notes;
    let item_count = b.trade_count.min(12);
    for i in 0..item_count.max(0) as usize {
        let id = at(&b.trade_catalog_ids, i)?;
        let amount = at(&b.trade_amounts, i)?;
        let noted = at(&b.trade_noted, i);
        let d = items::def(world, id);
        if amount < 1 {
            world.player_mut(p).requires_offer_update = true;
            continue;
        }
        let noted = noted?;
        if noted && !notes {
            message(world, p, "Notes can no longer be traded with other players.")?;
            message(world, p, "You may either deposit it in the bank or sell to a shop instead.")?;
            world.player_mut(p).requires_offer_update = true;
            continue;
        }
        let d = d.ok_or_else(Fault::null_pointer)?;
        let (stacks, members_only) = (d.is_stackable, d.is_members_only);
        if d.is_untradable && !world.config.retro.can_offer_untradeables {
            message(world, p, "This object cannot be traded with other players")?;
            world.player_mut(p).requires_offer_update = true;
            continue;
        }
        if id > world.player(other).profile.max_item_id {
            message(world, p, "The other player is unable to receive the offered object")?;
            world.player_mut(p).requires_offer_update = true;
            continue;
        }
        if id > world.player(p).profile.max_item_id {
            message(world, p, "You don't even know what that is...!")?;
            message(world, p, "Definitely update your client before trying to trade that item.")?;
            continue;
        }
        if members_only && !world.config.game.member_world {
            world.player_mut(p).requires_offer_update = true;
            continue;
        }
        // The offerer reads both lines; the other side reads neither (PlayerTradeHandler.java:284-293).
        let opted_out = world.player(p).cache.contains_key("cert_optout");
        let other_opted_out = world.player(other).cache.contains_key("cert_optout");
        if items::is_cert(id) && (opted_out || other_opted_out) {
            if opted_out {
                message(world, p, "You have opted out of trading certs with other players")?;
            }
            if other_opted_out {
                message(world, p, "The other player has opted out of trading certs with players")?;
            }
            world.player_mut(p).requires_offer_update = true;
            continue;
        }
        let inv_count = count_id(world.player(p), id, noted);
        let trade_count = world.player(p).trade.count_offered(id);
        if amount > inv_count.wrapping_sub(trade_count) {
            return world.trade_reset_all(p);
        }
        offer_add(&mut world.player_mut(p).trade.offer, Item::new(id, amount, noted, false), stacks);
    }
    world.player_mut(other).requires_offer_update = true;
    world.player_mut(p).requires_offer_update = true;
    Ok(())
}

/// `ItemContainer.add` for an offer or a stake of twelve slots (ItemContainer.java:24-46): stacks merge, a single
/// takes amount 1. `stackable` is the item's definition's.
pub fn offer_add(offer: &mut Vec<ItemRef>, item: ItemRef, stackable: bool) {
    if item.amount() <= 0 || offer.len() >= OFFER_SLOTS {
        return;
    }
    if stackable || item.noted() {
        for existing in offer.iter() {
            if existing.id() == item.id() && existing.noted() == item.noted() && existing.amount() < i32::MAX {
                existing.set_amount(existing.amount().wrapping_add(item.amount()));
                return;
            }
        }
    } else if item.amount() > 1 {
        item.set_amount(1);
    }
    offer.push(item);
}

/// `PLAYER_DECLINED_TRADE` (PlayerTradeHandler.java:310-321).
fn decline(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(other) = world.player(p).trade.recipient else { return world.trade_reset_all(p) };
    if busy(world.player(other)) || !world.player(p).trade.active || !world.player(other).trade.active {
        return world.trade_reset_all(p);
    }
    message(world, other, "Other player has declined trade")?;
    world.trade_reset_all(p)
}

/// `PLAYER_ACCEPTED_TRADE` (PlayerTradeHandler.java:322-336).
fn accept_second(world: &mut GameWorld, p: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let Some(other) = world.player(p).trade.recipient else { return world.trade_reset_all(p) };
    let (t, o) = (&world.player(p).trade, &world.player(other).trade);
    if busy(world.player(other)) || !t.active || !o.active || !t.accepted || !o.accepted {
        return world.trade_reset_all(p);
    }
    world.player_mut(p).trade.confirm_accepted = true;
    if world.player(other).trade.confirm_accepted {
        perform_trade(world, p, other, cx)?;
    }
    Ok(())
}

/// `ActionSender.sendSecondTradeScreen` (ActionSender.java:1666-1733): an authentic client is told of each noted
/// item the other offers, as it cannot show a note, and gets no noted flags of theirs.
fn send_second_screen(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(with) = world.player(p).trade.recipient else { return Ok(()) };
    let theirs = world.player(with).trade.offer.clone();
    let mine = world.player(p).trade.offer.clone();
    if !world.player(p).profile.noted_items {
        for i in &theirs {
            if i.noted() {
                let line = format!(
                    "@ran@Please Confirm: @whi@Other player is offering @gre@{} @yel@{}",
                    i.amount(),
                    items::name(items::def_of(world, i.id())?)
                );
                quest_message(world, p, &line)?;
            }
        }
    }
    let (my_max, their_max) = (world.player(p).profile.max_item_id, world.player(with).profile.max_item_id);
    for i in &mine {
        if i.id() > my_max || i.id() > their_max {
            return Err(Fault::illegal_state(format!(
                "an offer holds item {}, which one side's client cannot show: the offer handler refuses it (PlayerTradeHandler.java:270-279)",
                i.id()
            )));
        }
    }
    let notes = world.config.bank.want_bank_notes;
    let confirm = TradeConfirm {
        with: world.player(with).username.clone(),
        theirs: shown(&theirs),
        their_notes: notes,
        mine: shown(&mine),
        my_notes: notes,
    };
    items::send(world, p, confirm)
}

/// `Trades.sendOfferUpdate`, `GameStateUpdater.processMessageQueue`'s tail (GameStateUpdater.java:1370-1373): the
/// offers sent at the end of the player's tick when either side changed.
pub fn send_offer_update(world: &mut GameWorld, p: PlayerId, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    if !world.player(p).requires_offer_update {
        return Ok(());
    }
    if let Some(with) = world.player(p).trade.recipient {
        let theirs = world.player(with).trade.offer.clone();
        let theirs = offered(world, p, &theirs)?;
        let mine = shown(&world.player(p).trade.offer);
        let notes = world.config.bank.want_bank_notes;
        items::send(world, p, TradeItems { theirs, mine, notes })?;
    }
    world.player_mut(p).requires_offer_update = false;
    Ok(())
}

/// `sendTradeItems`' other side (ActionSender.java:1766-1782): each id as `getSafeItemId` shows it to `p`, an
/// authentic client told of each noted item as it goes.
fn offered(world: &mut GameWorld, p: PlayerId, offer: &[ItemRef]) -> Result<Vec<Offered>, Fault> {
    let mut out = Vec::with_capacity(offer.len());
    for i in offer {
        if i.noted() && !world.player(p).profile.noted_items {
            let line = format!(
                "@whi@Other player offered @gre@{} @yel@{}",
                i.amount(),
                items::name(items::def_of(world, i.id())?)
            );
            quest_message(world, p, &line)?;
        }
        let id = world_entry::safe_item_id(world, world.player(p), i.id(), i.noted())?;
        out.push(Offered { id, amount: i.amount(), noted: i.noted() });
    }
    Ok(out)
}

/// An offer or a stake as its own side is shown it.
pub fn shown(offer: &[ItemRef]) -> Vec<Offered> {
    offer.iter().map(|i| Offered { id: i.id(), amount: i.amount(), noted: i.noted() }).collect()
}

/// `PlayerTradeHandler.performTrade` (PlayerTradeHandler.java:342-472).
fn perform_trade(world: &mut GameWorld, p: PlayerId, other: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let mine = world.player(p).trade.offer.clone();
    let theirs = world.player(other).trade.offer.clone();
    let my_required = required_slots(world, world.player(p), &theirs);
    let my_available = (INVENTORY_SIZE as i32 - world.player(p).inventory.len() as i32).wrapping_add(freed_slots(
        world,
        world.player(p),
        &mine,
    )?);
    let their_required = required_slots(world, world.player(other), &mine);
    let their_available = (INVENTORY_SIZE as i32 - world.player(other).inventory.len() as i32)
        .wrapping_add(freed_slots(world, world.player(other), &theirs)?);
    if their_required > their_available {
        message(world, p, "Other player doesn't have enough inventory space to receive the objects")?;
        message(world, other, "You don't have enough inventory space to receive the objects")?;
        return world.trade_reset_all(p);
    }
    if my_required > my_available {
        message(world, p, "You don't have enough inventory space to receive the objects")?;
        message(world, other, "Other player doesn't have enough inventory space to receive the objects")?;
        return world.trade_reset_all(p);
    }
    if !online(world, p) || !online(world, other) {
        return Ok(());
    }
    let mut my_worn = false;
    let mut their_worn = false;
    if !take_offer(world, p, &mine, p, &mut my_worn)? || !take_offer(world, other, &theirs, p, &mut their_worn)? {
        return Ok(());
    }
    // A worn item traded away flags its owner's appearance again a tick on (PlayerTradeHandler.java:421-443).
    if my_worn {
        update_appearance(world, p);
    }
    if their_worn {
        update_appearance(world, other);
    }
    let pair = world.audit_number();
    for i in &mine {
        if !online(world, other) {
            break;
        }
        // The room for both offers was counted above.
        let _ = items::inventory_add(world, other, i.id(), i.amount(), i.noted(), true)?;
        world.passed(p, other, i.id(), i.noted(), i64::from(i.amount()), TRADE, pair);
    }
    for i in &theirs {
        if !online(world, p) {
            break;
        }
        let _ = items::inventory_add(world, p, i.id(), i.amount(), i.noted(), true)?;
        world.passed(other, p, i.id(), i.noted(), i64::from(i.amount()), TRADE, pair);
    }
    // TradeLog.java:21-51: each offer as "id:amount," per item.
    cx.seams.trade_logged(world, p, other, &logged(&mine), &logged(&theirs))?;
    cx.seams.save_together(world, p, other)?;
    message(world, p, "Trade completed successfully")?;
    message(world, other, "Trade completed successfully")?;
    world.trade_reset_all(p)?;
    world.trade_reset_all(other)
}

/// The trade's "Update Appearance" `DelayedEvent` of one tick (PlayerTradeHandler.java:424-431).
struct UpdateAppearance {
    player: PlayerId,
}

impl Body for UpdateAppearance {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        world.player_mut(self.player).appearance_changed = true;
        world.stop_event(id);
        Ok(())
    }
}

fn update_appearance(world: &mut GameWorld, p: PlayerId) {
    let hash = world.player(p).username_hash;
    world.add_event(
        GameEvent::new(
            Some(MobRef::Player(p)),
            "fastrsc.server.player.Trades$UpdateAppearance",
            Dedup::AllowMultiple,
            1,
            Box::new(UpdateAppearance { player: p }),
        )
        .of_player(hash),
    );
}

/// The first half of the transfer, one side's offer out of its inventory: each item looked up as
/// `Inventory.get(item)` finds it, a worn one taken off first with no click (`CHECK_IF_EQUIPMENT_TAB`,
/// PlayerTradeHandler.java:382-385, :406-409; Equipment.java:262-268), then removed, a stack or note from the last
/// stacks of it, a single item as that very one. A missing item resets the initiator's trade and ends the transfer.
fn take_offer(
    world: &mut GameWorld,
    owner: PlayerId,
    offer: &[ItemRef],
    initiator: PlayerId,
    worn: &mut bool,
) -> Result<bool, Fault> {
    for item in offer {
        let Some(found) = get(world.player(owner), item) else {
            world.trade_reset_all(initiator)?;
            return Ok(false);
        };
        let stackable = items::def_of(world, found.id())?.is_stackable;
        if found.wielded() && !world.config.custom.want_equipment_tab {
            // A worn offer comes off and is traded whatever unequip answers (PlayerTradeHandler.java:384, :408).
            let _ = items::unequip(world, owner, &found, ItemSource::Inventory, true, false)?;
            *worn = true;
        }
        let amount = found.amount().min(item.amount());
        remove(world, owner, &found, amount, stackable || found.noted())?;
    }
    Ok(true)
}

/// `Inventory.get(item)` (Inventory.java:571-580): the last of the id and notedness holding enough.
fn get(p: &Player, item: &ItemRef) -> Option<ItemRef> {
    p.inventory
        .iter()
        .rev()
        .find(|it| it.id() == item.id() && it.noted() == item.noted() && it.amount() >= item.amount())
        .cloned()
}

/// `Inventory.remove(item, true, bypassItemId)` (Inventory.java:234-341): from the end, the very item first unless
/// bypassing, then on through the earlier stacks of the id while any is left.
fn remove(world: &mut GameWorld, p: PlayerId, found: &ItemRef, amount: i32, bypass: bool) -> Result<(), Fault> {
    let mut continue_removal = bypass;
    let mut to_remove = amount;
    let (found_id, found_noted) = (found.id(), found.noted());
    let mut index = world.player(p).inventory.len();
    while index > 0 {
        index -= 1;
        let it = world.player(p).inventory.get(index)?.clone();
        if (!items::same(&it, found) && !continue_removal)
            || (continue_removal && (it.id() != found_id || it.noted() != found_noted))
        {
            continue;
        }
        let stackable = items::def_of(world, it.id())?.is_stackable;
        if stackable || it.noted() {
            if it.amount() < to_remove {
                to_remove -= it.amount();
                world.audit_moved(p, crate::audit::audit_log::INVENTORY, it.id(), it.noted(), -i64::from(it.amount()));
                world.player_mut(p).inventory.remove(index)?;
                items::send_remove_item(world, p, index)?;
                continue_removal = true;
            } else if it.amount() == to_remove {
                world.audit_moved(p, crate::audit::audit_log::INVENTORY, it.id(), it.noted(), -i64::from(to_remove));
                to_remove = 0;
                world.player_mut(p).inventory.remove(index)?;
                items::send_remove_item(world, p, index)?;
                continue_removal = false;
            } else {
                it.set_amount(it.amount() - to_remove);
                world.audit_moved(p, crate::audit::audit_log::INVENTORY, it.id(), it.noted(), -i64::from(to_remove));
                to_remove = 0;
                items::send_inventory_update_item(world, p, index)?;
                continue_removal = false;
            }
        } else {
            if it.wielded() {
                // Inventory.java:315 goes on whatever the unequip answers.
                let _ = items::unequip(world, p, &it, ItemSource::Inventory, true, false)?;
            }
            to_remove -= it.amount();
            world.audit_moved(p, crate::audit::audit_log::INVENTORY, it.id(), it.noted(), -i64::from(it.amount()));
            world.player_mut(p).inventory.remove(index)?;
            items::send_remove_item(world, p, index)?;
            continue_removal = to_remove > 0;
        }
        if !continue_removal {
            return Ok(());
        }
    }
    Ok(())
}

/// `Inventory.countId(id, Optional.of(noted))` (Inventory.java:593-606).
fn count_id(p: &Player, id: i32, noted: bool) -> i32 {
    let mut n: i64 = 0;
    for i in p.inventory.iter() {
        if i.id() == id && i.noted() == noted {
            n += i64::from(i.amount());
            if n > i64::from(i32::MAX) {
                return i32::MAX;
            }
        }
    }
    n as i32
}

/// `Inventory.getRequiredSlots(List)` (Inventory.java:716-755).
fn required_slots(world: &GameWorld, p: &Player, list: &[ItemRef]) -> i32 {
    let mut n: i32 = 0;
    for item in list {
        let Some(d) = items::def(world, item.id()) else {
            n = n.wrapping_add(i32::MAX);
            continue;
        };
        if !d.is_stackable && !item.noted() {
            n = n.wrapping_add(item.amount());
            continue;
        }
        let mut need = 1;
        for inv in p.inventory.iter() {
            if inv.id() == item.id() && inv.noted() == item.noted() && inv.amount() != i32::MAX {
                need = i32::from(item.amount() > i32::MAX - inv.amount());
                break;
            }
        }
        n = n.wrapping_add(need);
    }
    n
}

/// `Inventory.getFreedSlots(List)` (Inventory.java:704-714).
fn freed_slots(world: &GameWorld, p: &Player, list: &[ItemRef]) -> Result<i32, Fault> {
    let mut n = 0;
    for item in list {
        let stack = items::def_of(world, item.id())?.is_stackable || item.noted();
        n += i32::from(!(stack && count_id(p, item.id(), item.noted()) > item.amount()));
    }
    Ok(n)
}

fn logged(items: &[ItemRef]) -> String {
    items.iter().map(|i| format!("{}:{},", i.id(), i.amount())).collect()
}
