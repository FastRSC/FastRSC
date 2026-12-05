package fastrsc.server.model;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;

/**
 * A shop as upstream's {@code Shop} (model/Shop.java) keeps it: its base stock and rates, the stock as it
 * stands (the base items first, in their order, then anything sold to it), and the players looking at it,
 * each shown the whole screen again on any change. Content makes one per shop plugin and registers it
 * with the world, which restocks it on its own event.
 */
public final class Shop {

    /** One stocked item: its catalog id and how many the shop holds. */
    public static final class Stock {
        public final int id;
        public int amount;
        /** On Jagex's cycle, an item sold to the shop: the cycles left until one of it goes. */
        int countdown;

        public Stock(int id, int amount) {
            this.id = id;
            this.amount = amount;
        }
    }

    /** The ticks of Jagex's world-wide shop cycle. */
    public static final int CYCLE_TICKS = 10;
    /** The cycles between two of an item sold to a shop going, from its sale: the 2001 config's 1000 at raw / 50. */
    public static final int SOLD_CYCLES = 20;

    /** What the screen shows a player: {@code ActionSender.showShop}, set by the server. */
    public interface Screen {
        void show(fastrsc.server.model.player.Player p, Shop shop);
    }

    public final boolean general;
    public final int respawnRate;
    public final int buyModifier;
    public final int sellModifier;
    public final int priceModifier;
    /** The base stock, never changed. */
    private final Stock[] items;
    private final List<Stock> shopItems = new ArrayList<>();
    private final List<fastrsc.server.model.player.Player> players = new ArrayList<>();
    public String area = "-null-";
    public int[] ownerIds;
    /** How a viewer is shown the shop; set as the first player opens it, before anyone is looking. */
    public Screen screen;
    /**
     * Each base item's period in shop cycles, in the base stock's order, when the shop restocks on Jagex's cycle
     * ({@link #cycle}) and not on upstream's event of {@link #respawnRate}; null for upstream's.
     */
    private int[] cycles;

    /** {@code Shop(general, respawnRate, buy, sell, price, items...)} (Shop.java:25-35): the stock copied. */
    public Shop(boolean general, int respawnRate, int buyModifier, int sellModifier, int priceModifier, Stock... items) {
        this.general = general;
        this.respawnRate = respawnRate;
        this.buyModifier = buyModifier;
        this.sellModifier = sellModifier;
        this.priceModifier = priceModifier;
        this.items = items;
        for (Stock s : items) {
            shopItems.add(new Stock(s.id, s.amount));
        }
    }

    /** {@code Shop(oldShop, name, ids...)} (Shop.java:37-50): another area's shop on the same base stock and rates. */
    public Shop(Shop old, String area, int... ownerIds) {
        this(old.general, old.respawnRate, old.buyModifier, old.sellModifier, old.priceModifier, old.items);
        this.area = area;
        this.ownerIds = ownerIds;
        this.cycles = old.cycles;
    }

    /**
     * Puts the shop on Jagex's cycle, a deliberate deviation (design §2, U243): each base item's period in shop cycles,
     * in the base stock's order, each at least 1.
     */
    public void onCycle(int... cycles) {
        if (cycles.length != items.length) {
            throw new IllegalArgumentException(cycles.length + " periods for " + items.length + " base items");
        }
        for (int c : cycles) {
            if (c < 1) {
                throw new IllegalArgumentException("a period of " + c + " cycles");
            }
        }
        this.cycles = cycles.clone();
    }

    /** Whether the shop restocks on Jagex's cycle rather than on upstream's event. */
    public boolean onCycle() {
        return cycles != null;
    }

    /** The base item at {@code index}'s period in shop cycles; 0 off Jagex's cycle. */
    public int cycles(int index) {
        return cycles == null ? 0 : cycles[index];
    }

    /**
     * Shop cycle {@code n} of Jagex's, a deliberate deviation (design §2, U243), where upstream moves every item one on
     * the shop's own event (Shop.java:72-100, ShopRestockEvent.java:11-14). A base item steps one towards its base
     * amount on every cycle its period divides, whatever was bought or sold since, so a purchase does not start its
     * wait again; an item sold to the shop loses one each time its own count of {@link #SOLD_CYCLES}, started at its
     * first sale, runs out, and leaves at none, the next item still counted in the same cycle.
     */
    public void cycle(long n) {
        boolean updatePlayers = false;
        for (int i = 0; i < shopItems.size(); i++) {
            Stock s = shopItems.get(i);
            if (i < items.length) {
                if (n % cycles[i] != 0 || s.amount == items[i].amount) {
                    continue;
                }
                if (s.amount < items[i].amount) {
                    s.amount++;
                } else {
                    s.amount--;
                    decayed(s.id);
                }
                updatePlayers = true;
            } else if (--s.countdown <= 0) {
                s.countdown = SOLD_CYCLES;
                s.amount--;
                decayed(s.id);
                if (s.amount <= 0) {
                    shopItems.remove(i--);
                }
                updatePlayers = true;
            }
        }
        if (updatePlayers) {
            updatePlayers();
        }
    }

    /** {@code addPlayer} (Shop.java:52-60): false for a player already looking. */
    public boolean addPlayer(fastrsc.server.model.player.Player p) {
        if (players.contains(p)) {
            return false;
        }
        return players.add(p);
    }

    public void removePlayer(fastrsc.server.model.player.Player p) {
        players.remove(p);
    }

    /**
     * {@code restock} (Shop.java:72-100): each base item one towards its base amount, each item sold to the
     * shop one down and gone at none, whose removal skips the item after it in the same pass.
     */
    public void restock() {
        boolean updatePlayers = false;
        for (int i = 0; i < shopItems.size(); i++) {
            Stock shopItem = shopItems.get(i);
            int amount = shopItem.amount;
            if (i - (items.length - 1) <= 0) {
                if (amount < items[i].amount) {
                    shopItem.amount = ++amount;
                    updatePlayers = true;
                } else if (amount > items[i].amount) {
                    shopItem.amount = --amount;
                    decayed(shopItem.id);
                    updatePlayers = true;
                }
            } else {
                shopItem.amount = --amount;
                decayed(shopItem.id);
                if (amount <= 0) {
                    shopItems.remove(i);
                }
                updatePlayers = true;
            }
        }
        if (updatePlayers) {
            updatePlayers();
        }
    }

    /**
     * A player's sale to the shop: who, of what, in which save pass, its number in the world's audit log, and how much
     * of it the shop still holds.
     */
    private static final class Sale {
        /** Null once it has left or been saved since. */
        fastrsc.server.model.player.Player seller;
        final long sellerId;
        final int id;
        final long pass;
        final long number;
        int left;
        /** In its item's {@link #held}: some of it left. */
        boolean queued;

        Sale(fastrsc.server.model.player.Player seller, int id, long pass, long number) {
            this.seller = seller;
            this.sellerId = seller.databaseId;
            this.id = id;
            this.pass = pass;
            this.number = number;
        }

        /** The seller saved without it since, or gone with its final save answered: a departing seller still links. */
        boolean settled() {
            if (seller != null && (seller.removed && !seller.departing || seller.committedPass >= pass)) {
                seller = null;
            }
            return seller == null;
        }
    }

    /** What a purchase took of a sale by the character {@code seller}. */
    public interface Taken {
        void of(long seller, long number, int amount);
    }

    /**
     * The sales whose seller has not been saved since, or of which the shop still holds some, in the order they were
     * made: a list a purchase walked whole. A purchase reads only {@link #held} now; this list keeps
     * the last sale, which the next may add to, and is swept of the forgotten ones as the walk swept it, at purchases.
     */
    private final List<Sale> sales = new ArrayList<>();

    /** By item, its sales the shop still holds some of, oldest first: the list's, filtered. */
    private final java.util.Map<Integer, java.util.ArrayDeque<Sale>> held = new java.util.HashMap<>();

    /** The list's size past which a purchase sweeps it whole. */
    private int sweepAt = 64;

    /**
     * {@code seller} sold {@code amount} of the item in save pass {@code pass}. The sale's number: {@code numbers}' next,
     * or the number of the seller's sale of the item just before in the same pass, which this one adds to.
     */
    public long sold(fastrsc.server.model.player.Player seller, int id, int amount, long pass, java.util.function.LongSupplier numbers) {
        Sale last = sales.isEmpty() ? null : sales.getLast();
        if (last == null || last.seller != seller || last.id != id || last.pass != pass) {
            last = new Sale(seller, id, pass, numbers.getAsLong());
            sales.add(last);
        }
        last.left += amount;
        if (last.left > 0 && !last.queued) {
            last.queued = true;
            held.computeIfAbsent(id, k -> new java.util.ArrayDeque<>()).add(last);
        }
        return last.number;
    }

    /**
     * {@code buyer} bought {@code amount} of the item. The purchase is taken from what the shop still holds of players'
     * sales of the item, oldest first, each part told to {@code taken}; the rest of it is the shop's own stock. The seller
     * of each sale it takes from that has not been saved since is handed to {@code link}: the buyer is saved with the
     * players whose units it holds (docs/item-integrity.md §14.2),
     * a deliberate deviation (design §2, D-handovers-saved-together). The item's other sellers are not: their units are
     * still the shop's, which a crash takes with the shop. A sale is forgotten once the shop holds none of it and its
     * seller has left or been saved. The cost is the sales the purchase takes from, not every sale the shop remembers.
     */
    public void bought(fastrsc.server.model.player.Player buyer, int id, int amount,
            java.util.function.Consumer<fastrsc.server.model.player.Player> link, Taken taken) {
        java.util.ArrayDeque<Sale> q = held.get(id);
        while (amount > 0 && q != null && !q.isEmpty()) {
            Sale s = q.peekFirst();
            int part = Math.min(amount, s.left);
            s.left -= part;
            amount -= part;
            if (!s.settled() && s.seller != buyer) {
                link.accept(s.seller);
            }
            taken.of(s.sellerId, s.number, part);
            if (s.left == 0) {
                q.pollFirst();
                s.queued = false;
            }
        }
        // The walk checked every sale, which a seller saved since leaves for good, and dropped the forgotten: of that only
        // the last sale's state is read again before the next purchase (sold), so it is checked as the walk would.
        if (sales.size() > sweepAt) {
            sales.removeIf(s -> s.settled() && s.left == 0);
            sweepAt = Math.max(64, sales.size() * 2);
        }
        while (!sales.isEmpty() && sales.getLast().settled() && sales.getLast().left == 0) {
            sales.removeLast();
        }
    }

    /** The shop let one of the item go at a restock: the oldest player's sale of it still held is one less. */
    void decayed(int id) {
        java.util.ArrayDeque<Sale> q = held.get(id);
        if (q != null && !q.isEmpty()) {
            Sale s = q.peekFirst();
            s.left--;
            if (s.left == 0) {
                q.pollFirst();
                s.queued = false;
            }
        }
    }

    /** {@code addShopItem} (Shop.java:102-123): onto the first of the id, at most 65,535, else a new item. */
    public void addShopItem(int id, int amount) {
        boolean has = false;
        for (Stock s : shopItems) {
            if (s.id == id) {
                int total = s.amount + amount;
                if (total > Short.MAX_VALUE * 2 - 1) {
                    total = 0xffff;
                }
                s.amount = total;
                has = true;
                break;
            }
        }
        if (!has) {
            Stock s = new Stock(id, amount);
            s.countdown = SOLD_CYCLES;
            shopItems.add(s);
        }
        updatePlayers();
    }

    /** {@code removeShopItem} (Shop.java:125-152): from every item of the id; a base item stays at none. */
    public void removeShopItem(int id, int amount) {
        Iterator<Stock> it = shopItems.iterator();
        while (it.hasNext()) {
            Stock s = it.next();
            if (s.id == id) {
                if (s.amount - amount <= 0) {
                    if (getStockIndex(id) == -1) {
                        it.remove();
                    } else {
                        s.amount = 0;
                    }
                } else {
                    s.amount -= amount;
                }
            }
        }
        updatePlayers();
    }

    private int getStockIndex(int id) {
        for (int i = 0; i < items.length; i++) {
            if (items[i].id == id) {
                return i;
            }
        }
        return -1;
    }

    private void updatePlayers() {
        for (fastrsc.server.model.player.Player p : new ArrayList<>(players)) {
            screen.show(p, this);
        }
    }

    /** {@code canHoldItem} (Shop.java:166-169): room for a new item unless it is stocked, under 65,535 of it. */
    public boolean canHoldItem(int id) {
        boolean stocked = false;
        for (Stock s : shopItems) {
            if (s.id == id) {
                stocked = true;
                break;
            }
        }
        return (40 - shopItems.size()) >= (stocked ? 0 : 1) && getItemCount(id) < (Short.MAX_VALUE - Short.MIN_VALUE);
    }

    /**
     * {@code calcItemBuyPrice} (Shop.java:205-216): the buy modifier plus the stock's offset, at least 10, of
     * the default price in hundredths.
     */
    public int calcItemBuyPrice(int id, int defaultPrice, int totalBought, boolean retro) {
        return buyPrice(pricing(id), defaultPrice, totalBought, retro);
    }

    /**
     * What one item's prices read of the shop: its count, the base amounts {@code getStockBuyOffset} and
     * {@code getStockOffset} take, each the last base item of the id's (Shop.java:332-346, :316-330), and
     * {@code getStock}'s, the first (Shop.java:355-362). A run of prices with no stock change between them reads it
     * once.
     */
    public record Pricing(int count, int buyBase, int sellBase, int stock) {}

    public Pricing pricing(int id) {
        int buyBase = 0;
        int sellBase = 1;
        for (Stock s : items) {
            if (s.id == id) {
                buyBase = s.amount;
                sellBase = s.amount + 1;
            }
        }
        return new Pricing(getItemCount(id), buyBase, sellBase, getStock(id));
    }

    /** {@link #calcItemBuyPrice} at {@code pr}. */
    public int buyPrice(Pricing pr, int defaultPrice, int totalBought, boolean retro) {
        priceReads++;
        int offset = retro
                ? Math.max(-127, Math.min(127, pr.stock - pr.count))
                : Math.max(-100, Math.min(100, priceModifier * (pr.buyBase - (pr.count - totalBought))));
        int priceMod = buyModifier + offset;
        if (priceMod < 10) {
            priceMod = 10;
        }
        return (priceMod * defaultPrice) / 100;
    }

    /** How often a price has been worked out ({@link #buyPrice}, {@link #sellPrice}); for the tests. */
    public long priceReads;

    /**
     * How many units from the {@code totalBought}-th, at most {@code limit}, cost what that one does under
     * {@link #buyPrice}: the price moves only while the stock offset is inside its clamp, and the retro offset not at
     * all.
     */
    public int buyRun(Pricing pr, int totalBought, boolean retro, int limit) {
        return retro ? limit : run((long) priceModifier * (pr.buyBase - pr.count), priceModifier, totalBought, limit);
    }

    /** {@link #buyRun} for {@link #sellPrice}, from the {@code totalRemoved}-th unit. */
    public int sellRun(Pricing pr, int totalRemoved, boolean retro, int limit) {
        return retro ? limit : run((long) priceModifier * (pr.sellBase - pr.count), -(long) priceModifier, totalRemoved, limit);
    }

    /**
     * For the offset {@code a + b * u} clamped to -100..100: how many units from {@code i}, at least 1 and at most
     * {@code limit}, its clamped value holds. One where the int expression the prices use could overflow is a run of 1.
     */
    static int run(long a, long b, int i, int limit) {
        long first = a + b * i;
        long last = a + b * ((long) i + limit - 1);
        if (Math.min(first, last) < Integer.MIN_VALUE || Math.max(first, last) > Integer.MAX_VALUE) {
            return 1;
        }
        long end;
        if (b == 0 || first >= 100 && b > 0 || first <= -100 && b < 0) {
            return limit;
        } else if (first <= -100) {
            end = Math.floorDiv(-100 - a, b) + 1;
        } else if (first >= 100) {
            end = Math.floorDiv(100 - a, b) + 1;
        } else {
            return 1;
        }
        return (int) Math.max(1, Math.min(limit, end - i));
    }

    /** {@code calcItemSellPrice} (Shop.java:252-263). */
    public int calcItemSellPrice(int id, int defaultPrice, int totalRemoved, boolean retro) {
        return sellPrice(pricing(id), defaultPrice, totalRemoved, retro);
    }

    /** {@link #calcItemSellPrice} at {@code pr}. */
    public int sellPrice(Pricing pr, int defaultPrice, int totalRemoved, boolean retro) {
        priceReads++;
        int offset = retro
                ? Math.max(-127, Math.min(127, pr.stock - pr.count))
                : Math.max(-100, Math.min(100, priceModifier * (pr.sellBase - (pr.count + totalRemoved))));
        int priceMod = sellModifier + offset;
        if (priceMod < 10) {
            priceMod = 10;
        }
        return (priceMod * defaultPrice) / 100;
    }

    /** {@code shouldStock} (Shop.java:265-276): anything in a general store, else only its base items. */
    public boolean shouldStock(int id) {
        return general || getStockIndex(id) != -1;
    }

    public Stock getShopItem(int index) {
        return shopItems.get(index);
    }

    /** How often the stock has been counted ({@link #getItemCount}); for the tests. */
    public long stockReads;

    /** {@code getItemCount} (Shop.java:282-294). */
    public int getItemCount(int id) {
        stockReads++;
        int count = 0;
        for (Stock s : shopItems) {
            if (s.id == id) {
                count += s.amount;
            }
        }
        return count;
    }

    public int getShopSize() {
        return shopItems.size();
    }

    /** {@code getRetroStockOffset} (Shop.java:348-352): the shortfall from the base amount within ±127. */
    public int getRetroStockOffset(int id) {
        return Math.max(-127, Math.min(127, getStock(id) - getItemCount(id)));
    }

    /** {@code getStock} (Shop.java:355-362): the base amount, 0 for an item the shop does not keep. */
    public int getStock(int id) {
        for (Stock s : items) {
            if (s.id == id) {
                return s.amount;
            }
        }
        return 0;
    }

    /** {@code getFilteredSize} (Shop.java:364-370): the items up to an id, or all of them for -1 and below. */
    public int getFilteredSize(int maxId) {
        if (maxId <= -1) {
            return shopItems.size();
        }
        int n = 0;
        for (Stock s : shopItems) {
            if (s.id <= maxId) {
                n++;
            }
        }
        return n;
    }
}
