package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.PidOrder;
import fastrsc.server.persist.NewCharacter;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import java.io.IOException;
import java.io.InputStream;
import java.net.Socket;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A world whose list is full, its 2,000 slots all held or promised to joins not yet run: a login there is refused
 * "world is full" (14), a deliberate deviation (design §2, U233).
 * Needs {@code -Dfastrsc.dataRoot}.
 */
class FullWorldLiveTest {

    private static final int USER = 10;
    private static final int ADMIN = 1;
    private static final int WORLD_IS_FULL = 14;
    private static final Pattern ONLINE = Pattern.compile(" online=(\\d+)");

    @Test
    void aLoginPastTheListsCapacityIsRefusedAsAFullWorld(@TempDir Path dir) throws Exception {
        int slots = PidOrder.SLOTS;
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of("max_players", Integer.toString(slots),
                "max_logins_per_second", "100000", "max_logins_per_server_per_tick", "5000"), store -> characters(store, slots))) {
            List<LiveWorld.Client> in = new CopyOnWriteArrayList<>();
            Thread keeper = Thread.ofVirtual().start(() -> heartbeats(in));
            try {
                // Each filler's answer read as it comes, so its heartbeats start once it is in: read in the order sent, one
                // in late would hold back the heartbeats of those the world took before it.
                List<Integer> refused = new CopyOnWriteArrayList<>();
                List<Thread> readers = new ArrayList<>();
                for (int i = 0; i < slots - 1; i++) {
                    Socket s = live.connect();
                    s.getOutputStream().write(live.loginFrame("f" + i));
                    s.getOutputStream().flush();
                    readers.add(Thread.ofVirtual().start(() -> {
                        try {
                            s.setSoTimeout(120_000);
                            int answer = s.getInputStream().read();
                            if ((answer & 0x40) == 0) {
                                refused.add(answer);
                                return;
                            }
                            s.setSoTimeout(0);
                            in.add(new LiveWorld.Client(s));
                        } catch (IOException e) {
                            refused.add(-1);
                        }
                    }));
                }
                for (Thread t : readers) {
                    t.join();
                }
                assertTrue(refused.isEmpty(), "every filler logged in: " + refused);
                waitFor(live, () -> online(live) == slots - 1, "the world list one short of full");

                // Two logins validated before the next tick: each passes max_players on the 1,999 in the list, and only one
                // slot is left for their two joins.
                Socket a = live.connect();
                Socket b = live.connect();
                a.getOutputStream().write(live.loginFrame("racer1"));
                b.getOutputStream().write(live.loginFrame("racer2"));
                a.getOutputStream().flush();
                b.getOutputStream().flush();
                int answerA = a.getInputStream().read();
                int answerB = b.getInputStream().read();
                boolean aIn = (answerA & 0x40) != 0;
                boolean bIn = (answerB & 0x40) != 0;
                assertTrue(aIn != bIn, "one of the two is admitted, the other refused: " + answerA + ", " + answerB);
                assertEquals(WORLD_IS_FULL, aIn ? answerB : answerA, "the one past the last slot");
                assertTrue(closes(aIn ? b : a), "the refused racer's connection closes");
                in.add(new LiveWorld.Client(aIn ? a : b));
                waitFor(live, () -> online(live) == slots, "the world list full");

                // An admin, whom max_players never refuses (LoginRequest.java:240), is refused at the capacity.
                Socket boss = live.connect();
                boss.getOutputStream().write(live.loginFrame("boss"));
                boss.getOutputStream().flush();
                assertEquals(WORLD_IS_FULL, boss.getInputStream().read(), "the admin at a full world");
                assertTrue(closes(boss), "the admin's connection closes");

                // A slot freed, the admin joins in it.
                in.removeFirst().close();
                waitFor(live, () -> online(live) == slots - 1, "a filler logged out");
                in.add(live.logIn("boss"));
                live.ticks(3);
                String log = live.log();
                assertFalse(log.contains("Exception during the login"), "no join failed:\n" + tail(log));
                assertFalse(log.contains("exception in server tick"), "no tick failed:\n" + tail(log));
                assertEquals(slots, online(live), "the world list full again");
            } finally {
                keeper.interrupt();
                for (LiveWorld.Client c : in) {
                    c.close();
                }
            }
        }
    }

    /**
     * A heartbeat every 5 s from every client in, as a client sends one: a fill slowed past the 30 s a player stays with no
     * packet ({@link fastrsc.server.player.PlayerEvents#CLIENT_TIMEOUT_MS}) would lose its first fillers.
     */
    private static void heartbeats(List<LiveWorld.Client> in) {
        try {
            while (true) {
                Thread.sleep(5_000);
                for (LiveWorld.Client c : in) {
                    try {
                        c.send(67);
                    } catch (IOException e) {
                        // closed
                    }
                }
            }
        } catch (InterruptedException e) {
            // the test is done
        }
    }

    /** The fillers, the two racers and the admin, on tiles 18 apart so no two see each other. */
    private static void characters(fastrsc.server.persist.CharacterStore store, int slots) {
        // Stored as it is typed: a stored password that is no bcrypt of upstream's factor is compared as text
        // (DataConversions.java:156-159), so two thousand logins checked one after another need no bcrypt.
        String hash = LiveLoadTest.PASSWORD;
        SkillTable skills;
        try {
            Path root = TestWorld.dataRoot();
            skills = SkillTable.of(ConfigParser.parse(ConfSettings.empty().read(root.resolve("connections.conf"))
                    .read(root.resolve("uranium.conf")), root, "uranium.conf"));
        } catch (IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
        List<String> names = new ArrayList<>();
        for (int i = 0; i < slots - 1; i++) {
            names.add("f" + i);
        }
        names.addAll(List.of("racer1", "racer2", "boss"));
        for (int i = 0; i < names.size(); i++) {
            String name = names.get(i);
            int x = 60 + i % 40 * 18;
            int y = 100 + i / 40 % 50 * 18;
            store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", name.equals("boss") ? ADMIN : USER, x, y, 0, 1,
                    skills.minLevels().clone(), skills.newXp())).join();
        }
    }

    /** The world list's size the server's last login or logout line gave. */
    private static int online(LiveWorld live) throws IOException {
        Matcher m = ONLINE.matcher(live.log());
        int n = 0;
        while (m.find()) {
            n = Integer.parseInt(m.group(1));
        }
        return n;
    }

    private static void waitFor(LiveWorld live, LiveWorld.Check check, String what) throws Exception {
        long deadline = System.nanoTime() + 120_000_000_000L;
        while (!check.holds()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what + "\n" + tail(live.log()));
            Thread.sleep(50);
        }
    }

    /** Whether the server ends the connection within a few seconds, whatever it sends first. */
    private static boolean closes(Socket s) throws IOException {
        s.setSoTimeout(5_000);
        try {
            InputStream in = s.getInputStream();
            byte[] buf = new byte[4096];
            while (in.read(buf) >= 0) {
                // what was sent before the close
            }
            return true;
        } catch (java.net.SocketTimeoutException e) {
            return false;
        } catch (IOException e) {
            return true;
        }
    }

    private static String tail(String log) {
        return log.substring(Math.max(0, log.length() - 6000));
    }
}
