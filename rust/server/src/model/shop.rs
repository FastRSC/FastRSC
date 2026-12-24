//! A shop.

use super::arena::Arena;
use super::{GameWorld, Player, PlayerId};
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use fastrsc_java::map::HashMap;
use std::collections::VecDeque;
use std::rc::Rc;

/// The ticks of Jagex's world-wide shop cycle.
pub const CYCLE_TICKS: i64 = 10;
/// The cycles between two of an item sold to a shop going, from its sale: the 2001 config's 1000 at raw / 50.
pub const SOLD_CYCLES: i32 = 20;

/// One stocked item: its catalog id and how many the shop holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stock {
    pub id: i32,
    pub amount: i32,
    /// On Jagex's cycle, an item sold to the shop: the cycles left until one of it goes.
    countdown: i32,
}

impl Stock {
    pub fn new(id: i32, amount: i32) -> Stock {
        Stock { id, amount, countdown: 0 }
    }
}

/// A player's sale to the shop: who, of what, in which save pass, its number in the world's audit log, and how much
/// of it the shop still holds.
struct Sale {
    /// None once it has left or been saved since; held by the sale till then ([`super::arena`]).
    seller: Option<PlayerId>,
    seller_id: i64,
    id: i32,
    pass: i64,
    number: i64,
    left: i32,
    /// In its item's `held`: some of it left.
    queued: bool,
}

impl Sale {
    /// The seller saved without it since, or gone with its final save answered: a departing seller still links.
    fn settled(&mut self, players: &mut Arena<Player>) -> bool {
        if let Some(id) = self.seller {
            let p = players.get(id.0);
            if p.mob.removed && !p.departing || p.committed_pass >= self.pass {
                players.release(id.0);
                self.seller = None;
            }
        }
        self.seller.is_none()
    }
}

/// What one item's prices read of the shop: its count, the base amounts `getStockBuyOffset` and `getStockOffset`
/// take, each the last base item of the id's (Shop.java:332-346, :316-330), and `getStock`'s, the first
/// (Shop.java:355-362). A run of prices with no stock change between them reads it once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pricing {
    pub count: i32,
    pub buy_base: i32,
    pub sell_base: i32,
    pub stock: i32,
}

/// A shop as upstream's `Shop` (model/Shop.java) keeps it: its base stock and rates, the stock as it stands (the
/// base items first, in their order, then anything sold to it), and the players looking at it, each shown the whole
/// screen again on any change. Content makes one per shop plugin and registers it with the world, which restocks it
/// on its own event.
///
/// A method that changes the stock answers whether the viewers are to be shown the shop again, which the world's
/// method of its name then does ([`GameWorld::shop_update_players`]): the shop lies in the world's list.
pub struct Shop {
    pub general: bool,
    pub respawn_rate: i32,
    pub buy_modifier: i32,
    pub sell_modifier: i32,
    pub price_modifier: i32,
    /// The base stock, never changed.
    items: Rc<[Stock]>,
    shop_items: Vec<Stock>,
    /// The players looking, each held by the shop ([`super::arena`]).
    players: Vec<PlayerId>,
    pub area: String,
    pub owner_ids: Option<Vec<i32>>,
    /// Each base item's period in shop cycles, in the base stock's order, when the shop restocks on Jagex's cycle
    /// ([`Shop::cycle`]) and not on upstream's event of `respawn_rate`; none for upstream's.
    cycles: Option<Rc<[i32]>>,
    /// The sales whose seller has not been saved since, or of which the shop still holds some, in the order they
    /// were made. A purchase reads only `held`; this list keeps the last sale, which the next may add to, and is
    /// swept of the forgotten ones at purchases. A sale is named by its number in `sale_arena`.
    sales: Vec<usize>,
    sale_arena: Vec<Option<Sale>>,
    sale_free: Vec<usize>,
    /// By item, its sales the shop still holds some of, oldest first: the list's, filtered.
    held: HashMap<i32, VecDeque<usize>>,
    /// The list's size past which a purchase sweeps it whole.
    sweep_at: usize,
    /// How often a price has been worked out ([`Shop::buy_price`], [`Shop::sell_price`]); for the tests.
    pub price_reads: std::cell::Cell<i64>,
    /// How often the stock has been counted ([`Shop::get_item_count`]); for the tests.
    pub stock_reads: std::cell::Cell<i64>,
}

impl Shop {
    /// `Shop(general, respawnRate, buy, sell, price, items...)` (Shop.java:25-35): the stock copied.
    pub fn new(
        general: bool,
        respawn_rate: i32,
        buy_modifier: i32,
        sell_modifier: i32,
        price_modifier: i32,
        items: Vec<Stock>,
    ) -> Shop {
        Shop::on(general, respawn_rate, buy_modifier, sell_modifier, price_modifier, items.into())
    }

    fn on(general: bool, respawn_rate: i32, buy: i32, sell: i32, price: i32, items: Rc<[Stock]>) -> Shop {
        Shop {
            general,
            respawn_rate,
            buy_modifier: buy,
            sell_modifier: sell,
            price_modifier: price,
            shop_items: items.iter().map(|s| Stock::new(s.id, s.amount)).collect(),
            items,
            players: Vec::new(),
            area: "-null-".to_string(),
            owner_ids: None,
            cycles: None,
            sales: Vec::new(),
            sale_arena: Vec::new(),
            sale_free: Vec::new(),
            held: HashMap::new(),
            sweep_at: 64,
            price_reads: std::cell::Cell::new(0),
            stock_reads: std::cell::Cell::new(0),
        }
    }

    /// `Shop(oldShop, name, ids...)` (Shop.java:37-50): another area's shop on the same base stock and rates.
    pub fn of(old: &Shop, area: impl Into<String>, owner_ids: Vec<i32>) -> Shop {
        let mut s = Shop::on(
            old.general,
            old.respawn_rate,
            old.buy_modifier,
            old.sell_modifier,
            old.price_modifier,
            old.items.clone(),
        );
        s.area = area.into();
        s.owner_ids = Some(owner_ids);
        s.cycles = old.cycles.clone();
        s
    }

    /// Puts the shop on Jagex's cycle, a deliberate deviation (design §2, U243): each base item's period in shop
    /// cycles, in the base stock's order, each at least 1.
    pub fn set_on_cycle(&mut self, cycles: &[i32]) -> Result<(), Fault> {
        if cycles.len() != self.items.len() {
            return Err(Fault::illegal_argument(format!(
                "{} periods for {} base items",
                cycles.len(),
                self.items.len()
            )));
        }
        for c in cycles {
            if *c < 1 {
                return Err(Fault::illegal_argument(format!("a period of {c} cycles")));
            }
        }
        self.cycles = Some(cycles.into());
        Ok(())
    }

    /// Whether the shop restocks on Jagex's cycle rather than on upstream's event.
    pub fn on_cycle(&self) -> bool {
        self.cycles.is_some()
    }

    /// The base item at `index`'s period in shop cycles; 0 off Jagex's cycle.
    pub fn cycles(&self, index: usize) -> i32 {
        self.cycles.as_ref().map_or(0, |c| c[index])
    }

    /// Shop cycle `n` of Jagex's, a deliberate deviation (design §2, U243). A base item steps one towards its base
    /// amount on every cycle its period divides, whatever was bought or sold since, so a purchase does not start its
    /// wait again; an item sold to the shop loses one each time its own count of [`SOLD_CYCLES`], started at its
    /// first sale, runs out, and leaves at none, the next item still counted in the same cycle.
    pub fn cycle(&mut self, n: i64) -> bool {
        let cycles = self.cycles.clone().expect("a shop on the cycle");
        let mut update_players = false;
        let mut i = 0;
        while i < self.shop_items.len() {
            if i < self.items.len() {
                let base = self.items[i].amount;
                let amount = self.shop_items[i].amount;
                if n % i64::from(cycles[i]) != 0 || amount == base {
                    i += 1;
                    continue;
                }
                if amount < base {
                    self.shop_items[i].amount += 1;
                } else {
                    self.shop_items[i].amount -= 1;
                    self.decayed(self.shop_items[i].id);
                }
                update_players = true;
            } else {
                self.shop_items[i].countdown -= 1;
                if self.shop_items[i].countdown <= 0 {
                    self.shop_items[i].countdown = SOLD_CYCLES;
                    self.shop_items[i].amount -= 1;
                    self.decayed(self.shop_items[i].id);
                    update_players = true;
                    if self.shop_items[i].amount <= 0 {
                        self.shop_items.remove(i);
                        continue;
                    }
                }
            }
            i += 1;
        }
        update_players
    }

    /// `addPlayer` (Shop.java:52-60): false for a player already looking.
    pub fn add_player(&mut self, players: &mut Arena<Player>, p: PlayerId) -> bool {
        if self.players.contains(&p) {
            return false;
        }
        players.hold(p.0);
        self.players.push(p);
        true
    }

    pub fn remove_player(&mut self, players: &mut Arena<Player>, p: PlayerId) {
        if let Some(at) = self.players.iter().position(|x| *x == p) {
            self.players.remove(at);
            players.release(p.0);
        }
    }

    /// The players looking, in the order they opened it.
    pub fn players(&self) -> &[PlayerId] {
        &self.players
    }

    /// `restock` (Shop.java:72-100): each base item one towards its base amount, each item sold to the shop one
    /// down and gone at none, whose removal skips the item after it in the same pass.
    pub fn restock(&mut self) -> bool {
        let mut update_players = false;
        let mut i = 0;
        while i < self.shop_items.len() {
            let amount = self.shop_items[i].amount;
            if i < self.items.len() {
                if amount < self.items[i].amount {
                    self.shop_items[i].amount = amount + 1;
                    update_players = true;
                } else if amount > self.items[i].amount {
                    self.shop_items[i].amount = amount - 1;
                    self.decayed(self.shop_items[i].id);
                    update_players = true;
                }
            } else {
                self.shop_items[i].amount = amount - 1;
                self.decayed(self.shop_items[i].id);
                if amount - 1 <= 0 {
                    self.shop_items.remove(i);
                }
                update_players = true;
            }
            i += 1;
        }
        update_players
    }

    fn new_sale(&mut self, sale: Sale) -> usize {
        match self.sale_free.pop() {
            Some(at) => {
                self.sale_arena[at] = Some(sale);
                at
            }
            None => {
                self.sale_arena.push(Some(sale));
                self.sale_arena.len() - 1
            }
        }
    }

    fn sale(&mut self, at: usize) -> &mut Sale {
        self.sale_arena[at].as_mut().expect("a sale the shop remembers")
    }

    /// A sale out of `sales`: forgotten unless its item's queue still names it, which a forgotten sale's never does
    /// (it has none left).
    fn forget(&mut self, at: usize) {
        self.sale_arena[at] = None;
        self.sale_free.push(at);
    }

    /// `seller` sold `amount` of the item in save pass `pass`. The sale's number: `numbers`' next, or the number of
    /// the seller's sale of the item just before in the same pass, which this one adds to.
    pub fn sold(
        &mut self,
        players: &mut Arena<Player>,
        seller: PlayerId,
        id: i32,
        amount: i32,
        pass: i64,
        numbers: impl FnOnce() -> i64,
    ) -> i64 {
        let last = self.sales.last().copied().filter(|&at| {
            let s = self.sale(at);
            s.seller == Some(seller) && s.id == id && s.pass == pass
        });
        let last = match last {
            Some(at) => at,
            None => {
                players.hold(seller.0);
                let seller_id = players.get(seller.0).database_id();
                let at = self.new_sale(Sale {
                    seller: Some(seller),
                    seller_id,
                    id,
                    pass,
                    number: numbers(),
                    left: 0,
                    queued: false,
                });
                self.sales.push(at);
                at
            }
        };
        let s = self.sale(last);
        s.left += amount;
        let number = s.number;
        if s.left > 0 && !s.queued {
            s.queued = true;
            if self.held.get(&id).is_none() {
                self.held.put(id, VecDeque::new());
            }
            self.held.get_mut(&id).expect("just put").push_back(last);
        }
        number
    }

    /// `buyer` bought `amount` of the item. The purchase is taken from what the shop still holds of players' sales
    /// of the item, oldest first, each part told to `taken` (the seller's character, the sale's number, the amount);
    /// the rest of it is the shop's own stock. The seller of each sale it takes from that has not been saved since
    /// is handed to `link`: the buyer is saved with the players whose units it holds (docs/item-integrity.md §14.2),
    /// a deliberate deviation (design §2, D-handovers-saved-together). The item's other sellers are not: their units
    /// are still the shop's, which a crash takes with the shop. A sale is forgotten once the shop holds none of it
    /// and its seller has left or been saved. The cost is the sales the purchase takes from, not every sale the shop
    /// remembers.
    pub fn bought(
        &mut self,
        players: &mut Arena<Player>,
        buyer: PlayerId,
        id: i32,
        mut amount: i32,
        mut link: impl FnMut(PlayerId),
        mut taken: impl FnMut(i64, i64, i32),
    ) {
        while amount > 0 {
            let Some(at) = self.held.get(&id).and_then(|q| q.front().copied()) else { break };
            let s = self.sale_arena[at].as_mut().expect("a queued sale");
            let part = amount.min(s.left);
            s.left -= part;
            amount -= part;
            if !s.settled(players)
                && let Some(seller) = s.seller
                && seller != buyer
            {
                link(seller);
            }
            taken(s.seller_id, s.number, part);
            if s.left == 0 {
                s.queued = false;
                self.held.get_mut(&id).expect("the queue read").pop_front();
            }
        }
        // Of every sale's state only the last one's is read again before the next purchase (sold), so it is checked
        // here; the whole list only past its sweep size.
        if self.sales.len() > self.sweep_at {
            let sales = std::mem::take(&mut self.sales);
            for at in sales {
                let s = self.sale_arena[at].as_mut().expect("a listed sale");
                if s.settled(players) && s.left == 0 {
                    self.forget(at);
                } else {
                    self.sales.push(at);
                }
            }
            self.sweep_at = 64.max(self.sales.len() * 2);
        }
        while let Some(&at) = self.sales.last() {
            let s = self.sale_arena[at].as_mut().expect("a listed sale");
            if !(s.settled(players) && s.left == 0) {
                break;
            }
            self.sales.pop();
            self.forget(at);
        }
    }

    /// The shop let one of the item go at a restock: the oldest player's sale of it still held is one less.
    fn decayed(&mut self, id: i32) {
        let Some(at) = self.held.get(&id).and_then(|q| q.front().copied()) else { return };
        let s = self.sale_arena[at].as_mut().expect("a queued sale");
        s.left -= 1;
        if s.left == 0 {
            s.queued = false;
            self.held.get_mut(&id).expect("the queue read").pop_front();
        }
    }

    /// `addShopItem` (Shop.java:102-123): onto the first of the id, at most 65,535, else a new item. The viewers
    /// are shown the shop again.
    pub fn add_shop_item(&mut self, id: i32, amount: i32) {
        match self.shop_items.iter_mut().find(|s| s.id == id) {
            Some(s) => {
                let mut total = s.amount.wrapping_add(amount);
                if total > i32::from(i16::MAX) * 2 - 1 {
                    total = 0xffff;
                }
                s.amount = total;
            }
            None => self.shop_items.push(Stock { id, amount, countdown: SOLD_CYCLES }),
        }
    }

    /// `removeShopItem` (Shop.java:125-152): from every item of the id; a base item stays at none. The viewers are
    /// shown the shop again.
    pub fn remove_shop_item(&mut self, id: i32, amount: i32) {
        let base = self.get_stock_index(id).is_some();
        self.shop_items.retain_mut(|s| {
            if s.id != id {
                return true;
            }
            if s.amount.wrapping_sub(amount) <= 0 {
                if !base {
                    return false;
                }
                s.amount = 0;
            } else {
                s.amount -= amount;
            }
            true
        });
    }

    fn get_stock_index(&self, id: i32) -> Option<usize> {
        self.items.iter().position(|s| s.id == id)
    }

    /// `canHoldItem` (Shop.java:166-169): room for a new item unless it is stocked, under 65,535 of it.
    pub fn can_hold_item(&self, id: i32) -> bool {
        let stocked = self.shop_items.iter().any(|s| s.id == id);
        40 - self.shop_items.len() as i64 >= i64::from(!stocked)
            && self.get_item_count(id) < i32::from(i16::MAX) - i32::from(i16::MIN)
    }

    /// `calcItemBuyPrice` (Shop.java:205-216): the buy modifier plus the stock's offset, at least 10, of the default
    /// price in hundredths.
    pub fn calc_item_buy_price(&self, id: i32, default_price: i32, total_bought: i32, retro: bool) -> i32 {
        self.buy_price(self.pricing(id), default_price, total_bought, retro)
    }

    pub fn pricing(&self, id: i32) -> Pricing {
        let mut buy_base = 0;
        let mut sell_base = 1;
        for s in self.items.iter() {
            if s.id == id {
                buy_base = s.amount;
                sell_base = s.amount.wrapping_add(1);
            }
        }
        Pricing { count: self.get_item_count(id), buy_base, sell_base, stock: self.get_stock(id) }
    }

    /// [`Shop::calc_item_buy_price`] at `pr`.
    pub fn buy_price(&self, pr: Pricing, default_price: i32, total_bought: i32, retro: bool) -> i32 {
        self.price_reads.set(self.price_reads.get() + 1);
        let offset = if retro {
            pr.stock.wrapping_sub(pr.count).clamp(-127, 127)
        } else {
            self.price_modifier
                .wrapping_mul(pr.buy_base.wrapping_sub(pr.count.wrapping_sub(total_bought)))
                .clamp(-100, 100)
        };
        let price_mod = (self.buy_modifier.wrapping_add(offset)).max(10);
        price_mod.wrapping_mul(default_price) / 100
    }

    /// How many units from the `total_bought`-th, at most `limit`, cost what that one does under
    /// [`Shop::buy_price`]: the price moves only while the stock offset is inside its clamp, and the retro offset
    /// not at all.
    pub fn buy_run(&self, pr: Pricing, total_bought: i32, retro: bool, limit: i32) -> i32 {
        if retro {
            return limit;
        }
        let m = i64::from(self.price_modifier);
        run(m * i64::from(pr.buy_base.wrapping_sub(pr.count)), m, total_bought, limit)
    }

    /// [`Shop::buy_run`] for [`Shop::sell_price`], from the `total_removed`-th unit.
    pub fn sell_run(&self, pr: Pricing, total_removed: i32, retro: bool, limit: i32) -> i32 {
        if retro {
            return limit;
        }
        let m = i64::from(self.price_modifier);
        run(m * i64::from(pr.sell_base.wrapping_sub(pr.count)), -m, total_removed, limit)
    }

    /// `calcItemSellPrice` (Shop.java:252-263).
    pub fn calc_item_sell_price(&self, id: i32, default_price: i32, total_removed: i32, retro: bool) -> i32 {
        self.sell_price(self.pricing(id), default_price, total_removed, retro)
    }

    /// [`Shop::calc_item_sell_price`] at `pr`.
    pub fn sell_price(&self, pr: Pricing, default_price: i32, total_removed: i32, retro: bool) -> i32 {
        self.price_reads.set(self.price_reads.get() + 1);
        let offset = if retro {
            pr.stock.wrapping_sub(pr.count).clamp(-127, 127)
        } else {
            self.price_modifier
                .wrapping_mul(pr.sell_base.wrapping_sub(pr.count.wrapping_add(total_removed)))
                .clamp(-100, 100)
        };
        let price_mod = (self.sell_modifier.wrapping_add(offset)).max(10);
        price_mod.wrapping_mul(default_price) / 100
    }

    /// `shouldStock` (Shop.java:265-276): anything in a general store, else only its base items.
    pub fn should_stock(&self, id: i32) -> bool {
        self.general || self.get_stock_index(id).is_some()
    }

    pub fn get_shop_item(&self, index: usize) -> &Stock {
        &self.shop_items[index]
    }

    /// `getItemCount` (Shop.java:282-294).
    pub fn get_item_count(&self, id: i32) -> i32 {
        self.stock_reads.set(self.stock_reads.get() + 1);
        self.shop_items.iter().filter(|s| s.id == id).fold(0i32, |c, s| c.wrapping_add(s.amount))
    }

    pub fn get_shop_size(&self) -> usize {
        self.shop_items.len()
    }

    /// `getRetroStockOffset` (Shop.java:348-352): the shortfall from the base amount within ±127.
    pub fn get_retro_stock_offset(&self, id: i32) -> i32 {
        self.get_stock(id).wrapping_sub(self.get_item_count(id)).clamp(-127, 127)
    }

    /// `getStock` (Shop.java:355-362): the base amount, 0 for an item the shop does not keep.
    pub fn get_stock(&self, id: i32) -> i32 {
        self.items.iter().find(|s| s.id == id).map_or(0, |s| s.amount)
    }

    /// `getFilteredSize` (Shop.java:364-370): the items up to an id, or all of them for -1 and below.
    pub fn get_filtered_size(&self, max_id: i32) -> usize {
        if max_id <= -1 {
            return self.shop_items.len();
        }
        self.shop_items.iter().filter(|s| s.id <= max_id).count()
    }
}

/// For the offset `a + b * u` clamped to -100..100: how many units from `i`, at least 1 and at most `limit`, its
/// clamped value holds. One where the int expression the prices use could overflow is a run of 1.
fn run(a: i64, b: i64, i: i32, limit: i32) -> i32 {
    let first = a + b * i64::from(i);
    let last = a + b * (i64::from(i) + i64::from(limit) - 1);
    if first.min(last) < i64::from(i32::MIN) || first.max(last) > i64::from(i32::MAX) {
        return 1;
    }
    let end = if b == 0 || first >= 100 && b > 0 || first <= -100 && b < 0 {
        return limit;
    } else if first <= -100 {
        floor_div(-100 - a, b) + 1
    } else if first >= 100 {
        floor_div(100 - a, b) + 1
    } else {
        return 1;
    };
    (end - i64::from(i)).min(i64::from(limit)).max(1) as i32
}

/// `Math.floorDiv`.
fn floor_div(x: i64, y: i64) -> i64 {
    let q = x / y;
    if (x % y != 0) && ((x < 0) != (y < 0)) { q - 1 } else { q }
}

/// A shop's `ShopRestockEvent`.
struct Restock {
    shop: usize,
}

impl Body for Restock {
    fn run(&mut self, _id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        world.shop_restock(self.shop)
    }
}

impl GameWorld {
    /// A shop plugin's shop as `PluginHandler.initPlugins` loads it (PluginHandler.java:108-113): into the world's
    /// list, and its `ShopRestockEvent`, a `DelayedEvent` of the shop's respawn rate in milliseconds, rounded up to
    /// ticks, that restocks it every time it runs. The shop's place in the list.
    pub fn register_shop(&mut self, shop: Shop) -> usize {
        let at = self.shops.len();
        let on_cycle = shop.on_cycle();
        let rate = shop.respawn_rate;
        self.shops.push(shop);
        if on_cycle {
            // A deliberate deviation (design §2, U243): no event; the world's shop cycle restocks it.
            self.cycled_shops.push(at);
            return at;
        }
        let ticks = i64::from((f64::from(rate) / f64::from(self.game_tick)).ceil() as i32);
        self.add_event(GameEvent::new(
            None,
            "Shop Restock Event",
            Dedup::AllowMultiple,
            ticks,
            Box::new(Restock { shop: at }),
        ));
        at
    }

    /// Jagex's world-wide shop cycle, a deliberate deviation (design §2, U243): on every [`CYCLE_TICKS`]th tick that
    /// runs, each shop on it takes that cycle, after the players' own actions, so a purchase in the tick is seen by
    /// the cycle that follows it in the same tick. A tick the live driver skips is not counted, so no cycle is lost:
    /// each later one comes as many ticks later. A world that never skips, as in lockstep, takes cycle tick /
    /// [`CYCLE_TICKS`] on every tick a whole number of them.
    pub fn shop_cycle(&mut self) -> Result<(), Fault> {
        let ran = self.ticks_run();
        if ran % CYCLE_TICKS != 0 {
            return Ok(());
        }
        let n = ran / CYCLE_TICKS;
        for i in 0..self.cycled_shops.len() {
            let shop = self.cycled_shops[i];
            if self.shops[shop].cycle(n) {
                self.shop_update_players(shop)?;
            }
        }
        Ok(())
    }

    /// `Shop.restock` of the shop at `shop`, its viewers shown it again on a change.
    pub fn shop_restock(&mut self, shop: usize) -> Result<(), Fault> {
        if self.shops[shop].restock() {
            self.shop_update_players(shop)?;
        }
        Ok(())
    }

    /// `Shop.addShopItem` of the shop at `shop`.
    pub fn shop_add_item(&mut self, shop: usize, id: i32, amount: i32) -> Result<(), Fault> {
        self.shops[shop].add_shop_item(id, amount);
        self.shop_update_players(shop)
    }

    /// `Shop.removeShopItem` of the shop at `shop`.
    pub fn shop_remove_item(&mut self, shop: usize, id: i32, amount: i32) -> Result<(), Fault> {
        self.shops[shop].remove_shop_item(id, amount);
        self.shop_update_players(shop)
    }

    /// `Shop.updatePlayers`: each player looking, as the list stood, is shown the whole screen again
    /// (`ActionSender.showShop`), which the protocol writes.
    pub fn shop_update_players(&mut self, shop: usize) -> Result<(), Fault> {
        let viewers = self.shops[shop].players().to_vec();
        for p in viewers {
            self.show_shop(p, shop)?;
        }
        Ok(())
    }

    /// `ActionSender.showShop`.
    pub fn show_shop(&mut self, p: PlayerId, shop: usize) -> Result<(), Fault> {
        crate::player::shops::show(self, p, shop)
    }
}
