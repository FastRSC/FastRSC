package fastrsc.harness.recording;

import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.Rec.FenceKind;
import fastrsc.harness.wire.FrameIndex;
import fastrsc.harness.wire.StreamWindow;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * One connection of a recording: its two byte streams, the marks on them, and its events. Offsets are
 * those of the whole streams; {@link #release} lets go of what only earlier ticks need.
 */
public final class ConnLog {

    /**
     * Outbound bytes kept before the first segment still held, so that a divergence at its start
     * still shows the bytes before it.
     */
    static final int CONTEXT_BYTES = 64;

    /** Bytes {@code [start, end)} of the inbound stream arrived as one IN, with {@code outSeen} out. */
    public record InChunk(long start, long end, long outSeen) {}

    /** The outbound stream had reached {@code offset} at {@code kind} of {@code tick}. */
    public record Fence(long tick, FenceKind kind, long offset) {

        long key() {
            return key(tick, kind);
        }

        static long key(long tick, FenceKind kind) {
            return tick * 2 + kind.ordinal();
        }
    }

    public final int conn;
    private final StreamWindow in = new StreamWindow(1 << 10);
    private final StreamWindow out = new StreamWindow(1 << 12);
    private final FrameIndex inFrames = FrameIndex.inbound();
    private final List<InChunk> inChunks = new ArrayList<>();
    private final List<Fence> fences = new ArrayList<>();
    private final List<Rec.Deliver> delivers = new ArrayList<>();
    private long deliveredFloor;
    Rec.ConnOpen open;
    Rec.Login login;
    Rec.Join join;
    Rec.SessionId sessionId;
    Rec.ServerClose serverClose;
    Rec.ClientClose clientClose;
    Rec.PeerClose peerClose;
    Rec.Admit admit;
    long outAtPeerClose = -1;
    long loginTick = Rec.NO_TICK;

    ConnLog(int conn) {
        this.conn = conn;
    }

    void appendIn(Rec.In r) {
        long start = in.end();
        in.append(r.bytes());
        inChunks.add(new InChunk(start, in.end(), r.outSeen()));
        // A hosted engine's link carries its own frames, no client's.
        if (open == null || !open.engine()) {
            inFrames.extend(in, false);
        }
    }

    /** The LOGIN record: an authentic client's keys frame its inbound stream past the login. */
    void login(Rec.Login l) {
        login = l;
        inFrames.learn(FrameIndex.ClientKind.UNKNOWN, l.keys(), l.clientVersion()).extend(in, false);
    }

    void appendOut(byte[] bytes) {
        out.append(bytes);
    }

    /** A fence at {@code offset}; false when the running total of OUT bytes says otherwise. */
    boolean fence(long tick, FenceKind kind, long offset) {
        fences.add(new Fence(tick, kind, offset));
        return offset == out.end();
    }

    void deliver(Rec.Deliver d) {
        delivers.add(d);
    }

    /**
     * Lets go of what only ticks before {@code tick} need: the outbound bytes before its segment (but
     * {@link #CONTEXT_BYTES}), the inbound bytes delivered before {@code tick - 1}, and the marks
     * that only place those.
     */
    void release(long tick) {
        long cut = Fence.key(tick - 1, FenceKind.END);
        int keepFrom = 0;
        for (int i = 0; i < fences.size() && fences.get(i).key() <= cut; i++) {
            keepFrom = i;
        }
        if (keepFrom > 0) {
            fences.subList(0, keepFrom).clear();
        }
        out.release(offsetAt(tick - 1, FenceKind.END) - CONTEXT_BYTES);
        long delivered = deliveredBefore(tick - 1);
        for (Rec.Deliver d : delivers) {
            if (d.tick() <= tick - 1) {
                deliveredFloor = Math.max(deliveredFloor, d.offset());
            }
        }
        delivers.removeIf(d -> d.tick() <= tick - 1);
        int chunks = 0;
        while (chunks < inChunks.size() && inChunks.get(chunks).end() <= delivered) {
            chunks++;
        }
        inChunks.subList(0, chunks).clear();
        long inFrom = inChunks.isEmpty() ? Math.min(delivered, in.end()) : Math.min(delivered, inChunks.getFirst().start());
        in.release(inFrom);
        inFrames.release(in.base());
    }

    public Rec.ConnOpen open() {
        return open;
    }

    public Rec.Login login() {
        return login;
    }

    public Rec.Join join() {
        return join;
    }

    public Rec.SessionId sessionId() {
        return sessionId;
    }

    public Rec.ServerClose serverClose() {
        return serverClose;
    }

    public Rec.ClientClose clientClose() {
        return clientClose;
    }

    public Rec.PeerClose peerClose() {
        return peerClose;
    }

    public Rec.Admit admit() {
        return admit;
    }

    /** The outbound offset the peer's close came at, or -1 when it did not close. */
    public long outAtPeerClose() {
        return outAtPeerClose;
    }

    /** The tick whose group the LOGIN record lies in. */
    public long loginTick() {
        return loginTick;
    }

    public String username() {
        return login == null ? null : login.username();
    }

    /**
     * The protocol the client speaks: what its first frame showed (custom frames start with a 0, as do those of a client
     * below 93, which the custom sniff does not take), else its login's, else unknown.
     */
    public FrameIndex.ClientKind client() {
        if (inFrames.client() != FrameIndex.ClientKind.UNKNOWN || login == null) {
            return inFrames.client();
        }
        return login.keys() != null ? FrameIndex.ClientKind.AUTHENTIC : FrameIndex.ClientKind.CUSTOM;
    }

    /** How the outbound stream frames, as far as the recording shows yet. */
    public FrameIndex.OutInfo outInfo() {
        int width = sessionId != null ? sessionId.width() : FrameIndex.OutInfo.CUSTOM.sessionIdWidth();
        return new FrameIndex.OutInfo(width, client(), login == null ? null : login.keys(),
                login == null ? fastrsc.harness.wire.Opcodes.UNKNOWN : login.clientVersion());
    }

    /** The client's protocol and version for a report, e.g. {@code custom 10010}, or null before its login. */
    public String clientLabel() {
        if (login == null) {
            return null;
        }
        return (client() == FrameIndex.ClientKind.AUTHENTIC ? "authentic " : "custom ") + login.clientVersion();
    }

    public long inSize() {
        return in.end();
    }

    public long outSize() {
        return out.end();
    }

    public byte[] in(long from, long to) {
        return in.copy(from, to);
    }

    /** The inbound stream, from the first byte a tick still held may need. */
    public StreamWindow in() {
        return in;
    }

    /** The outbound stream, from the first byte a tick still held may need. */
    public StreamWindow out() {
        return out;
    }

    /** The inbound stream's frames, named as they were read: before or after the login. */
    public FrameIndex inFrames() {
        return inFrames;
    }

    /** The IN chunks not yet delivered before the earliest tick held, in stream order. */
    public List<InChunk> inChunks() {
        return Collections.unmodifiableList(inChunks);
    }

    /** The fences from the last one before the earliest tick held. */
    public List<Fence> fences() {
        return Collections.unmodifiableList(fences);
    }

    /**
     * The outbound offset at {@code kind} of {@code tick}. A fence is recorded only when the offset has
     * moved since the last one, so this is the last fence at or before that point, or 0; never past
     * the OUT bytes recorded.
     */
    public long offsetAt(long tick, FenceKind kind) {
        long key = Fence.key(tick, kind);
        int lo = 0;
        int hi = fences.size() - 1;
        long found = 0;
        while (lo <= hi) {
            int mid = (lo + hi) >>> 1;
            Fence f = fences.get(mid);
            if (f.key() <= key) {
                found = f.offset();
                lo = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
        return Math.min(found, out.end());
    }

    /** Whether a fence was recorded at exactly {@code kind} of {@code tick}. */
    public boolean fenced(long tick, FenceKind kind) {
        long key = Fence.key(tick, kind);
        int lo = 0;
        int hi = fences.size() - 1;
        while (lo <= hi) {
            int mid = (lo + hi) >>> 1;
            long k = fences.get(mid).key();
            if (k == key) {
                return true;
            }
            if (k < key) {
                lo = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
        return false;
    }

    /** Tick {@code tick}'s outbound segment: written between the end of the previous tick and its own end. */
    public Segment segment(long tick) {
        return new Segment(offsetAt(tick - 1, FenceKind.END), offsetAt(tick, FenceKind.PRE), offsetAt(tick, FenceKind.END));
    }

    /** {@code [start, preEnd)} was written between ticks, {@code [preEnd, end)} during the tick. */
    public record Segment(long start, long preEnd, long end) {

        public long length() {
            return end - start;
        }
    }

    /** The inbound bytes delivered before {@code tick}, after those delivered before earlier ticks. */
    public long deliveredBefore(long tick) {
        long max = deliveredFloor;
        for (Rec.Deliver d : delivers) {
            if (d.tick() <= tick) {
                max = Math.max(max, d.offset());
            }
        }
        return max;
    }
}
