package fastrsc.harness;

import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.Rec.FenceKind;
import fastrsc.harness.rrec.RrecWriter;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Record sequences shaped like a recorder's, for format and comparator tests. The bytes are framed as
 * the custom protocol frames them; their payloads are arbitrary.
 */
public final class Leases {

    public final List<Rec> records = new ArrayList<>();
    private final Map<Integer, Long> out = new HashMap<>();
    private final Map<Integer, Long> fenced = new HashMap<>();

    public static final String META = """
            {"format":2,"conf":{"base":"test.conf"},"serverName":"embedded1","bootSeed":7,"clockOrigin":0,\
            "settings":{"lockstep":"true"},\
            "lease":{"test":"LeasesTest#one","world":"uranium","seed":"7"}}""";

    public Leases meta() {
        records.add(new Rec.Meta(META));
        return this;
    }

    public Leases init() {
        long[] hashes = new long[16];
        for (int i = 0; i < 16; i++) {
            hashes[i] = 1000 + i;
        }
        records.add(new Rec.Init(new DigestFrame(-1, 0, 0xFFFF, hashes, DigestFrame.Rows.NONE)));
        return this;
    }

    public Leases add(Rec r) {
        records.add(r);
        return this;
    }

    public Leases out(int conn, byte[] bytes) {
        records.add(new Rec.Out(conn, bytes));
        out.merge(conn, (long) bytes.length, Long::sum);
        return this;
    }

    /** A fence on {@code conn}, when its offset moved since the last one. */
    public Leases fence(int conn, long tick, FenceKind kind) {
        long now = out.getOrDefault(conn, 0L);
        Long last = fenced.get(conn);
        if (last == null ? now > 0 : now != last) {
            records.add(new Rec.OutFence(conn, tick, kind, now));
            fenced.put(conn, now);
        }
        return this;
    }

    public Leases tickStart(long tick, int... conns) {
        records.add(new Rec.TickStart(tick));
        for (int c : conns) {
            fence(c, tick, FenceKind.PRE);
        }
        return this;
    }

    /** Ends {@code tick} with a digest whose one changed hash is {@code players.pos}'s, = {@code pos}. */
    public Leases tickEnd(long tick, long pos, List<DigestFrame.RngRow> rng, int... conns) {
        for (int c : conns) {
            fence(c, tick, FenceKind.END);
        }
        records.add(new Rec.TickEnd(new DigestFrame(tick, 1000 + tick * 640, 1, new long[] {pos}, new DigestFrame.Rows(rng))));
        return this;
    }

    public Path write(Path file, RrecWriter.Options options) throws IOException {
        RrecWriter w = new RrecWriter(file, 0, options);
        long last = Rec.NO_TICK;
        for (Rec r : records) {
            if (r instanceof Rec.TickEnd t) {
                last = t.tick();
            }
            w.write(r);
        }
        w.finish("lease-end", last, "{\"outcome\":\"passed\"}");
        return file;
    }

    /** A custom-protocol frame: u16 length of the whole frame, the opcode, the payload. */
    public static byte[] frame(int opcode, int... payload) {
        byte[] b = new byte[3 + payload.length];
        b[0] = (byte) (b.length >>> 8);
        b[1] = (byte) b.length;
        b[2] = (byte) opcode;
        for (int i = 0; i < payload.length; i++) {
            b[3 + i] = (byte) payload[i];
        }
        return b;
    }

    /** A client frame: u16 length of the opcode and payload, then those. */
    public static byte[] inFrame(int opcode, int... payload) {
        byte[] b = new byte[3 + payload.length];
        b[0] = (byte) ((1 + payload.length) >>> 8);
        b[1] = (byte) (1 + payload.length);
        b[2] = (byte) opcode;
        for (int i = 0; i < payload.length; i++) {
            b[3 + i] = (byte) payload[i];
        }
        return b;
    }

    /**
     * A protocol-235 frame as RSCProtocolEncoderMain.java:47-97 at 273e630b6 writes it: a one-byte length
     * below 160 (the payload's last byte before the opcode), else two; {@code code} codes the opcode.
     */
    public static byte[] authenticFrame(java.util.function.IntUnaryOperator code, int opcode, int... payload) {
        int length = payload.length + 1;
        byte[] b;
        if (length >= 160) {
            b = new byte[length + 2];
            b[0] = (byte) (length / 256 + 160);
            b[1] = (byte) length;
            b[2] = (byte) code.applyAsInt(opcode);
            for (int i = 0; i < payload.length; i++) {
                b[3 + i] = (byte) payload[i];
            }
        } else if (length == 1) {
            b = new byte[] {1, (byte) code.applyAsInt(opcode)};
        } else {
            b = new byte[length + 1];
            b[0] = (byte) length;
            b[1] = (byte) payload[payload.length - 1];
            b[2] = (byte) code.applyAsInt(opcode);
            for (int i = 0; i < payload.length - 1; i++) {
                b[3 + i] = (byte) payload[i];
            }
        }
        return b;
    }

    public static final int[] KEYS = {0x01234567, 0x89abcdef, 0xdeadbeef, 0x0badf00d};

    /**
     * {@link #oneClient} for a protocol-235 client with {@link #KEYS}: no config block, a login framed
     * plain, then every frame both ways coded with its direction's ISAAC stream. Tick k's update frame
     * (234) carries {@code update}'s payload.
     */
    public static Leases oneAuthenticClient(int ticks, java.util.function.LongFunction<int[]> update, java.util.function.LongPredicate ended) {
        fastrsc.harness.wire.Isaac out = new fastrsc.harness.wire.Isaac(KEYS);
        fastrsc.harness.wire.Isaac in = new fastrsc.harness.wire.Isaac(KEYS);
        Leases l = new Leases().meta().init();
        l.add(new Rec.ConnOpen(0, 50000, 0, false));
        l.add(new Rec.Admit(0, 0));
        l.add(new Rec.SessionId(0, 0x01020304, 4));
        l.out(0, new byte[] {1, 2, 3, 4});
        byte[] login = authenticFrame(op -> op, 0, 0, 0, 0, 0, 235, 9, 9, 'b', 'o', 't');
        l.add(new Rec.In(0, 4, login));
        l.tickStart(0, 0);
        l.add(new Rec.Deliver(0, 0, login.length));
        l.tickEnd(0, 500, List.of(new DigestFrame.RngRow("global", 0, 3)), 0);
        l.add(new Rec.Login(0, "bot", 235, 0, KEYS.clone()));
        l.out(0, new byte[] {0});
        long delivered = login.length;
        for (long k = 1; k <= ticks; k++) {
            if (k >= 2) {
                byte[] walk = authenticFrame(in::encode, 187, 0, (int) k, 0, 0);
                l.add(new Rec.In(0, l.out.get(0), walk));
                delivered += walk.length;
            }
            l.tickStart(k, 0);
            l.add(new Rec.Deliver(0, k, delivered));
            if (k == 1) {
                l.add(new Rec.Join(0, 1, 1));
            }
            l.out(0, concat(authenticFrame(out::encode, 79, (int) k), authenticFrame(out::encode, 234, update.apply(k)),
                    ended.test(k) ? authenticFrame(out::encode, 248) : new byte[0]));
            l.tickEnd(k, 500 + k, List.of(new DigestFrame.RngRow("global", 0, 3 + k)), 0);
        }
        return l;
    }

    public static byte[] concat(byte[]... parts) {
        int n = 0;
        for (byte[] p : parts) {
            n += p.length;
        }
        byte[] out = new byte[n];
        int at = 0;
        for (byte[] p : parts) {
            System.arraycopy(p, 0, out, at, p.length);
            at += p.length;
        }
        return out;
    }

    /**
     * One connection through a login and {@code ticks} bundles: session ID and config before tick 0,
     * the login response and the first bundle at tick 1, a bundle every tick after. {@code bundle}
     * gives tick k's frames before its 248.
     */
    public static Leases oneClient(int ticks, java.util.function.LongFunction<byte[]> bundle) {
        return oneClient(ticks, bundle, k -> true);
    }

    /** {@link #oneClient}, with the 248 left off the bundles of the ticks {@code ended} rejects. */
    public static Leases oneClient(int ticks, java.util.function.LongFunction<byte[]> bundle, java.util.function.LongPredicate ended) {
        Leases l = new Leases().meta().init();
        l.add(new Rec.ConnOpen(0, 50000, 0, false));
        l.add(new Rec.Admit(0, 0));
        l.add(new Rec.SessionId(0, 0x01020304, 4));
        l.out(0, new byte[] {1, 2, 3, 4});
        byte[] configRequest = inFrame(19);
        l.add(new Rec.In(0, 4, configRequest));
        l.out(0, frame(19, 9, 9, 9));
        byte[] login = inFrame(0, 'b', 'o', 't', 10);
        l.add(new Rec.In(0, 10, login));
        l.tickStart(0, 0);
        l.add(new Rec.Deliver(0, 0, configRequest.length));
        l.tickEnd(0, 500, List.of(new DigestFrame.RngRow("global", 0, 3)), 0);
        l.add(new Rec.Login(0, "bot", 10010, 0, null));
        l.out(0, new byte[] {0});
        long in = configRequest.length + login.length;
        for (long k = 1; k <= ticks; k++) {
            if (k >= 2) {
                byte[] walk = inFrame(187, (int) k, 0, 0);
                l.add(new Rec.In(0, l.out.get(0), walk));
                in += walk.length;
            }
            l.tickStart(k, 0);
            l.add(new Rec.Deliver(0, k, in));
            if (k == 1) {
                l.add(new Rec.Join(0, 1, 1));
            }
            l.out(0, concat(frame(79, (int) k), bundle.apply(k), ended.test(k) ? frame(248) : new byte[0]));
            l.tickEnd(k, 500 + k, List.of(new DigestFrame.RngRow("global", 0, 3 + k)), 0);
        }
        return l;
    }
}
