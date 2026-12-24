//! The auction house (`fastrsc.server.market.Market`) and its tasks, on a
//! world with `spawn_auction_npcs`, sharing its realm's house with every other world of the realm
//! (docs/auction-house.md). Packets and plugins queue tasks; the pass runs them between ticks on the game thread,
//! before the pre-login pass and the login executor (reference Server.java:940-947). The pass draws nothing. A
//! buyer's coins are tested and taken on the game thread with nothing between,
//! a deliberate deviation (design §2, U10).
//!
//! Each task that moves items asks the store for one transaction of the rows and the player's character as it
//! stands after the task, a deliberate deviation (design §2, D-auction-operations). The player changes only once it
//! has committed; what it pays is held aside ([`escrow::Escrow`]) until then. Where the game thread waits for the
//! store (lockstep, test mode) the answer is there before the task goes on, so its packets go out in the pass it
//! runs in; live, it is taken at a later pass, a deliberate deviation (design §2, D-auction-live).
//!
//! Other worlds' operations reach this one's tables over the bus at its tick boundaries, and an operation decided
//! on rows another world has since changed is refused and decided once more on them,
//! a deliberate deviation (design §2, D-auction-shared).
//!
//! An operation writes its lines in the audit log as a joint save does: its hand-overs, a `T` line for each row it
//! writes, and its answer.

pub mod auction_news;
pub mod auction_rows;
pub mod auction_store;
pub mod auction_tables;
pub mod escrow;
pub mod listing;
pub mod memory;

use crate::audit::audit_log::{self, BANK, INVENTORY};
use crate::fault::{Fault, Kind};
use crate::model::player::{Item, ItemRef};
use crate::model::{GameWorld, PlayerId};
use crate::persist::Handover;
use crate::persist::character_store::ToSave;
use crate::persist::completion::Completion;
use crate::persist::errors::StoreError;
use crate::player::items;
use crate::protocol::outbound::{self, Outbound};
use auction_news::AuctionNews;
use auction_rows::Slot;
use auction_store::{Answer, AuctionStore, Claim, Failed, Op, Tables, Why};
use auction_tables::AuctionTables;
use escrow::{Deal, Escrow, Task, Waiter};
use listing::Listing;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

const COINS: i32 = 10;
const MAX_INVENTORY: usize = 30;
/// Listings per 132 chunk (OpenMarketTask.java:31).
const CHUNK: usize = 200;
/// How long a lost answer waits before the store is asked again whether it landed, in game time.
const SETTLE_RETRY_MS: i64 = 2_000;
/// Upstream's line for a task the database failed (BuyMarketItemTask.java:126, CancelMarketItemTask.java:70).
const DATABASE: &str =
    "@red@[Auction House - Error] % @whi@ There was a problem accessing the database % Please try again.";

const SOLD_OUT: &str =
    "@red@[Auction House - Error] % @whi@ This item is sold out! % Click 'Refresh' to update the Auction.";

/// `Market.Mismatch`: the engine's containers are not the ones the operation's transaction wrote; in lockstep and
/// test mode, fatal.
const MISMATCH: &str = "fastrsc.server.market.Market$Mismatch";

/// `Market.Rows`: what an operation writes besides its rows, and the save its answer asks for.
pub trait Rows {
    /// `p`'s character with these containers, made as a link's save makes one, with nothing done to the player,
    /// and the hand-overs it carries, taken from it.
    fn operation_row(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        inventory: &[Slot],
        bank: &[Slot],
    ) -> Result<ToSave, Fault>;

    /// `Player.save`: a save queued for the next between-ticks pass.
    fn save(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault>;
}

/// `Logins.joined`: the player, then each other player in the world whose saves go with its (a trade's or a
/// hand-over's joint), by username.
pub fn joined(world: &GameWorld, p: PlayerId) -> Vec<PlayerId> {
    let Some(j) = world.player(p).joint else { return vec![p] };
    let mut others: Vec<PlayerId> =
        world.joints.members(j).into_iter().filter(|m| *m != p && !world.player(*m).mob.removed).collect();
    others.sort_by(|a, b| {
        fastrsc_java::string::compare_to(&world.player(*a).username, &world.player(*b).username).cmp(&0)
    });
    let mut out = Vec::with_capacity(others.len() + 1);
    out.push(p);
    out.append(&mut others);
    out
}

/// `Logins.awaitsDeparture`: whether a player `p`'s saves go with has left the world with its final save not yet
/// answered: an operation would store what `p` took from it before that player's final row is stored.
pub fn awaits_departure(world: &GameWorld, p: PlayerId) -> bool {
    let Some(j) = world.player(p).joint else { return false };
    world.joints.members(j).into_iter().any(|m| m != p && world.player(m).departing)
}

/// How a staff member's removal of a listing ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    /// Sold out, what was left a claim of its seller's.
    Removed,
    /// Not a moderator's, or `staff_auction_delete` is off: nothing asked.
    NotStaff,
    /// The listing is not in this world's tables: nothing asked.
    Unknown,
    /// The store found it gone or sold out, or, for the website's, its request already answered.
    Gone,
    /// For the website's: the listing changed since its page read it.
    Changed,
    /// The store's answer was lost: it may or may not have landed.
    Failed,
}

/// What a removal's answer goes on with: the moderator who asked in play, or the website's request.
enum Asker {
    Moderator(PlayerId),
    Website { request: String, issuer: String },
}

/// A removal the store has been asked for, live: its answer is taken at a later pass.
struct Asked {
    answer: Completion<Result<Answer, Failed>>,
    asker: Asker,
    item: Option<Listing>,
}

/// What the store has been asked, live: its answer is taken at a later pass.
enum Pending {
    /// An operation's answer.
    Answer(PlayerId, u64, Completion<Result<Answer, Failed>>),
    /// Whether an operation whose answer was lost landed.
    Landed(PlayerId, u64, Completion<bool>),
    Removal(Asked),
    /// An expired listing's removal.
    Expired(Listing, Completion<Result<Answer, Failed>>),
    Reload(Completion<Tables>),
}

impl Pending {
    fn ready(&self) -> bool {
        match self {
            Pending::Answer(_, _, c) | Pending::Expired(_, c) => c.is_done(),
            Pending::Landed(_, _, c) => c.is_done(),
            Pending::Removal(a) => a.answer.is_done(),
            Pending::Reload(c) => c.is_done(),
        }
    }
}

/// Where an operation that wrote nothing goes on.
enum After {
    Failed,
    Refused(Why),
}

/// Where an answer put what it brought.
#[derive(Clone, Copy, PartialEq, Eq)]
enum To {
    Inventory,
    Bank,
    Owed,
}

pub struct Market {
    store: Arc<dyn AuctionStore>,
    tables: AuctionTables,
    /// Whether the game thread waits for the store where it asks (lockstep, test mode).
    waits: bool,
    /// A world whose engine and copies disagree stops on it: one under the test capability or in lockstep.
    pub strict: bool,
    /// `staff_auction_delete`: a moderator's delete runs.
    pub staff_delete: bool,
    /// `auction_max_listings`: the most listings a seller may have at once, 0 for any number.
    pub max_listings: i32,
    /// `auction_max_listings_per_item`: the most listings of one item id a seller may have at once, 0 for any
    /// number.
    pub max_listings_per_item: i32,
    /// Whether the realm's rows are to be read again, at most once a pass: a lost answer landed.
    reload_wanted: bool,
    reloading: bool,
    /// `auctionItems`: the cache the open packets and the digest read.
    auction_items: Vec<Listing>,
    tasks: VecDeque<(PlayerId, Task)>,
    /// The tasks waiting for a final save of a player their player's saves go with ([`awaits_departure`]).
    departures: Vec<(PlayerId, Task)>,
    refresh_requests: VecDeque<PlayerId>,
    /// The players with an operation not yet settled, in the order they asked.
    in_flight: Vec<PlayerId>,
    /// Each operation from its start until it is settled and nothing waits for it, by its number
    /// (`Player.auction`).
    escrows: BTreeMap<u64, Escrow>,
    escrow_numbers: u64,
    /// What the store has been asked and has not yet been heard on, where the game thread does not wait for it, in
    /// the order asked.
    pending: Vec<Pending>,
    last_clean_up: i64,
    keys: i64,
}

impl Market {
    /// The market over the realm's rows as `store` holds them now.
    pub fn new(store: Arc<dyn AuctionStore>, waits: bool) -> Result<Market, StoreError> {
        let tables = AuctionTables::new(store.load_auctions().join()?);
        Ok(Market {
            store,
            tables,
            waits,
            strict: waits,
            staff_delete: true,
            max_listings: 0,
            max_listings_per_item: 0,
            reload_wanted: false,
            reloading: false,
            auction_items: Vec::new(),
            tasks: VecDeque::new(),
            departures: Vec::new(),
            refresh_requests: VecDeque::new(),
            in_flight: Vec::new(),
            escrows: BTreeMap::new(),
            escrow_numbers: 0,
            pending: Vec::new(),
            last_clean_up: 0,
            keys: 0,
        })
    }

    /// Whether no task is queued and no operation is in flight.
    pub fn idle(&self) -> bool {
        self.tasks.is_empty()
            && self.departures.is_empty()
            && self.refresh_requests.is_empty()
            && self.in_flight.is_empty()
    }

    /// `getAuctionItems`: the cached listings, in the order they were read.
    pub fn auction_items(&self) -> &[Listing] {
        &self.auction_items
    }

    /// The players whose auction operations are not settled.
    pub fn unsettled(&self) -> Vec<PlayerId> {
        self.in_flight.clone()
    }

    /// `Escrow.held` of the player's operation in flight: what it has held there, for a count of its items.
    pub fn held(&self, world: &GameWorld, p: PlayerId) -> Vec<Slot> {
        world.player(p).auction.and_then(|id| self.escrows.get(&id)).map(|e| e.held.clone()).unwrap_or_default()
    }

    fn next_key(&mut self) -> i64 {
        self.keys += 1;
        self.keys
    }

    /// Rows into the tables, each taken over an older one, and each cached listing of a row taken updated in
    /// place, as this world's own purchase updates it (BuyMarketItemTask.java:110-115); one sold out shows none
    /// left until the cache is read again.
    fn apply_rows(&mut self, rows: Answer) {
        for a in self.tables.apply(rows) {
            for cached in &mut self.auction_items {
                if cached.auction_id == a.id {
                    cached.amount_left = a.amount_left;
                    cached.price = a.price;
                }
            }
        }
    }
}

/// The world's market, taken out while `f` works on it and the world; `World.getMarket` is null on a world
/// without `spawn_auction_npcs` (World.java:150).
fn with<R>(world: &mut GameWorld, f: impl FnOnce(&mut Market, &mut GameWorld) -> Result<R, Fault>) -> Result<R, Fault> {
    let mut market = world.market.take().ok_or_else(Fault::null_pointer)?;
    let done = f(&mut market, world);
    world.market = Some(market);
    done
}

fn queue(world: &mut GameWorld, p: PlayerId, task: Task) -> Result<(), Fault> {
    with(world, |m, world| {
        world.hold_player(p);
        m.tasks.push_back((p, task));
        Ok(())
    })
}

/// Whether the player is in a trade or a duel, in which an auction house action is refused,
/// a deliberate deviation (design §2, U170).
pub fn trading(world: &GameWorld, p: PlayerId) -> bool {
    let player = world.player(p);
    player.trade.active || player.duel.active
}

/// `Market.addBuyAuctionItemTask`.
pub fn add_buy_auction_item_task(world: &mut GameWorld, p: PlayerId, id: i32, amount: i32) -> Result<(), Fault> {
    queue(world, p, Task::Buy { auction: id, amount, again: false })
}

/// `Market.addNewAuctionItemTask`: the listing's time is taken now, as the task is queued (reference
/// Market.java:58-61).
pub fn add_new_auction_item_task(
    world: &mut GameWorld,
    p: PlayerId,
    id: i32,
    amount: i32,
    price: i32,
) -> Result<(), Fault> {
    let player = world.player(p);
    let listing = Listing {
        auction_id: -1,
        catalog_id: id,
        amount,
        amount_left: amount,
        price,
        seller: player.database_id() as i32,
        seller_name: player.username.clone(),
        buyers: String::new(),
        time: world.wall_time().wrapping_div(1000),
    };
    queue(world, p, Task::New { listing })
}

/// `Market.addCancelAuctionItemTask`.
pub fn add_cancel_auction_item_task(world: &mut GameWorld, p: PlayerId, id: i32) -> Result<(), Fault> {
    queue(world, p, Task::Cancel { auction: id, again: false })
}

/// `Market.addRequestOpenAuctionHouseTask`.
pub fn add_request_open_auction_house_task(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    with(world, |m, world| {
        m.request_open(world, p);
        Ok(())
    })
}

/// `Market.addModeratorDeleteItemTask`.
pub fn add_moderator_delete_item_task(world: &mut GameWorld, p: PlayerId, id: i32) -> Result<(), Fault> {
    queue(world, p, Task::ModeratorDelete { auction: id })
}

/// `Market.addCollectableItemsNotificationTask`: at login, off the wilderness (ActionSender.java:2153-2157).
pub fn add_collectable_items_notification_task(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    queue(world, p, Task::Notice)
}

/// `Market.addPlayerCollectItemsTask`: a banker's or Gundai's collection (Bank.java:724-726).
pub fn add_player_collect_items_task(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    queue(world, p, Task::Collect { again: false })
}

/// `Market.process` (reference Market.java:143-152), on a world with a market: the expiry check once a game
/// minute, the lost answers asked after, every task queued (a player's behind its operation not yet settled), the
/// cache reloaded when the active count moved, then the open requests, which the tasks may have queued.
pub fn process(world: &mut GameWorld, rows: &mut dyn Rows) -> Result<(), Fault> {
    if world.market.is_none() {
        return Ok(());
    }
    with(world, |m, world| m.process(world, rows))
}

/// The store's answers that have come, where the game thread does not wait for the store: what the Java game
/// thread's inbox runs between ticks, before the tick's auction house pass. A stop's last pass runs without it.
pub fn answers(world: &mut GameWorld, rows: &mut dyn Rows) -> Result<(), Fault> {
    if world.market.is_none() {
        return Ok(());
    }
    with(world, |m, world| m.answers(world, rows))
}

/// `Market.settleForStop`, on a world with a market.
pub fn settle_for_stop(world: &mut GameWorld, rows: &mut dyn Rows, wait_ms: i64) -> Result<(), Fault> {
    if world.market.is_none() {
        return Ok(());
    }
    with(world, |m, world| m.settle_for_stop(world, rows, wait_ms))
}

/// `Market.received`: another world's rows, or its sale's lines for a seller here, at the tick boundary.
pub fn received(world: &mut GameWorld, news: AuctionNews) -> Result<(), Fault> {
    with(world, |m, world| match news {
        AuctionNews::Rows { auctions, claims, .. } => {
            m.apply_rows(Answer { auctions, claims });
            Ok(())
        }
        AuctionNews::Sold { seller, lines, .. } => {
            if let Some(seller) = by_database_id(world, seller) {
                for line in &lines {
                    items::message(world, seller, line)?;
                }
            }
            Ok(())
        }
    })
}

/// `Market.staffDelete`: the website's delete of a listing (docs/staff-pages.md, Auction house), made as the
/// in-game "[Staff] Delete Item" is, as the staff member who asked: `group` their group, `version` the listing's
/// as their page read it.
pub fn staff_delete(
    world: &mut GameWorld,
    request: &str,
    group: i32,
    issuer: &str,
    auction: i32,
    version: i32,
) -> Result<(), Fault> {
    with(world, |m, world| {
        let name = staff_name(world, group, issuer);
        let asker = Asker::Website { request: request.to_string(), issuer: issuer.to_string() };
        m.staff_remove(world, crate::model::player::player::is_mod(group), &name, auction, version, asker)
    })
}

impl Market {
    /// A player already waiting for an open in this pass gets the one,
    /// a deliberate deviation (design §2, D-auction-bounds).
    fn request_open(&mut self, world: &mut GameWorld, p: PlayerId) {
        if !self.refresh_requests.contains(&p) {
            world.hold_player(p);
            self.refresh_requests.push_back(p);
        }
    }

    fn process(&mut self, world: &mut GameWorld, rows: &mut dyn Rows) -> Result<(), Fault> {
        if world.game_time() - self.last_clean_up > 60000 {
            self.check_and_remove_expired_items(world)?;
        }
        self.settle_lost(world, rows)?;
        for (p, task) in std::mem::take(&mut self.departures) {
            let ran = self.then(world, rows, p, task);
            world.release_player(p);
            ran?;
        }
        while let Some((p, task)) = self.tasks.pop_front() {
            let ran = self.then(world, rows, p, task);
            world.release_player(p);
            ran?;
        }
        if self.reload_wanted && !self.reloading {
            self.reload();
        }
        if self.tables.auction_count() as usize != self.auction_items.len() {
            self.auction_items = self.tables.auction_items();
        }
        while let Some(p) = self.refresh_requests.pop_front() {
            let opened = self.open(world, p);
            world.release_player(p);
            self.guarded(world, opened)?;
        }
        Ok(())
    }

    /// A failing task is logged and the next one runs (Market.java:113-129); a mismatch stops the pass.
    fn guarded(&mut self, world: &mut GameWorld, ran: Result<(), Fault>) -> Result<(), Fault> {
        match ran {
            Ok(()) => Ok(()),
            Err(e) if e.is_runtime() => {
                let line = format!("market: {e}");
                if e.kind == Kind::Unsupported {
                    world.contain(e, "the world", "an auction house task")?;
                }
                world.log(&line);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    /// `task` now, or once no operation of the player's, nor of any player whose saves go with its, is in flight:
    /// an operation writes those players' rows too, which must not be written while one of theirs is unsettled.
    fn then(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, p: PlayerId, task: Task) -> Result<(), Fault> {
        // A player out of the world takes no task: its final row is taken already, which an operation for it would
        // leave behind, and what it would have collected stays claimed for its next login.
        if world.player(p).mob.removed {
            return Ok(());
        }
        // Its saves go with those of a player whose final save is not yet answered: an operation would store what
        // it took from that player before that player's final row. It waits for the answer.
        if awaits_departure(world, p) {
            world.hold_player(p);
            self.departures.push((p, task));
            return Ok(());
        }
        if let Some(busy) = self.busy(world, p) {
            world.hold_player(p);
            self.escrows.get_mut(&busy).ok_or_else(Fault::null_pointer)?.waiting.push_back(Waiter::Then(p, task));
            return Ok(());
        }
        let ran = match task {
            Task::Buy { auction, amount, again } => self.buy(world, rows, p, auction, amount, again),
            Task::Cancel { auction, again } => self.cancel(world, rows, p, auction, again),
            Task::New { listing } => self.new_auction(world, rows, p, &listing),
            Task::Notice => self.collectible_notification(world, p),
            Task::Collect { again } => self.collect(world, rows, p, again),
            Task::ModeratorDelete { auction } => self.moderator_delete(world, p, auction),
        };
        self.guarded(world, ran)
    }

    /// The operation in flight of the player's, or of a player whose saves go with its; none when none is.
    fn busy(&self, world: &GameWorld, p: PlayerId) -> Option<u64> {
        if let Some(id) = world.player(p).auction {
            return Some(id);
        }
        joined(world, p).into_iter().find_map(|m| world.player(m).auction)
    }

    /// Asks for `e`'s transaction; the player's saves and auction tasks wait until it is settled. Its row was made
    /// from the player as it is now: a player has one operation at a time, which is why tasks wait
    /// ([`Market::then`]).
    fn start(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, p: PlayerId, mut e: Escrow) -> Result<(), Fault> {
        if world.player(p).auction.is_some() {
            return Err(Fault::illegal_state(format!(
                "{} has an auction operation in flight",
                world.player(p).username
            )));
        }
        self.escrow_numbers += 1;
        let id = self.escrow_numbers;
        e.player = Some(p);
        world.hold_player(p);
        world.player_mut(p).auction = Some(id);
        self.escrows.insert(id, e);
        self.in_flight.push(p);
        self.ask(world, rows, p, id)
    }

    /// The transaction of the operation's rows with its player and the players whose saves go with its, each as it
    /// stands with the hand-overs it carries, as a joint save writes them (D-joint-saves): an item handed over in
    /// the tick is stored on both sides or neither. Asked once no other of those players has an operation the
    /// store has been asked for. One that is itself waiting to be asked has written nothing, so what it holds is
    /// in its player's last committed row: that player is written as still holding it, in its bank, and its
    /// operation is asked after this one. Waiting only on operations the store has keeps two waiting ones from
    /// waiting on each other.
    fn ask(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, p: PlayerId, id: u64) -> Result<(), Fault> {
        let members = joined(world, p);
        for &m in &members {
            if m != p
                && let Some(other) = world.player(m).auction
                && let Some(o) = self.escrows.get_mut(&other)
                && o.asked
            {
                o.waiting.push_back(Waiter::Ask(p, id));
                return Ok(());
            }
        }
        let mut e = self.escrows.remove(&id).ok_or_else(Fault::null_pointer)?;
        let saves = self.rows_of(world, rows, p, &members, &mut e);
        let saves = match saves {
            Ok(saves) => saves,
            Err(x) => {
                self.escrows.insert(id, e);
                return Err(x);
            }
        };
        let told: Vec<_> = saves
            .iter()
            .zip(&e.with)
            .map(|(sv, &m)| sv.hosted.clone().zip(world.player(m).hosted_memory.clone()))
            .collect();
        let answer = match self.store.auction(e.op.clone(), saves) {
            Ok(asked) => {
                for (row, told) in asked.rows.iter().zip(told) {
                    if let Some((hosted, memory)) = told {
                        row.when_ok(move || memory.stored(&hosted));
                    }
                }
                e.asked = true;
                e.written = asked.rows;
                asked.answer
            }
            Err(x) => {
                self.escrows.insert(id, e);
                // The store took nothing: written nothing.
                self.not_written(world, rows, p, id, &format!("not asked: {x}"), After::Failed)?;
                return self.run_waiting(world, rows, id);
            }
        };
        if self.waits {
            self.escrows.insert(id, e);
            let done = answer.join();
            return self.answered(world, rows, p, id, done);
        }
        self.escrows.insert(id, e);
        self.pending.push(Pending::Answer(p, id, answer));
        Ok(())
    }

    /// Each row of `e`'s transaction, its player's first; `e` keeps who they are and the hand-overs each carried.
    fn rows_of(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        p: PlayerId,
        members: &[PlayerId],
        e: &mut Escrow,
    ) -> Result<Vec<ToSave>, Fault> {
        let mut saves = Vec::with_capacity(members.len());
        for m in e.with.drain(..) {
            world.release_player(m);
        }
        e.rides.clear();
        e.written.clear();
        e.cluster = world.audit_number();
        let ids: Vec<String> = members.iter().map(|&m| world.player(m).database_id().to_string()).collect();
        let ids = ids.join(",");
        for &m in members {
            let player = world.player(m);
            let t = if m == p {
                let inventory = e.inventory.clone().unwrap_or_else(|| auction_rows::copy(&player.inventory));
                let bank = e.bank.clone().unwrap_or_else(|| auction_rows::copy(&player.bank));
                rows.operation_row(world, p, &inventory, &bank)?
            } else {
                let inventory = auction_rows::copy(&player.inventory);
                let mut bank = auction_rows::copy(&player.bank);
                if let Some(other) = player.auction.and_then(|o| self.escrows.get(&o)) {
                    for it in &other.held {
                        let _ = auction_rows::bank_add(&mut bank, i32::MAX, it.id, it.amount);
                    }
                }
                rows.operation_row(world, m, &inventory, &bank)?
            };
            world.hold_player(m);
            e.with.push(m);
            e.rides.push(t.handovers.clone());
            let mut all = t.handovers;
            if m == p {
                all.extend(e.own.iter().cloned());
            }
            // One joint: the players an operation writes are written afterwards only together, should it meet an
            // outage. A hosted bot's seat told of the save, a durable one, which writes none of its memory
            // (docs/hosted-engine.md §10): a deliberate deviation (design §2, D-hosted-engine).
            let hosted =
                world.player(m).hosted_memory.as_ref().and_then(|s| s.take(crate::persist::hosted_memory::DURABLE));
            saves.push(ToSave {
                row: t.row,
                release: t.release,
                periodic: t.periodic,
                group: t.group,
                handovers: all,
                joint: 1,
                staff_edits: t.staff_edits,
                hosted,
            });
            if world.audit.on() {
                let player = world.player(m);
                let line = format!("{}\t{}\tauction\t{}\t{ids}\t", player.database_id(), player.username, e.cluster);
                world.audit.text(b'T', world.save_pass, line);
            }
        }
        world.audit.flush();
        Ok(saves)
    }

    /// The audit log's answer line for the operation `id` of `p`: as a save's, with the operation's key and its
    /// detail (Market.java:409-413).
    fn audited(&self, world: &mut GameWorld, p: PlayerId, id: u64, outcome: &str, detail: &str) {
        let Some(e) = self.escrows.get(&id).filter(|_| world.audit.on()) else { return };
        let player = world.player(p);
        let line = format!(
            "{}\t{}\t{outcome}\t{}\tauction {}{}{detail}",
            player.database_id(),
            player.username,
            e.cluster,
            e.op.key(),
            if detail.is_empty() { "" } else { " " }
        );
        world.audit.text(b'A', world.save_pass, line);
    }

    /// Each player the landed operation `id` left out, its session lost alone: its answer line, and its side of each
    /// hand-over the operation wrote with it flagged, as a joint save's member that could not be saved is
    /// (Market.java:419-436).
    fn left_out(&self, world: &mut GameWorld, id: u64) {
        let Some(e) = self.escrows.get(&id).filter(|_| world.audit.on()) else { return };
        let all: Vec<&Handover> = e.own.iter().chain(e.rides.iter().flatten()).collect();
        for (&m, w) in e.with.iter().zip(&e.written).skip(1) {
            if !w.failed_so(|f| matches!(f, StoreError::SessionLost(_))) {
                continue;
            }
            let player = world.player(m);
            let (db, line) = (
                player.database_id(),
                format!(
                    "{}\t{}\tsession-lost\t{}\tauction {}",
                    player.database_id(),
                    player.username,
                    e.cluster,
                    e.op.key()
                ),
            );
            world.audit.text(b'A', world.save_pass, line);
            for h in &all {
                if h.giver == db || h.taker == db {
                    world.audit.flagged(world.players.get(m.0), h, e.cluster);
                }
            }
        }
    }

    /// The store's answer. Its refusals and the session's loss are told only of a transaction that wrote nothing;
    /// any other failure may have come after the commit, so what was paid is held until the store says whether it
    /// landed.
    fn answered(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        p: PlayerId,
        id: u64,
        answer: Result<Result<Answer, Failed>, StoreError>,
    ) -> Result<(), Fault> {
        if self.escrows.get(&id).is_none_or(|e| e.done) {
            return Ok(());
        }
        match answer {
            Ok(Ok(answer)) => {
                let first = answer.auctions.first().map_or(String::new(), |a| a.id.to_string());
                self.audited(world, p, id, "committed", &first);
                self.left_out(world, id);
                self.settled(world, p, id);
                let landed = self.landed(world, rows, p, id, answer);
                self.guarded(world, landed)?;
            }
            Ok(Err(Failed::Refused { why, rows: read })) => {
                self.apply_rows(read);
                self.not_written(world, rows, p, id, &format!("refused: {}", why.name()), After::Refused(why))?;
            }
            Ok(Err(Failed::Store(StoreError::SessionLost(_)))) | Err(StoreError::SessionLost(_)) => {
                // The world no longer holds the player's session: it is stopping, and what the database holds is
                // its.
                self.audited(world, p, id, "session-lost", "");
                self.settled(world, p, id);
                self.give_rides(world, id);
            }
            Ok(Err(Failed::Store(cause))) | Err(cause) => {
                self.audited(world, p, id, "unknown", &cause.to_string());
                self.hold(world, p, id)?;
                let e = self.escrows.get_mut(&id).ok_or_else(Fault::null_pointer)?;
                e.unknown = true;
                e.settle_at = world.game_time();
                world.log(&format!(
                    "{}market: the answer to {}'s auction operation was lost ({cause}); its items are held until the \
                     store says whether it landed",
                    if cause.out_of_reach() { "" } else { "ALERT " },
                    world.player(p).username
                ));
            }
        }
        self.run_waiting(world, rows, id)
    }

    /// The operation wrote nothing: the hand-overs it carried go back to their players for their next saves; a
    /// return to claims keeps its items held and is asked again, anything else is settled and goes on at `after`.
    fn not_written(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        p: PlayerId,
        id: u64,
        why: &str,
        after: After,
    ) -> Result<(), Fault> {
        self.audited(world, p, id, "refused", why);
        self.give_rides(world, id);
        let e = self.escrows.get_mut(&id).ok_or_else(Fault::null_pointer)?;
        if e.retries {
            e.retry = true;
            e.settle_at = world.game_time() + SETTLE_RETRY_MS;
            world.log(&format!(
                "ALERT market: could not put {}'s returned items into a claim; they are held and asked again: {why}",
                world.player(p).username
            ));
            return Ok(());
        }
        self.settled(world, p, id);
        let went = match after {
            After::Failed => self.failed(world, rows, p, id),
            After::Refused(why) => self.refused(world, rows, p, id, why),
        };
        self.guarded(world, went)
    }

    /// The hand-overs an operation that wrote nothing carried, back at the head of each player's for its next
    /// save.
    fn give_rides(&mut self, world: &mut GameWorld, id: u64) {
        let Some(e) = self.escrows.get_mut(&id) else { return };
        let rides = std::mem::take(&mut e.rides);
        for (m, taken) in e.with.drain(..).zip(rides) {
            if !taken.is_empty() {
                world.player_mut(m).handovers.splice(0..0, taken);
            }
            world.release_player(m);
        }
    }

    /// The operation is over: the player's saves and tasks go on, unless what it does next holds them again.
    fn settled(&mut self, world: &mut GameWorld, p: PlayerId, id: u64) {
        if let Some(e) = self.escrows.get_mut(&id) {
            e.done = true;
        }
        if world.player(p).auction == Some(id) {
            world.player_mut(p).auction = None;
        }
        if let Some(at) = self.in_flight.iter().position(|q| *q == p) {
            self.in_flight.remove(at);
        }
    }

    /// What waited for the operation, once it is settled, each to run or wait again behind what is in flight now;
    /// then it is let go.
    fn run_waiting(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, id: u64) -> Result<(), Fault> {
        loop {
            let Some(e) = self.escrows.get_mut(&id) else { return Ok(()) };
            if !e.done {
                return Ok(());
            }
            let Some(w) = e.waiting.pop_front() else { break };
            let ran = match w {
                Waiter::Then(p, task) => {
                    let ran = self.then(world, rows, p, task);
                    world.release_player(p);
                    ran
                }
                Waiter::Ask(p, other) => self.ask(world, rows, p, other),
                Waiter::ToClaim(p, owed) => self.claim_owed(world, rows, p, owed),
            };
            self.guarded(world, ran)?;
        }
        if let Some(e) = self.escrows.remove(&id) {
            for m in e.with {
                world.release_player(m);
            }
            if let Some(p) = e.player {
                world.release_player(p);
            }
        }
        Ok(())
    }

    /// The answers that have come since the last pass, where the game thread does not wait for the store, in the
    /// order they were asked for.
    fn answers(&mut self, world: &mut GameWorld, rows: &mut dyn Rows) -> Result<(), Fault> {
        let mut at = 0;
        while at < self.pending.len() {
            if !self.pending[at].ready() {
                at += 1;
                continue;
            }
            let came = self.pending.remove(at);
            self.came(world, rows, came)?;
        }
        Ok(())
    }

    /// One answer taken.
    fn came(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, came: Pending) -> Result<(), Fault> {
        match came {
            Pending::Answer(p, id, answer) => self.answered(world, rows, p, id, answer.join()),
            Pending::Landed(p, id, landed) => self.said(world, rows, p, id, landed.join()),
            Pending::Removal(a) => {
                let held = if let Asker::Moderator(p) = a.asker { Some(p) } else { None };
                let removed = self.removed(world, a.answer.join(), a.asker, a.item);
                if let Some(p) = held {
                    world.release_player(p);
                }
                self.guarded(world, removed)
            }
            Pending::Expired(l, answer) => self.expired(world, &l, answer.join()),
            Pending::Reload(read) => {
                self.reloading = false;
                self.reloaded(read.join());
                Ok(())
            }
        }
    }

    /// Each lost answer asked after once its pause has passed: landed, applied; not, returned. Each return the
    /// store failed, asked again.
    fn settle_lost(&mut self, world: &mut GameWorld, rows: &mut dyn Rows) -> Result<(), Fault> {
        for p in self.in_flight.clone() {
            let Some(id) = world.player(p).auction else { continue };
            let Some(e) = self.escrows.get_mut(&id) else { continue };
            if e.retry && world.game_time() >= e.settle_at {
                self.retried(world, rows, p, id)?;
                continue;
            }
            if !e.unknown || e.settling || world.game_time() < e.settle_at {
                continue;
            }
            e.settling = true;
            let landed = self.store.auction_landed(world.player(p).database_id(), e.op.key());
            if self.waits {
                let done = landed.join();
                self.said(world, rows, p, id, done)?;
            } else {
                self.pending.push(Pending::Landed(p, id, landed));
            }
        }
        Ok(())
    }

    /// The store's word on a lost answer, or its failure to give one.
    fn said(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        p: PlayerId,
        id: u64,
        landed: Result<bool, StoreError>,
    ) -> Result<(), Fault> {
        let Some(e) = self.escrows.get_mut(&id) else { return Ok(()) };
        e.settling = false;
        if e.done {
            return Ok(());
        }
        match landed {
            Ok(landed) => self.decided(world, rows, p, id, landed),
            Err(StoreError::SessionLost(_)) => {
                // As answered: the session is no longer this world's, nor the character.
                self.settled(world, p, id);
                self.run_waiting(world, rows, id)
            }
            Err(_) => {
                e.settle_at = world.game_time() + SETTLE_RETRY_MS;
                Ok(())
            }
        }
    }

    /// A return the store wrote nothing of, asked again: its items into a new one, at once.
    fn retried(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, p: PlayerId, id: u64) -> Result<(), Fault> {
        let owed = self.escrows.get(&id).map(|e| e.held.clone()).unwrap_or_default();
        self.settled(world, p, id);
        self.claim_owed(world, rows, p, owed)?;
        self.run_waiting(world, rows, id)
    }

    /// What the store said of a lost answer: landed, applied as an answer; not, as a failure.
    fn decided(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        p: PlayerId,
        id: u64,
        landed: bool,
    ) -> Result<(), Fault> {
        world.log(&format!(
            "market: {}'s lost auction operation {}",
            world.player(p).username,
            if landed { "landed" } else { "did not land" }
        ));
        self.audited(world, p, id, if landed { "committed" } else { "refused" }, "settled");
        self.settled(world, p, id);
        if landed {
            self.reload_wanted = true;
            let went = self.landed(world, rows, p, id, Answer::default());
            self.guarded(world, went)?;
        } else {
            self.give_rides(world, id);
            let e = self.escrows.get(&id).ok_or_else(Fault::null_pointer)?;
            if e.retries {
                let owed = e.held.clone();
                self.claim_owed(world, rows, p, owed)?;
            } else {
                let went = self.failed(world, rows, p, id);
                self.guarded(world, went)?;
            }
        }
        self.run_waiting(world, rows, id)
    }

    /// The realm's rows read again, each taken over an older one: once a pass at most, after lost answers that
    /// landed.
    fn reload(&mut self) {
        self.reload_wanted = false;
        let read = self.store.load_auctions();
        if self.waits {
            self.reloaded(read.join());
        } else {
            self.reloading = true;
            self.pending.push(Pending::Reload(read));
        }
    }

    fn reloaded(&mut self, read: Result<Tables, StoreError>) {
        match read {
            Ok(t) => self.apply_rows(Answer { auctions: t.auctions, claims: t.claims }),
            Err(_) => self.reload_wanted = true,
        }
    }

    /// At a stop, before the final saves: each operation in flight is waited for, and what its answer starts (a
    /// decision again, a return to claims, a task that waited), until none is or `wait_ms` has passed. One still
    /// unsettled leaves its player, and those whose saves go with its, unsaved: the database keeps them before it
    /// or after it.
    fn settle_for_stop(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, wait_ms: i64) -> Result<(), Fault> {
        let until = std::time::Instant::now() + std::time::Duration::from_millis(wait_ms.max(0) as u64);
        while !self.in_flight.is_empty() && std::time::Instant::now() < until {
            let mut moved = false;
            for p in self.in_flight.clone() {
                let id = world.player(p).auction.filter(|id| self.escrows.get(id).is_some_and(|e| !e.done));
                let Some(id) = id else {
                    self.in_flight.retain(|q| *q != p);
                    moved = true;
                    continue;
                };
                match self.settle_at_stop(world, rows, p, id) {
                    Ok(m) => moved |= m,
                    Err(x) if x.is_runtime() => world.log(&format!(
                        "ALERT market: settling {}'s auction operation at the stop failed: {x}",
                        world.player(p).username
                    )),
                    Err(x) => return Err(x),
                }
            }
            if !moved {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        for p in &self.in_flight {
            world.log(&format!(
                "ALERT market: {}'s auction operation is not settled at the stop",
                world.player(*p).username
            ));
        }
        Ok(())
    }

    /// One step of settling an operation at the stop; whether it moved.
    fn settle_at_stop(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        p: PlayerId,
        id: u64,
    ) -> Result<bool, Fault> {
        let e = self.escrows.get_mut(&id).ok_or_else(Fault::null_pointer)?;
        if !e.asked {
            // Waits for another's operation to settle.
            return Ok(false);
        }
        if e.retry {
            self.retried(world, rows, p, id)?;
            return Ok(true);
        }
        if !e.unknown {
            let of = |w: &Pending| matches!(w, Pending::Answer(_, other, _) if *other == id);
            let Some(at) = self.pending.iter().position(|w| of(w) && w.ready()) else { return Ok(false) };
            let came = self.pending.remove(at);
            self.came(world, rows, came)?;
            return Ok(true);
        }
        let of = |w: &Pending| matches!(w, Pending::Landed(_, other, _) if *other == id);
        if !self.pending.iter().any(of) {
            let landed = self.store.auction_landed(world.player(p).database_id(), e.op.key());
            self.pending.push(Pending::Landed(p, id, landed));
        }
        let Some(at) = self.pending.iter().position(|w| of(w) && w.ready()) else { return Ok(false) };
        let Pending::Landed(_, _, landed) = self.pending.remove(at) else { return Ok(false) };
        match landed.join() {
            Ok(landed) => {
                self.decided(world, rows, p, id, landed)?;
                Ok(true)
            }
            Err(StoreError::SessionLost(_)) => {
                self.settled(world, p, id);
                self.run_waiting(world, rows, id)?;
                Ok(true)
            }
            Err(_) => Ok(false),
        }
    }

    /// `checkAndRemoveExpiredItems` (Market.java:75-107). With `TIME_LIMIT` at its maximum, nothing expires. The
    /// claim is what is left, a deliberate deviation (design §2, U168).
    fn check_and_remove_expired_items(&mut self, world: &mut GameWorld) -> Result<(), Fault> {
        for l in self.auction_items.clone() {
            if !l.has_expired(world.wall_time()) {
                continue;
            }
            let op = Op::Remove {
                key: self.next_key(),
                auction: l.auction_id,
                explanation: "Expired".to_string(),
                now_sec: world.wall_time().wrapping_div(1000),
                version: -1,
                staff_request: None,
            };
            let answer = self.store.auction(op, Vec::new()).map_err(Fault::from)?.answer;
            if self.waits {
                self.expired(world, &l, answer.join())?;
            } else {
                self.pending.push(Pending::Expired(l, answer));
            }
        }
        self.last_clean_up = world.game_time();
        Ok(())
    }

    /// An expired listing's removal answered: its rows, and its seller, if online, told.
    fn expired(
        &mut self,
        world: &mut GameWorld,
        l: &Listing,
        answer: Result<Result<Answer, Failed>, StoreError>,
    ) -> Result<(), Fault> {
        let answer = match answer {
            Ok(Ok(answer)) => answer,
            Ok(Err(Failed::Refused { rows, .. })) => {
                self.apply_rows(rows);
                return Ok(());
            }
            _ => return Ok(()),
        };
        self.apply_rows(answer);
        if let Some(seller) = by_database_id(world, l.seller) {
            let text = format!(
                "@gre@[Auction House] @whi@Your auction - @lre@{} x{}@whi@ has expired!",
                name(world, l.catalog_id)?,
                l.amount_left
            );
            items::message(world, seller, &text)?;
            items::message(world, seller, "You can collect it back from a banker.")?;
        }
        Ok(())
    }

    /// Whether the inventory can take the item: within the world's `restrict_item_id` and the client's highest
    /// item. Upstream's add refuses the one and drops the other to the ground (Inventory.java:103-121).
    fn holds(world: &GameWorld, p: PlayerId, id: i32) -> bool {
        let restrict = world.config.game.restrict_item_id;
        (restrict < 0 || id <= restrict) && id <= world.player(p).profile.max_item_id
    }

    /// `BuyMarketItemTask.doTask` (BuyMarketItemTask.java:29-130); `again` when the store refused it as decided on
    /// rows another world has since changed.
    fn buy(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        buyer: PlayerId,
        auction: i32,
        asked: i32,
        again: bool,
    ) -> Result<(), Fault> {
        if trading(world, buyer) {
            return Ok(());
        }
        let Some(item) = self.tables.auction_item(auction).filter(|i| i.amount_left > 0) else {
            return small_box(world, buyer, SOLD_OUT);
        };
        let mut amount = asked;
        if amount <= 0 {
            return small_box(world, buyer, "@red@[Auction House - Error] % @whi@ Invalid amount");
        }
        if i64::from(item.seller) == world.player(buyer).database_id() {
            return small_box(
                world,
                buyer,
                "@red@[Auction House - Error] % @whi@ You can't buy your own object, please select another item. % Or cancel this item from the 'My Auction' tab.",
            );
        }
        if amount > item.amount_left {
            amount = item.amount_left;
        }
        let price = auction_store::share(item.price, amount, item.amount_left)?;
        if count_id(world, buyer, COINS, Some(false)) < price {
            return small_box(world, buyer, "@ora@[Auction House - Warning] % @whi@ You don't have enough coins!");
        }
        if !online(world, buyer) {
            return Ok(());
        }
        let stackable = def(world, item.catalog_id)?.is_stackable;
        let item_name = name(world, item.catalog_id)?;
        let max = items::max_bank_size(&world.config);
        let player = world.player(buyer);
        // Only an unstackable item can go to the inventory, a note of it when more than one. One the inventory
        // cannot take goes to the bank, a deliberate deviation (design §2, U171).
        let to_inventory = player.inventory.len() < MAX_INVENTORY
            && !stackable
            && player.inventory.len() as i64 + i64::from(amount) <= MAX_INVENTORY as i64
            && Market::holds(world, buyer, item.catalog_id);
        if !to_inventory && player.bank.len() as i64 >= i64::from(max) {
            return small_box(
                world,
                buyer,
                "@red@[Auction House - Error] % @whi@ Unable to buy auction, no space left in your inventory or bank.",
            );
        }
        let noted = to_inventory && amount > 1;
        let mut inventory = auction_rows::copy(&player.inventory);
        let mut bank = auction_rows::copy(&player.bank);
        if to_inventory {
            auction_rows::inventory_add(&mut inventory, stackable, item.catalog_id, amount, noted);
        } else {
            // The rows' copies: the room and the coins were checked above.
            let _ = auction_rows::bank_add(&mut bank, max, item.catalog_id, amount);
        }
        let _ = auction_rows::remove_stackable(&mut inventory, COINS, price);
        let buyer_id = player.database_id();
        let op = Op::Buy {
            key: self.next_key(),
            auction,
            buyer: buyer_id as i32,
            buyer_name: player.username.clone(),
            amount,
            price,
            now_sec: world.wall_time().wrapping_div(1000),
            item_name: item_name.clone(),
        };
        let deal = Deal::Buy {
            auction,
            asked,
            again,
            item: item.clone(),
            n: amount,
            price,
            to_inventory,
            noted,
            name: item_name,
            paid: false,
        };
        let mut e = Escrow::new(op, Some(inventory), Some(bank), deal);
        // Live, the coins are taken aside as it is asked, so nothing else can spend them; where the game thread
        // waits, the answer comes in this pass and they are taken as upstream takes them.
        if !self.waits {
            let paid = hold_stackable(world, buyer, &mut e, COINS, price)?;
            if let Deal::Buy { paid: p, .. } = &mut e.deal {
                *p = paid;
            }
            if !paid && price > 0 {
                return Ok(());
            }
        }
        // The purchase's hand-over rides on the buyer's row in its transaction, stored exactly when the item is
        // (D-handover-rows).
        e.own.push(Handover {
            pass: world.save_pass,
            pair: i64::from(item.auction_id),
            giver: i64::from(item.seller),
            taker: buyer_id,
            item: item.catalog_id,
            noted,
            amount: i64::from(amount),
            cause: audit_log::AUCTION.to_string(),
            time_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64),
        });
        let (planned, pair) = (if to_inventory { INVENTORY } else { BANK }, i64::from(item.auction_id));
        world.audit_side(buyer, planned, item.catalog_id, noted, i64::from(amount), audit_log::AUCTION, pair);
        world.audit_side(buyer, INVENTORY, COINS, false, -i64::from(price), audit_log::AUCTION_PAY, pair);
        self.start(world, rows, buyer, e)
    }

    /// `CancelMarketItemTask.doTask` (CancelMarketItemTask.java:27-74); `again` as a purchase's.
    fn cancel(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        owner: PlayerId,
        auction: i32,
        again: bool,
    ) -> Result<(), Fault> {
        if trading(world, owner) {
            return Ok(());
        }
        let Some(item) = self.tables.auction_item(auction) else {
            self.request_open(world, owner);
            return Ok(());
        };
        let (item_index, amount, auction_id) = (item.catalog_id, item.amount_left, item.auction_id);
        if !online(world, owner) {
            return Ok(());
        }
        let player = world.player(owner);
        let own = player.database_id() == i64::from(item.seller);
        if !own && !player.is_admin() {
            world.log(&format!(
                "Auction Player Database ID Mismatch, possible auction cancel packet manipulation by {}",
                player.username
            ));
            return Ok(());
        }
        if !own {
            // An admin's cancel of another's listing is a moderator's delete: the items to the seller's claims,
            // behind staff_auction_delete, a deliberate deviation (design §2, D-auction-staff-cancel).
            return self.moderator_delete(world, owner, auction);
        }
        let stackable = def(world, item_index)?.is_stackable;
        let max = items::max_bank_size(&world.config);
        // As a purchase's (U171).
        let to_inventory = player.inventory.len() < MAX_INVENTORY
            && !stackable
            && player.inventory.len() as i64 + i64::from(amount) <= MAX_INVENTORY as i64
            && Market::holds(world, owner, item_index);
        if !to_inventory && player.bank.len() as i64 >= i64::from(max) {
            small_box(
                world,
                owner,
                "@red@[Auction House - Error] % @whi@ Unable to cancel auction! % % @red@Reason: @whi@No space left in your bank or inventory.",
            )?;
            rows.save(world, owner)?;
            self.request_open(world, owner);
            return Ok(());
        }
        let noted = to_inventory && amount > 1;
        let mut inventory = auction_rows::copy(&player.inventory);
        let mut bank = auction_rows::copy(&player.bank);
        if to_inventory {
            auction_rows::inventory_add(&mut inventory, stackable, item_index, amount, noted);
        } else {
            let _ = auction_rows::bank_add(&mut bank, max, item_index, amount);
        }
        let op = Op::Cancel { key: self.next_key(), auction, amount_left: amount };
        let deal = Deal::Cancel { auction, again, item: item_index, amount, to_inventory, noted };
        let planned = if to_inventory { INVENTORY } else { BANK };
        let pair = i64::from(auction_id);
        world.audit_side(owner, planned, item_index, noted, i64::from(amount), audit_log::AUCTION_CANCEL, pair);
        self.start(world, rows, owner, Escrow::new(op, Some(inventory), Some(bank), deal))
    }

    /// `NewMarketItemTask.doTask` (NewMarketItemTask.java:35-131).
    fn new_auction(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        owner: PlayerId,
        new_item: &Listing,
    ) -> Result<(), Fault> {
        if trading(world, owner) {
            return Ok(());
        }
        let untradable = def(world, new_item.catalog_id)?.is_untradable;
        if new_item.catalog_id == COINS || untradable {
            return small_box(
                world,
                owner,
                "@red@[Auction House - Error] % @whi@ You cannot sell that item on auction house!",
            );
        }
        if new_item.price < 1 {
            return small_box(world, owner, "@red@[Auction House - Error] % @whi@ Price must be greater than zero");
        }
        if new_item.amount < 1 {
            return small_box(world, owner, "@red@[Auction House - Error] % @whi@ Amount must be greater than zero");
        }
        if count_id(world, owner, new_item.catalog_id, None) < new_item.amount {
            return Ok(());
        }
        let seller = world.player(owner).database_id() as i32;
        // With auction_max_listings set, a seller's listings at once are bounded,
        // a deliberate deviation (design §2, D-auction-bounds).
        if self.max_listings > 0 && self.tables.listed_by(seller, -1) >= self.max_listings {
            let text = format!(
                "@red@[Auction House - Error] % @whi@ You can have at most {} items listed at once.",
                self.max_listings
            );
            return small_box(world, owner, &text);
        }
        // A listing is of the item id, whichever form, noted or not, was sold.
        if self.max_listings_per_item > 0
            && self.tables.listed_by(seller, new_item.catalog_id) >= self.max_listings_per_item
        {
            let text = format!(
                "@red@[Auction House - Error] % @whi@ You can have at most {} listings of that item at once.",
                self.max_listings_per_item
            );
            return small_box(world, owner, &text);
        }
        if !online(world, owner) {
            return Ok(());
        }
        // The inventory's items of the id, noted or not, in order, until the amount is met; the last may be part
        // of a stack. The sum is a long, a deliberate deviation (design §2, U172).
        let mut to_auction: Vec<(ItemRef, i32)> = Vec::new();
        let mut total = 0i64;
        let wanted = i64::from(new_item.amount);
        for x in world.player(owner).inventory.iter() {
            if x.id() != new_item.catalog_id {
                continue;
            }
            let with = i64::from(x.amount()) + total;
            if with == wanted {
                to_auction.push((x.clone(), x.amount()));
                break;
            } else if with > wanted {
                to_auction.push((x.clone(), (wanted - total) as i32));
                break;
            }
            total += i64::from(x.amount());
            to_auction.push((x.clone(), x.amount()));
        }
        if to_auction.is_empty() {
            return Ok(());
        }
        let item_name = name(world, new_item.catalog_id)?;
        // Upstream takes them before the listing's row is written and puts them back if it is not (:108-129): here
        // they are held until the transaction answers.
        let mut held = Vec::new();
        let mut slots = Vec::new();
        for (x, amount) in &to_auction {
            slots.push(world.player(owner).inventory.index_of(x).map_or(-1, |i| i as i32));
            held.push(Slot { id: x.id(), amount: *amount, noted: x.noted(), wielded: false });
            items::remove_inventory_item(world, owner, x, *amount)?;
        }
        let op = Op::Sell {
            key: self.next_key(),
            item_id: new_item.catalog_id,
            amount: new_item.amount,
            price: new_item.price,
            seller: new_item.seller,
            seller_name: new_item.seller_name.clone(),
            time: new_item.time,
        };
        let mut e = Escrow::new(op, None, None, Deal::Sell { listing: new_item.clone(), name: item_name });
        // The listing's id is the store's: its answer line in the audit log names it.
        for x in &held {
            world.audit_side(owner, INVENTORY, x.id, x.noted, -i64::from(x.amount), audit_log::AUCTION, 0);
        }
        e.held = held;
        e.slots = slots;
        self.start(world, rows, owner, e)
    }

    /// `CollectibleItemsNotificationTask.doTask` (CollectibleItemsNotificationTask.java:23-40).
    fn collectible_notification(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        let list = self.tables.collectible_items(world.player(p).database_id() as i32);
        let mut text = String::from("Following items have been removed from market: % ");
        for c in &list {
            text.push_str(&format!(
                " @lre@{} @whi@x @cya@{} {}@whi@ %",
                name(world, c.item_id)?,
                c.amount,
                c.explanation
            ));
        }
        text.push_str("@gre@You can claim them back from Auctioneer");
        if list.is_empty() {
            return Ok(());
        }
        send(world, p, outbound::Box { big: true, message: text })
    }

    /// A player's claims collected (`Market.collect`). The bank is saved with the claims
    /// marked claimed, a deliberate deviation (design §2, D-auction-operations).
    fn collect(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, p: PlayerId, again: bool) -> Result<(), Fault> {
        let list: Vec<Claim> = self.tables.collectible_items(world.player(p).database_id() as i32);
        if list.is_empty() {
            return items::message(world, p, "You have no items to collect.");
        }
        let max = items::max_bank_size(&world.config);
        let mut text = String::from("The following items have been sent to your bank: % ");
        let mut bank = auction_rows::copy(&world.player(p).bank);
        let mut claimed = Vec::new();
        for c in &list {
            if i64::from(bank_required_slots(&bank, c.item_id, c.amount)) > i64::from(max) - bank.len() as i64 {
                text.push_str(
                    "@gre@Some items are still being held by the auctioneer.% Make more space in your bank to claim them.",
                );
                break;
            }
            let _ = auction_rows::bank_add(&mut bank, max, c.item_id, c.amount);
            text.push_str(&format!(
                " @lre@{} @whi@x @cya@{}@whi@ {} %",
                name(world, c.item_id)?,
                c.amount,
                c.explanation
            ));
            claimed.push(c.clone());
        }
        if claimed.is_empty() {
            return send(world, p, outbound::Box { big: true, message: text });
        }
        let inventory = auction_rows::copy(&world.player(p).inventory);
        let op = Op::Collect {
            key: self.next_key(),
            player: world.player(p).database_id() as i32,
            claims: claimed.iter().map(|c| c.id).collect(),
            claim_time: world.wall_time(),
        };
        for c in &claimed {
            let (item, amount, pair) = (c.item_id, i64::from(c.amount), i64::from(c.id));
            world.audit_side(p, BANK, item, false, amount, audit_log::AUCTION_COLLECT, pair);
        }
        let deal = Deal::Collect { again, claimed, text };
        self.start(world, rows, p, Escrow::new(op, Some(inventory), Some(bank), deal))
    }

    /// `Escrow.landed`: the operation committed, `answer` the rows it wrote.
    fn landed(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        p: PlayerId,
        id: u64,
        answer: Answer,
    ) -> Result<(), Fault> {
        let e = self.escrows.get(&id).ok_or_else(Fault::null_pointer)?;
        // Whether the answer came in the pass that asked for it, the player as its row was made: where the game
        // thread waits for the store, unless the answer was lost and settled later.
        let inline = self.waits && !e.unknown;
        let (deal, inventory, bank) =
            (e.deal.clone(), e.inventory.clone().unwrap_or_default(), e.bank.clone().unwrap_or_default());
        match deal {
            Deal::Buy { mut item, n, price, to_inventory, noted, name, .. } => {
                self.apply_rows(answer.clone());
                // What is left, and the price less what was paid (`auction_store::share`).
                item.amount_left = item.amount_left.wrapping_sub(n);
                item.price = item.price.wrapping_sub(price);
                for a in &answer.auctions {
                    item.amount_left = a.amount_left;
                    item.price = a.price;
                }
                let to = if inline {
                    // In the pass that asked, the coins never taken aside: upstream's order, the item, then the
                    // coins (BuyMarketItemTask.java:65-77).
                    if to_inventory {
                        // As the rows planned; `check` says if the containers came out otherwise.
                        let _ =
                            items::inventory_add(world, p, item.catalog_id, if noted { n } else { 1 }, noted, true)?;
                    } else {
                        let _ = items::bank_add(world, p, item.catalog_id, n, false)?;
                    }
                    let _ = items::carried_remove(world, p, COINS, price, false, true)?;
                    self.check(world, p, &inventory, &bank)?;
                    if to_inventory { To::Inventory } else { To::Bank }
                } else {
                    // The coins are paid (none held at a price of nothing): what the escrow held goes nowhere.
                    if let Some(e) = self.escrows.get_mut(&id) {
                        e.held.clear();
                        e.slots.clear();
                    }
                    let mut owed = Vec::new();
                    let to = deliver(world, p, item.catalog_id, n, noted, to_inventory, &mut owed)?;
                    self.claim_owed(world, rows, p, owed)?;
                    to
                };
                match to {
                    To::Inventory => small_box(
                        world,
                        p,
                        "@gre@[Auction House - Success] % @whi@ The item has been added to your inventory.",
                    )?,
                    To::Bank => small_box(
                        world,
                        p,
                        "@gre@[Auction House - Success] % @whi@ The item has been added to your bank.",
                    )?,
                    To::Owed => {}
                }
                rows.save(world, p)?;
                if let Some(seller) = by_database_id(world, item.seller) {
                    items::message(
                        world,
                        seller,
                        &format!("@gre@[Auction House]@lre@ {n}x {name}@whi@ has been sold!"),
                    )?;
                    items::message(
                        world,
                        seller,
                        "@gre@[Auction House]@whi@ You can collect your earnings from a bank.",
                    )?;
                    rows.save(world, seller)?;
                }
                for cached in &mut self.auction_items {
                    if cached.auction_id == item.auction_id {
                        cached.amount_left = item.amount_left;
                        cached.price = item.price;
                    }
                }
                self.request_open(world, p);
                Ok(())
            }
            Deal::Cancel { item, amount, to_inventory, noted, .. } => {
                self.apply_rows(answer);
                let to = if inline {
                    if to_inventory {
                        // As the rows planned; `check` says if the containers came out otherwise.
                        let _ = items::inventory_add(world, p, item, if noted { amount } else { 1 }, noted, true)?;
                    } else {
                        let _ = items::bank_add(world, p, item, amount, false)?;
                    }
                    self.check(world, p, &inventory, &bank)?;
                    if to_inventory { To::Inventory } else { To::Bank }
                } else {
                    let mut owed = Vec::new();
                    let to = deliver(world, p, item, amount, noted, to_inventory, &mut owed)?;
                    self.claim_owed(world, rows, p, owed)?;
                    to
                };
                match to {
                    To::Inventory => small_box(
                        world,
                        p,
                        "@gre@[Auction House - Success] % @whi@ The item has been canceled and returned to your inventory.",
                    )?,
                    To::Bank => small_box(
                        world,
                        p,
                        "@gre@[Auction House - Success] % @whi@ The item has been canceled and returned to your bank. % Talk with a Banker to collect your item(s).",
                    )?,
                    To::Owed => {}
                }
                rows.save(world, p)?;
                self.request_open(world, p);
                Ok(())
            }
            Deal::Sell { listing, name } => {
                self.apply_rows(answer);
                if let Some(e) = self.escrows.get_mut(&id) {
                    e.held.clear();
                    e.slots.clear();
                }
                let text = format!(
                    "@gre@[Auction House - Success] % @whi@ Auction has been listed % {}x @yel@{name} @whi@for @yel@{}gp",
                    listing.amount, listing.price
                );
                small_box(world, p, &text)?;
                rows.save(world, p)?;
                self.request_open(world, p);
                Ok(())
            }
            Deal::Collect { claimed, text, .. } => {
                self.apply_rows(answer);
                let mut owed = Vec::new();
                for c in &claimed {
                    if inline {
                        // As the rows planned; `check` says if the bank came out otherwise.
                        let _ = items::bank_add(world, p, c.item_id, c.amount, false)?;
                    } else {
                        deliver(world, p, c.item_id, c.amount, false, false, &mut owed)?;
                    }
                }
                if inline {
                    self.check(world, p, &inventory, &bank)?;
                }
                self.claim_owed(world, rows, p, owed)?;
                send(world, p, outbound::Box { big: true, message: text })?;
                rows.save(world, p)
            }
            Deal::Return => {
                self.apply_rows(answer);
                if let Some(e) = self.escrows.get_mut(&id) {
                    e.held.clear();
                    e.slots.clear();
                }
                small_box(
                    world,
                    p,
                    "@gre@[Auction House] % @whi@ You have no room for some of your items. % The auctioneer holds them for you to collect.",
                )
            }
        }
    }

    /// `Escrow.refused`: the rows as the store read them refused the operation.
    fn refused(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        p: PlayerId,
        id: u64,
        why: Why,
    ) -> Result<(), Fault> {
        let deal = self.escrows.get(&id).ok_or_else(Fault::null_pointer)?.deal.clone();
        match deal {
            Deal::Buy { auction, asked, again, .. } => {
                self.give_back(world, rows, p, id)?;
                if why == Why::Changed && !again {
                    // Another world's purchase came first: decided again on the rows as they are.
                    self.then(world, rows, p, Task::Buy { auction, amount: asked, again: true })
                } else {
                    small_box(world, p, SOLD_OUT)
                }
            }
            Deal::Cancel { auction, again, .. } => {
                if why == Why::Changed && !again {
                    self.then(world, rows, p, Task::Cancel { auction, again: true })
                } else {
                    self.request_open(world, p);
                    Ok(())
                }
            }
            Deal::Sell { .. } => self.failed(world, rows, p, id),
            Deal::Collect { again, .. } => {
                if again {
                    Ok(())
                } else {
                    self.then(world, rows, p, Task::Collect { again: true })
                }
            }
            Deal::Return => Ok(()),
        }
    }

    /// `Escrow.failed`: not landed; the store took nothing, or said of a lost answer that it did not land.
    fn failed(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, p: PlayerId, id: u64) -> Result<(), Fault> {
        let deal = self.escrows.get(&id).ok_or_else(Fault::null_pointer)?.deal.clone();
        match deal {
            Deal::Buy { .. } => {
                self.give_back(world, rows, p, id)?;
                small_box(world, p, DATABASE)
            }
            Deal::Cancel { .. } => small_box(world, p, DATABASE),
            // Each item back as it was taken, a deliberate deviation (design §2, U169).
            Deal::Sell { .. } => {
                self.give_back(world, rows, p, id)?;
                small_box(
                    world,
                    p,
                    "@red@[Auction House - Error] % @whi@ Failed to add item to Auction. % Item(s) have been returned to your inventory.",
                )?;
                rows.save(world, p)?;
                self.request_open(world, p);
                Ok(())
            }
            Deal::Collect { .. } | Deal::Return => Ok(()),
        }
    }

    /// `Escrow.hold`: the paid side into what the escrow holds if it is not yet; an unknown answer must keep it
    /// from being spent.
    fn hold(&mut self, world: &mut GameWorld, p: PlayerId, id: u64) -> Result<(), Fault> {
        let e = self.escrows.get_mut(&id).ok_or_else(Fault::null_pointer)?;
        if let Deal::Buy { paid: false, price, .. } = e.deal {
            let paid = hold_stackable(world, p, e, COINS, price)?;
            if let Deal::Buy { paid: was, .. } = &mut e.deal {
                *was = paid;
            }
        }
        Ok(())
    }

    /// What the escrow held, back to the player: onto a stack of it, else to its slot while the inventory has
    /// room, else to the bank, else into a claim at the auctioneer; never the ground.
    fn give_back(&mut self, world: &mut GameWorld, rows: &mut dyn Rows, p: PlayerId, id: u64) -> Result<(), Fault> {
        let e = self.escrows.get_mut(&id).ok_or_else(Fault::null_pointer)?;
        let (held, slots) = (std::mem::take(&mut e.held), std::mem::take(&mut e.slots));
        let mut unplaced = Vec::new();
        for (it, slot) in held.into_iter().zip(slots).rev() {
            if !put(world, p, it, slot)? {
                unplaced.push(it);
            }
        }
        if unplaced.is_empty() {
            return Ok(());
        }
        self.claim_owed(world, rows, p, unplaced)
    }

    /// Items the player is owed and has no room for, into claims at the auctioneer: the claims and the player
    /// without them in one transaction, the items held until it commits, and asked again while the store fails
    /// it.
    fn claim_owed(
        &mut self,
        world: &mut GameWorld,
        rows: &mut dyn Rows,
        p: PlayerId,
        owed: Vec<Slot>,
    ) -> Result<(), Fault> {
        if owed.is_empty() {
            return Ok(());
        }
        if let Some(busy) = world.player(p).auction {
            // Not reached: an answer's items are placed once its operation is settled. Its row is made when it
            // runs.
            world.log(&format!(
                "ALERT market: {}'s returned items wait for an operation in flight",
                world.player(p).username
            ));
            self.escrows.get_mut(&busy).ok_or_else(Fault::null_pointer)?.waiting.push_back(Waiter::ToClaim(p, owed));
            return Ok(());
        }
        let op = Op::Return {
            key: self.next_key(),
            player: world.player(p).database_id() as i32,
            item_ids: owed.iter().map(|it| it.id).collect(),
            amounts: owed.iter().map(|it| it.amount).collect(),
            now_sec: world.wall_time().wrapping_div(1000),
            explanation: "Returned".to_string(),
        };
        let mut e = Escrow::new(op, None, None, Deal::Return);
        e.slots = owed.iter().map(|_| -1).collect();
        e.held = owed;
        e.retries = true;
        self.start(world, rows, p, e)
    }

    /// Where the game thread waits for the store, the engine's containers must be the operation's copies of them.
    fn check(&mut self, world: &GameWorld, p: PlayerId, inventory: &[Slot], bank: &[Slot]) -> Result<(), Fault> {
        let player = world.player(p);
        if auction_rows::same(&player.inventory, inventory) && auction_rows::same(&player.bank, bank) {
            return Ok(());
        }
        let why = format!(
            "ALERT market: {}'s containers after an auction operation are not the ones its transaction wrote",
            player.username
        );
        world.log(&why);
        if self.strict {
            return Err(Fault::new(Kind::Error, MISMATCH, Some(why)));
        }
        Ok(())
    }

    /// `ModeratorDeleteAuctionTask.doTask` (ModeratorDeleteAuctionTask.java:26-56).
    fn moderator_delete(&mut self, world: &mut GameWorld, p: PlayerId, auction: i32) -> Result<(), Fault> {
        let player = world.player(p);
        let (is_mod, staff) = (player.is_mod(), staff_name(world, player.group_id, &player.username));
        self.staff_remove(world, is_mod, &staff, auction, -1, Asker::Moderator(p))
    }

    /// A staff member's removal: refused unless `mod` and `staff_auction_delete` is on, nothing asked for a
    /// listing this world does not hold, else the store's [`Op::Remove`], its rows applied whatever the answer
    /// read. The asker is told how it ended, with the listing as this world held it.
    fn staff_remove(
        &mut self,
        world: &mut GameWorld,
        is_mod: bool,
        staff_name: &str,
        auction: i32,
        version: i32,
        asker: Asker,
    ) -> Result<(), Fault> {
        // staff_auction_delete off answers a moderator as a player, a deliberate deviation (design §2,
        // D-staff-commands).
        if !is_mod || !self.staff_delete {
            return self.done(world, Removal::NotStaff, asker, None);
        }
        let item = self.tables.auction_item(auction);
        // The website's request goes to the store whatever the tables hold: they may not have the listing yet, and
        // the store refuses one sold out.
        if item.is_none() && matches!(asker, Asker::Moderator(_)) {
            return self.done(world, Removal::Unknown, asker, None);
        }
        let op = Op::Remove {
            key: self.next_key(),
            auction,
            explanation: format!("Removed by {staff_name}"),
            now_sec: world.wall_time().wrapping_div(1000),
            version,
            staff_request: match &asker {
                Asker::Moderator(_) => None,
                Asker::Website { request, .. } => Some(request.clone()),
            },
        };
        let answer = match self.store.auction(op, Vec::new()) {
            Ok(s) => s.answer,
            Err(e) => Completion::failed(e),
        };
        if self.waits {
            let done = answer.join();
            return self.removed(world, done, asker, item);
        }
        if let Asker::Moderator(p) = asker {
            world.hold_player(p);
        }
        self.pending.push(Pending::Removal(Asked { answer, asker, item }));
        Ok(())
    }

    /// A removal's answer.
    fn removed(
        &mut self,
        world: &mut GameWorld,
        answer: Result<Result<Answer, Failed>, StoreError>,
        asker: Asker,
        item: Option<Listing>,
    ) -> Result<(), Fault> {
        match answer {
            Ok(Ok(rows)) => {
                self.apply_rows(rows);
                self.done(world, Removal::Removed, asker, item)
            }
            Ok(Err(Failed::Refused { why, rows })) => {
                self.apply_rows(rows);
                let how = if why == Why::Changed { Removal::Changed } else { Removal::Gone };
                self.done(world, how, asker, item)
            }
            Ok(Err(Failed::Store(_))) | Err(_) => self.done(world, Removal::Failed, asker, item),
        }
    }

    /// What the asker is told of how its removal ended.
    fn done(&mut self, world: &mut GameWorld, how: Removal, asker: Asker, item: Option<Listing>) -> Result<(), Fault> {
        match asker {
            Asker::Moderator(p) => {
                match how {
                    Removal::NotStaff => {
                        world.log(&format!(
                            "player {} suspicious for tried mod delete auction when not mod",
                            world.player(p).username
                        ));
                        small_box(world, p, "@red@[Auction House - Error] % @whi@ Unable to remove auction")?;
                    }
                    Removal::Unknown | Removal::Gone | Removal::Changed => self.request_open(world, p),
                    Removal::Removed => {
                        let seller = item.ok_or_else(Fault::null_pointer)?.seller_name;
                        let text = format!(
                            "@gre@[Auction House - Success] % @whi@ Item has been removed from Auctions. % % Returned to collections for:  {seller}"
                        );
                        small_box(world, p, &text)?;
                        self.request_open(world, p);
                    }
                    Removal::Failed => {
                        small_box(world, p, "@red@[Auction House - Error] % @whi@ Unable to remove auction")?;
                        self.request_open(world, p);
                    }
                }
                Ok(())
            }
            Asker::Website { request, issuer } => {
                let refused = match how {
                    Removal::Removed | Removal::Failed => None,
                    Removal::NotStaff => {
                        world.log(&format!("staff {issuer} suspicious for tried mod delete auction when not mod"));
                        Some("Unable to remove auction")
                    }
                    Removal::Unknown | Removal::Gone => Some("This item is sold out!"),
                    Removal::Changed => Some("The listing has changed"),
                };
                if let Some(line) = refused {
                    drop(self.store.staff_refused(&request, line));
                }
                Ok(())
            }
        }
    }

    /// `OpenMarketTask.doTask` (OpenMarketTask.java:19-42): a clear (132, 0), then the cache in chunks of 200
    /// (132, 1), at least one; each listing marked the viewer's own, else named by its seller.
    fn open(&mut self, world: &mut GameWorld, owner: PlayerId) -> Result<(), Fault> {
        send(world, owner, outbound::AuctionClear {})?;
        let id = world.player(owner).database_id();
        let now = world.wall_time();
        let mut chunk = Vec::new();
        for l in &self.auction_items {
            if chunk.len() >= CHUNK {
                send(world, owner, outbound::AuctionChunk { listings: std::mem::take(&mut chunk) })?;
            }
            let mine = i64::from(l.seller) == id;
            chunk.push(outbound::AuctionListing {
                auction_id: l.auction_id,
                catalog_id: l.catalog_id,
                amount_left: l.amount_left,
                price: l.price,
                mine,
                seller: if mine { None } else { Some(l.seller_name.clone()) },
                hours_left: l.hours_left(now),
            });
        }
        send(world, owner, outbound::AuctionChunk { listings: chunk })
    }
}

/// `Group.getStaffPrefix` then the name (Player.java:1489-1491, Group.java:52-104).
fn staff_name(world: &GameWorld, group: i32, name: &str) -> String {
    let colour = if world.config.custom.want_custom_rank_display {
        match group {
            0 => "@dcy@",
            1 => "@gre@",
            2 => "@blu@",
            3 => "@bl1@",
            5 => "@red@",
            7 => "@eve@",
            _ => "",
        }
    } else {
        ""
    };
    format!("{colour}{name}")
}

/// `World.getPlayer(usernameHash) != null`: still in the world list.
fn online(world: &GameWorld, p: PlayerId) -> bool {
    world.online_player(world.player(p).username_hash).is_some()
}

/// `Inventory.countId(id, noted)` (Inventory.java:593-606), capped at `Integer.MAX_VALUE`; `noted` none counts
/// both.
fn count_id(world: &GameWorld, p: PlayerId, id: i32, noted: Option<bool>) -> i32 {
    let mut total = 0i32;
    for i in world.player(p).inventory.iter() {
        if i.id() == id && noted.is_none_or(|n| i.noted() == n) {
            if i.amount() > i32::MAX - total {
                return i32::MAX;
            }
            total += i.amount();
        }
    }
    total
}

/// `Bank.getRequiredSlots` (Bank.java:269-289): none when a stack of the id has room for the amount.
fn bank_required_slots(bank: &[auction_rows::Slot], id: i32, amount: i32) -> i32 {
    for b in bank {
        if b.id != id || b.amount == i32::MAX {
            continue;
        }
        return i32::from(i32::MAX - b.amount < amount);
    }
    1
}

fn def(world: &GameWorld, id: i32) -> Result<&fastrsc_world::defs::ItemDef, Fault> {
    world.image.definitions.item(id).ok_or_else(Fault::null_pointer)
}

/// An item's name as a line carries it, "null" for a definition without one.
fn name(world: &GameWorld, id: i32) -> Result<String, Fault> {
    Ok(def(world, id)?.name.clone().unwrap_or_else(|| "null".to_string()))
}

fn send(world: &mut GameWorld, p: PlayerId, packet: impl Into<Outbound>) -> Result<(), Fault> {
    world.player_mut(p).send(&packet.into())
}

fn small_box(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    send(world, p, outbound::Box { big: false, message: text.to_string() })
}

/// `World.getPlayerID` (World.java:290-297): the first player in the world list with that database id.
fn by_database_id(world: &GameWorld, id: i32) -> Option<PlayerId> {
    world.roster.by_index_now().into_iter().find(|p| world.player(*p).database_id() == i64::from(id))
}

/// `amount` of the stackable `id` out of the inventory into the escrow, as a purchase takes it; whether it was
/// taken. None is nothing to take.
fn hold_stackable(world: &mut GameWorld, p: PlayerId, e: &mut Escrow, id: i32, amount: i32) -> Result<bool, Fault> {
    if amount <= 0 {
        return Ok(false);
    }
    let slot = world.player(p).inventory.iter().rposition(|it| it.id() == id && !it.noted()).map_or(-1, |i| i as i32);
    if !items::carried_remove(world, p, id, amount, false, true)? {
        return Ok(false);
    }
    e.held.push(Slot { id, amount, noted: false, wielded: false });
    e.slots.push(slot);
    Ok(true)
}

/// `item` into the inventory, onto a stack of it or its slot where free, else the bank; whether it found room. The
/// inventory only where it can take the item ([`Market::holds`]).
fn put(world: &mut GameWorld, p: PlayerId, item: Slot, slot: i32) -> Result<bool, Fault> {
    let need = items::required_inventory_slots(world, p, item.id, item.amount, item.noted);
    if need == 0 && Market::holds(world, p, item.id) {
        let _ = items::inventory_add(world, p, item.id, item.amount, item.noted, true)?;
        return Ok(true);
    }
    let size = world.player(p).inventory.len();
    if need == 1 && size < MAX_INVENTORY && Market::holds(world, p, item.id) {
        let at = if slot < 0 { size } else { (slot as usize).min(size) };
        items::inventory_put(world, p, at, Item::new(item.id, item.amount, item.noted, false))?;
        return Ok(true);
    }
    let bank = auction_rows::copy(&world.player(p).bank);
    let max = items::max_bank_size(&world.config);
    if i64::from(bank_required_slots(&bank, item.id, item.amount)) <= i64::from(max) - bank.len() as i64 {
        let _ = items::bank_add(world, p, item.id, item.amount, true)?;
        return Ok(true);
    }
    Ok(false)
}

/// What an answer brings to a player whose containers may have changed since it was asked: where its transaction
/// put it when it still fits there, else the inventory or the bank, an unstackable's several as a note in the
/// inventory, the inventory only where it can take the item ([`Market::holds`]); where neither has room, into
/// `owed`, for a claim at the auctioneer. Where it went.
fn deliver(
    world: &mut GameWorld,
    p: PlayerId,
    id: i32,
    amount: i32,
    noted: bool,
    to_inventory: bool,
    owed: &mut Vec<Slot>,
) -> Result<To, Fault> {
    let stackable = def(world, id)?.is_stackable;
    let as_note = noted || !stackable && amount > 1;
    let size = world.player(p).inventory.len() as i32;
    let inventory_fits = size.wrapping_add(items::required_inventory_slots(world, p, id, amount, as_note))
        <= MAX_INVENTORY as i32
        && Market::holds(world, p, id);
    let bank = auction_rows::copy(&world.player(p).bank);
    let max = items::max_bank_size(&world.config);
    let bank_fits = i64::from(bank_required_slots(&bank, id, amount)) <= i64::from(max) - bank.len() as i64;
    if inventory_fits && (to_inventory || !bank_fits) {
        let _ = items::inventory_add(world, p, id, amount, as_note, true)?;
        return Ok(To::Inventory);
    }
    if bank_fits {
        let _ = items::bank_add(world, p, id, amount, true)?;
        return Ok(To::Bank);
    }
    owed.push(Slot { id, amount, noted: false, wielded: false });
    Ok(To::Owed)
}
