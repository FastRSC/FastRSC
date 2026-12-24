import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Callable;

import jdk.jfr.Event;
import jdk.jfr.Name;
import jdk.jfr.Recording;
import jdk.jfr.StackTrace;
import jdk.jfr.Timespan;
import jdk.jfr.Unsigned;
import jdk.jfr.ValueDescriptor;
import jdk.jfr.consumer.RecordedEvent;
import jdk.jfr.consumer.RecordedFrame;
import jdk.jfr.consumer.RecordedMethod;
import jdk.jfr.consumer.RecordedStackTrace;
import jdk.jfr.consumer.RecordedThread;
import jdk.jfr.consumer.RecordingFile;

/**
 * The JDK's side of the JFR reader's parity test (rust/load/tests/jfr.rs).
 *
 * <p>{@code record <multi> <single>}: a recording of a second of work on named threads, with the load tool's own event
 * types, rotated twice so that {@code <multi>} holds several chunks; {@code <single>} is the one-chunk recording whose
 * start and stop rotate the other.
 *
 * <p>{@code dump <file>}: every event of the file as {@code RecordingFile} reads it, one line each, every accessor the
 * Rust reader mirrors applied to every field. The test prints the same lines with the Rust reader.
 */
public final class JfrDump {

    @Name("fastrsc.Tick")
    @StackTrace(false)
    static final class Tick extends Event {
        @Timespan(Timespan.NANOSECONDS) long between;
        @Timespan(Timespan.NANOSECONDS) long events;
        @Timespan(Timespan.NANOSECONDS) long npcAi;
        @Timespan(Timespan.NANOSECONDS) long playerTicks;
        @Timespan(Timespan.NANOSECONDS) long global;
        @Timespan(Timespan.NANOSECONDS) long logouts;
        @Timespan(Timespan.NANOSECONDS) long updates;
        @Timespan(Timespan.NANOSECONDS) long cleanup;
        long allocated;
        long flushed;
    }

    @Name("fastrsc.StoreBatch")
    static final class StoreBatch extends Event {
        int writes;
    }

    @Name("fastrsc.StoreCall")
    static final class StoreCall extends Event {
        String kind;
    }

    /** Every field type and unit an event can declare, with values at their edges. */
    @Name("fastrsc.Odd")
    static final class Odd extends Event {
        @Timespan(Timespan.MILLISECONDS) long millis;
        @Timespan(Timespan.TICKS) long ticks;
        @Timespan(Timespan.MICROSECONDS) long micros;
        @Timespan(Timespan.SECONDS) int seconds;
        @Timespan(Timespan.NANOSECONDS) long extreme;
        @Unsigned int uint;
        @Unsigned short ushort;
        @Unsigned byte ubyte;
        @Unsigned @Timespan(Timespan.NANOSECONDS) byte ubyteSpan;
        @Unsigned @Timespan(Timespan.NANOSECONDS) int uintSpan;
        short s;
        byte b;
        char c;
        float f;
        double d;
        boolean z;
        String text;
        Thread other;
        Class<?> clazz;
    }

    private static final String[] TEXTS = {
        null, "", "plain", "caf\u00e9 latin", "\u65e5\u672c\u8a9e", "emoji \ud83d\ude00 here",
        "a string long enough for the string pool, repeated", "a string long enough for the string pool, repeated",
        "quote \" pipe | backslash \\ tab \t",
    };

    private static volatile long sink;

    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "record" -> record(Path.of(args[1]), Path.of(args[2]));
            case "dump" -> dump(Path.of(args[1]));
            default -> throw new IllegalArgumentException(args[0]);
        }
    }

    private static void record(Path multi, Path single) throws Exception {
        try (Recording r = new Recording()) {
            r.enable("jdk.ExecutionSample").withPeriod(Duration.ofMillis(10));
            r.enable("jdk.ThreadCPULoad").withPeriod(Duration.ofMillis(100));
            r.enable("jdk.ThreadAllocationStatistics").withPeriod(Duration.ofMillis(100));
            r.enable("jdk.GCPhasePause");
            r.enable("jdk.GarbageCollection");
            r.enable("jdk.GCHeapSummary");
            r.enable("jdk.MethodTrace").with("filter", "JfrDump::traced");
            r.enable("fastrsc.Tick");
            r.enable("fastrsc.StoreBatch");
            r.enable("fastrsc.StoreCall");
            r.enable("fastrsc.Odd");
            r.start();
            phase(0);
            try (Recording rotation = new Recording()) {
                rotation.enable("fastrsc.StoreCall");
                rotation.enable("jdk.GarbageCollection");
                rotation.start();
                phase(1);
                rotation.stop();
                rotation.dump(single);
            }
            phase(2);
            r.stop();
            r.dump(multi);
        }
    }

    /** A third of a second of work on three threads; StoreCall's class first loads in phase 1. */
    private static void phase(int phase) throws Exception {
        List<Thread> threads = new ArrayList<>();
        threads.add(new Thread(() -> game(phase), "World 1 : GameThread"));
        threads.add(new Thread(() -> store(phase), "store-writer"));
        threads.add(new Thread(() -> odd(phase), "odd \u00e9v\u00e9nements"));
        for (Thread t : threads) {
            t.start();
        }
        for (Thread t : threads) {
            t.join();
        }
        System.gc();
    }

    private static void game(int phase) {
        long end = System.nanoTime() + 330_000_000L;
        long last = System.nanoTime();
        int tick = 0;
        while (System.nanoTime() < end) {
            Tick t = new Tick();
            t.begin();
            long now = System.nanoTime();
            t.between = now - last;
            last = now;
            t.events = spin(20_000);
            t.npcAi = tick % 10 == 0 ? traced(100) : spin(10_000);
            t.playerTicks = allocate(200);
            t.global = tick % 3 == 0 ? 0 : 1234;
            t.logouts = -tick;
            t.updates = phase;
            t.cleanup = Long.MAX_VALUE - tick;
            t.allocated = tick * 1_000_000L;
            t.flushed = tick;
            if (tick % 2 == 0) {
                t.end();
            }
            t.commit();
            if (tick % 20 == 0) {
                System.gc();
            }
            tick++;
        }
    }

    private static void store(int phase) {
        long end = System.nanoTime() + 330_000_000L;
        int n = 0;
        while (System.nanoTime() < end) {
            StoreBatch b = new StoreBatch();
            b.begin();
            b.writes = n % 5 == 0 ? -n : n;
            sink += allocate(100);
            if (n % 3 != 0) {
                b.end();
            }
            b.commit();
            if (phase > 0) {
                StoreCall c = new StoreCall();
                c.kind = TEXTS[n % TEXTS.length];
                c.commit();
            }
            n++;
        }
    }

    private static void odd(int phase) {
        long end = System.nanoTime() + 330_000_000L;
        long[] edges = {0, 1, -1, 123_456_789, Long.MAX_VALUE, Long.MIN_VALUE, Long.MAX_VALUE / 1_000, Long.MIN_VALUE / 999};
        Thread other = Thread.currentThread();
        int n = 0;
        while (System.nanoTime() < end) {
            Odd o = new Odd();
            o.begin();
            long edge = edges[n % edges.length];
            o.millis = edge;
            o.ticks = edge;
            o.micros = edge;
            o.seconds = (int) edge;
            o.extreme = edge;
            o.uint = (int) edge - n;
            o.ushort = (short) (edge - n);
            o.ubyte = (byte) (edge - n);
            o.ubyteSpan = (byte) (-n);
            o.uintSpan = -n;
            o.s = (short) -n;
            o.b = (byte) n;
            o.c = (char) (0xd7ff + n % 4);
            o.f = n % 7 == 0 ? Float.NaN : n / 3f;
            o.d = n % 5 == 0 ? Double.NEGATIVE_INFINITY : n / 7d;
            o.z = n % 2 == 0;
            o.text = TEXTS[(n + phase) % TEXTS.length];
            o.other = n % 4 == 0 ? null : other;
            o.clazz = n % 3 == 0 ? null : JfrDump.class;
            sink += n % 50 == 0 ? traced(50) : spin(5_000);
            if (n % 2 == 1) {
                o.end();
            }
            o.commit();
            n++;
        }
    }

    static long traced(int n) {
        return spin(n);
    }

    private static long spin(int n) {
        long s = 0;
        for (int i = 0; i < n; i++) {
            s += (long) i * i ^ s >>> 3;
        }
        return s;
    }

    private static long allocate(int n) {
        long s = 0;
        for (int i = 0; i < n; i++) {
            byte[] b = new byte[1024 + i];
            s += b.length;
        }
        return s;
    }

    private static void dump(Path file) throws Exception {
        StringBuilder sb = new StringBuilder(1 << 20);
        try (RecordingFile f = new RecordingFile(file)) {
            while (f.hasMoreEvents()) {
                RecordedEvent e = f.readEvent();
                line(sb, e);
                sb.append('\n');
            }
        }
        System.out.write(sb.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        System.out.flush();
    }

    private static void line(StringBuilder sb, RecordedEvent e) {
        sb.append(e.getEventType().getName());
        sb.append('|').append(e.getStartTime().toEpochMilli());
        sb.append('|').append(e.getStartTime().getEpochSecond() * 1_000_000_000L + e.getStartTime().getNano());
        sb.append('|').append(e.getDuration().toNanos());
        sb.append("|thread=").append(thread(e.getThread()));
        sb.append("|stack=").append(stack(e.getStackTrace()));
        sb.append("|has=").append(e.hasField("eventThread.javaName")).append(',').append(e.hasField("nope"))
                .append(',').append(e.hasField("stackTrace"));
        for (ValueDescriptor f : e.getEventType().getFields()) {
            String n = f.getName();
            Timespan ts = f.getAnnotation(Timespan.class);
            sb.append('|').append(n).append(':').append(f.getTypeName()).append(f.isArray() ? "[]" : "")
                    .append(':').append(ts == null ? "-" : ts.value());
            sb.append(" L=").append(call(() -> e.getLong(n)));
            sb.append(" I=").append(call(() -> e.getInt(n)));
            sb.append(" D=").append(call(() -> Long.toHexString(Double.doubleToRawLongBits(e.getDouble(n)))));
            sb.append(" S=").append(call(() -> text(e.getString(n))));
            sb.append(" T=").append(call(() -> e.getDuration(n).toNanos()));
            sb.append(" TH=").append(call(() -> thread(e.getThread(n))));
            sb.append(" M=").append(call(() -> method(e.getValue(n) instanceof RecordedMethod m ? m : null)));
        }
    }

    private static String call(Callable<Object> c) {
        try {
            return String.valueOf(c.call());
        } catch (Exception x) {
            return "!" + x.getMessage();
        }
    }

    private static String thread(RecordedThread t) {
        if (t == null) {
            return "null";
        }
        return "{" + t.getId() + "," + text(t.getJavaName()) + "," + text(t.getOSName()) + "," + t.getOSThreadId() + ","
                + t.getJavaThreadId() + "}";
    }

    private static String stack(RecordedStackTrace s) {
        if (s == null) {
            return "null";
        }
        StringBuilder sb = new StringBuilder("{").append(s.isTruncated());
        for (RecordedFrame f : s.getFrames()) {
            sb.append(';').append(method(f.getMethod())).append('@').append(f.getLineNumber()).append(':')
                    .append(text(f.getType()));
        }
        return sb.append('}').toString();
    }

    private static String method(RecordedMethod m) {
        if (m == null) {
            return "null";
        }
        return text(m.getType() == null ? null : m.getType().getName()) + "#" + text(m.getName()) + "#"
                + text(m.getDescriptor());
    }

    /** {@code null}, or the string quoted with every char outside printable ASCII, and {@code "\}, as {@code \}uXXXX. */
    private static String text(String s) {
        if (s == null) {
            return "null";
        }
        StringBuilder sb = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c >= 0x20 && c < 0x7f && c != '"' && c != '\\') {
                sb.append(c);
            } else {
                sb.append(String.format("\\u%04x", (int) c));
            }
        }
        return sb.append('"').toString();
    }

    private JfrDump() {
    }
}
