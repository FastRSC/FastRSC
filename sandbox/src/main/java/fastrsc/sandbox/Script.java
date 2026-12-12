package fastrsc.sandbox;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * A world's inbound log as a sandbox plays it: the conf and overrides it boots with, then the host's seeds, the
 * connections opened, the clients' bytes and closes, and the ticks, in order. Played, it gives after each tick the
 * world's digest and, for each connection, what the world wrote to it during the tick (its length and FNV-1a hash) and
 * whether it has ended: two plays of one script that agree tick by tick ran the same world.
 */
public final class Script {

    public static final byte SEED = 1;
    public static final byte OPEN = 2;
    public static final byte SEND = 3;
    public static final byte CLOSE = 4;
    public static final byte TICK = 5;

    /** The tick of the dump record that follows the ticks\' when one is asked for. */
    public static final int DUMP = -1;

    private static final byte[] MAGIC = "fastrsc-script-1\n".getBytes(StandardCharsets.US_ASCII);

    /** What a script boots. */
    public record Boot(String conf, Map<String, String> overrides) {}

    private Script() {}

    /** A script's writer: its boot first, then its steps. */
    public static final class Writer {
        private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        private final DataOutputStream out = new DataOutputStream(bytes);

        public Writer(String conf, Map<String, String> overrides) throws IOException {
            out.write(MAGIC);
            out.writeUTF(conf);
            out.writeInt(overrides.size());
            for (Map.Entry<String, String> e : overrides.entrySet()) {
                out.writeUTF(e.getKey());
                out.writeUTF(e.getValue());
            }
        }

        public void seed(long seed) throws IOException {
            out.writeByte(SEED);
            out.writeLong(seed);
        }

        public void open() throws IOException {
            out.writeByte(OPEN);
        }

        public void send(int conn, byte[] b, int from, int to) throws IOException {
            out.writeByte(SEND);
            out.writeInt(conn);
            out.writeInt(to - from);
            out.write(b, from, to - from);
        }

        public void close(int conn) throws IOException {
            out.writeByte(CLOSE);
            out.writeInt(conn);
        }

        public void tick() throws IOException {
            out.writeByte(TICK);
        }

        public byte[] bytes() {
            return bytes.toByteArray();
        }
    }

    private static DataInputStream open(byte[] script) throws IOException {
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(script));
        byte[] magic = new byte[MAGIC.length];
        in.readFully(magic);
        if (!java.util.Arrays.equals(magic, MAGIC)) {
            throw new IOException("not a fastrsc sandbox script");
        }
        return in;
    }

    private static Boot boot(DataInputStream in) throws IOException {
        String conf = in.readUTF();
        Map<String, String> overrides = new LinkedHashMap<>();
        for (int n = in.readInt(); n > 0; n--) {
            overrides.put(in.readUTF(), in.readUTF());
        }
        return new Boot(conf, overrides);
    }

    public static Boot boot(byte[] script) throws IOException {
        return boot(open(script));
    }

    /** Plays {@code script}'s steps on {@code sandbox}, booted as the script says: each tick's record, in order. */
    public static byte[] play(Sandbox sandbox, byte[] script) throws IOException, InterruptedException, java.util.concurrent.TimeoutException {
        return play(sandbox, script, -1);
    }

    /**
     * {@link #play(Sandbox, byte[])}, and after tick {@code dumpAt} the world's dump (the digest's entities as JSON) as one
     * more record: tick {@link #DUMP}, then its UTF-8 bytes' length and the bytes.
     */
    public static byte[] play(Sandbox sandbox, byte[] script, int dumpAt) throws IOException, InterruptedException, java.util.concurrent.TimeoutException {
        DataInputStream in = open(script);
        boot(in);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        int ticks = 0;
        byte[] dump = null;
        while (true) {
            int op;
            try {
                op = in.readByte();
            } catch (EOFException e) {
                break;
            }
            switch (op) {
                case SEED -> sandbox.seed(in.readLong());
                case OPEN -> sandbox.connect();
                case SEND -> {
                    int conn = in.readInt();
                    byte[] b = new byte[in.readInt()];
                    in.readFully(b);
                    sandbox.send(conn, b);
                }
                case CLOSE -> sandbox.close(in.readInt());
                case TICK -> {
                    sandbox.tick();
                    out.writeInt(ticks++);
                    byte[] digest = sandbox.digest();
                    out.writeInt(digest.length);
                    out.write(digest);
                    out.writeInt(sandbox.connections());
                    for (int c = 0; c < sandbox.connections(); c++) {
                        byte[] wrote = sandbox.drain(c);
                        out.writeInt(wrote.length);
                        out.writeLong(fnv(wrote));
                        out.writeBoolean(sandbox.closed(c));
                    }
                    if (ticks - 1 == dumpAt) {
                        dump = sandbox.dump().getBytes(java.nio.charset.StandardCharsets.UTF_8);
                    }
                }
                default -> throw new IOException("unknown script step " + op);
            }
        }
        if (dump != null) {
            out.writeInt(DUMP);
            out.writeInt(dump.length);
            out.write(dump);
        }
        return bytes.toByteArray();
    }

    /** FNV-1a, 64 bits. */
    public static long fnv(byte[] b) {
        long h = 0xcbf29ce484222325L;
        for (byte x : b) {
            h = (h ^ (x & 0xFF)) * 0x100000001b3L;
        }
        return h;
    }
}
