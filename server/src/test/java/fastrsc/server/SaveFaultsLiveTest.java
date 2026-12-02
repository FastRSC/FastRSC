package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.Statement;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The saves of a live world on its Postgres (docs/item-integrity.md, F1 to F8). A trade's two saves are one transaction,
 * and a save asked for while another is being written is taken after it:
 * deliberate deviations (design §2, D-joint-saves, D-forced-save-retaken).
 * A save the store refuses is asked again and does not keep its partner's from being written, and a stop asks again too:
 * deliberate deviations (design §2, D-failed-save-retried, D-stop-saves-retried).
 * An auction house operation's rows commit with its player's character, in one transaction:
 * a deliberate deviation (design §2, D-auction-operations).
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class SaveFaultsLiveTest {

    private static final int COINS = 10;
    private static final int BRONZE_PICKAXE = 156;

    /** A character whose cache holds the key "poison" cannot be written: its update fails a check, which is no outage. */
    private static final String UNWRITABLE = "CREATE OR REPLACE FUNCTION unwritable() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
            + " IF EXISTS (SELECT 1 FROM cache_keys k WHERE k.name = 'poison' AND k.id = ANY (NEW.cache_key)) THEN"
            + " RAISE EXCEPTION 'unwritable' USING ERRCODE = '23514'; END IF; RETURN NEW; END $$";

    private static String character(String name) {
        return "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = '" + name + "')";
    }

    /** The transaction that last wrote the character's head row. */
    private static long writer(LiveWorld world, String name) throws Exception {
        return world.one("SELECT xmin::text::bigint FROM characters WHERE id = " + character(name));
    }

    private static boolean stored(LiveWorld world, String name, String key) throws Exception {
        return world.one("SELECT count(*) FROM characters c JOIN cache_keys k ON k.id = ANY (c.cache_key) WHERE k.name = '" + key
                + "' AND c.id = " + character(name)) == 1;
    }

    private static long items(LiveWorld world, String name, int container, int id) throws Exception {
        String from = container == 0 ? "characters c, unnest(c.inv_item, c.inv_amount) u (i, a) WHERE c.id = "
                : container == 1 ? "characters c, unnest(c.eq_item, c.eq_amount) u (i, a) WHERE c.id = "
                : "character_banks b, unnest(b.item, b.amount) u (i, a) WHERE b.character_id = ";
        return world.one("SELECT coalesce(sum(u.a), 0) FROM " + from + character(name) + " AND u.i = " + id);
    }

    @Test
    void a_trades_saves_are_one_transaction_taken_after_a_save_still_being_written(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("left", 10, 120, 648),
                new LiveWorld.Character("right", 10, 121, 648));
                LiveWorld.Client a = world.logIn("left");
                LiveWorld.Client b = world.logIn("right")) {
            Player left = world.online("left");
            Player right = world.online("right");
            Logins logins = (Logins) world.server.world().bankPins;
            try (Connection lock = world.sql()) {
                // The save's update of the character's row, which checks its holder, waits behind this lock: left's autosave
                // is being written for as long as it is held.
                lock.setAutoCommit(false);
                try (Statement s = lock.createStatement()) {
                    s.execute("SELECT 1 FROM characters WHERE id = " + character("left") + " FOR UPDATE");
                }
                world.call(() -> {
                    left.cache.put("before", 1);
                    left.saving = true;
                    logins.queuePeriodicSave(left);
                    return null;
                });
                Thread.sleep(1_500);
                world.call(() -> {
                    left.cache.put("traded", 1);
                    right.cache.put("traded", 1);
                    world.server.world().saveTogether.accept(left, right);
                    return null;
                });
                Thread.sleep(2_000);
                assertTrue(!stored(world, "right", "traded"), "right's save waits for left's, which is still being written");
                lock.commit();
            }
            LiveWorld.waitFor(() -> stored(world, "left", "traded") && stored(world, "right", "traded"), "both saved after the trade");
            assertEquals(writer(world, "left"), writer(world, "right"), "one transaction wrote both");
            assertTrue(stored(world, "left", "before"));
        }
    }

    @Test
    void a_save_the_store_refuses_is_asked_again_and_its_partners_is_written(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("left", 10, 120, 648),
                new LiveWorld.Character("right", 10, 121, 648));
                LiveWorld.Client a = world.logIn("left");
                LiveWorld.Client b = world.logIn("right")) {
            Player left = world.online("left");
            Player right = world.online("right");
            world.exec(UNWRITABLE);
            world.exec("CREATE TRIGGER unwritable BEFORE UPDATE ON characters FOR EACH ROW EXECUTE FUNCTION unwritable()");
            world.call(() -> {
                left.cache.put("poison", 1);
                left.cache.put("traded", 1);
                right.cache.put("traded", 1);
                world.server.world().saveTogether.accept(left, right);
                return null;
            });
            LiveWorld.waitFor(() -> stored(world, "right", "traded"), "right saved though left cannot be");
            LiveWorld.waitFor(() -> world.log().contains("ALERT could not save left"), "the alert");
            assertTrue(!stored(world, "left", "traded"));
            assertTrue(world.call(() -> left.saving), "no other save is queued for left meanwhile");
            world.exec("DROP TRIGGER unwritable ON characters");
            LiveWorld.waitFor(() -> stored(world, "left", "traded") && stored(world, "left", "poison"), "left saved once it can be");
            LiveWorld.waitFor(() -> world.log().contains("saved left after its save had failed"), "the all-clear");
        }
    }

    @Test
    void a_stop_asks_again_for_a_refused_save_and_names_who_is_left_unsaved(@TempDir Path dir) throws Exception {
        LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("left", 10, 120, 648),
                new LiveWorld.Character("right", 10, 121, 648));
        try (LiveWorld.Client a = world.logIn("left"); LiveWorld.Client b = world.logIn("right")) {
            Player left = world.online("left");
            Player right = world.online("right");
            world.exec(UNWRITABLE);
            world.exec("CREATE TRIGGER unwritable BEFORE UPDATE ON characters FOR EACH ROW EXECUTE FUNCTION unwritable()");
            world.call(() -> {
                left.cache.put("poison", 1);
                right.cache.put("stopped", 1);
                return null;
            });
        } finally {
            world.close();
        }
        assertTrue(stored(world, "right", "stopped"));
        String log = world.log();
        assertTrue(log.contains("ALERT stopped with 1 of 2 characters unsaved"), log);
        assertTrue(log.contains(": left"), log);
    }

    /** The transactions that wrote the character's row, and that wrote an auction row, as a log of each write's id. */
    private static final String WRITES = "CREATE TABLE writes (xid bigint, what text);"
            + " CREATE FUNCTION logged() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
            + " INSERT INTO writes VALUES (txid_current(), TG_TABLE_NAME || ' ' || NEW.id); RETURN NEW; END $$;"
            + " CREATE TRIGGER logged AFTER INSERT OR UPDATE ON characters FOR EACH ROW EXECUTE FUNCTION logged();"
            + " CREATE TRIGGER logged AFTER INSERT OR UPDATE ON auctions FOR EACH ROW EXECUTE FUNCTION logged();"
            + " CREATE TRIGGER logged AFTER INSERT OR UPDATE ON auction_claims FOR EACH ROW EXECUTE FUNCTION logged()";

    /** Whether a transaction wrote both the auction row and the character. */
    private static boolean together(LiveWorld world, String row, String name) throws Exception {
        return world.one("SELECT count(*) FROM writes a JOIN writes c ON c.xid = a.xid WHERE a.what = '" + row + "' AND c.what = 'characters ' || "
                + character(name)) > 0;
    }

    @Test
    void an_auction_operations_rows_commit_with_its_players_character(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of("spawn_auction_npcs", "true"),
                new LiveWorld.Character("seller", 10, 120, 648), new LiveWorld.Character("buyer", 10, 121, 648));
                LiveWorld.Client a = world.logIn("seller");
                LiveWorld.Client b = world.logIn("buyer")) {
            world.exec(WRITES);
            Player seller = world.online("seller");
            Player buyer = world.online("buyer");
            var market = world.server.world().market;
            world.call(() -> {
                seller.inventory.add(new Item(BRONZE_PICKAXE, 1, false, false));
                buyer.inventory.add(new Item(COINS, 500, false, false));
                market.addNewAuctionItemTask(seller, BRONZE_PICKAXE, 1, 100);
                return null;
            });
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM auctions WHERE id = 1 AND NOT sold_out") == 1, "the listing stored");
            assertTrue(together(world, "auctions 1", "seller"), "the listing and the seller are one transaction");

            world.call(() -> {
                market.addBuyAuctionItemTask(buyer, 1, 1);
                return null;
            });
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM auctions WHERE id = 1 AND sold_out") == 1, "the sale stored");
            assertTrue(together(world, "auctions 1", "buyer"), "the sold listing and the buyer are one transaction");
            assertTrue(together(world, "auction_claims 1", "buyer"), "with the seller's claim");
            assertEquals(1, items(world, "buyer", 0, BRONZE_PICKAXE));
            assertEquals(400, items(world, "buyer", 0, COINS));

            world.call(() -> {
                market.addPlayerCollectItemsTask(seller);
                return null;
            });
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM auction_claims WHERE id = 1 AND claimed") == 1, "the collection stored");
            assertTrue(world.one("SELECT count(*) FROM writes a JOIN writes c ON c.xid = a.xid WHERE a.what = 'auction_claims 1'"
                    + " AND c.what = 'characters ' || " + character("seller") + " AND a.xid = (SELECT max(xid) FROM writes"
                    + " WHERE what = 'auction_claims 1')") == 1, "the claimed row and the seller are one transaction");
            assertEquals(100, items(world, "seller", 2, COINS), "the seller's bank is stored with the coins");

            world.call(() -> {
                seller.inventory.add(new Item(BRONZE_PICKAXE, 1, false, false));
                market.addNewAuctionItemTask(seller, BRONZE_PICKAXE, 1, 100);
                return null;
            });
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM auctions WHERE id = 2") == 1, "the second listing stored");
            world.call(() -> {
                market.addCancelAuctionItemTask(seller, 2);
                return null;
            });
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM auctions WHERE id = 2 AND cancelled") == 1, "the cancel stored");
            assertTrue(world.one("SELECT count(*) FROM writes a JOIN writes c ON c.xid = a.xid WHERE a.what = 'auctions 2'"
                    + " AND c.what = 'characters ' || " + character("seller") + " AND a.xid = (SELECT max(xid) FROM writes"
                    + " WHERE what = 'auctions 2')") == 1, "the cancelled listing and the seller are one transaction");

            // A sale the database refuses, its pickaxe returned once the inventory and the bank have filled: into a claim,
            // the claim and the seller one transaction.
            world.exec("CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.price = 777 THEN"
                    + " RAISE EXCEPTION 'refused' USING ERRCODE = '23514'; END IF; RETURN NEW; END $$;"
                    + " CREATE TRIGGER refuse BEFORE INSERT ON auctions FOR EACH ROW EXECUTE FUNCTION refuse()");
            try (java.sql.Connection held = world.sql()) {
                held.setAutoCommit(false);
                try (var st = held.createStatement()) {
                    st.executeQuery("SELECT * FROM auction_book FOR UPDATE").close();
                }
                world.call(() -> {
                    market.addNewAuctionItemTask(seller, BRONZE_PICKAXE, 1, 777);
                    return null;
                });
                LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock'"
                        + " AND datname = current_database()") > 0, "the sale waiting on the book");
                world.call(() -> {
                    while (seller.inventory.size() < 30) {
                        seller.inventory.add(new Item(87, 1, false, false));
                    }
                    for (int i = 0; i < 2_000; i++) {
                        seller.bank.add(new Item(2_000 + i, 1, false, false));
                    }
                    return null;
                });
                held.rollback();
            }
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM auction_claims WHERE explanation = 'Returned'") == 1, "the return stored");
            assertTrue(world.one("SELECT count(*) FROM writes a JOIN writes c ON c.xid = a.xid WHERE a.what = 'auction_claims ' ||"
                    + " (SELECT id FROM auction_claims WHERE explanation = 'Returned') AND c.what = 'characters ' || " + character("seller"))
                    == 1, "the returned claim and the seller are one transaction");
        }
    }
}
