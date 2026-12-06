package fastrsc.backbone.bus;

import java.sql.Connection;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;

/**
 * The bus for worlds in one JVM (design §8): the same contract as {@link PgBus}, in memory. One log in the bus's order,
 * the keyed state beside it; every endpoint reads the log from its own position.
 */
public final class MemoryBus implements Endpoint.Bus {

    private final Endpoint.Mode mode;
    /** The log from id {@code base + 1}: each entry a {@link Message} or a {@link Down}. */
    private final List<Object> log = new ArrayList<>();
    private long base;
    private long head;
    private final Map<StateKey, Message> state = new TreeMap<>();
    private final Set<Long> down = new HashSet<>();
    private final List<MemoryEndpoint> endpoints = new ArrayList<>();

    private record StateKey(int kind, long key, int scope) implements Comparable<StateKey> {
        @Override
        public int compareTo(StateKey o) {
            int c = Integer.compare(kind, o.kind);
            c = c != 0 ? c : Long.compare(key, o.key);
            return c != 0 ? c : Integer.compare(scope, o.scope);
        }
    }

    private record Down(long id, int world, long instance) {}

    public MemoryBus(Endpoint.Mode mode) {
        this.mode = mode;
    }

    @Override
    public synchronized Endpoint join(int world, long instance) {
        MemoryEndpoint e = new MemoryEndpoint(world, instance, new Endpoint.Snapshot(head, List.copyOf(state.values())));
        endpoints.add(e);
        return e;
    }

    private synchronized void append(MemoryEndpoint from, List<Message> batch) {
        if (down.contains(from.instance)) {
            from.fenced = true;
            return;
        }
        for (Message m : batch) {
            Message sent = m.sent(++head, from.world, from.instance);
            log.add(sent);
            keep(sent);
        }
    }

    @Override
    public boolean announceWithin(Connection c, Message m) {
        return false;
    }

    @Override
    public synchronized void announce(Message m) {
        Message sent = m.sent(++head, 0, 0);
        log.add(sent);
        keep(sent);
    }

    private void keep(Message m) {
        if (m.key() == null) {
            return;
        }
        StateKey k = new StateKey(m.kind(), m.key().key(), m.key().scope());
        Message kept = state.get(k);
        if (kept != null && kept.key().epoch() > m.key().epoch()) {
            return;
        }
        if (m.key().retire()) {
            state.remove(k);
        } else {
            state.put(k, m);
        }
    }

    /** The world {@code world}'s instance {@code instance} is down: what it kept goes, and every world is told. */
    public synchronized void worldDown(int world, long instance) {
        down.add(instance);
        log.add(new Down(++head, world, instance));
        state.values().removeIf(m -> m.from() == world && m.instance() == instance);
    }

    private synchronized List<Endpoint.Delivery> read(MemoryEndpoint e, long upTo) {
        List<Endpoint.Delivery> out = new ArrayList<>();
        for (long id = e.position + 1; id <= upTo; id++) {
            switch (log.get((int) (id - base - 1))) {
                case Message m when m.reaches(e.world) -> out.add(new Endpoint.Delivery.Received(m));
                case Down d -> out.add(new Endpoint.Delivery.WorldDown(d.world(), d.instance()));
                default -> {}
            }
        }
        e.position = Math.max(e.position, upTo);
        compact();
        return out;
    }

    /** Drops the log every open endpoint has read past. */
    private void compact() {
        long low = head;
        for (MemoryEndpoint e : endpoints) {
            low = Math.min(low, e.position);
        }
        int drop = (int) (low - base);
        if (drop >= 4096 || (drop > 0 && drop == log.size())) {
            log.subList(0, drop).clear();
            base = low;
        }
    }

    private synchronized long head() {
        return head;
    }

    private synchronized void leave(MemoryEndpoint e) {
        endpoints.remove(e);
    }

    @Override
    public void close() {}

    private final class MemoryEndpoint implements Endpoint {
        private final int world;
        private final long instance;
        private final Snapshot joined;
        private long position;
        private long watermark;
        private final List<Message> pending = new ArrayList<>();
        private volatile boolean fenced;

        MemoryEndpoint(int world, long instance, Snapshot joined) {
            this.world = world;
            this.instance = instance;
            this.joined = joined;
            this.position = joined.head();
            this.watermark = joined.head();
        }

        @Override
        public int world() {
            return world;
        }

        @Override
        public long instance() {
            return instance;
        }

        @Override
        public Mode mode() {
            return mode;
        }

        @Override
        public Snapshot joined() {
            return joined;
        }

        @Override
        public void post(Message m) {
            if (mode == Mode.LIVE) {
                append(this, List.of(m));
            } else {
                synchronized (pending) {
                    pending.add(m);
                }
            }
        }

        @Override
        public boolean postWithin(Connection c, Message m) {
            return false;
        }

        @Override
        public List<Delivery> arrived() {
            return read(this, mode == Mode.LIVE ? head() : watermark);
        }

        @Override
        public CompletableFuture<Void> flush() {
            List<Message> batch;
            synchronized (pending) {
                batch = List.copyOf(pending);
                pending.clear();
            }
            if (!batch.isEmpty()) {
                append(this, batch);
            }
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Void> catchUp() {
            watermark = head();
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public boolean fenced() {
            return fenced;
        }

        @Override
        public void close() {
            leave(this);
        }
    }
}
