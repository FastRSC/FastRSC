package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.testing.AuctionLedger;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Every auction house packet's hostile forms on a Cabbage world (docs/hardening.md's approach; docs/auction-house.md
 * §7): amounts of 0, negative and at {@code int}'s edges, prices whose product with an amount would pass {@code int},
 * noted, stackable and unstackable items, an item gone by the time its task runs, listing ids that do not exist or are
 * gone, another's listing, and packets repeated in one tick and across ticks. After each, the conservation invariant
 * ({@link AuctionLedger}): every item id's count across the players, what an operation holds, the listings and the
 * claims, unchanged. Each operation one transaction: a deliberate deviation (design §2, D-auction-operations).
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class AuctionPacketsLiveTest {

    private static final int COINS = 10;
    private static final int ARROWS = 11;
    private static final int PICKAXE = 156;
    private static final int OPTIONS = 199;
    private static final int AUCTION = 10;
    private static final int BUY = 0;
    private static final int SELL = 1;
    private static final int CANCEL = 2;
    private static final int MOD_DELETE = 5;
    /** A listing's price near int's limit, which the buyer's coins, at int's limit less a purchase, still cover. */
    private static final int EDGE = Integer.MAX_VALUE - 1_000;

    private static void auction(LiveWorld.Client c, int action, int... ints) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(AUCTION);
        d.writeByte(action);
        for (int v : ints) {
            d.writeInt(v);
        }
        c.send(OPTIONS, b.toByteArray());
    }

    /** What the world holds: both players' containers and what they hold aside, and the house as stored. */
    private static Map<Integer, Long> ledger(LiveWorld world) throws Exception {
        Map<Integer, Long> players = world.call(() -> AuctionLedger.players(List.of(player(world, "seller"), player(world, "buyer"))));
        return AuctionLedger.sum(players, AuctionLedger.house(world.database.url()));
    }

    private static Player player(LiveWorld world, String name) {
        return world.server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
    }

    /** The house open to the player, over 100 total levels, past the exchange wait (InterfaceOptionHandler.java:266-335). */
    private static void ready(LiveWorld world, String name) throws Exception {
        world.of(name, p -> {
            p.attributes.put("auctionhouse", true);
            p.maxLevel[0] = 99;
            p.lastExchangeTime = -1_000_000L;
            return null;
        });
    }

    private static long held(LiveWorld world, String name, int id) throws Exception {
        return world.of(name, p -> {
            long n = 0;
            for (Item i : p.inventory) {
                n += i.id == id ? i.amount : 0;
            }
            for (Item i : p.bank) {
                n += i.id == id ? i.amount : 0;
            }
            return n;
        });
    }

    /** One action after the exchange wait: sent, then two ticks for its packet and the pass that runs its task. */
    private static void act(LiveWorld world, LiveWorld.Client c, String name, int action, int... ints) throws Exception {
        ready(world, name);
        auction(c, action, ints);
        world.ticks(3);
    }

    private static long listings(LiveWorld world) throws Exception {
        return world.one("SELECT count(*) FROM auctions WHERE NOT sold_out");
    }

    /** A Cabbage world under the test capability: the game thread waits for the store, so each answer is upstream's order. */
    private static final Map<String, String> TEST_MODE = Map.of("test_capability", "true", "boot_seed", "1", "not_built", "contain");

    @Test
    void every_auction_packets_hostile_forms_move_nothing_they_should_not(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "rsccabbage.conf", TEST_MODE, new LiveWorld.Character("seller", 10, 152, 502),
                new LiveWorld.Character("buyer", 10, 152, 503));
                LiveWorld.Client s = world.logIn("seller");
                LiveWorld.Client b = world.logIn("buyer")) {
            world.call(() -> {
                Player seller = player(world, "seller");
                Player buyer = player(world, "buyer");
                for (int i = 0; i < 4; i++) {
                    seller.inventory.add(new Item(PICKAXE, 1, false, false));
                }
                seller.inventory.add(new Item(PICKAXE, 5, true, false));
                seller.inventory.add(new Item(ARROWS, 1_000, false, false));
                seller.inventory.add(new Item(COINS, 7, false, false));
                buyer.inventory.add(new Item(COINS, Integer.MAX_VALUE, false, false));
                return null;
            });
            Map<Integer, Long> before = ledger(world);

            // Sales: amounts and prices under 1, coins, an id with no definition, more than is held.
            for (int[] sale : new int[][] {{PICKAXE, 0, 10}, {PICKAXE, -5, 10}, {PICKAXE, Integer.MIN_VALUE, 10}, {PICKAXE, 1, 0},
                    {PICKAXE, 1, -1}, {PICKAXE, 1, Integer.MIN_VALUE}, {COINS, 1, 10}, {-1, 1, 10}, {99_999, 1, 10},
                    {PICKAXE, Integer.MAX_VALUE, 10}, {PICKAXE, 10, 10}}) {
                act(world, s, "seller", SELL, sale);
                assertEquals(0, listings(world), "sale " + java.util.Arrays.toString(sale) + " listed nothing");
                AuctionLedger.same(before, ledger(world), "sale " + java.util.Arrays.toString(sale));
            }
            String said = s.text();
            assertTrue(said.contains("Amount must be greater than zero"), "an amount under 1 refused");
            assertTrue(said.contains("Price must be greater than zero"), "a price under 1 refused");
            assertTrue(said.contains("You cannot sell that item on auction house!"), "coins refused");
            assertFalse(s.closed(), "nothing hostile ends the seller's session");

            // An item gone by the time its task runs: asked for, then dropped in the same pass, before the market's.
            world.of("seller", p -> {
                p.attributes.put("auctionhouse", true);
                world.server.world().market.addNewAuctionItemTask(p, PICKAXE, 9, 10);
                p.inventory.removeIf(i -> i.id == PICKAXE && !i.noted);
                return null;
            });
            world.ticks(2);
            assertEquals(0, listings(world), "a sale of what the seller no longer holds lists nothing");
            world.of("seller", p -> {
                for (int i = 0; i < 4; i++) {
                    p.inventory.add(new Item(PICKAXE, 1, false, false));
                }
                return null;
            });

            // Noted, stackable and unstackable items, each a part of what is held; a price whose product with the amount
            // passes int.
            act(world, s, "seller", SELL, PICKAXE, 3, 300);
            act(world, s, "seller", SELL, ARROWS, 250, 2_500);
            act(world, s, "seller", SELL, PICKAXE, 2, EDGE);
            act(world, s, "seller", SELL, PICKAXE, 3, 30);
            assertEquals(4, listings(world));
            assertEquals(1, held(world, "seller", PICKAXE), "a note's three, the rest of the note, then three of four in slots");
            assertEquals(List.of("156 3 300", "11 250 2500", "156 2 " + EDGE, "156 3 30"), world.call(() -> {
                try (var c = world.sql(); var st = c.createStatement(); var rs = st.executeQuery("SELECT item_id, amount_left, price FROM"
                        + " auctions ORDER BY id")) {
                    List<String> rows = new java.util.ArrayList<>();
                    while (rs.next()) {
                        rows.add(rs.getInt(1) + " " + rs.getInt(2) + " " + rs.getInt(3));
                    }
                    return rows;
                }
            }));
            AuctionLedger.same(before, ledger(world), "four listings");

            // Purchases: amounts under 1, ids that do not exist, the seller's own, amounts past what is left.
            for (int[] buy : new int[][] {{1, 0}, {1, -1}, {1, Integer.MIN_VALUE}, {-1, 1}, {0, 1}, {99_999, 1}}) {
                act(world, b, "buyer", BUY, buy);
                AuctionLedger.same(before, ledger(world), "purchase " + java.util.Arrays.toString(buy));
            }
            act(world, s, "seller", BUY, 2, 1);
            assertTrue(s.text().contains("You can't buy your own object"), "the seller's own listing refused");
            assertTrue(b.text().contains("Invalid amount"), "an amount under 1 refused");
            assertTrue(b.text().contains("This item is sold out!"), "an id that does not exist is sold out");
            assertEquals(0, held(world, "buyer", PICKAXE));

            // Past what is left: capped, three at 100 each; again, gone.
            act(world, b, "buyer", BUY, 1, Integer.MAX_VALUE);
            assertEquals(3, held(world, "buyer", PICKAXE), "capped at what is left");
            assertEquals(Integer.MAX_VALUE - 300L, held(world, "buyer", COINS));
            act(world, b, "buyer", BUY, 1, 1);
            assertEquals(3, held(world, "buyer", PICKAXE), "a listing gone sells nothing more");
            AuctionLedger.same(before, ledger(world), "bought what was left, then again");

            // Both of a listing priced near int's limit: its share, worked in a long, is the whole odd price, where upstream's
            // price for each rounds a coin off, a deliberate deviation (design §2, D-auction-price-share).
            act(world, b, "buyer", BUY, 3, 2);
            assertEquals(5, held(world, "buyer", PICKAXE));
            assertEquals(Integer.MAX_VALUE - 300L - EDGE, held(world, "buyer", COINS));
            AuctionLedger.same(before, ledger(world), "bought at int's edge");

            // Cancels: an id that does not exist, another's, one gone; a moderator's delete by a player; the seller's own.
            for (int id : new int[] {-1, 0, 99_999, 1, 3, 2, 4}) {
                act(world, b, "buyer", CANCEL, id);
                AuctionLedger.same(before, ledger(world), "cancel " + id);
            }
            assertEquals(2, listings(world), "none of them cancelled: the arrows and the three pickaxes still listed");
            act(world, s, "seller", CANCEL, 4);
            assertEquals(4, held(world, "seller", PICKAXE), "the seller's own cancel: its three back");
            act(world, b, "buyer", MOD_DELETE, 2);
            assertTrue(b.text().contains("Unable to remove auction"), "a player's moderator delete refused");
            assertEquals(1, listings(world), "only the arrows still listed");
            AuctionLedger.same(before, ledger(world), "the cancels and the delete");

            // Repeated: two purchases in one write, one tick: the second waits out the exchange wait, refused. The buyer
            // given coins for them first, from outside the house.
            world.of("buyer", p -> {
                { Item c = p.inventory.stream().filter(i -> i.id == COINS).findFirst().orElseThrow(); c.setAmount(c.amount + 10_000); }
                return null;
            });
            before = ledger(world);
            ready(world, "buyer");
            ByteArrayOutputStream twice = new ByteArrayOutputStream();
            for (int i = 0; i < 2; i++) {
                ByteArrayOutputStream p = new ByteArrayOutputStream();
                DataOutputStream d = new DataOutputStream(p);
                d.writeByte(AUCTION);
                d.writeByte(BUY);
                d.writeInt(2);
                d.writeInt(100);
                twice.write(LiveLoadTest.frame(OPTIONS, p.toByteArray()));
            }
            b.socket.getOutputStream().write(twice.toByteArray());
            b.socket.getOutputStream().flush();
            world.ticks(3);
            assertTrue(b.text().contains("You are acting too quickly, please wait 3 seconds."), "the second refused");
            assertEquals(100 + 5, held(world, "buyer", ARROWS) + held(world, "buyer", PICKAXE), "the first bought 100 arrows");
            AuctionLedger.same(before, ledger(world), "two purchases in one tick");

            // Across ticks, each past the wait: both run, in order; the last of the listing sold once.
            act(world, b, "buyer", BUY, 2, 100);
            act(world, b, "buyer", BUY, 2, 100);
            assertEquals(250, held(world, "buyer", ARROWS), "what was left, once");
            assertEquals(0, listings(world));
            AuctionLedger.same(before, ledger(world), "purchases across ticks");

            // The seller collects every sale's coins into the bank.
            world.call(() -> {
                world.server.world().market.addPlayerCollectItemsTask(player(world, "seller"));
                return null;
            });
            world.ticks(2);
            assertEquals(7 + 300 + (long) EDGE + 2_500, held(world, "seller", COINS), "a bank stack past int's limit and the rest");
            AuctionLedger.same(before, ledger(world), "collected");
            // Under the test capability every answer is applied in upstream's order and the containers are checked
            // against the ones its transaction wrote, a mismatch stopping the pass with this line.
            String log = world.log();
            assertFalse(log.contains("ALERT market"), "no operation failed, and the containers were always the ones its transaction wrote");
        }
    }

    /**
     * A buy, a sale and a cancel are refused in a trade or a duel, at the packet and when the task runs, so nothing
     * leaves an offer from under it; upstream takes them, and the trade's end then removes the other side's whole offer
     * and gives nothing back, a deliberate deviation (design §2, U170).
     */
    @Test
    void an_auction_action_in_a_trade_or_a_duel_moves_nothing(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "rsccabbage.conf", TEST_MODE, new LiveWorld.Character("seller", 10, 152, 502),
                new LiveWorld.Character("buyer", 10, 152, 503));
                LiveWorld.Client s = world.logIn("seller");
                LiveWorld.Client b = world.logIn("buyer")) {
            world.call(() -> {
                player(world, "seller").inventory.add(new Item(PICKAXE, 1, false, false));
                player(world, "buyer").inventory.add(new Item(COINS, 1_000, false, false));
                return null;
            });
            act(world, s, "seller", SELL, PICKAXE, 1, 100);
            assertEquals(1, listings(world));
            world.call(() -> {
                player(world, "seller").inventory.add(new Item(PICKAXE, 1, false, false));
                return null;
            });
            Map<Integer, Long> before = ledger(world);
            for (boolean duel : new boolean[] {false, true}) {
                world.of("seller", p -> {
                    if (duel) {
                        p.duel.active = true;
                    } else {
                        p.trade.active = true;
                    }
                    return null;
                });
                world.of("buyer", p -> {
                    if (duel) {
                        p.duel.active = true;
                    } else {
                        p.trade.active = true;
                    }
                    return null;
                });
                act(world, s, "seller", SELL, PICKAXE, 1, 100);
                act(world, s, "seller", CANCEL, 1);
                act(world, b, "buyer", BUY, 1, 1);
                assertEquals(1, listings(world), (duel ? "in a duel" : "in a trade") + ": no sale, no cancel, no purchase");
                assertEquals(1, held(world, "seller", PICKAXE));
                AuctionLedger.same(before, ledger(world), duel ? "in a duel" : "in a trade");
                world.of("seller", p -> {
                    p.trade.active = false;
                    p.duel.active = false;
                    return null;
                });
                world.of("buyer", p -> {
                    p.trade.active = false;
                    p.duel.active = false;
                    return null;
                });
            }
            // Asked before the trade opened, run after: refused when it runs.
            world.of("seller", p -> {
                world.server.world().market.addNewAuctionItemTask(p, PICKAXE, 1, 100);
                p.trade.active = true;
                return null;
            });
            world.ticks(2);
            assertEquals(1, listings(world), "a sale queued before the trade opened");
            assertEquals(1, held(world, "seller", PICKAXE));
            AuctionLedger.same(before, ledger(world), "queued before the trade");
        }
    }

    /**
     * A purchase and a cancel for a client that cannot show the item (its highest item id below it) go to the bank: upstream
     * adds it to the inventory, which drops it to the ground, a deliberate deviation (design §2, U171).
     */
    @Test
    void an_item_the_client_cannot_show_goes_to_the_bank(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "rsccabbage.conf", TEST_MODE, new LiveWorld.Character("seller", 10, 152, 502),
                new LiveWorld.Character("buyer", 10, 152, 503))) {
            world.maxItemId = PICKAXE - 1;
            try (LiveWorld.Client s = world.logIn("seller");
                    LiveWorld.Client b = world.logIn("buyer")) {
                world.call(() -> {
                    for (int i = 0; i < 2; i++) {
                        player(world, "seller").inventory.add(new Item(PICKAXE, 1, false, false));
                    }
                    player(world, "buyer").inventory.add(new Item(COINS, 1_000, false, false));
                    return null;
                });
                Map<Integer, Long> before = ledger(world);
                act(world, s, "seller", SELL, PICKAXE, 1, 100);
                act(world, s, "seller", SELL, PICKAXE, 1, 100);
                act(world, b, "buyer", BUY, 1, 1);
                act(world, s, "seller", CANCEL, 2);
                assertEquals(1L, (long) world.of("buyer", p -> p.bank.stream().filter(i -> i.id == PICKAXE).mapToLong(i -> i.amount).sum()),
                        "bought into the bank");
                assertEquals(1L, (long) world.of("seller", p -> p.bank.stream().filter(i -> i.id == PICKAXE).mapToLong(i -> i.amount).sum()),
                        "cancelled into the bank");
                assertTrue(b.text().contains("The item has been added to your bank."));
                assertFalse(b.text().contains("drops to the ground") || s.text().contains("drops to the ground"), "nothing to the ground");
                AuctionLedger.same(before, ledger(world), "bought and cancelled");
                assertFalse(world.log().contains("ALERT market"));
            }
        }
    }

    /**
     * A sale of all but one of a pickaxe and a note of 2^31-1 more: the note is taken in part and the listing holds what
     * was taken. Upstream's sum wraps past 2^31-1 and takes the note whole, a deliberate deviation (design §2, U172).
     */
    @Test
    void a_sale_past_two_stacks_worth_takes_what_it_lists(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "rsccabbage.conf", TEST_MODE, new LiveWorld.Character("seller", 10, 152, 502));
                LiveWorld.Client s = world.logIn("seller")) {
            world.call(() -> {
                Player seller = player(world, "seller");
                seller.inventory.add(new Item(PICKAXE, 1, false, false));
                seller.inventory.add(new Item(PICKAXE, Integer.MAX_VALUE, true, false));
                return null;
            });
            Map<Integer, Long> before = world.call(() -> AuctionLedger.sum(AuctionLedger.players(List.of(player(world, "seller"))),
                    AuctionLedger.house(world.database.url())));
            act(world, s, "seller", SELL, PICKAXE, Integer.MAX_VALUE, 10);
            assertEquals(Integer.MAX_VALUE, world.one("SELECT amount FROM auctions"));
            assertEquals(1, held(world, "seller", PICKAXE), "one of the note left");
            AuctionLedger.same(before, world.call(() -> AuctionLedger.sum(AuctionLedger.players(List.of(player(world, "seller"))),
                    AuctionLedger.house(world.database.url()))), "listed");
        }
    }
}
