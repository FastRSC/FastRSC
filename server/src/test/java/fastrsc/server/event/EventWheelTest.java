package fastrsc.server.event;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * The event phase visits only the events due, and is held to the store that counted every event down each pass
 * ({@link ListEventStore}): the same runs in the same order, every countdown read the same, through events that stop,
 * restart, reschedule, remove and add one another in their runs and between passes, runs that throw, and passes a run
 * not built ends.
 */
class EventWheelTest {

    /** One of the two stores, as the probes use it. */
    private interface Store {
        boolean add(GameEvent e);

        boolean addOrUpdate(GameEvent e);

        void remove(GameEvent e);

        boolean contains(GameEvent e);

        void runNonPlayer();

        void cleanup();
    }

    private static Store of(EventStore s) {
        return new Store() {
            public boolean add(GameEvent e) {
                return s.add(e);
            }

            public boolean addOrUpdate(GameEvent e) {
                return s.addOrUpdate(e);
            }

            public void remove(GameEvent e) {
                s.remove(e);
            }

            public boolean contains(GameEvent e) {
                return s.contains(e);
            }

            public void runNonPlayer() {
                s.runNonPlayer();
            }

            public void cleanup() {
                s.cleanup();
            }
        };
    }

    private static Store of(ListEventStore s) {
        return new Store() {
            public boolean add(GameEvent e) {
                return s.add(e);
            }

            public boolean addOrUpdate(GameEvent e) {
                return s.addOrUpdate(e);
            }

            public void remove(GameEvent e) {
                s.remove(e);
            }

            public boolean contains(GameEvent e) {
                return s.contains(e);
            }

            public void runNonPlayer() {
                s.runNonPlayer();
            }

            public void cleanup() {
                s.cleanup();
            }
        };
    }

    /** One store's world: its probes by id, what happened, and the draws, the same in both while they agree. */
    private static final class World {
        final Store store;
        final Random rng;
        final List<Probe> probes = new ArrayList<>();
        final List<String> log = new ArrayList<>();
        final boolean reAdds;
        final boolean aborts;

        World(Store store, long seed, boolean reAdds, boolean aborts) {
            this.store = store;
            this.rng = new Random(seed);
            this.reAdds = reAdds;
            this.aborts = aborts;
        }

        Probe any() {
            return probes.get(rng.nextInt(probes.size()));
        }

        Probe make() {
            int d = rng.nextInt(10) == 0 ? 40 + rng.nextInt(300) : rng.nextInt(9);
            boolean shared = rng.nextInt(4) == 0;
            Probe p = new Probe(this, probes.size(), shared ? "shared" + rng.nextInt(3) : "probe",
                    shared ? GameEvent.Dedup.ONE_PER_SERVER : GameEvent.Dedup.ALLOW_MULTIPLE, d);
            probes.add(p);
            return p;
        }

        /** One thing done to the store or an event; inside a run when {@code self} is the running one. */
        void act(Probe self) {
            int a = rng.nextInt(self == null ? 9 : aborts ? 13 : 12);
            Probe o = any();
            switch (a) {
                case 0 -> o.setDelayTicks(rng.nextInt(10) == 0 ? 200 : rng.nextInt(7));
                case 1 -> o.resetCountdown();
                case 2 -> o.restart();
                case 3 -> o.stop();
                case 4 -> store.remove(o);
                case 5 -> log.add("add " + store.add(make()));
                case 6 -> log.add("addOrUpdate " + store.addOrUpdate(make()));
                case 7 -> log.add("read " + o.id + " " + o.ticksBeforeRun() + " " + o.running() + " " + o.timesRan());
                case 8 -> {
                    if (reAdds) {
                        log.add("re-add " + o.id + " " + store.add(o));
                    }
                }
                case 9 -> self.stop();
                case 10 -> {
                    if (rng.nextBoolean()) {
                        self.clear();
                    } else {
                        throw new IllegalStateException("probe " + self.id);
                    }
                }
                case 11 -> throw new Error("probe " + self.id);
                case 12 -> throw new UnsupportedOperationException("not built: probe " + self.id);
                default -> throw new IllegalArgumentException();
            }
        }

        void state(int pass) {
            StringBuilder b = new StringBuilder("pass ").append(pass);
            for (Probe p : probes) {
                b.append(' ').append(p.id).append(':').append(p.ticksBeforeRun()).append(p.running() ? 'r' : 's')
                        .append(p.timesRan()).append(store.contains(p) ? "in" : "out");
            }
            log.add(b.toString());
        }
    }

    private static final class Probe extends GameEvent {
        final World world;
        final int id;

        Probe(World world, int id, String name, Dedup dedup, long delay) {
            super(null, name, dedup, delay);
            this.world = world;
            this.id = id;
        }

        void clear() {
            running = false;
        }

        @Override
        protected void run() {
            world.log.add("run " + id + " " + ticksBeforeRun());
            int n = world.rng.nextInt(3);
            for (int i = 0; i < n; i++) {
                world.act(this);
            }
        }
    }

    private static List<String> play(Store store, long seed, boolean reAdds, boolean aborts) {
        World w = new World(store, seed, reAdds, aborts);
        for (int i = 0; i < 12; i++) {
            store.add(w.make());
        }
        for (int pass = 0; pass < 400; pass++) {
            int before = w.rng.nextInt(4);
            for (int i = 0; i < before; i++) {
                w.act(null);
            }
            try {
                store.runNonPlayer();
            } catch (UnsupportedOperationException e) {
                w.log.add("pass ended: " + e.getMessage());
            }
            if (w.rng.nextInt(5) == 0) {
                w.act(null);
            }
            store.cleanup();
            w.state(pass);
            if (w.probes.size() > 80) {
                break;
            }
        }
        return w.log;
    }

    private static final fastrsc.server.NotBuilt STOPPING = new fastrsc.server.NotBuilt(fastrsc.server.NotBuilt.Mode.STOP, line -> {},
            t -> {});

    private static void agree(long seed, boolean reAdds, boolean aborts) {
        List<String> expected = play(of(new ListEventStore(line -> {}, () -> STOPPING)), seed, reAdds, aborts);
        List<String> actual = play(of(new EventStore(line -> {}, () -> STOPPING)), seed, reAdds, aborts);
        for (int i = 0; i < Math.min(expected.size(), actual.size()); i++) {
            assertEquals(expected.get(i), actual.get(i), "seed " + seed + ", line " + i);
        }
        assertEquals(expected.size(), actual.size(), "seed " + seed);
    }

    @Test
    void the_due_events_run_as_a_pass_over_every_event_runs_them() {
        for (long seed = 0; seed < 400; seed++) {
            agree(seed, false, false);
        }
    }

    @Test
    void an_event_put_back_while_its_pass_is_still_to_reach_it_runs_as_upstreams() {
        for (long seed = 0; seed < 400; seed++) {
            agree(seed, true, false);
        }
    }

    @Test
    void a_pass_a_run_not_built_ends_leaves_the_events_it_had_not_reached_where_they_were() {
        for (long seed = 0; seed < 400; seed++) {
            agree(seed, true, true);
        }
    }

    /** The cost bound: a pass over idle events visits none of them. */
    @Test
    void a_pass_visits_only_the_events_due() {
        EventStore store = new EventStore(line -> {});
        List<String> ran = new ArrayList<>();
        for (int i = 0; i < 10_000; i++) {
            store.add(new GameEvent(null, "idle", GameEvent.Dedup.ALLOW_MULTIPLE, 1_000) {
                @Override
                protected void run() {}
            });
        }
        int[] order = {3, 1, 2};
        for (int k : order) {
            store.add(new GameEvent(null, "every " + k, GameEvent.Dedup.ALLOW_MULTIPLE, k) {
                @Override
                protected void run() {
                    ran.add(name());
                }
            });
        }
        long before = store.visited;
        for (int t = 0; t < 6; t++) {
            store.runNonPlayer();
            store.cleanup();
        }
        assertEquals(6 + 3 + 2, store.visited - before, "only the three short events were visited");
        assertEquals(List.of("every 1", "every 1", "every 2", "every 3", "every 1", "every 1", "every 2", "every 1",
                "every 3", "every 1", "every 2"), ran, "the ones due together run in the order they were added");
        assertTrue(store.tracked().size() > 10_000);
    }
}
