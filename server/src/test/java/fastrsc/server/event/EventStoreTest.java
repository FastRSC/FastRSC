package fastrsc.server.event;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

class EventStoreTest {

    @Test
    void a_plugin_event_refuses_its_twin_until_the_cleanup_after_it_ran() {
        EventStore store = new EventStore(line -> {});
        Player p = new Player("a", 1L, 1, 0);
        List<String> ran = new ArrayList<>();
        assertTrue(store.add(new PluginEvent(p, "Default.onWearObj", () -> ran.add("first"))));
        assertFalse(store.add(new PluginEvent(p, "Default.onWearObj", () -> ran.add("second"))));
        assertTrue(store.add(new PluginEvent(p, "Default.onRemoveObj", () -> ran.add("remove"))));
        store.runPlayer(p);
        assertEquals(List.of("first", "remove"), ran);
        assertFalse(store.add(new PluginEvent(p, "Default.onWearObj", () -> ran.add("third"))));
        store.cleanup();
        assertTrue(store.add(new PluginEvent(p, "Default.onWearObj", () -> ran.add("third"))));
    }

    @Test
    void a_not_built_event_stops_the_pass_or_contained_stops_only_itself() {
        List<String> logged = new ArrayList<>();
        for (fastrsc.server.NotBuilt.Mode mode : fastrsc.server.NotBuilt.Mode.values()) {
            fastrsc.server.NotBuilt notBuilt = new fastrsc.server.NotBuilt(mode, logged::add, t -> {});
            EventStore store = new EventStore(line -> {}, () -> notBuilt);
            List<String> ran = new ArrayList<>();
            GameEvent gap = new GameEvent(null, "gap", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
                @Override
                protected void run() {
                    throw new UnsupportedOperationException("not built: Gap.run");
                }
            };
            store.add(gap);
            store.add(new GameEvent(null, "after", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
                @Override
                protected void run() {
                    ran.add("after");
                }
            });
            if (mode == fastrsc.server.NotBuilt.Mode.STOP) {
                org.junit.jupiter.api.Assertions.assertThrows(UnsupportedOperationException.class, store::runNonPlayer);
                assertEquals(List.of(), ran);
                assertTrue(gap.running());
            } else {
                store.runNonPlayer();
                assertEquals(List.of("after"), ran);
                assertFalse(gap.running());
                assertEquals(List.of("NOT BUILT, contained: the event gap of the world failed: not built: Gap.run"), logged);
            }
        }
    }

    /** A guard no caller should take, reached all the same: it stops the pass as a gap does, or contained goes to its own line. */
    @Test
    void an_unreachable_guard_stops_the_pass_or_contained_is_logged_apart() {
        for (fastrsc.server.NotBuilt.Mode mode : fastrsc.server.NotBuilt.Mode.values()) {
            List<String> gaps = new ArrayList<>();
            List<String> guards = new ArrayList<>();
            fastrsc.server.NotBuilt notBuilt = new fastrsc.server.NotBuilt(mode, gaps::add, guards::add, t -> {});
            EventStore store = new EventStore(line -> {}, () -> notBuilt);
            GameEvent guard = new GameEvent(null, "guard", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
                @Override
                protected void run() {
                    throw new fastrsc.server.Unreachable("no caller does this");
                }
            };
            store.add(guard);
            if (mode == fastrsc.server.NotBuilt.Mode.STOP) {
                org.junit.jupiter.api.Assertions.assertThrows(fastrsc.server.Unreachable.class, store::runNonPlayer);
                assertTrue(guard.running());
            } else {
                store.runNonPlayer();
                assertFalse(guard.running());
                assertEquals(List.of("UNREACHABLE, contained: the event guard of the world failed: unreachable: no caller does this"), guards);
            }
            assertEquals(List.of(), gaps);
        }
    }

    /**
     * The de-duplication key is the username hash's (Player.java:452), so an event of an earlier session still in the
     * store holds off the same event of the next; but each session runs only its own (docs/item-integrity.md §15.4).
     */
    @Test
    void a_player_is_the_same_owner_across_logins_for_the_key_and_runs_its_own_events() {
        EventStore store = new EventStore(line -> {});
        Player before = new Player("a", 7L, 1, 0);
        Player after = new Player("a", 7L, 1, 0);
        assertTrue(store.add(new PluginEvent(before, "Default.onWearObj", () -> {})));
        assertFalse(store.add(new PluginEvent(after, "Default.onWearObj", () -> {})));
        assertEquals(1, store.playerEvents(before).size());
        assertEquals(0, store.playerEvents(after).size());
    }

    /**
     * A player gone from the world owns no event: one made for it is not taken, so nothing fires against it, where
     * upstream files it under the username hash, a deliberate deviation (design §2, D-events-end-with-membership).
     */
    @Test
    void a_gone_player_takes_no_event_and_its_own_are_stopped() {
        EventStore store = new EventStore(line -> {});
        Player p = new Player("a", 7L, 1, 0);
        p.membership.admitted();
        GameEvent held = new PluginEvent(p, "Default.onWearObj", () -> {});
        assertTrue(store.add(held));
        p.membership.ended();
        store.stopPlayer(p);
        assertFalse(held.running());
        assertFalse(store.add(new PluginEvent(p, "Default.onTalkNpc", () -> {})));
        store.cleanup();
        assertEquals(0, store.playerEvents(p).size());
    }

    /**
     * The event phase runs the events as they stood when it began, in insertion order: one added by an event of the pass
     * waits for the next, one removed by an event of the pass still runs in it; a pass a refusal ended leaves the next whole.
     */
    @Test
    void the_event_phase_runs_the_events_it_began_with() {
        EventStore store = new EventStore(line -> {});
        List<String> ran = new ArrayList<>();
        boolean[] fail = {false};
        boolean[] adds = {true};
        GameEvent[] removed = new GameEvent[1];
        GameEvent first = new GameEvent(null, "first", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
            @Override
            protected void run() {
                ran.add("first");
                if (removed[0] != null) {
                    store.remove(removed[0]);
                    removed[0] = null;
                }
                if (adds[0]) {
                    adds[0] = false;
                    store.add(new GameEvent(null, "added", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
                        @Override
                        protected void run() {
                            ran.add("added");
                        }
                    });
                }
                if (fail[0]) {
                    fail[0] = false;
                    throw new UnsupportedOperationException("not built: First.run");
                }
            }
        };
        GameEvent second = new GameEvent(null, "second", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
            @Override
            protected void run() {
                ran.add("second");
            }
        };
        store.add(first);
        store.add(second);
        removed[0] = second;
        store.runNonPlayer();
        assertEquals(List.of("first", "second"), ran, "the removed one still runs; the added one waits");
        ran.clear();
        store.runNonPlayer();
        assertEquals(List.of("first", "added"), ran);
        ran.clear();
        fail[0] = true;
        org.junit.jupiter.api.Assertions.assertThrows(UnsupportedOperationException.class, store::runNonPlayer);
        store.runNonPlayer();
        assertEquals(List.of("first", "first", "added"), ran);
    }

    /** 20,000 events waiting, as a pile of drops' removals do: a pass over them makes no copy of them. */
    @Test
    void a_pass_over_many_waiting_events_allocates_no_snapshot() {
        EventStore store = new EventStore(line -> {});
        for (int i = 0; i < 20_000; i++) {
            store.add(new WorldEvent("Register Item", 300, () -> {}));
        }
        store.runNonPlayer();
        var threads = (com.sun.management.ThreadMXBean) java.lang.management.ManagementFactory.getThreadMXBean();
        long before = threads.getCurrentThreadAllocatedBytes();
        for (int pass = 0; pass < 10; pass++) {
            store.runNonPlayer();
        }
        long allocated = threads.getCurrentThreadAllocatedBytes() - before;
        assertTrue(allocated < 10_000, "10 passes allocated " + allocated + " bytes");
    }

    @Test
    void a_delay_counts_down_before_it_runs() {
        EventStore store = new EventStore(line -> {});
        List<Long> ran = new ArrayList<>();
        long[] tick = {0};
        store.add(new GameEvent(null, "every third", GameEvent.Dedup.ALLOW_MULTIPLE, 3) {
            @Override
            protected void run() {
                ran.add(tick[0]);
            }
        });
        for (tick[0] = 0; tick[0] < 9; tick[0]++) {
            store.runNonPlayer();
        }
        assertEquals(List.of(2L, 5L, 8L), ran);
    }
    /** An event of a class of its own, as content's ports of upstream's events are. */
    private static class Hourly extends GameEvent {
        Hourly(GameEvent.Dedup dedup) {
            super(null, dedup, 1);
        }

        @Override
        protected void run() {
            running = false;
        }
    }

    private static final class Holiday extends Hourly {
        Holiday() {
            super(GameEvent.Dedup.ONE_PER_SERVER);
        }
    }

    @Test
    void events_named_by_their_class_are_found_by_exactly_that_class_in_insertion_order() {
        EventStore store = new EventStore(line -> {});
        Hourly a = new Hourly(GameEvent.Dedup.ALLOW_MULTIPLE);
        Hourly b = new Hourly(GameEvent.Dedup.ALLOW_MULTIPLE);
        Holiday h = new Holiday();
        assertTrue(store.add(a));
        assertTrue(store.add(h));
        assertFalse(store.add(new Holiday()), "one per server under its class's name");
        assertTrue(store.add(b));
        assertEquals(List.of(a, b), store.ofType(Hourly.class), "a subclass is not its superclass's type");
        assertEquals(List.of(h), store.ofType(Holiday.class));
        assertEquals(List.of(a, h, b), store.tracked());
        store.runNonPlayer();
        store.cleanup();
        assertFalse(store.hasType(Hourly.class));
        assertEquals(List.of(), store.tracked());
        assertTrue(store.add(new Holiday()));
        assertTrue(store.hasType(Holiday.class));
    }

    @Test
    void an_instance_of_a_class_is_found_as_a_scan_of_every_event_finds_it() {
        EventStore store = new EventStore(line -> {});
        Hourly a = new Hourly(GameEvent.Dedup.ALLOW_MULTIPLE);
        Holiday h = new Holiday();
        assertFalse(store.hasInstanceOf(Hourly.class));
        store.add(a);
        assertTrue(store.hasInstanceOf(Hourly.class));
        assertFalse(store.hasInstanceOf(Holiday.class), "a superclass's event is not its subclass's");
        store.add(h);
        store.remove(a);
        assertTrue(store.hasInstanceOf(Hourly.class), "a subclass's event is its superclass's");
        assertTrue(store.hasInstanceOf(GameEvent.class));
        store.runNonPlayer();
        store.cleanup();
        for (Class<?> c : List.of(Hourly.class, Holiday.class, GameEvent.class)) {
            assertEquals(store.tracked().stream().anyMatch(c::isInstance), store.hasInstanceOf(c), c.getSimpleName());
        }
        assertFalse(store.hasInstanceOf(GameEvent.class));
    }

    @Test
    void a_cleanup_takes_each_event_stopped_however_and_keeps_one_running_again() {
        EventStore store = new EventStore(line -> {});
        store.checkStops(true);
        Player p = new Player("a", 1L, 1, 0);
        List<String> ran = new ArrayList<>();
        Counted byStop = new Counted(p, "by stop", ran, e -> {});
        Counted byRun = new Counted(p, "by run", ran, Counted::clearFlag);
        Counted byThrow = new Counted(p, "by throw", ran, e -> {
            throw new IllegalStateException("thrown");
        });
        Counted addedStopped = new Counted(p, "added stopped", ran, e -> {});
        Counted again = new Counted(p, "again", ran, e -> {});
        Counted going = new Counted(p, "going", ran, e -> {});
        Counted world = new Counted(null, "the world's", ran, Counted::clearFlag);
        addedStopped.stop();
        for (Counted e : List.of(byStop, byRun, byThrow, addedStopped, again, going, world)) {
            assertTrue(store.add(e));
        }
        byStop.stop();
        store.runPlayer(p);
        store.runNonPlayer();
        again.stop();
        again.again();
        store.cleanup();
        assertEquals(List.of("by run", "by throw", "again", "going", "the world's"), ran);
        assertEquals(List.of(again, going), store.tracked());
        assertEquals(List.of(again, going), store.playerEvents(p));
    }

    @Test
    void a_flag_cleared_outside_stop_and_the_events_own_run_fails_the_check() {
        EventStore store = new EventStore(line -> {});
        store.checkStops(true);
        Counted e = new Counted(null, "cleared", new ArrayList<>(), x -> {});
        store.add(e);
        e.clearFlag();
        org.junit.jupiter.api.Assertions.assertThrows(IllegalStateException.class, store::cleanup);
    }

    /**
     * An {@code Error} from an event's run passes {@code GameTickEvent.call}'s catch of {@code Exception}
     * (GameTickEvent.java:57-66) into the pool's future, which {@code invokeAll} keeps and nobody reads
     * (GameEventHandler.java:84-91, :109-115): the pass goes on with the next event, and the event, neither stopped nor
     * counted down again, runs again every pass. The Error is logged, a
     * deliberate deviation (design §2, U106).
     */
    @Test
    void an_events_error_ends_only_its_run_and_it_runs_again_every_pass() {
        List<String> logged = new ArrayList<>();
        EventStore store = new EventStore(logged::add);
        Player p = new Player("a", 1L, 1, 0);
        List<String> ran = new ArrayList<>();
        Counted overflowing = new Counted(p, "overflowing", ran, e -> {
            throw new StackOverflowError();
        });
        store.add(overflowing);
        store.add(new Counted(p, "after", ran, e -> {}));
        store.runPlayer(p);
        store.runPlayer(p);
        assertEquals(List.of("overflowing", "after", "overflowing", "after"), ran);
        assertTrue(overflowing.running());
        assertEquals(2, logged.size(), "logged at each run: " + logged);
    }

    /** An event of {@code owner}'s that notes its runs in {@code ran}, then does {@code body}. */
    private static final class Counted extends GameEvent {
        private final List<String> ran;
        private final java.util.function.Consumer<Counted> body;

        Counted(fastrsc.server.model.Mob owner, String name, List<String> ran, java.util.function.Consumer<Counted> body) {
            super(owner, name, Dedup.ALLOW_MULTIPLE, 1);
            this.ran = ran;
            this.body = body;
        }

        @Override
        protected void run() {
            ran.add(name());
            body.accept(this);
        }

        void clearFlag() {
            running = false;
        }

        void again() {
            restart();
        }
    }
}
