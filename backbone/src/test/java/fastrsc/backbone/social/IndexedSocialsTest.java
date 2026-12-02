package fastrsc.backbone.social;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.bus.PgBus;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Random;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * The socials through their indices against the walks they stand for, on generated scenarios across three worlds of two
 * realms: logins, logouts and hops, friends added, privacy changed, private messages, and a world that falls behind the
 * bus's pruning and resyncs, taking every login and logout it missed at one boundary. Each scenario runs twice on fresh
 * databases, once each way; every world's log and every message the bus carried must agree.
 */
class IndexedSocialsTest {

    private static final int ACCOUNTS = 30;
    private static final int STEPS = 70;
    /** The steps in which world three reads nothing; the bus is pruned at the last of them. */
    private static final int STALL_FROM = 30;
    private static final int STALL_TO = 45;

    /** Every world's log; every message on the bus; how many notices world three applied at its resync's boundary. */
    private record Run(List<String> log, List<String> bus, int resynced) {}

    private static String name(int i) {
        return "P" + (i < 10 ? "0" : "") + i;
    }

    /**
     * The scenario of {@code seed}, its notices and presence {@code indexed} or walked, on the in-memory bus or on
     * Postgres, whose bus is pruned under the stalled world when {@code prune}; the in-memory bus's messages not listed.
     */
    private static Run run(long seed, boolean indexed, boolean memory, boolean prune) throws Exception {
        String url = Pg.fresh();
        try (Deployment d = memory ? Fixtures.memory(url, "indexed socials", new MemoryBus(Endpoint.Mode.STEPPED))
                : Fixtures.pg(url, "indexed socials", Endpoint.Mode.STEPPED)) {
            WorldNode n1 = d.register(1, "One", Fixtures.AUTHENTIC, false);
            WorldNode n2 = d.register(2, "Two", Fixtures.AUTHENTIC, false);
            WorldNode n3 = d.register(3, "Three", Fixtures.CABBAGE, false);
            List<SimWorld> worlds = List.of(new SimWorld(n1, indexed), new SimWorld(n2, indexed), new SimWorld(n3, indexed));
            for (int i = 0; i < ACCOUNTS; i++) {
                worlds.get(i % 2).register(name(i));
            }
            step(worlds, false);
            Random r = new Random(seed);
            for (int step = 1; step <= STEPS; step++) {
                // Each name acts at most once a step, so no action finds its player gone by an earlier one.
                Set<String> acted = new HashSet<>();
                for (int k = r.nextInt(7); k > 0; k--) {
                    String who = name(r.nextInt(ACCOUNTS));
                    if (!acted.add(who)) {
                        continue;
                    }
                    SimWorld at = null;
                    for (SimWorld w : worlds) {
                        if (w.has(who)) {
                            at = w;
                        }
                    }
                    if (at == null) {
                        // A login, sometimes on a world another holds the session on.
                        worlds.get(r.nextInt(3)).login(who);
                        continue;
                    }
                    switch (r.nextInt(8)) {
                        case 0 -> at.logout(who);
                        case 1, 2, 3, 6 -> at.addFriend(who, name(r.nextInt(ACCOUNTS)));
                        case 4 -> at.blockPrivate(who, r.nextInt(3));
                        default -> at.message(who, name(r.nextInt(ACCOUNTS)), "m" + step);
                    }
                }
                boolean stalled = step >= STALL_FROM && step < STALL_TO;
                if (step == STALL_TO - 1 && prune) {
                    Pg.exec(url, "UPDATE bus_messages SET posted_at = now() - interval '1 hour'");
                    try (var c = d.db().connection()) {
                        assertTrue(PgBus.prune(c, java.time.Duration.ofMinutes(10)) > 0);
                        c.commit();
                    }
                }
                step(worlds, stalled);
            }
            List<String> log = new ArrayList<>();
            for (SimWorld w : worlds) {
                log.addAll(w.log());
            }
            log.sort(Comparator.comparingInt((String s) -> Integer.parseInt(s.substring(0, s.indexOf(' '))))
                    .thenComparing(s -> s.split(" ")[1]));
            List<String> bus = new ArrayList<>();
            try (var c = d.db().connection(); Statement s = c.createStatement(); ResultSet rs = s.executeQuery(memory ? "SELECT 1 WHERE false" :
                    "SELECT id, from_world, instance, to_world, kind, body, state_key, epoch, retire FROM bus_messages ORDER BY id")) {
                while (rs.next()) {
                    bus.add(rs.getLong(1) + " " + rs.getInt(2) + " " + rs.getLong(3) + " " + rs.getInt(4) + " " + rs.getInt(5) + " "
                            + Arrays.hashCode(rs.getBytes(6)) + " " + rs.getObject(7) + " " + rs.getObject(8) + " " + rs.getObject(9));
                }
                c.commit();
            }
            for (SimWorld w : worlds) {
                w.store.close();
            }
            n1.close();
            n2.close();
            n3.close();
            // The registrations' step is tick 1, so loop step n is tick n + 1, and what it read applies after it.
            return new Run(log, bus, worlds.get(2).heard(STALL_TO + 1));
        }
    }

    /** A lockstep step; a stalled world three still ticks and writes, but reads nothing. */
    private static void step(List<SimWorld> worlds, boolean stallThree) {
        worlds.forEach(SimWorld::boundary);
        worlds.forEach(SimWorld::tick);
        worlds.forEach(SimWorld::flush);
        for (int i = 0; i < worlds.size(); i++) {
            if (!(stallThree && i == 2)) {
                worlds.get(i).catchUp();
            }
        }
    }

    @Test
    void the_indices_send_what_the_walks_sent() throws Exception {
        for (long seed = 1; seed <= 3; seed++) {
            Run walked = run(seed, false, false, true);
            Run indexed = run(seed, true, false, true);
            assertTrue(walked.log().size() > 100, "seed " + seed + ": " + walked.log().size() + " lines");
            assertTrue(walked.resynced() >= 5, "seed " + seed + ": world three's resync applies the logins and logouts it missed, "
                    + walked.resynced());
            assertTrue(walked.log().stream().anyMatch(l -> l.contains(" w3 ") && l.contains(" sees ")), "seed " + seed);
            assertEquals(String.join("\n", walked.log()), String.join("\n", indexed.log()), "seed " + seed);
            assertEquals(walked.bus(), indexed.bus(), "seed " + seed);
        }
    }

    /** With nothing pruned, the Postgres bus's reads give every world what the in-memory bus gives it. */
    @Test
    void the_postgres_bus_delivers_what_the_memory_bus_delivers() throws Exception {
        for (long seed = 4; seed <= 5; seed++) {
            Run memory = run(seed, true, true, false);
            Run pg = run(seed, true, false, false);
            assertTrue(memory.resynced() >= 5, "seed " + seed + ": world three's catch-up after its stall, " + memory.resynced());
            assertEquals(String.join("\n", memory.log()), String.join("\n", pg.log()), "seed " + seed);
        }
    }
}
