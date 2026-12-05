package fastrsc.harness.recording;

import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Header;
import fastrsc.harness.rrec.Layout;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RecordType;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import java.util.NavigableMap;
import java.util.Set;
import java.util.TreeMap;

/**
 * A recording held in memory and indexed by tick, built by feeding it records in file order. A replay
 * driver builds its target's side the same way, from the records it writes.
 *
 * <p>A record made between ticks is stamped with the tick counter then, which is the next tick to run
 * (the counter moves at the end of a tick, Server.java:770 at 273e630b6): it is due before that tick. One made
 * inside tick k can only be replayed before k + 1.
 *
 * <p>A recording with a window holds the last {@code window} ticks only: at each TICK_END it lets go of
 * the digests, annotations, due records and stream bytes that only earlier ticks need. Its META,
 * INIT, END, SAVED, LOGOUT and non-pacing HOST records, connection events and totals cover the whole
 * file.
 */
public final class Recording {

    /** The window of a recording held whole. */
    public static final int WHOLE = Integer.MAX_VALUE;

    /**
     * Host calls that only pace the world (record/replay design §1.2): they decide when a tick runs,
     * never what it does.
     */
    public static final Set<String> PACING = Set.of("hostExclusive", "hostDrive", "step", "ack", "wrote",
            "wroteOn", "tickOnce", "awaitNextTick", "awaitAccepted", "closedOn", "pause", "resume", "beforeTick");

    /** A record without a tick of its own, placed by where it lies, or one kept for context. */
    public record Annotation(long tick, Rec rec) {}

    private final Path path;
    private final Header header;
    private final int window;
    private boolean hasFooter;
    private boolean partialTail;
    private Meta meta = Meta.empty();
    private DigestFrame init;
    private DigestState state;
    private Rec.End end;
    private final TreeMap<Integer, ConnLog> conns = new TreeMap<>();
    private final List<Long> ticks = new ArrayList<>();
    private final TreeMap<Long, DigestState> digests = new TreeMap<>();
    private final TreeMap<Long, DigestFrame> frames = new TreeMap<>();
    /** What the world posted on a deployment's bus, by tick (§10.11). */
    private final TreeMap<Long, Rec.Bus> bus = new TreeMap<>();
    private final List<Annotation> annotations = new ArrayList<>();
    private final List<Annotation> unplaced = new ArrayList<>();
    private final TreeMap<Long, List<Rec>> dueBefore = new TreeMap<>();
    private final List<Rec.Logout> logouts = new ArrayList<>();
    private final List<Rec.Host> hosts = new ArrayList<>();
    private final TreeMap<String, Rec.Saved> saved = new TreeMap<>();
    private int fenceMismatches;
    private final Map<RecordType, Integer> counts = new EnumMap<>(RecordType.class);
    private long currentTick = Rec.NO_TICK;
    private boolean inTick;
    private long lastEnded = Rec.NO_TICK;
    private long firstTick = Rec.NO_TICK;
    private int tickCount;
    private Rec lateDue;

    /** @param window how many of the last ticks to hold; {@link #WHOLE} for every one */
    public Recording(Path path, Header header, int window) {
        if (window < 1) {
            throw new IllegalArgumentException("a window of " + window + " ticks");
        }
        this.path = path;
        this.header = header;
        this.window = window;
    }

    /** The whole file, every tick held. */
    public static Recording load(Path path) throws IOException {
        try (RecordingStream s = RecordingStream.open(path, WHOLE)) {
            s.readAll();
            return s.recording();
        }
    }

    /**
     * The whole file read through, holding only its last tick: what covers the whole file (META,
     * INIT, END, SAVED, totals, connection events, non-pacing HOST calls) in bounded memory.
     */
    public static Recording scan(Path path) throws IOException {
        try (RecordingStream s = RecordingStream.open(path, 1)) {
            s.readAll();
            return s.recording();
        }
    }

    void footer(boolean hasFooter, boolean partialTail) {
        this.hasFooter = hasFooter;
        this.partialTail = partialTail;
    }

    public void accept(Rec r) {
        counts.merge(r.type(), 1, Integer::sum);
        switch (r) {
            case Rec.Meta m -> meta = Meta.parse(m.json());
            case Rec.Init i -> {
                init = i.digest();
                state = DigestState.of(init);
            }
            case Rec.TickStart t -> {
                currentTick = t.tick();
                inTick = true;
                for (Annotation a : unplaced) {
                    annotations.add(new Annotation(t.tick(), a.rec()));
                }
                unplaced.clear();
            }
            case Rec.TickEnd t -> {
                DigestFrame d = t.digest();
                state = (state == null ? DigestState.empty() : state).apply(d);
                digests.put(d.tick(), state);
                frames.put(d.tick(), d);
                ticks.add(d.tick());
                if (firstTick == Rec.NO_TICK) {
                    firstTick = d.tick();
                }
                tickCount++;
                lastEnded = d.tick();
                inTick = false;
                if (window != WHOLE) {
                    release(d.tick() - window + 1);
                }
            }
            case Rec.ConnOpen c -> {
                conn(c.conn()).open = c;
                due(due(c.tick(), c.inTick()), c);
            }
            case Rec.In i -> conn(i.conn()).appendIn(i);
            case Rec.Out o -> conn(o.conn()).appendOut(o.bytes());
            case Rec.OutFence f -> {
                if (!conn(f.conn()).fence(f.tick(), f.kind(), f.offset())) {
                    fenceMismatches++;
                }
            }
            case Rec.Deliver d -> {
                conn(d.conn()).deliver(d);
                due(d.tick(), d);
            }
            case Rec.ClientClose c -> {
                conn(c.conn()).clientClose = c;
                due(c.tick(), c);
            }
            case Rec.ServerClose c -> conn(c.conn()).serverClose = c;
            case Rec.PeerClose c -> {
                ConnLog log = conn(c.conn());
                log.peerClose = c;
                log.outAtPeerClose = log.outSize();
            }
            case Rec.Admit a -> conn(a.conn()).admit = a;
            case Rec.Login l -> {
                ConnLog log = conn(l.conn());
                log.login(l);
                log.loginTick = placeHere();
            }
            case Rec.Join j -> conn(j.conn()).join = j;
            case Rec.SessionId s -> conn(s.conn()).sessionId = s;
            case Rec.Logout l -> {
                logouts.add(l);
                annotate(l.removalTick(), l);
            }
            case Rec.Host h -> {
                due(due(h.tick(), h.inTick()), h);
                annotate(h.tick(), h);
                if (!PACING.contains(h.call())) {
                    hosts.add(h);
                }
            }
            case Rec.Hook h -> annotate(h.tick(), h);
            case Rec.Async a -> annotate(a.tick(), a);
            case Rec.Mark m -> annotate(placeHere(), m);
            case Rec.Saved v -> saved.put(v.username(), v);
            case Rec.End e -> end = e;
            case Rec.Bus b -> bus.put(b.tick(), b);
            case Rec.Unknown u -> annotate(placeHere(), u);
        }
    }

    /** The tick a record made at {@code tick} must be replayed before. */
    public static long due(long tick, boolean inTick) {
        return inTick ? tick + 1 : tick;
    }

    private long placeHere() {
        if (inTick) {
            return currentTick;
        }
        return lastEnded == Rec.NO_TICK ? Rec.NO_TICK : lastEnded + 1;
    }

    private void annotate(long tick, Rec r) {
        if (tick == Rec.NO_TICK) {
            unplaced.add(new Annotation(tick, r));
        } else {
            annotations.add(new Annotation(tick, r));
        }
    }

    private void due(long tick, Rec r) {
        if (window != WHOLE && lastEnded != Rec.NO_TICK && tick <= lastEnded && lateDue == null) {
            lateDue = r;
        }
        dueBefore.computeIfAbsent(tick, k -> new ArrayList<>()).add(r);
    }

    /** Lets go of what only ticks before {@code tick} need. */
    private void release(long tick) {
        digests.headMap(tick).clear();
        frames.headMap(tick).clear();
        bus.headMap(tick).clear();
        dueBefore.headMap(tick).clear();
        int kept = 0;
        while (kept < ticks.size() && ticks.get(kept) < tick) {
            kept++;
        }
        ticks.subList(0, kept).clear();
        annotations.removeIf(a -> a.tick() < tick);
        for (ConnLog c : conns.values()) {
            c.release(tick);
        }
    }

    private ConnLog conn(int conn) {
        return conns.computeIfAbsent(conn, ConnLog::new);
    }

    public Path path() {
        return path;
    }

    public Header header() {
        return header;
    }

    public boolean hasFooter() {
        return hasFooter;
    }

    public boolean partialTail() {
        return partialTail;
    }

    public boolean wallClock() {
        return header.has(Layout.FLAG_WALL_CLOCK);
    }

    public Meta meta() {
        return meta;
    }

    public DigestFrame init() {
        return init;
    }

    public Rec.End end() {
        return end;
    }

    /** Every connection by ordinal. */
    public NavigableMap<Integer, ConnLog> conns() {
        return Collections.unmodifiableNavigableMap(conns);
    }

    public ConnLog conn(Integer conn, boolean create) {
        return create ? conn(conn) : conns.get(conn);
    }

    /** The ticks that ended and are held, in order. */
    public List<Long> ticks() {
        return Collections.unmodifiableList(ticks);
    }

    /** The first tick that ended, or {@link Rec#NO_TICK}. */
    public long firstTick() {
        return firstTick;
    }

    /** The last tick that ended, or {@link Rec#NO_TICK}. */
    public long lastTick() {
        return lastEnded;
    }

    /** How many ticks ended. */
    public int tickCount() {
        return tickCount;
    }

    /**
     * A record due before a tick whose TICK_END came before it, against the writer's guarantee
     * (§10.3): a recording read with a window has replayed that tick without it. Null when none.
     */
    public Rec lateDue() {
        return lateDue;
    }

    public boolean ended(long tick) {
        return digests.containsKey(tick);
    }

    /** The digest after {@code tick}, or null when it did not end. */
    public DigestState digestAfter(long tick) {
        return digests.get(tick);
    }

    /** What the world posted on its deployment's bus in {@code tick}, or null when the file has no BUS record for it. */
    public Rec.Bus bus(long tick) {
        return bus.get(tick);
    }

    /** The TICK_END frame of {@code tick}, or null. */
    public DigestFrame frame(long tick) {
        return frames.get(tick);
    }

    public DigestState initState() {
        return init == null ? null : DigestState.of(init);
    }

    /**
     * The records due before a tick in {@code (after, tick]}, by due tick then record order: what must
     * happen before {@code tick} when {@code after} was the last tick to run.
     */
    public List<Rec> dueBetween(long after, long tick) {
        List<Rec> out = new ArrayList<>();
        var range = after == Rec.NO_TICK ? dueBefore.headMap(tick, true) : dueBefore.subMap(after, false, tick, true);
        for (List<Rec> l : range.values()) {
            out.addAll(l);
        }
        return out;
    }

    /**
     * The records due before ticks after {@code tick}, which never ran, by due tick: what came in
     * between the last tick and the end of the lease (§10.4: a config request answered then).
     */
    public NavigableMap<Long, List<Rec>> dueAfter(long tick) {
        return Collections.unmodifiableNavigableMap(tick == Rec.NO_TICK ? dueBefore : dueBefore.tailMap(tick, false));
    }

    /** The annotations of the ticks held, then those not yet placed. */
    public List<Annotation> annotations() {
        List<Annotation> out = new ArrayList<>(annotations);
        out.addAll(unplaced);
        return out;
    }

    /** Every HOST record whose call is not {@link #PACING}, in file order. */
    public List<Rec.Host> hosts() {
        return Collections.unmodifiableList(hosts);
    }

    /** SAVED records by username: each saved character's digest as the file closed. */
    public NavigableMap<String, Rec.Saved> saved() {
        return Collections.unmodifiableNavigableMap(saved);
    }

    /** OUT_FENCE records whose offset is not the running total of their conn's OUT bytes. */
    public int fenceMismatches() {
        return fenceMismatches;
    }

    public List<Rec.Logout> logouts() {
        return Collections.unmodifiableList(logouts);
    }

    public Map<RecordType, Integer> counts() {
        return Collections.unmodifiableMap(counts);
    }

    public long bytesIn() {
        return conns.values().stream().mapToLong(ConnLog::inSize).sum();
    }

    public long bytesOut() {
        return conns.values().stream().mapToLong(ConnLog::outSize).sum();
    }

    public int asyncCount() {
        return counts.getOrDefault(RecordType.ASYNC, 0);
    }
}
