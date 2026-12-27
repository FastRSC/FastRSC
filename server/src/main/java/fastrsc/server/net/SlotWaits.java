package fastrsc.server.net;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * A full world's waiters for a slot (fastrsc_engine_link::waits' full world): its hosted-family channels whose OPEN found
 * it full. Slots go round their owners in turn, each owner's in the order they began to wait: an owner with many waiting
 * takes no more of the slots than one with one, and none waits for ever while slots free. At most {@link #WAKES_A_TICK}
 * wake a tick, a woken one counted against the slots until its answer comes, and woken again when none came within
 * {@link #WOKEN_TICKS}. A deliberate deviation (design §2, D-hosted-family).
 */
final class SlotWaits {

    /** The most waiters woken in one tick. */
    static final int WAKES_A_TICK = 8;
    /** Ticks a woken waiter has to be answered before it is woken again. */
    static final int WOKEN_TICKS = 100;

    private static final class Waiting {
        final String owner;
        /** When it began to wait, in the order of all: its place among its owner's. */
        final long since;
        int tries;
        /** The tick it was woken, its answer not come yet; null for none. */
        Integer woken;

        Waiting(String owner, long since) {
            this.owner = owner;
            this.since = since;
        }
    }

    private final Map<Long, Waiting> waiting = new HashMap<>();
    /** The owners with a waiter not woken, the next to take a slot first. */
    private final ArrayDeque<String> turns = new ArrayDeque<>();
    private long next;

    /** {@code id} of {@code owner} waits: one woken and refused again tries once more, its place kept. Whether it began now. */
    synchronized boolean waitFor(long id, String owner) {
        Waiting w = waiting.get(id);
        boolean began = w == null;
        if (began) {
            w = new Waiting(owner, ++next);
            waiting.put(id, w);
        } else if (w.woken != null) {
            w.woken = null;
            w.tries++;
        }
        if (!turns.contains(w.owner)) {
            turns.addLast(w.owner);
        }
        return began;
    }

    /** {@code id} waits no more. Whether it was waiting. */
    synchronized boolean done(long id) {
        return waiting.remove(id) != null;
    }

    synchronized boolean waits(long id) {
        return waiting.containsKey(id);
    }

    /** Its tries since it began to wait; -1 for one not waiting. */
    synchronized int tries(long id) {
        Waiting w = waiting.get(id);
        return w == null ? -1 : w.tries;
    }

    /** The waiters to wake at tick {@code tick}, {@code free} the slots a login may take now. */
    synchronized List<Long> wake(int tick, long free) {
        long flying = 0;
        for (Waiting w : waiting.values()) {
            if (w.woken == null) {
                continue;
            }
            if (tick - w.woken < WOKEN_TICKS) {
                flying++;
                continue;
            }
            // Never answered: woken again with the next slot.
            w.woken = null;
            if (!turns.contains(w.owner)) {
                turns.addLast(w.owner);
            }
        }
        List<Long> out = new ArrayList<>();
        long slots = free - flying;
        while (slots > 0 && out.size() < WAKES_A_TICK) {
            String owner = turns.pollFirst();
            if (owner == null) {
                break;
            }
            List<Map.Entry<Long, Waiting>> theirs = new ArrayList<>();
            for (Map.Entry<Long, Waiting> e : waiting.entrySet()) {
                if (e.getValue().owner.equals(owner) && e.getValue().woken == null) {
                    theirs.add(e);
                }
            }
            if (theirs.isEmpty()) {
                continue;
            }
            theirs.sort(Comparator.comparingLong(e -> e.getValue().since));
            Map.Entry<Long, Waiting> first = theirs.get(0);
            first.getValue().woken = tick;
            out.add(first.getKey());
            slots--;
            if (theirs.size() > 1) {
                turns.addLast(owner);
            }
        }
        return out;
    }

    /** Every waiter gone. */
    synchronized void clear() {
        waiting.clear();
        turns.clear();
    }
}
