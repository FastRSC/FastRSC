package fastrsc.sandbox.conformance;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.SplittableRandom;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.zip.Deflater;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipOutputStream;

/**
 * What the world relies on of the class library, printed one check a line: run on the JVM and in the WebAssembly class
 * library, the two outputs must be the same. Hash orders, record hashes, number formatting, sorting, digests, random
 * streams, zip and gzip, regular expressions and floating point: what the world uses of each. Math's transcendental
 * functions are not checked: the JDK lets them differ by an ulp from platform to platform, the JVM's own included. Not
 * checked, as the world does not use them: {@code %e} and {@code %g} formats, which TeaVM's Formatter lacks; {@code BigInteger.hashCode}, which
 * differs; {@code Double.toString} at the edges of the range (TeaVM writes {@code 1.0E23} as {@code 9.999999999999999E22}
 * and {@code Double.MIN_VALUE} with 16 digits, not the shortest); DecimalFormat's rounding of fraction digits (the JDK
 * rounds the double's exact binary value, TeaVM its shortest decimal); and the case mappings of SpecialCasing.txt ({@code "ß".toUpperCase()} is {@code "SS"} on the JDK), which
 * TeaVM's String maps a char at a time.
 */
public final class Conformance {

    record Point(int x, int y) {}

    /** A TreeMap subclass whose views are its own, as the world's player cache's are. */
    static final class Cache extends TreeMap<String, Object> {
        @Override
        public Set<String> keySet() {
            return navigableKeySet();
        }

        @Override
        public java.util.NavigableSet<String> navigableKeySet() {
            return Collections.unmodifiableNavigableSet(super.navigableKeySet());
        }

        @Override
        public java.util.Collection<Object> values() {
            return Collections.unmodifiableCollection(super.values());
        }
    }

    record Named(String name, long id, boolean on) {}

    private Conformance() {}

    public static void main(String[] args) throws Exception {
        for (String line : run()) {
            System.out.println(line);
        }
        // The host learns the program is done by its exit: its event loop outlives a main that returned.
        System.exit(0);
    }

    public static List<String> run() throws Exception {
        List<String> out = new ArrayList<>();
        check(out, "hashmap-int", () -> {
            Map<Integer, Integer> m = new HashMap<>();
            Random r = new Random(1);
            for (int i = 0; i < 500; i++) {
                m.put(r.nextInt(100_000) - 50_000, i);
            }
            for (int i = 0; i < 100; i++) {
                m.remove(r.nextInt(100_000) - 50_000);
            }
            return m.toString();
        });
        check(out, "hashmap-string", () -> {
            Map<String, Integer> m = new HashMap<>();
            for (int i = 0; i < 300; i++) {
                m.merge("k" + (i * 7919 % 1000), i, Integer::sum);
                m.computeIfAbsent("c" + i % 37, k -> k.length());
            }
            return m.keySet().toString();
        });
        check(out, "hashset-records", () -> {
            Set<Object> s = new HashSet<>();
            for (int i = 0; i < 200; i++) {
                s.add(new Point(i % 17, i * 31 % 23));
                s.add(new Named("n" + i % 13, i * 1_000_000_007L, i % 2 == 0));
            }
            return s.toString();
        });
        check(out, "record-hashes", () -> new Point(3, 4).hashCode() + " " + new Named("a", 5, true).hashCode() + " "
                + new Named(null, -1, false).hashCode() + " " + new Point(3, 4));
        check(out, "linkedhashmap-access", () -> {
            Map<Integer, Integer> m = new LinkedHashMap<>(16, 0.75f, true);
            for (int i = 0; i < 50; i++) {
                m.put(i * 13 % 50, i);
                m.get(i * 7 % 50);
            }
            return m.keySet().toString();
        });
        check(out, "map-of", () -> new TreeMap<>(Map.of("a", 1, "b", 2, "c", 3)) + " " + new TreeSet<>(Set.of(5, 3, 9)));
        check(out, "treemap", () -> {
            TreeMap<String, Integer> m = new TreeMap<>();
            for (int i = 0; i < 40; i++) {
                m.put("t" + i * 37 % 41, i);
            }
            StringBuilder b = new StringBuilder();
            for (String k : m.keySet()) {
                b.append(k).append(',');
            }
            for (String k : m.navigableKeySet()) {
                b.append(k).append(';');
            }
            for (String k : m.descendingKeySet()) {
                b.append(k).append('.');
            }
            b.append(m.headMap("t20")).append(m.tailMap("t30", false).keySet()).append(m.firstEntry()).append(m.ceilingKey("t15"));
            return b.toString();
        });
        check(out, "treemap-subclass", () -> {
            Cache c = new Cache();
            for (int i = 0; i < 20; i++) {
                c.put("q" + i * 7 % 20, i);
            }
            StringBuilder b = new StringBuilder();
            for (String k : c.keySet()) {
                b.append(k).append(',');
            }
            c.entrySet().removeIf(e -> e.getKey().endsWith("3"));
            for (Object v : c.values()) {
                b.append(v).append(';');
            }
            return b.append(c).append(c.headMap("q5").keySet()).append(c.descendingMap()).append(c.descendingKeySet())
                    .append(c.tailMap("q2", true).navigableKeySet()).toString();
        });
        check(out, "sort-stable", () -> {
            List<int[]> l = new ArrayList<>();
            Random r = new Random(7);
            for (int i = 0; i < 400; i++) {
                l.add(new int[] {r.nextInt(10), i});
            }
            l.sort(Comparator.comparingInt(a -> a[0]));
            List<Integer> order = new ArrayList<>();
            for (int[] a : l) {
                order.add(a[1]);
            }
            Integer[] boxed = order.toArray(Integer[]::new);
            Arrays.sort(boxed, Comparator.comparingInt(i -> i % 7));
            Collections.shuffle(order, new Random(3));
            return order + " " + Arrays.toString(boxed);
        });
        check(out, "doubles", () -> {
            StringBuilder b = new StringBuilder();
            double[] ds = {0.1, 1.0 / 3, 2.0 / 3, 1e-7, 1e21, 123456789.125, -0.0, 100, 1.5e-300, Math.PI, Math.E, 0.30000000000000004,
                    4.35, 2.675, 1e7, 12.25, -0.004, -2.5, 0.125, 1234.5};
            for (double d : ds) {
                b.append(d).append(' ').append((float) d).append(' ').append(String.format("%.2f", d)).append(' ')
                        .append(String.format("%.0f", d)).append(' ').append(Math.round(d)).append(' ').append(Double.toString(d * 3))
                        .append('|');
            }
            b.append(String.format("%,d %05d %x %s %-6s| %8.3f %,.2f %04X %016x %,.1f", 1234567, 42, 255, "s", "ab", 3.14159, 12345.678, 0xbeef,
                    -2L, 9876543.25));
            b.append(Double.parseDouble("0.1") + Double.parseDouble("1e-5") + Float.parseFloat("3.4"));
            return b.toString();
        });
        check(out, "numberformat", () -> {
            java.text.DecimalFormat df = new java.text.DecimalFormat("0");
            StringBuilder b = new StringBuilder();
            for (double d : new double[] {0.5, 1.5, 2.5, 1023.5, 0.125, 7.49, 1e6 / 3}) {
                b.append(df.format(d)).append(' ');
            }
            for (int i : new int[] {0, 999, 1000, -1234567, Integer.MAX_VALUE}) {
                b.append(java.text.NumberFormat.getNumberInstance(java.util.Locale.US).format(i)).append(' ');
            }
            return b.toString();
        });
        check(out, "math", () -> {
            StringBuilder b = new StringBuilder();
            for (double x : new double[] {0.5, 1.7, 2.9, 10.25, 123.456, 1e-3, -7, 3}) {
                b.append(Double.doubleToLongBits(Math.sqrt(x))).append(',').append(Double.doubleToLongBits(Math.pow(x, 2)))
                        .append(',').append(Double.doubleToLongBits(Math.pow(2, x))).append(',')
                        .append(Double.doubleToLongBits(Math.floor(x * 7.3))).append(',').append(Math.round(x * 2.5)).append(',')
                        .append(Double.doubleToLongBits(Math.sqrt(Math.pow(x - 3, 2) + Math.pow(x + 4, 2)))).append(';');
            }
            return b.toString();
        });
        check(out, "random", () -> {
            Random r = new Random(42);
            SplittableRandom s = new SplittableRandom(42);
            return r.nextInt() + " " + r.nextInt(1000) + " " + r.nextLong() + " " + r.nextDouble() + " " + r.nextGaussian() + " "
                    + r.nextBoolean() + " " + s.nextLong() + " " + s.nextLong() + " " + r.nextFloat()
                    + " " + r.nextInt(5, 10) + " " + r.nextInt(7) + " " + r.nextInt(64) + " " + r.nextLong(1000) + " "
                    + r.nextLong(-5, 1L << 40) + " " + r.nextGaussian() + " " + r.nextGaussian();
        });
        check(out, "digests", () -> {
            byte[] data = "the quick brown fox".repeat(100).getBytes(StandardCharsets.UTF_8);
            StringBuilder b = new StringBuilder();
            for (String a : new String[] {"SHA-256", "SHA-1", "MD5"}) {
                b.append(a).append('=').append(java.util.HexFormat.of().formatHex(MessageDigest.getInstance(a).digest(data))).append(' ');
            }
            return b.toString();
        });
        check(out, "biginteger", () -> {
            BigInteger m = new BigInteger("c7a1f0e3b5d2a49d7f3ebd0dd6d40e0a8d72c3a1bb4c5d6e7f8091a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e7", 16);
            return new BigInteger("123456789abcdef", 16).modPow(BigInteger.valueOf(65537), m).toString(16) + " "
                    + new BigInteger(1, new byte[] {-1, 2, 3}).multiply(BigInteger.TEN.pow(30));
        });
        check(out, "strings", () -> "Hello, World".hashCode() + " " + "a,b,,c,".split(",").length + " "
                + Arrays.toString("x1y22z333".split("\\d+")) + " " + "Some Text here".replaceAll("[aeiou]", "_") + " "
                + "Äöü".toUpperCase() + " " + "MiXeD".toLowerCase() + " " + String.join("|", List.of("a", "b")) + " "
                + Character.isLetterOrDigit('_') + Character.isWhitespace(' ') + " " + "abc".compareTo("abd") + " "
                + String.valueOf(new char[] {'h', 'i'}) + " " + "@red@text".matches("@[a-z]{3}@.*") + " " + Integer.toHexString(-5)
                + " " + Long.toString(Long.MIN_VALUE, 36) + " " + Integer.parseInt("-0042") + " " + "  trim\t".strip());
        check(out, "gzip", () -> {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            try (GZIPOutputStream g = new GZIPOutputStream(b)) {
                g.write("gzip round trip ".repeat(50).getBytes(StandardCharsets.UTF_8));
            }
            try (InputStream in = new GZIPInputStream(new java.io.ByteArrayInputStream(b.toByteArray()))) {
                return new String(in.readAllBytes(), StandardCharsets.UTF_8).length() + "";
            }
        });
        check(out, "zipfile", () -> {
            Path dir = Files.createTempDirectory(Files.createDirectories(Path.of(System.getProperty("java.io.tmpdir"))), "conformance");
            Path zip = dir.resolve("t.zip");
            try (ZipOutputStream z = new ZipOutputStream(Files.newOutputStream(zip))) {
                z.setLevel(Deflater.BEST_COMPRESSION);
                for (int i = 0; i < 3; i++) {
                    z.putNextEntry(new ZipEntry("e" + i));
                    byte[] d = new byte[1000 + i * 977];
                    new Random(i).nextBytes(d);
                    for (int j = 0; j < d.length; j += 3) {
                        d[j] = 7;
                    }
                    z.write(d);
                    z.closeEntry();
                }
            }
            StringBuilder b = new StringBuilder();
            try (ZipFile f = new ZipFile(zip.toFile())) {
                for (int i = 0; i < 3; i++) {
                    try (InputStream in = f.getInputStream(f.getEntry("e" + i))) {
                        byte[] d = in.readAllBytes();
                        b.append(d.length).append(':').append(Arrays.hashCode(d)).append(' ');
                    }
                }
                // A buffer the entry fills exactly, and one it fills with bytes to spare, as the landscape's sectors are read.
                for (int size : new int[] {1000, 600}) {
                    try (InputStream in = f.getInputStream(f.getEntry("e0"))) {
                        byte[] d = new byte[size];
                        b.append(in.readNBytes(d, 0, size)).append(':').append(Arrays.hashCode(d)).append(' ');
                    }
                }
            }
            return b.toString();
        });
        check(out, "readnbytes-gzip", () -> {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            try (GZIPOutputStream g = new GZIPOutputStream(b)) {
                g.write("a gzip stream read into a full buffer ".repeat(40).getBytes(StandardCharsets.UTF_8));
            }
            try (InputStream in = new GZIPInputStream(new java.io.ByteArrayInputStream(b.toByteArray()))) {
                byte[] d = new byte[500];
                int first = in.readNBytes(d, 0, d.length);
                return first + ":" + Arrays.hashCode(d) + " " + in.readNBytes(d, 0, d.length) + " " + in.readNBytes(d, 0, 0);
            }
        });
        return out;
    }

    private static void check(List<String> out, String name, Checked<String> c) {
        String v;
        try {
            v = c.get();
        } catch (Throwable t) {
            v = "threw " + t;
        }
        out.add(name + ": " + v);
    }

    @FunctionalInterface
    interface Checked<T> {
        T get() throws Exception;
    }
}
