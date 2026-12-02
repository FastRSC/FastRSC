package fastrsc.harness.rrec;

import fastrsc.harness.rrec.Rec.Async;
import fastrsc.harness.rrec.Rec.ChunkRef;
import fastrsc.harness.rrec.Rec.ClientClose;
import fastrsc.harness.rrec.Rec.ConnOpen;
import fastrsc.harness.rrec.Rec.Deliver;
import fastrsc.harness.rrec.Rec.End;
import fastrsc.harness.rrec.Rec.FenceKind;
import fastrsc.harness.rrec.Rec.Hook;
import fastrsc.harness.rrec.Rec.Host;
import fastrsc.harness.rrec.Rec.In;
import fastrsc.harness.rrec.Rec.Init;
import fastrsc.harness.rrec.Rec.Join;
import fastrsc.harness.rrec.Rec.Login;
import fastrsc.harness.rrec.Rec.Logout;
import fastrsc.harness.rrec.Rec.Mark;
import fastrsc.harness.rrec.Rec.Meta;
import fastrsc.harness.rrec.Rec.Out;
import fastrsc.harness.rrec.Rec.OutFence;
import fastrsc.harness.rrec.Rec.PeerClose;
import fastrsc.harness.rrec.Rec.Saved;
import fastrsc.harness.rrec.Rec.ServerClose;
import fastrsc.harness.rrec.Rec.SessionId;
import fastrsc.harness.rrec.Rec.TickEnd;
import fastrsc.harness.rrec.Rec.TickStart;
import fastrsc.harness.rrec.Rec.Unknown;
import java.util.ArrayList;
import java.util.List;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

/**
 * Record payloads, as the reference's recorder writes them (record/replay design §3). A record is a u8
 * type, a uvarint payload length and the payload. Within one chunk:
 *
 * <ul>
 *   <li>TICK_START carries its tick as a uvarint; every other tick is an svarint (zigzag) delta from
 *       the last TICK_START's tick, or from 0 before the chunk's first, so each chunk decodes alone.
 *       END's ticks are absolute;
 *   <li>{@code conn}, ports, offsets and counts are uvarints; a string or a byte run is a uvarint length
 *       and its bytes; a flag is one byte, 0 or 1;
 *   <li>a digest is the tick delta, {@code nowMs} (svarint), a uvarint category mask, a u64 per set
 *       bit, then the RNG part. Format 2 has the rows: a uvarint count of purposes; per purpose its
 *       string, a uvarint row count, and per row the owner as an svarint delta from the previous row's
 *       (the first from 0) and the counter after the span (uvarint). Format 3 starts the part with a u8
 *       form: {@value #RNG_ROWS}, the rows as in format 2; {@value #RNG_GROUPS}, a uvarint count of
 *       purposes, and per purpose its string, a uvarint row count and a u64, the sum of its rows'
 *       category-13 terms ({@link DigestFrame.RngGroup}). The reference writes INIT's as rows and each
 *       TICK_END's as groups.
 * </ul>
 *
 * <p>Format 1 instead listed a uvarint count and that many uvarint draws, one per stream META's
 * {@code rngStreams} names, totals in INIT and deltas since the last digest in TICK_END, across
 * chunks. It is read as rows of owner 0 with the running totals, so a format 1 file reads in order,
 * from its first chunk. Formats 2 and 3 are written: a rewrite keeps its file's format.
 *
 * <p>A codec instance carries the tick base of one chunk; the {@link FileContext} it shares with the
 * file's other chunks carries the format version and, for format 1, the stream names and totals.
 */
public final class RecordCodec {

    public static final int RNG_ROWS = 0;
    public static final int RNG_GROUPS = 1;

    /** What one chunk needs from the rest of its file: its format, and format 1's streams and totals. */
    public static final class FileContext {

        private static final JsonMapper JSON = JsonMapper.builder().build();

        private final int version;
        private final List<String> streams = new ArrayList<>();
        private long[] totals = new long[0];

        public FileContext(int version) {
            if (version < 1 || version > Layout.FORMAT_VERSION) {
                throw new FormatException("format version " + version + ", this reader knows 1 to " + Layout.FORMAT_VERSION);
            }
            this.version = version;
        }

        /** A file this writer writes. */
        public FileContext() {
            this(Layout.FORMAT_VERSION);
        }

        public int version() {
            return version;
        }

        public List<String> streams() {
            return List.copyOf(streams);
        }

        void meta(String json) {
            JsonNode names;
            try {
                names = JSON.readTree(json).get("rngStreams");
            } catch (RuntimeException e) {
                return;
            }
            if (names != null && names.isArray()) {
                streams.clear();
                for (JsonNode n : names.values()) {
                    streams.add(n.asString());
                }
            }
        }

        String name(int i) {
            return i < streams.size() ? streams.get(i) : "stream" + i;
        }

        /** Format 1: stream {@code i}'s total after INIT's draws ({@code init}) or one tick's more. */
        long total(int i, long draws, boolean init) {
            if (i >= totals.length) {
                totals = java.util.Arrays.copyOf(totals, i + 1);
            }
            totals[i] = init ? draws : totals[i] + draws;
            return totals[i];
        }
    }

    private final FileContext context;
    private long base;

    /** A codec at the start of a chunk of a file whose context is {@code context}. */
    public RecordCodec(FileContext context) {
        this.context = context;
    }

    public void write(ByteSink out, Rec r, ByteSink scratch) {
        scratch.reset();
        payload(scratch, r);
        out.u8(r instanceof Unknown u ? u.typeByte() : r.type().code);
        out.varint(scratch.size());
        out.bytes(scratch.array(), 0, scratch.size());
    }

    /** Reads one record; {@code in} must hold at least its header. */
    public Rec read(ByteSource in) {
        int typeByte = in.u8();
        int len = in.varintInt();
        if (len > in.remaining()) {
            throw new FormatException("record 0x" + Integer.toHexString(typeByte) + " of " + len + " B overruns its chunk");
        }
        byte[] payload = in.bytes(len);
        try {
            return decode(typeByte, new ByteSource(payload));
        } catch (FormatException e) {
            throw new FormatException("record 0x" + Integer.toHexString(typeByte) + ": " + e.getMessage(), e);
        }
    }

    private void tick(ByteSink s, long tick) {
        s.zigzag(tick - base);
    }

    private long tick(ByteSource s) {
        return base + s.zigzag();
    }

    private static byte[] lengthPrefixed(ByteSource s) {
        return s.bytes(s.varintInt());
    }

    private void payload(ByteSink s, Rec r) {
        switch (r) {
            case Meta m -> {
                s.string(m.json());
                context.meta(m.json());
            }
            case Init i -> writeDigest(s, i.digest());
            case TickStart t -> {
                s.varint(t.tick());
                base = t.tick();
            }
            case TickEnd t -> writeDigest(s, t.digest());
            case ConnOpen c -> {
                s.varint(c.conn()).varint(c.clientPort());
                tick(s, c.tick());
                s.bool(c.inTick());
            }
            case In i -> s.varint(i.conn()).varint(i.outSeen()).varint(i.bytes().length).bytes(i.bytes());
            case Out o -> s.varint(o.conn()).varint(o.bytes().length).bytes(o.bytes());
            case OutFence f -> {
                s.varint(f.conn());
                tick(s, f.tick());
                s.u8(f.kind().ordinal()).varint(f.offset());
            }
            case Deliver d -> {
                s.varint(d.conn());
                tick(s, d.tick());
                s.varint(d.offset());
            }
            case ClientClose c -> {
                s.varint(c.conn());
                tick(s, c.tick());
            }
            case ServerClose c -> {
                s.varint(c.conn()).varint(c.offset());
                tick(s, c.tick());
                s.bool(c.inTick());
            }
            case PeerClose c -> {
                s.varint(c.conn());
                tick(s, c.tick());
                s.bool(c.inTick());
            }
            case Rec.Admit a -> {
                s.varint(a.conn());
                tick(s, a.tick());
            }
            case Login l -> {
                s.varint(l.conn()).string(l.username()).zigzag(l.clientVersion()).zigzag(l.response()).bool(l.keys() != null);
                if (l.keys() != null) {
                    s.varint(l.keys().length);
                    for (int k : l.keys()) {
                        s.zigzag(k);
                    }
                }
            }
            case Join j -> {
                s.varint(j.conn());
                tick(s, j.tick());
                s.varint(j.serverIndex());
            }
            case Logout l -> {
                s.string(l.username()).bool(l.unregisterTick() != Rec.NO_TICK);
                if (l.unregisterTick() != Rec.NO_TICK) {
                    tick(s, l.unregisterTick());
                }
                tick(s, l.removalTick());
                s.string(l.thread()).bool(l.inTick());
            }
            case SessionId id -> s.varint(id.conn()).zigzag(id.value()).varint(id.width());
            case Host h -> {
                s.string(h.call()).varint(h.args().size());
                for (Object a : h.args()) {
                    writeArg(s, a);
                }
                tick(s, h.tick());
                s.bool(h.inTick()).string(h.thread());
            }
            case Hook h -> tick(s, h.tick());
            case Mark m -> s.string(m.text());
            case Async a -> {
                s.string(a.kind());
                tick(s, a.tick());
                s.string(a.detail());
            }
            case Saved v -> {
                s.string(v.username());
                writeHashes(s, v.mask(), v.hashes());
            }
            case End e -> {
                s.string(e.reason()).zigzag(e.lastTick()).string(e.outcomeJson()).varint(e.flags()).varint(e.index().size());
                for (ChunkRef c : e.index()) {
                    s.zigzag(c.firstTick() == Rec.NO_TICK ? -1 : c.firstTick()).varint(c.offset());
                }
            }
            case Rec.Bus b -> {
                tick(s, b.tick());
                s.varint(b.messages().length).bytes(b.messages());
            }
            case Unknown u -> s.bytes(u.payload());
        }
    }

    private Rec decode(int typeByte, ByteSource s) {
        return switch (RecordType.of(typeByte)) {
            case META -> {
                String json = s.string();
                context.meta(json);
                yield new Meta(json);
            }
            case INIT -> new Init(readDigest(s, true));
            case TICK_START -> {
                long t = s.varint();
                base = t;
                yield new TickStart(t);
            }
            case TICK_END -> new TickEnd(readDigest(s, false));
            case CONN_OPEN -> new ConnOpen(s.varintInt(), s.varintInt(), tick(s), s.bool());
            case IN -> new In(s.varintInt(), s.varint(), lengthPrefixed(s));
            case OUT -> new Out(s.varintInt(), lengthPrefixed(s));
            case OUT_FENCE -> {
                int conn = s.varintInt();
                long t = tick(s);
                int kind = s.u8();
                if (kind >= FenceKind.values().length) {
                    throw new FormatException("fence kind " + kind);
                }
                yield new OutFence(conn, t, FenceKind.values()[kind], s.varint());
            }
            case DELIVER -> new Deliver(s.varintInt(), tick(s), s.varint());
            case CLIENT_CLOSE -> new ClientClose(s.varintInt(), tick(s));
            case SERVER_CLOSE -> new ServerClose(s.varintInt(), s.varint(), tick(s), s.bool());
            case PEER_CLOSE -> new PeerClose(s.varintInt(), tick(s), s.bool());
            case ADMIT -> new Rec.Admit(s.varintInt(), tick(s));
            case LOGIN -> {
                int conn = s.varintInt();
                String username = s.string();
                int version = (int) s.zigzag();
                int response = (int) s.zigzag();
                int[] keys = null;
                if (s.bool()) {
                    keys = new int[s.varintInt()];
                    for (int i = 0; i < keys.length; i++) {
                        keys[i] = (int) s.zigzag();
                    }
                }
                yield new Login(conn, username, version, response, keys);
            }
            case JOIN -> new Join(s.varintInt(), tick(s), s.varintInt());
            case LOGOUT -> {
                String username = s.string();
                long unregister = s.bool() ? tick(s) : Rec.NO_TICK;
                yield new Logout(username, unregister, tick(s), s.string(), s.bool());
            }
            case SESSION_ID -> new SessionId(s.varintInt(), s.zigzag(), s.varintInt());
            case HOST -> {
                String call = s.string();
                int n = s.varintInt();
                List<Object> args = new ArrayList<>(n);
                for (int i = 0; i < n; i++) {
                    args.add(readArg(s));
                }
                yield new Host(call, args, tick(s), s.bool(), s.string());
            }
            case HOOK -> new Hook(tick(s));
            case MARK -> new Mark(s.string());
            case ASYNC -> new Async(s.string(), tick(s), s.string());
            case SAVED -> {
                String username = s.string();
                int mask = (int) s.varint();
                yield new Saved(username, mask, readHashes(s, mask));
            }
            case END -> {
                String reason = s.string();
                long last = s.zigzag();
                String outcome = s.string();
                int flags = s.varintInt();
                int n = s.varintInt();
                List<ChunkRef> index = new ArrayList<>(n);
                for (int i = 0; i < n; i++) {
                    long first = s.zigzag();
                    index.add(new ChunkRef(first == -1 ? Rec.NO_TICK : first, s.varint()));
                }
                yield new End(reason, last, outcome, flags, index);
            }
            case BUS -> new Rec.Bus(tick(s), lengthPrefixed(s));
            case UNKNOWN -> new Unknown(typeByte, s.rest());
        };
    }

    private static final int ARG_LONG = 0;
    private static final int ARG_BOOLEAN = 1;
    private static final int ARG_STRING = 2;
    private static final int ARG_NULL = 3;

    private static void writeArg(ByteSink s, Object a) {
        switch (a) {
            case null -> s.u8(ARG_NULL);
            case Boolean b -> s.u8(ARG_BOOLEAN).bool(b);
            case Long l -> s.u8(ARG_LONG).zigzag(l);
            case Integer i -> s.u8(ARG_LONG).zigzag(i);
            case String str -> s.u8(ARG_STRING).string(str);
            default -> throw new IllegalArgumentException("host arg of type " + a.getClass().getName());
        }
    }

    private static Object readArg(ByteSource s) {
        int tag = s.u8();
        return switch (tag) {
            case ARG_LONG -> s.zigzag();
            case ARG_BOOLEAN -> s.bool();
            case ARG_STRING -> s.string();
            case ARG_NULL -> null;
            default -> throw new FormatException("host arg tag " + tag);
        };
    }

    private static void writeHashes(ByteSink s, int mask, long[] hashes) {
        s.varint(mask & 0xFFFFFFFFL);
        for (long h : hashes) {
            s.i64(h);
        }
    }

    private static long[] readHashes(ByteSource s, int mask) {
        long[] hashes = new long[Integer.bitCount(mask)];
        for (int i = 0; i < hashes.length; i++) {
            hashes[i] = s.i64();
        }
        return hashes;
    }

    private void writeDigest(ByteSink s, DigestFrame d) {
        if (context.version == 1) {
            throw new FormatException("digests are written in formats 2 and 3 only");
        }
        tick(s, d.tick());
        s.zigzag(d.nowMs());
        writeHashes(s, d.mask(), d.hashes());
        switch (d.rng()) {
            case DigestFrame.Rows r -> {
                if (context.version == 3) {
                    s.u8(RNG_ROWS);
                }
                writeRows(s, r.rows());
            }
            case DigestFrame.Groups g -> {
                if (context.version == 2) {
                    throw new FormatException("format 2 has no RNG groups: tick " + d.tick());
                }
                s.u8(RNG_GROUPS).varint(g.groups().size());
                for (DigestFrame.RngGroup x : g.groups()) {
                    s.string(x.purpose()).varint(x.streams()).i64(x.sum());
                }
            }
        }
    }

    /** RNG rows, grouped by purpose, owners as deltas within a group: §10.3. */
    static void writeRows(ByteSink s, List<DigestFrame.RngRow> rows) {
        int groups = 0;
        for (int i = 0; i < rows.size(); i++) {
            if (i == 0 || !rows.get(i).purpose().equals(rows.get(i - 1).purpose())) {
                groups++;
            }
        }
        s.varint(groups);
        int i = 0;
        while (i < rows.size()) {
            String purpose = rows.get(i).purpose();
            int end = i;
            while (end < rows.size() && rows.get(end).purpose().equals(purpose)) {
                end++;
            }
            s.string(purpose).varint(end - i);
            long owner = 0;
            for (int j = i; j < end; j++) {
                DigestFrame.RngRow r = rows.get(j);
                s.zigzag(r.owner() - owner).varint(r.counter());
                owner = r.owner();
            }
            i = end;
        }
    }

    static List<DigestFrame.RngRow> readRows(ByteSource s) {
        int groups = s.varintInt();
        List<DigestFrame.RngRow> rows = new ArrayList<>();
        for (int g = 0; g < groups; g++) {
            String purpose = s.string();
            int n = s.varintInt();
            long owner = 0;
            for (int j = 0; j < n; j++) {
                owner += s.zigzag();
                rows.add(new DigestFrame.RngRow(purpose, owner, s.varint()));
            }
        }
        return rows;
    }

    private DigestFrame readDigest(ByteSource s, boolean init) {
        long tick = tick(s);
        long now = s.zigzag();
        int mask = (int) s.varint();
        long[] hashes = readHashes(s, mask);
        DigestFrame.Rng rng;
        switch (context.version) {
            case 1 -> {
                int n = s.varintInt();
                List<DigestFrame.RngRow> rows = new ArrayList<>(n);
                for (int i = 0; i < n; i++) {
                    rows.add(new DigestFrame.RngRow(context.name(i), 0, context.total(i, s.varint(), init)));
                }
                rng = new DigestFrame.Rows(rows);
            }
            case 2 -> rng = new DigestFrame.Rows(readRows(s));
            default -> {
                int form = s.u8();
                rng = switch (form) {
                    case RNG_ROWS -> new DigestFrame.Rows(readRows(s));
                    case RNG_GROUPS -> {
                        int n = s.varintInt();
                        List<DigestFrame.RngGroup> groups = new ArrayList<>(n);
                        for (int i = 0; i < n; i++) {
                            groups.add(new DigestFrame.RngGroup(s.string(), s.varintInt(), s.i64()));
                        }
                        yield new DigestFrame.Groups(groups);
                    }
                    default -> throw new FormatException("RNG form " + form);
                };
            }
        }
        return new DigestFrame(tick, now, mask, hashes, rng);
    }

    /**
     * What a server's {@code digest()} returns: the whole state after its last finished tick, or at boot
     * before any.
     *
     * @param rng version 2: the streams drawn in the span, counters after it; version 1: every stream
     *     by name (owner 0) with its draws so far
     */
    public record ServerDigest(int version, long tick, long nowMs, long[] hashes, List<DigestFrame.RngRow> rng) {}

    /**
     * Parses {@code digest()}: u8 version, uvarint tick, svarint {@code nowMs}, u8 category count, a u64
     * per category, then the RNG rows as in a recording (version 2), or a uvarint stream count and per
     * stream its name and uvarint draws so far (version 1).
     */
    public static ServerDigest parseServerDigest(byte[] bytes) {
        ByteSource s = new ByteSource(bytes);
        int version = s.u8();
        long tick = s.varint();
        long now = s.zigzag();
        long[] hashes = new long[s.u8()];
        for (int i = 0; i < hashes.length; i++) {
            hashes[i] = s.i64();
        }
        List<DigestFrame.RngRow> rng;
        switch (version) {
            case 1 -> {
                int n = s.varintInt();
                rng = new ArrayList<>(n);
                for (int i = 0; i < n; i++) {
                    rng.add(new DigestFrame.RngRow(s.string(), 0, s.varint()));
                }
            }
            case 2 -> rng = readRows(s);
            default -> throw new FormatException("digest version " + version + ", this reader knows 1 and 2");
        }
        if (s.hasRemaining()) {
            throw new FormatException(s.remaining() + " trailing bytes after a server digest");
        }
        return new ServerDigest(version, tick, now, hashes, rng);
    }

    /**
     * Parses {@code saved()}: a uvarint count, then per character a SAVED record's payload (string
     * username, uvarint category mask, one u64 per category in the mask), in the server's order.
     */
    public static List<Saved> parseSaved(byte[] bytes) {
        ByteSource s = new ByteSource(bytes);
        int n = s.varintInt();
        List<Saved> out = new ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            String username = s.string();
            int mask = (int) s.varint();
            out.add(new Saved(username, mask, readHashes(s, mask)));
        }
        if (s.hasRemaining()) {
            throw new FormatException("saved(): " + s.remaining() + " bytes after " + n + " characters");
        }
        return out;
    }

    /** {@link #parseSaved}'s format. */
    public static byte[] encodeSaved(List<Saved> saved) {
        ByteSink s = new ByteSink();
        s.varint(saved.size());
        for (Saved v : saved) {
            s.string(v.username());
            writeHashes(s, v.mask(), v.hashes());
        }
        return s.toByteArray();
    }

    /** {@link #parseServerDigest}'s version 2. */
    public static byte[] encodeServerDigest(ServerDigest d) {
        ByteSink s = new ByteSink();
        s.u8(2).varint(d.tick()).zigzag(d.nowMs()).u8(d.hashes().length);
        for (long h : d.hashes()) {
            s.i64(h);
        }
        List<DigestFrame.RngRow> rows = new ArrayList<>(d.rng());
        rows.sort(DigestFrame.RngRow.ORDER);
        writeRows(s, rows);
        return s.toByteArray();
    }
}
