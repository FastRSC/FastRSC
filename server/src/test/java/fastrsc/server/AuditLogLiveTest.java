package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.audit.AuditTool;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Regions;
import fastrsc.server.model.Shop;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Packets;
import fastrsc.server.protocol.Inbound;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A live world's audit log and the store's rows of what passed between characters (docs/item-integrity.md §14.6):
 * deliberate deviations (design §2, D-audit-log, D-handover-rows).
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class AuditLogLiveTest {

    private static final int COINS = 10;
    private static final int BRONZE_PICKAXE = 156;

    /** A character whose cache holds the key "poison" cannot be written: its update fails a check, which is no outage. */
    private static final String UNWRITABLE = "CREATE OR REPLACE FUNCTION unwritable() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
            + " IF EXISTS (SELECT 1 FROM cache_keys k WHERE k.name = 'poison' AND k.id = ANY (NEW.cache_key)) THEN"
            + " RAISE EXCEPTION 'unwritable' USING ERRCODE = '23514'; END IF; RETURN NEW; END $$";

    private static String character(String name) {
        return "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = '" + name + "')";
    }

    private static long writer(LiveWorld world, String name) throws Exception {
        return world.one("SELECT xmin::text::bigint FROM characters WHERE id = " + character(name));
    }

    private static boolean stored(LiveWorld world, String name, String key) throws Exception {
        return world.one("SELECT count(*) FROM characters c JOIN cache_keys k ON k.id = ANY (c.cache_key) WHERE k.name = '" + key
                + "' AND c.id = " + character(name)) == 1;
    }

    private static Packets packets(LiveWorld world) throws Exception {
        Field f = GameServer.class.getDeclaredField("playerTick");
        f.setAccessible(true);
        return ((fastrsc.server.player.PlayerTick) f.get(world.server)).packets();
    }

    /** {@code Trades.performTrade} of {@code a}'s item for {@code b}'s, as the second accept of both runs it. */
    private static void trade(LiveWorld world, Player a, Item mine, Player b, Item theirs) throws Exception {
        Packets packets = packets(world);
        Field f = Packets.class.getDeclaredField("trades");
        f.setAccessible(true);
        Object trades = f.get(packets);
        Method perform = trades.getClass().getDeclaredMethod("performTrade", Player.class, Player.class);
        perform.setAccessible(true);
        a.trade.recipient = b;
        b.trade.recipient = a;
        a.trade.offer.add(mine);
        b.trade.offer.add(theirs);
        perform.invoke(trades, a, b);
    }

    /** The log's lines so far, each split at its tabs. */
    private static List<String[]> lines(Path dir) throws Exception {
        List<String[]> out = new ArrayList<>();
        try (var files = Files.list(dir.resolve("logs").resolve("audit"))) {
            for (Path p : files.filter(p -> p.toString().endsWith(".audit")).sorted().toList()) {
                for (String s : Files.readAllLines(p, StandardCharsets.ISO_8859_1)) {
                    out.add(s.split("\t", -1));
                }
            }
        }
        return out;
    }

    /** The lines of {@code kind} whose character is {@code name}, where the column {@code at} is {@code value}. */
    private static List<String[]> lines(Path dir, String kind, String name, int at, String value) throws Exception {
        return lines(dir).stream().filter(c -> c[0].equals(kind) && c.length > at && c[5].equals(name) && c[at].equals(value)).toList();
    }

    private static String tool(Path dir, String... command) throws Exception {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        List<String> args = new ArrayList<>(List.of(dir.resolve("logs").resolve("audit").toString(), "live"));
        args.addAll(List.of(command));
        assertEquals(0, AuditTool.run(args.toArray(String[]::new), new PrintStream(b, true, StandardCharsets.UTF_8)));
        return b.toString(StandardCharsets.UTF_8);
    }

    @Test
    void a_trade_a_drop_and_take_and_a_shop_sale_and_buy_are_in_the_log_and_stored_with_the_takers_save(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of("audit_movements", "true"),
                new LiveWorld.Character("left", 10, 120, 648), new LiveWorld.Character("right", 10, 121, 648));
                LiveWorld.Client a = world.logIn("left");
                LiveWorld.Client b = world.logIn("right")) {
            Player left = world.online("left");
            Player right = world.online("right");
            Packets packets = packets(world);
            assertTrue(lines(dir).stream().anyMatch(c -> c[0].equals("B")), "the boot's line");

            world.call(() -> {
                packets.items().inventoryAdd(left, BRONZE_PICKAXE, 1, false, true);
                packets.items().inventoryAdd(right, COINS, 10_000, false, true);
                trade(world, left, new Item(BRONZE_PICKAXE, 1, false, false), right, new Item(COINS, 20, false, false));
                return null;
            });
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM handovers WHERE cause = 'trade'") == 2, "the trade's rows");
            assertEquals(writer(world, "left"), writer(world, "right"), "one transaction wrote both");
            assertEquals(writer(world, "right"), world.one("SELECT xmin::text::bigint FROM handovers WHERE item_id = " + BRONZE_PICKAXE
                    + " AND amount = 1 AND giver = " + character("left") + " AND taker = " + character("right")), "the pickaxe's row with it");
            assertEquals(writer(world, "left"), world.one("SELECT xmin::text::bigint FROM handovers WHERE item_id = " + COINS
                    + " AND amount = 20 AND giver = " + character("right") + " AND taker = " + character("left")), "the coins' row too");
            List<String[]> gave = lines(dir, "H", "left", 10, "trade");
            List<String[]> got = lines(dir, "H", "right", 10, "trade");
            assertEquals(2, gave.size());
            assertEquals(2, got.size());
            String pair = gave.get(0)[11];
            assertNotEquals("0", pair);
            assertTrue(gave.stream().anyMatch(c -> c[7].equals("" + BRONZE_PICKAXE) && c[9].equals("-1") && c[11].equals(pair)));
            assertTrue(gave.stream().anyMatch(c -> c[7].equals("" + COINS) && c[9].equals("20") && c[11].equals(pair)));
            assertTrue(got.stream().anyMatch(c -> c[7].equals("" + BRONZE_PICKAXE) && c[9].equals("1") && c[11].equals(pair)));
            assertTrue(got.stream().anyMatch(c -> c[7].equals("" + COINS) && c[9].equals("-20") && c[11].equals(pair)));
            LiveWorld.waitFor(() -> !lines(dir, "A", "left", 6, "committed").isEmpty() && !lines(dir, "A", "right", 6, "committed").isEmpty(),
                    "both answers");
            String[] taken = lines(dir, "T", "left", 6, "save").getFirst();
            assertNotEquals("0", taken[7], "the trade's saves are a cluster");
            assertEquals(taken[7], lines(dir, "T", "right", 6, "save").getFirst()[7]);
            assertEquals(2, taken[8].split(",").length);
            assertTrue(lines(dir).stream().anyMatch(c -> c[0].equals("M") && c[5].equals("left") && c[7].equals("" + BRONZE_PICKAXE)
                    && c[9].equals("-1") && c[11].equals("0")), "the funnel's line of the pickaxe leaving left's pack");

            world.call(() -> {
                int slot = right.inventory.size() - 1;
                packets.items().dropObject(right, slot, right.inventory.get(slot), true);
                GroundItem g = world.server.world().regions.items(Regions.regionOf(right.x, right.y)).stream()
                        .filter(i -> i.id == BRONZE_PICKAXE && i.from == right.source).findFirst().orElseThrow();
                packets.items().groundItemTake(left, g);
                return null;
            });
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM handovers WHERE cause = 'take'") == 1, "the take's row");
            assertEquals(writer(world, "left"), world.one("SELECT xmin::text::bigint FROM handovers WHERE cause = 'take' AND giver = "
                    + character("right") + " AND taker = " + character("left")), "in the transaction of the taker's save");
            assertEquals(writer(world, "left"), writer(world, "right"), "which is the giver's too");
            String[] drop = lines(dir, "H", "right", 10, "drop").getFirst();
            String[] take = lines(dir, "H", "left", 10, "take").getFirst();
            assertEquals("-1", drop[9]);
            assertEquals("1", take[9]);
            assertEquals(drop[11], take[11], "the ground item's number on both");

            Shop shop = new Shop(true, 1000, 100, 100, 1);
            world.call(() -> {
                left.shop = shop;
                right.shop = shop;
                packets.handle(left, new Inbound.Shop(Inbound.Op.SHOP_SELL, BRONZE_PICKAXE, 0, 0, 1));
                packets.handle(right, new Inbound.Shop(Inbound.Op.SHOP_BUY, BRONZE_PICKAXE, 0, 0, 1));
                return null;
            });
            assertTrue(world.<Boolean>of("right", p -> p.inventory.stream().anyMatch(i -> i.id == BRONZE_PICKAXE)), "right bought it");
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM handovers WHERE cause = 'shop-buy'") == 1, "the purchase's row");
            assertEquals(writer(world, "right"), world.one("SELECT xmin::text::bigint FROM handovers WHERE cause = 'shop-buy' AND giver = "
                    + character("left") + " AND taker = " + character("right")));
            String[] sale = lines(dir, "H", "left", 10, "shop-sale").getFirst();
            String[] buy = lines(dir, "H", "right", 10, "shop-buy").getFirst();
            assertEquals("-1", sale[9]);
            assertEquals("1", buy[9]);
            assertEquals(sale[11], buy[11], "the sale's number on both");

            LiveWorld.waitFor(() -> lines(dir, "A", "right", 6, "committed").size() >= 3, "the last save's answer");
            String trace = tool(dir, "trace", "right", "" + BRONZE_PICKAXE);
            assertTrue(trace.contains("trade") && trace.contains("shop-buy") && trace.contains("from ") && trace.contains("[stored]"), trace);
            String conserve = tool(dir, "conserve", "" + BRONZE_PICKAXE);
            assertTrue(conserve.contains("passed between characters: 3"), conserve);
            assertTrue(conserve.contains("duplicates (stored for the taker, not for the giver): 0"), conserve);
            assertTrue(conserve.contains("made less used up, the hand-overs taken out: 1"), conserve);
            assertTrue(tool(dir, "check", "right").contains(" 0 that the logged changes do not explain"));

            // A change past every funnel: the next save's sum is off by it, and the check names it.
            world.call(() -> {
                right.inventory.add(new Item(COINS + 1, 7, false, false));
                world.server.world().queueSave.accept(right);
                return null;
            });
            int answers = lines(dir, "A", "right", 6, "committed").size();
            LiveWorld.waitFor(() -> lines(dir, "A", "right", 6, "committed").size() > answers, "the save after it");
            String check = tool(dir, "check", "right");
            assertTrue(check.contains("+7 of item " + (COINS + 1) + " in the inventory was not logged"), check);
        }
        assertTrue(lines(dir).getLast()[0].equals("Z"), "the clean stop's line");
    }

    @Test
    void the_lines_a_save_covers_are_in_the_file_before_its_commit(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("left", 10, 120, 648),
                new LiveWorld.Character("right", 10, 121, 648));
                LiveWorld.Client a = world.logIn("left");
                LiveWorld.Client b = world.logIn("right")) {
            Player left = world.online("left");
            Player right = world.online("right");
            try (Connection lock = world.sql()) {
                // The saves' update of left's row, which checks its holder, waits behind this lock: their transaction is sent
                // and cannot commit.
                lock.setAutoCommit(false);
                try (Statement s = lock.createStatement()) {
                    s.execute("SELECT 1 FROM characters WHERE id = " + character("left") + " FOR UPDATE");
                }
                world.call(() -> {
                    left.inventory.add(new Item(BRONZE_PICKAXE, 1, false, false));
                    right.inventory.add(new Item(COINS, 20, false, false));
                    left.cache.put("traded", 1);
                    trade(world, left, new Item(BRONZE_PICKAXE, 1, false, false), right, new Item(COINS, 20, false, false));
                    return null;
                });
                LiveWorld.waitFor(() -> !lines(dir, "T", "left", 6, "save").isEmpty(), "the save taken");
                assertEquals(2, lines(dir, "H", "left", 10, "trade").size(), "the trade's lines are in the file");
                assertEquals(2, lines(dir, "H", "right", 10, "trade").size());
                assertTrue(lines(dir, "A", "left", 6, "committed").isEmpty(), "and nothing is committed");
                assertTrue(!stored(world, "left", "traded"));
                assertEquals(0, world.one("SELECT count(*) FROM handovers"));
                lock.commit();
            }
            LiveWorld.waitFor(() -> stored(world, "left", "traded"), "the save committed");
            assertEquals(2, world.one("SELECT count(*) FROM handovers"));
        }
    }

    @Test
    void a_hand_over_with_a_character_that_cannot_be_saved_is_flagged_until_its_save_goes_through(@TempDir Path dir) throws Exception {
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
                left.inventory.add(new Item(BRONZE_PICKAXE, 1, false, false));
                right.inventory.add(new Item(COINS, 20, false, false));
                trade(world, left, new Item(BRONZE_PICKAXE, 1, false, false), right, new Item(COINS, 20, false, false));
                return null;
            });
            LiveWorld.waitFor(() -> lines(dir, "F", "left", 12, "possible-duplicate").size() == 1
                    && lines(dir, "F", "left", 12, "possible-loss").size() == 1, "left's two flagged lines");
            String[] gave = lines(dir, "F", "left", 12, "possible-duplicate").getFirst();
            String[] got = lines(dir, "F", "left", 12, "possible-loss").getFirst();
            assertEquals("" + BRONZE_PICKAXE, gave[7]);
            assertEquals("-1", gave[9]);
            assertEquals("" + COINS, got[7]);
            assertEquals("20", got[9]);
            String cluster = gave[13];
            assertEquals(cluster, lines(dir, "T", "left", 6, "save").getFirst()[7]);
            LiveWorld.waitFor(() -> lines(dir).stream().anyMatch(c -> c[0].equals("C") && c[4].equals(cluster) && c[5].equals("split")),
                    "the split's line");
            assertEquals(1, lines(dir, "A", "right", 6, "committed").size(), "right is saved");
            assertTrue(lines(dir, "A", "left", 6, "refused").getFirst()[8].contains("unwritable"), "left's refusal with its reason");
            assertEquals(1, world.one("SELECT count(*) FROM handovers WHERE taker = " + character("right")), "right's gain has its row");
            assertEquals(0, world.one("SELECT count(*) FROM handovers WHERE taker = " + character("left")), "left's waits for its save");
            String open = tool(dir, "cluster", cluster);
            assertTrue(open.contains("2 flagged, 2 not settled"), open);
            assertTrue(open.contains("take 1 of " + BRONZE_PICKAXE + " back from right"), open);
            assertTrue(open.contains("give 20 of " + COINS + " back to left"), open);

            world.exec("DROP TRIGGER unwritable ON characters");
            LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM handovers WHERE taker = " + character("left")) == 1,
                    "left's row once its save goes through");
            LiveWorld.waitFor(() -> !lines(dir, "A", "left", 6, "committed").isEmpty(), "left's answer");
            String settled = tool(dir, "cluster", cluster);
            assertTrue(settled.contains("2 flagged, 0 not settled"), settled);
        }
    }

    /**
     * An auction house operation writes its player's partner too (a hand-over between them in the tick); a partner whose
     * session was lost alone is left out, the operation landing: the partner's answer line, and its side of their
     * hand-over flagged, as a joint save's member that could not be saved is.
     */
    @Test
    void an_auction_operation_that_lands_without_a_partner_flags_the_partners_side(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new LiveWorld.Character("left", 10, 152, 502),
                new LiveWorld.Character("right", 10, 152, 503));
                LiveWorld.Client a = world.logIn("left");
                LiveWorld.Client b = world.logIn("right")) {
            Player left = world.online("left");
            Player right = world.online("right");
            // Another holder of the right character's row: its next write finds its session lost.
            world.exec("UPDATE characters SET holder = holder + 1000 WHERE id = " + character("right"));
            world.call(() -> {
                var g = world.server.world();
                left.inventory.add(new Item(BRONZE_PICKAXE, 1, false, false));
                left.inventory.add(new Item(COINS, 20, false, false));
                g.passed(right, left, COINS, false, 20, "trade", 99);
                g.saveTogether.accept(left, right);
                g.market.addNewAuctionItemTask(left, BRONZE_PICKAXE, 1, 100);
                // The auction house's pass before the save pass, as between ticks.
                g.market.process();
                return null;
            });
            LiveWorld.waitFor(() -> lines(dir, "F", "right", 12, "possible-duplicate").size() == 1, "right's side flagged");
            String[] gave = lines(dir, "F", "right", 12, "possible-duplicate").getFirst();
            assertEquals("" + COINS, gave[7]);
            assertEquals("-20", gave[9]);
            String cluster = gave[13];
            assertEquals(1, lines(dir, "A", "right", 6, "session-lost").stream().filter(c -> c[7].equals(cluster)).count(),
                    "right's answer in the operation's cluster");
            assertEquals(1, lines(dir, "A", "left", 6, "committed").stream().filter(c -> c[7].equals(cluster)).count(),
                    "left's operation landed");
            assertEquals(1, world.one("SELECT count(*) FROM auctions"));
        }
    }
}
