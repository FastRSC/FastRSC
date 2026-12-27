package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Player;
import fastrsc.server.ops.InboundLog;
import fastrsc.server.rng.Purpose;
import fastrsc.server.rng.Streams;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.function.IntPredicate;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Hosted bots and socket players in the world's processing order (docs/hosted-engine.md §5): a seat's player takes its
 * slot from the same login batch and is processed in its slot's turn of the one PID order, so which players are seats
 * changes neither the order, nor any outcome the order decides, nor a byte a socket is sent. Real worlds stepped in
 * lockstep ({@link SteppedWorld}); the order is read from the world's PID order and its inbound log.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedPidOrderTest {

    private static final int COINS = 10;

    private static List<SteppedWorld.Character> grid(String prefix, int n) {
        List<SteppedWorld.Character> out = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            out.add(new SteppedWorld.Character(name(prefix, i), 120 + i % 12, 648 + i / 12));
        }
        return out;
    }

    private static String name(String prefix, int i) {
        return prefix + String.format("%03d", i);
    }

    /** The number of runs of one kind in {@code names}' order: 2 for two buckets, about half the count for a mix. */
    private static int kindRuns(List<String> names, Set<String> hosted) {
        int runs = 0;
        Boolean last = null;
        for (String n : names) {
            boolean h = hosted.contains(n);
            if (last == null || last != h) {
                runs++;
            }
            last = h;
        }
        return runs;
    }

    /** The two-sample Kolmogorov-Smirnov statistic: the largest gap between the samples' empirical distributions. */
    static double ksStatistic(double[] a, double[] b) {
        double[] x = a.clone();
        double[] y = b.clone();
        Arrays.sort(x);
        Arrays.sort(y);
        int i = 0;
        int j = 0;
        double d = 0;
        while (i < x.length && j < y.length) {
            double v = Math.min(x[i], y[j]);
            while (i < x.length && x[i] == v) {
                i++;
            }
            while (j < y.length && y[j] == v) {
                j++;
            }
            d = Math.max(d, Math.abs(i / (double) x.length - j / (double) y.length));
        }
        return d;
    }

    /**
     * The asymptotic p-value of a two-sample statistic {@code d} on samples of {@code n} and {@code m}: the Kolmogorov
     * distribution's tail at Stephens' corrected lambda. Conservative for samples with ties, as ranks are.
     */
    static double ksPValue(double d, int n, int m) {
        double ne = n * (double) m / (n + m);
        double lambda = (Math.sqrt(ne) + 0.12 + 0.11 / Math.sqrt(ne)) * d;
        if (lambda < 0.2) {
            // The series converges slowly there, to 1 within 1e-15.
            return 1;
        }
        double sum = 0;
        for (int k = 1; k <= 100; k++) {
            sum += (k % 2 == 1 ? 2 : -2) * Math.exp(-2 * k * k * lambda * lambda);
        }
        return Math.max(0, Math.min(1, sum));
    }

    private static double mean(double[] v) {
        return Arrays.stream(v).average().orElse(Double.NaN);
    }

    @Test
    void the_kolmogorov_smirnov_test_tells_one_distribution_from_another() {
        java.util.Random r = new java.util.Random(1);
        double[] a = new double[2_500];
        double[] b = new double[2_500];
        double[] c = new double[2_500];
        for (int i = 0; i < a.length; i++) {
            a[i] = r.nextInt(40) / 39.0;
            b[i] = r.nextInt(40) / 39.0;
            c[i] = Math.min(r.nextInt(40), r.nextInt(40)) / 39.0;
        }
        assertTrue(ksPValue(ksStatistic(a, b), a.length, b.length) > 0.01, "one distribution");
        assertTrue(ksPValue(ksStatistic(a, c), a.length, c.length) < 1e-6, "another");
        assertEquals(1.0, ksPValue(0, 10, 10), 1e-9);
    }

    /**
     * One scenario run four times: every player on a socket, then the odd ones as seats, then the even ones, then the odd
     * ones as seats of a link on the world's Unix socket. The order the world handles every player's packets each tick is
     * the PID order restricted to the players that sent one, the same in each run; the logins join on the same ticks;
     * the world's digests agree; and every socket is sent the same bytes, tick by tick, as it was in the run where every
     * player was one.
     */
    static class ExactOrder {

        private static final int PLAYERS = 200;
        private static final int TICKS = 60;
        private static final long SEED = 21;
        /** The logins opened between two ticks: two ticks' worth within {@code max_logins_per_second}'s 40 a host. */
        private static final int WAVE = 10;

        record Run(List<SteppedWorld.Tick> ticks, Map<String, Integer> joined, Map<String, List<String>> bytes, Set<String> hosted) {}

        private Run run(Path dir, IntPredicate hosted) throws Exception {
            return run(dir, hosted, SteppedWorld.Carrier.MEMORY);
        }

        private Run run(Path dir, IntPredicate hosted, SteppedWorld.Carrier carrier) throws Exception {
            List<SteppedWorld.Character> chars = grid("pid", PLAYERS);
            Set<String> seats = new HashSet<>();
            Map<String, Integer> joined = new TreeMap<>();
            try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of("shuffle_pid_order_interval", "7", "max_logins_per_server_per_tick",
                    Integer.toString(WAVE)), chars, carrier)) {
                int opened = 0;
                for (int t = 0; ; t++) {
                    Map<Integer, String> in = w.online();
                    for (String n : in.values()) {
                        joined.putIfAbsent(n, t);
                    }
                    if (joined.size() == PLAYERS) {
                        break;
                    }
                    assertTrue(t < 60, "every player in within 60 ticks: " + joined.size());
                    for (String n : in.values()) {
                        w.heartbeat(n);
                    }
                    // A wave of logins each tick, seats' and sockets' in turn, within the token logins' count and the
                    // password logins' cap alike, so each wave's pass admits all of it whichever of them are seats
                    // (D-bot-logins).
                    for (int end = Math.min(PLAYERS, opened + WAVE); opened < end; opened++) {
                        w.login(chars.get(opened).name(), hosted.test(opened));
                        if (hosted.test(opened)) {
                            seats.add(chars.get(opened).name());
                        }
                    }
                    check(w.step(), in.values(), seats);
                }
                for (int t = 0; t < TICKS; t++) {
                    Map<Integer, String> in = w.online();
                    assertEquals(PLAYERS, in.size(), "everyone still in");
                    for (int i = 0; i < PLAYERS; i++) {
                        SteppedWorld.Character c = chars.get(i);
                        if ((t + i) % 9 == 0) {
                            w.walk(c.name(), c.x() + (t + i) % 5 - 2, c.y() + (t * 7 + i) % 5 - 2);
                        } else if ((t + i) % 9 == 4) {
                            w.walk(c.name(), c.x(), c.y());
                        } else {
                            w.heartbeat(c.name());
                        }
                    }
                    SteppedWorld.Tick tick = check(w.step(), in.values(), seats);
                    if (!seats.isEmpty() && seats.size() < PLAYERS) {
                        assertTrue(kindRuns(SteppedWorld.handledNames(tick), seats) > PLAYERS / 4,
                                "seats and sockets mixed in tick " + tick.tick() + "'s order, not in buckets: "
                                        + kindRuns(SteppedWorld.handledNames(tick), seats) + " runs");
                    }
                }
                Map<String, List<String>> bytes = new LinkedHashMap<>();
                for (SteppedWorld.SocketClient c : w.sockets()) {
                    bytes.put(c.name, List.copyOf(c.segments));
                }
                return new Run(List.copyOf(w.ticks), joined, bytes, seats);
            }
        }

        /** The tick's packets were handled in its PID order restricted to {@code sent}, one each, a seat's read as hosted. */
        private static SteppedWorld.Tick check(SteppedWorld.Tick t, java.util.Collection<String> sent, Set<String> seats) {
            Set<String> senders = new HashSet<>(sent);
            List<String> expected = t.pidOrder().stream().filter(senders::contains).toList();
            assertEquals(senders.size(), expected.size(), "every sender in the PID order at tick " + t.tick());
            assertEquals(expected, SteppedWorld.handledNames(t), "tick " + t.tick() + "'s packets in its PID order");
            for (SteppedWorld.Handled h : t.handled()) {
                assertEquals(seats.contains(h.name()), (h.flags() & InboundLog.HOSTED) != 0, h + " read as its kind's");
            }
            return t;
        }

        @Test
        void which_players_are_seats_changes_neither_the_order_nor_a_sockets_bytes(@TempDir Path dir) throws Exception {
            Run sockets = run(dir.resolve("sockets"), i -> false);
            Run odd = run(dir.resolve("odd"), i -> i % 2 == 1);
            Run even = run(dir.resolve("even"), i -> i % 2 == 0);
            Run socket = run(dir.resolve("odd-socket"), i -> i % 2 == 1, SteppedWorld.Carrier.SOCKET);
            assertEquals(PLAYERS / 2, odd.hosted().size());
            for (Run r : List.of(odd, even, socket)) {
                assertEquals(sockets.joined(), r.joined(), "the same login ticks");
                assertEquals(sockets.ticks().size(), r.ticks().size());
                for (int k = 0; k < sockets.ticks().size(); k++) {
                    SteppedWorld.Tick a = sockets.ticks().get(k);
                    SteppedWorld.Tick b = r.ticks().get(k);
                    assertEquals(a.pidOrder(), b.pidOrder(), "tick " + a.tick() + "'s PID order");
                    assertEquals(SteppedWorld.handledNames(a), SteppedWorld.handledNames(b), "tick " + a.tick() + "'s handling order");
                    assertEquals(SteppedWorld.digestOf(a.digest()), SteppedWorld.digestOf(b.digest()), "tick " + a.tick() + "'s digest");
                }
                assertEquals(PLAYERS / 2, r.bytes().size(), "half the players on sockets");
                for (Map.Entry<String, List<String>> e : r.bytes().entrySet()) {
                    List<String> want = sockets.bytes().get(e.getKey());
                    for (int k = 0; k < want.size(); k++) {
                        assertEquals(want.get(k), e.getValue().get(k), e.getKey() + "'s bytes of tick " + (k + 1));
                    }
                    assertEquals(want, e.getValue(), e.getKey() + "'s bytes");
                }
            }
            for (List<String> segments : sockets.bytes().values()) {
                assertTrue(segments.stream().filter(x -> !x.equals("-")).count() > TICKS, "a socket sent bytes most ticks: " + segments);
            }
            Set<List<String>> orders = new HashSet<>();
            for (SteppedWorld.Tick t : sockets.ticks()) {
                orders.add(t.pidOrder());
            }
            assertTrue(orders.size() > 5, "the order reshuffled along the way: " + orders.size() + " orders");
        }
    }

    /**
     * 20 seats and 20 sockets, the PID order reshuffled every tick for 5,000 ticks, every player sending a packet each
     * tick: each kind's rank in the order the world handled them is drawn from one distribution (a two-sample
     * Kolmogorov-Smirnov test on independent ticks), and a seat comes before a socket in half the pairs.
     */
    static class RankDistributions {

        private static final int EACH = 20;
        private static final int SHUFFLES = 5_000;

        @Test
        void a_seats_rank_is_distributed_as_a_sockets(@TempDir Path dir) throws Exception {
            List<SteppedWorld.Character> chars = grid("rank", 2 * EACH);
            Set<String> seats = new HashSet<>();
            List<String> hostedNames = new ArrayList<>();
            List<String> socketNames = new ArrayList<>();
            try (SteppedWorld w = SteppedWorld.boot(dir, 5, Map.of("shuffle_pid_order_interval", "1", "max_logins_per_server_per_tick",
                    "40", "digest", "false"), chars)) {
                for (int i = 0; i < chars.size(); i++) {
                    // Seats and sockets alternate by name, so neither kind holds the low server indices.
                    boolean hosted = i % 2 == 0;
                    String n = chars.get(i).name();
                    w.login(n, hosted);
                    (hosted ? hostedNames : socketNames).add(n);
                    if (hosted) {
                        seats.add(n);
                    }
                }
                w.loginAll(10);
                w.ticks.clear();
                double[] hostedSample = new double[SHUFFLES / 2];
                double[] socketSample = new double[SHUFFLES / 2];
                long hostedFirst = 0;
                long pairs = 0;
                int n = chars.size();
                for (int t = 0; t < SHUFFLES; t++) {
                    for (SteppedWorld.Character c : chars) {
                        w.heartbeat(c.name());
                    }
                    SteppedWorld.Tick tick = w.step();
                    List<String> order = SteppedWorld.handledNames(tick);
                    assertEquals(tick.pidOrder(), order, "tick " + tick.tick() + "'s packets in its PID order");
                    Map<String, Integer> rank = new HashMap<>();
                    for (int r = 0; r < order.size(); r++) {
                        rank.put(order.get(r), r);
                    }
                    // Each sample from ticks of its own: even ticks a seat's rank, odd ticks a socket's, each player in turn.
                    if (t % 2 == 0) {
                        hostedSample[t / 2] = rank.get(hostedNames.get((t / 2) % EACH)) / (double) (n - 1);
                    } else {
                        socketSample[t / 2] = rank.get(socketNames.get((t / 2) % EACH)) / (double) (n - 1);
                    }
                    int seen = 0;
                    for (String name : order) {
                        if (seats.contains(name)) {
                            seen++;
                        } else {
                            hostedFirst += seen;
                        }
                    }
                    pairs += (long) EACH * EACH;
                }
                double d = ksStatistic(hostedSample, socketSample);
                double p = ksPValue(d, hostedSample.length, socketSample.length);
                double before = hostedFirst / (double) pairs;
                System.out.printf("HostedPidOrderTest ranks: %d shuffles, KS D = %.4f, p = %.3f; P(seat before socket) = %.4f;"
                        + " mean rank seat %.4f, socket %.4f%n", SHUFFLES, d, p, before, mean(hostedSample), mean(socketSample));
                assertTrue(p > 0.01, "the kinds' ranks differ: KS D = " + d + ", p = " + p);
                assertEquals(0.5, before, 0.01, "P(seat before socket)");
            }
        }
    }

    /**
     * A seat and a socket player on one tile both take the coins placed there, every tick, each tick under a seed of its
     * own: whoever comes first in the tick's PID order takes them, and that is the seat about half the time.
     */
    static class ContestedItem {

        private static final int TRIALS = 2_000;

        @Test
        void the_first_in_pid_order_takes_it_whatever_its_kind(@TempDir Path dir) throws Exception {
            List<SteppedWorld.Character> chars = List.of(new SteppedWorld.Character("seat", 120, 648),
                    new SteppedWorld.Character("socket", 120, 648));
            try (SteppedWorld w = SteppedWorld.boot(dir, 9, Map.of("shuffle_pid_order_interval", "1", "digest", "false"), chars)) {
                w.login("seat", true);
                w.login("socket", false);
                w.loginAll(5);
                w.step();
                int seatWins = 0;
                for (int t = 0; t < TRIALS; t++) {
                    w.reseed(1_000 + t);
                    w.call(() -> {
                        var world = w.server.world();
                        GroundItem g = new GroundItem(COINS, 1, false, 0, world.gameTime(), 120, 648, null);
                        world.ground.add(g);
                        world.regions.add(g);
                        return null;
                    });
                    long[] before = coins(w);
                    w.take("seat", 120, 648, COINS);
                    w.take("socket", 120, 648, COINS);
                    SteppedWorld.Tick tick = w.step();
                    long[] after = coins(w);
                    boolean seatTook = after[0] == before[0] + 1;
                    boolean socketTook = after[1] == before[1] + 1;
                    assertNotEquals(seatTook, socketTook, "one taker in trial " + t + ": " + Arrays.toString(before) + " to "
                            + Arrays.toString(after));
                    assertEquals(tick.pidOrder().getFirst(), seatTook ? "seat" : "socket", "the first in PID order took it in trial " + t);
                    assertEquals(List.of(), w.call(() -> List.copyOf(w.server.world().ground.at(120, 648))), "nothing left");
                    seatWins += seatTook ? 1 : 0;
                }
                double rate = seatWins / (double) TRIALS;
                System.out.printf("HostedPidOrderTest contested: the seat took %d of %d (%.4f)%n", seatWins, TRIALS, rate);
                // Four standard deviations of a fair coin's rate over the trials.
                assertEquals(0.5, rate, 4 * Math.sqrt(0.25 / TRIALS), "the seat's share");
            }
        }

        private static long[] coins(SteppedWorld w) throws Exception {
            return w.call(() -> {
                long[] out = new long[2];
                int i = 0;
                for (String n : List.of("seat", "socket")) {
                    Player p = w.server.world().onlinePlayer.apply(Logins.usernameToHash(n));
                    out[i++] = p.inventory.stream().filter(it -> it.id == COINS).mapToLong(it -> it.amount).sum();
                }
                return out;
            });
        }
    }

    /**
     * Seats and sockets opened between the same two ticks go through one login batch, ordered by name and shuffled on
     * the world's {@code login-order} stream, with no shuffle of the seats' own. Each pass admits one token login (a
     * seat's) and one password login (a socket's), each count its kind's alone (D-bot-logins): each player joins on the
     * tick of its rank among its own kind in that one shuffle, whichever of them are seats.
     */
    static class LoginBatch {

        private static final int PLAYERS = 10;
        private static final long SEED = 33;

        /** Each player's join tick, counted from the batch's first. */
        private Map<String, Integer> joinTicks(Path dir, IntPredicate hosted, SteppedWorld.Carrier carrier) throws Exception {
            List<SteppedWorld.Character> chars = grid("batch", PLAYERS);
            try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of("max_logins_per_server_per_tick", "1", "token_joins_per_tick", "1"),
                    chars, carrier)) {
                // Seats and sockets opened in turn, not by kind.
                for (int i = PLAYERS - 1; i >= 0; i--) {
                    w.login(chars.get(i).name(), hosted.test(i));
                }
                Map<String, Integer> joined = new TreeMap<>();
                int first = -1;
                for (int t = 0; joined.size() < PLAYERS; t++) {
                    assertTrue(t < 3 * PLAYERS, "every login within " + 3 * PLAYERS + " ticks: " + joined);
                    w.step();
                    for (String n : w.online().values()) {
                        if (first < 0) {
                            first = t;
                        }
                        joined.putIfAbsent(n, t - first);
                    }
                }
                return joined;
            }
        }

        @Test
        void seats_and_sockets_join_in_the_batchs_seeded_order(@TempDir Path dir) throws Exception {
            List<String> expected = new ArrayList<>(grid("batch", PLAYERS).stream().map(SteppedWorld.Character::name).sorted().toList());
            var stream = Streams.seeded(SEED).stream(Purpose.LOGIN_ORDER, 0);
            for (int i = expected.size(); i > 1; i--) {
                int j = stream.nextInt(i);
                String t = expected.get(i - 1);
                expected.set(i - 1, expected.get(j));
                expected.set(j, t);
            }
            Map<String, IntPredicate> runs = new LinkedHashMap<>();
            runs.put("even", i -> i % 2 == 0);
            runs.put("odd", i -> i % 2 == 1);
            runs.put("none", i -> false);
            runs.put("all", i -> true);
            runs.put("odd-socket", i -> i % 2 == 1);
            for (Map.Entry<String, IntPredicate> run : runs.entrySet()) {
                SteppedWorld.Carrier carrier = run.getKey().endsWith("socket") ? SteppedWorld.Carrier.SOCKET : SteppedWorld.Carrier.MEMORY;
                Map<String, Integer> want = new TreeMap<>();
                int[] next = new int[2];
                for (String n : expected) {
                    int kind = run.getValue().test(Integer.parseInt(n.substring("batch".length()))) ? 1 : 0;
                    want.put(n, next[kind]++);
                }
                assertEquals(want, joinTicks(dir.resolve(run.getKey()), run.getValue(), carrier),
                        "each login's tick its rank among its kind in the batch's shuffle " + expected + ", " + run.getKey() + " seats");
            }
            Set<String> seats = new HashSet<>();
            for (int i = 0; i < PLAYERS; i += 2) {
                seats.add(name("batch", i));
            }
            assertTrue(kindRuns(expected, seats) > 2, "seats and sockets mixed in the order: " + expected);
        }
    }
}
