package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.time.Duration;
import java.util.Properties;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What a Cabbage world's death leaves of an auction house operation (docs/auction-house.md §5), killed ({@code SIGKILL})
 * in docs/item-integrity.md's kill-test style: after a run of lost answers, while coins are held, and with a hand-over in
 * the same pass ({@link AuctionOperationDeathTest} kills each operation at each point). The database holds exactly the operation's before
 * or its after, each coin and pickaxe stored once ({@link KilledWorld#stored(int)}: every character's, the listings',
 * the claims'). One transaction per operation, what it paid held until it answers:
 * a deliberate deviation (design §2, D-auction-operations).
 * Needs {@code -Dfastrsc.dataRoot} and the deployment's jar ({@code :backbone:fatJar}).
 */
class AuctionDeathTest {

    static final int COINS = KilledWorld.COINS;
    static final int PICKAXE = KilledWorld.BRONZE_PICKAXE;
    /** In Varrock's east bank, by an auction clerk and the bankers. */
    private static final int X = 152;
    private static final int Y = 502;
    /** The exchange wait between two of a player's auction actions (InterfaceOptionHandler.java:311, :323, :332), with room. */
    static final Duration EXCHANGE = Duration.ofMillis(3_500);

    private static final int TRADE_REQUEST = 142;
    private static final int TRADE_OFFER = 46;
    private static final int TRADE_ACCEPT = 55;
    private static final int TRADE_CONFIRM = 104;

    static Connection lock(String url, String sql) throws Exception {
        Properties p = new Properties();
        p.setProperty("user", "postgres");
        Connection c = DriverManager.getConnection(url, p);
        c.setAutoCommit(false);
        try (Statement s = c.createStatement()) {
            s.executeQuery(sql).close();
        }
        return c;
    }

    /** The world with a seller and a buyer by an auction clerk, over 100 total levels (Auctioneers.java:49). */
    static KilledWorld world(Path dir, boolean proxied, String... more) throws Exception {
        String[] names = new String[2 + more.length];
        names[0] = "seller";
        names[1] = "buyer";
        System.arraycopy(more, 0, names, 2, more.length);
        KilledWorld w = KilledWorld.of(dir, KilledWorld.CABBAGE, names);
        if (proxied) {
            w.proxied();
        }
        for (String n : names) {
            w.at(n, X, Y).skill(n, KilledWorld.ATTACK, 99, 99);
        }
        w.give("seller", PICKAXE, 1).give("buyer", COINS, 100);
        Pg.exec(w.url, "INSERT INTO auction_book SELECT id, 1, 1 FROM realms WHERE name = 'cabbage'");
        return w;
    }

    static void waiting(KilledWorld w) throws Exception {
        w.until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock' AND datname = current_database()")
                > 0, "an operation waiting on the test's lock");
    }

    /**
     * The buyer killed while its purchase waits in the database: the coins it paid are held aside, in no container, so
     * its death drops none of them; the purchase then lands, and every coin is the seller's claim.
     */
    @Test
    void a_death_while_coins_are_held_drops_none_of_them(@TempDir Path dir) throws Exception {
        try (KilledWorld w = world(dir, false, "admin")) {
            w.group("admin", 1).boot();
            long coins = w.stored(COINS);
            // Each from an address of its own, as a world takes few from one address.
            Client seller = w.logIn("seller", "127.0.0.2");
            Client buyer = w.logIn("buyer", "127.0.0.3");
            Client admin = w.logIn("admin", "127.0.0.4");
            w.openAuction(seller);
            w.openAuction(buyer);
            w.pass(EXCHANGE);
            w.auction(seller, 1, PICKAXE, 1, 100);
            w.until(() -> Pg.one(w.url, "SELECT count(*) FROM auctions") == 1, "listed");
            w.pass(EXCHANGE);
            try (Connection held = lock(w.url, "SELECT * FROM auctions WHERE id = 1 FOR UPDATE")) {
                w.auction(buyer, 0, 1, 1);
                waiting(w);
                w.command(admin, "kill buyer");
                w.died(buyer);
                w.pass(Duration.ofSeconds(2));
                assertNull(admin.seen.lying(COINS), "no coins on the ground: they are held, not carried");
                held.rollback();
            }
            w.until(() -> Pg.one(w.url, "SELECT count(*) FROM auctions WHERE sold_out") == 1, "the purchase landed");
            w.logOut(buyer, "buyer");
            w.logOut(seller, "seller");
            w.logOut(admin, "admin");
            assertEquals(1, w.stored("buyer", PICKAXE));
            assertEquals(100, Pg.one(w.url, "SELECT coalesce(sum(amount), 0) FROM auction_claims WHERE item_id = " + COINS + " AND NOT claimed"));
            assertEquals(coins, w.stored(COINS), "every coin stored once");
            assertTrue(w.stored("buyer", COINS) == 0, "the buyer paid them");
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class HandOver {
        /**
         * A trade hands the seller the buyer's coins and, in the same tick, the seller lists its pickaxe. Live, a save pass
         * between the tick and the auction house's next pass most often saves the trade first; where none does, the listing's
         * transaction writes the buyer too, as the trade's joint save would
         * ({@code SharedAuctionTest#a_hand_over_then_an_operation_in_one_pass_write_both_players_in_its_transaction} drives
         * that order). Killed while the listing waits or just after its commit, either way: the coins stored once, the
         * buyer's counted with the rest, the seller and the buyer both before the trade or both after it, and the trade's
         * hand-over row exactly when the seller's coins are.
         */
        @Test
        void a_hand_over_then_an_operation_in_one_pass_are_stored_together(@TempDir Path dir) throws Exception {
            for (boolean committed : new boolean[] {false, true}) {
                String what = committed ? "killed after the listing's commit" : "killed while the listing waits";
                try (KilledWorld w = world(dir.resolve("handover-" + committed), false).boot()) {
                    long coins = w.stored(COINS);
                    long picks = w.stored(PICKAXE);
                    Client seller = w.logIn("seller", "127.0.0.2");
                    Client buyer = w.logIn("buyer", "127.0.0.3");
                    w.openAuction(seller);
                    w.pass(EXCHANGE);
                    buyer.send(TRADE_REQUEST, KilledWorld.shorts(w.index(seller)));
                    w.pass(Duration.ofSeconds(1));
                    seller.send(TRADE_REQUEST, KilledWorld.shorts(w.index(buyer)));
                    w.pass(Duration.ofSeconds(2));
                    buyer.send(TRADE_OFFER, KilledWorld.offer(COINS, 100));
                    w.pass(Duration.ofSeconds(2));
                    buyer.send(TRADE_ACCEPT);
                    seller.send(TRADE_ACCEPT);
                    w.pass(Duration.ofSeconds(2));
                    buyer.send(TRADE_CONFIRM);
                    w.pass(Duration.ofSeconds(1));
                    Connection held = committed ? null : lock(w.url, "SELECT * FROM auction_book FOR UPDATE");
                    try {
                        // The seller's confirm ends the trade, and its listing follows in the same write, so the same tick.
                        seller.send(TRADE_CONFIRM);
                        w.auction(seller, 1, PICKAXE, 1, 100);
                        if (committed) {
                            w.until(() -> Pg.one(w.url, "SELECT count(*) FROM auctions") == 1, what + ": committed");
                        } else {
                            waiting(w);
                        }
                        w.kill();
                    } finally {
                        if (held != null) {
                            held.rollback();
                            held.close();
                        }
                    }
                    assertEquals(committed ? 1 : 0, Pg.one(w.url, "SELECT count(*) FROM auctions"), what);
                    assertEquals(coins, w.stored(COINS), what + ": the coins stored once, the buyer's counted");
                    assertEquals(picks, w.stored(PICKAXE), what + ": the pickaxe stored once");
                    long gained = w.stored("seller", COINS);
                    assertTrue(gained == 0 || gained == 100, what + ": the seller before the trade or after it");
                    assertEquals(100 - gained, w.stored("buyer", COINS), what + ": the buyer with it");
                    assertEquals(gained == 100 ? 1 : 0, Pg.one(w.url, "SELECT count(*) FROM handovers WHERE cause = 'trade'"),
                            what + ": the trade's hand-over row with the seller's gain");
                    if (committed) {
                        assertEquals(100, gained, what + ": a listing committed is the seller after the trade");
                    }
                }
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class LostAnswers {
        /**
         * Lost answers, again and again while the world cannot reach the database, then the world killed while it holds the
         * purchase's coins: the database holds the purchase's after if it landed, its before if not.
         */
        @Test
        void a_run_of_lost_answers_then_a_death_leaves_the_before_or_the_after(@TempDir Path dir) throws Exception {
            for (boolean landed : new boolean[] {true, false}) {
                try (KilledWorld w = world(dir.resolve("landed-" + landed), true).boot()) {
                    long coins = w.stored(COINS);
                    long picks = w.stored(PICKAXE);
                    Client seller = w.logIn("seller");
                    Client buyer = w.logIn("buyer");
                    w.openAuction(seller);
                    w.openAuction(buyer);
                    w.pass(EXCHANGE);
                    w.auction(seller, 1, PICKAXE, 1, 100);
                    w.until(() -> Pg.one(w.url, "SELECT count(*) FROM auctions") == 1, "listed");
                    w.pass(EXCHANGE);
                    Pg.exec(w.url, "CREATE FUNCTION slow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_sleep(1.5); RETURN NEW; END $$");
                    Pg.exec(w.url, landed
                            ? "CREATE CONSTRAINT TRIGGER slow AFTER INSERT OR UPDATE ON auction_marks DEFERRABLE INITIALLY DEFERRED FOR EACH ROW"
                                    + " EXECUTE FUNCTION slow()"
                            : "CREATE TRIGGER slow BEFORE INSERT OR UPDATE ON auction_marks FOR EACH ROW EXECUTE FUNCTION slow()");
                    w.auction(buyer, 0, 1, 1);
                    w.until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()")
                            == 1, "the purchase in the database");
                    w.proxy.partition();
                    w.until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()")
                            == 0, "the database done with it");
                    Pg.exec(w.url, "DROP TRIGGER slow ON auction_marks");
                    // The world asks every two seconds whether it landed and cannot be told.
                    w.pass(Duration.ofSeconds(6));
                    w.kill();
                    w.proxy.heal();
                    String what = landed ? "landed, then killed" : "not landed, then killed";
                    assertEquals(landed ? 1 : 0, Pg.one(w.url, "SELECT count(*) FROM auctions WHERE sold_out"), what);
                    assertEquals(landed ? 1 : 0, w.stored("buyer", PICKAXE), what + ": the buyer as the purchase left it or found it");
                    assertEquals(landed ? 0 : 100, w.stored("buyer", COINS), what);
                    assertEquals(coins, w.stored(COINS), what + ": the coins stored once");
                    assertEquals(picks, w.stored(PICKAXE), what + ": the pickaxe stored once");
                }
            }
        }
    }
}
