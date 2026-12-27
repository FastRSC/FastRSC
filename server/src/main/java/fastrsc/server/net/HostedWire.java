package fastrsc.server.net;

import java.util.Arrays;
import java.util.function.Consumer;

/**
 * The hosted link on the launcher link's wire (docs/self-hosted-bots.md §3.2, {@code rust/engine-link/src/wire.rs}): the
 * one encoding of the internal socket and of the in-memory hosts, with the trusted extension. The link's messages keep
 * their bodies ({@link EngineFrames}, docs/hosted-engine.md §2); on the wire each goes as the launcher link's frames
 * ({@link BotWire}): the engine's preamble and a HELLO of no session asking for {@link #EXTENSION}; the server's WELCOME
 * granting it, each world's tick and join after its fields; a seat as a hosted-family channel ({@link HostedFamily}),
 * the seat's number its id within its world, its OPEN carrying the trusted fields in its limits, its login's answer
 * OPENED and its close CONTROL then CLOSED; a world's tick as one batch (TICK, its seats' DATA, its answers and closes,
 * its WORLD, BATCH); the engine's COMMANDS as one batch; every other message a control frame of the extension's.
 *
 * <p>Only a {@link Trusted} link takes the extension: the launcher link's acceptors read no frame type past
 * {@link BotWire#ACK}, and its hosted-family channels no message but a seat's.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public final class HostedWire {

    /** HELLO's and WELCOME's capability: the trusted extension, asked for and granted. */
    public static final int EXTENSION = 2;
    public static final String CLIENT = "fastrsc-hosted";

    public static final int TICK = 16;
    public static final int WORLD = 17;
    public static final int BOTS = 18;
    public static final int JOINED = 19;
    public static final int LEFT = 20;
    public static final int MEMORY_ASK = 21;
    public static final int COMMANDS = 22;
    public static final int MEMORY_ANSWER = 23;

    private static final int[] SEAT_EXTENSION = {
        EngineFrames.SNAPSHOT, EngineFrames.CHECK_VIEWS, EngineFrames.DETACH, EngineFrames.MEMORY, EngineFrames.STATUS,
        EngineFrames.CPU, EngineFrames.VARS, EngineFrames.HEARD, EngineFrames.NOTES,
    };

    private HostedWire() {}

    /** Whether {@code kind}, a message's type in a hosted-family channel, is the trusted extension's. */
    public static boolean seatExtension(int kind) {
        for (int k : SEAT_EXTENSION) {
            if (k == kind) {
                return true;
            }
        }
        return false;
    }

    /**
     * The grant of the trusted extension: a link that holds one takes the extension's frames and writes them. Made only by
     * the internal socket's acceptor and by the hosts of an engine in memory; {@code TrustedGrantTest} fails on any other
     * maker.
     */
    public static final class Trusted {
        private Trusted() {}

        public static Trusted grant() {
            return new Trusted();
        }
    }

    private static EngineFrames.Malformed malformed(String why) {
        return new EngineFrames.Malformed(why);
    }

    /** A varint of at most {@code max}. */
    private static long uv(BotWire.In in, long max, String what) {
        long v = uv(in);
        if (v < 0 || v > max) {
            throw malformed(what + " " + Long.toUnsignedString(v) + ", past " + max);
        }
        return v;
    }

    private static long uv(BotWire.In in) {
        try {
            return in.uv();
        } catch (BotWire.ProtocolException e) {
            throw malformed(e.getMessage());
        }
    }

    private static int u8(BotWire.In in) {
        try {
            return in.u8();
        } catch (BotWire.ProtocolException e) {
            throw malformed(e.getMessage());
        }
    }

    private static long i64(BotWire.In in) {
        try {
            return in.i64();
        } catch (BotWire.ProtocolException e) {
            throw malformed(e.getMessage());
        }
    }

    private static byte[] bytes(BotWire.In in, int max) {
        try {
            return in.bytes(max);
        } catch (BotWire.ProtocolException e) {
            throw malformed(e.getMessage());
        }
    }

    private static void done(BotWire.In in, String what) {
        if (in.more()) {
            throw malformed(in.rest().length + " bytes past " + what);
        }
    }

    private static void str16(EngineFrames.Out o, byte[] b) {
        if (b.length > 0xFFFF) {
            throw malformed("a string of " + b.length + " bytes");
        }
        o.u16(b.length).bytes(b, 0, b.length);
    }

    private static void frame(BotWire.Out o, int kind, BotWire.Out body) {
        o.frame(BotWire.control(kind), body);
    }

    private static void data(BotWire.Out o, long channel, byte[] b) {
        o.uv(channel << 1).uv(b.length).raw(b, 0, b.length);
    }

    private static byte[] out(BotWire.Out o) {
        return Arrays.copyOf(o.array(), o.size());
    }

    /** A message of {@code kind} whose body is {@code body}, as a hosted-family channel carries it. */
    private static byte[] message(int kind, byte[] body) {
        return new EngineFrames.Out(5 + body.length).u32(body.length + 1L).u8(kind).bytes(body, 0, body.length).toByteArray();
    }

    /** Each hosted-family message of a DATA payload, whole: its type and body. */
    private static void messages(byte[] p, java.util.function.ObjIntConsumer<byte[]> out) {
        int at = 0;
        while (at < p.length) {
            if (p.length - at < 5) {
                throw malformed("a DATA frame ends inside a message");
            }
            long n = (p[at] & 0xFFL) << 24 | (p[at + 1] & 0xFF) << 16 | (p[at + 2] & 0xFF) << 8 | p[at + 3] & 0xFF;
            if (n < 1 || n > p.length - at - 4) {
                throw malformed("a hosted message of " + n + " bytes in a DATA frame");
            }
            out.accept(Arrays.copyOfRange(p, at + 5, at + 4 + (int) n), p[at + 4] & 0xFF);
            at += 4 + (int) n;
        }
    }

    /** A byte stream split into the wire's frames as it arrives. */
    private static final class Frames {
        private byte[] buf = new byte[256];
        private int len;

        void feed(byte[] b, int off, int n, Consumer<BotWire.Frame> out) {
            if (len + n > buf.length) {
                buf = Arrays.copyOf(buf, Math.max(buf.length * 2, len + n));
            }
            System.arraycopy(b, off, buf, len, n);
            len += n;
            int at = 0;
            try {
                while (true) {
                    long[] head = varint(at);
                    if (head == null) {
                        break;
                    }
                    long[] length = varint((int) head[1]);
                    if (length == null) {
                        break;
                    }
                    if (length[0] < 0 || length[0] > EngineFrames.MAX_FRAME) {
                        throw malformed("frame of " + length[0] + " bytes, past " + EngineFrames.MAX_FRAME);
                    }
                    int from = (int) length[1];
                    if (len - from < length[0]) {
                        break;
                    }
                    at = from + (int) length[0];
                    out.accept(new BotWire.Frame(head[0], Arrays.copyOfRange(buf, from, at)));
                }
            } finally {
                System.arraycopy(buf, at, buf, 0, len - at);
                len -= at;
            }
        }

        /** The varint at {@code at} and where it ends; null where its bytes have not all come. */
        private long[] varint(int at) {
            long v = 0;
            for (int shift = 0; shift < 64; shift += 7) {
                if (at >= len) {
                    return null;
                }
                int c = buf[at++] & 0xFF;
                v |= (long) (c & 0x7F) << shift;
                if ((c & 0x80) == 0) {
                    return new long[] {v, at};
                }
            }
            throw malformed("varint too long");
        }
    }

    /** The engine's COMMANDS under way: its world and join, and its entries as a COMMANDS frame's body writes them. */
    private static final class Batch {
        final int world;
        final long join;
        int count;
        final EngineFrames.Out entries = new EngineFrames.Out(64);

        Batch(int world, long join) {
            this.world = world;
            this.join = join;
        }

        void entry(int kind, long seat, byte[] body) {
            if (body.length > 0xFFFF) {
                throw malformed("an entry of " + body.length + " bytes");
            }
            entries.u8(kind).u32(seat).u16(body.length).bytes(body, 0, body.length);
            count++;
        }

        byte[] body() {
            EngineFrames.Out o = new EngineFrames.Out(10 + entries.size());
            o.u16(world).u32(join).u32(count);
            entries.appendTo(o);
            return o.toByteArray();
        }
    }

    /** The server's end of a trusted link: the engine's bytes read into its frames, the server's frames written as the wire's. */
    public static final class ServerEnd {
        private final Frames frames = new Frames();
        private int preamble;
        private Batch batch;
        private long seq;

        public ServerEnd(Trusted grant) {
            java.util.Objects.requireNonNull(grant);
        }

        /**
         * The engine's bytes as they came: each frame they finish to {@code out}, in order. A batch's COMMANDS go at its
         * BATCH; one broken off by a frame that breaks the protocol goes with the entries before it, then the
         * {@link EngineFrames.Malformed}, so those entries act as a COMMANDS frame's before a malformed entry do.
         */
        public void feed(byte[] b, int off, int n, Consumer<EngineFrames.Frame> out) {
            while (preamble < BotWire.PREAMBLE.length && n > 0) {
                if (b[off] != BotWire.PREAMBLE[preamble]) {
                    throw malformed("not the launcher link's preamble");
                }
                preamble++;
                off++;
                n--;
            }
            try {
                frames.feed(b, off, n, f -> read(f, out));
            } catch (EngineFrames.Malformed e) {
                if (batch != null) {
                    Batch broken = batch;
                    batch = null;
                    out.accept(new EngineFrames.Frame(EngineFrames.COMMANDS, broken.body()));
                }
                throw e;
            }
        }

        private void read(BotWire.Frame f, Consumer<EngineFrames.Frame> out) {
            BotWire.In in = new BotWire.In(f.payload());
            if (f.data()) {
                if (batch == null) {
                    throw malformed("a seat's DATA outside a COMMANDS batch");
                }
                long seat = f.channel() & 0xFFFFFFFFL;
                Batch b = batch;
                messages(f.payload(), (body, kind) -> {
                    int k = switch (kind) {
                        case HostedFamily.COMMAND -> EngineFrames.COMMAND;
                        case HostedFamily.INTEREST -> EngineFrames.INTEREST;
                        default -> {
                            if (!seatExtension(kind)) {
                                throw malformed("a seat's message of type " + kind);
                            }
                            yield kind;
                        }
                    };
                    b.entry(k, seat, body);
                });
                return;
            }
            switch (f.type()) {
                case BotWire.HELLO -> {
                    bytes(in, 0xFFFF);
                    if (bytes(in, 0xFFFF).length != 0) {
                        throw malformed("a HELLO with a session on the internal link");
                    }
                    long caps = uv(in);
                    if (caps != EXTENSION) {
                        throw malformed("a HELLO of capabilities " + caps + ", where the internal link takes " + EXTENSION);
                    }
                    int protocol = (int) uv(in, 0xFFFF, "a HELLO's protocol");
                    done(in, "HELLO");
                    out.accept(new EngineFrames.Frame(EngineFrames.HELLO, new EngineFrames.Out().u16(protocol).toByteArray()));
                }
                case COMMANDS -> {
                    if (batch != null) {
                        throw malformed("a COMMANDS inside a batch");
                    }
                    int world = (int) uv(in, 0xFFFF, "a COMMANDS' world");
                    long join = uv(in, 0xFFFFFFFFL, "a COMMANDS' join");
                    done(in, "COMMANDS");
                    batch = new Batch(world, join);
                }
                case BotWire.OPEN -> {
                    if (batch == null) {
                        throw malformed("an OPEN outside a COMMANDS batch");
                    }
                    long seat = uv(in, 0xFFFFFFFFL, "an OPEN's channel");
                    long world = uv(in, 0xFFFF, "an OPEN's world");
                    if (world != batch.world) {
                        throw malformed("an OPEN of world " + world + " in world " + batch.world + "'s batch");
                    }
                    long version = uv(in);
                    if (version != HostedFamily.VERSION) {
                        throw malformed("an OPEN of version " + Long.toUnsignedString(version));
                    }
                    byte[] username = bytes(in, 0xFFFF);
                    i64(in);
                    byte[] limits = bytes(in, 0xFFFF);
                    done(in, "OPEN");
                    EngineFrames.In l = new EngineFrames.In(limits);
                    int interests = l.u16();
                    byte[] token = l.bytes(l.u16());
                    byte[] address = l.bytes(l.u16());
                    if (l.left() != 0) {
                        throw malformed(l.left() + " B past a body's fields");
                    }
                    EngineFrames.Out body = new EngineFrames.Out(8 + username.length + token.length + address.length);
                    str16(body, username);
                    str16(body, token);
                    str16(body, address);
                    body.u16(interests);
                    batch.entry(EngineFrames.OPEN, seat, body.toByteArray());
                }
                case BotWire.CLOSE -> {
                    if (batch == null) {
                        throw malformed("a CLOSE outside a COMMANDS batch");
                    }
                    long seat = uv(in, 0xFFFFFFFFL, "a CLOSE's channel");
                    done(in, "CLOSE");
                    batch.entry(EngineFrames.CLOSE, seat, new byte[0]);
                }
                case BotWire.BATCH -> {
                    if (batch == null) {
                        throw malformed("a BATCH with no COMMANDS");
                    }
                    Batch b = batch;
                    batch = null;
                    uv(in);
                    done(in, "BATCH");
                    out.accept(new EngineFrames.Frame(EngineFrames.COMMANDS, b.body()));
                }
                default -> {
                    if (f.type() == MEMORY_ANSWER && batch == null) {
                        out.accept(new EngineFrames.Frame(EngineFrames.MEMORY_ANSWER, f.payload()));
                    } else {
                        throw malformed("a frame of type " + f.type() + " on the internal link");
                    }
                }
            }
        }

        /**
         * The server's {@code frame} (docs/hosted-engine.md §2, whole, its length first) as the wire's frames. The server
         * makes its frames whole: one it cannot write is a programming error.
         */
        public byte[] write(byte[] frame) {
            int kind = frame[4] & 0xFF;
            EngineFrames.In in = new EngineFrames.In(frame, 5, frame.length - 5);
            BotWire.Out o = new BotWire.Out(frame.length + 16);
            try {
                switch (kind) {
                    case EngineFrames.WELCOME -> {
                        int protocol = in.u16();
                        int n = in.u16();
                        long[][] worlds = new long[n][];
                        for (int k = 0; k < n; k++) {
                            worlds[k] = new long[] {in.u16(), in.u32(), in.u32()};
                        }
                        end(in);
                        BotWire.Out w = new BotWire.Out(32).uv(BotWire.PROTOCOL).uv(EXTENSION).str("").uv(n);
                        for (long[] x : worlds) {
                            w.uv(x[0]);
                        }
                        w.uv(0).uv(EngineFrames.MAX_FRAME).uv(0).uv(0).uv(0).bytes(new byte[0]).uv(protocol);
                        for (long[] x : worlds) {
                            w.uv(x[1]).uv(x[2]);
                        }
                        frame(o, BotWire.WELCOME, w);
                    }
                    case EngineFrames.TICK -> {
                        int world = in.u16();
                        long tick = in.u32();
                        frame(o, TICK, new BotWire.Out(8).uv(world).uv(tick));
                        for (int k = in.u16(); k > 0; k--) {
                            long seat = in.u32();
                            int flags = in.u8();
                            int index = in.u16();
                            int x = in.u16();
                            int y = in.u16();
                            byte[] records = in.bytes((int) in.u32());
                            data(o, seat, HostedFamily.seat((int) tick, flags, index, x, y, records, records.length));
                        }
                        for (int k = in.u16(); k > 0; k--) {
                            int c = in.u8();
                            long seat = in.u32();
                            int code = in.u8();
                            switch (c) {
                                case EngineFrames.OPENED, EngineFrames.REFUSED -> frame(o, BotWire.OPENED,
                                    new BotWire.Out(8).uv(seat).u8(c == EngineFrames.OPENED ? BotWire.OK : BotWire.REFUSED).u8(code).uv(0));
                                case EngineFrames.CLOSED -> {
                                    data(o, seat, HostedFamily.control(c, code));
                                    frame(o, BotWire.CLOSED, new BotWire.Out(8).uv(seat).u8(BotWire.BY_SERVER));
                                }
                                case EngineFrames.WATCH, EngineFrames.ASK_VARS -> data(o, seat, HostedFamily.control(c, code));
                                default -> throw malformed("a control of kind " + c);
                            }
                        }
                        byte[] section = in.bytes(in.left());
                        if (section.length == 0) {
                            throw malformed("a TICK without its WORLD section");
                        }
                        frame(o, WORLD, new BotWire.Out(section.length).raw(section, 0, section.length));
                        frame(o, BotWire.BATCH, new BotWire.Out(8).uv(++seq));
                    }
                    case EngineFrames.ERROR -> {
                        byte[] why = in.bytes(in.u16());
                        end(in);
                        frame(o, BotWire.ERROR, new BotWire.Out(8 + why.length).uv(BotWire.PROTOCOL_ERROR).bytes(why));
                    }
                    case EngineFrames.BOTS -> frame(o, BOTS, body(frame));
                    case EngineFrames.JOINED -> frame(o, JOINED, body(frame));
                    case EngineFrames.LEFT -> frame(o, LEFT, body(frame));
                    case EngineFrames.MEMORY_ASK -> frame(o, MEMORY_ASK, body(frame));
                    default -> throw malformed("a server frame of type " + kind);
                }
            } catch (EngineFrames.Malformed e) {
                throw new IllegalStateException("the server's frame of type " + kind + " does not go on the wire: " + e.getMessage(), e);
            }
            return out(o);
        }
    }

    private static BotWire.Out body(byte[] frame) {
        return new BotWire.Out(frame.length).raw(frame, 5, frame.length - 5);
    }

    private static void end(EngineFrames.In in) {
        if (in.left() != 0) {
            throw malformed(in.left() + " B past a body's fields");
        }
    }

    /** A tick under way at the engine's end, as its TICK frame's body writes it. */
    private static final class TickBatch {
        final int world;
        final long tick;
        final EngineFrames.Out seats = new EngineFrames.Out(256);
        int nseats;
        final EngineFrames.Out controls = new EngineFrames.Out(16);
        int ncontrols;
        /** The seat of a CLOSED control whose CLOSED frame is still to come: it comes next. */
        long closing = -1;
        byte[] section;

        TickBatch(int world, long tick) {
            this.world = world;
            this.tick = tick;
        }

        void control(int kind, long seat, int code) {
            if (section != null) {
                throw malformed("a tick's control after its WORLD");
            }
            controls.u8(kind).u32(seat).u8(code);
            if (++ncontrols > 0xFFFF) {
                throw malformed("a tick's controls past 65535");
            }
            if (kind == EngineFrames.CLOSED) {
                closing = seat;
            }
        }
    }

    /** The engine's end of the link: the server's bytes read into its frames, the engine's frames written as the wire's. */
    public static final class EngineEnd {
        private final Frames frames = new Frames();
        private TickBatch tick;
        private long seq;
        private boolean started;

        /** The server's bytes as they came: each frame they finish to {@code out}, in order; a tick's at its BATCH. */
        public void feed(byte[] b, int off, int n, Consumer<EngineFrames.Frame> out) {
            frames.feed(b, off, n, f -> read(f, out));
        }

        private void read(BotWire.Frame f, Consumer<EngineFrames.Frame> out) {
            BotWire.In in = new BotWire.In(f.payload());
            if (tick != null && tick.closing >= 0 && (f.data() || f.type() != BotWire.CLOSED)) {
                throw malformed("a CLOSED control of channel " + tick.closing + " with no CLOSED frame after it");
            }
            if (f.data()) {
                if (tick == null) {
                    throw malformed("a seat's DATA outside a tick");
                }
                TickBatch t = tick;
                long seat = f.channel() & 0xFFFFFFFFL;
                messages(f.payload(), (body, kind) -> {
                    EngineFrames.In m = new EngineFrames.In(body);
                    switch (kind) {
                        case HostedFamily.SEAT -> {
                            if (m.u32() != t.tick) {
                                throw malformed("a SEAT of another tick");
                            }
                            int flags = m.u8();
                            int index = m.u16();
                            int x = m.u16();
                            int y = m.u16();
                            byte[] records = m.bytes(m.left());
                            t.seats.u32(seat).u8(flags).u16(index).u16(x).u16(y).u32(records.length).bytes(records, 0, records.length);
                            if (++t.nseats > 0xFFFF) {
                                throw malformed("a tick's seats past 65535");
                            }
                        }
                        case HostedFamily.CONTROL -> {
                            int k = m.u8();
                            int code = m.u8();
                            end(m);
                            if (k != EngineFrames.CLOSED && k != EngineFrames.WATCH && k != EngineFrames.ASK_VARS) {
                                throw malformed("a CONTROL of kind " + k);
                            }
                            t.control(k, seat, code);
                        }
                        default -> throw malformed("a server's message of type " + kind);
                    }
                });
                return;
            }
            int type = f.type();
            if (type == BotWire.WELCOME) {
                uv(in);
                long caps = uv(in);
                if (caps != EXTENSION) {
                    throw malformed("a WELCOME of capabilities " + caps + ": no trusted extension");
                }
                bytes(in, 0xFFFF);
                int n = (int) uv(in, 0xFFFF, "a WELCOME's worlds");
                int[] worlds = new int[n];
                for (int k = 0; k < n; k++) {
                    worlds[k] = (int) uv(in, 0xFFFF, "a world");
                }
                for (int k = 0; k < 5; k++) {
                    uv(in);
                }
                bytes(in, EngineFrames.MAX_FRAME);
                int protocol = (int) uv(in, 0xFFFF, "the hosted protocol");
                EngineFrames.Out o = new EngineFrames.Out(4 + 10 * n);
                o.u16(protocol).u16(n);
                for (int w : worlds) {
                    o.u16(w).u32(uv(in, 0xFFFFFFFFL, "a world's tick")).u32(uv(in, 0xFFFFFFFFL, "a world's join"));
                }
                done(in, "WELCOME");
                out.accept(new EngineFrames.Frame(EngineFrames.WELCOME, o.toByteArray()));
            } else if (type == TICK && tick == null) {
                int world = (int) uv(in, 0xFFFF, "a TICK's world");
                long t = uv(in, 0xFFFFFFFFL, "a TICK's tick");
                done(in, "TICK");
                tick = new TickBatch(world, t);
            } else if (type == BotWire.OPENED && tick != null) {
                long seat = uv(in, 0xFFFFFFFFL, "an OPENED's channel");
                int status = u8(in);
                int code = u8(in);
                uv(in);
                done(in, "OPENED");
                int kind = switch (status) {
                    case BotWire.OK -> EngineFrames.OPENED;
                    case BotWire.REFUSED -> EngineFrames.REFUSED;
                    default -> throw malformed("an OPENED of status " + status);
                };
                tick.control(kind, seat, code);
            } else if (type == BotWire.CLOSED && tick != null) {
                long seat = uv(in, 0xFFFFFFFFL, "a CLOSED's channel");
                u8(in);
                done(in, "CLOSED");
                if (tick.closing != seat) {
                    throw malformed("a CLOSED of channel " + seat + " with no CONTROL before it");
                }
                tick.closing = -1;
            } else if (type == WORLD && tick != null && tick.section == null) {
                if (f.payload().length == 0) {
                    throw malformed("an empty WORLD section");
                }
                tick.section = f.payload();
            } else if (type == BotWire.BATCH && tick != null) {
                TickBatch t = tick;
                tick = null;
                if (t.section == null) {
                    throw malformed("a tick's BATCH before its WORLD");
                }
                EngineFrames.Out o = new EngineFrames.Out(10 + t.seats.size() + t.controls.size() + t.section.length);
                o.u16(t.world).u32(t.tick).u16(t.nseats);
                t.seats.appendTo(o);
                o.u16(t.ncontrols);
                t.controls.appendTo(o);
                o.bytes(t.section, 0, t.section.length);
                out.accept(new EngineFrames.Frame(EngineFrames.TICK, o.toByteArray()));
            } else if (type == BotWire.ERROR) {
                uv(in);
                byte[] why = bytes(in, 0xFFFF);
                EngineFrames.Out o = new EngineFrames.Out(2 + why.length);
                str16(o, why);
                out.accept(new EngineFrames.Frame(EngineFrames.ERROR, o.toByteArray()));
            } else if (tick == null && type == BOTS) {
                out.accept(new EngineFrames.Frame(EngineFrames.BOTS, f.payload()));
            } else if (tick == null && type == JOINED) {
                out.accept(new EngineFrames.Frame(EngineFrames.JOINED, f.payload()));
            } else if (tick == null && type == LEFT) {
                out.accept(new EngineFrames.Frame(EngineFrames.LEFT, f.payload()));
            } else if (tick == null && type == MEMORY_ASK) {
                out.accept(new EngineFrames.Frame(EngineFrames.MEMORY_ASK, f.payload()));
            } else {
                throw malformed("a frame of type " + type + " where the link has none");
            }
        }

        /**
         * The engine's {@code frame} (docs/hosted-engine.md §2, whole, its length first) as the wire's frames: the first the
         * link writes after the preamble.
         */
        public byte[] write(byte[] frame) {
            int kind = frame[4] & 0xFF;
            EngineFrames.In in = new EngineFrames.In(frame, 5, frame.length - 5);
            BotWire.Out o = new BotWire.Out(frame.length + 16);
            if (!started) {
                started = true;
                o.raw(BotWire.PREAMBLE, 0, BotWire.PREAMBLE.length);
            }
            switch (kind) {
                case EngineFrames.HELLO -> {
                    int protocol = in.u16();
                    end(in);
                    frame(o, BotWire.HELLO, new BotWire.Out(32).str(CLIENT).str("").uv(EXTENSION).uv(protocol));
                }
                case EngineFrames.COMMANDS -> {
                    int world = in.u16();
                    long join = in.u32();
                    frame(o, COMMANDS, new BotWire.Out(8).uv(world).uv(join));
                    for (long k = in.u32(); k > 0; k--) {
                        int e = in.u8();
                        long seat = in.u32();
                        byte[] body = in.bytes(in.u16());
                        switch (e) {
                            case EngineFrames.OPEN -> {
                                EngineFrames.In b = new EngineFrames.In(body);
                                byte[] username = b.bytes(b.u16());
                                byte[] token = b.bytes(b.u16());
                                byte[] address = b.bytes(b.u16());
                                int interests = b.u16();
                                end(b);
                                EngineFrames.Out limits = new EngineFrames.Out(6 + token.length + address.length);
                                limits.u16(interests);
                                str16(limits, token);
                                str16(limits, address);
                                frame(o, BotWire.OPEN, new BotWire.Out(32 + username.length).uv(seat).uv(world).uv(HostedFamily.VERSION)
                                    .bytes(username).i64(0).bytes(limits.toByteArray()));
                            }
                            case EngineFrames.CLOSE -> {
                                if (body.length != 0) {
                                    throw malformed("a CLOSE with a body");
                                }
                                frame(o, BotWire.CLOSE, new BotWire.Out(8).uv(seat));
                            }
                            case EngineFrames.COMMAND -> data(o, seat, message(HostedFamily.COMMAND, body));
                            case EngineFrames.INTEREST -> data(o, seat, message(HostedFamily.INTEREST, body));
                            default -> {
                                if (!seatExtension(e)) {
                                    throw malformed("an entry of kind " + e);
                                }
                                data(o, seat, message(e, body));
                            }
                        }
                    }
                    end(in);
                    frame(o, BotWire.BATCH, new BotWire.Out(8).uv(++seq));
                }
                case EngineFrames.MEMORY_ANSWER -> frame(o, MEMORY_ANSWER, body(frame));
                default -> throw malformed("an engine frame of type " + kind);
            }
            return out(o);
        }
    }
}
