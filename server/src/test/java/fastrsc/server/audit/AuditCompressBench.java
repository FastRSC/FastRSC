package fastrsc.server.audit;

import java.io.InputStream;
import java.io.OutputStream;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.SplittableRandom;
import java.util.zip.GZIPOutputStream;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Three worlds' past hours (80 MB each) compressed as they all are when the hour ends: each whole at once on its own
 * thread, against a slice a round, the rounds a second apart. Prints the cores the compression takes over the seconds
 * it runs. Tagged {@code soak}, so it runs only in {@code soakTest}.
 */
@Tag("soak")
class AuditCompressBench {

    private static final int WORLDS = 3;
    private static final int SIZE = 80 << 20;

    @Test
    void cores_taken_when_three_worlds_hours_end(@TempDir Path dir) throws Exception {
        byte[] hour = hour(SIZE);
        var mx = ManagementFactory.getThreadMXBean();
        for (int pass = 0; pass < 2; pass++) {
            int run = pass;
            List<Path> files = files(dir, hour, "whole" + run);
            long[] cpu = new long[WORLDS];
            List<Thread> ts = new ArrayList<>();
            long w0 = System.nanoTime();
            for (int i = 0; i < WORLDS; i++) {
                int k = i;
                ts.add(Thread.ofPlatform().start(() -> {
                    long c0 = mx.getCurrentThreadCpuTime();
                    try (InputStream in = Files.newInputStream(files.get(k));
                            OutputStream to = new GZIPOutputStream(Files.newOutputStream(dir.resolve("whole" + run + "-" + k + ".gz")), 1 << 16)) {
                        in.transferTo(to);
                    } catch (Exception e) {
                        throw new IllegalStateException(e);
                    }
                    cpu[k] = mx.getCurrentThreadCpuTime() - c0;
                }));
            }
            for (Thread t : ts) {
                t.join();
            }
            long wall = System.nanoTime() - w0;
            long total = 0;
            for (long c : cpu) {
                total += c;
            }
            System.out.printf("whole files at once: %d worlds, cpu %.0f ms over %.0f ms wall: %.2f cores while it runs%n", WORLDS,
                    total / 1e6, wall / 1e6, (double) total / wall);

            List<AuditLog> logs = new ArrayList<>();
            List<Path> sliced = files(dir, hour, "slice" + run);
            for (int i = 0; i < WORLDS; i++) {
                AuditLog log = new AuditLog(null, dir, "slice" + run + "-" + i, 1, false, line -> {}, AuditLog.HELD);
                log.rotated.add(sliced.get(i));
                logs.add(log);
            }
            int rounds = 0;
            long worst = 0;
            long sum = 0;
            while (sliced.stream().anyMatch(Files::exists)) {
                long[] roundCpu = new long[WORLDS];
                List<Thread> rs = new ArrayList<>();
                for (int i = 0; i < WORLDS; i++) {
                    int k = i;
                    rs.add(Thread.ofPlatform().start(() -> {
                        long c0 = mx.getCurrentThreadCpuTime();
                        logs.get(k).compressSlice();
                        roundCpu[k] = mx.getCurrentThreadCpuTime() - c0;
                    }));
                }
                for (Thread t : rs) {
                    t.join();
                }
                long r = 0;
                for (long c : roundCpu) {
                    r += c;
                }
                worst = Math.max(worst, r);
                sum += r;
                rounds++;
            }
            System.out.printf("a slice a second: %d rounds (seconds), cpu %.0f ms in all, %.0f ms a second at most: %.3f cores%n",
                    rounds, sum / 1e6, worst / 1e6, worst / 1e9);
        }
    }

    private static List<Path> files(Path dir, byte[] hour, String stem) throws Exception {
        List<Path> out = new ArrayList<>();
        for (int i = 0; i < WORLDS; i++) {
            Path p = dir.resolve(stem + "-" + i + "-20251117-10.audit");
            Files.write(p, hour);
            out.add(p);
        }
        return out;
    }

    /** Lines shaped as a busy world's hand-over and save lines. */
    private static byte[] hour(int size) {
        SplittableRandom r = new SplittableRandom(11);
        StringBuilder sb = new StringBuilder(size + 200);
        long t = 1_763_000_000_000L;
        while (sb.length() < size) {
            t += r.nextInt(40);
            int who = r.nextInt(2000);
            if (r.nextInt(4) == 0) {
                sb.append("H\t").append(t).append('\t').append(t / 640).append("\t1001\t").append(10_000 + who).append("\tStress").append(who)
                        .append("\tI\t").append(r.nextInt(1300)).append("\t0\t").append(r.nextBoolean() ? "" : "-").append(1 + r.nextInt(30))
                        .append("\ttrade\t").append(r.nextLong() >>> 40).append('\n');
            } else {
                sb.append("T\t").append(t).append('\t').append(t / 640).append("\t1001\t").append(10_000 + who).append("\tStress").append(who)
                        .append("\tautosave\t0\t\t").append(Long.toHexString(r.nextLong())).append('\n');
            }
        }
        return sb.substring(0, size).getBytes(java.nio.charset.StandardCharsets.US_ASCII);
    }
}
