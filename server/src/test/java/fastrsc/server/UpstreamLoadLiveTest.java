package fastrsc.server;

import static fastrsc.server.UpstreamExploitsLiveTest.await;
import static fastrsc.server.UpstreamExploitsLiveTest.count;
import static fastrsc.server.UpstreamExploitsLiveTest.player;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Security;
import fastrsc.server.market.AuctionStore;
import fastrsc.server.market.Market;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.io.DataInputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Proxy;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The exploit hunt's load findings against upstream's code, each now bounded: live worlds over sockets as the custom
 * client, the flood sent as the hunt sent it. Needs {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class UpstreamLoadLiveTest {

    /** A flood of {@code opcode} for {@code ms}, within max_packets_per_second (100). */
    static int flood(LiveWorld.Client c, long ms, int opcode, byte... payload) throws Exception {
        long end = System.nanoTime() + ms * 1_000_000L;
        int sent = 0;
        while (System.nanoTime() < end) {
            c.send(opcode, payload);
            sent++;
            Thread.sleep(15);
        }
        return sent;
    }

    /**
     * A wrong sleepword answer past five warns the moderators once a word shown, not for each answer more while the
     * next word waits: a deliberate deviation (design §2, D-sleepword-warnings). Upstream warns and writes a log row per
     * packet (SleepHandler.java:95-100). Uranium, which has fatigue.
     */
    static final class SleepwordWarnings {
        @Test
        void a_flood_of_wrong_answers_warns_once_a_word(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of("warn_excessive_captcha_failure", "true",
                    "sleepword_check_generated", "true"),
                    new LiveWorld.Character("sleeper", 10, 120, 648), new LiveWorld.Character("watcher", 2, 121, 648));
                    LiveWorld.Client c = w.logIn("sleeper");
                    LiveWorld.Client m = w.logIn("watcher")) {
                w.of("sleeper", p -> {
                    w.server.world().sleep.enterSleep(p);
                    return null;
                });
                w.ticks(3);
                int sent = flood(c, 3_000, 45, "wrongword\n".getBytes(StandardCharsets.ISO_8859_1));
                w.ticks(3);
                assertFalse(c.closed(), "the flooder within the packet limit");
                int tries = w.of("sleeper", p -> p.incorrectSleepTries);
                assertTrue(tries > 50, "each answer counted, as upstream's: " + tries + " of " + sent);
                int warned = count(m.text(), "has failed sleeping captcha");
                assertTrue(warned >= 1 && warned <= 3, warned + " warnings for " + sent + " answers");
            }
        }
    }

    /** {@code w}'s security settings, each call counted by its name. */
    static Map<String, AtomicInteger> countSecurity(LiveWorld w) throws Exception {
        Map<String, AtomicInteger> calls = new java.util.concurrent.ConcurrentHashMap<>();
        w.call(() -> {
            Security real = w.server.world().security;
            w.server.world().security = (Security) Proxy.newProxyInstance(Security.class.getClassLoader(), new Class<?>[] {Security.class},
                    (proxy, method, args) -> {
                        calls.computeIfAbsent(method.getName(), k -> new AtomicInteger()).incrementAndGet();
                        try {
                            return method.invoke(real, args);
                        } catch (InvocationTargetException e) {
                            throw e.getCause();
                        }
                    });
            return null;
        });
        return calls;
    }

    static int calls(Map<String, AtomicInteger> calls, String name) {
        AtomicInteger n = calls.get(name);
        return n == null ? 0 : n.get();
    }

    /**
     * The recovery and details screens and a recovery change's cancel, each answered at most once every {@code
     * security_change_interval_seconds}, none of them reading the store:
     * a deliberate deviation (design §2, D-security-screen-rate). Upstream reads the store per packet
     * (SecuritySettingsHandler.java:43-84). Uranium.
     */
    static final class SecurityScreens {
        @Test
        void screen_floods_read_the_store_once_an_interval(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of("security_change_interval_seconds", "30"),
                    new LiveWorld.Character("asker", 10, 120, 648));
                    LiveWorld.Client c = w.logIn("asker")) {
                await(() -> w.call(() -> w.server.world().gameTime() - player(w, "asker").currentLogin > 2_500), "the session's first seconds", 20_000);
                Map<String, AtomicInteger> calls = countSecurity(w);
                int sent = flood(c, 1_000, 197);
                sent += flood(c, 1_000, 196);
                sent += flood(c, 1_000, 247);
                w.ticks(3);
                assertFalse(c.closed(), "the flooder within the packet limit");
                assertTrue(w.<Boolean>of("asker", p -> p.changingRecovery), "the recovery screen, once");
                assertEquals(1, calls(calls, "recoveryScreen"), sent + " sent");
                assertEquals(1, calls(calls, "cancelRecoveryChange"));
                assertEquals(1, calls(calls, "detailsScreen"));
            }
        }

        /** An honest player's second ask, past the interval, is read as upstream's. */
        @Test
        void a_screen_asked_again_after_the_interval_is_read(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of("security_change_interval_seconds", "1"),
                    new LiveWorld.Character("asker", 10, 120, 648));
                    LiveWorld.Client c = w.logIn("asker")) {
                await(() -> w.call(() -> w.server.world().gameTime() - player(w, "asker").currentLogin > 2_500), "the session's first seconds", 20_000);
                Map<String, AtomicInteger> calls = countSecurity(w);
                c.send(197);
                await(() -> calls(calls, "recoveryScreen") == 1, "the first read", 20_000);
                w.ticks((int) Math.ceil(1_000.0 / w.server.world().gameTick) + 1);
                c.send(197);
                await(() -> calls(calls, "recoveryScreen") == 2, "the second read", 20_000);
            }
        }
    }

    /**
     * A login packet past {@code login_reads_per_second} from its host is closed unread, its RSA block not decrypted:
     * a deliberate deviation (design §2, D-login-read-rate). Upstream decrypts every one before its rate is counted
     * (LoginPacketHandler.java:149, :486, LoginRequest.java:172-174). Uranium.
     */
    static final class LoginReadRate {
        /** The first byte answered to a login from {@code from}, -1 for a close unanswered. */
        static int login(LiveWorld w, String name, String from) throws Exception {
            try (Socket sock = new Socket()) {
                sock.bind(new InetSocketAddress(from, 0));
                sock.connect(new InetSocketAddress("127.0.0.1", w.server.port()));
                sock.setSoTimeout(20_000);
                new DataInputStream(sock.getInputStream()).readFully(new byte[4]);
                sock.getOutputStream().write(w.loginFrame(name));
                sock.getOutputStream().flush();
                return sock.getInputStream().read();
            }
        }

        @Test
        void login_packets_past_the_hosts_rate_are_not_read(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of("login_reads_per_second", "3", "max_logins_per_second", "1"),
                    new LiveWorld.Character("honest", 10, 120, 648))) {
                byte[][] frames = new byte[12][];
                for (int i = 0; i < frames.length; i++) {
                    frames[i] = w.loginFrame("nobody" + i);
                }
                Socket[] socks = new Socket[frames.length];
                try {
                    for (int i = 0; i < socks.length; i++) {
                        socks[i] = new Socket();
                        socks[i].bind(new InetSocketAddress("127.0.0.4", 0));
                        socks[i].connect(new InetSocketAddress("127.0.0.1", w.server.port()));
                        socks[i].setSoTimeout(20_000);
                        new DataInputStream(socks[i].getInputStream()).readFully(new byte[4]);
                    }
                    for (int i = 0; i < socks.length; i++) {
                        socks[i].getOutputStream().write(frames[i]);
                        socks[i].getOutputStream().flush();
                    }
                    int unread = 0;
                    for (Socket s : socks) {
                        unread += s.getInputStream().read() < 0 ? 1 : 0;
                    }
                    assertTrue(unread >= frames.length - 3 - 2, unread + " of " + frames.length + " closed unread");
                } finally {
                    for (Socket s : socks) {
                        if (s != null) {
                            s.close();
                        }
                    }
                }
                assertTrue(w.log().contains("past login_reads_per_second"));
                int answer = login(w, "honest", "127.0.0.5");
                assertTrue((answer & 0x40) != 0, "another host's login read: " + answer);
            }
        }
    }

    static final int PICKAXE = 156;
    static final int ARROWS = 11;

    /**
     * The auction house bounded: the buyers' entries kept to the last 2,000 characters, one open of the house a pass for a
     * player, and {@code auction_max_listings} a seller where set: a deliberate deviation (design §2, D-auction-bounds).
     * Upstream takes any number of listings (NewMarketItemTask.java:35-131), appends a buyer per purchase
     * (BuyMarketItemTask.java:96-98), and sends the whole house once for each open queued (Market.java:124-129). Cabbage.
     */
    static final class AuctionBounds {
        static long[] list(Path dir, Map<String, String> overrides, int sales) throws Exception {
            Map<String, String> conf = new TreeMap<>(Map.of("test_capability", "true", "boot_seed", "1", "not_built", "contain"));
            conf.putAll(overrides);
            try (LiveWorld w = LiveWorld.boot(dir, "rsccabbage.conf", conf, new LiveWorld.Character("seller", 10, 152, 502));
                    LiveWorld.Client s = w.logIn("seller")) {
                w.of("seller", p -> p.inventory.add(new Item(ARROWS, sales, false, false)));
                for (int i = 0; i < sales; i++) {
                    UpstreamExploitsLiveTest.auction(w, s, "seller", 1, ARROWS, 1, 100);
                }
                w.ticks(3);
                return new long[] {w.one("SELECT count(*) FROM auctions WHERE NOT sold_out AND item_id = " + ARROWS),
                    w.<Long>of("seller", p -> UpstreamExploitsLiveTest.carried(p, ARROWS)),
                    s.text().contains("You can have at most 2 items listed at once.") ? 1 : 0};
            }
        }

        @Test
        void a_seller_lists_at_most_a_bound_set(@TempDir Path dir) throws Exception {
            long[] r = list(dir, Map.of("auction_max_listings", "2"), 3);
            assertEquals(2, r[0], "two listed");
            assertEquals(1, r[1], "the third kept");
            assertEquals(1, r[2], "the refusal's line");
        }

        /** Two of one item, its notes one with it, and another item besides. */
        @Test
        void a_seller_lists_at_most_a_bound_set_of_one_item(@TempDir Path dir) throws Exception {
            Map<String, String> conf = new TreeMap<>(Map.of("test_capability", "true", "boot_seed", "1", "not_built", "contain",
                    "auction_max_listings_per_item", "2"));
            try (LiveWorld w = LiveWorld.boot(dir, "rsccabbage.conf", conf, new LiveWorld.Character("seller", 10, 152, 502));
                    LiveWorld.Client s = w.logIn("seller")) {
                w.of("seller", p -> {
                    p.inventory.add(new Item(PICKAXE, 1, false, false));
                    p.inventory.add(new Item(PICKAXE, 2, true, false));
                    p.inventory.add(new Item(ARROWS, 1, false, false));
                    return null;
                });
                UpstreamExploitsLiveTest.auction(w, s, "seller", 1, PICKAXE, 1, 100);
                UpstreamExploitsLiveTest.auction(w, s, "seller", 1, PICKAXE, 1, 100);
                UpstreamExploitsLiveTest.auction(w, s, "seller", 1, PICKAXE, 1, 100);
                UpstreamExploitsLiveTest.auction(w, s, "seller", 1, ARROWS, 1, 100);
                w.ticks(3);
                assertEquals(2, w.one("SELECT count(*) FROM auctions WHERE NOT sold_out AND item_id = " + PICKAXE), "two of the item");
                assertEquals(1, w.one("SELECT count(*) FROM auctions WHERE NOT sold_out AND item_id = " + ARROWS), "another item listed");
                assertTrue(s.text().contains("You can have at most 2 listings of that item at once."));
                assertEquals(1L, (long) w.<Long>of("seller", p -> UpstreamExploitsLiveTest.carried(p, PICKAXE)), "the third kept");
            }
        }

        /** Unset, any number, as upstream. */
        @Test
        void a_seller_lists_any_number_unless_set(@TempDir Path dir) throws Exception {
            long[] r = list(dir, Map.of(), 4);
            assertEquals(4, r[0]);
            assertEquals(0, r[1]);
        }

        @Test
        void opens_queued_in_one_pass_send_the_house_once(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "rsccabbage.conf", new TreeMap<>(Map.of("test_capability", "true", "boot_seed", "1",
                    "not_built", "contain")), new LiveWorld.Character("viewer", 10, 152, 502));
                    LiveWorld.Client v = w.logIn("viewer")) {
                int queued = w.call(() -> {
                    Market m = w.server.world().market;
                    Player p = player(w, "viewer");
                    for (int i = 0; i < 50; i++) {
                        m.addRequestOpenAuctionHouseTask(p);
                    }
                    java.lang.reflect.Field f = Market.class.getDeclaredField("refreshRequests");
                    f.setAccessible(true);
                    return ((java.util.Collection<?>) f.get(m)).size();
                });
                assertEquals(1, queued);
            }
        }

        @Test
        void a_listings_buyers_keep_their_last_entries() {
            String buyers = "";
            for (int i = 0; i < 1_000; i++) {
                buyers = AuctionStore.appendBuyer(buyers, "[1700000000: buyer" + i + ": x1]");
            }
            assertTrue(buyers.length() <= 2_000, "kept to the bound: " + buyers.length());
            assertTrue(buyers.endsWith("[1700000000: buyer999: x1]"), "the last purchase kept");
            assertTrue(buyers.startsWith("["), "whole entries kept: " + buyers.substring(0, 20));
            assertEquals("[1: a: x1], \n[2: b: x2]", AuctionStore.appendBuyer("[1: a: x1]", "[2: b: x2]"), "as upstream's below the bound");
        }
    }
}
