package fastrsc.server.model;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * The saves shop resales ask for (docs/item-integrity.md §14.2): 1,000 players at one general store, each selling one
 * of an item every 4 ticks and buying one 2 ticks after every 4th or every 40th tick, at staggered phases; the store
 * letting one go every 20 ticks; a save pass a tick at 640 ms, every player's autosave every 300 s at a phase of
 * its own. A link joins its two players until a pass saves them together; a player's own save carries whoever it is
 * linked to; every commit lands. Counts the characters the passes save a second and the largest group, over 3,000
 * ticks after 1,000. Tagged {@code soak}, so it runs only in {@code soakTest}.
 */
@Tag("soak")
class ShopResaleSaveRateBench {

    private static final int PLAYERS = 1_000;
    private static final int ITEM = 11;
    private static final int WARM = 1_000;
    private static final int TICKS = 3_000;
    private static final int AUTOSAVE = 469;
    private static final double TICK_S = 0.64;

    @Test
    void savesASecondOfShopResales() {
        for (int buyEvery : new int[] {4, 40}) {
            run(buyEvery);
        }
    }

    private static void run(int buyEvery) {
        Shop shop = new Shop(true, 15000, 130, 40, 3, new Shop.Stock(ITEM, 0));
        SplittableRandom r = new SplittableRandom(8);
        List<Player> players = new ArrayList<>();
        int[] phase = new int[PLAYERS];
        int[] autosaveAt = new int[PLAYERS];
        for (int i = 0; i < PLAYERS; i++) {
            Player p = new Player("p" + i, i + 1, 18, 0);
            p.databaseId = i + 1;
            p.index = i;
            players.add(p);
            phase[i] = r.nextInt(buyEvery);
            autosaveAt[i] = r.nextInt(AUTOSAVE);
        }
        // The links not yet saved: each player's group, by union.
        int[] parent = new int[PLAYERS];
        boolean[] linked = new boolean[PLAYERS];
        for (int i = 0; i < PLAYERS; i++) {
            parent[i] = i;
        }
        long pass = 0;
        long[] number = {0};
        long saved = 0;
        long own = 0;
        int largest = 0;
        for (int tick = 0; tick < WARM + TICKS; tick++) {
            boolean counting = tick >= WARM;
            for (int i = 0; i < PLAYERS; i++) {
                Player p = players.get(i);
                if ((tick + phase[i]) % 4 == 0) {
                    shop.sold(p, ITEM, 1, pass, () -> ++number[0]);
                } else if ((tick + phase[i]) % buyEvery == 2) {
                    final int buyer = i;
                    shop.bought(p, ITEM, 1, seller -> {
                        union(parent, buyer, seller.index);
                        linked[buyer] = true;
                        linked[seller.index] = true;
                    }, (s, n, part) -> {});
                }
            }
            if (tick % 20 == 0) {
                shop.decayed(ITEM);
            }
            // The pass: every player whose autosave is due, every linked one, and each one's group whole.
            long thisPass = pass++;
            Map<Integer, Integer> sizes = new java.util.HashMap<>();
            boolean[] saving = new boolean[PLAYERS];
            for (int i = 0; i < PLAYERS; i++) {
                if (tick % AUTOSAVE == autosaveAt[i]) {
                    saving[i] = true;
                    if (counting) {
                        own++;
                    }
                }
                saving[i] |= linked[i];
            }
            // A group is saved whole when any member is.
            boolean[] rootSaving = new boolean[PLAYERS];
            for (int i = 0; i < PLAYERS; i++) {
                if (saving[i]) {
                    rootSaving[find(parent, i)] = true;
                }
            }
            for (int i = 0; i < PLAYERS; i++) {
                int root = find(parent, i);
                if (rootSaving[root]) {
                    players.get(i).committedPass = thisPass;
                    sizes.merge(root, 1, Integer::sum);
                    if (counting) {
                        saved++;
                    }
                }
            }
            for (int size : sizes.values()) {
                largest = counting ? Math.max(largest, size) : largest;
            }
            for (int i = 0; i < PLAYERS; i++) {
                if (rootSaving[find(parent, i)]) {
                    linked[i] = false;
                }
            }
            for (int i = 0; i < PLAYERS; i++) {
                if (!linked[i]) {
                    parent[i] = i;
                }
            }
        }
        double seconds = TICKS * TICK_S;
        System.out.printf("shop resales, %d players, a buy every %d ticks: %.1f characters saved a second (autosaves alone %.2f),"
                + " largest group %d%n", PLAYERS, buyEvery, saved / seconds, own / seconds, largest);
    }

    private static int find(int[] parent, int i) {
        while (parent[i] != i) {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        return i;
    }

    private static void union(int[] parent, int a, int b) {
        parent[find(parent, a)] = find(parent, b);
    }
}
