import fastrsc.server.audit.AuditLog;
import fastrsc.server.audit.AuditTool;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.Handover;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.RecordComponent;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;
import java.util.function.LongSupplier;

/**
 * Runs an audit script (tests/audit.rs runs each one again on the Rust log) on the Java server's own {@code AuditLog},
 * under a clock the script sets:
 * <ul>
 *   <li>{@code vectors <script>}: the weights of a grid of items, what the script printed, and every file it left, a
 *       compressed one member by member with its header and what it inflates to;
 *       {@code java --enable-final-field-mutation=ALL-UNNAMED -cp server/build/libs/fastrsc-server.jar
 *       rust/server/tests/vectors/AuditVectors.java vectors rust/server/tests/vectors/audit.script >
 *       rust/server/tests/vectors/audit.txt};</li>
 *   <li>{@code write <dir> <script>}: the script run in {@code dir}, what it printed;</li>
 *   <li>{@code batch <file>}: each line of the file, tab-separated, {@code tool} and {@code AuditTool}'s arguments or
 *       {@code held}, a {@code .gz} and its hour's file: a frame {@code === <n> <status> <length>} and the bytes the tool
 *       printed, or the members and the bytes held.</li>
 * </ul>
 * A script's line is an operation and its arguments, separated by spaces; in an argument {@code \s} is a space,
 * {@code \t}, {@code \n} and {@code \r} what they are in Java, {@code \x{hex}} a code point and {@code \e} alone the
 * empty string.
 */
public final class AuditVectors {
    static final long HELD = 64L << 20;

    static final Constructor<AuditLog> NEW;
    static final Method START;
    static final Method COMPRESS;
    static final Method HELD_OF;
    static final Method MEMBERS;
    static final Method MEMBER;
    static final Method MEMBER_DATA;
    static final Method MEMBER_END;
    static final Method MEMBER_WHY;
    static final Field CLOCK;
    static final Field INSTANCE;
    static final Field SLICE;
    static final Field STEP;

    static {
        try {
            NEW = AuditLog.class.getDeclaredConstructor(GameWorld.class, Path.class, String.class, int.class, boolean.class,
                    Consumer.class, long.class);
            START = AuditLog.class.getDeclaredMethod("start", AuditLog.class, String.class);
            COMPRESS = AuditLog.class.getDeclaredMethod("compressSlice");
            HELD_OF = AuditLog.class.getDeclaredMethod("held", Path.class, Path.class);
            MEMBERS = AuditLog.class.getDeclaredMethod("members", Path.class);
            MEMBER = AuditTool.class.getDeclaredMethod("member", byte[].class, int.class, int.class);
            RecordComponent[] parts = Class.forName("fastrsc.server.audit.AuditTool$Member").getRecordComponents();
            MEMBER_DATA = parts[0].getAccessor();
            MEMBER_END = parts[1].getAccessor();
            MEMBER_WHY = parts[2].getAccessor();
            CLOCK = AuditLog.class.getDeclaredField("clock");
            INSTANCE = AuditLog.class.getDeclaredField("instance");
            SLICE = AuditLog.class.getDeclaredField("slice");
            STEP = AuditLog.class.getDeclaredField("step");
            for (var a : new java.lang.reflect.AccessibleObject[] {NEW, START, COMPRESS, HELD_OF, MEMBERS, MEMBER, MEMBER_DATA,
                    MEMBER_END, MEMBER_WHY, CLOCK, INSTANCE, SLICE, STEP}) {
                a.setAccessible(true);
            }
        } catch (ReflectiveOperationException e) {
            throw new ExceptionInInitializerError(e);
        }
    }

    final Path dir;
    final PrintStream out;
    final GameWorld game;
    final AtomicLong clock = new AtomicLong();
    final Map<String, Player> players = new HashMap<>();
    final Map<String, byte[]> kept = new HashMap<>();
    AuditLog log;

    AuditVectors(Path dir, PrintStream out) throws ReflectiveOperationException {
        this.dir = dir;
        this.out = out;
        // The log reads nothing of its world but the save pass.
        Field unsafe = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
        unsafe.setAccessible(true);
        Object u = unsafe.get(null);
        this.game = (GameWorld) u.getClass().getMethod("allocateInstance", Class.class).invoke(u, GameWorld.class);
    }

    public static void main(String[] args) throws Exception {
        PrintStream out = new PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), true, StandardCharsets.UTF_8);
        switch (args[0]) {
            case "vectors" -> {
                Path dir = Files.createTempDirectory("audit-vectors");
                grid(out);
                out.println("--- script");
                new AuditVectors(dir, out).run(Files.readAllLines(Path.of(args[1]), StandardCharsets.UTF_8));
                out.println("--- files");
                files(dir, out);
                try (var s = Files.list(dir)) {
                    for (Path p : s.toList()) {
                        Files.delete(p);
                    }
                }
                Files.delete(dir);
            }
            case "write" -> new AuditVectors(Path.of(args[1]), out).run(Files.readAllLines(Path.of(args[2]), StandardCharsets.UTF_8));
            case "batch" -> batch(Files.readAllLines(Path.of(args[1]), StandardCharsets.UTF_8), out);
            default -> throw new IllegalArgumentException(args[0]);
        }
        out.flush();
        System.exit(0);
    }

    static final char[] CONTAINERS = {'I', 'B', 'E', 'Z', '\0'};
    static final int[] ITEMS = {0, 1, 2, 10, 546, 1000, 8191, 65535, Integer.MAX_VALUE, -1, Integer.MIN_VALUE};

    static void grid(PrintStream out) {
        for (char c : CONTAINERS) {
            for (int item : ITEMS) {
                for (int noted = 0; noted < 2; noted++) {
                    out.println("weight " + (int) c + " " + item + " " + noted + " " + AuditLog.weight(c, item, noted == 1));
                }
            }
        }
    }

    static String arg(String s) {
        if (s.equals("\\e")) {
            return "";
        }
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c != '\\') {
                b.append(c);
                continue;
            }
            char n = s.charAt(++i);
            switch (n) {
                case 's' -> b.append(' ');
                case 't' -> b.append('\t');
                case 'n' -> b.append('\n');
                case 'r' -> b.append('\r');
                case '\\' -> b.append('\\');
                case 'x' -> {
                    int end = s.indexOf('}', i);
                    b.appendCodePoint(Integer.parseInt(s.substring(i + 2, end), 16));
                    i = end;
                }
                default -> throw new IllegalArgumentException(s);
            }
        }
        return b.toString();
    }

    void run(List<String> script) throws Exception {
        for (String line : script) {
            if (line.isBlank() || line.startsWith("#")) {
                continue;
            }
            String[] raw = line.split(" ");
            String[] a = new String[raw.length];
            for (int i = 0; i < raw.length; i++) {
                a[i] = arg(raw[i]);
            }
            op(a);
        }
    }

    Player player(String key) {
        return players.get(key);
    }

    static boolean bit(String s) {
        return s.equals("1");
    }

    void op(String[] a) throws Exception {
        switch (a[0]) {
            case "boot" -> {
                AuditLog l = NEW.newInstance(game, dir, a[1], Integer.parseInt(a[3]), bit(a[4]), (Consumer<String>) out::println, HELD);
                CLOCK.set(l, (LongSupplier) clock::get);
                INSTANCE.setLong(l, clock.get());
                SLICE.setInt(l, 0);
                STEP.set(l, (Consumer<String>) s -> out.println("step " + s));
                log = (AuditLog) START.invoke(null, l, a[2]);
            }
            case "clock" -> clock.set(Long.parseLong(a[1]));
            case "pass" -> game.savePass = Long.parseLong(a[1]);
            case "player" -> {
                Player p = new Player(a[3], 0, 18, 14);
                p.databaseId = Long.parseLong(a[2]);
                players.put(a[1], p);
            }
            case "inv" -> player(a[1]).inventory.add(new Item(Integer.parseInt(a[2]), Integer.parseInt(a[3]), bit(a[4]), false));
            case "equip" -> player(a[1]).equipment[Integer.parseInt(a[2])] = new Item(Integer.parseInt(a[3]), Integer.parseInt(a[4]),
                    bit(a[5]), true);
            case "bank" -> player(a[1]).bank.add(new Item(Integer.parseInt(a[2]), Integer.parseInt(a[3]), bit(a[4]), false));
            case "sum" -> {
                long s = AuditLog.sum(player(a[1]));
                out.println("sum " + a[1] + " " + Long.toHexString(s) + " " + s);
            }
            case "side" -> log.side(player(a[1]), a[2].charAt(0), Integer.parseInt(a[3]), bit(a[4]), Long.parseLong(a[5]), a[6],
                    Long.parseLong(a[7]));
            case "moved" -> log.moved(player(a[1]), a[2].charAt(0), Integer.parseInt(a[3]), bit(a[4]), Long.parseLong(a[5]));
            case "scope" -> log.scope = a[1].equals("-") ? null : a[1];
            case "running" -> {
                String r = a[1].equals("-") ? null : a[1];
                log.running = () -> r;
            }
            case "text" -> {
                String columns = a[3];
                for (Map.Entry<String, Player> e : players.entrySet()) {
                    columns = columns.replace("{sum:" + e.getKey() + "}", Long.toHexString(AuditLog.sum(e.getValue())));
                }
                log.text(a[1].charAt(0), Long.parseLong(a[2]), columns);
            }
            case "flagged" -> log.flagged(player(a[1]), new Handover(Long.parseLong(a[2]), Long.parseLong(a[3]), Long.parseLong(a[4]),
                    Long.parseLong(a[5]), Integer.parseInt(a[6]), bit(a[7]), Long.parseLong(a[8]), a[9], 0), Long.parseLong(a[10]));
            case "flush" -> {
                long seq = log.flush();
                log.awaitWritten(seq);
                out.println("flush " + seq);
            }
            case "close" -> log.close();
            case "halt" -> log.halt();
            case "die" -> {
                log.awaitWritten(log.flush());
                log = null;
            }
            case "compress" -> {
                SLICE.setInt(log, Integer.parseInt(a[1]));
                COMPRESS.invoke(log);
                SLICE.setInt(log, 0);
            }
            case "keep" -> kept.put(a[1], Files.readAllBytes(dir.resolve(a[1])));
            case "putback" -> Files.write(dir.resolve(a[1]), kept.get(a[1]));
            case "held" -> out.println("held " + a[1] + " " + held(dir.resolve(a[1] + ".gz"), dir.resolve(a[1])));
            case "breakgz" -> breakGz(dir.resolve(a[1]), a[2]);
            default -> throw new IllegalArgumentException(String.join(" ", a));
        }
    }

    @SuppressWarnings("unchecked")
    static String held(Path gz, Path file) throws Exception {
        StringBuilder b = new StringBuilder();
        for (long[] m : (List<long[]>) MEMBERS.invoke(null, gz)) {
            b.append(m[0]).append(':').append(m[1]).append(',');
        }
        return "members=" + b + " held=" + HELD_OF.invoke(null, gz, file);
    }

    /** The first member of the {@code .gz} appended again, broken as {@code mode} says, or bytes no member starts with. */
    static void breakGz(Path gz, String mode) throws Exception {
        byte[] b = Files.readAllBytes(gz);
        int first = (int) MEMBER_END.invoke(MEMBER.invoke(null, b, 0, b.length));
        byte[] m = Arrays.copyOf(b, first);
        ByteArrayOutputStream add = new ByteArrayOutputStream();
        switch (mode) {
            case "cut" -> add.write(m, 0, m.length / 2);
            case "again" -> {
                add.write(m, 0, m.length / 2);
                add.write(m);
            }
            case "trailer" -> add.write(m, 0, m.length - 4);
            case "junk" -> add.write("junk\n".getBytes(StandardCharsets.US_ASCII));
            default -> throw new IllegalArgumentException(mode);
        }
        Files.write(gz, add.toByteArray(), java.nio.file.StandardOpenOption.APPEND);
    }

    /** Every file in {@code dir} by name: a plain one's lines, a compressed one's members. */
    static void files(Path dir, PrintStream out) throws Exception {
        List<Path> files = new ArrayList<>();
        try (var s = Files.list(dir)) {
            s.forEach(files::add);
        }
        files.sort(java.util.Comparator.comparing(p -> p.getFileName().toString()));
        for (Path p : files) {
            String name = p.getFileName().toString();
            byte[] b = Files.readAllBytes(p);
            if (!name.endsWith(".gz")) {
                out.println("file " + name + " " + b.length);
                lines(b, out);
                continue;
            }
            out.println("file " + name);
            for (int at = 0; at < b.length;) {
                Object m = MEMBER.invoke(null, b, at, b.length);
                byte[] data = (byte[]) MEMBER_DATA.invoke(m);
                String why = (String) MEMBER_WHY.invoke(m);
                out.println("member " + java.util.HexFormat.of().formatHex(b, at, Math.min(b.length, at + 10)) + " "
                        + (why == null ? "whole" : why) + " " + (data == null ? -1 : data.length));
                if (data != null) {
                    lines(data, out);
                }
                if (why != null) {
                    break;
                }
                at = (int) MEMBER_END.invoke(m);
            }
        }
    }

    static void lines(byte[] b, PrintStream out) {
        int start = 0;
        for (int i = 0; i < b.length; i++) {
            if (b[i] == '\n') {
                out.println("  " + new String(b, start, i - start, StandardCharsets.ISO_8859_1));
                start = i + 1;
            }
        }
        if (start < b.length) {
            out.println("  unterminated " + new String(b, start, b.length - start, StandardCharsets.ISO_8859_1));
        }
    }

    static void batch(List<String> commands, PrintStream out) throws Exception {
        int n = 0;
        for (String c : commands) {
            String[] a = c.split("\t", -1);
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            String status;
            if (a[0].equals("held")) {
                bytes.writeBytes(held(Path.of(a[1]), Path.of(a[2])).getBytes(StandardCharsets.UTF_8));
                status = "0";
            } else {
                PrintStream to = new PrintStream(bytes, true, StandardCharsets.UTF_8);
                try {
                    status = Integer.toString(AuditTool.run(Arrays.copyOfRange(a, 1, a.length), to));
                } catch (IOException | RuntimeException e) {
                    status = "threw";
                }
                to.flush();
            }
            out.println("=== " + n++ + " " + status + " " + bytes.size());
            out.write(bytes.toByteArray());
        }
    }
}
