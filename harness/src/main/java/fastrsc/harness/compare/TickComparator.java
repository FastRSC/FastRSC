package fastrsc.harness.compare;

import fastrsc.harness.compare.Normaliser.FrameContext;
import fastrsc.harness.compare.Normaliser.Part;
import fastrsc.harness.recording.Category;
import fastrsc.harness.recording.ConnLog;
import fastrsc.harness.recording.DigestState;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import fastrsc.harness.wire.Hex;
import fastrsc.harness.wire.StreamWindow;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.TreeSet;

/**
 * Compares two recordings of the same inputs one tick at a time (record/replay design §5): control,
 * then each connection's outbound segment in ordinal order, then the digest. The expected side says
 * how each connection's stream frames; both sides are framed the same way.
 *
 * <p>{@code serverEvents} compares what only a server-side recorder sees (JOIN, LOGIN, SERVER_CLOSE).
 * A replay driver's own output has none of it: there the bytes and the digest carry it.
 */
public final class TickComparator {

    private static final int HEX_RADIUS = 32;

    private final Recording expected;
    private final Recording actual;
    private final List<Normaliser> normalisers;
    private final boolean serverEvents;
    private final Map<Integer, FrameIndex> expectedFrames = new HashMap<>();
    private final Map<Integer, FrameIndex> actualFrames = new HashMap<>();
    private long rngAgreedThrough = Rec.NO_TICK;
    /** Connections whose bytes are not compared: the relabel replay's, which it compares itself. */
    private final java.util.Set<Integer> skipped = new java.util.HashSet<>();
    /** RNG purposes left out of the digest's comparison, with the RNG category's hash, which they are part of. */
    private final java.util.Set<String> ignoredPurposes = new java.util.HashSet<>();

    public TickComparator(Recording expected, Recording actual, List<Normaliser> normalisers, boolean serverEvents) {
        this.expected = expected;
        this.actual = actual;
        this.normalisers = List.copyOf(normalisers);
        this.serverEvents = serverEvents;
    }

    /** Leaves connection {@code conn}'s bytes out of the comparison from now on. */
    public void skip(int conn) {
        skipped.add(conn);
    }

    /**
     * Leaves the draws of {@code purpose} out of the digest's comparison, and so the RNG category's hash: the relabel
     * replay's, where a seat draws no session id where its recorded socket did.
     */
    public void ignorePurpose(String purpose) {
        ignoredPurposes.add(purpose);
    }

    /** The last tick after which every RNG stream's draw count agreed; {@link Rec#NO_TICK} if none. */
    public long rngAgreedThrough() {
        return rngAgreedThrough;
    }

    public List<Finding> compareInit() {
        List<Finding> out = new ArrayList<>();
        DigestState e = expected.initState();
        DigestState a = actual.initState();
        if (e == null || a == null) {
            if (e != a) {
                out.add(new Finding.TickNotRun(Rec.NO_TICK, (e == null ? "expected" : "actual") + " has no INIT"));
            }
            return out;
        }
        Finding.Digest d = digest(Rec.NO_TICK, e, a, e.lastMask(), a.lastMask(), false);
        if (d != null) {
            out.add(d);
        }
        return out;
    }

    public List<Finding> compareTick(long tick) {
        keepFramed(expectedFrames, expected);
        keepFramed(actualFrames, actual);
        List<Finding> control = new ArrayList<>();
        List<Finding> bytes = new ArrayList<>();
        for (int conn : conns()) {
            if (skipped.contains(conn)) {
                continue;
            }
            ConnLog e = expected.conns().get(conn);
            ConnLog a = actual.conns().get(conn);
            if (serverEvents) {
                serverEvents(tick, conn, e, a, control);
            }
            Finding b = bytes(tick, conn, e, a, e == null ? NONE : e.segment(tick), a == null ? NONE : a.segment(tick));
            if (b != null) {
                bytes.add(b);
            }
            if (a != null && e != null) {
                Finding bundle = bundle(tick, conn, e, a);
                if (bundle != null) {
                    bytes.add(bundle);
                }
            }
        }
        DigestState e = expected.digestAfter(tick);
        DigestState a = actual.digestAfter(tick);
        List<Finding> out = new ArrayList<>(control);
        if (e == null || a == null) {
            out.add(0, new Finding.TickNotRun(tick, (e == null ? "expected" : "actual") + " has no TICK_END"));
            out.addAll(bytes);
            return out;
        }
        out.addAll(bytes);
        DigestFrame ef = expected.frame(tick);
        DigestFrame af = actual.frame(tick);
        Finding.Digest d = digest(tick, e, a, ef == null ? 0 : ef.mask(), af == null ? 0 : af.mask(), out.isEmpty());
        if (d != null) {
            out.add(d);
        }
        return out;
    }

    private TreeSet<Integer> conns() {
        TreeSet<Integer> all = new TreeSet<>(expected.conns().keySet());
        all.addAll(actual.conns().keySet());
        return all;
    }

    private static void serverEvents(long tick, int conn, ConnLog e, ConnLog a, List<Finding> out) {
        Rec.Join ej = e == null ? null : e.join();
        Rec.Join aj = a == null ? null : a.join();
        if (stampedAt(ej, tick) || stampedAt(aj, tick)) {
            if (!Objects.equals(ej, aj)) {
                out.add(new Finding.ConnEvent(conn, "join", join(ej), join(aj)));
            }
        }
        Rec.Admit ea = e == null ? null : e.admit();
        Rec.Admit aa = a == null ? null : a.admit();
        if (((ea != null && ea.tick() == tick) || (aa != null && aa.tick() == tick)) && !Objects.equals(ea, aa)) {
            out.add(new Finding.ConnEvent(conn, "admit", ea == null ? "none" : "before tick " + ea.tick(),
                    aa == null ? "none" : "before tick " + aa.tick()));
        }
        Rec.ServerClose ec = e == null ? null : e.serverClose();
        Rec.ServerClose ac = a == null ? null : a.serverClose();
        if ((ec != null && ec.tick() == tick) || (ac != null && ac.tick() == tick)) {
            if (!Objects.equals(ec, ac)) {
                out.add(new Finding.ConnEvent(conn, "server close", close(ec), close(ac)));
            }
        }
        Rec.Login el = e == null ? null : e.login();
        Rec.Login al = a == null ? null : a.login();
        boolean loginHere = (el != null && e.loginTick() == tick) || (al != null && a.loginTick() == tick);
        if (loginHere && (el == null || al == null || el.response() != al.response())) {
            out.add(new Finding.ConnEvent(conn, "login response",
                    el == null ? "none" : String.valueOf(el.response()), al == null ? "none" : String.valueOf(al.response())));
        }
    }

    private static boolean stampedAt(Rec.Join j, long tick) {
        return j != null && j.tick() == tick;
    }

    private static String join(Rec.Join j) {
        return j == null ? "none" : "tick " + j.tick() + " index " + j.serverIndex();
    }

    private static String close(Rec.ServerClose c) {
        return c == null ? "none" : "offset " + c.offset() + " tick " + c.tick() + (c.inTick() ? " in-tick" : "");
    }

    /**
     * How a connection's outbound stream frames, from what the expected side recorded: a replay's own
     * side has no LOGIN or SESSION_ID records.
     */
    static FrameIndex.OutInfo outInfo(ConnLog e, ConnLog a) {
        ConnLog src = e != null && (e.sessionId() != null || e.login() != null) ? e : a != null ? a : e;
        return src == null ? FrameIndex.OutInfo.CUSTOM : src.outInfo();
    }

    private FrameIndex frames(Map<Integer, FrameIndex> cache, int conn, ConnLog log, FrameIndex.OutInfo info) {
        FrameIndex idx = cache.get(conn);
        if (idx == null) {
            if (log.out().base() > 0) {
                throw new IllegalStateException("conn #" + conn + ": its first " + log.out().base()
                        + " outbound bytes were let go before they were framed");
            }
            idx = FrameIndex.outbound(info);
            cache.put(conn, idx);
        }
        idx.learn(info.client(), info.isaacKeys(), info.version());
        idx.extend(log.out(), false);
        idx.release(log.out().base());
        return idx;
    }

    /**
     * Frames every stream already framed up to its end, each tick, so that no index falls behind the
     * bytes its recording still holds.
     */
    private void keepFramed(Map<Integer, FrameIndex> cache, Recording r) {
        for (Map.Entry<Integer, FrameIndex> e : cache.entrySet()) {
            ConnLog log = r.conns().get(e.getKey());
            FrameIndex.OutInfo info = outInfo(expected.conns().get(e.getKey()), actual.conns().get(e.getKey()));
            e.getValue().learn(info.client(), info.isaacKeys(), info.version());
            e.getValue().extend(log.out(), false);
            e.getValue().release(log.out().base());
        }
    }

    private static final ConnLog.Segment NONE = new ConnLog.Segment(0, 0, 0);
    private static final StreamWindow EMPTY = new StreamWindow(0);

    /**
     * The bytes past the last tick's end fence on each side: what was written after the last tick, or
     * before a connection closed.
     */
    public List<Finding> compareTail(long lastTick) {
        List<Finding> out = new ArrayList<>();
        for (int conn : conns()) {
            if (skipped.contains(conn)) {
                continue;
            }
            ConnLog e = expected.conns().get(conn);
            ConnLog a = actual.conns().get(conn);
            Finding b = bytes(lastTick, conn, e, a, tail(e, lastTick), tail(a, lastTick));
            if (b != null) {
                out.add(b);
            }
        }
        return out;
    }

    /** Each saved character's digest, as both files closed. */
    public List<Finding> compareSaved() {
        List<Finding> out = new ArrayList<>();
        TreeSet<String> names = new TreeSet<>(expected.saved().keySet());
        names.addAll(actual.saved().keySet());
        for (String name : names) {
            Rec.Saved e = expected.saved().get(name);
            Rec.Saved a = actual.saved().get(name);
            if (e == null || a == null) {
                out.add(new Finding.Saved(name, List.of(), e != null, a != null));
            } else if (!e.equals(a)) {
                List<String> categories = new ArrayList<>();
                for (Category c : Category.values()) {
                    Long x = savedHash(e, c.ordinal());
                    Long y = savedHash(a, c.ordinal());
                    if (!Objects.equals(x, y)) {
                        categories.add(c.label);
                    }
                }
                out.add(new Finding.Saved(name, categories, true, true));
            }
        }
        return out;
    }

    private static Long savedHash(Rec.Saved s, int category) {
        if ((s.mask() & (1 << category)) == 0) {
            return null;
        }
        return s.hashes()[Integer.bitCount(s.mask() & ((1 << category) - 1))];
    }

    private static ConnLog.Segment tail(ConnLog log, long lastTick) {
        if (log == null) {
            return NONE;
        }
        long from = lastTick == Rec.NO_TICK ? 0 : log.offsetAt(lastTick, Rec.FenceKind.END);
        return new ConnLog.Segment(from, from, log.outSize());
    }

    private Finding bytes(long tick, int conn, ConnLog e, ConnLog a, ConnLog.Segment es, ConnLog.Segment as) {
        if (es.length() == 0 && as.length() == 0) {
            return null;
        }
        long at = normalisers.isEmpty()
                ? (e == null ? EMPTY : e.out()).mismatch(es.start(), es.end(), a == null ? EMPTY : a.out(), as.start(), as.end())
                : normalisedMismatch(tick, conn, e, a, es, as);
        if (at < 0) {
            return null;
        }
        return locate(tick, conn, e, a, es, as, at);
    }

    /** The first differing segment offset once both sides' frames are normalised; -1 when none. */
    private long normalisedMismatch(long tick, int conn, ConnLog e, ConnLog a, ConnLog.Segment es, ConnLog.Segment as) {
        FrameIndex.OutInfo info = outInfo(e, a);
        List<Frame> ef = e == null ? List.of() : frames(expectedFrames, conn, e, info).frames(e.out(), es.end(), es.start(), es.end());
        List<Frame> af = a == null ? List.of() : frames(actualFrames, conn, a, info).frames(a.out(), as.end(), as.start(), as.end());
        int version = e != null && e.login() != null ? e.login().clientVersion() : -1;
        long offset = 0;
        for (int i = 0; i < Math.max(ef.size(), af.size()); i++) {
            Frame x = i < ef.size() ? normalised(ef.get(i), conn, version, es) : null;
            Frame y = i < af.size() ? normalised(af.get(i), conn, version, as) : null;
            if (x == null || y == null) {
                return offset;
            }
            int m = Arrays.mismatch(x.bytes(), y.bytes());
            if (m >= 0) {
                return offset + m;
            }
            offset += x.length();
        }
        return -1;
    }

    private Frame normalised(Frame f, int conn, int version, ConnLog.Segment seg) {
        Frame copy = f.copy();
        FrameContext c = new FrameContext(expected.meta().describe(), conn, version, f.opcode,
                f.start < seg.preEnd() ? Part.PRE : Part.IN_TICK);
        for (Normaliser n : normalisers) {
            if (n.appliesTo(c)) {
                n.normalise(copy);
            }
        }
        return copy;
    }

    private Finding.Bytes locate(long tick, int conn, ConnLog e, ConnLog a, ConnLog.Segment es, ConnLog.Segment as, long at) {
        FrameIndex.OutInfo info = outInfo(e, a);
        long eo = es.start() + at;
        long ao = as.start() + at;
        Part part = eo < es.preEnd() ? Part.PRE : Part.IN_TICK;
        long partStart = part == Part.PRE ? es.start() : es.preEnd();
        long partEnd = part == Part.PRE ? es.preEnd() : es.end();
        String expectedLabel = "past the expected end";
        String actualLabel = "past the actual end";
        int frameIndex = 0;
        int frameCount = 0;
        int frameOffset = 0;
        int opcode = -1;
        if (e != null) {
            FrameIndex idx = frames(expectedFrames, conn, e, info);
            int first = idx.firstFrom(partStart);
            frameCount = idx.firstFrom(partEnd) - first;
            Frame f = idx.frameAt(e.out(), e.outSize(), eo);
            if (f != null && eo < es.end()) {
                expectedLabel = f.label();
                frameOffset = (int) (eo - f.start);
                opcode = f.opcode;
                int i = idx.indexAt(eo);
                frameIndex = i >= first ? i - first + 1 : 0;
            }
        }
        if (a != null) {
            Frame f = frames(actualFrames, conn, a, info).frameAt(a.out(), a.outSize(), ao);
            if (f != null && ao < as.end()) {
                actualLabel = f.label();
                if (opcode < 0) {
                    opcode = f.opcode;
                }
            }
        }
        String eh = e == null ? "" : Hex.window(e.out(), es.end(), eo, HEX_RADIUS);
        String ah = a == null ? "" : Hex.window(a.out(), as.end(), ao, HEX_RADIUS);
        return new Finding.Bytes(conn, tick, part, frameIndex, frameCount, opcode, expectedLabel, actualLabel,
                frameOffset, at, eo, es.length(), as.length(), eh, ah);
    }

    private Finding bundle(long tick, int conn, ConnLog e, ConnLog a) {
        FrameIndex.OutInfo info = outInfo(e, a);
        String expectedProblem = bundleProblem(frames(expectedFrames, conn, e, info), e.out(), e.segment(tick));
        if (expectedProblem != null) {
            return null;
        }
        String actualProblem = bundleProblem(frames(actualFrames, conn, a, info), a.out(), a.segment(tick));
        return actualProblem == null ? null : new Finding.Bundle(conn, tick, actualProblem);
    }

    /** Null when the segment holds no 79, or its last frame is the 248 and ends the segment. */
    static String bundleProblem(FrameIndex idx, StreamWindow stream, ConnLog.Segment seg) {
        int first = idx.firstFrom(seg.start());
        int end = idx.firstFrom(seg.end());
        boolean bundle = false;
        for (int i = first; i < end; i++) {
            if (idx.kind(i) == Frame.Kind.FRAME && idx.opcode(i) == 79) {
                bundle = true;
                break;
            }
        }
        if (!bundle) {
            return null;
        }
        int last = end - 1;
        if (idx.opcode(last) == 248 && idx.start(last) + idx.length(last) == seg.end()) {
            return null;
        }
        return idx.start(last) + idx.length(last) == seg.end()
                ? idx.frame(stream, last).label()
                : "a frame cut at the segment end";
    }

    private Finding.Digest digest(long tick, DigestState e, DigestState a, int eMask, int aMask, boolean bytesAgree) {
        int differ = e.differingCategories(a);
        if (!ignoredPurposes.isEmpty()) {
            differ &= ~(1 << Category.RNG.ordinal());
        }
        List<String> categories = new ArrayList<>();
        for (Category c : Category.values()) {
            if ((differ & (1 << c.ordinal())) != 0) {
                categories.add(c.label);
            }
        }
        List<Finding.RngDiff> rng = new ArrayList<>();
        int differing = rngDiff(without(e.rng()), without(a.rng()), rng);
        if (differing == 0 && tick != Rec.NO_TICK) {
            rngAgreedThrough = tick;
        }
        boolean tickLabel = e.tick() != a.tick();
        if (categories.isEmpty() && rng.isEmpty() && !tickLabel && e.nowMs() == a.nowMs()) {
            return null;
        }
        return new Finding.Digest(tick, tickLabel, e.nowMs(), a.nowMs(), eMask, aMask, categories, rng, differing, bytesAgree);
    }

    /** {@code r} without the draws of the purposes left out; groups by purpose where it kept no rows. */
    private DigestFrame.Rng without(DigestFrame.Rng r) {
        if (ignoredPurposes.isEmpty()) {
            return r;
        }
        return switch (r) {
            case DigestFrame.Rows x -> new DigestFrame.Rows(x.rows().stream().filter(row -> !ignoredPurposes.contains(row.purpose())).toList());
            case DigestFrame.Groups g -> new DigestFrame.Groups(g.groups().stream().filter(x -> !ignoredPurposes.contains(x.purpose())).toList());
        };
    }

    /**
     * Merges two spans' RNG parts into {@code out} (at most {@link Finding.Digest#RNG_LISTED}); returns how many
     * differ: streams when both sides kept the rows, else purposes, by their summaries.
     */
    static int rngDiff(DigestFrame.Rng e, DigestFrame.Rng a, List<Finding.RngDiff> out) {
        if (e instanceof DigestFrame.Rows x && a instanceof DigestFrame.Rows y) {
            return rowDiff(x.rows(), y.rows(), out);
        }
        List<DigestFrame.RngGroup> eg = e.groups();
        List<DigestFrame.RngGroup> ag = a.groups();
        int i = 0;
        int j = 0;
        int differing = 0;
        while (i < eg.size() || j < ag.size()) {
            DigestFrame.RngGroup x = i < eg.size() ? eg.get(i) : null;
            DigestFrame.RngGroup y = j < ag.size() ? ag.get(j) : null;
            int c = x == null ? 1 : y == null ? -1 : x.purpose().compareTo(y.purpose());
            Finding.RngDiff d = null;
            if (c < 0) {
                d = new Finding.RngDiff.Group(x.purpose(), x.streams(), 0);
                i++;
            } else if (c > 0) {
                d = new Finding.RngDiff.Group(y.purpose(), 0, y.streams());
                j++;
            } else {
                if (x.streams() != y.streams() || x.sum() != y.sum()) {
                    d = new Finding.RngDiff.Group(x.purpose(), x.streams(), y.streams());
                }
                i++;
                j++;
            }
            if (d != null) {
                differing++;
                if (out.size() < Finding.Digest.RNG_LISTED) {
                    out.add(d);
                }
            }
        }
        return differing;
    }

    private static int rowDiff(List<DigestFrame.RngRow> e, List<DigestFrame.RngRow> a, List<Finding.RngDiff> out) {
        int i = 0;
        int j = 0;
        int differing = 0;
        while (i < e.size() || j < a.size()) {
            DigestFrame.RngRow x = i < e.size() ? e.get(i) : null;
            DigestFrame.RngRow y = j < a.size() ? a.get(j) : null;
            int c = x == null ? 1 : y == null ? -1 : DigestFrame.RngRow.ORDER.compare(x, y);
            Finding.RngDiff d = null;
            if (c < 0) {
                d = new Finding.RngDiff.Row(x.purpose(), x.owner(), x.counter(), null);
                i++;
            } else if (c > 0) {
                d = new Finding.RngDiff.Row(y.purpose(), y.owner(), null, y.counter());
                j++;
            } else {
                if (x.counter() != y.counter()) {
                    d = new Finding.RngDiff.Row(x.purpose(), x.owner(), x.counter(), y.counter());
                }
                i++;
                j++;
            }
            if (d != null) {
                differing++;
                if (out.size() < Finding.Digest.RNG_LISTED) {
                    out.add(d);
                }
            }
        }
        return differing;
    }
}
