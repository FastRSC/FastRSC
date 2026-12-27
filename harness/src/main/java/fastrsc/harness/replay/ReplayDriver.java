package fastrsc.harness.replay;

import fastrsc.harness.compare.DivergenceReport;
import fastrsc.harness.compare.Finding;
import fastrsc.harness.compare.Normaliser;
import fastrsc.harness.compare.TickComparator;
import fastrsc.harness.recording.ConnLog;
import fastrsc.harness.recording.Meta;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.recording.RecordingStream;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.Rec.FenceKind;
import fastrsc.harness.rrec.RecordCodec;
import fastrsc.harness.rrec.RrecWriter;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import tools.jackson.databind.node.ObjectNode;

/**
 * Replays one recording into a target server (record/replay design §4.1): host-exclusive lockstep,
 * one plain TCP client per recorded connection, each tick's recorded inbound ranges written before the
 * tick and each connection's output read by its recorded length after it. The target's side is built
 * as a {@link Recording} from what the driver reads, and written out as a {@code .rrec} when asked.
 *
 * <p>The recording streams from its file one tick ahead of the replay, and both sides hold the last
 * {@link DivergenceReport#WINDOW} ticks only; a divergence reads {@link DivergenceReport#CONTEXT_TICKS}
 * more of the file for the report's context.
 */
public final class ReplayDriver {

    /**
     * @param readTimeoutMs how long a connection may take to deliver its recorded output for a tick
     * @param quietMs how long to wait after the last tick for output the recording does not have
     */
    public record Options(long tickTimeoutMs, long readTimeoutMs, long acceptTimeoutMs, long quietMs, List<Normaliser> normalisers) {

        public static Options defaults() {
            return new Options(10_000, 5_000, 5_000, 50, List.of());
        }
    }

    /**
     * Where a {@link #replay} spent its time, in milliseconds: the target's boot, its {@code tickOnce} calls, the
     * harness's own work between them (input, output, the comparison), and the tail after the last tick with SAVED.
     */
    public record Phases(long bootMs, long ticksMs, long harnessMs, long tailMs) {}

    public Phases phases() {
        long ms = 1_000_000;
        return new Phases(bootNs / ms, tickNs / ms, (runNs - bootNs - tickNs - tailNs) / ms, tailNs / ms);
    }

    /** The END reason of a recording that {@code recordTo(null)} closed, after its SAVED records. */
    static final String FINISHED = "finished";

    public sealed interface Outcome {

        record Clean(long ticks) implements Outcome {}

        /** @param actualDump the target's {@code dump()} at the tick, when the digest differs */
        record Diverged(long tick, List<Finding> findings, long rngAgreedThrough, String actualDump) implements Outcome {}

        record Refused(String reason) implements Outcome {}

        record Failed(long tick, String error) implements Outcome {}
    }

    private final Recording recording;
    private final Target target;
    private final Options options;
    private Recording expected;
    private final Recording actual;
    private final RrecWriter writer;
    private final ObjectNode replayInfo;
    private final TreeMap<Integer, ReplayConnection> conns = new TreeMap<>();
    private final Map<Integer, Long> emitted = new HashMap<>();
    private final Map<Integer, Long> inEmitted = new HashMap<>();
    private final Map<Integer, Boolean> closeChecked = new HashMap<>();
    /** Client closes due before the tick about to run that wait for its pre-tick pass: made after it, in step C. */
    private final Map<Integer, Rec.ClientClose> closeAfterPass = new HashMap<>();
    /** The connections not opened yet, by the tick the replay opens each before ({@link #openBefore}). */
    private final TreeMap<Long, List<Rec.ConnOpen>> opens = new TreeMap<>();
    private final List<String> notes = new ArrayList<>();
    private final Boot boot;
    private RecordCodec.ServerDigest lastDigest;
    /** The relabel replay's choice of players to play as seats, or null for a plain replay. */
    private Relabel.Config relabelConfig;
    private Relabel relabel;
    private TickComparator comparator;
    private String savedNotCompared = "the target did not boot";
    private int savedCompared = -1;
    /** Where the replay's time went, in nanoseconds: the boot, the target's ticks, the tail and SAVED, the whole run. */
    private long bootNs;
    private long tickNs;
    private long tailNs;
    private long runNs;

    /**
     * @param recording the file to replay, as {@link Recording#scan} or {@link Recording#load} read it:
     *     its META, INIT, END and HOST calls; the replay streams the file again from its path
     * @param boot the conf and overrides the target boots with
     * @param writer where the target's side goes as a {@code .rrec}, or null
     * @param replayInfo what META's {@code replay} says about this run
     */
    public ReplayDriver(Recording recording, Target target, Boot boot, Options options, RrecWriter writer, ObjectNode replayInfo) {
        this.recording = recording;
        this.target = target;
        this.boot = boot;
        this.options = options;
        this.writer = writer;
        this.replayInfo = replayInfo;
        this.expected = recording;
        this.actual = new Recording(recording.path(), recording.header(), DivergenceReport.WINDOW);
        for (ConnLog c : recording.conns().values()) {
            if (c.open() != null) {
                opens.computeIfAbsent(openBefore(c), t -> new ArrayList<>()).add(c.open());
            }
        }
    }

    /**
     * The tick a connection is opened before: the one its ADMIT names, as the server takes a connection in only in the
     * pre-login pass between ticks (§10.7). One the IO thread accepted between ticks after that pass had begun, before
     * tick k, is stamped due before k and admitted, its session id decided, before k + 1; opened before k, it would be
     * admitted a tick early. Without an ADMIT (accepted after the lease's last pass, or a recorder that writes none), the
     * tick its CONN_OPEN is due before. A client close due earlier comes first: the connection opens before it.
     */
    private static long openBefore(ConnLog c) {
        long t = c.admit() != null ? c.admit().tick() : Recording.due(c.open().tick(), c.open().inTick());
        return c.clientClose() != null ? Math.min(t, c.clientClose().tick()) : t;
    }

    /**
     * The connections to open before tick {@code k}: every one not yet opened whose {@link #openBefore} is {@code k} or
     * earlier, by accept ordinal. {@link Long#MAX_VALUE} takes every one left.
     */
    private List<Rec.ConnOpen> opensBefore(long k) {
        var through = opens.headMap(k, true);
        List<Rec.ConnOpen> out = new ArrayList<>();
        through.values().forEach(out::addAll);
        through.clear();
        out.sort((a, b) -> Integer.compare(a.conn(), b.conn()));
        return out;
    }

    /**
     * The recording's side as the replay streamed it: its last ticks, and past a divergence the context
     * after it. Before a replay, the recording given.
     */
    public Recording expected() {
        return expected;
    }

    /** The target's side so far: its last ticks. */
    public Recording actual() {
        return actual;
    }

    /**
     * Plays the players {@code config} chooses as hosted seats ({@link Relabel}, the relabel replay), from the next
     * {@link #replay} on.
     */
    public void relabel(Relabel.Config config) {
        this.relabelConfig = config;
    }

    /** What the relabelling did, or null for a plain replay or one that did not boot. */
    public String relabelSummary() {
        return relabel == null ? null : relabel.summary();
    }

    /** What the reader of a report should know about this run, what the relabelling did last. */
    public List<String> notes() {
        List<String> all = new ArrayList<>(notes);
        if (relabel != null) {
            all.add(relabel.summary());
        }
        return List.copyOf(all);
    }

    /** How many saved characters the recording's end held when the replay compared them; -1 when it did not. */
    public int savedCompared() {
        return savedCompared;
    }

    /** Why the replay did not compare SAVED, or null when it did. */
    public String savedSkipped() {
        if (savedCompared >= 0) {
            return null;
        }
        return savedNotCompared != null ? savedNotCompared : "the replay stopped before the end";
    }

    /**
     * The target as a server in this JVM, for what a replay reaches in its memory (a hosted engine's link, a hosted
     * token, the engine feed, a relabel replay's seats); a process target refuses the replay.
     */
    private TargetServer inJvm(String what) {
        if (target instanceof TargetServer s) {
            return s;
        }
        throw new Target.Refusal(what + " needs the target in this JVM, not " + target);
    }

    /**
     * Why a replay of {@code r} into {@code target} cannot compare SAVED, or null: the target has no
     * {@code saved()}, or the recording did not end where its recorder writes them ({@code recordTo(null)},
     * END reason {@code finished}).
     */
    public static String savedRefusal(Recording r, Target target) {
        if (!target.hasSaved()) {
            return "the target has no saved() returning byte[]";
        }
        if (r.end() == null) {
            return "the recording has no END";
        }
        if (!r.end().reason().equals(FINISHED)) {
            return "the recording ended \"" + r.end().reason() + "\", not by recordTo(null)";
        }
        return null;
    }

    /** Why {@code r}, read whole or scanned, cannot be replayed, or null. */
    public static String refusal(Recording r) {
        if (r.wallClock()) {
            return "a wall-clock lease";
        }
        for (Rec.Host h : r.hosts()) {
            if (h.call().equals("tickLength")) {
                return "the host set the tick length (" + h + ")";
            }
            if (h.call().equals("lockstep") && !h.args().isEmpty() && Boolean.FALSE.equals(h.args().getFirst())) {
                return "the host turned lockstep off (" + h + ")";
            }
        }
        if (r.meta().baseConf() == null) {
            return "META names no base conf";
        }
        if (r.init() == null) {
            return "no INIT";
        }
        return null;
    }

    /** Replays the whole recording, comparing every tick; stops at the first divergence. */
    public Outcome replay() {
        String refusal = refusal(recording);
        if (refusal != null) {
            return new Outcome.Refused(refusal);
        }
        return run(true, Rec.NO_TICK);
    }

    /**
     * Replays up to and including {@code tick} without comparing, and returns the target's
     * {@code dump()} there: the other side of a digest divergence.
     */
    public String driveToAndDump(long tick) {
        Outcome o = run(false, tick);
        if (!(o instanceof Outcome.Clean)) {
            throw new IllegalStateException("the replay to tick " + tick + " did not get there: " + o);
        }
        return target.dump();
    }

    private Outcome run(boolean compare, long stopAfter) {
        long tick = Rec.NO_TICK;
        long runStart = System.nanoTime();
        EngineFeedSink feed = null;
        try (RecordingStream stream = RecordingStream.open(recording.path(), DivergenceReport.WINDOW)) {
            expected = stream.recording();
            long t0 = System.nanoTime();
            boot();
            bootNs = System.nanoTime() - t0;
            feed = System.getProperty(EngineFeedSink.PROPERTY) == null ? null
                    : EngineFeedSink.open(recording.path(), inJvm("the engine feed's dump"));
            savedNotCompared = compare ? savedRefusal(recording, target) : "the replay only drives to a tick";
            replayInfo.put("saved", savedNotCompared == null);
            emit(new Rec.Meta(recording.meta().withReplay(replayInfo).text()));
            target.initDigest();
            long k = stream.next();
            emit(new Rec.Init(digestFrame()));
            comparator = new TickComparator(expected, actual, options.normalisers(), false);
            if (relabelConfig != null) {
                relabel = new Relabel(relabelConfig, recording, inJvm("a relabel replay"), comparator::ignorePurpose);
                relabel.start();
            }
            if (compare) {
                List<Finding> f = comparator.compareInit();
                if (!f.isEmpty()) {
                    return finish(diverged(stream, Rec.NO_TICK, f, Rec.NO_TICK, null), Rec.NO_TICK);
                }
            }
            long last = Rec.NO_TICK;
            for (; k != Rec.NO_TICK; k = stream.next()) {
                tick = k;
                checkOrder();
                List<Finding> control = new ArrayList<>();
                betweenTicks(expected.dueBetween(last, k), k, true, control);
                if (!control.isEmpty() && compare) {
                    return finish(diverged(stream, k, control, comparator.rngAgreedThrough(), null), last);
                }
                long t1 = System.nanoTime();
                boolean ran = target.tickOnce(options.tickTimeoutMs());
                tickNs += System.nanoTime() - t1;
                if (feed != null && ran) {
                    feed.tick();
                }
                if (!ran) {
                    control.add(new Finding.TickNotRun(k, "tickOnce(" + options.tickTimeoutMs() + " ms) returned false"));
                    return finish(compare ? diverged(stream, k, control, comparator.rngAgreedThrough(), null)
                            : new Outcome.Diverged(k, control, comparator.rngAgreedThrough(), null), last);
                }
                for (Rec.Mark m : marks(k)) {
                    emit(m);
                }
                emit(new Rec.TickStart(k));
                afterTick(k, control);
                emit(new Rec.TickEnd(digestFrame()));
                last = k;
                if (!compare) {
                    if (k == stopAfter) {
                        return new Outcome.Clean(k);
                    }
                    continue;
                }
                List<Finding> findings = new ArrayList<>(control);
                findings.addAll(comparator.compareTick(k));
                if (!findings.isEmpty()) {
                    String dump = findings.stream().anyMatch(f -> f instanceof Finding.Digest) ? target.dump() : null;
                    return finish(diverged(stream, k, findings, comparator.rngAgreedThrough(), dump), k);
                }
            }
            if (!compare) {
                throw new IllegalStateException("the recording has no tick " + stopAfter);
            }
            checkOrder();
            long t2 = System.nanoTime();
            List<Finding> tail = afterLastTick(last, comparator);
            tail.addAll(saved(comparator));
            tailNs = System.nanoTime() - t2;
            if (!tail.isEmpty()) {
                return finish(new Outcome.Diverged(last, tail, comparator.rngAgreedThrough(), null), last);
            }
            return finish(new Outcome.Clean(expected.tickCount()), last);
        } catch (Target.Refusal e) {
            return finish(new Outcome.Refused(e.getMessage()), tick);
        } catch (IOException | RuntimeException e) {
            return finish(new Outcome.Failed(tick, Failures.describe(e)), tick);
        } finally {
            runNs = System.nanoTime() - runStart;
            if (feed != null) {
                try {
                    feed.close();
                } catch (IOException e) {
                    throw new java.io.UncheckedIOException(e);
                }
            }
            for (ReplayConnection c : conns.values()) {
                try {
                    c.close();
                } catch (IOException ignored) {
                    // the socket is gone either way
                }
            }
        }
    }

    /**
     * The same replay one step at a time, for a host stepping several worlds together (§10.11): {@link Stepped#open},
     * then per tick {@link Stepped#next}, {@link Stepped#between}, {@link Stepped#tick} and {@link Stepped#after}, then
     * {@link Stepped#end}. Each returns the outcome once the replay is over (a divergence, a failure, the end), else
     * null. The target may run already ({@link Target#attached}): then it is not booted here.
     */
    public Stepped stepped() {
        return new Stepped();
    }

    public final class Stepped implements AutoCloseable {
        private RecordingStream stream;
        private long last = Rec.NO_TICK;
        private long k = Rec.NO_TICK;
        private final List<Finding> control = new ArrayList<>();
        private Outcome outcome;

        private Stepped() {}

        /** The outcome, once one was returned. */
        public Outcome outcome() {
            return outcome;
        }

        /** Opens the file, boots the target unless it runs already, and compares INIT. */
        public Outcome open() {
            String refusal = refusal(recording);
            if (refusal != null) {
                return outcome = new Outcome.Refused(refusal);
            }
            try {
                stream = RecordingStream.open(recording.path(), DivergenceReport.WINDOW);
                expected = stream.recording();
                if (!target.attached()) {
                    boot();
                }
                savedNotCompared = savedRefusal(recording, target);
                replayInfo.put("saved", savedNotCompared == null);
                emit(new Rec.Meta(recording.meta().withReplay(replayInfo).text()));
                target.initDigest();
                k = stream.next();
                emit(new Rec.Init(digestFrame()));
                comparator = new TickComparator(expected, actual, options.normalisers(), false);
                if (relabelConfig != null) {
                    relabel = new Relabel(relabelConfig, recording, inJvm("a relabel replay"), comparator::ignorePurpose);
                    relabel.start();
                }
                List<Finding> f = comparator.compareInit();
                if (!f.isEmpty()) {
                    return outcome = finish(diverged(stream, Rec.NO_TICK, f, Rec.NO_TICK, null), Rec.NO_TICK);
                }
                return null;
            } catch (IOException | RuntimeException e) {
                return failed(e);
            }
        }

        /** The tick to run next, or {@link Rec#NO_TICK} once the recording has none. */
        public long next() {
            return k;
        }

        /** Step A before {@link #next}: the host calls, connects, inbound ranges and client closes due before it. */
        public Outcome between() {
            try {
                checkOrder();
                control.clear();
                betweenTicks(expected.dueBetween(last, k), k, true, control);
                if (!control.isEmpty()) {
                    return outcome = finish(diverged(stream, k, control, comparator.rngAgreedThrough(), null), last);
                }
                return null;
            } catch (IOException | RuntimeException e) {
                return failed(e);
            }
        }

        /** Step B: the tick. */
        public Outcome tick() {
            try {
                if (!target.tickOnce(options.tickTimeoutMs())) {
                    control.add(new Finding.TickNotRun(k, "tickOnce(" + options.tickTimeoutMs() + " ms) returned false"));
                    return outcome = finish(diverged(stream, k, control, comparator.rngAgreedThrough(), null), last);
                }
                return null;
            } catch (RuntimeException e) {
                return failed(e);
            }
        }

        /**
         * Step C: the tick's output read and compared; {@code bus}, what the world posted on its deployment's bus in the
         * tick (null for a world on its own), goes into the target's side and is compared with the recording's.
         */
        public Outcome after(byte[] bus) {
            try {
                for (Rec.Mark m : marks(k)) {
                    emit(m);
                }
                emit(new Rec.TickStart(k));
                // A tick in which the world posted nothing has no BUS record, as the recorder writes it.
                Rec.Bus actualBus = bus == null || bus.length == 1 && bus[0] == 0 ? null : new Rec.Bus(k, bus);
                if (actualBus != null) {
                    emit(actualBus);
                }
                afterTick(k, control);
                emit(new Rec.TickEnd(digestFrame()));
                last = k;
                List<Finding> findings = new ArrayList<>(control);
                Finding b = fastrsc.harness.compare.BusMessages.compare(k, expected.bus(k), actualBus);
                if (b != null) {
                    findings.add(b);
                }
                findings.addAll(comparator.compareTick(k));
                if (!findings.isEmpty()) {
                    String dump = findings.stream().anyMatch(f -> f instanceof Finding.Digest) ? target.dump() : null;
                    return outcome = finish(diverged(stream, k, findings, comparator.rngAgreedThrough(), dump), k);
                }
                k = stream.next();
                return null;
            } catch (IOException | RuntimeException e) {
                return failed(e);
            }
        }

        /** Steps D and E once {@link #next} is {@link Rec#NO_TICK}: the inputs past the last tick, the tail, SAVED. */
        public Outcome end() {
            try {
                checkOrder();
                List<Finding> tail = afterLastTick(last, comparator);
                tail.addAll(saved(comparator));
                if (!tail.isEmpty()) {
                    return outcome = finish(new Outcome.Diverged(last, tail, comparator.rngAgreedThrough(), null), last);
                }
                return outcome = finish(new Outcome.Clean(expected.tickCount()), last);
            } catch (IOException | RuntimeException e) {
                return failed(e);
            }
        }

        private Outcome failed(Exception e) {
            if (e instanceof Target.Refusal r) {
                return outcome = finish(new Outcome.Refused(r.getMessage()), k);
            }
            return outcome = finish(new Outcome.Failed(k, Failures.describe(e)), k);
        }

        /** Closes the file and every connection. */
        @Override
        public void close() {
            for (ReplayConnection c : conns.values()) {
                try {
                    c.close();
                } catch (IOException ignored) {
                    // the socket is gone either way
                }
            }
            if (stream != null) {
                try {
                    stream.close();
                } catch (IOException ignored) {
                    // read only
                }
            }
        }
    }

    /** Refuses to go on past a record the stream brought in after the tick it was due before had run. */
    private void checkOrder() {
        if (expected.lateDue() != null) {
            throw new IllegalStateException("the recording has " + expected.lateDue()
                    + " after the TICK_END of the tick it is due before, against the writer's order");
        }
    }

    /** A divergence at {@code tick}, once the recording is read far enough past it for the report's context. */
    private static Outcome.Diverged diverged(RecordingStream stream, long tick, List<Finding> findings, long rngAgreedThrough,
            String dump) {
        int read = 0;
        while (read < DivergenceReport.CONTEXT_TICKS && stream.next() != Rec.NO_TICK) {
            read++;
        }
        return new Outcome.Diverged(tick, findings, rngAgreedThrough, dump);
    }

    /**
     * The target's {@code digest()} as a frame: the categories changed since the last one (INIT: every
     * category), and its RNG rows, which are already the streams drawn in the span.
     */
    private DigestFrame digestFrame() {
        RecordCodec.ServerDigest d = RecordCodec.parseServerDigest(target.digest());
        long[] hashes = d.hashes();
        int mask = 0;
        List<Long> changed = new ArrayList<>();
        for (int c = 0; c < hashes.length; c++) {
            if (lastDigest == null || lastDigest.hashes()[c] != hashes[c]) {
                mask |= 1 << c;
                changed.add(hashes[c]);
            }
        }
        lastDigest = d;
        return new DigestFrame(d.tick(), d.nowMs(), mask, changed.stream().mapToLong(Long::longValue).toArray(),
                new DigestFrame.Rows(d.rng()));
    }

    private void boot() {
        if (expected.header().has(fastrsc.harness.rrec.Layout.FLAG_CLIENT_PACED)) {
            notes.add("the recording has client-paced ticks: its ASYNC records say where a replay may part from it");
        }
        java.util.Map<String, String> started = boot.started();
        if (Boolean.getBoolean(WORLD_FEED) || Boolean.getBoolean(WORLD_FEED_WATCH)) {
            started = new java.util.TreeMap<>(started);
            started.put("world_feed", "on");
            notes.add("the world feed on (-D" + WORLD_FEED + ")");
        }
        if (Boolean.getBoolean(WORLD_FEED_WATCH)) {
            started.put("world_feed_watch", "64");
            notes.add("the world feed watched, players 0 to 63 (-D" + WORLD_FEED_WATCH + ")");
        }
        target.start(boot.conf(), started);
        target.hostExclusive(true);
    }

    /**
     * {@code -Drrec.worldFeedWatch=true}: as {@link #WORLD_FEED}, and a reader of the feed in the server's JVM watches the
     * details of players 0 to 63 throughout (fastrsc's {@code world_feed_watch}), to show that copying and sending them
     * changes no byte either.
     */
    public static final String WORLD_FEED_WATCH = "rrec.worldFeedWatch";

    /**
     * {@code -Drrec.worldFeed=true}: every replay's server runs its world feed (fastrsc's {@code world_feed: on}), which
     * nothing reads, to show the feed changes no byte. A server without one ignores the keys.
     */
    public static final String WORLD_FEED = "rrec.worldFeed";
    /** Replays whose target's log says its world feed ran, and those whose does not, with {@link #WORLD_FEED}. */
    public static final java.util.concurrent.atomic.AtomicInteger FEEDS_ON = new java.util.concurrent.atomic.AtomicInteger();
    public static final java.util.concurrent.atomic.AtomicInteger FEEDS_SILENT = new java.util.concurrent.atomic.AtomicInteger();
    /** Replays whose target's log says its feed was watched, with {@link #WORLD_FEED_WATCH}. */
    public static final java.util.concurrent.atomic.AtomicInteger FEEDS_WATCHED = new java.util.concurrent.atomic.AtomicInteger();
    /**
     * Step A: the host calls, connects, inbound ranges and client closes {@code due} before {@code k};
     * {@code tickFollows} when tick {@code k} runs next, so a close that waits for its pre-tick pass can be made after it.
     */
    private void betweenTicks(List<Rec> due, long k, boolean tickFollows, List<Finding> findings) throws IOException {
        for (Rec r : due) {
            if (r instanceof Rec.Host h && h.call().equals("seed") && !h.args().isEmpty() && h.args().getFirst() instanceof Long seed) {
                target.seed(seed);
                emit(h);
            }
            // A hosted bot's token the host kept, as the website mints one
            if (r instanceof Rec.Host h && h.call().equals("hostedToken") && h.args().size() == 2
                    && h.args().get(0) instanceof String username && h.args().get(1) instanceof String token) {
                if (!inJvm("a hosted token").hostedToken(username, token)) {
                    throw new IllegalStateException("the target has no account " + username + " to keep a hosted token for");
                }
                emit(h);
            }
            // A launcher's session token the host kept, as the launcher's sign-in mints one
            if (r instanceof Rec.Host h && h.call().equals("linkToken") && h.args().size() == 2
                    && h.args().get(0) instanceof String username && h.args().get(1) instanceof String token) {
                if (!target.linkToken(username, token)) {
                    throw new IllegalStateException("the target has no account " + username + " to keep a link token for");
                }
                emit(h);
            }
        }
        boolean opened = false;
        for (Rec.ConnOpen open : opensBefore(k)) {
            ReplayConnection rc;
            int ordinal;
            int seat = relabel == null || open.memory() ? -1 : relabel.open(open);
            if (seat >= 0) {
                // Played as a hosted seat, which took the connection's accept ordinal: its bytes are the relabel's to check.
                comparator.skip(open.conn());
                if (seat != open.conn()) {
                    findings.add(new Finding.ConnEvent(open.conn(), "accept", "ordinal " + open.conn(), "seat ordinal " + seat));
                    return;
                }
                continue;
            }
            if (open.engine()) {
                // A hosted engine's link, which the target opens in memory
                TargetServer server = inJvm("a hosted engine's link");
                ordinal = server.engineOpen();
                rc = ReplayConnection.engine(open.conn(), server, ordinal);
            } else if (open.clientPort() == Rec.ConnOpen.LINK) {
                // A launcher link, which the target opens in memory
                ordinal = target.linkOpen();
                rc = ReplayConnection.link(open.conn(), target, ordinal);
            } else {
                rc = ReplayConnection.socket(open.conn(), target.port(), (int) options.acceptTimeoutMs());
                ordinal = target.awaitAccepted(rc.localPort(), options.acceptTimeoutMs());
            }
            conns.put(open.conn(), rc);
            emit(new Rec.ConnOpen(open.conn(), rc.memory() ? open.clientPort() : rc.localPort(), open.tick(), open.inTick()));
            if (ordinal != open.conn()) {
                findings.add(new Finding.ConnEvent(open.conn(), "accept", "ordinal " + open.conn(), ordinal < 0 ? "not accepted" : "ordinal " + ordinal));
                return;
            }
            opened = true;
        }
        if (opened) {
            target.awaitAcceptsQueued(options.acceptTimeoutMs());
        }
        Map<Integer, Long> deliverTo = new TreeMap<>();
        for (Rec r : due) {
            if (r instanceof Rec.Deliver d) {
                deliverTo.merge(d.conn(), d.offset(), Math::max);
            }
        }
        for (Map.Entry<Integer, Long> e : deliverTo.entrySet()) {
            Finding f = relabel != null && relabel.has(e.getKey()) ? relabel.deliver(e.getKey(), k, e.getValue(), expected.conns().get(e.getKey()))
                    : deliver(e.getKey(), k, e.getValue());
            if (f != null) {
                findings.add(f);
                return;
            }
        }
        for (Rec r : sortedByConn(due, Rec.ClientClose.class)) {
            Rec.ClientClose c = (Rec.ClientClose) r;
            if (relabel != null && relabel.has(c.conn())) {
                if (tickFollows && closesAfterLoginAnswer(expected.conns().get(c.conn()), k)) {
                    closeAfterPass.put(c.conn(), c);
                } else {
                    relabel.close(c.conn());
                }
                continue;
            }
            ReplayConnection rc = conns.get(c.conn());
            if (rc == null || rc.closed()) {
                continue;
            }
            ConnLog e = expected.conns().get(c.conn());
            if (tickFollows && closesAfterLoginAnswer(e, k)) {
                closeAfterPass.put(c.conn(), c);
                continue;
            }
            long before = e.outAtPeerClose() >= 0 ? e.outAtPeerClose() : e.offsetAt(k - 1, FenceKind.END);
            rc.readTo(before, deadline());
            emitOutTail(c.conn(), rc);
            rc.close();
            if (!rc.memory()) {
                target.closedOn(rc.localPort());
            }
            emit(c);
        }
    }

    /**
     * Whether the client closed after reading its login answer, which the server writes only in the pass right before
     * tick {@code k} (§10.7: idle passes answer config requests and stop at a login), so that inside {@code tickOnce}:
     * the LOGIN lies before tick {@code k}, and the bytes before the close run past the session ID and config blocks
     * into the answer.
     */
    private static boolean closesAfterLoginAnswer(ConnLog e, long k) {
        long close = e.outAtPeerClose();
        if (e.login() == null || e.loginTick() != k || e.sessionId() == null || close <= 0 || e.out().base() > 0) {
            return false;
        }
        int width = e.sessionId().width();
        if (e.client() == FrameIndex.ClientKind.AUTHENTIC) {
            return close >= width + FrameIndex.responseWidth(e.login().keys(), e.login().clientVersion());
        }
        List<Frame> frames = FrameIndex.decodeOut(e.out().copy(0, close), (int) close, new FrameIndex.OutInfo(width, FrameIndex.ClientKind.CUSTOM, null, fastrsc.harness.wire.Opcodes.UNKNOWN));
        return frames.stream().anyMatch(f -> f.kind == Frame.Kind.LOGIN_RESPONSE);
    }

    private static List<Rec> sortedByConn(List<Rec> due, Class<? extends Rec> type) {
        List<Rec> out = new ArrayList<>(due.stream().filter(type::isInstance).toList());
        out.sort((a, b) -> Integer.compare(connOf(a), connOf(b)));
        return out;
    }

    private static int connOf(Rec r) {
        return switch (r) {
            case Rec.ClientClose c -> c.conn();
            case Rec.Deliver d -> d.conn();
            default -> -1;
        };
    }

    /**
     * Writes the conn's inbound bytes up to {@code to}. Before each piece, waits until the client had
     * read what the server had written when that piece arrived ({@code outSeen}), but never for output
     * of the tick itself: the session ID came before the login.
     */
    private Finding deliver(int conn, long k, long to) throws IOException {
        ReplayConnection rc = conns.get(conn);
        ConnLog e = expected.conns().get(conn);
        if (rc == null || rc.closed()) {
            return new Finding.ConnEvent(conn, "deliver", "an open connection", rc == null ? "never opened" : "closed");
        }
        long from = rc.written();
        if (to <= from) {
            return null;
        }
        if (to > e.inSize()) {
            throw new IllegalStateException("conn #" + conn + ": DELIVER to " + to + " but only " + e.inSize() + " B came in");
        }
        long pre = e.offsetAt(k, FenceKind.PRE);
        long pending = from;
        for (ConnLog.InChunk c : e.inChunks()) {
            if (c.end() <= from) {
                continue;
            }
            if (c.start() >= to) {
                break;
            }
            long start = Math.max(c.start(), from);
            long barrier = Math.min(c.outSeen(), pre);
            if (barrier > rc.readSize()) {
                rc.write(e.in(), pending, start);
                pending = start;
                if (!rc.readTo(barrier, deadline())) {
                    return new Finding.ConnEvent(conn, "output before input at " + start,
                            barrier + " B", rc.readSize() + " B, then " + (rc.eof() ? "EOF" : "nothing"));
                }
            }
        }
        rc.write(e.in(), pending, to);
        // A link in memory hands its bytes to the world as they are written.
        if (!rc.memory()) {
            target.wroteOn(rc.localPort(), rc.written());
        }
        long next = inEmitted.getOrDefault(conn, 0L);
        for (ConnLog.InChunk c : e.inChunks()) {
            if (c.start() >= to) {
                break;
            }
            if (c.start() >= next) {
                emit(new Rec.In(conn, c.outSeen(), e.in(c.start(), c.end())));
                next = c.end();
            }
        }
        inEmitted.put(conn, next);
        emit(new Rec.Deliver(conn, k, to));
        return null;
    }

    /**
     * Step C: each open conn's output read up to its recorded end of tick {@code k}. A client close that waited for the
     * pass before the tick is made here, once the conn has read up to where its client closed: the server sees it
     * between ticks {@code k} and {@code k + 1}, and whether its own close of a refused login
     * (LoginPacketHandler.java:545-547) came first is unobservable.
     */
    private void afterTick(long k, List<Finding> findings) throws IOException {
        for (ReplayConnection rc : conns.values()) {
            ConnLog e = expected.conns().get(rc.conn);
            if (rc.closed()) {
                fenceClosed(rc, e, k);
                continue;
            }
            long end = e.offsetAt(k, FenceKind.END);
            Rec.ClientClose close = closeAfterPass.remove(rc.conn);
            if (close != null) {
                rc.readTo(Math.max(end, e.outAtPeerClose()), deadline());
                emitOut(rc, e, k);
                rc.close();
                if (!rc.memory()) {
                    target.closedOn(rc.localPort());
                }
                emit(close);
                continue;
            }
            Rec.ServerClose sc = e.serverClose();
            rc.readTo(sc != null && sc.tick() <= k ? Math.max(end, sc.offset()) : end, deadline());
            emitOut(rc, e, k);
            serverClose(rc, e, k, k, findings);
        }
        if (relabel != null) {
            relabel.afterTick(k, expected.conns(), findings);
            for (Integer conn : List.copyOf(closeAfterPass.keySet())) {
                if (relabel.has(conn)) {
                    closeAfterPass.remove(conn);
                    relabel.close(conn);
                }
            }
        }
    }

    /**
     * Checks the server closed the conn where, and only where, the recording says it did: a close
     * recorded by tick {@code through}, at an offset already read.
     */
    private void serverClose(ReplayConnection rc, ConnLog e, long through, long k, List<Finding> findings) throws IOException {
        Rec.ServerClose sc = e.serverClose();
        if (closeChecked.containsKey(rc.conn)) {
            return;
        }
        if (sc != null && sc.tick() <= through && rc.readSize() >= sc.offset()) {
            if (!rc.eof()) {
                int extra = rc.drain(options.readTimeoutMs());
                emitOutTail(rc.conn, rc);
                if (!rc.eof() || extra > 0) {
                    findings.add(new Finding.ConnEvent(rc.conn, "server close", "at offset " + sc.offset(),
                            extra > 0 ? extra + " more bytes" : "still open"));
                }
            }
            closeChecked.put(rc.conn, true);
            emit(new Rec.ServerClose(rc.conn, rc.readSize(), k, false));
        } else if (rc.eof()) {
            closeChecked.put(rc.conn, true);
            findings.add(new Finding.ConnEvent(rc.conn, "server close",
                    sc == null ? "none" : "at offset " + sc.offset() + " tick " + sc.tick(), "at offset " + rc.readSize()));
            emit(new Rec.ServerClose(rc.conn, rc.readSize(), k, false));
        }
    }

    /**
     * Step D: the inputs that came after the last tick, which the server answers between ticks without
     * one (§10.4), then what the recording holds past the last tick, then nothing more.
     */
    private List<Finding> afterLastTick(long last, TickComparator comparator) throws IOException {
        List<Finding> findings = new ArrayList<>();
        for (Map.Entry<Long, List<Rec>> due : expected.dueAfter(last).entrySet()) {
            betweenTicks(due.getValue(), due.getKey(), false, findings);
            if (!findings.isEmpty()) {
                return findings;
            }
        }
        betweenTicks(List.of(), Long.MAX_VALUE, false, findings);
        if (!findings.isEmpty()) {
            return findings;
        }
        for (ReplayConnection rc : conns.values()) {
            if (!rc.closed()) {
                rc.readTo(expected.conns().get(rc.conn).outSize(), deadline());
            }
        }
        sleep(options.quietMs());
        for (ReplayConnection rc : conns.values()) {
            if (!rc.closed()) {
                rc.drain(1);
                emitOutTail(rc.conn, rc);
                serverClose(rc, expected.conns().get(rc.conn), Long.MAX_VALUE, last, findings);
            }
        }
        findings.addAll(comparator.compareTail(last));
        return findings;
    }

    /**
     * Step E, where the recording's end took them (§10.4: {@code recordTo(null)} after the last tick
     * and the inputs past it): the target's {@code saved()} against the recording's SAVED records,
     * character by character.
     */
    private List<Finding> saved(TickComparator comparator) {
        if (savedNotCompared != null) {
            notes.add("SAVED not compared: " + savedNotCompared);
            return List.of();
        }
        for (Rec.Saved s : RecordCodec.parseSaved(target.saved())) {
            emit(s);
        }
        savedCompared = expected.saved().size();
        return comparator.compareSaved();
    }

    private static void sleep(long ms) {
        try {
            Thread.sleep(ms);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("interrupted", e);
        }
    }

    private long deadline() {
        return System.nanoTime() + options.readTimeoutMs() * 1_000_000;
    }

    /**
     * The bytes read on {@code rc} for tick {@code k}, with a fence wherever the recording has one, at
     * the offset this replay reached; what was read past the recorded end fence (up to a close) stays
     * unfenced, as it is in the recording.
     */
    private void emitOut(ReplayConnection rc, ConnLog e, long k) {
        long done = emitted.getOrDefault(rc.conn, 0L);
        long have = rc.readSize();
        long preEnd = Math.max(done, Math.min(e.offsetAt(k, FenceKind.PRE), have));
        long end = Math.max(preEnd, Math.min(e.offsetAt(k, FenceKind.END), have));
        emitBytes(rc, done, preEnd);
        if (e.fenced(k, FenceKind.PRE)) {
            emit(new Rec.OutFence(rc.conn, k, FenceKind.PRE, preEnd));
        }
        emitBytes(rc, preEnd, end);
        if (e.fenced(k, FenceKind.END)) {
            emit(new Rec.OutFence(rc.conn, k, FenceKind.END, end));
        }
        emitBytes(rc, end, have);
        emitted.put(rc.conn, have);
        rc.release(have);
    }

    /**
     * The fences of tick {@code k} the recording has on a connection its client closed, at the offset the connection
     * ended at: a recording server keeps fencing a connection after it closes, until an end fence finds it gone, and
     * takes each fence in its place when the channel has torn down (reference Recorder.writeFence, RecordTap.write).
     */
    private void fenceClosed(ReplayConnection rc, ConnLog e, long k) {
        long at = emitted.getOrDefault(rc.conn, 0L);
        if (e.fenced(k, FenceKind.PRE)) {
            emit(new Rec.OutFence(rc.conn, k, FenceKind.PRE, at));
        }
        if (e.fenced(k, FenceKind.END)) {
            emit(new Rec.OutFence(rc.conn, k, FenceKind.END, at));
        }
    }

    /** Bytes read on {@code rc} that no tick has claimed yet, emitted without a fence. */
    private void emitOutTail(int conn, ReplayConnection rc) {
        long done = emitted.getOrDefault(conn, 0L);
        emitBytes(rc, done, rc.readSize());
        emitted.put(conn, rc.readSize());
        rc.release(rc.readSize());
    }

    private void emitBytes(ReplayConnection rc, long from, long to) {
        if (to > from) {
            emit(new Rec.Out(rc.conn, rc.read().copy(from, to)));
        }
    }

    private List<Rec.Mark> marks(long k) {
        List<Rec.Mark> out = new ArrayList<>();
        for (Recording.Annotation a : expected.annotations()) {
            if (a.tick() == k && a.rec() instanceof Rec.Mark m) {
                out.add(m);
            }
        }
        return out;
    }

    private void emit(Rec r) {
        actual.accept(r);
        if (writer != null) {
            try {
                writer.write(r);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
    }

    /**
     * The target log's lines naming a {@link StackOverflowError}: how many, the first, and the last line before it
     * that names a tick. A server thread that ran out of stack is outside the contract (record/replay §10.4,
     * {@code stack-overflow}): where it runs out depends on the replaying JVM's stack and frame sizes.
     */
    private static String stackOverflow(String log) {
        String first = null;
        String tick = null;
        String lastTick = null;
        int count = 0;
        try (var lines = java.nio.file.Files.lines(java.nio.file.Path.of(log), java.nio.charset.StandardCharsets.ISO_8859_1)) {
            for (var it = lines.iterator(); it.hasNext(); ) {
                String line = it.next();
                if (line.contains("StackOverflowError")) {
                    if (count++ == 0) {
                        first = line;
                        tick = lastTick;
                    }
                } else if (first == null && line.contains("Tick ")) {
                    lastTick = line;
                }
            }
        } catch (IOException | UncheckedIOException e) {
            return "the target log not read for a StackOverflowError: " + e;
        }
        if (count == 0) {
            return null;
        }
        return "the target log names a StackOverflowError on " + count + " line(s), the first: " + clip(first)
                + (tick == null ? "" : "; the last tick line before it: " + clip(tick));
    }

    private static String clip(String line) {
        String s = line.strip();
        return s.length() <= 240 ? s : s.substring(0, 240) + " …";
    }

    private Outcome finish(Outcome o, long lastTick) {
        String log = target.logFile();
        if (log != null) {
            notes.add("target log: " + log);
            if (!(o instanceof Outcome.Clean)) {
                String overflow = stackOverflow(log);
                if (overflow != null) {
                    notes.add(overflow);
                }
            }
        }
        if (Boolean.getBoolean(WORLD_FEED) || Boolean.getBoolean(WORLD_FEED_WATCH)) {
            String text = "";
            try {
                text = log == null ? "" : java.nio.file.Files.readString(java.nio.file.Path.of(log), java.nio.charset.StandardCharsets.ISO_8859_1);
            } catch (IOException e) {
                notes.add("the target log not read for its world feed: " + e);
            }
            (text.contains("world feed: on") ? FEEDS_ON : FEEDS_SILENT).incrementAndGet();
            if (text.contains("world feed: watching")) {
                FEEDS_WATCHED.incrementAndGet();
            }
        }
        if (writer != null) {
            String reason = switch (o) {
                case Outcome.Clean c -> "replay-clean";
                case Outcome.Diverged d -> "replay-diverged";
                case Outcome.Refused r -> "replay-refused";
                case Outcome.Failed f -> "replay-failed";
            };
            ObjectNode outcome = Meta.JSON.createObjectNode();
            outcome.put("outcome", reason);
            outcome.put("detail", o.toString());
            try {
                writer.finish(reason, lastTick, Meta.JSON.writeValueAsString(outcome));
            } catch (IOException e) {
                notes.add("writing the replay's .rrec failed: " + e);
            }
        }
        return o;
    }
}
