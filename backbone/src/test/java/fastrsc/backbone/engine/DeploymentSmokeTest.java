package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.tick.TickTimes;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Two worlds of one realm in one JVM on embedded Postgres, live, over real sockets: Bob logs into world 2; Alice logs
 * into world 1 and adds Bob, who shows online on world 2 (status 4, its name); she sends him a private message, which
 * world 2 delivers; she hops (logs out of world 1, then logs into world 2, answered already logged in until world 1's
 * final save has committed), finds Bob online on her own world (6) and logs out. Both worlds' tick times are taken over
 * the run. Runs only with {@code -Dfastrsc.dataRoot=<a data root>}; {@code -Dfastrsc.smoke.out=<file>} keeps the report,
 * {@code -Dfastrsc.smoke.seconds} keeps both players online longer after the hop.
 */
class DeploymentSmokeTest {

    private static final String MESSAGE = "Hello from world one";

    @Test
    void a_message_across_worlds_and_a_hop(@TempDir Path logs) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, "Alice", "Bob");
        RsaKeys keys = RsaKeys.load(root);
        List<String> report = new ArrayList<>();
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, logs, 1, 2))) {
            int one = worlds.worlds().get(0).server().port();
            int two = worlds.worlds().get(1).server().port();
            for (Worlds.World w : worlds.worlds()) {
                w.server().tickTimes().drain();
            }
            long start = System.nanoTime();
            Client hopped;
            try (Client bob = login(two, "Bob", keys)) {
                // Bob's presence reaches world 1 at one of its tick boundaries.
                bob.await(f -> false, Duration.ofSeconds(3));
                try (Client alice = login(one, "Alice", keys)) {
                    alice.addFriend("Bob");
                    Client.FriendUpdate seen = Client.FriendUpdate.of(alice.await(f -> f.opcode() == Client.FRIEND_UPDATE
                            && Client.FriendUpdate.of(f).name().equals("Bob"), Duration.ofSeconds(10)));
                    report.add("Alice on world 1 sees " + seen);
                    assertEquals(4, seen.status(), "online on another world");
                    assertEquals("Two", seen.worldName());

                    alice.privateMessage("Bob", MESSAGE);
                    Client.Frame sent = alice.await(f -> f.opcode() == Client.MESSAGE_SENT, Duration.ofSeconds(10));
                    assertNotNull(sent, "the message is sent");
                    Client.Frame received = bob.await(f -> f.opcode() == Client.MESSAGE_RECEIVED, Duration.ofSeconds(10));
                    assertNotNull(received, "world 2 delivers it");
                    List<String> from = received.strings();
                    byte[] p = received.payload();
                    int at = from.get(0).length() + 1 + from.get(1).length() + 1 + 4;
                    String text = ChatCipher.decode(Arrays.copyOfRange(p, at, p.length));
                    report.add("Bob on world 2 receives from " + from.get(0) + ": " + text);
                    assertEquals("Alice", from.get(0));
                    assertEquals(MESSAGE, text);

                    // The hop: Alice asks world 1 to log her out and at once tries world 2, again and again.
                    java.util.concurrent.CompletableFuture<Boolean> left = java.util.concurrent.CompletableFuture.supplyAsync(() -> {
                        try {
                            return alice.logOut(Duration.ofSeconds(20));
                        } catch (IOException e) {
                            return false;
                        } catch (InterruptedException e) {
                            Thread.currentThread().interrupt();
                            return false;
                        }
                    }, Thread::startVirtualThread);
                    hopped = hop(two, keys, report);
                    assertTrue(left.join(), "Alice logs out of world 1");
                }
                entered(hopped);
                try (Client alice = hopped) {
                    Client.FriendUpdate here = Client.FriendUpdate.of(alice.await(f -> f.opcode() == Client.FRIEND_UPDATE
                            && Client.FriendUpdate.of(f).name().equals("Bob"), Duration.ofSeconds(10)));
                    report.add("Alice on world 2 sees " + here);
                    assertEquals(6, here.status(), "online on her own world");
                    assertEquals("Two", here.worldName());
                    // -Dfastrsc.smoke.seconds keeps both online that much longer, heartbeating, for more ticks to time.
                    long stay = Long.getLong("fastrsc.smoke.seconds", 0);
                    if (stay > 0) {
                        Thread beat = Thread.ofVirtual().start(() -> {
                            try {
                                bob.await(f -> false, Duration.ofSeconds(stay));
                            } catch (IOException e) {
                                // ended: the asserts below say so
                            } catch (InterruptedException e) {
                                Thread.currentThread().interrupt();
                            }
                        });
                        alice.await(f -> false, Duration.ofSeconds(stay));
                        beat.join();
                    }
                    assertTrue(alice.logOut(Duration.ofSeconds(20)), "Alice logs out of world 2");
                }
                assertTrue(bob.logOut(Duration.ofSeconds(20)), "Bob logs out");
            }
            report.add("run: " + Duration.ofNanos(System.nanoTime() - start).toMillis() + " ms");
            for (Worlds.World w : worlds.worlds()) {
                TickTimes.Summary s = w.server().tickTimes().drain();
                report.add("world " + w.config().number() + " ticks: " + s);
                assertTrue(s.ticks() > 0, "world " + w.config().number() + " ticked");
            }
        }
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"), "every session released");
        report.forEach(System.out::println);
        String out = System.getProperty("fastrsc.smoke.out");
        if (out != null) {
            Files.write(Path.of(out), report);
        }
    }

    /**
     * Logins of Alice on world 2 until one gets in: each answered already logged in while world 1 still holds her
     * session, which its logout's final save releases (design §8).
     */
    private static Client hop(int port, RsaKeys keys, List<String> report) throws Exception {
        int refused = 0;
        long hopStart = System.nanoTime();
        while (true) {
            Client c = Client.connect(port, "Alice");
            c.sendLogin(Deployed.PASSWORD, keys);
            int answer = c.answer();
            if ((answer & 0x40) != 0) {
                report.add("Alice's hop to world 2: answered already logged in " + refused + " time(s), in after "
                        + Duration.ofNanos(System.nanoTime() - hopStart).toMillis() + " ms");
                return c;
            }
            assertEquals(Client.ACCOUNT_LOGGEDIN, answer, "a hop waits for the final save");
            refused++;
            c.close();
            assertTrue(System.nanoTime() - hopStart < Duration.ofSeconds(30).toNanos(), "the hop never got in");
            Thread.sleep(100);
        }
    }

    private static Client login(int port, String name, RsaKeys keys) throws Exception {
        Client c = Client.connect(port, name);
        c.sendLogin(Deployed.PASSWORD, keys);
        int answer = c.answer();
        assertEquals(0x40, answer & 0x40, name + "'s login: " + answer);
        entered(c);
        return c;
    }

    /** The world entry has begun: a packet sent before the join takes the pre-login path, as upstream's does. */
    private static void entered(Client c) throws Exception {
        assertNotNull(c.await(f -> true, Duration.ofSeconds(10)), c.name + " entered the world");
    }
}
