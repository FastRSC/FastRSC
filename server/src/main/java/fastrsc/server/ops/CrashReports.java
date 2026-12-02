package fastrsc.server.ops;

import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import java.util.function.Supplier;

/**
 * The world's crash reports: one directory each, under {@code crash_dir}, made whole under a {@code .part} name and then
 * renamed, so a report is either all there or not at all. Each holds {@code crash.txt} (what failed, where and when),
 * {@code state.txt} (the players and regions involved) and {@code inbound.txt} (their last packets, from the {@link InboundLog}'s ring).
 * Past {@code crash_dir_cap_mb} the oldest go. The same failure is reported at most once in {@link #REPEAT_MS}, and any
 * but a fail-fast at most once in {@link #ANY_MS}; one written by {@link #writeNow} holds {@code crash.txt} and the files
 * its caller names, and is never held back.
 */
public final class CrashReports {

    /** How long the same failure, by its type and the frame it was thrown at, waits before it is reported again. */
    static final long REPEAT_MS = 10 * 60_000;
    /** How long any report but a fail-fast one waits after the last: a world throwing every tick writes one a minute. */
    static final long ANY_MS = 60_000;
    static final String PART = ".part";

    private final Path dir;
    private final long capBytes;
    private final String world;
    private final String realm;
    private final Consumer<String> log;
    private final java.util.Map<String, Long> lastBySignature = new java.util.HashMap<>();
    private long lastAny = Long.MIN_VALUE / 2;
    private final java.util.function.LongSupplier clock;

    public CrashReports(Path dir, long capBytes, String world, String realm, Consumer<String> log, java.util.function.LongSupplier clock) {
        this.dir = dir;
        this.capBytes = capBytes;
        this.world = world;
        this.realm = realm;
        this.log = log;
        this.clock = clock;
        // The jar's digest read once now, off the game thread, so a report does not wait for it.
        Thread.ofVirtual().name("crash-reports-jar").start(Jar::describe);
    }

    public Path dir() {
        return dir;
    }

    /**
     * A report of {@code why}, thrown as {@code e} (or null), at {@code tick}, with the {@code state} and {@code inbound}
     * texts; its path, or null where the same failure was reported within {@link #REPEAT_MS} or the report could not be
     * written (which is logged).
     */
    public synchronized Path write(String kind, String why, Throwable e, long tick, String state, String inbound) {
        long now = clock.getAsLong();
        String signature = signature(why, e);
        Long last = lastBySignature.get(signature);
        if (last != null && now - last < REPEAT_MS || !kind.equals("fail-fast") && now - lastAny < ANY_MS) {
            return null;
        }
        lastBySignature.put(signature, now);
        lastAny = now;
        java.util.Map<String, Supplier<String>> files = new java.util.LinkedHashMap<>();
        files.put("state.txt", () -> state);
        files.put("inbound.txt", () -> inbound);
        return report(now, kind, why, e, tick, files);
    }

    /**
     * A report of {@code why} however recent the last, its caller's to space out: {@code files} by name, each worked out
     * only once the report's directory is made. Its path, or null where it could not be written (which is logged).
     */
    public synchronized Path writeNow(String kind, String why, java.util.Map<String, Supplier<String>> files) {
        return report(clock.getAsLong(), kind, why, null, -1, files);
    }

    private Path report(long now, String kind, String why, Throwable e, long tick, java.util.Map<String, Supplier<String>> files) {
        String name = java.time.format.DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss-SSS").withZone(java.time.ZoneOffset.UTC)
                .format(java.time.Instant.ofEpochMilli(now)) + "-" + safe(world) + "-" + kind;
        Path part = dir.resolve(name + PART);
        Path done = dir.resolve(name);
        try {
            Files.createDirectories(part);
            StringBuilder crash = new StringBuilder();
            crash.append("kind: ").append(kind).append('\n');
            crash.append("why: ").append(why).append('\n');
            crash.append("world: ").append(world).append('\n');
            crash.append("realm: ").append(realm).append('\n');
            crash.append("tick: ").append(tick).append('\n');
            crash.append("time: ").append(java.time.Instant.ofEpochMilli(now)).append('\n');
            crash.append("jar: ").append(Jar.describe()).append('\n');
            crash.append("java: ").append(System.getProperty("java.version")).append('\n');
            if (e != null) {
                StringWriter trace = new StringWriter();
                e.printStackTrace(new PrintWriter(trace));
                crash.append('\n').append(trace);
            }
            Files.writeString(part.resolve("crash.txt"), crash, StandardCharsets.UTF_8);
            for (java.util.Map.Entry<String, Supplier<String>> f : files.entrySet()) {
                Files.writeString(part.resolve(f.getKey()), f.getValue().get(), StandardCharsets.UTF_8);
            }
            Files.move(part, done, StandardCopyOption.ATOMIC_MOVE);
        } catch (IOException | RuntimeException x) {
            log.accept("ALERT could not write the crash report " + part + ": " + x);
            return null;
        }
        prune(done);
        return done;
    }

    /** The oldest reports out until the rest are within the cap; the newest, {@code keep}, always stays. */
    void prune(Path keep) {
        try {
            List<Bundle> all = list(dir);
            long total = 0;
            for (Bundle b : all) {
                total += b.bytes();
            }
            for (Bundle b : all) {
                if (total <= capBytes || b.path().equals(keep)) {
                    continue;
                }
                delete(b.path());
                total -= b.bytes();
                log.accept("crash report " + b.path() + " pruned: the reports are past crash_dir_cap_mb");
            }
        } catch (IOException e) {
            log.accept("could not prune the crash reports in " + dir + ": " + e);
        }
    }

    /** One report on disk. */
    public record Bundle(Path path, long bytes) {}

    /** The finished reports in {@code dir}, oldest first: a {@code .part} one, not yet whole, is none. */
    public static List<Bundle> list(Path dir) throws IOException {
        List<Bundle> out = new ArrayList<>();
        if (!Files.isDirectory(dir)) {
            return out;
        }
        try (var s = Files.list(dir)) {
            for (Path p : s.sorted().toList()) {
                if (Files.isDirectory(p) && !p.getFileName().toString().endsWith(PART)) {
                    out.add(new Bundle(p, size(p)));
                }
            }
        }
        return out;
    }

    private static long size(Path p) throws IOException {
        try (var s = Files.walk(p)) {
            long n = 0;
            for (Path f : s.toList()) {
                if (Files.isRegularFile(f)) {
                    n += Files.size(f);
                }
            }
            return n;
        }
    }

    private static void delete(Path p) throws IOException {
        try (var s = Files.walk(p)) {
            for (Path f : s.sorted(java.util.Comparator.reverseOrder()).toList()) {
                Files.deleteIfExists(f);
            }
        }
    }

    static String signature(String why, Throwable e) {
        if (e == null) {
            return why;
        }
        StackTraceElement[] st = e.getStackTrace();
        return e.getClass().getName() + "@" + (st.length == 0 ? "?" : st[0].toString());
    }

    private static String safe(String s) {
        return s.replaceAll("[^A-Za-z0-9_.-]", "_");
    }

    /** The running code: its jar's path and SHA-256, worked out once. */
    static final class Jar {
        private static volatile String described;

        static String describe() {
            String d = described;
            if (d == null) {
                d = work();
                described = d;
            }
            return d;
        }

        private static String work() {
            try {
                var source = CrashReports.class.getProtectionDomain().getCodeSource();
                if (source == null) {
                    return "unknown";
                }
                Path p = Path.of(source.getLocation().toURI());
                if (!Files.isRegularFile(p)) {
                    return p + " (classes, no jar)";
                }
                java.security.MessageDigest md = java.security.MessageDigest.getInstance("SHA-256");
                try (var in = Files.newInputStream(p)) {
                    byte[] buf = new byte[1 << 16];
                    for (int n; (n = in.read(buf)) > 0;) {
                        md.update(buf, 0, n);
                    }
                }
                return p.getFileName() + " sha256 " + java.util.HexFormat.of().formatHex(md.digest());
            } catch (Exception e) {
                return "unknown: " + e;
            }
        }
    }
}
