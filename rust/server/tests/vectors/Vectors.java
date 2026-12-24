import fastrsc.server.digest.Canon;
import fastrsc.server.digest.Digest;
import fastrsc.server.digest.DumpJson;
import fastrsc.server.digest.Xxh64;
import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;

/**
 * Writes the vectors tests/vectors.rs holds the Rust engine to, from the Java server's own classes: the random streams'
 * values, the digest's hash, canonical bytes, wire form and dump.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/Vectors.java >
 * rust/server/tests/vectors/vectors.txt}
 */
public final class Vectors {
    static final long[] SEEDS = {0, 1, -1, 20260112L, Long.MIN_VALUE, 0x0123456789abcdefL};
    static final String[] PURPOSES = {"npc-roam", "npc-roam-start", "pid-shuffle", "session-id", "plugin-order"};
    static final long[] OWNERS = {0, 1, -1, 3999, 1L << 40, Long.MAX_VALUE};

    public static void main(String[] args) {
        PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        HexFormat hex = HexFormat.of();
        for (long seed : SEEDS) {
            Streams streams = Streams.seeded(seed);
            for (String purpose : PURPOSES) {
                for (long owner : OWNERS) {
                    Stream s = streams.stream(purpose, owner);
                    out.println("rng " + seed + " " + purpose + " " + owner + " " + s.nextInt() + " " + s.nextInt(8) + " "
                            + s.nextInt(1000) + " " + s.nextInt(Integer.MAX_VALUE) + " " + s.nextInt(3 << 29) + " " + s.next(31)
                            + " " + s.next(1) + " " + Long.toHexString(Double.doubleToLongBits(s.nextDouble())) + " "
                            + s.nextBoolean() + " " + s.nextInt() + " " + s.counter());
                }
            }
            Stream once = streams.once("session-id", 7);
            out.println("once " + seed + " " + once.nextInt(Integer.MAX_VALUE) + " " + once.nextInt(Integer.MAX_VALUE));
            out.println("drawn " + seed + " " + rows(streams.drawn(true)));
            // A stream drawn again after the rows were taken is listed again, alone.
            streams.stream("pid-shuffle", 1).nextInt();
            out.println("drawn " + seed + " " + rows(streams.drawn(false)) + " draws " + streams.draws());
            streams.seed(seed ^ 0x5555);
            Stream after = streams.stream("npc-roam", 0);
            out.println("reseeded " + seed + " " + after.nextInt() + " " + after.nextInt(640) + " generation " + streams.generation()
                    + " " + rows(streams.drawn(true)));
        }
        for (long seed : new long[] {0, 9, 11, -1, 0x9E3779B97F4A7C15L}) {
            for (int len = 0; len <= 100; len++) {
                out.println("xxh64 " + seed + " " + len + " " + Long.toHexString(Xxh64.hash(pattern(len), 0, len, seed)));
            }
        }
        long[] varints = {0, 1, -1, 63, 64, 127, 128, 300, -300, 1L << 31, -(1L << 31), Long.MAX_VALUE, Long.MIN_VALUE};
        Canon canon = new Canon();
        for (long v : varints) {
            canon.reset().writeVarint(v);
            out.println("varint " + v + " " + hex.formatHex(canon.bytes()));
        }
        canon.reset();
        entity(canon);
        out.println("canon " + hex.formatHex(canon.bytes()) + " " + Long.toHexString(canon.hash(9)));
        DumpJson json = new DumpJson();
        json.item();
        json.object("o");
        json.array("entities");
        json.item();
        entity(json);
        json.close();
        json.close();
        json.hex("sum", 0xabcL);
        json.hex("top", -1L);
        json.close();
        json.close();
        out.println("json " + json);
        List<Streams.Row> none = List.of();
        long[] hashes = new long[Digest.CATEGORIES];
        out.println("encode " + hex.formatHex(Digest.encode(0, 0, hashes, none)));
        for (int i = 0; i < hashes.length; i++) {
            hashes[i] = 0x0102030405060708L * (i + 1) ^ -i;
        }
        List<Streams.Row> some = new ArrayList<>();
        some.add(new Streams.Row("npc-roam", 0, 1));
        some.add(new Streams.Row("npc-roam", 5, 300));
        some.add(new Streams.Row("npc-roam", 3999, 2));
        some.add(new Streams.Row("npc-roam-start", -4, 1L << 40));
        some.add(new Streams.Row("pid-shuffle", 0, 1249));
        some.add(new Streams.Row("session-id", 7, 1));
        some.add(new Streams.Row("session-id", 3, 1));
        out.println("encode " + hex.formatHex(Digest.encode(123456, 1_750_000_000_000L, hashes, some)));
        out.println("encode " + hex.formatHex(Digest.encode(1L << 40, -5, hashes, some.subList(3, 4))));
        out.flush();
    }

    /** One entity with every kind of field. */
    static void entity(fastrsc.server.digest.Fields o) {
        o.num("key", 4000);
        o.num("negative", -7);
        o.bool("yes", true);
        o.bool("no", false);
        o.str("name", "a \"quoted\" \\ name\n\t\u0001\u007f\u0085\u2028\u2029 h\u00e9llo \u20ac \ud83d\ude00");
        o.str("empty", "");
        o.optStr("some", "x");
        o.optStr("none", null);
        o.list("items", 2);
        o.item();
        o.num("id", 10);
        o.num("amount", 1L << 33);
        o.close();
        o.item();
        o.num("id", 11);
        o.num("amount", 0);
        o.close();
        o.close();
        o.list("order", 3);
        o.num(null, 3);
        o.num(null, 1);
        o.num(null, 2);
        o.close();
        o.list("nothing", 0);
        o.close();
    }

    static byte[] pattern(int len) {
        byte[] b = new byte[len];
        for (int i = 0; i < len; i++) {
            b[i] = (byte) (i * 31 + 7);
        }
        return b;
    }

    static String rows(List<Streams.Row> rows) {
        StringBuilder b = new StringBuilder("[");
        for (Streams.Row r : rows) {
            b.append(r.purpose()).append(':').append(r.owner()).append(':').append(r.counter()).append(',');
        }
        return b.append(']').toString();
    }
}
