package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;

/**
 * A shop resale's saves against a crash at every point (docs/item-integrity.md §14): a buyer is linked to the players
 * whose sales its purchase takes from and who have not been saved since, and linked players are saved together at the
 * next pass, a deliberate deviation (design §2, D-handovers-saved-together).
 *
 * <p>Each case is a short script of sales, purchases, a restock's decay and a logout, a save pass after each step. Every
 * pass is either lost whole (an outage: nothing commits, the links wait) or commits; when it commits, any subset of the
 * players in the world has its autosave due. Every such run is crashed after every step and every pass, each character
 * then as its last commit left it, and checked:
 * <ul>
 *   <li>never both: the item's units are a fungible stock, so the stored state must be what some history of which units
 *       the shop let go and sold gives, where every unit a stored purchase holds is the shop's own or came of a sale
 *       its seller is stored as having made;
 *   <li>never neither: a sale a purchase took from (its hand-over) whose seller was first saved with it after the
 *       purchase has the purchase stored too. A sale saved before the purchase was the shop's stock when the purchase
 *       was made, which a crash takes with the world's shops (§11).
 * </ul>
 */
class ShopResaleCrashTest {

    private static final int ITEM = 11;

    private sealed interface Step permits Sell, Buy, Decay, LogOut {}

    private record Sell(int who, int amount) implements Step {}

    private record Buy(int who, int amount) implements Step {}

    /** The shop lets one of the item go at a restock, its stock above its base. */
    private record Decay() implements Step {}

    private record LogOut(int who) implements Step {}

    /** A case: its players, the shop's own stock of the item at the start, its steps. */
    private record Case(String name, int players, int own, List<Step> steps) {}

    private static final List<Case> CASES = List.of(
            new Case("two sellers, one taken from", 3, 0, List.of(new Sell(0, 1), new Sell(1, 1), new Buy(2, 1))),
            new Case("two sellers, the second sale bought after the first", 3, 0,
                    List.of(new Sell(0, 1), new Sell(1, 1), new Buy(2, 1), new Buy(2, 1))),
            new Case("a partial take", 3, 0, List.of(new Sell(0, 3), new Sell(1, 1), new Buy(2, 2), new Buy(2, 2))),
            new Case("a purchase past the sales, from the shop's own", 3, 1, List.of(new Sell(0, 1), new Buy(2, 2))),
            new Case("restock decay between the sale and the buy", 3, 0,
                    List.of(new Sell(0, 1), new Sell(1, 1), new Decay(), new Buy(2, 1))),
            new Case("restock decay above the shop's own stock", 3, 1, List.of(new Sell(0, 1), new Decay(), new Buy(2, 1))),
            new Case("the seller logged out", 2, 0, List.of(new Sell(0, 1), new LogOut(0), new Buy(1, 1))),
            new Case("the seller taken from logged out, the other in the world", 3, 0,
                    List.of(new Sell(0, 1), new Sell(1, 1), new LogOut(0), new Buy(2, 1))),
            new Case("the buyer a seller too, after another", 3, 0, List.of(new Sell(0, 1), new Sell(2, 1), new Buy(2, 2))),
            new Case("the buyer a seller too, before another", 3, 0, List.of(new Sell(2, 1), new Sell(0, 1), new Buy(2, 1))),
            new Case("the buyer a seller too, buying another's", 3, 0,
                    List.of(new Sell(2, 1), new Sell(0, 1), new Buy(2, 1), new Buy(1, 1))));

    @Test
    void every_crash_stores_each_unit_once() {
        for (Case c : CASES) {
            int passes = c.steps.size();
            // Per pass: lost (0) or committing with autosave subset s (1 + s).
            int choices = 1 + (1 << c.players);
            int[] at = new int[passes];
            long runs = 0;
            long crashes = 0;
            while (true) {
                crashes += run(c, at);
                runs++;
                int k = 0;
                while (k < passes && ++at[k] == choices) {
                    at[k++] = 0;
                }
                if (k == passes) {
                    break;
                }
            }
            assertTrue(crashes > runs, c.name);
        }
    }

    /** A sale as the run made it. */
    private static final class Sale {
        int seller;
        int amount;
        int ownIndex;
        long number;
        long pass;
        /** The step a commit first held it at; -1 for none yet. */
        int firstCommit = -1;
    }

    /** A purchase as the run made it, and what it took of each sale. */
    private static final class Purchase {
        int buyer;
        int amount;
        int ownIndex;
        int step;
        final List<int[]> taken = new ArrayList<>();
    }

    /** Runs the case under one set of pass choices, crashing after every step and pass; how many crashes it checked. */
    private static int run(Case c, int[] choice) {
        Shop shop = new Shop(true, 15000, 130, 40, 3, new Shop.Stock(ITEM, c.own));
        List<Player> players = new ArrayList<>();
        for (int i = 0; i < c.players; i++) {
            Player p = new Player("p" + i, i + 1, 18, 0);
            p.databaseId = 100 + i;
            p.index = i;
            players.add(p);
        }
        int[] done = new int[c.players];
        int[] stored = new int[c.players];
        boolean[] finalPending = new boolean[c.players];
        int[] group = new int[c.players];
        boolean[] linked = new boolean[c.players];
        for (int i = 0; i < c.players; i++) {
            group[i] = i;
        }
        List<Sale> sales = new ArrayList<>();
        List<Purchase> purchases = new ArrayList<>();
        // The timeline the checks replay: sale index, -1 - purchase index, or DECAY.
        List<Integer> timeline = new ArrayList<>();
        long savePass = 0;
        long[] numbers = {0};
        int stock = c.own;
        int crashes = 0;
        int step = 0;
        for (int s = 0; s < c.steps.size(); s++) {
            Step st = c.steps.get(s);
            switch (st) {
                case Sell(int who, int amount) -> {
                    Sale sale = new Sale();
                    sale.seller = who;
                    sale.amount = amount;
                    sale.ownIndex = done[who]++;
                    sale.pass = savePass;
                    sale.number = shop.sold(players.get(who), ITEM, amount, savePass, () -> ++numbers[0]);
                    sales.add(sale);
                    timeline.add(sales.size() - 1);
                    stock += amount;
                }
                case Buy(int who, int amount) -> {
                    assertTrue(amount <= stock, c.name);
                    Purchase b = new Purchase();
                    b.buyer = who;
                    b.amount = amount;
                    b.ownIndex = done[who]++;
                    b.step = step;
                    Set<Integer> links = new TreeSet<>();
                    shop.bought(players.get(who), ITEM, amount, seller -> links.add(seller.index), (sellerId, number, part) -> {
                        int x = -1;
                        for (int i = 0; i < sales.size(); i++) {
                            if (sales.get(i).number == number) {
                                x = i;
                            }
                        }
                        b.taken.add(new int[] {x, part});
                    });
                    // The links are the unsettled sellers of the sales it took from, the buyer apart.
                    Set<Integer> expected = new TreeSet<>();
                    for (int[] t : b.taken) {
                        Player seller = players.get(sales.get(t[0]).seller);
                        boolean settled = seller.removed && !seller.departing || seller.committedPass >= sales.get(t[0]).pass;
                        if (!settled && seller.index != who) {
                            expected.add(seller.index);
                        }
                    }
                    assertEquals(expected, links, c.name);
                    for (int l : links) {
                        union(group, who, l);
                        linked[who] = true;
                        linked[l] = true;
                    }
                    purchases.add(b);
                    timeline.add(-1 - (purchases.size() - 1));
                    stock -= amount;
                }
                case Decay() -> {
                    assertTrue(stock > c.own, c.name);
                    shop.decayed(ITEM);
                    timeline.add(DECAY);
                    stock--;
                }
                case LogOut(int who) -> {
                    players.get(who).removed = true;
                    players.get(who).departing = true;
                    finalPending[who] = true;
                }
            }
            step++;
            check(c, sales, purchases, timeline, stored, step);
            crashes++;
            // The pass after the step.
            long pass = savePass++;
            int ch = choice[s];
            if (ch > 0) {
                int autosaves = ch - 1;
                boolean[] saving = new boolean[c.players];
                for (int i = 0; i < c.players; i++) {
                    saving[i] = finalPending[i] || linked[i] || (autosaves >> i & 1) == 1 && !players.get(i).removed;
                }
                boolean[] rootSaving = new boolean[c.players];
                for (int i = 0; i < c.players; i++) {
                    if (saving[i]) {
                        rootSaving[find(group, i)] = true;
                    }
                }
                boolean[] saved = new boolean[c.players];
                for (int i = 0; i < c.players; i++) {
                    saved[i] = rootSaving[find(group, i)];
                }
                for (int i = 0; i < c.players; i++) {
                    if (!saved[i]) {
                        continue;
                    }
                    stored[i] = done[i];
                    Player p = players.get(i);
                    p.committedPass = Math.max(p.committedPass, pass);
                    if (finalPending[i]) {
                        finalPending[i] = false;
                        p.departing = false;
                    }
                    for (Sale sale : sales) {
                        if (sale.seller == i && sale.ownIndex < stored[i] && sale.firstCommit < 0) {
                            sale.firstCommit = step;
                        }
                    }
                    linked[i] = false;
                }
                for (int i = 0; i < c.players; i++) {
                    if (saved[i]) {
                        group[i] = i;
                    }
                }
            }
            step++;
            check(c, sales, purchases, timeline, stored, step);
            crashes++;
        }
        return crashes;
    }

    private static final int DECAY = Integer.MIN_VALUE;

    /** The checks of a crash now: each character as its last commit left it. */
    private static void check(Case c, List<Sale> sales, List<Purchase> purchases, List<Integer> timeline, int[] stored, int step) {
        boolean[] saleStored = new boolean[sales.size()];
        for (int i = 0; i < sales.size(); i++) {
            saleStored[i] = sales.get(i).ownIndex < stored[sales.get(i).seller];
        }
        boolean[] buyStored = new boolean[purchases.size()];
        for (int i = 0; i < purchases.size(); i++) {
            buyStored[i] = purchases.get(i).ownIndex < stored[purchases.get(i).buyer];
        }
        int[] counts = new int[1 + sales.size()];
        counts[0] = c.own;
        if (!someHistory(timeline, 0, counts, sales, purchases, saleStored, buyStored)) {
            fail(c.name + ": stored twice at step " + step + ", sales stored " + java.util.Arrays.toString(saleStored)
                    + ", purchases stored " + java.util.Arrays.toString(buyStored));
        }
        for (int i = 0; i < purchases.size(); i++) {
            Purchase b = purchases.get(i);
            if (buyStored[i]) {
                continue;
            }
            for (int[] t : b.taken) {
                Sale sale = sales.get(t[0]);
                if (sale.seller != b.buyer && saleStored[t[0]] && sale.firstCommit > b.step) {
                    fail(c.name + ": at step " + step + " player " + sale.seller + " is stored without what player " + b.buyer
                            + " is not stored with");
                }
            }
        }
    }

    /**
     * Whether some choice of which units the shop let go and sold, from step {@code at} of the timeline on, gives every
     * stored purchase only the shop's own units and those of sales stored as made. {@code counts}: the shop's own
     * units, then each sale's units still in the shop.
     */
    private static boolean someHistory(List<Integer> timeline, int at, int[] counts, List<Sale> sales, List<Purchase> purchases,
            boolean[] saleStored, boolean[] buyStored) {
        if (at == timeline.size()) {
            return true;
        }
        int e = timeline.get(at);
        if (e == DECAY) {
            for (int k = 0; k < counts.length; k++) {
                if (counts[k] > 0) {
                    counts[k]--;
                    boolean ok = someHistory(timeline, at + 1, counts, sales, purchases, saleStored, buyStored);
                    counts[k]++;
                    if (ok) {
                        return true;
                    }
                }
            }
            return false;
        }
        if (e >= 0) {
            counts[1 + e] += sales.get(e).amount;
            boolean ok = someHistory(timeline, at + 1, counts, sales, purchases, saleStored, buyStored);
            counts[1 + e] -= sales.get(e).amount;
            return ok;
        }
        int b = -1 - e;
        return take(timeline, at, counts, 0, purchases.get(b).amount, buyStored[b], sales, purchases, saleStored, buyStored);
    }

    /** {@code left} more units of the purchase at {@code at}, from source {@code k} on. */
    private static boolean take(List<Integer> timeline, int at, int[] counts, int k, int left, boolean stored, List<Sale> sales,
            List<Purchase> purchases, boolean[] saleStored, boolean[] buyStored) {
        if (left == 0) {
            return someHistory(timeline, at + 1, counts, sales, purchases, saleStored, buyStored);
        }
        if (k == counts.length) {
            return false;
        }
        boolean allowed = !stored || k == 0 || saleStored[k - 1];
        int most = allowed ? Math.min(left, counts[k]) : 0;
        for (int n = most; n >= 0; n--) {
            counts[k] -= n;
            boolean ok = take(timeline, at, counts, k + 1, left - n, stored, sales, purchases, saleStored, buyStored);
            counts[k] += n;
            if (ok) {
                return true;
            }
        }
        return false;
    }

    private static int find(int[] group, int i) {
        while (group[i] != i) {
            i = group[i];
        }
        return i;
    }

    private static void union(int[] group, int a, int b) {
        group[find(group, a)] = find(group, b);
    }
}
