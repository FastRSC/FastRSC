package fastrsc.backbone.engine;

import static fastrsc.backbone.engine.AuctionWorlds.ARROWS;
import static fastrsc.backbone.engine.AuctionWorlds.COINS;
import static fastrsc.backbone.engine.AuctionWorlds.PICKAXE;
import static fastrsc.backbone.engine.AuctionWorlds.give;
import static fastrsc.backbone.engine.AuctionWorlds.player;
import static fastrsc.backbone.engine.AuctionWorlds.until;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.testing.AuctionLedger;
import fastrsc.server.market.Listing;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.Random;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The realm's one auction house served by two Cabbage worlds in one JVM, live (docs/auction-house.md). Every test holds
 * the conservation invariant ({@link AuctionLedger}): each item id's count across every player's containers, what an
 * operation holds aside, the listings and the claims, unchanged after every operation, and in the database once every
 * player has logged out. Each operation one transaction, the paid side held until it answers:
 * a deliberate deviation (design §2, D-auction-operations).
 * The bought side arriving at the answer's drain, live:
 * a deliberate deviation (design §2, D-auction-live).
 * Every world serving the house, another world's changes at the next tick boundary, a seller told on another world:
 * a deliberate deviation (design §2, D-auction-shared).
 * Needs {@code -Dfastrsc.dataRoot}.
 */
class SharedAuctionTest {

    /** Locks taken by the test, held until closed: an operation that needs the row waits for it in the database. */
    private static Connection lock(String url, String sql) throws Exception {
        Properties p = new Properties();
        p.setProperty("user", "postgres");
        Connection c = DriverManager.getConnection(url, p);
        c.setAutoCommit(false);
        try (Statement s = c.createStatement()) {
            s.executeQuery(sql).close();
        }
        return c;
    }

    private static void waiting(String url) throws Exception {
        until(() -> Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock' AND datname = current_database()") > 0,
                "an operation waiting on the test's lock");
    }

    private static long count(Player p, int id) {
        long n = 0;
        for (Item i : p.inventory) {
            n += i.id == id ? i.amount : 0;
        }
        for (Item i : p.bank) {
            n += i.id == id ? i.amount : 0;
        }
        return n;
    }

    private static int latest(String url) {
        return (int) Pg.one(url, "SELECT coalesce(max(id), 0) FROM auctions");
    }

    /** Until world {@code world}'s cached listings hold the listing. */
    private static void visible(AuctionWorlds w, int world, int id) throws Exception {
        until(() -> w.on(world, g -> g.market.auctionItems().stream().anyMatch(l -> l.auctionId() == id)), "listing " + id + " on world " + world);
    }

    /**
     * A buyer on each world asks for the last of a listing in the same moment, round after round: one sale, the other
     * buyer's coins back, each pickaxe and coin counted once.
     */
    @Test
    void two_worlds_racing_for_the_last_of_a_listing_make_one_sale(@TempDir Path logs) throws Exception {
        int rounds = 8;
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 2, url -> {
            for (int i = 0; i < rounds; i++) {
                give(url, "seller", PICKAXE, 1, false);
            }
            give(url, "lefty", COINS, 10_000, false);
            give(url, "righty", COINS, 10_000, false);
        }, "seller", "lefty", "righty")) {
            Map<Integer, Long> stored = AuctionLedger.stored(w.url);
            w.logIn(1, "seller");
            w.logIn(1, "lefty");
            w.logIn(2, "righty");
            Map<Integer, Long> before = w.live();
            for (int round = 1; round <= rounds; round++) {
                w.on(1, g -> {
                    g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 1, 100);
                    return null;
                });
                w.untilIdle();
                int id = latest(w.url);
                visible(w, 1, id);
                visible(w, 2, id);
                CompletableFuture<Void> left = CompletableFuture.runAsync(() -> buy(w, 1, "lefty", id, 1));
                CompletableFuture<Void> right = CompletableFuture.runAsync(() -> buy(w, 2, "righty", id, 1));
                CompletableFuture.allOf(left, right).join();
                w.untilIdle();
                long picks = w.with("lefty", p -> count(p, PICKAXE)) + w.with("righty", p -> count(p, PICKAXE));
                assertEquals(round, picks, "round " + round + ": one sale a round");
                AuctionLedger.same(before, w.live(), "round " + round);
            }
            assertEquals(rounds, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE sold_out"));
            w.logOutAll();
            AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored, once everyone logged out");
        }
    }

    private static void buy(AuctionWorlds w, int world, String name, int id, int amount) {
        try {
            w.on(world, g -> {
                g.market.addBuyAuctionItemTask(player(g, name), id, amount);
                return null;
            });
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * A listing made on one world, bought from on the other, its seller told there over the bus; what is left cancelled
     * and the coins collected on the first; then nothing more to collect on the second: each item stored once.
     */
    @Test
    void a_sale_cancel_and_collect_across_worlds_store_each_item_once(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 2, url -> {
            for (int i = 0; i < 5; i++) {
                give(url, "seller", PICKAXE, 1, false);
            }
            give(url, "buyer", COINS, 1_000, false);
        }, "seller", "buyer")) {
            Map<Integer, Long> stored = AuctionLedger.stored(w.url);
            w.logIn(1, "seller");
            w.logIn(2, "buyer");
            Map<Integer, Long> before = w.live();
            w.on(1, g -> {
                g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 5, 500);
                return null;
            });
            w.untilIdle();
            int id = latest(w.url);
            AuctionLedger.same(before, w.live(), "listed");
            visible(w, 2, id);
            buy(w, 2, "buyer", id, 2);
            w.untilIdle();
            assertEquals(2L, (long) w.with("buyer", p -> count(p, PICKAXE)));
            assertTrue((boolean) w.with("buyer", p -> p.inventory.stream().anyMatch(i -> i.id == PICKAXE && i.noted && i.amount == 2)),
                    "two of an item that does not stack arrive as a note");
            assertEquals(800L, (long) w.with("buyer", p -> count(p, COINS)));
            AuctionLedger.same(before, w.live(), "bought on the other world");
            until(() -> w.client("seller").seen.heard("2x Bronze Pickaxe@whi@ has been sold!") != null, "the seller told on world 1");

            w.on(1, g -> {
                g.market.addCancelAuctionItemTask(player(g, "seller"), id);
                return null;
            });
            w.untilIdle();
            assertEquals(3L, (long) w.with("seller", p -> count(p, PICKAXE)), "what was left, whatever world 1 had read of the sale");
            AuctionLedger.same(before, w.live(), "cancelled");

            w.on(1, g -> {
                g.market.addPlayerCollectItemsTask(player(g, "seller"));
                return null;
            });
            w.untilIdle();
            assertEquals(200L, (long) w.with("seller", p -> p.bank.stream().filter(i -> i.id == COINS).mapToLong(i -> i.amount).sum()));
            AuctionLedger.same(before, w.live(), "collected");

            // A sale while its seller is offline: its claim waits, collected on the other world.
            w.on(1, g -> {
                g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 1, 100);
                return null;
            });
            w.untilIdle();
            int last = latest(w.url);
            assertTrue(w.logOut("seller", Duration.ofSeconds(30)));
            until(() -> w.released("seller"), "the seller's final save");
            visible(w, 2, last);
            buy(w, 2, "buyer", last, 1);
            w.untilIdle();
            assertEquals(3L, (long) w.with("buyer", p -> count(p, PICKAXE)));
            AuctionLedger.same(before, w.live(), "sold while its seller is offline");
            w.logIn(2, "seller");
            w.on(2, g -> {
                g.market.addPlayerCollectItemsTask(player(g, "seller"));
                return null;
            });
            w.untilIdle();
            assertEquals(300L, (long) w.with("seller", p -> p.bank.stream().filter(i -> i.id == COINS).mapToLong(i -> i.amount).sum()),
                    "the offline sale's coins collected on world 2");
            w.on(2, g -> {
                g.market.addPlayerCollectItemsTask(player(g, "seller"));
                return null;
            });
            w.untilIdle();
            until(() -> w.client("seller").seen.heard("You have no items to collect.") != null, "nothing left to collect");
            AuctionLedger.same(before, w.live(), "on world 2");
            w.logOutAll();
            AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored, once everyone logged out");
        }
    }

    /**
     * Mixed operations from players on both worlds, some asked for at once on both, seeded so a failure reproduces
     * ({@code -Dauction.seed}): the invariant after each batch, and in the database at the end.
     */
    @Test
    void mixed_operations_from_both_worlds_keep_every_item(@TempDir Path logs) throws Exception {
        long seed = Long.getLong("auction.seed", 20261119L);
        Random random = new Random(seed);
        String[] names = {"ann", "bob", "cid", "dee", "eve", "fay"};
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 2, url -> {
            for (String n : names) {
                give(url, n, COINS, 5_000, false);
                give(url, n, ARROWS, 500, false);
                give(url, n, PICKAXE, 6, true);
                for (int i = 0; i < 4; i++) {
                    give(url, n, PICKAXE, 1, false);
                }
            }
        }, names)) {
            Map<Integer, Long> stored = AuctionLedger.stored(w.url);
            for (int i = 0; i < names.length; i++) {
                w.logIn(i < 3 ? 1 : 2, names[i]);
            }
            Map<Integer, Long> before = w.live();
            for (int batch = 1; batch <= 12; batch++) {
                List<CompletableFuture<Void>> asked = new ArrayList<>();
                for (int k = 0; k < 6; k++) {
                    String name = names[random.nextInt(names.length)];
                    int world = List.of(names).indexOf(name) < 3 ? 1 : 2;
                    int op = random.nextInt(10);
                    int pick = random.nextInt(1_000);
                    int amount = 1 + random.nextInt(4);
                    int price = random.nextInt(400);
                    asked.add(CompletableFuture.runAsync(() -> {
                        try {
                            w.on(world, g -> {
                                act(g, player(g, name), op, pick, amount, price);
                                return null;
                            });
                        } catch (Exception e) {
                            throw new IllegalStateException(e);
                        }
                    }));
                }
                CompletableFuture.allOf(asked.toArray(CompletableFuture[]::new)).join();
                w.untilIdle();
                AuctionLedger.same(before, w.live(), "seed " + seed + ", batch " + batch);
            }
            assertTrue(Pg.one(w.url, "SELECT count(*) FROM auctions") >= 10, "listings made");
            assertTrue(Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE explanation LIKE 'Sold %'") >= 5, "sales made");
            w.logOutAll();
            AuctionLedger.same(stored, AuctionLedger.stored(w.url), "seed " + seed + ": stored, once everyone logged out");
        }
    }

    /** One operation of the mix, on the player's game thread: a sale of what it holds, a purchase, a cancel, a collection. */
    private static void act(GameWorld g, Player p, int op, int pick, int amount, int price) {
        List<Listing> listings = g.market.auctionItems();
        List<Listing> others = listings.stream().filter(l -> l.seller() != p.databaseId).toList();
        List<Listing> own = listings.stream().filter(l -> l.seller() == p.databaseId).toList();
        switch (op) {
            case 0, 1, 2 -> {
                int id = pick % 2 == 0 ? PICKAXE : ARROWS;
                g.market.addNewAuctionItemTask(p, id, id == ARROWS ? amount * 25 : amount, Math.max(1, price));
            }
            case 3, 4, 5, 6 -> {
                if (!others.isEmpty()) {
                    g.market.addBuyAuctionItemTask(p, others.get(pick % others.size()).auctionId(), amount);
                }
            }
            case 7, 8 -> {
                if (!own.isEmpty()) {
                    g.market.addCancelAuctionItemTask(p, own.get(pick % own.size()).auctionId());
                }
            }
            default -> g.market.addPlayerCollectItemsTask(p);
        }
    }

    /**
     * A sale the database refuses after the inventory has filled meanwhile: the pickaxes go to the bank; with the bank
     * full too, into claims at the auctioneer, "Returned"; never the ground.
     */
    @Test
    void a_refused_sale_returns_its_items_to_the_bank_or_a_claim_when_the_inventory_filled(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
            for (int i = 0; i < 3; i++) {
                give(url, "seller", PICKAXE, 1, false);
            }
            Pg.exec(url, "INSERT INTO auction_book SELECT id, 1, 1 FROM realms WHERE name = 'cabbage'");
            Pg.exec(url, "CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.price = 777 THEN"
                    + " RAISE EXCEPTION 'refused' USING ERRCODE = '23514'; END IF; RETURN NEW; END $$");
            Pg.exec(url, "CREATE TRIGGER refuse BEFORE INSERT ON auctions FOR EACH ROW EXECUTE FUNCTION refuse()");
        }, "seller")) {
            w.logIn(1, "seller");
            for (boolean bankFull : new boolean[] {false, true}) {
                try (Connection held = lock(w.url, "SELECT * FROM auction_book FOR UPDATE")) {
                    w.on(1, g -> {
                        g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 3, 777);
                        return null;
                    });
                    waiting(w.url);
                    w.on(1, g -> {
                        Player p = player(g, "seller");
                        while (p.inventory.size() < 30) {
                            p.inventory.add(new Item(87, 1, false, false));
                        }
                        if (bankFull) {
                            p.bank.removeIf(i -> i.id == PICKAXE);
                            for (int i = 0; i < 2_000; i++) {
                                p.bank.add(new Item(2_000 + i, 1, false, false));
                            }
                        }
                        return null;
                    });
                    Map<Integer, Long> before = w.live();
                    held.rollback();
                    w.untilIdle();
                    AuctionLedger.same(before, w.live(), bankFull ? "into claims" : "into the bank");
                }
                if (!bankFull) {
                    assertEquals(3L, (long) w.with("seller", p -> p.bank.stream().filter(i -> i.id == PICKAXE).mapToLong(i -> i.amount).sum()));
                    // The pickaxes taken out again, the inventory emptied, for the second round.
                    w.on(1, g -> {
                        Player p = player(g, "seller");
                        p.bank.removeIf(i -> i.id == PICKAXE);
                        p.inventory.clear();
                        for (int i = 0; i < 3; i++) {
                            p.inventory.add(new Item(PICKAXE, 1, false, false));
                        }
                        return null;
                    });
                }
            }
            assertEquals(3, Pg.one(w.url, "SELECT coalesce(sum(amount), 0) FROM auction_claims WHERE item_id = " + PICKAXE
                    + " AND explanation = 'Returned' AND NOT claimed"));
            assertEquals(0L, (long) w.with("seller", p -> count(p, PICKAXE)));
            assertEquals(0, Pg.one(w.url, "SELECT count(*) FROM auctions"));
            // Collected with the bank still full: held by the auctioneer (PlayerCollectItemsTask.java:42-44).
            Map<Integer, Long> full = w.live();
            w.on(1, g -> {
                g.market.addPlayerCollectItemsTask(player(g, "seller"));
                return null;
            });
            w.untilIdle();
            assertEquals(3, Pg.one(w.url, "SELECT coalesce(sum(amount), 0) FROM auction_claims WHERE item_id = " + PICKAXE + " AND NOT claimed"),
                    "a full bank leaves the claims at the auctioneer");
            AuctionLedger.same(full, w.live(), "a collection into a full bank");
        }
    }

    /** The buy and cancel boxes, and the claim's, as they read (BuyMarketItemTask.java:79-89, CancelMarketItemTask.java:56-64). */
    private static final String TO_INVENTORY = "The item has been added to your inventory.";
    private static final String TO_BANK = "The item has been added to your bank.";
    private static final String TO_CLAIM = "The auctioneer holds them for you to collect.";

    private static long boxed(AuctionWorlds w, String name, String text) {
        return w.client(name).seen.boxes().stream().filter(b -> b.contains(text)).count();
    }

    /**
     * Two worlds' buyers decide on the same rows, two each of a listing of three, while the test holds the listing's row:
     * the first to lock it buys two, the second is refused as changed and decided again on what is left, one. Then a
     * cancel decided on a listing another world has since bought from is decided again, and returns what is left; and a
     * collection of claims another world has collected meanwhile is decided again and collects nothing.
     */
    @Test
    void operations_decided_on_rows_another_world_changed_are_decided_again(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 2, url -> {
            for (int i = 0; i < 6; i++) {
                give(url, "seller", PICKAXE, 1, false);
            }
            give(url, "lefty", COINS, 1_000, false);
            give(url, "righty", COINS, 1_000, false);
        }, "seller", "lefty", "righty")) {
            Map<Integer, Long> stored = AuctionLedger.stored(w.url);
            w.logIn(1, "seller");
            w.logIn(1, "lefty");
            w.logIn(2, "righty");
            Map<Integer, Long> before = w.live();
            w.on(1, g -> {
                g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 3, 300);
                return null;
            });
            w.untilIdle();
            int id = latest(w.url);
            visible(w, 1, id);
            visible(w, 2, id);
            try (Connection held = lock(w.url, "SELECT * FROM auctions WHERE id = " + id + " FOR UPDATE")) {
                buy(w, 1, "lefty", id, 2);
                buy(w, 2, "righty", id, 2);
                until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock' AND datname = current_database()")
                        == 2, "both purchases waiting on the listing");
                held.rollback();
            }
            w.untilIdle();
            List<Long> picks = new ArrayList<>(List.of(w.with("lefty", p -> count(p, PICKAXE)), w.with("righty", p -> count(p, PICKAXE))));
            picks.sort(null);
            assertEquals(List.of(1L, 2L), picks, "two to the first, the second capped at the one left");
            assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE sold_out AND id = " + id));
            AuctionLedger.same(before, w.live(), "the race");

            w.on(1, g -> {
                g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 3, 300);
                return null;
            });
            w.untilIdle();
            int second = latest(w.url);
            visible(w, 2, second);
            try (Connection held = lock(w.url, "SELECT * FROM auctions WHERE id = " + second + " FOR UPDATE")) {
                buy(w, 2, "righty", second, 1);
                waiting(w.url);
                w.on(1, g -> {
                    g.market.addCancelAuctionItemTask(player(g, "seller"), second);
                    return null;
                });
                until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock' AND datname = current_database()")
                        == 2, "the purchase and the cancel waiting on the listing");
                held.rollback();
            }
            w.untilIdle();
            // Row locks are granted in the order asked: the purchase first, then the cancel, decided on three, again on two.
            assertEquals(2L, (long) w.with("seller", p -> count(p, PICKAXE)), "the cancel decided again returned the two left");
            assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE id = " + second + " AND cancelled"));
            AuctionLedger.same(before, w.live(), "a purchase and a cancel on one listing");

            // The seller's claims collected elsewhere, which world 1 has not heard of: decided again, nothing to collect.
            Pg.exec(w.url, "UPDATE auction_claims SET claimed = true, version = version + 1 WHERE character_id = " + AuctionWorlds.character("seller"));
            long coins = w.with("seller", p -> count(p, COINS));
            w.on(1, g -> {
                g.market.addPlayerCollectItemsTask(player(g, "seller"));
                return null;
            });
            w.untilIdle();
            until(() -> w.client("seller").seen.heard("You have no items to collect.") != null, "decided again on the claims as they are");
            assertEquals(coins, (long) w.with("seller", p -> count(p, COINS)), "nothing collected twice");
            w.logOutAll();
            Pg.exec(w.url, "UPDATE auction_claims SET claimed = false, version = version + 1 WHERE character_id = " + AuctionWorlds.character("seller"));
            AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored, the claims put back as the test took them");
        }
    }

    /**
     * A purchase refused as changed brings the rows it read: the world's window shows them at once, though no news of the
     * change comes (a change no bus message tells of, as when the refusal arrives before the other world's news).
     */
    @Test
    void a_refusal_shows_the_rows_it_read_in_the_window(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
            give(url, "seller", PICKAXE, 10, true);
            give(url, "buyer", COINS, 250, false);
        }, "seller", "buyer")) {
            w.logIn(1, "seller");
            w.logIn(1, "buyer");
            w.on(1, g -> {
                g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 10, 1_000);
                return null;
            });
            w.untilIdle();
            int id = latest(w.url);
            visible(w, 1, id);
            Map<Integer, Long> before = w.live();
            Pg.exec(w.url, "UPDATE auctions SET price = 2000, version = version + 1 WHERE id = " + id);
            buy(w, 1, "buyer", id, 2);
            w.untilIdle();
            until(() -> w.client("buyer").seen.boxes().stream().anyMatch(b -> b.contains("You don't have enough coins!")),
                    "decided again at 200 each, more than the buyer has");
            assertEquals(2_000, (int) w.on(1, g -> g.market.auctionItems().stream().filter(l -> l.auctionId() == id).findFirst()
                    .orElseThrow().price()), "the window shows the price the refusal read");
            assertEquals(250L, (long) w.with("buyer", p -> count(p, COINS)));
            AuctionLedger.same(before, w.live(), "refused, then not afforded");
        }
    }

    /**
     * A sale the database refuses with room in the inventory: each item back in the slot it was taken from, as taken: the
     * note as a note, the unstackables each in its own slot. Upstream adds new ones, the note unnoted, the unstackables as
     * one slot, a deliberate deviation (design §2, U169).
     */
    @Test
    void a_refused_sale_puts_each_item_back_in_its_slot_as_it_was_taken(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
            give(url, "seller", 87, 1, false);
            give(url, "seller", PICKAXE, 5, true);
            give(url, "seller", 87, 1, false);
            give(url, "seller", PICKAXE, 1, false);
            give(url, "seller", 87, 1, false);
            give(url, "seller", PICKAXE, 1, false);
            give(url, "seller", ARROWS, 40, false);
            Pg.exec(url, "CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.price = 777 THEN"
                    + " RAISE EXCEPTION 'refused' USING ERRCODE = '23514'; END IF; RETURN NEW; END $$");
            Pg.exec(url, "CREATE TRIGGER refuse BEFORE INSERT ON auctions FOR EACH ROW EXECUTE FUNCTION refuse()");
        }, "seller")) {
            w.logIn(1, "seller");
            List<String> slots = w.with("seller", p -> p.inventory.stream().map(i -> i.id + "x" + i.amount + (i.noted ? "n" : "")).toList());
            assertEquals(List.of("87x1", "156x5n", "87x1", "156x1", "87x1", "156x1", "11x40"), slots);
            Map<Integer, Long> before = w.live();
            w.on(1, g -> {
                g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 7, 777);
                return null;
            });
            w.untilIdle();
            assertEquals(slots, w.with("seller", p -> p.inventory.stream().map(i -> i.id + "x" + i.amount + (i.noted ? "n" : "")).toList()),
                    "each slot as it was");
            AuctionLedger.same(before, w.live(), "refused");
            w.on(1, g -> {
                g.market.addNewAuctionItemTask(player(g, "seller"), ARROWS, 15, 777);
                return null;
            });
            w.untilIdle();
            assertEquals(slots, w.with("seller", p -> p.inventory.stream().map(i -> i.id + "x" + i.amount + (i.noted ? "n" : "")).toList()),
                    "part of a stack back onto it");
            AuctionLedger.same(before, w.live(), "refused, part of a stack");
        }
    }

    /**
     * Purchases answered after the buyer's containers changed: planned for the inventory and the inventory full by then,
     * the bank; with the bank full too, a claim at the auctioneer; planned for the bank and the bank full, several of an
     * unstackable as a note in the inventory. Each says where the item went, and only there.
     */
    @Test
    void a_purchase_answered_after_the_containers_filled_goes_where_there_is_room(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
            give(url, "seller", PICKAXE, 10, true);
            give(url, "buyer", COINS, 1_000, false);
        }, "seller", "buyer")) {
            w.logIn(1, "seller");
            w.logIn(1, "buyer");
            w.on(1, g -> {
                g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 10, 1_000);
                return null;
            });
            w.untilIdle();
            int id = latest(w.url);
            visible(w, 1, id);
            Map<Integer, Long> before = w.live();
            // The inventory full by the answer; then, planned for the bank, the bank full too.
            for (boolean bankFull : new boolean[] {false, true}) {
                long bank = boxed(w, "buyer", TO_BANK);
                long claim = boxed(w, "buyer", TO_CLAIM);
                try (Connection held = lock(w.url, "SELECT * FROM auctions WHERE id = " + id + " FOR UPDATE")) {
                    buy(w, 1, "buyer", id, 1);
                    waiting(w.url);
                    w.on(1, g -> {
                        Player p = player(g, "buyer");
                        while (p.inventory.size() < 30) {
                            p.inventory.add(new Item(87, 1, false, false));
                        }
                        if (bankFull) {
                            for (int i = 0; i < 2_000; i++) {
                                p.bank.add(new Item(2_000 + i, 1, false, false));
                            }
                        }
                        return null;
                    });
                    before = w.live();
                    held.rollback();
                }
                w.untilIdle();
                AuctionLedger.same(before, w.live(), bankFull ? "into a claim" : "into the bank");
                until(() -> boxed(w, "buyer", bankFull ? TO_CLAIM : TO_BANK) == (bankFull ? claim : bank) + 1, "told where it went");
                assertEquals(bankFull ? bank : bank + 1, boxed(w, "buyer", TO_BANK), "the bank's box only for the bank");
            }
            assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE item_id = " + PICKAXE + " AND explanation = 'Returned'"));
            // Planned for the bank (no room for three in the inventory), the bank full by the answer: a note of three.
            w.on(1, g -> {
                Player p = player(g, "buyer");
                p.inventory.removeIf(i -> i.id == 87);
                while (p.inventory.size() < 28) {
                    p.inventory.add(new Item(87, 1, false, false));
                }
                p.bank.clear();
                return null;
            });
            long inventory = boxed(w, "buyer", TO_INVENTORY);
            try (Connection held = lock(w.url, "SELECT * FROM auctions WHERE id = " + id + " FOR UPDATE")) {
                buy(w, 1, "buyer", id, 3);
                waiting(w.url);
                w.on(1, g -> {
                    Player p = player(g, "buyer");
                    for (int i = 0; i < 2_000; i++) {
                        p.bank.add(new Item(2_000 + i, 1, false, false));
                    }
                    return null;
                });
                before = w.live();
                held.rollback();
            }
            w.untilIdle();
            AuctionLedger.same(before, w.live(), "a note into the inventory");
            assertEquals(List.of("156x3n"), w.with("buyer", p -> p.inventory.stream().filter(i -> i.id == PICKAXE)
                    .map(i -> i.id + "x" + i.amount + (i.noted ? "n" : "")).toList()));
            until(() -> boxed(w, "buyer", TO_INVENTORY) == inventory + 1, "told it went to the inventory");
        }
    }

    /**
     * A hand-over and then an operation of its taker in one pass, the auction house's before the save pass, as between
     * ticks: the operation's transaction writes the listing, the taker, and the giver whose save goes with it, so no kill
     * between it and the hand-over's joint save can store the coins twice or not at all.
     */
    @Test
    void a_hand_over_then_an_operation_in_one_pass_write_both_players_in_its_transaction(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
            give(url, "seller", PICKAXE, 1, false);
            give(url, "friend", COINS, 100, false);
            Pg.exec(url, "CREATE TABLE writes (xid bigint, what text);"
                    + " CREATE FUNCTION logged() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " INSERT INTO writes VALUES (txid_current(), TG_TABLE_NAME || ' ' || NEW.id); RETURN NEW; END $$;"
                    + " CREATE TRIGGER logged AFTER INSERT OR UPDATE ON characters FOR EACH ROW EXECUTE FUNCTION logged();"
                    + " CREATE TRIGGER logged AFTER INSERT OR UPDATE ON auctions FOR EACH ROW EXECUTE FUNCTION logged()");
        }, "seller", "friend")) {
            Map<Integer, Long> stored = AuctionLedger.stored(w.url);
            w.logIn(1, "seller");
            w.logIn(1, "friend");
            Map<Integer, Long> before = w.live();
            w.on(1, g -> {
                Player s = player(g, "seller");
                Player f = player(g, "friend");
                Item coins = f.inventory.stream().filter(i -> i.id == COINS).findFirst().orElseThrow();
                f.inventory.remove(coins);
                s.inventory.add(coins);
                g.passed(f, s, COINS, false, 100, "trade", 7);
                g.saveTogether.accept(s, f);
                g.market.addNewAuctionItemTask(s, PICKAXE, 1, 10);
                g.market.process();
                return null;
            });
            w.untilIdle();
            int id = latest(w.url);
            assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM writes a JOIN writes s ON s.xid = a.xid JOIN writes f ON f.xid = a.xid"
                    + " WHERE a.what = 'auctions " + id + "' AND s.what = 'characters ' || " + AuctionWorlds.character("seller")
                    + " AND f.what = 'characters ' || " + AuctionWorlds.character("friend")), "the listing, the seller and the friend in one transaction");
            assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM handovers WHERE pairing = 7 AND cause = 'trade'"), "the hand-over's row, once");
            AuctionLedger.same(before, w.live(), "listed");
            w.logOutAll();
            AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored");
        }
    }

    /**
     * Two players whose saves go together, each with a purchase in flight whose item then finds no room: both land, and
     * each turns into a return into a claim. The first return waits for the other's purchase; the second, finding the
     * first waiting and not yet asked, does not wait on it but writes that player as still holding its item. Both settle,
     * each item stored once, and both log out.
     */
    @Test
    void two_partners_purchases_that_both_end_in_a_return_both_settle(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
            give(url, "seller", PICKAXE, 1, false);
            give(url, "seller", PICKAXE, 1, false);
            give(url, "lefty", COINS, 1_000, false);
            give(url, "righty", COINS, 1_000, false);
        }, "seller", "lefty", "righty")) {
            w.logIn(1, "seller");
            w.logIn(1, "lefty");
            w.logIn(1, "righty");
            for (int i = 0; i < 2; i++) {
                w.on(1, g -> {
                    g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 1, 100);
                    return null;
                });
                w.untilIdle();
            }
            int second = latest(w.url);
            int first = second - 1;
            visible(w, 1, second);
            Map<Integer, Long> before;
            // The seller's claims take ids from the book: both purchases wait on it.
            try (Connection held = lock(w.url, "SELECT * FROM auction_book FOR UPDATE")) {
                buy(w, 1, "lefty", first, 1);
                buy(w, 1, "righty", second, 1);
                until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock' AND datname = current_database()")
                        == 2, "both purchases waiting on the book");
                w.on(1, g -> {
                    Player l = player(g, "lefty");
                    Player r = player(g, "righty");
                    // A hand-over between them in the tick: their saves go together from now on.
                    g.link.accept(l, r);
                    for (Player p : List.of(l, r)) {
                        while (p.inventory.size() < 30) {
                            p.inventory.add(new Item(87, 1, false, false));
                        }
                        for (int i = 0; i < 2_000; i++) {
                            p.bank.add(new Item(2_000 + i, 1, false, false));
                        }
                    }
                    return null;
                });
                before = w.live();
                held.rollback();
            }
            w.untilIdle();
            AuctionLedger.same(before, w.live(), "both purchases, both returns");
            assertEquals(2, Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE item_id = " + PICKAXE + " AND explanation = 'Returned'"),
                    "each pickaxe into a claim");
            w.logOutAll();
            AuctionLedger.same(before, AuctionLedger.stored(w.url), "stored, once all logged out");
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class AnswersAndStops {
        /**
         * The database out of reach as a purchase commits: its answer lost, its coins held while the store cannot say whether
         * it landed, again and again; once it can, landed, the pickaxe arrives and the coins are paid. Out of reach before the
         * commit instead: not landed, the coins come back. Neither leaves an item twice or none.
         */
        @Test
        void a_lost_answer_holds_what_was_paid_until_the_store_says_whether_it_landed(@TempDir Path logs) throws Exception {
            try (AuctionWorlds w = AuctionWorlds.bootProxied(logs, 1, url -> {
                give(url, "seller", PICKAXE, 1, false);
                give(url, "seller", PICKAXE, 1, false);
                give(url, "buyer", COINS, 500, false);
            }, "seller", "buyer")) {
                Map<Integer, Long> stored = AuctionLedger.stored(w.url);
                w.logIn(1, "seller");
                w.logIn(1, "buyer");
                Pg.exec(w.url, "CREATE FUNCTION slow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_sleep(1.5); RETURN NEW; END $$");
                for (boolean landed : new boolean[] {true, false}) {
                    w.on(1, g -> {
                        g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 1, 100);
                        return null;
                    });
                    w.untilIdle();
                    int id = latest(w.url);
                    Map<Integer, Long> before = w.live();
                    long coins = w.with("buyer", p -> count(p, COINS));
                    long picks = w.with("buyer", p -> count(p, PICKAXE));
                    Pg.exec(w.url, landed
                            ? "CREATE CONSTRAINT TRIGGER slow AFTER INSERT OR UPDATE ON auction_marks DEFERRABLE INITIALLY DEFERRED FOR EACH ROW"
                                    + " EXECUTE FUNCTION slow()"
                            : "CREATE TRIGGER slow BEFORE INSERT OR UPDATE ON auction_marks FOR EACH ROW EXECUTE FUNCTION slow()");
                    buy(w, 1, "buyer", id, 1);
                    until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()")
                            == 1, "the purchase in the database");
                    w.proxy.partition();
                    until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()")
                            == 0, "the database done with it");
                    Pg.exec(w.url, "DROP TRIGGER slow ON auction_marks");
                    assertEquals(landed ? 1 : 0, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE sold_out AND id = " + id));
                    // Out of reach for a while: the store is asked whether it landed every two seconds, and cannot say.
                    Thread.sleep(5_000);
                    assertEquals(coins - 100, (long) w.with("buyer", p -> count(p, COINS)), "the coins held, not given back");
                    assertEquals(List.of("10x100"), w.with("buyer", p -> p.auction == null ? List.<String>of()
                            : p.auction.held().stream().map(i -> i.id + "x" + i.amount).toList()));
                    w.proxy.heal();
                    w.untilIdle();
                    assertEquals(picks + (landed ? 1 : 0), (long) w.with("buyer", p -> count(p, PICKAXE)),
                            landed ? "landed: the pickaxe" : "not landed: no pickaxe");
                    assertEquals(landed ? coins - 100 : coins, (long) w.with("buyer", p -> count(p, COINS)), landed ? "paid" : "given back");
                    AuctionLedger.same(before, w.live(), landed ? "landed" : "not landed");
                    if (!landed) {
                        w.on(1, g -> {
                            g.market.addCancelAuctionItemTask(player(g, "seller"), id);
                            return null;
                        });
                        w.untilIdle();
                    }
                }
                w.logOutAll();
                AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored, once everyone logged out");
            }
        }

        /**
         * An answer that is neither a refusal nor the database out of reach (its table gone from under it) may have come
         * after the commit: what was paid stays held, and the player's saves wait, while the store cannot say whether it
         * landed, the database up all along. Once it can, not landed: the items back, the saves written.
         */
        @Test
        void an_unknown_answer_with_the_database_up_holds_what_was_paid_and_the_saves(@TempDir Path logs) throws Exception {
            try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
                give(url, "seller", PICKAXE, 1, false);
                give(url, "seller", PICKAXE, 1, false);
            }, "seller")) {
                Map<Integer, Long> stored = AuctionLedger.stored(w.url);
                w.logIn(1, "seller");
                Map<Integer, Long> before = w.live();
                long written = Pg.one(w.url, "SELECT xmin::text::bigint FROM characters WHERE id = " + AuctionWorlds.character("seller"));
                Pg.exec(w.url, "ALTER TABLE auction_marks RENAME TO auction_marks_away");
                w.on(1, g -> {
                    g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 2, 20);
                    return null;
                });
                until(() -> w.with("seller", p -> p.auction != null && count(p, PICKAXE) == 0), "the sale asked, its pickaxes held");
                w.on(1, g -> {
                    g.queueSave.accept(player(g, "seller"));
                    return null;
                });
                Thread.sleep(4_000);
                assertEquals(List.of("156x1", "156x1"), w.with("seller", p -> p.auction == null ? List.<String>of()
                        : p.auction.held().stream().map(i -> i.id + "x" + i.amount).toList()), "held while the store cannot say");
                assertEquals(written, Pg.one(w.url, "SELECT xmin::text::bigint FROM characters WHERE id = " + AuctionWorlds.character("seller")),
                        "no save of the seller while it holds");
                AuctionLedger.same(before, w.live(), "held");
                Pg.exec(w.url, "ALTER TABLE auction_marks_away RENAME TO auction_marks");
                w.untilIdle();
                assertEquals(2L, (long) w.with("seller", p -> count(p, PICKAXE)), "not landed: the pickaxes back");
                AuctionLedger.same(before, w.live(), "settled");
                w.logOutAll();
                AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored");
            }
        }

        /**
         * A clean stop while a purchase waits in the database: it is refused as changed, decided again and bought at the new
         * price, all within the stop's wait, and the buyer saved after it; a stop never leaves a follow-up in flight.
         */
        @Test
        void a_clean_stop_settles_what_an_answer_starts_before_the_final_saves(@TempDir Path logs) throws Exception {
            try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
                give(url, "seller", PICKAXE, 1, false);
                give(url, "buyer", COINS, 500, false);
            }, "seller", "buyer")) {
                w.logIn(1, "seller");
                w.logIn(1, "buyer");
                w.on(1, g -> {
                    g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 1, 100);
                    return null;
                });
                w.untilIdle();
                int id = latest(w.url);
                visible(w, 1, id);
                Map<Integer, Long> stored = AuctionLedger.stored(w.url);
                CompletableFuture<Void> stopped;
                try (Connection held = lock(w.url, "SELECT * FROM auctions WHERE id = " + id + " FOR UPDATE")) {
                    buy(w, 1, "buyer", id, 1);
                    waiting(w.url);
                    stopped = CompletableFuture.runAsync(() -> w.stop(1));
                    Thread.sleep(2_000);
                    try (Statement s = held.createStatement()) {
                        s.execute("UPDATE auctions SET price = 150, version = version + 1 WHERE id = " + id);
                    }
                    held.commit();
                }
                stopped.join();
                assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE sold_out AND id = " + id), "decided again and bought");
                assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM characters c, unnest(c.inv_item) i WHERE i = " + PICKAXE + " AND c.id = "
                        + AuctionWorlds.character("buyer")));
                AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored after the stop");
                String log = w.log(1);
                assertFalse(log.contains("is not settled"), "nothing left unsettled at the stop");
                assertFalse(log.contains("is not saved"), "everyone saved");
            }
        }

        /**
         * A clean stop while an operation's answer stays unknown, its player handed an item in the same pass: neither the
         * player nor the one who handed it over is saved, as the operation's transaction writes both; the database keeps
         * both as they were before the hand-over, and the stop names both.
         */
        @Test
        void a_clean_stop_saves_no_one_whose_saves_go_with_an_unsettled_operation(@TempDir Path logs) throws Exception {
            try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
                give(url, "seller", PICKAXE, 1, false);
                give(url, "friend", COINS, 100, false);
            }, "seller", "friend")) {
                w.logIn(1, "seller");
                w.logIn(1, "friend");
                Map<Integer, Long> stored = AuctionLedger.stored(w.url);
                Pg.exec(w.url, "ALTER TABLE auction_marks RENAME TO auction_marks_away");
                w.on(1, g -> {
                    Player s = player(g, "seller");
                    Player f = player(g, "friend");
                    f.inventory.removeIf(i -> i.id == COINS);
                    s.inventory.add(new Item(COINS, 100, false, false));
                    g.saveTogether.accept(s, f);
                    g.market.addNewAuctionItemTask(s, PICKAXE, 1, 10);
                    // The auction house's pass before the save pass, as between ticks.
                    g.market.process();
                    return null;
                });
                until(() -> w.with("seller", p -> p.auction != null && p.auction.held().size() == 1), "the sale asked, its answer unknown");
                w.stop(1);
                assertEquals(0, Pg.one(w.url, "SELECT count(*) FROM characters c, unnest(c.inv_item) i WHERE i = " + COINS + " AND c.id = "
                        + AuctionWorlds.character("seller")), "the seller as before the hand-over");
                assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM characters c, unnest(c.inv_item) i WHERE i = " + COINS + " AND c.id = "
                        + AuctionWorlds.character("friend")), "and the friend: not saved alone");
                Pg.exec(w.url, "ALTER TABLE auction_marks_away RENAME TO auction_marks");
                AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored after the stop");
                String log = w.log(1);
                assertTrue(log.contains("seller is not saved") && log.contains("friend is not saved"), "the stop names both");
            }
        }

        /**
         * A logout and a login elsewhere while an operation waits in the database: the session is held until it answers and
         * the final save is written after it, so the other world loads the character as the operation left it.
         */
        @Test
        void a_logout_and_a_hop_mid_operation_wait_for_its_answer(@TempDir Path logs) throws Exception {
            try (AuctionWorlds w = AuctionWorlds.boot(logs, 2, url -> {
                give(url, "seller", PICKAXE, 1, false);
                give(url, "seller", PICKAXE, 1, false);
            }, "seller")) {
                Map<Integer, Long> stored = AuctionLedger.stored(w.url);
                w.logIn(1, "seller");
                w.on(1, g -> {
                    g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 2, 20);
                    return null;
                });
                w.untilIdle();
                int id = latest(w.url);
                try (Connection held = lock(w.url, "SELECT * FROM auctions WHERE id = " + id + " FOR UPDATE")) {
                    w.on(1, g -> {
                        g.market.addCancelAuctionItemTask(player(g, "seller"), id);
                        return null;
                    });
                    waiting(w.url);
                    // The client is told it is logged out at once, before the final save is asked for (Player.java:2721, :2762): the save
                    // is what waits.
                    assertTrue(w.logOut("seller", Duration.ofSeconds(10)), "told it is logged out");
                    Thread.sleep(3_000);
                    assertFalse(w.released("seller"), "the session is still held: the final save waits for the operation");
                    try (Client again = Client.connect(w.server(2).port(), "seller")) {
                        again.write(Client.loginFrame("seller", Deployed.PASSWORD, fastrsc.server.login.RsaKeys.load(Deployed.dataRoot())));
                        assertEquals(Client.ACCOUNT_LOGGEDIN, again.answer(), "a hop to world 2 is told the character is logged in");
                    }
                    held.rollback();
                }
                until(() -> w.released("seller"), "the final save once the cancel answered");
                assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE cancelled"));
                w.logIn(2, "seller");
                assertEquals(2L, (long) w.with("seller", p -> count(p, PICKAXE)), "world 2 loads the character as the cancel left it");
                w.logOutAll();
                AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored");
            }
        }

        /**
         * While a purchase waits in the database (the listing's row locked by the test): its coins are out of the inventory at
         * once and in no container; the buyer's saves wait, and so does a save that goes with it, a hand-over's; a second
         * operation waits behind it. Once it answers: the pickaxe, every save, the operation that waited.
         */
        @Test
        void what_an_operation_holds_is_out_of_reach_until_it_answers(@TempDir Path logs) throws Exception {
            try (AuctionWorlds w = AuctionWorlds.boot(logs, 2, url -> {
                give(url, "seller", PICKAXE, 1, false);
                give(url, "buyer", COINS, 500, false);
            }, "seller", "buyer", "friend")) {
                w.logIn(1, "seller");
                w.logIn(2, "buyer");
                w.logIn(2, "friend");
                w.on(1, g -> {
                    g.market.addNewAuctionItemTask(player(g, "seller"), PICKAXE, 1, 100);
                    return null;
                });
                w.untilIdle();
                int id = latest(w.url);
                visible(w, 2, id);
                Map<Integer, Long> before = w.live();
                long buyerWritten = Pg.one(w.url, "SELECT xmin::text::bigint FROM characters WHERE id = " + AuctionWorlds.character("buyer"));
                try (Connection held = lock(w.url, "SELECT * FROM auctions WHERE id = " + id + " FOR UPDATE")) {
                    buy(w, 2, "buyer", id, 1);
                    waiting(w.url);
                    assertEquals(400L, (long) w.with("buyer", p -> count(p, COINS)), "the coins left the inventory at once");
                    assertEquals(List.of("10x100"), w.with("buyer", p -> p.auction.held().stream().map(i -> i.id + "x" + i.amount).toList()));
                    AuctionLedger.same(before, w.live(), "held");
                    // A hand-over and its joint save: both wait for the operation.
                    w.on(2, g -> {
                        Player b = player(g, "buyer");
                        Player f = player(g, "friend");
                        Item coins = b.inventory.stream().filter(i -> i.id == COINS).findFirst().orElseThrow();
                        coins.setAmount(coins.amount - 50);
                        f.inventory.add(new Item(COINS, 50, false, false));
                        g.saveTogether.accept(b, f);
                        g.market.addPlayerCollectItemsTask(b);
                        return null;
                    });
                    Thread.sleep(3_000);
                    assertEquals(buyerWritten, Pg.one(w.url, "SELECT xmin::text::bigint FROM characters WHERE id = " + AuctionWorlds.character("buyer")),
                            "no save of the buyer while it holds");
                    assertEquals(0, Pg.one(w.url, "SELECT count(*) FROM characters c, unnest(c.inv_item) i WHERE i = " + COINS + " AND c.id = "
                            + AuctionWorlds.character("friend")), "nor of the friend its save goes with");
                    assertNull(w.client("buyer").seen.heard("You have no items to collect."), "the collection waits");
                    held.rollback();
                }
                w.untilIdle();
                assertEquals(1L, (long) w.with("buyer", p -> count(p, PICKAXE)));
                assertEquals(350L, (long) w.with("buyer", p -> count(p, COINS)));
                until(() -> w.client("buyer").seen.heard("You have no items to collect.") != null, "the collection ran after");
                AuctionLedger.same(before, w.live(), "answered");
                until(() -> Pg.one(w.url, "SELECT count(*) FROM characters c, unnest(c.inv_item, c.inv_amount) u (i, a) WHERE u.i = " + COINS
                        + " AND u.a = 50 AND c.id = " + AuctionWorlds.character("friend")) == 1, "the joint save once the operation answered");
                Map<Integer, Long> stored = AuctionLedger.stored(w.url);
                w.logOutAll();
                AuctionLedger.same(stored, AuctionLedger.stored(w.url), "stored");
            }
        }
    }
}
