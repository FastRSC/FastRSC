import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.AbstractMap;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.LinkedList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Random;
import java.util.Set;
import java.util.SplittableRandom;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Writes the vectors fastrsc-java's tests read, from this JDK's own classes:
 * {@code java Vectors.java <outdir>}. Every case is drawn from fixed seeds, so a run on the same JDK
 * writes the same files. Lines are tab-separated fields; text is ASCII, every other UTF-16 unit
 * written as a backslash, u and four hex digits. {@code java Vectors.java --tables <file>} writes the
 * crate's {@code src/tables.rs}: this JDK's character data.
 */
public final class Vectors {

    private static Path dir;

    public static void main(String[] args) throws IOException {
        Locale.setDefault(Locale.ROOT);
        if (args[0].equals("--tables")) {
            Files.writeString(Path.of(args[1]), tables(), StandardCharsets.US_ASCII);
            return;
        }
        dir = Path.of(args[0]);
        Files.createDirectories(dir);
        random();
        splittable();
        hashes();
        maps();
        concurrentMaps();
        numbers();
        strings();
        decimals();
        formats();
        text();
        utf8();
        regex();
    }

    // ---- output

    private static final class Out implements AutoCloseable {
        private final PrintWriter w;

        Out(String name) throws IOException {
            w = new PrintWriter(Files.newBufferedWriter(dir.resolve(name), StandardCharsets.US_ASCII));
        }

        void line(Object... fields) {
            StringBuilder sb = new StringBuilder();
            for (int i = 0; i < fields.length; i++) {
                if (i > 0) {
                    sb.append('\t');
                }
                sb.append(fields[i]);
            }
            w.print(sb);
            w.print('\n');
        }

        @Override
        public void close() {
            w.close();
        }
    }

    static String esc(String s) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c > 0x20 && c < 0x7F && c != '\\' && c != '|') {
                sb.append(c);
            } else {
                sb.append(String.format("\\u%04x", (int) c));
            }
        }
        return sb.toString();
    }

    static String join(int[] a) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < a.length; i++) {
            if (i > 0) {
                sb.append(',');
            }
            sb.append(a[i]);
        }
        return sb.toString();
    }

    // ---- java.util.Random

    abstract static class Src extends Random {
        long calls;

        Src(long seed) {
            super(seed);
        }

        final int bits(int b) {
            return next(b);
        }
    }

    static final class Lcg extends Src {
        Lcg(long seed) {
            super(seed);
        }

        @Override
        protected int next(int bits) {
            calls++;
            return super.next(bits);
        }
    }

    /** A source that is not the LCG: only {@code next(bits)} is overridden, as the server's streams do. */
    static final class Mix extends Src {
        private long state;

        Mix(long seed) {
            super(0);
            state = seed;
        }

        @Override
        protected int next(int bits) {
            calls++;
            state += 0x9E3779B97F4A7C15L;
            long z = state;
            z = (z ^ (z >>> 30)) * 0xBF58476D1CE4E5B9L;
            z = (z ^ (z >>> 27)) * 0x94D049BB133111EBL;
            z ^= z >>> 31;
            return (int) (z >>> (64 - bits));
        }
    }

    static Src src(String kind, long seed) {
        return kind.equals("lcg") ? new Lcg(seed) : new Mix(seed);
    }

    private static void random() throws IOException {
        long[] seeds = {0, 1, -1, 42, 0x5DEECE66DL, Long.MIN_VALUE, Long.MAX_VALUE, 0x123456789ABCDEFL, 20261218};
        int[] bounds = {1, 2, 3, 4, 5, 6, 7, 8, 10, 16, 17, 31, 32, 33, 100, 255, 256, 257, 1000, 1024, 65535, 65536, 65537,
                1 << 20, (1 << 24) + 1, 1 << 29, (1 << 29) + 1, 1 << 30, (1 << 30) - 1, (1 << 30) + 1, 0x55555555, 0x60000000,
                0x7FFFFFF0, Integer.MAX_VALUE - 1, Integer.MAX_VALUE};
        int[][] ranges = {{0, 1}, {0, 10}, {-5, 5}, {5, 21}, {-100, -36}, {Integer.MIN_VALUE, Integer.MAX_VALUE},
                {Integer.MIN_VALUE, 0}, {-1, Integer.MAX_VALUE}, {-2000000000, 2000000000}, {1, Integer.MAX_VALUE},
                {Integer.MIN_VALUE, Integer.MIN_VALUE + 3}, {7, 8}, {-(1 << 30), 1 << 30}, {100, 1124}};
        try (Out o = new Out("random.txt")) {
            for (String kind : new String[] {"lcg", "mix"}) {
                for (long seed : seeds) {
                    for (int bits = 1; bits <= 32; bits++) {
                        Src r = src(kind, seed);
                        int[] v = new int[6];
                        for (int i = 0; i < v.length; i++) {
                            v[i] = r.bits(bits);
                        }
                        o.line("next", kind, seed, bits, r.calls, join(v));
                    }
                    {
                        Src r = src(kind, seed);
                        int[] v = new int[20];
                        for (int i = 0; i < v.length; i++) {
                            v[i] = r.nextInt();
                        }
                        o.line("int", kind, seed, "-", r.calls, join(v));
                    }
                    for (int bound : bounds) {
                        Src r = src(kind, seed);
                        int[] v = new int[24];
                        for (int i = 0; i < v.length; i++) {
                            v[i] = r.nextInt(bound);
                        }
                        o.line("bound", kind, seed, bound, r.calls, join(v));
                    }
                    for (int[] range : ranges) {
                        Src r = src(kind, seed);
                        int[] v = new int[16];
                        for (int i = 0; i < v.length; i++) {
                            v[i] = r.nextInt(range[0], range[1]);
                        }
                        o.line("range", kind, seed, range[0] + "," + range[1], r.calls, join(v));
                    }
                    {
                        Src r = src(kind, seed);
                        StringBuilder sb = new StringBuilder();
                        for (int i = 0; i < 12; i++) {
                            sb.append(i > 0 ? "," : "").append(r.nextLong());
                        }
                        o.line("long", kind, seed, "-", r.calls, sb);
                    }
                    {
                        Src r = src(kind, seed);
                        StringBuilder sb = new StringBuilder();
                        for (int i = 0; i < 64; i++) {
                            sb.append(r.nextBoolean() ? '1' : '0');
                        }
                        o.line("bool", kind, seed, "-", r.calls, sb);
                    }
                    {
                        Src r = src(kind, seed);
                        StringBuilder sb = new StringBuilder();
                        for (int i = 0; i < 12; i++) {
                            sb.append(i > 0 ? "," : "").append(Long.toHexString(Double.doubleToRawLongBits(r.nextDouble())));
                        }
                        o.line("double", kind, seed, "-", r.calls, sb);
                    }
                    {
                        Src r = src(kind, seed);
                        StringBuilder sb = new StringBuilder();
                        for (int i = 0; i < 12; i++) {
                            sb.append(i > 0 ? "," : "").append(Integer.toHexString(Float.floatToRawIntBits(r.nextFloat())));
                        }
                        o.line("float", kind, seed, "-", r.calls, sb);
                    }
                    for (int len = 0; len <= 17; len++) {
                        Src r = src(kind, seed);
                        byte[] b = new byte[len];
                        r.nextBytes(b);
                        r.nextBytes(b);
                        StringBuilder sb = new StringBuilder();
                        for (byte x : b) {
                            sb.append(String.format("%02x", x));
                        }
                        o.line("bytes", kind, seed, len, r.calls, sb);
                    }
                    for (int n : new int[] {0, 1, 2, 3, 4, 5, 6, 7, 10, 52, 100, 500}) {
                        Src r = src(kind, seed);
                        List<Integer> list = new ArrayList<>();
                        for (int i = 0; i < n; i++) {
                            list.add(i);
                        }
                        Collections.shuffle(list, r);
                        long calls = r.calls;
                        Src r2 = src(kind, seed);
                        List<Integer> linked = new LinkedList<>();
                        for (int i = 0; i < n; i++) {
                            linked.add(i);
                        }
                        Collections.shuffle(linked, r2);
                        if (!linked.equals(list) || r2.calls != calls) {
                            throw new IllegalStateException("a LinkedList shuffles differently");
                        }
                        o.line("shuffle", kind, seed, n, calls, join(list.stream().mapToInt(Integer::intValue).toArray()));
                    }
                }
            }
        }
    }

    // ---- hash codes

    record R0() {
    }

    record R1(int a) {
    }

    record R2(String a, long b) {
    }

    record R5(boolean a, double b, float c, char d, Integer e) {
    }

    record R3(short a, byte b, R1 c) {
    }

    private static final String[] ALPHABETS = {
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 _-.",
        " \t\n\u0000\u001f\u0020\u0021ab",
        "\u00e9\u00df\u00c9\u00ff\u00b5\u00a0\u00d7xyZ",
        "\u03a3\u03c3\u03c2\u0391\u03b1 .'\u0301ab",
        "\u0130\u0131iI\u0307\u0149\u01f0\u0390\ufb01\u1f80\u1f88\u1e9e\u01c5\u01c4\u01c6",
        "\u4e2d\u6587\uff21\uff41\u0660\u0669\ud801\udc00\ud801\udc28\ud83d\ude00a",
    };

    static String randomString(Random r, boolean loneSurrogates) {
        String alphabet = ALPHABETS[r.nextInt(ALPHABETS.length)];
        int[] cps = alphabet.codePoints().toArray();
        int len = r.nextInt(5) == 0 ? r.nextInt(40) : r.nextInt(9);
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < len; i++) {
            if (loneSurrogates && r.nextInt(12) == 0) {
                sb.append((char) (0xD800 + r.nextInt(0x800)));
            } else {
                sb.appendCodePoint(cps[r.nextInt(cps.length)]);
            }
        }
        return sb.toString();
    }

    static boolean wellFormed(String s) {
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (Character.isHighSurrogate(c)) {
                if (i + 1 >= s.length() || !Character.isLowSurrogate(s.charAt(i + 1))) {
                    return false;
                }
                i++;
            } else if (Character.isLowSurrogate(c)) {
                return false;
            }
        }
        return true;
    }

    private static final double[] SPECIAL_DOUBLES = {0.0, -0.0, 1.0, -1.0, 0.5, -0.5, 1.5, 2.5, -2.5, 0.1, 0.49999999999999994,
        Double.NaN, Double.longBitsToDouble(0x7ff8000000000001L), Double.longBitsToDouble(0xfff0000000000001L),
        Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, Double.MIN_VALUE, -Double.MIN_VALUE, Double.MAX_VALUE,
        -Double.MAX_VALUE, Double.MIN_NORMAL, 1e23, 9007199254740992.0, 9007199254740993.0, 4503599627370496.5,
        4503599627370497.0, 4503599627370495.5, 9.223372036854776E18, -9.223372036854776E18, 9.223372036854775E18,
        2147483647.5, 2147483647.0, -2147483648.5, 2147483648.0, 1e-3, 9.999999999999999E-4, 1e7, 9999999.999999998,
        123456.789, 1.005, 2.675, 0.125, 0.375, 1e300, 1e-300, 4.9E-324, 2.2250738585072014E-308, 1.0E-5};

    private static final float[] SPECIAL_FLOATS = {0f, -0f, 1f, -1f, 0.5f, -0.5f, 1.5f, 2.5f, -2.5f, 0.1f, 0.49999997f, Float.NaN,
        Float.intBitsToFloat(0x7fc00001), Float.intBitsToFloat(0xff800001), Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY,
        Float.MIN_VALUE, -Float.MIN_VALUE, Float.MAX_VALUE, Float.MIN_NORMAL, 8388608f, 8388609f, 8388607.5f, 16777216f,
        2.14748365E9f, -2.14748365E9f, 9.223372E18f, 1e-3f, 1e7f, 9999999f, 1.0E10f, 3.4E-38f, 1.17549435E-38f};

    /** {@code SplittableRandom}'s draws, each kind from a fresh generator of the seed, as one line of values. */
    private static void splittable() throws IOException {
        long[] seeds = {0, 1, -1, 42, 7, 1_000_003L, Long.MIN_VALUE, Long.MAX_VALUE, 0x123456789ABCDEFL, 20261218};
        int[] bounds = {1, 2, 3, 4, 5, 6, 7, 10, 14, 16, 17, 100, 1000, 1290, 65537, 1 << 30, (1 << 30) + 1, Integer.MAX_VALUE};
        int[][] ranges = {{0, 1}, {1, 45}, {-5, 6}, {0, 400}, {40, 161}, {3, 8}, {5000, 60000}, {Integer.MIN_VALUE, Integer.MAX_VALUE},
                {-1, Integer.MAX_VALUE}, {-(1 << 30), 1 << 30}};
        long[][] longRanges = {{0, 1L << 40}, {0, 1}, {-5, 6}, {Long.MIN_VALUE, Long.MAX_VALUE}, {-1, Long.MAX_VALUE}, {0, 3}};
        try (Out o = new Out("splittable.txt")) {
            for (long seed : seeds) {
                SplittableRandom r = new SplittableRandom(seed);
                int[] v = new int[16];
                for (int i = 0; i < v.length; i++) {
                    v[i] = r.nextInt();
                }
                o.line("int", seed, "-", join(v));
                r = new SplittableRandom(seed);
                StringBuilder l = new StringBuilder();
                for (int i = 0; i < 16; i++) {
                    l.append(i == 0 ? "" : ",").append(r.nextLong());
                }
                o.line("long", seed, "-", l);
                for (int bound : bounds) {
                    r = new SplittableRandom(seed);
                    for (int i = 0; i < v.length; i++) {
                        v[i] = r.nextInt(bound);
                    }
                    o.line("bound", seed, bound, join(v));
                }
                for (int[] range : ranges) {
                    r = new SplittableRandom(seed);
                    for (int i = 0; i < v.length; i++) {
                        v[i] = r.nextInt(range[0], range[1]);
                    }
                    o.line("range", seed, range[0] + "," + range[1], join(v));
                }
                for (long[] range : longRanges) {
                    r = new SplittableRandom(seed);
                    l = new StringBuilder();
                    for (int i = 0; i < 16; i++) {
                        l.append(i == 0 ? "" : ",").append(r.nextLong(range[0], range[1]));
                    }
                    o.line("longrange", seed, range[0] + "," + range[1], l);
                }
                r = new SplittableRandom(seed);
                l = new StringBuilder();
                for (int i = 0; i < 16; i++) {
                    l.append(i == 0 ? "" : ",").append(Long.toHexString(Double.doubleToRawLongBits(r.nextDouble())));
                }
                o.line("double", seed, "-", l);
                r = new SplittableRandom(seed);
                l = new StringBuilder();
                for (int i = 0; i < 16; i++) {
                    l.append(i == 0 ? "" : ",").append(r.nextBoolean() ? 1 : 0);
                }
                o.line("boolean", seed, "-", l);
            }
        }
    }

    private static void hashes() throws IOException {
        Random r = new Random(1);
        try (Out o = new Out("hash.txt")) {
            for (int i = 0; i < 1500; i++) {
                String s = randomString(r, true);
                o.line("str", esc(s), s.hashCode(), s.length());
            }
            int[] ints = {0, 1, -1, 31, 65536, Integer.MIN_VALUE, Integer.MAX_VALUE};
            for (int i = 0; i < 200; i++) {
                long l = i < 40 ? (long) ints[i % ints.length] << (i % 5 * 8) : r.nextLong();
                o.line("long", l, Long.hashCode(l));
            }
            o.line("bool", 1, Boolean.hashCode(true));
            o.line("bool", 0, Boolean.hashCode(false));
            for (int i = 0; i < 300; i++) {
                double d = i < SPECIAL_DOUBLES.length ? SPECIAL_DOUBLES[i] : Double.longBitsToDouble(r.nextLong());
                o.line("double", Long.toHexString(Double.doubleToRawLongBits(d)), Double.hashCode(d));
            }
            for (int i = 0; i < 300; i++) {
                float f = i < SPECIAL_FLOATS.length ? SPECIAL_FLOATS[i] : Float.intBitsToFloat(r.nextInt());
                o.line("float", Integer.toHexString(Float.floatToRawIntBits(f)), Float.hashCode(f));
            }
            for (int i = 0; i < 40; i++) {
                char c = (char) r.nextInt(65536);
                o.line("char", (int) c, Character.hashCode(c));
                short sh = (short) r.nextInt();
                o.line("short", sh, Short.hashCode(sh));
                byte b = (byte) r.nextInt();
                o.line("byte", b, Byte.hashCode(b));
            }
            for (int i = 0; i < 300; i++) {
                int k = i < 100 ? r.nextInt(64) : r.nextInt();
                int v = i < 100 ? r.nextInt(64) : r.nextInt();
                o.line("entry", k, v, new AbstractMap.SimpleEntry<>(k, v).hashCode(), Map.entry(k, v).hashCode());
            }
            for (int i = 0; i < 300; i++) {
                int[] a = new int[r.nextInt(9)];
                Integer[] boxed = new Integer[a.length];
                for (int j = 0; j < a.length; j++) {
                    a[j] = r.nextInt(3) == 0 ? r.nextInt(100) : r.nextInt();
                    boxed[j] = a[j];
                }
                int h = Arrays.hashCode(a);
                if (h != Arrays.asList(boxed).hashCode() || h != Objects.hash((Object[]) boxed) || h != List.of(boxed).hashCode()) {
                    throw new IllegalStateException("the list hashes differ");
                }
                o.line("list", join(a), h);
                o.line("set", join(a), new HashSet<>(Arrays.asList(boxed)).hashCode());
            }
            for (int i = 0; i < 200; i++) {
                UUID u = new UUID(r.nextLong(), r.nextLong());
                o.line("uuid", u.getMostSignificantBits(), u.getLeastSignificantBits(), u.hashCode(), u);
            }
            o.line("record", "", new R0().hashCode());
            for (int i = 0; i < 100; i++) {
                int a = r.nextInt();
                o.line("record", a, new R1(a).hashCode());
                String s = randomString(r, false);
                long l = r.nextLong();
                o.line("record", s.hashCode() + "," + Long.hashCode(l), new R2(s, l).hashCode());
                boolean b = r.nextBoolean();
                double d = i < SPECIAL_DOUBLES.length ? SPECIAL_DOUBLES[i] : Double.longBitsToDouble(r.nextLong());
                float f = i < SPECIAL_FLOATS.length ? SPECIAL_FLOATS[i] : Float.intBitsToFloat(r.nextInt());
                char c = (char) r.nextInt(65536);
                Integer e = r.nextInt(4) == 0 ? null : r.nextInt();
                o.line("record", Boolean.hashCode(b) + "," + Double.hashCode(d) + "," + Float.hashCode(f) + "," + Character.hashCode(c)
                        + "," + Objects.hashCode(e), new R5(b, d, f, c, e).hashCode());
                short sh = (short) r.nextInt();
                byte by = (byte) r.nextInt();
                o.line("record", Short.hashCode(sh) + "," + Byte.hashCode(by) + "," + new R1(a).hashCode(),
                        new R3(sh, by, new R1(a)).hashCode());
            }
        }
    }

    // ---- hash maps

    /** A key that is not Comparable: a tree bin orders it by its hash alone. */
    static final class K {
        final int id;
        final int hash;

        K(int id, int hash) {
            this.id = id;
            this.hash = hash;
        }

        @Override
        public int hashCode() {
            return hash;
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof K k && k.id == id;
        }
    }

    /** A Comparable key: a tree bin orders equal hashes by {@code compareTo}. */
    static final class CK implements Comparable<CK> {
        final int id;
        final int hash;

        CK(int id, int hash) {
            this.id = id;
            this.hash = hash;
        }

        @Override
        public int hashCode() {
            return hash;
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof CK k && k.id == id;
        }

        @Override
        public int compareTo(CK o) {
            return Integer.compare(id, o.id);
        }
    }

    static int idOf(Object key) {
        return key instanceof K k ? k.id : ((CK) key).id;
    }

    /** The keys of one case: ids in a shuffled order, each with its hash. */
    static final class Pool {
        final boolean comparable;
        final int[] ids;
        final int[] hashes;

        Pool(Random r, int size, int profile, boolean comparable) {
            this.comparable = comparable;
            ids = new int[size];
            hashes = new int[size];
            List<Integer> order = new ArrayList<>();
            for (int i = 0; i < size; i++) {
                order.add(i);
            }
            Collections.shuffle(order, r);
            int step = 1 << (4 + r.nextInt(6));
            int base = r.nextInt(64);
            int few = 1 + r.nextInt(4);
            Set<Integer> used = new HashSet<>();
            for (int i = 0; i < size; i++) {
                ids[i] = order.get(i);
                int h;
                do {
                    h = switch (profile) {
                        case 0 -> r.nextInt();
                        case 1 -> r.nextInt(size * 2 + 1);
                        // one bin until the table outgrows the step
                        case 2 -> base + step * r.nextInt(size * 4);
                        // differ in the high half only: equal after the spread's fold unless the xor lands low
                        case 3 -> (r.nextInt(1 << 15) << 16) | base;
                        // negative and positive, one low pattern
                        case 4 -> (r.nextInt() & ~1023) | base;
                        // equal hashes, a few values (Comparable keys only)
                        case 5 -> base + step * r.nextInt(few);
                        // one hash for every key (Comparable keys only)
                        default -> base * 0x01010101;
                    };
                } while (!comparable && !used.add(h));
                hashes[i] = h;
            }
        }

        Object key(int i) {
            return comparable ? new CK(ids[i], hashes[i]) : new K(ids[i], hashes[i]);
        }

        String token(int i) {
            return ids[i] + ":" + hashes[i];
        }
    }

    interface Driver {
        void put(Object k, int v);

        void putIfAbsent(Object k, int v);

        void computeIfAbsent(Object k, int v);

        void merge(Object k, int v);

        void remove(Object k);

        void get(Object k);

        void clear();

        void removeIf(int m, int rem);

        void putAll(List<Object> keys, int v);

        String snapshot();
    }

    static final class MapDriver implements Driver {
        final Map<Object, Integer> map;

        MapDriver(Map<Object, Integer> map) {
            this.map = map;
        }

        @Override
        public void put(Object k, int v) {
            map.put(k, v);
        }

        @Override
        public void putIfAbsent(Object k, int v) {
            map.putIfAbsent(k, v);
        }

        @Override
        public void computeIfAbsent(Object k, int v) {
            map.computeIfAbsent(k, x -> v);
        }

        @Override
        public void merge(Object k, int v) {
            map.merge(k, v, Integer::sum);
        }

        @Override
        public void remove(Object k) {
            map.remove(k);
        }

        @Override
        public void get(Object k) {
            map.get(k);
        }

        @Override
        public void clear() {
            map.clear();
        }

        @Override
        public void removeIf(int m, int rem) {
            for (Iterator<Map.Entry<Object, Integer>> it = map.entrySet().iterator(); it.hasNext();) {
                if (idOf(it.next().getKey()) % m == rem) {
                    it.remove();
                }
            }
        }

        @Override
        public void putAll(List<Object> keys, int v) {
            Map<Object, Integer> from = new LinkedHashMap<>();
            for (Object k : keys) {
                from.put(k, v);
            }
            map.putAll(from);
        }

        @Override
        public String snapshot() {
            StringBuilder sb = new StringBuilder();
            for (Map.Entry<Object, Integer> e : map.entrySet()) {
                sb.append(sb.length() > 0 ? "," : "").append(idOf(e.getKey())).append('=').append(e.getValue());
            }
            String keys = "";
            for (Object k : map.keySet()) {
                keys += (keys.isEmpty() ? "" : ",") + idOf(k);
            }
            StringBuilder viaKeys = new StringBuilder();
            for (String k : keys.isEmpty() ? new String[0] : keys.split(",")) {
                viaKeys.append(viaKeys.length() > 0 ? "," : "").append(k);
            }
            if (!sb.toString().replaceAll("=-?[0-9]+", "").equals(viaKeys.toString())) {
                throw new IllegalStateException("keySet and entrySet disagree");
            }
            return sb.toString();
        }
    }

    static final class SetDriver implements Driver {
        final Set<Object> set;

        SetDriver(Set<Object> set) {
            this.set = set;
        }

        @Override
        public void put(Object k, int v) {
            set.add(k);
        }

        @Override
        public void putIfAbsent(Object k, int v) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void computeIfAbsent(Object k, int v) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void merge(Object k, int v) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void remove(Object k) {
            set.remove(k);
        }

        @Override
        public void get(Object k) {
            set.contains(k);
        }

        @Override
        public void clear() {
            set.clear();
        }

        @Override
        public void removeIf(int m, int rem) {
            set.removeIf(k -> idOf(k) % m == rem);
        }

        @Override
        public void putAll(List<Object> keys, int v) {
            set.addAll(keys);
        }

        @Override
        public String snapshot() {
            StringBuilder sb = new StringBuilder();
            for (Object k : set) {
                sb.append(sb.length() > 0 ? "," : "").append(idOf(k));
            }
            return sb.toString();
        }
    }

    /**
     * One case: a pool, a script of operations over it, and the iteration order at each {@code ?}.
     * Operations: p put, a putIfAbsent, c computeIfAbsent, m merge (sum), r remove, g get, x clear,
     * i removeIf(id % m == rem) through the iterator, P putAll (addAll) of the listed keys, each
     * {@code id:hash}; a value is the index of the operation that wrote it.
     */
    static void script(Out o, Random r, String kind, String ctor, Driver d, Pool pool, int ops, String allowed, int shape) {
        StringBuilder script = new StringBuilder();
        StringBuilder expect = new StringBuilder();
        int n = pool.ids.length;
        int grown = 0;
        for (int op = 0; op < ops; op++) {
            if (op > 0) {
                script.append(' ');
            }
            char c;
            int roll = r.nextInt(100);
            // shape 0 grows, 1 grows then shrinks, 2 churns
            boolean shrinking = shape == 1 && op > ops * 3 / 5;
            if (shrinking) {
                c = roll < 80 ? 'r' : roll < 85 ? 'i' : roll < 95 ? 'p' : '?';
            } else if (shape == 3) {
                // trees worn down through the iterator and by remove, and grown again
                c = roll < 35 ? 'p' : roll < 43 ? 'c' : roll < 50 ? 'm' : roll < 70 ? 'r' : roll < 90 ? 'i' : '?';
            } else if (shape == 5) {
                // trees worn down to a node or two through the iterator, which leaves them trees, and grown again
                c = roll < 55 ? 'p' : roll < 62 ? 'm' : roll < 94 ? 'i' : '?';
            } else if (shape == 4) {
                // growth by the compute methods alone
                c = roll < 50 ? 'c' : roll < 85 ? 'm' : roll < 90 ? 'r' : '?';
            } else if (shape == 2) {
                c = roll < 35 ? 'p' : roll < 45 ? 'a' : roll < 55 ? 'c' : roll < 62 ? 'm' : roll < 85 ? 'r' : roll < 90 ? 'g'
                        : roll < 93 ? 'i' : roll < 94 ? 'x' : roll < 97 ? 'P' : '?';
            } else {
                c = roll < 55 ? 'p' : roll < 65 ? 'a' : roll < 78 ? 'c' : roll < 86 ? 'm' : roll < 90 ? 'r' : roll < 94 ? 'g'
                        : roll < 97 ? 'P' : '?';
            }
            if (allowed.indexOf(c) < 0 || (c == '?' && shape < 3 && r.nextBoolean())) {
                c = 'p';
            }
            // a growing script walks the pool so that every key is met; the others pick at random
            int i = (shape != 2 && shape != 3 && shape != 5 && !shrinking && c != 'r' && c != 'g' && grown < n) ? grown++ : r.nextInt(n);
            switch (c) {
                case 'p' -> d.put(pool.key(i), op);
                case 'a' -> d.putIfAbsent(pool.key(i), op);
                case 'c' -> d.computeIfAbsent(pool.key(i), op);
                case 'm' -> d.merge(pool.key(i), op);
                case 'r' -> d.remove(pool.key(i));
                case 'g' -> d.get(pool.key(i));
                case 'x' -> d.clear();
                default -> {
                }
            }
            if (c == 'x') {
                script.append('x');
            } else if (c == '?') {
                script.append('?');
                expect.append(d.snapshot()).append(';');
            } else if (c == 'i') {
                int m = shape == 3 ? 3 + r.nextInt(6) : shape == 5 ? 2 + r.nextInt(2) : 2 + r.nextInt(4);
                int rem = r.nextInt(m);
                d.removeIf(m, rem);
                script.append('i').append(m).append(',').append(rem);
            } else if (c == 'P') {
                int count = 1 + r.nextInt(Math.max(1, n / 3));
                List<Object> keys = new ArrayList<>();
                script.append('P');
                for (int j = 0; j < count; j++) {
                    int at = r.nextInt(n);
                    keys.add(pool.key(at));
                    script.append(j > 0 ? "/" : "").append(pool.token(at));
                }
                d.putAll(keys, op);
            } else {
                script.append(c).append(pool.token(i));
            }
        }
        expect.append(d.snapshot());
        o.line(kind, ctor, pool.comparable ? "c" : "n", script, expect);
    }

    static final String[] LOAD_FACTORS = {"0.75", "0.5", "1.0", "0.25", "2.0", "0.1", "0.9"};

    private static void maps() throws IOException {
        Random r = new Random(2);
        try (Out o = new Out("maps.txt")) {
            String[] kinds = {"hashmap", "linkedhashmap", "accessmap", "hashset", "linkedhashset"};
            for (int round = 0; round < 430; round++) {
                String kind = round < 215 ? "hashmap" : kinds[r.nextInt(kinds.length)];
                boolean set = kind.endsWith("set");
                boolean comparable = r.nextInt(5) < 2;
                int profile = r.nextInt(comparable ? 7 : 5);
                int size = switch (r.nextInt(6)) {
                    case 0 -> 1 + r.nextInt(8);
                    case 1 -> 8 + r.nextInt(12);
                    case 2 -> 12 + r.nextInt(40);
                    case 3 -> 40 + r.nextInt(60);
                    default -> 20 + r.nextInt(130);
                };
                Pool pool = new Pool(r, size, profile, comparable);
                int ops = size + r.nextInt(size * 2 + 4);
                String ctor;
                int cap = -1;
                float lf = 0.75f;
                int ctorRoll = round < 142 ? round % 71 : -1;
                if (ctorRoll >= 0) {
                    cap = ctorRoll;
                    ctor = Integer.toString(cap);
                } else {
                    switch (r.nextInt(8)) {
                        case 0 -> {
                            cap = r.nextInt(71);
                            ctor = Integer.toString(cap);
                        }
                        case 1 -> {
                            cap = r.nextInt(300);
                            String f = LOAD_FACTORS[r.nextInt(LOAD_FACTORS.length)];
                            lf = Float.parseFloat(f);
                            ctor = cap + "/" + f;
                        }
                        case 2 -> {
                            cap = 3;
                            ctor = "3";
                        }
                        case 3 -> {
                            cap = r.nextInt(200);
                            ctor = "n" + cap;
                        }
                        default -> ctor = "-";
                    }
                }
                Driver d;
                if (ctor.startsWith("n")) {
                    d = switch (kind) {
                        case "hashmap" -> new MapDriver(HashMap.newHashMap(cap));
                        case "linkedhashmap" -> new MapDriver(LinkedHashMap.newLinkedHashMap(cap));
                        case "hashset" -> new SetDriver(HashSet.newHashSet(cap));
                        case "linkedhashset" -> new SetDriver(LinkedHashSet.newLinkedHashSet(cap));
                        default -> null;
                    };
                    if (d == null) {
                        ctor = "-";
                        cap = -1;
                    }
                } else {
                    d = null;
                }
                if (d == null) {
                    if (kind.equals("accessmap") && cap < 0) {
                        cap = 16;
                        ctor = "16/0.75";
                    }
                    if (kind.equals("accessmap") && !ctor.contains("/")) {
                        ctor = cap + "/0.75";
                    }
                    final int c = cap;
                    final float f = lf;
                    d = switch (kind) {
                        case "hashmap" -> new MapDriver(c < 0 ? new HashMap<>() : new HashMap<>(c, f));
                        case "linkedhashmap" -> new MapDriver(c < 0 ? new LinkedHashMap<>() : new LinkedHashMap<>(c, f));
                        case "accessmap" -> new MapDriver(new LinkedHashMap<>(c, f, true));
                        case "hashset" -> new SetDriver(c < 0 ? new HashSet<>() : new HashSet<>(c, f));
                        default -> new SetDriver(c < 0 ? new LinkedHashSet<>() : new LinkedHashSet<>(c, f));
                    };
                }
                script(o, r, kind, ctor, d, pool, ops, set ? "pri?xgP" : "pacmrgxiP?", r.nextInt(3));
            }
            for (int round = 0; round < 90; round++) {
                // keys of few hashes, in tables large enough for tree bins from the start
                Pool pool = new Pool(r, 12 + r.nextInt(50), 5 + r.nextInt(2), true);
                int cap = 64 << r.nextInt(3);
                String kind = round % 3 == 2 ? "linkedhashmap" : "hashmap";
                Map<Object, Integer> map = kind.equals("hashmap") ? new HashMap<>(cap) : new LinkedHashMap<>(cap);
                script(o, r, kind, Integer.toString(cap), new MapDriver(map), pool, 60 + r.nextInt(200), "pcmri?", 3);
            }
            for (int round = 0; round < 60; round++) {
                Pool pool = new Pool(r, 10 + r.nextInt(14), 6, true);
                script(o, r, "hashmap", "64", new MapDriver(new HashMap<>(64)), pool, 80 + r.nextInt(120), "pmi?", 5);
            }
            for (int round = 0; round < 60; round++) {
                Pool pool = new Pool(r, 8 + r.nextInt(120), r.nextInt(5), false);
                script(o, r, "hashmap", "-", new MapDriver(new HashMap<>()), pool, pool.ids.length + r.nextInt(20), "cmr?", 4);
            }
            for (int round = 0; round < 60; round++) {
                // new HashSet<>(collection) and new LinkedHashSet<>(collection): the first operation is the collection
                Pool pool = new Pool(r, 1 + r.nextInt(round < 30 ? 40 : 200), r.nextInt(5), false);
                List<Object> keys = new ArrayList<>();
                StringBuilder script = new StringBuilder("P");
                int count = 1 + r.nextInt(pool.ids.length);
                for (int j = 0; j < count; j++) {
                    int at = r.nextInt(pool.ids.length);
                    keys.add(pool.key(at));
                    script.append(j > 0 ? "/" : "").append(pool.token(at));
                }
                boolean linked = round % 2 == 1;
                Set<Object> set = linked ? new LinkedHashSet<>(keys) : new HashSet<>(keys);
                o.line(linked ? "linkedhashset" : "hashset", "copy", "n", script, new SetDriver(set).snapshot());
            }
        }
    }

    private static void concurrentMaps() throws IOException {
        Random r = new Random(3);
        try (Out o = new Out("concurrent.txt")) {
            for (int round = 0; round < 240; round++) {
                boolean comparable = r.nextInt(5) < 2;
                int profile = r.nextInt(comparable ? 7 : 5);
                int size = switch (r.nextInt(6)) {
                    case 0 -> 1 + r.nextInt(8);
                    case 1 -> 8 + r.nextInt(12);
                    case 2 -> 12 + r.nextInt(40);
                    case 3 -> 40 + r.nextInt(60);
                    default -> 20 + r.nextInt(130);
                };
                Pool pool = new Pool(r, size, profile, comparable);
                int ops = size + r.nextInt(size * 2 + 4);
                String ctor;
                ConcurrentHashMap<Object, Integer> map;
                boolean keySet = false;
                if (round < 71) {
                    ctor = Integer.toString(round);
                    map = new ConcurrentHashMap<>(round);
                } else {
                    switch (r.nextInt(8)) {
                        case 0 -> {
                            int cap = r.nextInt(300);
                            ctor = Integer.toString(cap);
                            map = new ConcurrentHashMap<>(cap);
                        }
                        case 1 -> {
                            int cap = r.nextInt(300);
                            String f = LOAD_FACTORS[r.nextInt(LOAD_FACTORS.length)];
                            ctor = cap + "/" + f;
                            map = new ConcurrentHashMap<>(cap, Float.parseFloat(f));
                        }
                        case 2 -> {
                            ctor = "-";
                            map = null;
                            keySet = true;
                        }
                        default -> {
                            ctor = "-";
                            map = new ConcurrentHashMap<>();
                        }
                    }
                }
                if (keySet) {
                    script(o, r, "chset", ctor, new SetDriver(ConcurrentHashMap.newKeySet()), pool, ops, "pri?xgP", r.nextInt(3));
                } else {
                    script(o, r, "chm", ctor, new MapDriver(map), pool, ops, "pacrgxiP?", r.nextInt(3));
                }
            }
            for (int round = 0; round < 60; round++) {
                Pool pool = new Pool(r, 12 + r.nextInt(50), 5 + r.nextInt(2), true);
                int cap = 48 << r.nextInt(3);
                script(o, r, "chm", Integer.toString(cap), new MapDriver(new ConcurrentHashMap<>(cap)), pool, 60 + r.nextInt(200), "pcri?", 3);
            }
            // The server's own use: small distinct Integer keys, only ever put.
            for (int round = 0; round < 60; round++) {
                ConcurrentHashMap<Integer, Integer> map = new ConcurrentHashMap<>();
                List<Integer> keys = new ArrayList<>();
                for (int i = 0; i < 20 + r.nextInt(200); i++) {
                    keys.add(r.nextInt(round < 30 ? 400 : 100000));
                }
                StringBuilder script = new StringBuilder();
                for (int k : keys) {
                    script.append(script.length() > 0 ? "," : "").append(k);
                    map.put(k, 0);
                }
                StringBuilder order = new StringBuilder();
                for (int k : map.keySet()) {
                    order.append(order.length() > 0 ? "," : "").append(k);
                }
                o.line("ints", script, order);
            }
        }
    }

    // ---- numbers

    static String attempt(java.util.function.Supplier<Object> f) {
        try {
            return String.valueOf(f.get());
        } catch (RuntimeException e) {
            return "E:" + e.getClass().getSimpleName();
        }
    }

    static List<Double> doubles(Random r, int random) {
        List<Double> out = new ArrayList<>();
        for (double d : SPECIAL_DOUBLES) {
            out.add(d);
            out.add(-d);
            out.add(Math.nextUp(d));
            out.add(Math.nextDown(d));
        }
        for (int e = -1074; e <= 1023; e += 1 + (Math.abs(e) > 80 ? 13 : 0)) {
            double p = Math.scalb(1.0, e);
            out.add(p);
            out.add(Math.nextUp(p));
            out.add(Math.nextDown(p));
            out.add(-p);
        }
        for (int e = -323; e <= 308; e += 1 + (Math.abs(e) > 30 ? 7 : 0)) {
            double p = Double.parseDouble("1e" + e);
            out.add(p);
            out.add(Math.nextUp(p));
            out.add(Math.nextDown(p));
            out.add(Double.parseDouble("5e" + e));
            out.add(Double.parseDouble("9.5e" + e));
        }
        for (int k = -60; k <= 60; k++) {
            out.add(k + 0.5);
            out.add(k / 8.0);
            out.add((double) k);
        }
        for (int i = 0; i < random; i++) {
            switch (i % 6) {
                case 0 -> out.add(Double.longBitsToDouble(r.nextLong()));
                case 1 -> out.add((r.nextInt(2000001) - 1000000) / 1000.0);
                case 2 -> out.add(r.nextInt(100000) / 100.0 + 0.005);
                case 3 -> out.add((double) r.nextLong() / (1L << r.nextInt(40)));
                case 4 -> out.add(r.nextDouble() * Math.pow(10, r.nextInt(30) - 15));
                default -> out.add((r.nextLong() >> r.nextInt(64)) + 0.5);
            }
        }
        return out;
    }

    static List<Float> floats(Random r, int random) {
        List<Float> out = new ArrayList<>();
        for (float f : SPECIAL_FLOATS) {
            out.add(f);
            out.add(-f);
            out.add(Math.nextUp(f));
            out.add(Math.nextDown(f));
        }
        for (int e = -149; e <= 127; e++) {
            float p = Math.scalb(1.0f, e);
            out.add(p);
            out.add(Math.nextUp(p));
            out.add(Math.nextDown(p));
        }
        for (int e = -45; e <= 38; e++) {
            float p = Float.parseFloat("1e" + e);
            out.add(p);
            out.add(Math.nextUp(p));
            out.add(Math.nextDown(p));
        }
        for (int k = -40; k <= 40; k++) {
            out.add(k + 0.5f);
            out.add(k / 8.0f);
        }
        for (int i = 0; i < random; i++) {
            switch (i % 3) {
                case 0 -> out.add(Float.intBitsToFloat(r.nextInt()));
                case 1 -> out.add((r.nextInt(2000001) - 1000000) / 1000.0f);
                default -> out.add(r.nextFloat() * (float) Math.pow(10, r.nextInt(20) - 10));
            }
        }
        return out;
    }

    static String bits(double d) {
        return Long.toHexString(Double.doubleToRawLongBits(d));
    }

    static String bits(float f) {
        return Integer.toHexString(Float.floatToRawIntBits(f));
    }

    private static void numbers() throws IOException {
        Random r = new Random(4);
        try (Out o = new Out("numbers.txt")) {
            for (double d : doubles(r, 400)) {
                o.line("d", bits(d), Math.round(d), (int) d, (long) d, bits((float) d), (int) (char) d, (int) (short) d,
                        bits(Math.floor(d)), bits(Math.ceil(d)), bits(Math.rint(d)));
            }
            for (float f : floats(r, 1200)) {
                o.line("f", bits(f), Math.round(f), (int) f, (long) f, bits((double) f));
            }
            int[] edge = {0, 1, -1, 2, -2, 3, -3, 7, -7, 10, -10, Integer.MAX_VALUE, Integer.MIN_VALUE, Integer.MIN_VALUE + 1,
                    Integer.MAX_VALUE - 1, 65536, -65536};
            for (int i = 0; i < 700; i++) {
                int a = i < edge.length * edge.length ? edge[i / edge.length] : r.nextInt() >> r.nextInt(32);
                int b = i < edge.length * edge.length ? edge[i % edge.length] : r.nextInt() >> r.nextInt(32);
                o.line("i", a, b, attempt(() -> a / b), attempt(() -> a % b), attempt(() -> Math.floorDiv(a, b)),
                        attempt(() -> Math.floorMod(a, b)), a << b, a >> b, a >>> b, a * b, a + b, a - b, Math.abs(a), -a,
                        bits((float) a), attempt(() -> Math.ceilDiv(a, b)));
            }
            long[] ledge = {0, 1, -1, 2, -2, 3, -3, 7, -7, 10, -10, Long.MAX_VALUE, Long.MIN_VALUE, Long.MIN_VALUE + 1,
                    Long.MAX_VALUE - 1, 1L << 32, -(1L << 32), Integer.MIN_VALUE, Integer.MAX_VALUE};
            for (int i = 0; i < 700; i++) {
                long a = i < ledge.length * ledge.length ? ledge[i / ledge.length] : r.nextLong() >> r.nextInt(64);
                long b = i < ledge.length * ledge.length ? ledge[i % ledge.length] : r.nextLong() >> r.nextInt(64);
                o.line("l", a, b, attempt(() -> a / b), attempt(() -> a % b), attempt(() -> Math.floorDiv(a, b)),
                        attempt(() -> Math.floorMod(a, b)), a << b, a >> b, a >>> b, a * b, (int) a, bits((double) a), bits((float) a));
            }
            String[] texts = {"", "0", "-0", "+0", "+", "-", "1", "-1", "+1", "007", "2147483647", "2147483648", "-2147483648",
                "-2147483649", "9223372036854775807", "9223372036854775808", "-9223372036854775808", "-9223372036854775809",
                " 1", "1 ", "1_000", "1.0", "0x10", "0X10", "#10", "-0x10", "+0x10", "0x-10", "010", "-010", "08", "0x", "#",
                "0", "00", "0x7fffffff", "0x80000000", "-0x80000000", "0x7fffffffffffffff", "0x8000000000000000",
                "-0x8000000000000000", "-#8000000000000000", "0777", "01777777777777777777777", "-01000000000000000000000",
                "ff", "FF", "zz", "--1", "+-1", "1-", "\u0661\u0662\u0663", "\uff11\uff12", "\u0967", "1\u0660", "\uff21",
                "\uff46\uff46", "0x\uff46", "\ud835\udfce", "12345678901", "99999999999999999999", "-", "0-1", "١٢٣", "1e3", "1L", "0b1",
                "\u00b2", "\u2460", "7fffffff", "-80000000", "80000000", "g", "1\u0000"};
            for (String t : texts) {
                o.line("parse", esc(t), attempt(() -> Integer.parseInt(t)), attempt(() -> Long.parseLong(t)),
                        attempt(() -> Integer.decode(t)), attempt(() -> Long.decode(t)), attempt(() -> Integer.parseInt(t, 16)),
                        attempt(() -> Long.parseLong(t, 16)), attempt(() -> Integer.parseInt(t, 36)));
            }
            for (int i = 0; i < 600; i++) {
                StringBuilder sb = new StringBuilder();
                String alphabet = i % 3 == 0 ? "0123456789" : i % 3 == 1 ? "+-0123456789abcdefxX# " : "-0123456789";
                int len = 1 + r.nextInt(i % 3 == 0 ? 21 : 12);
                for (int j = 0; j < len; j++) {
                    sb.append(alphabet.charAt(r.nextInt(alphabet.length())));
                }
                String t = (i % 5 == 0 ? "-" : "") + sb;
                o.line("parse", esc(t), attempt(() -> Integer.parseInt(t)), attempt(() -> Long.parseLong(t)),
                        attempt(() -> Integer.decode(t)), attempt(() -> Long.decode(t)), attempt(() -> Integer.parseInt(t, 16)),
                        attempt(() -> Long.parseLong(t, 16)), attempt(() -> Integer.parseInt(t, 36)));
            }
            // Character.digit(c, 36) of every UTF-16 unit that has one: unit:value
            StringBuilder digits = new StringBuilder();
            for (int c = 0; c < 65536; c++) {
                int v = Character.digit((char) c, 36);
                if (v >= 0) {
                    digits.append(digits.length() > 0 ? "," : "").append(c).append(':').append(v);
                }
            }
            o.line("digits", digits);
            for (int i = 0; i < 300; i++) {
                int a = i < edge.length ? edge[i] : r.nextInt() >> r.nextInt(32);
                long b = i < ledge.length ? ledge[i] : r.nextLong() >> r.nextInt(64);
                o.line("text", a, b, Integer.toHexString(a), Long.toHexString(b), Integer.toString(a, 36), Long.toString(b, 16),
                        Integer.toBinaryString(a), Integer.toOctalString(a));
            }
        }
    }

    // ---- strings

    private static void strings() throws IOException {
        Random r = new Random(5);
        try (Out o = new Out("strings.txt")) {
            for (int i = 0; i < 1500; i++) {
                String a = randomString(r, true);
                String b = r.nextInt(4) == 0 ? a + randomString(r, true) : r.nextInt(4) == 0 && !a.isEmpty()
                        ? a.substring(0, r.nextInt(a.length())) + randomString(r, true) : randomString(r, true);
                o.line("cmp", esc(a), esc(b), Integer.signum(a.compareTo(b)), a.compareTo(b));
            }
            o.line("cmp", esc("\ud801\udc00"), esc("\uff21"), Integer.signum("\ud801\udc00".compareTo("\uff21")),
                    "\ud801\udc00".compareTo("\uff21"));
            for (int i = 0; i < 900; i++) {
                String a = randomString(r, false);
                String pad = " \t\n\u0000\u001f\u00a0\u3000".substring(0, 5);
                String padded = i % 3 == 0 ? pad.substring(r.nextInt(5)) + a + pad.substring(r.nextInt(5)) : a;
                o.line("str", esc(padded), esc(padded.trim()), esc(padded.toLowerCase()), esc(padded.toUpperCase()),
                        esc(padded.strip()), padded.isBlank() ? 1 : 0);
            }
            String[] sigma = {"\u03a3", "a\u03a3", "\u03a3a", "a\u03a3a", "a\u03a3 ", "a\u03a3.", "a.\u03a3", "a\u03a3'", "a'\u03a3",
                "a\u03a3'a", "\u03a3\u03a3", "a\u03a3\u03a3", "a\u0301\u03a3", "a\u03a3\u0301", "a\u03a3\u0301b", "1\u03a3", "\u03a3 a",
                "A\u03a3", "\u0391\u03a3\u03a3", "a\u00ad\u03a3", "a\u03a3\u00ad", "a\u03a3\u00adb", "\ud801\udc00\u03a3",
                "\ud83d\ude00\u03a3", "a\u03a3\ud801\udc00", "a:\u03a3", "a\u03a3:", "a\u03a3:b", "\u0130", "I\u0307", "i\u0307",
                "\u0130\u0130", "a\u0130b", "\u00df", "stra\u00dfe", "\ufb01\ufb02", "\u0149", "\u01f0", "\u1f80", "\u1f88", "\u1fb3",
                "\u1fbc", "\u1e9e", "\u01c5", "\u2126", "\u212a", "\u00b5", "\u017f", "\u1e9b", "\u03c2", "\u0345", "\u1fb7"};
            for (String s : sigma) {
                o.line("str", esc(s), esc(s.trim()), esc(s.toLowerCase()), esc(s.toUpperCase()), esc(s.strip()), s.isBlank() ? 1 : 0);
            }
            // A capital sigma among code points of every kind the word BreakIterator tells apart.
            int[] around = {'a', 'B', 0x3b1, 0x391, '1', 0x661, ' ', '.', '\'', ':', ',', '-', '_', '"', 0x301, 0xad, 0x200d, 0x4e2d,
                0x3042, 0x30a2, 0x5d0, 0xe01, 0x1f600, 0x10400, '$', '%', 0x2019, 0xb7, '\n', 0x3a3, 0x3a3, 0x3a3, 0x345, 0x2b0, 0x2160,
                0x24b6, 0x1c5, 0xaa, 0x5f3, 0x2027, 0x66b, 0xff0e, 0x0903, 0x20dd, 0xac00, 0x1100, '/', '@', 0x2010};
            for (int i = 0; i < 1500; i++) {
                StringBuilder sb = new StringBuilder();
                int len = 2 + r.nextInt(7);
                int sigmaAt = r.nextInt(len);
                for (int j = 0; j < len; j++) {
                    sb.appendCodePoint(j == sigmaAt ? 0x3a3 : around[r.nextInt(i < 500 ? 16 : around.length)]);
                }
                o.line("sigma", esc(sb.toString()), esc(sb.toString().toLowerCase()));
            }
            for (int i = 0; i < 1500; i++) {
                String a = randomString(r, false);
                String b;
                switch (r.nextInt(4)) {
                    case 0 -> b = a.toUpperCase();
                    case 1 -> b = a.toLowerCase();
                    case 2 -> {
                        StringBuilder sb = new StringBuilder();
                        a.codePoints().forEach(cp -> sb.appendCodePoint(r.nextBoolean() ? Character.toUpperCase(cp)
                                : r.nextBoolean() ? Character.toLowerCase(cp) : Character.toTitleCase(cp)));
                        b = sb.toString();
                    }
                    default -> b = randomString(r, false);
                }
                o.line("eqic", esc(a), esc(b), a.equalsIgnoreCase(b) ? 1 : 0, Integer.signum(a.compareToIgnoreCase(b)));
            }
            String[][] pairs = {{"\u00df", "SS"}, {"\u0130", "i"}, {"\u0131", "I"}, {"\u0131", "i"}, {"\u017f", "s"}, {"\u017f", "S"},
                {"\u212a", "k"}, {"\u212a", "K"}, {"\u03c2", "\u03c3"}, {"\u03c2", "\u03a3"}, {"\u00b5", "\u03bc"}, {"\u1e9e", "\u00df"},
                {"\ud801\udc00", "\ud801\udc28"}, {"\u01c5", "\u01c4"}, {"\u01c5", "\u01c6"}, {"\u0130", "\u0131"}, {"\u0130", "I"},
                {"\u1f80", "\u1f88"}, {"\u0345", "\u03b9"}, {"\u0345", "\u0399"}, {"\u1fbe", "\u03b9"}, {"\u2126", "\u03c9"},
                {"\u1c80", "\u0432"}, {"\ua64a", "\u1c88"}};
            for (String[] p : pairs) {
                o.line("eqic", esc(p[0]), esc(p[1]), p[0].equalsIgnoreCase(p[1]) ? 1 : 0, Integer.signum(p[0].compareToIgnoreCase(p[1])));
            }
            // Character.toUpperCase, toLowerCase and toTitleCase of every code point they change: cp:upper:lower:title
            StringBuilder simple = new StringBuilder();
            // String.toUpperCase and toLowerCase of every one-code-point string that the simple mapping does not give
            StringBuilder full = new StringBuilder();
            for (int cp = 0; cp <= Character.MAX_CODE_POINT; cp++) {
                if (cp >= 0xD800 && cp <= 0xDFFF) {
                    continue;
                }
                int u = Character.toUpperCase(cp);
                int l = Character.toLowerCase(cp);
                int t = Character.toTitleCase(cp);
                if (u != cp || l != cp || t != cp) {
                    simple.append(simple.length() > 0 ? "," : "").append(cp).append(':').append(u).append(':').append(l).append(':').append(t);
                }
                String s = new String(Character.toChars(cp));
                String su = s.toUpperCase();
                String sl = s.toLowerCase();
                if (!su.equals(new String(Character.toChars(u))) || !sl.equals(new String(Character.toChars(l)))) {
                    full.append(full.length() > 0 ? "," : "").append(cp).append(':').append(esc(su)).append(':').append(esc(sl));
                }
            }
            o.line("simple", simple);
            o.line("full", full);
            // Character classes over every UTF-16 unit, as runs: the units where the answer changes
            o.line("class", "whitespace", runs(c -> Character.isWhitespace((char) c)));
            o.line("class", "letter", runs(c -> Character.isLetter((char) c)));
            o.line("class", "digit", runs(c -> Character.isDigit((char) c)));
            o.line("class", "letterOrDigit", runs(c -> Character.isLetterOrDigit((char) c)));
            o.line("class", "upper", runs(c -> Character.isUpperCase((char) c)));
            o.line("class", "lower", runs(c -> Character.isLowerCase((char) c)));
            o.line("class", "spaceChar", runs(c -> Character.isSpaceChar((char) c)));
        }
    }

    static String runs(java.util.function.IntPredicate p) {
        StringBuilder sb = new StringBuilder();
        boolean last = false;
        for (int c = 0; c < 65536; c++) {
            boolean now = p.test(c);
            if (now != last) {
                sb.append(sb.length() > 0 ? "," : "").append(c);
                last = now;
            }
        }
        return sb.toString();
    }

    // ---- new String(bytes, UTF_8)

    private static final int[] SECOND = {0x00, 0x41, 0x7f, 0x80, 0x81, 0x8f, 0x90, 0x9f, 0xa0, 0xaf, 0xb0, 0xbf, 0xc0, 0xc2, 0xe0, 0xed, 0xf0,
        0xf4, 0xff};
    private static final int[] THIRD = {0x41, 0x7f, 0x80, 0xbf, 0xc0, 0xff};

    private static void decoded(Out o, int... bytes) {
        byte[] b = new byte[bytes.length];
        StringBuilder hex = new StringBuilder();
        for (int i = 0; i < b.length; i++) {
            b[i] = (byte) bytes[i];
            hex.append(String.format("%02x", bytes[i] & 0xff));
        }
        o.line("utf8", hex, esc(new String(b, StandardCharsets.UTF_8)));
    }

    /**
     * Every lead byte alone, before a letter, and before a second, a third and a fourth byte at the edges of each range, each
     * with and without a letter after; then random bytes, most of them above 0x7f.
     */
    private static void utf8() throws IOException {
        try (Out o = new Out("utf8.txt")) {
            decoded(o);
            for (int b1 = 0; b1 < 256; b1++) {
                decoded(o, b1);
                decoded(o, b1, 0x41);
                for (int b2 : SECOND) {
                    decoded(o, b1, b2);
                    decoded(o, b1, b2, 0x41);
                    if (b1 < 0xe0) {
                        continue;
                    }
                    for (int b3 : THIRD) {
                        decoded(o, b1, b2, b3);
                        decoded(o, b1, b2, b3, 0x41);
                        if (b1 < 0xf0 || b1 > 0xf5 && b1 != 0xf8 && b1 != 0xff) {
                            continue;
                        }
                        for (int b4 : new int[] {0x41, 0x80, 0xc0}) {
                            decoded(o, b1, b2, b3, b4);
                            decoded(o, b1, b2, b3, b4, 0x41);
                        }
                    }
                }
            }
            Random r = new Random(8);
            int[] leads = {0xc2, 0xdf, 0xe0, 0xe1, 0xed, 0xef, 0xf0, 0xf1, 0xf4, 0xf5, 0x80, 0xbf, 0xa0, 0x90, 0x9f};
            for (int i = 0; i < 4000; i++) {
                int[] b = new int[r.nextInt(25)];
                for (int k = 0; k < b.length; k++) {
                    int pick = r.nextInt(8);
                    b[k] = pick == 0 ? r.nextInt(0x80) : pick < 4 ? leads[r.nextInt(leads.length)] : pick < 7 ? 0x80 + r.nextInt(0x40)
                            : r.nextInt(256);
                }
                decoded(o, b);
            }
        }
    }

    // ---- Double.toString, Float.toString

    private static void decimals() throws IOException {
        Random r = new Random(6);
        try (Out o = new Out("decimals.txt")) {
            for (double d : doubles(r, 13000)) {
                o.line("d", bits(d), Double.toString(d));
            }
            for (float f : floats(r, 6000)) {
                o.line("f", bits(f), Float.toString(f));
            }
            int[] edge = {0, 1, -1, 9, 10, -10, 99, 100, Integer.MAX_VALUE, Integer.MIN_VALUE};
            for (int i = 0; i < 200; i++) {
                int a = i < edge.length ? edge[i] : r.nextInt() >> r.nextInt(32);
                long b = i < edge.length ? edge[i] * 4294967296L : r.nextLong() >> r.nextInt(64);
                o.line("i", a, Integer.toString(a), b, Long.toString(b));
            }
            o.line("i", Integer.MIN_VALUE, Integer.toString(Integer.MIN_VALUE), Long.MIN_VALUE, Long.toString(Long.MIN_VALUE));
            // Double.parseDouble and Float.parseFloat of decimal text
            for (int i = 0; i < 3000; i++) {
                String t;
                switch (i % 5) {
                    case 0 -> t = Double.toString(Double.longBitsToDouble(r.nextLong()));
                    case 1 -> t = Long.toString(r.nextLong() >> r.nextInt(64)) + "." + Math.abs(r.nextInt() >> r.nextInt(31));
                    case 2 -> t = r.nextInt(1000) + "e" + (r.nextInt(700) - 350);
                    case 3 -> t = new java.math.BigDecimal(Double.longBitsToDouble(r.nextLong() & 0x7fefffffffffffffL))
                            .round(new java.math.MathContext(17 + r.nextInt(8))).toString();
                    default -> t = "0." + "0".repeat(r.nextInt(20)) + Long.toString(Math.abs(r.nextLong() >> r.nextInt(60)));
                }
                String text = t;
                o.line("p", esc(text), attempt(() -> bits(Double.parseDouble(text))), attempt(() -> bits(Float.parseFloat(text))));
            }
            String[] odd = {"", " 1.5 ", "1.5f", "1.5d", "1.5D", "0x1p3", "0x1.8p1", "NaN", "Infinity", "-Infinity", "+Infinity",
                "infinity", "nan", ".5", "5.", ".", "-.5e1", "1e", "1e+", "1e+5", "+1", "--1", "1,5", "1_0", "\u0661", "1.0E400",
                "1.0E-400", "4.9E-324", "2.4E-324", "2.5E-324", "1e-46", "3.5E38", "0e0", "-0", "1 2", "1\u0000", "\u00001", "\t1\n", "1L",
                "0x", "Inf", "1e5f", "0x1.0p0f", "00012", "1E5", "1.e5", "\u3000 1"};
            for (String text : odd) {
                o.line("p", esc(text), attempt(() -> bits(Double.parseDouble(text))), attempt(() -> bits(Float.parseFloat(text))));
            }
        }
    }

    // ---- String.format

    static String arg(Object a) {
        return switch (a) {
            case null -> "n";
            case Integer i -> "i:" + i;
            case Long l -> "l:" + l;
            case Byte b -> "y:" + b;
            case Short s -> "h:" + s;
            case Double d -> "d:" + bits(d);
            case Float f -> "f:" + bits(f);
            case String s -> "s:" + esc(s);
            case Character c -> "c:" + (int) c;
            case Boolean b -> "b:" + (b ? 1 : 0);
            default -> throw new IllegalArgumentException(a.getClass().getName());
        };
    }

    static void format(Out o, String format, Object... args) {
        String result;
        try {
            result = "=" + esc(String.format(format, args));
        } catch (RuntimeException e) {
            result = "E:" + e.getClass().getSimpleName();
        }
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < args.length; i++) {
            sb.append(i > 0 ? "|" : "").append(arg(args[i]));
        }
        o.line(esc(format), sb, result);
    }

    private static void formats() throws IOException {
        Random r = new Random(7);
        try (Out o = new Out("format.txt")) {
            String[] ints = {"%d", "%5d", "%-6d", "%-6d|", "%02d", "%04d", "%010d", "%,d", "%,10d", "%-,10d|", "%0,12d", "%+d", "%+,d",
                "% d", "%(d", "%(,8d", "%0(8d", "%x", "%04x", "%016x", "%02x", "%X", "%04X", "%#x", "%#010x", "%-8x|", "%o", "%#o", "%08o",
                "%s", "%10s", "%-10s|", "%S", "%c", "%b", "%h", "%1$d %1$x %1$s", "%d%%", "%3d%n"};
            long[] values = {0, 1, -1, 7, 10, 42, 99, 100, 255, 999, 1000, -1000, 12345, 65535, 65536, 1000000, -1234567,
                Integer.MAX_VALUE, Integer.MIN_VALUE, 4294967296L, Long.MAX_VALUE, Long.MIN_VALUE, -255, 0x10400, 0xD800, 0x110000};
            for (String f : ints) {
                for (long v : values) {
                    if (v == (int) v) {
                        format(o, f, (int) v);
                    }
                    format(o, f, v);
                    if (v == (short) v && (f.contains("x") || f.contains("X") || f.contains("o") || f.equals("%d"))) {
                        format(o, f, (short) v);
                        format(o, f, (byte) v);
                    }
                }
            }
            for (int i = 0; i < 700; i++) {
                String f = ints[r.nextInt(ints.length)];
                if (r.nextBoolean()) {
                    format(o, f, r.nextInt() >> r.nextInt(32));
                } else {
                    format(o, f, r.nextLong() >> r.nextInt(64));
                }
            }
            String[] strs = {"%s", "%10s", "%-10s|", "%-18s|", "%.3s", "%10.3s|", "%-10.3s|", "%S", "%1s", "%s and %s", "%2$s %1$s",
                "%s %<s", "%b", "%c", "%d", "%x", "%h", "%.0s|", "%n", "%%", "%5%|", "%-5%|"};
            String[] texts = {"", "a", "abc", "hello world", "Stra\u00dfe", "\u03a3\u03af\u03c3\u03c5\u03c6\u03bf\u03c2", "x\ud83d\ude00y",
                "\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00", "a|b\\c", "%d", "tab\there", "\ufb01n"};
            for (String f : strs) {
                for (String t : texts) {
                    format(o, f, t, "second");
                }
                format(o, f, (Object) null, null);
                format(o, f, true, false);
                format(o, f, 'x', '\u00e9');
                format(o, f, 1.5, -0.0);
                format(o, f, 1.5f, Float.NaN);
                format(o, f, 12, 13L);
                format(o, f);
            }
            String[] bad = {"%", "%q", "%-d", "%0d", "%-05d", "%++d", "%+ d", "%,x", "%+x", "%.2d", "%#d", "%,s", "%+s", "%#s", "%0s",
                "%05s", "%-s", "%3$s", "%0$s", "%<s", "%.2c", "%,c", "%.1%", "%.2n", "%5n", "%d %d", "%,.2s", "% (d", "%-(5d|", "%(x",
                "% x", "%#c", "%.3b", "%5b|", "%-5b|", "%B", "%C", "%1$", "%1$-5d|", "%2$d %d %<d %d", "% ", "%l", "%ld", "%i", "%u", "%,f",
                "%#f", "%#.0f", "%e", "%.3e", "%g", "%a", "%E", "%G", "%tY", "%1.f", "%.f", "%.-1f", "%1$s%s%s", "abc", "100%"};
            for (String f : bad) {
                format(o, f);
                format(o, f, 12, 34);
                format(o, f, 12L, -34L);
                format(o, f, "text", "more");
                format(o, f, 1.25, -2.5);
                format(o, f, 'c', true);
            }
            String[] floatFormats = {"%.1f", "%.2f", "%f", "%.0f", "%.3f", "%,.1f", "%,.2f", "%10.2f", "%-10.2f|", "%010.2f", "%+.1f",
                "% .2f", "%(.2f", "%(,.2f", "%0(12.3f", "%.10f", "%.20f", "%s", "%10s", "%.3s", "%,f", "%#.0f", "%,015.2f", "%-,12.1f|",
                "%.1f%%", "%5.1f"};
            List<Double> ds = doubles(r, 4500);
            for (int i = 0; i < ds.size(); i++) {
                double d = ds.get(i);
                String f = floatFormats[i % 9 == 0 ? r.nextInt(floatFormats.length) : r.nextInt(8)];
                if (Math.abs(d) > 1e40 && r.nextInt(8) != 0) {
                    continue;
                }
                format(o, f, d);
            }
            for (int i = 0; i < 4000; i++) {
                // decimal ties and their neighbours at the rounded place
                int places = 1 + r.nextInt(3);
                long scaled = r.nextInt(2000000) - 1000000;
                double d = (scaled * 10 + 5) / Math.pow(10, places + 1);
                double x = switch (r.nextInt(3)) {
                    case 0 -> d;
                    case 1 -> Math.nextUp(d);
                    default -> Math.nextDown(d);
                };
                format(o, "%." + places + "f", x);
                if (i % 4 == 0) {
                    format(o, "%,." + places + "f", x * 1000);
                }
            }
            List<Float> fs = floats(r, 1500);
            for (int i = 0; i < fs.size(); i++) {
                format(o, floatFormats[r.nextInt(floatFormats.length)], fs.get(i));
            }
            format(o, "summary players=%d ticks=%d mean_ms=%.1f max_ms=%.1f late=%d skipped=%d logins=%d", 12, 34567L, 3.25, 41.95, 0, 1, 99);
            format(o, "%s  %,d B  %s%n", "core.123", 123456789L, "why");
            format(o, "\\u%04x", (int) '\u00e9');
            format(o, "\\x%02x", (int) 'a');
            format(o, "%016x", -2L);
            format(o, "%-18s%-10s%-6d|", "name", "kind", 5);
        }
    }

    // ---- src/tables.rs

    static void ranges(StringBuilder sb, String name, String doc, java.util.function.IntPredicate p) {
        sb.append("/// ").append(doc).append("\n#[rustfmt::skip]\npub(crate) static ").append(name).append(": &[(u32, u32)] = &[\n");
        int start = -1;
        int count = 0;
        for (int cp = 0; cp <= Character.MAX_CODE_POINT + 1; cp++) {
            boolean in = cp <= Character.MAX_CODE_POINT && p.test(cp);
            if (in && start < 0) {
                start = cp;
            } else if (!in && start >= 0) {
                sb.append(count % 6 == 0 ? "    " : " ").append(String.format("(0x%04X, 0x%04X),", start, cp - 1));
                if (++count % 6 == 0) {
                    sb.append('\n');
                }
                start = -1;
            }
        }
        sb.append(count % 6 == 0 ? "" : "\n").append("];\n\n");
    }

    /** Rows {@code (first, last, stride, delta)}: every stride-th code point from first to last maps to itself plus delta. */
    static void mapping(StringBuilder sb, String name, String doc, java.util.function.IntUnaryOperator f) {
        sb.append("/// ").append(doc).append("\n#[rustfmt::skip]\npub(crate) static ").append(name).append(": &[(u32, u32, u32, i32)] = &[\n");
        int count = 0;
        int cp = 0;
        while (cp <= Character.MAX_CODE_POINT) {
            int delta = f.applyAsInt(cp) - cp;
            if (delta == 0) {
                cp++;
                continue;
            }
            int stride = 1;
            int last = cp;
            if (cp + 1 <= Character.MAX_CODE_POINT && f.applyAsInt(cp + 1) - (cp + 1) == delta) {
                while (last + 1 <= Character.MAX_CODE_POINT && f.applyAsInt(last + 1) - (last + 1) == delta) {
                    last++;
                }
            } else {
                stride = 2;
                while (last + 2 <= Character.MAX_CODE_POINT && f.applyAsInt(last + 1) == last + 1
                        && f.applyAsInt(last + 2) - (last + 2) == delta) {
                    last += 2;
                }
                if (last == cp) {
                    stride = 1;
                }
            }
            sb.append(count % 4 == 0 ? "    " : " ").append(String.format("(0x%04X, 0x%04X, %d, %d),", cp, last, stride, delta));
            if (++count % 4 == 0) {
                sb.append('\n');
            }
            cp = last + 1;
        }
        sb.append(count % 4 == 0 ? "" : "\n").append("];\n\n");
    }

    static void special(StringBuilder sb, String name, String doc, java.util.function.IntFunction<String> full,
            java.util.function.IntUnaryOperator simple) {
        sb.append("/// ").append(doc).append("\n#[rustfmt::skip]\npub(crate) static ").append(name).append(": &[(u32, &str)] = &[\n");
        for (int cp = 0; cp <= Character.MAX_CODE_POINT; cp++) {
            if (cp >= 0xD800 && cp <= 0xDFFF) {
                continue;
            }
            String s = full.apply(cp);
            if (!s.equals(new String(Character.toChars(simple.applyAsInt(cp))))) {
                sb.append(String.format("    (0x%04X, \"", cp));
                s.codePoints().forEach(c -> sb.append(String.format("\\u{%04X}", c)));
                sb.append("\"),\n");
            }
        }
        sb.append("];\n\n");
    }

    static boolean cased(int ch) {
        int type = Character.getType(ch);
        return type == Character.LOWERCASE_LETTER || type == Character.UPPERCASE_LETTER || type == Character.TITLECASE_LETTER
                || (ch >= 0x02B0 && ch <= 0x02B8) || (ch >= 0x02C0 && ch <= 0x02C1) || (ch >= 0x02E0 && ch <= 0x02E4) || ch == 0x0345
                || ch == 0x037A || (ch >= 0x1D2C && ch <= 0x1D61) || (ch >= 0x2160 && ch <= 0x217F) || (ch >= 0x24B6 && ch <= 0x24E9);
    }

    static String tables() {
        StringBuilder sb = new StringBuilder();
        sb.append("//! JDK ").append(Runtime.version().feature()).append("'s character data, written by `tests/java/Vectors.java --tables`.\n\n");
        mapping(sb, "UPPER", "`Character.toUpperCase(int)`.", Character::toUpperCase);
        mapping(sb, "LOWER", "`Character.toLowerCase(int)`.", Character::toLowerCase);
        special(sb, "UPPER_FULL", "`String.toUpperCase` of a code point where it is not `Character.toUpperCase`'s.",
                cp -> new String(Character.toChars(cp)).toUpperCase(Locale.ROOT), Character::toUpperCase);
        special(sb, "LOWER_FULL", "`String.toLowerCase` of a code point where it is not `Character.toLowerCase`'s.",
                cp -> cp == 0x03A3 ? "\u03c3" : new String(Character.toChars(cp)).toLowerCase(Locale.ROOT), Character::toLowerCase);
        ranges(sb, "CASED", "`ConditionalSpecialCasing.isCased`.", Vectors::cased);
        ranges(sb, "WHITESPACE", "`Character.isWhitespace(int)`.", Character::isWhitespace);
        ranges(sb, "SPACE_CHAR", "`Character.isSpaceChar(int)`.", Character::isSpaceChar);
        ranges(sb, "LETTER", "`Character.isLetter(int)`.", Character::isLetter);
        ranges(sb, "DIGIT", "`Character.isDigit(int)`.", Character::isDigit);
        ranges(sb, "UPPERCASE", "`Character.isUpperCase(int)`.", Character::isUpperCase);
        ranges(sb, "LOWERCASE", "`Character.isLowerCase(int)`.", Character::isLowerCase);
        // How the word BreakIterator, which decides a final sigma (ConditionalSpecialCasing.isFinalCased), treats
        // each code point beside a letter or a digit.
        java.text.BreakIterator words = java.text.BreakIterator.getWordInstance(Locale.ROOT);
        byte[] kind = new byte[Character.MAX_CODE_POINT + 1];
        for (int cp = 0; cp <= Character.MAX_CODE_POINT; cp++) {
            if (cp >= 0xD800 && cp <= 0xDFFF) {
                continue;
            }
            String c = new String(Character.toChars(cp));
            int n = c.length();
            boolean afterLetter = joined(words, "a" + c, 1);
            boolean beforeLetter = joined(words, c + "a", n);
            boolean betweenLetters = joined(words, "a" + c + "a", 1) && joined(words, "a" + c + "a", 1 + n);
            boolean betweenDigits = joined(words, "1" + c + "1", 1) && joined(words, "1" + c + "1", 1 + n);
            if (afterLetter && beforeLetter && joined(words, " " + c, 1)) {
                kind[cp] = 7;
            } else if (afterLetter && beforeLetter) {
                kind[cp] = (byte) (joined(words, "1," + c, 2) ? 2 : 1);
            } else if (afterLetter) {
                kind[cp] = 3;
            } else if (betweenLetters) {
                kind[cp] = (byte) (betweenDigits ? 6 : 4);
            } else if (betweenDigits) {
                kind[cp] = 5;
            }
        }
        ranges(sb, "WORD_IGNORED", "The iterator reads on as if these were not there.", cp -> kind[cp] == 7);
        ranges(sb, "WORD_LETTER", "A word runs through these beside a letter or a digit.", cp -> kind[cp] == 1);
        ranges(sb, "WORD_DIGIT", "A word runs through these beside a letter or a digit, and through a separator between two.", cp -> kind[cp] == 2);
        ranges(sb, "WORD_EXTEND", "These stay with the code point before them.", cp -> kind[cp] == 3);
        ranges(sb, "WORD_MID_LETTER", "A word runs through one of these between two letters.", cp -> kind[cp] == 4 || kind[cp] == 6);
        ranges(sb, "WORD_MID_DIGIT", "A word runs through one of these between two digits.", cp -> kind[cp] == 5 || kind[cp] == 6);
        ranges(sb, "ALPHABETIC", "`Character.isAlphabetic(int)`.", Character::isAlphabetic);
        ranges(sb, "NON_SPACING_MARK", "`Character.getType(int)` is `NON_SPACING_MARK`.", cp -> Character.getType(cp) == Character.NON_SPACING_MARK);
        ranges(sb, "TITLECASE", "`Character.isTitleCase(int)`.", Character::isTitleCase);
        for (int cp = 0; cp <= Character.MAX_CODE_POINT; cp++) {
            if (Character.isDigit(cp) && Character.digit(cp, 10) != (cp - zeroOf(cp))) {
                throw new IllegalStateException("a digit run that does not start at its zero");
            }
        }
        return sb.toString();
    }

    static boolean joined(java.text.BreakIterator words, String text, int at) {
        words.setText(text);
        return !words.isBoundary(at);
    }

    /** The first code point of the run of digits {@code cp} is in. */
    static int zeroOf(int cp) {
        int z = cp;
        while (z > 0 && Character.isDigit(z - 1) && Character.digit(z - 1, 10) == Character.digit(z, 10) - 1) {
            z--;
        }
        return z;
    }

    // ---- java.util.regex, and String's methods over it

    /** The patterns the server's sources hold, each with the replacements it is used with. */
    static final String[][] SURVEYED = {
            {" ", " @gre@", "_"},
            {" %"},
            {" ore", ""},
            {"#"},
            {"%", "\\\\%"},
            {"%USERNAME%"},
            {"&"},
            {"&nbsp;", " "},
            {"'", ""},
            {"(/(?!\\.\\.?(/|$))[A-Za-z0-9._-]+)+"},
            {"(/[A-Za-z0-9._~-]+)+"},
            {"(25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)(\\.(25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)){3}"},
            {"(?<![0-9]|[0-9]\\.)(?:\\d{1,3}\\.){3}\\d{1,3}(?![0-9]|\\.[0-9])"},
            {"(?i)uncut ", ""},
            {"(jdbc:postgresql://[^/?]*/)([^?]*)(.*)"},
            {","},
            {"-"},
            {"-?\\d+"},
            {"/", ""},
            {"/(?![/\\\\])[^\\s\\\\]{0,511}"},
            {"0", "o"},
            {"1", "i"},
            {": % %"},
            {":"},
            {";"},
            {"<script\\b[^>]*\\bsrc=\"(?:[^\"]*/)?assets/([^\"/]+\\.js)\""},
            {"="},
            {"@...@", ""},
            {"@...@|~...~"},
            {"Make ", ""},
            {"[!#$%&'*+.^_`|~0-9A-Za-z-]+"},
            {"[-()]", ""},
            {"[._]", " "},
            {"[0-9.]+|[0-9A-Fa-f:]+"},
            {"[0-9]{1,3}"},
            {"[0-9a-f]{64}"},
            {"[A-Z0-9a-z._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,4}"},
            {"[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?"},
            {"[A-Za-z0-9_-]{1,64}"},
            {"[A-Za-z0-9_-]{43}"},
            {"[\\W]", ""},
            {"[\\s,]+"},
            {"[\\s-]", ""},
            {"[\\s_]+", "_"},
            {"[^=,\\da-zA-Z\\s]|(?<!,)\\s", " "},
            {"[^A-Za-z0-9_.-]", "?", "_"},
            {"[^\\x20-\\x7e]", "?"},
            {"[^a-z0-9-]", "-"},
            {"[^a-z0-9]"},
            {"[a-z0-9](?:[a-z0-9-]{0,30}[a-z0-9])?"},
            {"[a-z0-9][a-z0-9-]*"},
            {"[a-z]"},
            {"[a-z][a-z0-9_-]{0,31}"},
            {"[a-z][a-z0-9_]{0,30}"},
            {"[a-z]{1,64}"},
            {"\"", ""},
            {"\\.", " "},
            {"\\.conf$", ""},
            {"\\R"},
            {"\\b(bronze|iron|steel|mithril|adamantite|rune) ", ""},
            {"\\d+:\\d+:\\d+(,\\d+:\\d+:\\d+)*"},
            {"\\|"},
            {"\n", "%"},
            {"\r?\n"},
            {"\t"},
            {"^((?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?)::((?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?)$"},
            {"^(([01]?\\d\\d?|2[0-4]\\d|25[0-5])\\.){3}([01]?\\d\\d?|2[0-4]\\d|25[0-5])$"},
            {"^(?:[0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}$"},
            {"^INDEX ", "INDEX CONCURRENTLY "},
            {"_", " ", "", "\\\\_"},
            {"bar", ""},
            {"https?://[A-Za-z0-9.-]+(:[0-9]{1,5})?"},
            {"ore", ""},
            {"set (.+) experience to [\\d,]+ at -?\\d+/-?\\d+"},
            {"set (.+) to -?\\d+/-?\\d+"},
            {"sleep_([a-z]+)_(\\d+)\\.png"},
            {"stall", ""},
            {"uncut", ""},
            {"x"},
            {"~...~"},
            {"\n\\s*\n"},
            {"^[\\p{IsAlphabetic}\\p{IsDigit}\\p{Space}]+$"},
            {"[A-Za-z]{3,12}"},
            {"bans_\\d{6}"},
            {"daily_\\d{8}"},
            {"(?i)(?<![0-9a-f:])(?:(?:[0-9a-f]{1,4}:){3,7}[0-9a-f]{1,4}"
                + "|(?:[0-9a-f]{1,4}:){1,6}:(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,5})?|::[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,6})(?![0-9a-f:])",
                "[ip]"},
            {"(?<![0-9]|[0-9]\\.)(?:\\d{1,3}\\.){3}\\d{1,3}(?![0-9]|\\.[0-9])", "[ip]"},
            {"@...@|~...~", ""},
            {"~...~", ""},
            {"[^a-z0-9]", ""},
            {"hello", "*****"},
            {"a.b", "***"},
            {"(lol", "****"},
            {"c++", "***"},
    };

    /** Texts of the kinds the surveyed patterns meet. */
    static final String[] TEXTS = {"", " ", "a", "Uncut diamond", "uncut ruby", "UNCUT Uncut uncut sapphire", "bronze bar", "Iron ore",
        "rune 2-handed sword", "adamantite bar of bronze ore", "Mithril bar", "@red@Hello @gre@world~123~", "@@@@@", "~~~~~~~~~~",
        "a.b_c.d__e", "Make Cake.", "x_y_z", "fish stall", "100%", "it's \"quoted\"", "a/b//c/", "/a/b.c/../d", "/..", "/a/./b", "//x",
        "/back\\slash", "/ok?x=1", "192.168.0.1", "256.1.1.1", "1.2.3.4.5", "ip 10.0.0.255, 1.2.3 and 01.02.03.004", "0.0.0.0",
        "1:2:3:4:5:6:7:8", "::1", "fe80::1ff:fe23:4567:890a", "2001:db8::", "x 2001:DB8:0:0:8:800:200C:417A y", "1::", "::",
        "user@example.com", "a.b+c@d-e.co.uk", "bad@x", "http://host:8080", "https://a.b-c.d", "https://host:123456",
        "jdbc:postgresql://localhost:5432/fastrsc?ssl=true", "jdbc:postgresql://h/db", "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "abcDEF_123-xyz", "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopq", "sleep_word_12.png", "sleep__1.png", "name.conf", "a.conf.bak",
        "INDEX foo", " INDEX bar", "set Attack to 5/99", "set Hits experience to 1,234 at 10/-3", "12:3:4,5:6:7", "12:3:4,", "-42", "+7",
        "one two  three", "a, b ,c,,", ",,", "k=v=w", "a:b::c", "tab\there\t", "line1\nline2\r\nline3\n\n", "a\n \n\nb\n\t\nc",
        "a\u0085b\u2028c\u2029d\u000be\u000cf", "<script type=\"module\" src=\"/map/assets/index-abc.js\"></script>",
        "<SCRIPT SRC=\"assets/x.js\">", "caf\u00e9 na\u00efve", "\u00e9\u00c9", "\u0131\u0130\u017f\u212a", "\ud83d\ude00", "a\ud83d\ude00b \ud801\udc00",
        "\u4e2d\u6587 123", "\u0661\u0662", "hello Hello HELLO", "a.b axb a\nb", "(lol (lol", "c++ c+", "bans_202612", "daily_20261218",
        "Zezima", "a b", "a_b", "x", "xx", "1x2x3x", "a|b|c", "&nbsp;&nbsp;x", "%USERNAME% says hi", ": % %: % %", " % %", "abc", "ore bar stall"};

    /** {@link #esc} with a space as it is: these texts are full of them. */
    static String text(String s) {
        return esc(s).replace("\\u0020", " ");
    }

    static String spans(java.util.regex.Matcher m) {
        StringBuilder sb = new StringBuilder();
        for (int g = 0; g <= m.groupCount(); g++) {
            if (g > 0) {
                sb.append(';');
            }
            sb.append(m.start(g)).append(',').append(m.end(g));
        }
        return sb.toString();
    }

    static String thrown(Throwable e) {
        return "E:" + e.getClass().getSimpleName();
    }

    static String replaced(java.util.function.Supplier<String> f) {
        try {
            return "=" + text(f.get());
        } catch (RuntimeException | StackOverflowError e) {
            return thrown(e);
        }
    }

    static final int[] LIMITS = {-1, 0, 1, 2, 5};

    /**
     * A pattern's lines: {@code p}, then for each input an {@code m} (the whole input matching, and every find, each
     * with its groups' spans), an {@code r} for each replacement (replaceAll, replaceFirst) and an {@code s}
     * (a split at each of {@link #LIMITS}: the count and the pieces, each ended by a bar).
     */
    static void regexCase(Out o, String regex, int flags, List<String> inputs, List<String> replacements) {
        java.util.regex.Pattern p;
        try {
            p = java.util.regex.Pattern.compile(regex, flags);
        } catch (java.util.regex.PatternSyntaxException e) {
            o.line("p", flags, text(regex), "E", text(e.getDescription()), e.getIndex());
            return;
        } catch (RuntimeException | StackOverflowError e) {
            o.line("p", flags, text(regex), "X", e.getClass().getSimpleName(), 0);
            return;
        }
        o.line("p", flags, text(regex), "ok", p.matcher("").groupCount(), 0);
        for (String input : inputs) {
            String whole;
            StringBuilder found = new StringBuilder();
            try {
                java.util.regex.Matcher m = p.matcher(input);
                whole = m.matches() ? spans(m) : "-";
                m.reset();
                while (m.find()) {
                    found.append(spans(m)).append('/');
                }
            } catch (RuntimeException | StackOverflowError e) {
                whole = thrown(e);
            }
            o.line("m", text(input), whole, found);
            for (String replacement : replacements) {
                String all = replaced(() -> p.matcher(input).replaceAll(replacement));
                String first = replaced(() -> p.matcher(input).replaceFirst(replacement));
                if (flags == 0 && all.startsWith("=") && !all.equals("=" + text(input.replaceAll(regex, replacement)))) {
                    throw new IllegalStateException("String.replaceAll is not Matcher's for " + regex);
                }
                o.line("r", text(input), text(replacement), all, first);
            }
            List<Object> fields = new ArrayList<>(List.of("s", text(input)));
            int count = -1;
            String before = "";
            for (int limit : LIMITS) {
                String[] parts = flags == 0 ? input.split(regex, limit) : p.split(input, limit);
                if (!Arrays.equals(parts, p.split(input, limit))) {
                    throw new IllegalStateException("String.split is not Pattern's for " + regex);
                }
                StringBuilder joined = new StringBuilder();
                for (String part : parts) {
                    joined.append(text(part)).append('|');
                }
                // "=" for the pieces of the limit before.
                boolean same = parts.length == count && joined.toString().equals(before);
                fields.add(same ? "=" : parts.length);
                fields.add(same ? "" : joined);
                count = parts.length;
                before = joined.toString();
            }
            o.line(fields.toArray());
        }
    }

    static String pick(Random r, String... of) {
        return of[r.nextInt(of.length)];
    }

    static String randomClass(Random r) {
        StringBuilder sb = new StringBuilder("[");
        if (r.nextInt(4) == 0) {
            sb.append('^');
        }
        int n = 1 + r.nextInt(3);
        for (int i = 0; i < n; i++) {
            sb.append(pick(r, "a", "b", "c", "a-c", "b-c", "A-C", "0-9", "\\d", "\\w", "\\s", "\\W", "_", ".", "\\-", "\\\\", "\u00e9",
                    "\u00c0-\u00ff", "\ud83d\ude00", "\\n", "\\x41", "\\u00e9-\\u00ff", "[bc]", "[^a]", "&&[^b]", "&&[a-b]", "&&\\w", "^", "-",
                    "\\p{Alpha}", "\\p{IsAlphabetic}", "\\P{Lower}", "$", "|", "\\S", "\\D", "\\h", "\\v", "a-\\x63", "\\Qa-\\E"));
        }
        return sb.append(']').toString();
    }

    static String randomQuantifier(Random r) {
        String q = pick(r, "*", "+", "?", "*", "+", "?", "{2}", "{0,1}", "{1,2}", "{2,}", "{0}", "{1}", "{0,3}", "{3,5}");
        return q + pick(r, "", "", "", "?", "+");
    }

    static String randomAtom(Random r, int depth) {
        int k = r.nextInt(depth > 2 ? 22 : 34);
        if (k < 12) {
            return pick(r, "a", "a", "b", "b", "c", "ab", "bc", "abc", "A", "B", " ", "1", "_", "\u00e9", "\ud83d\ude00", "\u0301", "aa", "ba");
        } else if (k < 14) {
            return ".";
        } else if (k < 17) {
            return randomClass(r);
        } else if (k < 19) {
            return pick(r, "\\d", "\\w", "\\s", "\\W", "\\D", "\\S", "\\R", "\\h", "\\V", "\\p{Alpha}", "\\p{IsDigit}", "\\P{Space}",
                    "\\p{javaLowerCase}", "\\p{L}", "\\PL", "\\p{IsAlphabetic}", "\\p{Upper}", "\\p{Punct}");
        } else if (k < 21) {
            return pick(r, "^", "$", "\\b", "\\B", "\\A", "\\z", "\\Z", "^", "$", "\\b");
        } else if (k < 22) {
            return pick(r, "\\.", "\\x61", "\\u0062", "\\t", "\\n", "\\\\", "\\Qa.b\\E", "\\Q\\E", "\\0141", "\\cJ", "\\e", "\\1", "\\2",
                    "\\1", "\\k<n>", "(?i)", "(?m)", "(?s)", "(?-i)", "(?d)", "(?im-s)", "\\x{1F600}", "\\ud83d\\ude00", "\\$", "\\{", "{", "}", "]");
        }
        String inner = randomExpr(r, depth + 1);
        return pick(r, "(", "(", "(", "(", "(?:", "(?:", "(?<n>", "(?=", "(?!", "(?<=", "(?<!", "(?>", "(?i:", "(?s:", "(?-i:") + inner + ")";
    }

    static String randomExpr(Random r, int depth) {
        StringBuilder sb = new StringBuilder();
        int alternatives = r.nextInt(5) == 0 ? 2 + r.nextInt(2) : 1;
        for (int a = 0; a < alternatives; a++) {
            if (a > 0) {
                sb.append('|');
            }
            int terms = r.nextInt(alternatives > 1 ? 3 : 4) + (depth == 0 ? 1 : 0);
            for (int t = 0; t < terms; t++) {
                sb.append(randomAtom(r, depth));
                if (r.nextInt(3) == 0) {
                    sb.append(randomQuantifier(r));
                }
            }
        }
        return sb.toString();
    }

    static String randomInput(Random r, boolean loneSurrogates) {
        String[] pieces = {"a", "a", "a", "b", "b", "c", "ab", "abc", "aa", "A", "B", "C", " ", "1", "_", ".", "\n", "\r\n", "\r", "\u00e9", "\u00c9",
            "\ud83d\ude00", "\u0301", "\u0085", "\u2028", "-", "\\", "\t", "a.b", "$"};
        StringBuilder sb = new StringBuilder();
        int n = r.nextInt(9);
        for (int i = 0; i < n; i++) {
            if (loneSurrogates && r.nextInt(6) == 0) {
                sb.append(r.nextBoolean() ? '\ud83d' : '\ude00');
            } else {
                sb.append(pieces[r.nextInt(pieces.length)]);
            }
        }
        return sb.toString();
    }

    static final String[] REPLACEMENTS = {"", "x", "-", "$0", "[$0]", "<$1>", "$2$1", "$1$1", "\\$", "\\\\", "a\\$b\\\\c", "$", "\\", "$x", "${n}",
        "${m}", "${}", "${n", "${1}", "$10", "$3", "$9", "\ud83d\ude00$0", "\u00e9", "$0$0", "\\x", "a b"};

    private static void regex() throws IOException {
        Random r = new Random(11);
        try (Out o = new Out("regex.txt")) {
            List<String> texts = Arrays.asList(TEXTS);
            for (String[] row : SURVEYED) {
                int flags = row[0].startsWith("<script") ? java.util.regex.Pattern.CASE_INSENSITIVE : 0;
                regexCase(o, row[0], flags, texts, Arrays.asList(row).subList(1, row.length));
            }
            o.line("end", "surveyed");

            // Each line: a pattern, then the texts it is tried on.
            String[][] written = {
                {"", "", "a", "ab", "\ud83d\ude00", "a\ud83d\ude00"},
                {"x*", "", "x", "axxb", "xx", "\ud83d\ude00", "a\ud83d\ude00x", "\ud83d\ude00\ud83d\ude00"},
                {"a*?", "aaa", "", "baab"},
                {"(?=a)", "aaa", "bab", ""},
                {"(?<=a)", "aaa", "bab", "a\ud83d\ude00"},
                {"\\b", "ab cd", "", " ", "a", "a\u0301 b", "\u0301a", "e\u0301\u0301x", "\ud83d\ude00a", "1_ -"},
                {"\\B", "ab cd", "", " ", "a"},
                {"$", "a\n", "a\r\n", "a\n\n", "a\r", "a\u0085", "a\u2028", "a\u2029", "\n", "", "a\n\r", "\r\n", "a\rb"},
                {"a$", "a\n", "a\r\n", "a\n\n", "a\r", "a\u0085", "a\u2028", "ba", "a\nb", "a\r\n\n"},
                {"(?m)^a$", "a\na\r\na\ra\u0085a\u2028a", "a\n", "\na", "b\na\nb", "a\r\n"},
                {"(?m)^", "a\nb\n", "\n\n", "", "a\r\nb", "\r\n\r\n", "a\rb\r"},
                {"(?m)$", "a\nb\n", "\n\n", "", "a\r\nb", "\r\n\r\n"},
                {"(?md)^a$", "a\na\r\na", "a\r", "a\n"},
                {"(?d)a$", "a\n", "a\r\n", "a\r", "a\n\n", "a"},
                {"(?d).", "a\rb\n", "\u0085"},
                {"(?s).", "a\nb\r\n", "\ud83d\ude00"},
                {".", "a\nb\r\n\u0085\u2028\u2029\u000b", "\ud83d\ude00", "\ud83d\ude00\ud83d\ude00a"},
                {"\\Aa|a\\z|b\\Z", "aa", "aba", "ab\n", "b\na", "a"},
                {"\\R", "\r\n", "\r", "\n\r", "a\r\n\n\u0085\u2028\u000b\u000cb", "\r\r\n"},
                {"\\R{2}", "\r\n", "\n\n", "\r\n\r\n", "\r\r\n", "\n\r\n"},
                {"\\R+a", "\r\na", "\r\n\ra", "\n\na"},
                {"(?:\\R)\\n", "\r\n", "\r\n\n", "\n\n"},
                {"(a|ab)(c|bcd)(d*)", "abcd", "abcdd", "ac", "abc"},
                {"(a|ab)*c", "abac", "ababc", "aac", "abab"},
                {"(ab|a)(bc|c)?", "abc", "ab", "ac", "a"},
                {"(a*)*", "aa", "b", "", "aab"},
                {"(a*)+", "aa", "b", "", "aab"},
                {"(a?)*?b", "aab", "b", "ab"},
                {"(a|b)*", "abab", "", "abc", "ba"},
                {"(a)|(b)", "ab", "ba", "c"},
                {"(a)|b", "b", "ab"},
                {"(?:(a)|b)*", "ab", "ba", "aab", "b"},
                {"(?:(a)|(b))+", "ab", "ba", "aab", "b"},
                {"((a)|(b))+", "ab", "ba", "aab", "b"},
                {"(a(b)?)+", "aba", "abab", "a", "aab"},
                {"(a(b)?){2}", "aba", "abab", "aa", "aab"},
                {"(a(b)?){2,3}?", "aba", "abab", "aa", "aabab"},
                {"((a)|(b)){2}", "ab", "ba", "aa"},
                {"(a){0}b", "b", "ab"},
                {"(a){0,2}", "aaa", "", "a"},
                {"(a)*+a", "aaa", "a"},
                {"(a|ab)++c", "abc", "aabc", "ac"},
                {"(?>a|ab)c", "abc", "ac"},
                {"(?>a*)a", "aaa", "a"},
                {"a*+a", "aaa"},
                {"a?+a", "a", "aa"},
                {"a{2}+a", "aaa", "aa"},
                {"(|a)+", "aa", "", "b"},
                {"(a|)+", "aa", "", "b"},
                {"(a||b)+c", "abc", "c", "bac"},
                {"|a", "a", "", "ba"},
                {"a|", "a", "", "ba"},
                {"()", "ab", ""},
                {"()*", "ab", ""},
                {"(()|a)+", "aa", ""},
                {"(a|())+b", "aab", "b"},
                {"(?:)", "ab"},
                {"(a)(b)?", "a", "ab", "aab"},
                {"(a)(b)?\\2", "a", "abb", "ab"},
                {"(a)\\1", "aa", "a", "aaa", "aA"},
                {"(?i)(a)\\1", "aA", "Aa", "ab"},
                {"(?i)(\ud83d\ude00a)\\1", "\ud83d\ude00a\ud83d\ude00A", "\ud83d\ude00a\ud83d\ude00b"},
                {"(a)|\\1b", "b", "ab"},
                {"\\1(a)", "a", "aa"},
                {"(a*)b\\1", "aabaa", "aaba", "b", "aabaaa"},
                {"(?<n>a)\\k<n>", "aa", "a"},
                {"(?<n>a)(?<m>b)?", "ab", "a"},
                {"(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\\10", "abcdefghijj", "abcdefghija0"},
                {"(a)\\10", "aa0", "aa"},
                {"\\5", "a", ""},
                {"(?i)abc", "ABC", "aBc", "abd", "\u00c9"},
                {"(?i)\u00e9", "\u00c9", "\u00e9", "e"},
                {"(?i)[a-c]+", "AbC", "abcd", "D"},
                {"(?i)[^a-c]+", "AbCdE", "xyz"},
                {"(?i)[k-m\u00e0-\u00e5]", "K\u212a", "L", "\u00c0\u00e0", "\u00c5"},
                {"(?i)[\u00e0-\u00e5]", "\u00c0\u00e0\u00c5"},
                {"(?i)[A-C]", "abc", "ABC"},
                {"(?i)[_-z]", "A", "a", "^", "`"},
                {"(?i)[@-G]", "a", "g", "h", "@", "`"},
                {"(?i)[k]", "K\u212a", "k"},
                {"(?i)k", "K\u212a", "k"},
                {"(?i)s", "S\u017f", "s"},
                {"(?i)a(?-i)b", "Ab", "AB", "ab"},
                {"a(?i)b|c", "aB", "C", "c", "AB"},
                {"(a(?i)b)c", "aBc", "aBC", "abc"},
                {"(?i:a)b", "Ab", "AB"},
                {"(?i)\\p{Lower}+", "abcABC", "\u00e9"},
                {"(?i)\\p{Upper}", "aA1"},
                {"[a-c&&[^b]]+", "abcabc", "aacc"},
                {"[a-c&&b-d]+", "abcd"},
                {"[a&&b]", "a", "b"},
                {"[a&&[ab]c]", "a", "b", "c"},
                {"[x\\d&&\\w]", "x", "1", "_"},
                {"[abc&&]", "a"},
                {"[\\dx&&]", "x"},
                {"[&&a]", "a", "&"},
                {"[a&b]", "a", "&", "b"},
                {"[a&&&b]", "a", "&", "b"},
                {"[a[b[c]]]+", "abcd"},
                {"[^a[b]]+", "abcd"},
                {"[[^a]b]+", "abcd"},
                {"[^[a]b]+", "abcd"},
                {"[a-]+", "a-b"},
                {"[-a]+", "a-b"},
                {"[a-c-e]+", "abcde-"},
                {"[]a]+", "]a["},
                {"[^]a]+", "]ab["},
                {"[a\\]]+", "]a["},
                {"[\\Qa]\\E]+", "a]b"},
                {"[.$^|?*+(){}]+", ".$^|?*+(){}a"},
                {"[\\w&&[^\\d_]]+", "ab1_cd\u00e9"},
                {"[\\x41-\\x43]+", "ABCD"},
                {"[\\0101-\\0103]+", "ABCD"},
                {"[\\t-\\r]+", "\t\n\u000b\f\r "},
                {"[\\v-\\r]", "\u000b\f\r\n"},
                {"[\\v]", "\u000b\n\u0085\u2028"},
                {"[\ud83d\ude00-\ud83d\ude0f]+", "\ud83d\ude00\ud83d\ude05\ud83d\ude10", "\ud83d"},
                {"[^\ud83d\ude00]", "\ud83d\ude00a\ud83d\ude01"},
                {"[\\x{1F600}-\\x{1F60F}]", "\ud83d\ude00"},
                {"[\u00e9\ud83d\ude00]", "\u00e9\ud83d\ude00e"},
                {"[^a]", "\ud83d\ude00", "a\ud83d\ude00"},
                {"\\W", "\ud83d\ude00", "a \u00e9"},
                {"(?<=\\W)a", "\ud83d\ude00a", " a", "aa"},
                {"(?<=.)a", "\ud83d\ude00a", "ba", "a"},
                {"(?<=\\p{IsAlphabetic})a", "\ud801\udc00a", "\u00e9a", "1a"},
                {"(?<=\ud801\udc00)a", "\ud801\udc00a"},
                {"(?<![\ud801\udc00])a", "\ud801\udc00a", "ba"},
                {"(?<=a)b|\ud83d\ude00", "ab\ud83d\ude00", "\ud83d\ude00b"},
                {"(?<=[^b])\ud83d\ude00", "a\ud83d\ude00", "\ud83d\ude00\ud83d\ude00"},
                {"(?<=a|bc)d", "ad", "bcd", "cd"},
                {"(?<=a{1,3})b", "aaab", "b", "ab"},
                {"(?<=a*)b", "aab", "b"},
                {"(?<=a+)b", "aab", "b"},
                {"(?<=a*b*)c", "abc", "c"},
                {"(?<=a+b+)c", "abc", "aabbc", "c"},
                {"(?<=(a))b", "ab"},
                {"(?<=(a)|b)c", "ac", "bc"},
                {"(?<=^a)b", "ab", "aab"},
                {"(?<=a$)", "a", "a\n"},
                {"(?<=\\b)a", "a a", "ba"},
                {"(?<=a(?=b))b", "ab", "ac"},
                {"(?<=(?<=a)b)c", "abc", "bc"},
                {"(?<!a)b", "ab", "b", "cb"},
                {"(?<!^)a", "aa", "a"},
                {"(?<=ab?)c", "ac", "abc", "bc"},
                {"(?<=(ab)*)c", "ababc"},
                {"(?<=a.)c", "abc", "a\nc"},
                {"(?<=\\1)(a)", "aa"},
                {"(?<=\\Ra)b", "\r\nab", "\nab"},
                {"(?=(a))a", "aa"},
                {"(?=(a+))a*b\\1", "aaba", "aabaa"},
                {"(?!a).", "ab", "a"},
                {"(?!(a))b", "b"},
                {"a(?!b)|ab(?=c)", "ab", "abc", "ac"},
                {"(?=a)*a", "a"},
                {"(?=a)+a", "a"},
                {"(?!a){2}b", "b"},
                {"(?<=a)?b", "ab", "b"},
                {"^*a", "a"},
                {"$?a", "a"},
                {"\\b+a", "a"},
                {"(^a)+", "aa"},
                {"(?:^a|b)+", "abab", "bab"},
                {"(a|^)b", "b", "ab", "cb"},
                {"a{0}", "aa", ""},
                {"a{1,}", "aa", ""},
                {"a{2,3}?", "aaaa"},
                {"a{,2}", "a{,2}", "aa"},
                {"a{", "a{"},
                {"a{1", "a{1"},
                {"a{1,2", "a"},
                {"a{2,1}", "a"},
                {"a{99999999999}", "a"},
                {"a{2147483647}", "a"},
                {"a{1}{2}", "aa", "a"},
                {"a**", "aa"},
                {"a*{2}", "aa"},
                {"{2}", "{2}", ""},
                {"x{2}{3}", "xxxxxx", "xx"},
                {"a{0,1}?b", "ab", "b"},
                {"(a){0,1}b", "ab", "b"},
                {"(a){1}", "a"},
                {"(a){1,1}?", "a"},
                {"(ab){2}c", "ababc", "abc"},
                {"(a|b){2}c", "abc", "bbc", "ac"},
                {"(a+){2}", "aaa", "a"},
                {"(a+?){2}", "aaa", "a"},
                {"(a+)+b", "aaab", "aaa"},
                {"(.*)*b", "aab", "aaa"},
                {"(a*)*+b", "aab"},
                {"(a{2}|a)*b", "aaab", "aaaa"},
                {"(a|aa)+?b", "aaab"},
                {"((a)|b)*?c", "abc"},
                {"(a(?=b)|b)*", "abab", "aab"},
                {"(?:a(b)?)*c", "abac", "aabc"},
                {"(?:(a)|(b)|(c))*", "abc", "cba", "acb"},
                {"(a)?(b)?(c)?", "ac", "b", ""},
                {"(a)?+a", "a", "aa"},
                {"(a)??a", "a", "aa"},
                {"(a)*?a", "a", "aaa"},
                {"(a)+?", "aaa"},
                {"(a){2,}?b", "aaab", "ab"},
                {"(ab|a)*?b", "abab", "aab"},
                {"(.)(.)(.)", "ab\ud83d\ude00", "\ud83d\ude00\ud83d\ude00\ud83d\ude00", "ab"},
                {"(.)\\1", "\ud83d\ude00\ud83d\ude00", "aa", "\ud83d\ude00\ud83d\ude01"},
                {"\ud83d\ude00+", "\ud83d\ude00\ud83d\ude00", "\ud83d"},
                {"\ud83d\ude00?a", "\ud83d\ude00a", "a"},
                {"a\ud83d\ude00b", "a\ud83d\ude00b", "ab"},
                {"abc\ud83d\ude00", "abc\ud83d\ude00", "xabc\ud83d\ude00abc\ud83d\ude00"},
                {"\\x{1F600}a", "\ud83d\ude00a"},
                {"\\ud83d\\ude00", "\ud83d\ude00"},
                {"a\\x{1F600}bc", "a\ud83d\ude00bc"},
                {"(?i)a\ud83d\ude00B", "A\ud83d\ude00b"},
                {"(?i)\u00e9a", "\u00c9A", "\u00e9A"},
                {"abcd", "abcabcd", "abcd", "abc"},
                {"abab", "abababab", "aabab"},
                {"abcd(e|f)", "abcde abcdf abcd"},
                {"\\Qa.b\\E", "a.b", "axb"},
                {"\\Qa\\E*", "aaa", ""},
                {"\\Q1\\E", "1"},
                {"\\x4\\Q1\\E", "A", "\u00041"},
                {"\\Qab", "ab"},
                {"ab\\E", "ab"},
                {"\\Q\\\\E", "\\"},
                {"\\Q$1\\E|\\Q[\\E", "$1[", "1"},
                {"a\\Q\\Eb", "ab"},
                {"\\Qa\\Eb\\Qc\\E", "abc"},
                {"\\0", "\0"},
                {"\\07", "\u0007"},
                {"\\0377", "\u00ff"},
                {"\\0477", "'7"},
                {"\\08", "\0"},
                {"\\x4", "A"},
                {"\\x{}", "a"},
                {"\\x{110000}", "a"},
                {"\\x{41", "A"},
                {"\\u00e", "a"},
                {"\\u00e9", "\u00e9"},
                {"\\cA", "\u0001", "A"},
                {"\\c", "c"},
                {"\\a\\e\\f\\t\\n\\r", "\u0007\u001b\f\t\n\r"},
                {"\\h+", " \t\u00a0\u2003x"},
                {"\\H+", " \tab"},
                {"\\v+", "\n\u000b\f\r\u0085\u2028x"},
                {"\\V+", "ab\n"},
                {"\\s+", " \t\n\u000b\f\r\u0085\u00a0x"},
                {"\\S+", "ab \u00a0c"},
                {"\\w+", "ab_1\u00e9\u0661x"},
                {"\\d+", "12\u0661\u0662"},
                {"\\p{Alpha}+", "ab\u00e9"},
                {"\\p{IsAlphabetic}+", "ab\u00e9\u4e2d\ud801\udc001"},
                {"\\p{IsLetter}+\\p{IsDigit}*", "a\u00e9\u06611x"},
                {"\\p{IsWhite_Space}+", " \u00a0\u2003\u0085\tx"},
                {"\\p{IsUppercase}\\p{IsLowercase}", "Ab", "\u00c9\u00e9", "aB"},
                {"\\p{javaWhitespace}+\\p{javaSpaceChar}", " \u00a0", "\t "},
                {"\\p{javaLetterOrDigit}+", "a1\u0661_"},
                {"\\p{Punct}+", "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~a"},
                {"\\p{Graph}+\\p{Blank}\\p{Cntrl}", "a! \u0001", "a\t\u007f"},
                {"\\p{XDigit}+\\p{Print}", "0aFg ", "fz"},
                {"\\p{Alnum}+\\p{ASCII}\\p{L1}", "a1 \u00ff", "a\u0100\u00ff"},
                {"\\p{Digit}\\p{Lower}\\p{Upper}\\p{Space}", "1aA ", "1aA\u00a0"},
                {"\\pL\\PL", "a1", "1a"},
                {"\\P{Alpha}+", "12ab", "\ud83d\ude00"},
                {"[\\p{Alpha}&&[^a]]+", "abc"},
                {"\\p{IsAlpha}\\p{IsAlnum}\\p{IsSpace}", "\u00e9\u0661\u00a0"},
                {"\\p{Mn}+", "a\u0301\u0302"},
                {"a\\b", "a", "ab", "a\u0301"},
                {"\\ba\\b", "a\u0301 a", "\u0301a"},
                {"\\b\\d+\\b", "12 a34 56b 7"},
                {"\\b.", "\u00e9a", "a\u00e9"},
                {"(", "a"},
                {")", "a"},
                {"(a", "a"},
                {"a)", "a"},
                {"[", "a"},
                {"[a", "a"},
                {"[]", "a"},
                {"[^]", "a"},
                {"[b-a]", "a"},
                {"[a-\\d]", "a"},
                {"[\\d-a]+", "1-a"},
                {"[a-[b]]+", "a-b"},
                {"*", "a"},
                {"+a", "a"},
                {"?", "a"},
                {"a|*", "a"},
                {"(*)", "a"},
                {"\\", "a"},
                {"a\\", "a"},
                {"\\q", "q"},
                {"\\i", "i"},
                {"[\\b]", "b"},
                {"[\\B]", "B"},
                {"[\\A]", "A"},
                {"[\\z]", "z"},
                {"[\\R]", "R"},
                {"[\\1]", "1"},
                {"\\k", "k"},
                {"\\k<x>", "k"},
                {"\\k<1>", "k"},
                {"(?<1a>a)", "a"},
                {"(?<a", "a"},
                {"(?<n>a)(?<n>b)", "ab"},
                {"(?", "a"},
                {"(?a)", "a"},
                {"(?i", "a"},
                {"(?i-)", "a"},
                {"(?-)a", "a"},
                {"(?i-m:a)", "A"},
                {"(?$a)", "a"},
                {"(?@a)", "a"},
                {"(?:a", "a"},
                {"(?=a", "a"},
                {"(?<=a", "a"},
                {"(?<=a*?)b", "ab"},
                {"(?<=(a)+)b", "ab"},
                {"(?<=(a|b)*)c", "abc"},
                {"(?<=\\1)a(a)", "aa"},
                {"(?<=a{2,})b", "aab"},
                {"(?<=(?:a|bb){2})c", "abbc", "aac", "bbc"},
                {"(?<=a?+)b", "ab"},
                {"(?<=(?>a|b))c", "ac"},
                {"\\p", "p"},
                {"\\p{", "p"},
                {"\\p{}", "p"},
                {"]", "]"},
                {"}", "}"},
                {"a]b}c", "a]b}c"},
                {"a\0b", "a\0b"},
                {"\0", "\0", ""},
                {"\0*", "\0\0"},
                {"[\0]", "\0"},
                {" a ", " a "},
                {"#a", "#a"},
                {"a-b", "a-b"},
                {"a&&b", "a&&b"},
                {"a^b", "a^b"},
                {"a$b", "a$b", "a\nb"},
                {"^^a$$", "a", "a\n"},
                {"(?:a|b|c|d|e|f|g|h|i|j|k|l)+", "abcdefghijkl", "lkjihgfedcbam"},
                {"(?:[ab]|[bc]|[cd])+d", "abcd", "abcbcbcd"},
                {"(a|b|ab|ba)+$", "abbaab", "abbaabc"},
                {"(x+x+)+y", "xxxxxxxxxxy", "xxxxxxxxxxxx"},
                {"(?:a?){8}a{8}", "aaaaaaaa", "aaaaaaaaaaaa"},
                {"(a?)*?$", "aaa"},
                {"(a{0,2})*b", "aaaab", "aaaa"},
                {"((a)*)*", "aaa", ""},
                {"((a)|(b))*?\\2\\3", "abab", "aa"},
                {"(a)(?=(b))?", "ab", "a"},
                {"(a)(?!(b))?c", "ac"},
            };
            List<String> some = Arrays.asList("", "x", "[$0]", "<$1>", "$2$1", "\\$", "$", "\\", "$x", "${n}", "$10", "\ud83d\ude00$0");
            for (String[] row : written) {
                regexCase(o, row[0], 0, Arrays.asList(row).subList(1, row.length), some);
            }
            regexCase(o, "a.b$", java.util.regex.Pattern.DOTALL | java.util.regex.Pattern.MULTILINE, List.of("a\nb\na\rb", "A\nB"), some);
            regexCase(o, "^a.b$", java.util.regex.Pattern.UNIX_LINES | java.util.regex.Pattern.MULTILINE, List.of("a\rb\na\nb", "a\u0085b"), some);
            regexCase(o, "[a-c]\u00e9k", java.util.regex.Pattern.CASE_INSENSITIVE, List.of("B\u00c9K", "b\u00e9\u212a", "C\u00e9k"), some);
            regexCase(o, "a(?-i)b", java.util.regex.Pattern.CASE_INSENSITIVE, List.of("Ab", "AB"), some);
            for (String quoted : new String[] {"", "a", "a.b", "\\E", "\\Q", "a\\Eb\\E", "\\", "\\\\E", "$1", "[a]", "1", "\\E1", "\ud83d\ude00", "a\\"}) {
                o.line("q", text(quoted), text(java.util.regex.Pattern.quote(quoted)), text(java.util.regex.Matcher.quoteReplacement(quoted)));
                List<String> inputs = List.of(quoted, "x" + quoted + quoted + "y", "a.b", "axb", "\\", "Q");
                regexCase(o, java.util.regex.Pattern.quote(quoted), 0, inputs, List.of("-", java.util.regex.Matcher.quoteReplacement(quoted)));
                regexCase(o, java.util.regex.Pattern.quote(quoted) + "+", 0, inputs, List.of("-"));
            }
            o.line("end", "written");

            for (int i = 0; i < 2600; i++) {
                String regex = randomExpr(r, 0);
                int flags = 0;
                if (r.nextInt(6) == 0) {
                    flags = new int[] {java.util.regex.Pattern.CASE_INSENSITIVE, java.util.regex.Pattern.MULTILINE, java.util.regex.Pattern.DOTALL,
                        java.util.regex.Pattern.UNIX_LINES, java.util.regex.Pattern.CASE_INSENSITIVE | java.util.regex.Pattern.MULTILINE,
                        java.util.regex.Pattern.UNIX_LINES | java.util.regex.Pattern.MULTILINE}[r.nextInt(6)];
                }
                List<String> inputs = new ArrayList<>();
                for (int k = 0; k < 5; k++) {
                    inputs.add(randomInput(r, k == 4));
                }
                regexCase(o, regex, flags, inputs, List.of(REPLACEMENTS[r.nextInt(REPLACEMENTS.length)]));
            }
            o.line("end", "generated");

            // Characters and pieces of syntax in any order: most of these are no pattern.
            String[] soup = {"(", ")", "[", "]", "{", "}", "*", "+", "?", "|", "^", "$", ".", "\\", "a", "b", "1", "2", ",", "-", "&", ":", "=",
                "!", "<", ">", "\\d", "\\b", "i", "Q", "E", "\\Q", "\\E", "(?", "(?:", "(?<", "[^", "&&", "{1", "{1,", "\\x", "\\u", "\\0", "\\c",
                "\\k<", "n>", "\\1", "\u00e9", "\ud83d\ude00"};
            for (int i = 0; i < 1500; i++) {
                StringBuilder sb = new StringBuilder();
                int n = 1 + r.nextInt(7);
                for (int k = 0; k < n; k++) {
                    sb.append(soup[r.nextInt(soup.length)]);
                }
                regexCase(o, sb.toString(), 0, List.of(randomInput(r, false), "ab1"), List.of("$1"));
            }
            o.line("end", "soup");

            String[] targets = {"", "a", "ab", "aa", ".", "$", "\\", "\u00e9", "\ud83d\ude00", " ", "a.b", "_"};
            for (int i = 0; i < 400; i++) {
                String s = i < TEXTS.length ? TEXTS[i] : randomInput(r, false);
                String target = i < TEXTS.length ? targets[1 + i % (targets.length - 1)] : targets[r.nextInt(targets.length)];
                String with = pick(r, "", "x", "$1", "\\", "aa", "\u00e9", "\ud83d\ude00", "a");
                o.line("lit", text(s), text(target), text(with), text(s.replace(target, with)));
            }
        }
    }

    // ---- splitting text, and the messages of the number parsers' exceptions

    static String message(Runnable f) {
        try {
            f.run();
            return "ok";
        } catch (RuntimeException e) {
            return "E:" + esc(e.getMessage());
        }
    }

    private static void text() throws IOException {
        Random r = new Random(9);
        try (Out o = new Out("text.txt")) {
            String[] fixed = {"", ",", ",,", "a", "a,", ",a", "a,b", "a,,b,,", ",,a", " , ", "a,b,c,,,", "\u00e9,\ud83d\ude00,", "a\tb\t",
                "key: value", "db_host: localhost:3306", "a: b #", "# a: b", "a#b#", "###", "a:b:c:d", ":"};
            String delimiters = ",#:\t";
            for (int i = 0; i < 700; i++) {
                String s;
                if (i < fixed.length) {
                    s = fixed[i];
                } else {
                    StringBuilder sb = new StringBuilder();
                    String alphabet = "ab,#:\t \u00e9";
                    int len = r.nextInt(12);
                    for (int j = 0; j < len; j++) {
                        sb.append(alphabet.charAt(r.nextInt(alphabet.length())));
                    }
                    s = sb.toString();
                }
                for (int d = 0; d < delimiters.length(); d++) {
                    String[] parts = s.split(delimiters.substring(d, d + 1));
                    StringBuilder joined = new StringBuilder();
                    for (String part : parts) {
                        joined.append(esc(part)).append('|');
                    }
                    o.line("split", esc(s), (int) delimiters.charAt(d), parts.length, joined);
                }
            }
            String[] texts = {"", "\n", "\r", "\r\n", "a", "a\n", "a\r", "a\r\n", "a\n\n", "a\n\r", "a\r\r\n", "\n\na", "a\nb", "a\rb",
                "a\r\nb\n", "one\r\ntwo\n", " \n ", "a\u2028b\u0085c\u000bd\u000ce"};
            for (int i = 0; i < 500; i++) {
                String s;
                if (i < texts.length) {
                    s = texts[i];
                } else {
                    StringBuilder sb = new StringBuilder();
                    String alphabet = "ab\n\r \u00e9";
                    int len = r.nextInt(14);
                    for (int j = 0; j < len; j++) {
                        sb.append(alphabet.charAt(r.nextInt(alphabet.length())));
                    }
                    s = sb.toString();
                }
                List<String> lines = new ArrayList<>();
                try (java.io.BufferedReader in = new java.io.BufferedReader(new java.io.StringReader(s))) {
                    for (String line = in.readLine(); line != null; line = in.readLine()) {
                        lines.add(line);
                    }
                }
                Path file = Files.createTempFile("lines", ".txt");
                Files.writeString(file, s);
                if (!Files.readAllLines(file).equals(lines)) {
                    throw new IllegalStateException("readAllLines and readLine differ on " + esc(s));
                }
                Files.delete(file);
                StringBuilder joined = new StringBuilder();
                for (String line : lines) {
                    joined.append(esc(line)).append('|');
                }
                o.line("lines", esc(s), lines.size(), joined);
            }
            String[] numbers = {"", " ", "  ", "\t", "0", "-0", "+", "-", "++5", "+-5", "-+5", "640.0", "0x10", "0x", "0X", "#", "0xZZ",
                "08", "-08", "-0x-5", "0x+5", "#-1", "0-1", "99999999999", "-99999999999", "99999999999999999999",
                "-99999999999999999999", "0x8000000000000000", "-0x8000000000000001", "0x100000000", "1 ", " 1", "abc", "1e", "1e3",
                "0x1p3", "NaNx", "NaN", "1d ", "2f", "\u0661", "\u00e9", "true", "1_0", "0777777777777777777777777", "-#", "+#g", "-0",
                "+0x", "\"", "\\"};
            for (int i = 0; i < 500; i++) {
                String s;
                if (i < numbers.length) {
                    s = numbers[i];
                } else {
                    StringBuilder sb = new StringBuilder();
                    String alphabet = "+-0123456789abxX#. e";
                    int len = r.nextInt(8);
                    for (int j = 0; j < len; j++) {
                        sb.append(alphabet.charAt(r.nextInt(alphabet.length())));
                    }
                    s = sb.toString();
                }
                String t = s;
                o.line("message", esc(t), message(() -> Integer.parseInt(t)), message(() -> Long.parseLong(t)),
                        message(() -> Integer.decode(t)), message(() -> Long.decode(t)), message(() -> Double.parseDouble(t)),
                        message(() -> Integer.parseInt(t, 16)));
            }
        }
    }
}
