package fastrsc.backbone.engine;

import static fastrsc.backbone.engine.AuctionWorlds.ARROWS;
import static fastrsc.backbone.engine.AuctionWorlds.COINS;
import static fastrsc.backbone.engine.AuctionWorlds.give;
import static fastrsc.backbone.engine.AuctionWorlds.player;
import static fastrsc.backbone.engine.AuctionWorlds.until;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.StaffAuctions;
import fastrsc.backbone.admin.TestActors;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.testing.AuctionLedger;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.StaffRules;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A staff member's delete of an auction listing from the website (docs/staff-pages.md, Auction house) on a running Cabbage
 * world over Postgres and its bus: handed to the world, made there as the in-game "[Staff] Delete Item" makes one, the
 * listing's items a claim of its seller's, once whatever the deliveries; refused for a handle read before the listing
 * changed, below the capability, and while no world of the realm is live. Raced against a purchase, a cancel and the
 * in-game delete (the store's removal an expiry makes too, which no listing reaches: {@code Listing.TIME_LIMIT}), and a
 * world's restart: made once or not at all, every item counted once ({@link AuctionLedger}). Needs {@code
 * -Dfastrsc.dataRoot}.
 */
class StaffAuctionsTest {

    private static final String REALM = Fixtures.KIMCHI;

    private static StaffActor staff(String url, String name, int group) {
        Pg.exec(url, "UPDATE users SET rank = " + group + " WHERE id = (SELECT user_id FROM accounts WHERE username = '" + name + "')");
        long user = Pg.one(url, "SELECT user_id FROM accounts WHERE username = '" + name + "'");
        return TestActors.of(user, name, group);
    }

    private static String id() {
        return UUID.randomUUID().toString();
    }

    private static StaffAuctions.Outcome settled(StaffAuctions a, StaffActor s, String id) throws Exception {
        until(() -> a.outcome(s, id).done(), "the delete " + id + " answered");
        return a.outcome(s, id);
    }

    private static long held(Player p, int id) {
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

    /** The handle of the newest listing, as the page reads it. */
    private static String newest(StaffAuctions a) {
        return a.listings(REALM).getLast().handle();
    }

    private static long removals(String url) {
        return Pg.one(url, "SELECT count(*) FROM auction_claims WHERE explanation LIKE 'Removed by%'");
    }

    private static void list(AuctionWorlds w, String name, int item, int amount, int price) throws Exception {
        w.on(1, g -> {
            g.market.addNewAuctionItemTask(player(g, name), item, amount, price);
            return null;
        });
        w.untilIdle();
        int id = latest(w.url);
        until(() -> w.on(1, g -> g.market.auctionItems().stream().anyMatch(l -> l.auctionId() == id)), "listing " + id + " cached");
    }

    @Test
    void a_delete_is_made_once_by_the_world_as_the_in_game_delete_makes_it(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
            give(url, "seller", ARROWS, 100, false);
            give(url, "buyer", COINS, 10_000, false);
        }, "seller", "buyer", "heron", "wren"); Operator op = w.operator(Files.createDirectories(logs.resolve("op")))) {
            StaffAuctions auctions = op.staffAuctions();
            StaffActor heron = staff(w.url, "heron", StaffRules.MOD);
            StaffActor wren = staff(w.url, "wren", StaffRules.USER);
            w.logIn(1, "seller");
            w.logIn(1, "buyer");
            Map<Integer, Long> before = w.live();
            list(w, "seller", ARROWS, 30, 300);
            List<StaffAuctions.Listing> shown = auctions.listings(REALM);
            assertEquals(1, shown.size());
            assertEquals(new StaffAuctions.Listing(shown.getFirst().handle(), ARROWS, 30, 300, "seller"), shown.getFirst());
            assertEquals(List.of(), auctions.listings(Fixtures.RADIUM), "a realm without the auction house lists nothing");

            String handle = shown.getFirst().handle();
            assertThrows(Accounts.Refused.class, () -> auctions.delete(wren, id(), REALM, handle), "a player may not");
            assertEquals(0, Pg.one(w.url, "SELECT count(*) FROM staff_auction_ops"), "nothing stored for a refusal");

            String asked = id();
            StaffAuctions.Outcome o = auctions.delete(heron, asked, REALM, handle);
            o = o.done() ? o : settled(auctions, heron, asked);
            assertEquals("applied", o.status(), o.line());
            assertEquals("Item has been removed from Auctions. Returned to collections for: seller", o.line());
            assertEquals(1, (int) o.world());
            w.untilIdle();
            assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE sold_out"));
            assertEquals(List.of(), auctions.listings(REALM));
            assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE explanation LIKE 'Removed by%heron' AND item_id = " + ARROWS
                    + " AND amount = 30 AND NOT claimed"), "what was left a claim of the seller's, as the in-game delete leaves it");
            assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM staff_actions WHERE action = 'auction_delete' AND issuer = 'heron'"
                    + " AND detail->>'request' = '" + asked + "' AND (detail->>'amount')::int = 30"), "audited once");
            int deleted = latest(w.url);
            until(() -> w.on(1, g -> g.market.auctionItems().stream().noneMatch(l -> l.auctionId() == deleted)),
                    "off the world's own listings");
            AuctionLedger.same(before, w.live(), "deleted");

            // Asked again under its id, or the order delivered twice: answered as before, made once.
            assertEquals("applied", auctions.delete(heron, asked, REALM, handle).status());
            op.deployment().bus().announce(Message.of(1, Wire.STAFF, Wire.staff(new Wire.Staff("",
                    new StaffOrder.AuctionDelete(asked, 1, "heron", StaffRules.MOD, latest(w.url), 1)))));
            Thread.sleep(1_500);
            w.untilIdle();
            assertEquals(1, removals(w.url), "a repeated order removes nothing more");
            assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM staff_actions WHERE action = 'auction_delete'"));

            // A handle read before a purchase changed the listing finds none.
            list(w, "seller", ARROWS, 10, 100);
            String old = newest(auctions);
            int bought = latest(w.url);
            w.on(1, g -> {
                g.market.addBuyAuctionItemTask(player(g, "buyer"), bought, 4);
                return null;
            });
            w.untilIdle();
            Accounts.Refused stale = assertThrows(Accounts.Refused.class, () -> auctions.delete(heron, id(), REALM, old));
            assertEquals("the listing has changed or is gone", stale.getMessage());
            assertEquals(1, removals(w.url));

            // The seller collects what the delete returned.
            w.on(1, g -> {
                g.market.addPlayerCollectItemsTask(player(g, "seller"));
                return null;
            });
            w.untilIdle();
            assertEquals(0, Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE explanation LIKE 'Removed by%' AND NOT claimed"));
            AuctionLedger.same(before, w.live(), "collected");
        }
    }

    /**
     * Rounds of a delete from the website at once with a purchase of half a listing, its seller's cancel, or a moderator's
     * in-game delete, half the rounds with the other first: each listing taken off once, by one of them, or bought from
     * and the delete refused as changed; every item counted once after every round.
     */
    @Test
    void a_delete_racing_a_purchase_a_cancel_or_another_removal_is_made_once_or_not_at_all(@TempDir Path logs) throws Exception {
        int rounds = 9;
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> {
            give(url, "seller", ARROWS, 1_000, false);
            give(url, "buyer", COINS, 100_000, false);
            Pg.exec(url, "UPDATE users SET rank = " + StaffRules.MOD + " WHERE id = (SELECT user_id FROM accounts WHERE username = 'mod')");
        }, "seller", "buyer", "mod", "heron"); Operator op = w.operator(Files.createDirectories(logs.resolve("op")))) {
            StaffAuctions auctions = op.staffAuctions();
            StaffActor heron = staff(w.url, "heron", StaffRules.MOD);
            w.logIn(1, "seller");
            w.logIn(1, "buyer");
            w.logIn(1, "mod");
            Map<Integer, Long> before = w.live();
            for (int round = 0; round < rounds; round++) {
                int kind = round % 3;
                list(w, "seller", ARROWS, 10, 100);
                int listing = latest(w.url);
                String handle = newest(auctions);
                long removed = removals(w.url);
                long byHeron = Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE explanation LIKE 'Removed by%heron'");
                long bought = w.with("buyer", p -> held(p, ARROWS));
                long kept = w.with("seller", p -> held(p, ARROWS));
                Runnable other = () -> {
                    try {
                        w.on(1, g -> {
                            switch (kind) {
                                case 0 -> g.market.addBuyAuctionItemTask(player(g, "buyer"), listing, 5);
                                case 1 -> g.market.addCancelAuctionItemTask(player(g, "seller"), listing);
                                default -> g.market.addModeratorDeleteItemTask(player(g, "mod"), listing);
                            }
                            return null;
                        });
                    } catch (Exception e) {
                        throw new IllegalStateException(e);
                    }
                };
                String asked = id();
                boolean otherFirst = round % 2 == 0;
                CompletableFuture<Void> raced;
                StaffAuctions.Outcome o;
                if (otherFirst) {
                    raced = CompletableFuture.runAsync(other);
                    o = auctions.delete(heron, asked, REALM, handle);
                } else {
                    o = auctions.delete(heron, asked, REALM, handle);
                    raced = CompletableFuture.runAsync(other);
                }
                raced.join();
                o = o.done() ? o : settled(auctions, heron, asked);
                w.untilIdle();
                String at = "round " + round + " (" + List.of("purchase", "cancel", "in-game delete").get(kind) + "): " + o.line();
                boolean made = o.status().equals("applied");
                long nowBought = w.with("buyer", p -> held(p, ARROWS)) - bought;
                long nowKept = w.with("seller", p -> held(p, ARROWS)) - kept;
                long nowRemoved = removals(w.url) - removed;
                switch (kind) {
                    case 0 -> {
                        assertEquals(made ? 0 : 5, nowBought, at);
                        assertEquals(made ? 1 : 0, nowRemoved, at);
                        if (!made) {
                            assertEquals("The listing has changed", o.line(), at);
                        }
                    }
                    case 1 -> {
                        assertEquals(made ? 0 : 10, nowKept, at);
                        assertEquals(made ? 1 : 0, nowRemoved, at);
                    }
                    default -> {
                        assertEquals(1, nowRemoved, at + ": one removal, the website's or the game's");
                        assertEquals(made ? 1 : 0, Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE explanation LIKE 'Removed by%heron'")
                                - byHeron, at);
                        if (!made) {
                            assertEquals("This item is sold out!", o.line(), at);
                        }
                    }
                }
                if (made) {
                    assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM staff_actions WHERE action = 'auction_delete' AND detail->>'request' = '"
                            + asked + "'"), at);
                }
                AuctionLedger.same(before, w.live(), at);
                if (kind == 0 && !made) {
                    // What the purchase left is deleted from a handle read again.
                    StaffAuctions.Outcome rest = auctions.delete(heron, asked = id(), REALM, newest(auctions));
                    rest = rest.done() ? rest : settled(auctions, heron, asked);
                    assertEquals("applied", rest.status(), at);
                    w.untilIdle();
                }
                assertEquals(1, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE id = " + listing + " AND sold_out"), at);
            }
            assertEquals(Pg.one(w.url, "SELECT count(*) FROM staff_auction_ops WHERE status = 'applied'"),
                    Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE explanation LIKE 'Removed by%heron'"), "one claim a delete made");
            w.on(1, g -> {
                g.market.addPlayerCollectItemsTask(player(g, "seller"));
                return null;
            });
            w.untilIdle();
            AuctionLedger.same(before, w.live(), "every claim collected");
        }
    }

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

    /**
     * A delete the world is making when it stops is made once: by that world, or not at all and then by the world booted
     * after, an order delivered again there removing nothing more. While no world of the realm is live a delete is refused
     * ("world offline"), and one posted to a world that went down is refused by the website's sweep, never made later.
     */
    @Test
    void a_delete_across_a_world_restart_is_made_once_and_none_is_made_while_the_world_is_down(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.boot(logs, 1, url -> give(url, "seller", ARROWS, 100, false), "seller", "heron");
                Operator op = w.operator(Files.createDirectories(logs.resolve("op")))) {
            StaffAuctions auctions = op.staffAuctions();
            StaffActor heron = staff(w.url, "heron", StaffRules.MOD);
            w.logIn(1, "seller");
            list(w, "seller", ARROWS, 10, 100);
            list(w, "seller", ARROWS, 20, 100);
            Map<Integer, Long> stored = AuctionLedger.stored(w.url);
            List<StaffAuctions.Listing> two = auctions.listings(REALM);
            int first = latest(w.url) - 1;

            // The world's removal waits on the listing's lock while the world stops; the lock let go during the stop.
            String asked = id();
            try (Connection held = lock(w.url, "SELECT * FROM auctions WHERE id = " + first + " FOR UPDATE")) {
                assertEquals("pending", auctions.delete(heron, asked, REALM, two.getFirst().handle()).status());
                until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock'"
                        + " AND datname = current_database()") > 0, "the world's removal waiting on the test's lock");
                CompletableFuture<Void> letGo = CompletableFuture.runAsync(() -> {
                    try {
                        Thread.sleep(2_000);
                        held.rollback();
                    } catch (Exception e) {
                        throw new IllegalStateException(e);
                    }
                });
                w.restart();
                letGo.join();
            }
            String status = auctions.outcome(heron, asked).status();
            if (status.equals("pending")) {
                // Not made by the world that stopped: the sweep posts it to the world booted since.
                Pg.exec(w.url, "UPDATE staff_auction_ops SET updated_at = now() - interval '1 minute'");
                auctions.sweep(System.err::println);
                status = settled(auctions, heron, asked).status();
            }
            assertEquals("applied", status, auctions.outcome(heron, asked).line());
            op.deployment().bus().announce(Message.of(1, Wire.STAFF, Wire.staff(new Wire.Staff("",
                    new StaffOrder.AuctionDelete(asked, 1, "heron", StaffRules.MOD, first, 1)))));
            Thread.sleep(1_500);
            assertEquals(1, removals(w.url), "made once across the restart");
            AuctionLedger.same(stored, AuctionLedger.stored(w.url), "across the restart");

            // The world down: refused at once; one posted before it went down, refused by the sweep.
            String second = auctions.listings(REALM).getFirst().handle();
            int last = latest(w.url);
            w.worlds.close();
            Accounts.Refused offline = assertThrows(Accounts.Refused.class, () -> auctions.delete(heron, id(), REALM, second));
            assertEquals("world offline", offline.getMessage());
            String lost = id();
            Pg.exec(w.url, "INSERT INTO staff_auction_ops (request_id, realm, auction_id, version, op, issuer_user, issuer_name, issuer_group,"
                    + " status, world, instance, updated_at) SELECT '" + lost + "'::uuid, r.id, " + last + ", 1, 'delete', " + heron.userId()
                    + ", 'heron', " + StaffRules.MOD + ", 'pending', 1, 1, now() - interval '1 minute' FROM realms r WHERE r.name = '" + REALM + "'");
            auctions.sweep(System.err::println);
            assertEquals("refused", auctions.outcome(heron, lost).status());
            assertEquals("world offline", auctions.outcome(heron, lost).line());
            assertEquals(1, removals(w.url));
            assertEquals(0, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE id = " + last + " AND sold_out"), "the listing as it was");
            AuctionLedger.same(stored, AuctionLedger.stored(w.url), "the world down");
        }
    }
}
