package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Set;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What a shop remembers of players' sales: the numbers sales are given, what each purchase takes and from whom, and
 * whom it links (the unsettled sellers of the sales it takes from), as a walk of every remembered sale gives them, at a
 * cost of the sales it takes from, not every sale.
 */
class ShopSalesTest {

    /** The walk: every sale in order, each purchase over all of them (the shop's sales as a list). */
    private static final class Walk {
        static final class Sale {
            Player seller;
            final long sellerId;
            final int id;
            final long pass;
            final long number;
            int left;

            Sale(Player seller, int id, long pass, long number) {
                this.seller = seller;
                this.sellerId = seller.databaseId;
                this.id = id;
                this.pass = pass;
                this.number = number;
            }

            boolean settled() {
                if (seller != null && (seller.removed || seller.committedPass >= pass)) {
                    seller = null;
                }
                return seller == null;
            }
        }

        final List<Sale> sales = new ArrayList<>();

        long sold(Player seller, int id, int amount, long pass, java.util.function.LongSupplier numbers) {
            Sale last = sales.isEmpty() ? null : sales.getLast();
            if (last == null || last.seller != seller || last.id != id || last.pass != pass) {
                last = new Sale(seller, id, pass, numbers.getAsLong());
                sales.add(last);
            }
            last.left += amount;
            return last.number;
        }

        void bought(Player buyer, int id, int amount, java.util.function.Consumer<Player> link, Shop.Taken taken) {
            for (Iterator<Sale> it = sales.iterator(); it.hasNext();) {
                Sale s = it.next();
                boolean settled = s.settled();
                if (s.id == id) {
                    int part = Math.min(amount, s.left);
                    if (part > 0) {
                        if (!settled && s.seller != buyer) {
                            link.accept(s.seller);
                        }
                        s.left -= part;
                        amount -= part;
                        taken.of(s.sellerId, s.number, part);
                    }
                }
                if (settled && s.left == 0) {
                    it.remove();
                }
            }
        }

        void decayed(int id) {
            for (Sale s : sales) {
                if (s.id == id && s.left > 0) {
                    s.left--;
                    return;
                }
            }
        }
    }

    private static Shop shop() {
        return new Shop(true, 15000, 130, 40, 3, new Shop.Stock(11, 0));
    }

    @Test
    void sales_numbers_parts_and_links_are_the_walks() {
        SplittableRandom r = new SplittableRandom(3);
        for (int round = 0; round < 200; round++) {
            List<Player> players = new ArrayList<>();
            for (int i = 0; i < 2 + r.nextInt(12); i++) {
                Player p = new Player("p" + i, i + 1, 18, 0);
                p.databaseId = 100 + i;
                players.add(p);
            }
            Shop shop = shop();
            Walk walk = new Walk();
            long[] number = {0};
            long pass = 0;
            for (int op = 0; op < 400; op++) {
                Player p = players.get(r.nextInt(players.size()));
                int id = 11 + r.nextInt(3);
                String at = "round " + round + " op " + op;
                switch (r.nextInt(10)) {
                    case 0, 1, 2, 3 -> {
                        int amount = 1 + r.nextInt(r.nextBoolean() ? 3 : 70_000);
                        long n0 = number[0];
                        long a = shop.sold(p, id, amount, pass, () -> ++number[0]);
                        number[0] = n0;
                        long b = walk.sold(p, id, amount, pass, () -> ++number[0]);
                        assertEquals(b, a, at);
                    }
                    case 4, 5, 6 -> {
                        int amount = r.nextInt(r.nextBoolean() ? 3 : 100_000);
                        List<String> takenShop = new ArrayList<>();
                        List<String> takenWalk = new ArrayList<>();
                        Set<Player> linkedShop = new HashSet<>();
                        Set<Player> linkedWalk = new HashSet<>();
                        shop.bought(p, id, amount, linkedShop::add, (s, n, part) -> takenShop.add(s + "/" + n + "/" + part));
                        walk.bought(p, id, amount, linkedWalk::add, (s, n, part) -> takenWalk.add(s + "/" + n + "/" + part));
                        assertEquals(takenWalk, takenShop, at);
                        assertEquals(linkedWalk, linkedShop, at);
                    }
                    case 7 -> {
                        shop.decayed(id);
                        walk.decayed(id);
                    }
                    case 8 -> p.committedPass = pass;
                    default -> {
                        if (r.nextInt(4) == 0) {
                            pass++;
                        }
                        if (r.nextInt(20) == 0) {
                            p.removed = true;
                        }
                    }
                }
            }
        }
    }

    /** 50 sellers by turns, never saved: every sale a new one, 200,000 of them remembered. */
    private static List<Player> sold(Shop shop) {
        List<Player> players = new ArrayList<>();
        for (int i = 0; i < 50; i++) {
            Player p = new Player("p" + i, i + 1, 18, 0);
            p.databaseId = 100 + i;
            players.add(p);
        }
        long[] number = {0};
        for (int i = 0; i < 200_000; i++) {
            shop.sold(players.get(i % 50), 11, 1, 0, () -> ++number[0]);
        }
        return players;
    }

    @Test
    void a_purchase_links_the_items_seller_it_takes_from_not_every_sale_the_shop_remembers() {
        Shop shop = shop();
        List<Player> players = sold(shop);
        int[] links = {0};
        int[] taken = {0};
        for (int i = 0; i < 2_000; i++) {
            shop.bought(players.get((i + 1) % 50), 11, 1, p -> links[0]++, (s, n, part) -> taken[0]++);
        }
        // Each purchase takes from one sale and links its unsettled seller, not the item's other 48.
        assertEquals(2_000, taken[0]);
        assertEquals(2_000, links[0]);
    }

    /** Its cost on the machine it runs on, in the soak tier: the quick and main checks' runners share their cores. */
    @Tag("soak")
    static final class Bench {

        /** 2,000 purchases' cost over 200,000 remembered sales: the sales they take from, not every sale. */
        @Test
        void a_purchase_costs_the_items_sellers_not_every_sale_the_shop_remembers() {
            Shop shop = shop();
            List<Player> players = sold(shop);
            int[] links = {0};
            long t0 = System.nanoTime();
            for (int i = 0; i < 2_000; i++) {
                shop.bought(players.get((i + 1) % 50), 11, 1, p -> links[0]++, (s, n, part) -> {});
            }
            long ms = (System.nanoTime() - t0) / 1_000_000;
            assertEquals(2_000, links[0]);
            assertTrue(ms < 2_000, "2,000 purchases over 200,000 remembered sales took " + ms + " ms");
        }
    }
}
