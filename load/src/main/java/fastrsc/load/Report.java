package fastrsc.load;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import jdk.jfr.consumer.RecordedEvent;
import jdk.jfr.consumer.RecordedFrame;
import jdk.jfr.consumer.RecordedStackTrace;
import jdk.jfr.consumer.RecordedThread;
import jdk.jfr.consumer.RecordingFile;

/**
 * A bench's numbers per window, from the JVMs' flight recordings and the bench's {@code .tsv} files. Per world: its
 * ticks against its tick length (fastrsc's {@code fastrsc.Tick} events, by game thread), each phase, what its game
 * thread allocated and its clients received per tick. Per JVM: its CPU, resident memory, allocation, GC pauses and heap
 * after GC. Postgres's CPU, memory and I/O; the box's load; the total against four cores; what the clients did; and the
 * game threads' hot methods in the last window.
 */
final class Report {

    static final String[] PHASES = {"between", "events", "npcAi", "playerTicks", "global", "logouts", "updates", "cleanup"};

    /** One world in one window. */
    static final class WorldWindow {
        final String window;
        final String world;
        final String jvm;
        final long from;
        final long to;
        final int online;
        final long bytesIn;
        final int tickMs;
        /** The clients' logins in the window, -1 where not probed. */
        final long logins;
        final List<Long> ticks = new ArrayList<>();
        final long[] phases = new long[PHASES.length];
        long allocated;
        long flushed;
        /** The game thread's jdk.ThreadCPULoad samples, user + system, each a share of all the JVM's processors. */
        final List<Double> cpuLoad = new ArrayList<>();
        /** The game thread's nanoseconds on a CPU and waiting on a run queue, from schedstat.tsv; -1 when not probed. */
        long schedCpu = -1;
        long schedWait = -1;

        WorldWindow(String[] f) {
            window = f[0];
            world = f[1];
            jvm = f[2];
            from = Long.parseLong(f[3]);
            to = Long.parseLong(f[4]);
            online = Integer.parseInt(f[5]);
            bytesIn = Long.parseLong(f[6]);
            tickMs = Integer.parseInt(f[7]);
            logins = f.length > 8 ? Long.parseLong(f[8]) : -1;
        }

        double seconds() {
            return (to - from) / 1000.0;
        }
    }

    /** One JVM in one window, from its recording. */
    static final class JvmWindow {
        final List<Long> pauses = new ArrayList<>();
        long gcs;
        final List<Long> heapAfterGc = new ArrayList<>();
        final Map<Long, long[]> threadAlloc = new HashMap<>();
        final Map<String, Integer> self = new HashMap<>();
        final Map<String, Integer> inclusive = new HashMap<>();
        final Map<String, Integer> lines = new HashMap<>();
        int samples;
        /** The reference's traced polls (start, duration), its NPC passes' starts, its phases, its game thread's ids. */
        final List<long[]> runs = new ArrayList<>();
        final List<Long> npcStarts = new ArrayList<>();
        final long[] refPhases = new long[PHASES.length];
        final java.util.Set<Long> gameThreads = new java.util.HashSet<>();
        /** Each thread's jdk.ThreadCPULoad samples (user + system), by name with digits folded to #. */
        final Map<String, List<Double>> threadLoad = new java.util.TreeMap<>();
        /** jdk.ThreadCPULoad samples per thread id. */
        final Map<Long, Integer> threadSamples = new HashMap<>();
        /** The other threads' samples: by top frame, and inclusive. */
        final Map<String, Integer> otherSelf = new HashMap<>();
        final Map<String, Integer> otherInclusive = new HashMap<>();
        int otherSamples;
        /** The JVM's threads' names by OS thread id. */
        final Map<Long, String> osNames = new HashMap<>();
    }

    /** Where each of the reference's traced phases counts; what is left of its tick is its players, logouts and updates. */
    static final int[] REFERENCE_PHASE_SLOT = {1, 2, 4, 4, 7};

    static String run(Path dir) throws IOException {
        List<WorldWindow> worlds = new ArrayList<>();
        for (String line : lines(dir.resolve("windows.tsv"))) {
            worlds.add(new WorldWindow(line.split("\t")));
        }
        Map<String, long[]> spans = new LinkedHashMap<>();
        for (WorldWindow w : worlds) {
            spans.putIfAbsent(w.window, new long[] {w.from, w.to});
        }
        List<String> jvmNames = worlds.stream().map(w -> w.jvm).distinct().toList();
        Map<String, Map<String, JvmWindow>> jvms = new LinkedHashMap<>();
        for (String jvm : jvmNames) {
            Map<String, JvmWindow> per = new LinkedHashMap<>();
            for (String win : spans.keySet()) {
                per.put(win, new JvmWindow());
            }
            jvms.put(jvm, per);
            Path jfr = dir.resolve(jvm + ".jfr");
            if (!Files.exists(jfr)) {
                continue;
            }
            try (RecordingFile rf = new RecordingFile(jfr)) {
                while (rf.hasMoreEvents()) {
                    RecordedEvent e = rf.readEvent();
                    long t = e.getStartTime().toEpochMilli();
                    for (var span : spans.entrySet()) {
                        if (t >= span.getValue()[0] && t < span.getValue()[1]) {
                            add(span.getKey(), jvm, per.get(span.getKey()), worlds, e);
                        }
                    }
                }
            }
        }
        for (var j : jvms.entrySet()) {
            for (var e : j.getValue().entrySet()) {
                referenceTicks(e.getKey(), j.getKey(), e.getValue(), worlds);
            }
        }
        for (String line : lines(dir.resolve("schedstat.tsv"))) {
            String[] f = line.split("\t");
            String name = null;
            for (JvmWindow v : jvms.getOrDefault(f[1], Map.of()).values()) {
                name = name != null ? name : v.osNames.get(Long.parseLong(f[2]));
            }
            if (name == null || !name.contains("GameThread")) {
                continue;
            }
            for (WorldWindow w : worlds) {
                if (w.window.equals(f[0]) && w.jvm.equals(f[1]) && gameThreadOf(name, w, worlds)) {
                    w.schedCpu = Math.max(0, w.schedCpu) + Long.parseLong(f[3]);
                    w.schedWait = Math.max(0, w.schedWait) + Long.parseLong(f[4]);
                }
            }
        }
        StringBuilder b = new StringBuilder();
        int processors = 0;
        for (String line : lines(dir.resolve("run.txt"))) {
            b.append("    ").append(line).append('\n');
            if (line.startsWith("cpus ")) {
                processors = cpuCount(line.substring(5).trim());
            }
        }
        b.append("\n## Worlds\n\nThe tick times are wall clock, so they include the time the game thread waited for a CPU that other"
                + " work on the box held. CPU/tick is the game thread's own CPU per tick (jdk.ThreadCPULoad user + system, times the "
                + processors + " server CPUs, times the tick), which excludes that wait; where the"
                + " window's schedstat was probed, CPU/tick and Wait/tick are the thread's time on a CPU and on a run queue (/proc/<pid>/task/"
                + "<tid>/schedstat).\n\n| Window | World | Clients | Ticks | Mean | p50 | p99 | Max | Tick | Mean/tick | CPU/tick | Wait/tick"
                + " | Game-thread alloc/tick | Out/tick (clients) | Per client | Flushed/tick |\n"
                + "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
        for (WorldWindow w : worlds) {
            List<Long> t = new ArrayList<>(w.ticks);
            Collections.sort(t);
            double n = Math.max(1, t.size());
            double tickRate = t.size() / w.seconds();
            b.append("| ").append(w.window).append(" | ").append(w.world).append(" | ").append(w.online).append(" | ").append(t.size())
                    .append(" | ").append(ms(mean(t))).append(" | ").append(ms(pct(t, 0.5))).append(" | ").append(ms(pct(t, 0.99)))
                    .append(" | ").append(ms(t.isEmpty() ? 0 : t.getLast())).append(" | ").append(w.tickMs).append(" ms | ")
                    .append(String.format("%.1f%%", mean(t) / 1e6 / w.tickMs * 100)).append(" | ")
                    .append(cpuPerTick(w, processors, t.size()) < 0 ? "-" : String.format("%.1f ms", cpuPerTick(w, processors, t.size())))
                    .append(" | ").append(w.schedWait < 0 ? "-" : String.format("%.1f ms", w.schedWait / 1e6 / n)).append(" | ").append(mb(w.allocated / n))
                    .append(" | ").append(mb(tickRate == 0 ? 0 : w.bytesIn / w.seconds() / tickRate)).append(" | ")
                    .append(String.format("%.0f B", tickRate == 0 || w.online == 0 ? 0 : w.bytesIn / w.seconds() / tickRate / w.online))
                    .append(" | ").append(mb(w.flushed / n)).append(" |\n");
        }
        // Ticks the world's log says were cut short by an exception (GameServer.liveTick's catch), and the cause.
        b.append("\n## Logins and ticks cut short by an exception\n\n| Window | World | Logins | Ticks cut short | Causes |\n|---|---|---|---|---|\n");
        for (WorldWindow w : worlds) {
            Path logs = dir.resolve("logs-" + w.world);
            Map<String, Integer> causes = new java.util.TreeMap<>();
            int n = 0;
            if (Files.isDirectory(logs)) {
                try (var files = Files.list(logs)) {
                    for (Path f : files.filter(Files::isRegularFile).toList()) {
                        for (String line : Files.readAllLines(f)) {
                            int at = line.indexOf(" exception in server tick: ");
                            if (at < 0) {
                                continue;
                            }
                            long t;
                            try {
                                t = java.time.Instant.parse(line.substring(0, at)).toEpochMilli();
                            } catch (RuntimeException e) {
                                continue;
                            }
                            if (t >= w.from && t < w.to) {
                                n++;
                                String cause = line.substring(at + " exception in server tick: ".length()).replaceAll("[0-9]+", "#");
                                causes.merge(cause.length() > 90 ? cause.substring(0, 90) : cause, 1, Integer::sum);
                            }
                        }
                    }
                }
            }
            b.append("| ").append(w.window).append(" | ").append(w.world).append(" | ")
                    .append(w.logins < 0 ? "-" : String.format("%d (%.2f/s)", w.logins, w.logins / w.seconds())).append(" | ").append(n).append(" | ")
                    .append(causes.isEmpty() ? "" : "`" + causes.toString().replace("|", "/") + "`").append(" |\n");
        }
        List<String> views = lines(dir.resolve("inview.tsv"));
        if (!views.isEmpty()) {
            b.append("\n## Players in view, per client-tick\n\n| Window | World | Mean | p50 | p90 | p99 | Max |\n|---|---|---|---|---|---|---|\n");
            for (String line : views) {
                String[] f = line.split("\t");
                long[] h = new long[f.length - 2];
                long total = 0;
                double sum = 0;
                for (int i = 0; i < h.length; i++) {
                    h[i] = Long.parseLong(f[i + 2]);
                    total += h[i];
                    sum += (double) i * h[i];
                }
                if (total == 0) {
                    continue;
                }
                b.append("| ").append(f[0]).append(" | ").append(f[1]).append(" | ").append(String.format("%.1f", sum / total));
                for (double q : new double[] {0.5, 0.9, 0.99}) {
                    long seen = 0;
                    int at = 0;
                    for (int i = 0; i < h.length; i++) {
                        seen += h[i];
                        if (seen >= q * total) {
                            at = i;
                            break;
                        }
                    }
                    b.append(" | ").append(at);
                }
                int max = 0;
                for (int i = 0; i < h.length; i++) {
                    if (h[i] > 0) {
                        max = i;
                    }
                }
                b.append(" | ").append(max).append(" |\n");
            }
        }
        b.append("\n## Phases, mean ms per tick\n\n| Window | World |");
        for (String ph : PHASES) {
            b.append(' ').append(ph).append(" |");
        }
        b.append("\n|---|---|").append("---|".repeat(PHASES.length)).append('\n');
        for (WorldWindow w : worlds) {
            double n = Math.max(1, w.ticks.size());
            b.append("| ").append(w.window).append(" | ").append(w.world).append(" |");
            for (long ph : w.phases) {
                b.append(String.format(" %.2f |", ph / n / 1e6));
            }
            b.append('\n');
        }
        Map<String, Map<String, String[]>> procs = new LinkedHashMap<>();
        for (String line : lines(dir.resolve("processes.tsv"))) {
            String[] f = line.split("\t");
            procs.computeIfAbsent(f[0], k -> new LinkedHashMap<>()).put(f[1], f);
        }
        b.append("\n## JVMs\n\n| Window | JVM | CPU | RSS | Alloc | GCs | Pause p99 | Pause max | Heap after GC |\n"
                + "|---|---|---|---|---|---|---|---|---|\n");
        for (var j : jvms.entrySet()) {
            for (var e : j.getValue().entrySet()) {
                JvmWindow v = e.getValue();
                long[] span = spans.get(e.getKey());
                double s = (span[1] - span[0]) / 1000.0;
                long alloc = 0;
                for (long[] a : v.threadAlloc.values()) {
                    alloc += a[1] - a[0];
                }
                List<Long> p = new ArrayList<>(v.pauses);
                Collections.sort(p);
                String[] pr = procs.getOrDefault(e.getKey(), Map.of()).get(j.getKey());
                b.append("| ").append(e.getKey()).append(" | ").append(j.getKey()).append(" | ")
                        .append(pr == null ? "" : pr[2] + " cores").append(" | ").append(pr == null ? "" : pr[3] + " MB").append(" | ")
                        .append(String.format("%.0f MB/s", alloc / s / (1 << 20))).append(" | ").append(v.gcs).append(" | ")
                        .append(String.format("%.3f ms", pct(p, 0.99) / 1e6)).append(" | ")
                        .append(String.format("%.3f ms", p.isEmpty() ? 0 : p.getLast() / 1e6)).append(" | ")
                        .append(mb(mean(v.heapAfterGc))).append(" |\n");
            }
        }
        b.append("\n## Threads\n\nThe busiest threads by name (digits folded, so a pool's workers add up), in cores: each name's mean"
                + " jdk.ThreadCPULoad times the samples per thread, times the " + processors + " server CPUs.\n\n| Window | JVM | Threads |\n|---|---|---|\n");
        for (var j : jvms.entrySet()) {
            for (var e : j.getValue().entrySet()) {
                int samplesPerThread = 0;
                for (int c : e.getValue().threadSamples.values()) {
                    samplesPerThread = Math.max(samplesPerThread, c);
                }
                List<Map.Entry<String, Double>> load = new ArrayList<>();
                for (var t : e.getValue().threadLoad.entrySet()) {
                    double sum = 0;
                    for (double d : t.getValue()) {
                        sum += d;
                    }
                    load.add(Map.entry(t.getKey(), samplesPerThread == 0 ? 0 : sum / samplesPerThread * processors));
                }
                load.sort(Map.Entry.<String, Double>comparingByValue().reversed());
                StringBuilder tb = new StringBuilder();
                for (int i = 0; i < Math.min(8, load.size()); i++) {
                    tb.append(i == 0 ? "" : ", ").append(String.format("%s %.3f", load.get(i).getKey(), load.get(i).getValue()));
                }
                if (!load.isEmpty()) {
                    b.append("| ").append(e.getKey()).append(" | ").append(j.getKey()).append(" | ").append(tb.toString().replace("|", "/"))
                            .append(" |\n");
                }
            }
        }
        b.append("\n## Processes and Postgres\n\n| Window | Process | CPU (cores) | Memory |\n|---|---|---|---|\n");
        for (var w : procs.entrySet()) {
            for (String[] f : w.getValue().values()) {
                b.append("| ").append(f[0]).append(" | ").append(f[1]).append(" | ").append(f[2]).append(" | ").append(f[3])
                        .append(f[1].equals("postgres") || f[1].equals("mariadb") ? " MB (PSS)" : " MB (RSS)").append(" |\n");
            }
        }
        b.append("\n| Window | WAL | Written | Read | Commits | Rows inserted | Rows updated or deleted |\n|---|---|---|---|---|---|---|\n");
        for (String line : lines(dir.resolve("postgres.tsv"))) {
            String[] f = line.split("\t");
            double s = Double.parseDouble(f[1]);
            b.append("| ").append(f[0]).append(" | ").append(rate(Long.parseLong(f[2]), s)).append(" | ").append(rate(Long.parseLong(f[3]), s))
                    .append(" | ").append(rate(Long.parseLong(f[4]), s)).append(" | ").append(String.format("%.1f/s", Long.parseLong(f[5]) / s))
                    .append(" | ").append(String.format("%.0f/s", Long.parseLong(f[6]) / s)).append(" | ")
                    .append(String.format("%.0f/s", Long.parseLong(f[7]) / s)).append(" |\n");
        }
        b.append("\n## Against four cores\n\n| Window | Worlds | Clients | Servers + Postgres | Of 4 cores | Projected to 10 worlds | Factor to fit 50% |\n"
                + "|---|---|---|---|---|---|---|\n");
        for (var w : procs.entrySet()) {
            double cores = 0;
            for (String[] f : w.getValue().values()) {
                if (!f[1].equals("generator")) {
                    cores += Double.parseDouble(f[2]);
                }
            }
            int nWorlds = 0;
            int clients = 0;
            for (WorldWindow ww : worlds) {
                if (ww.window.equals(w.getKey())) {
                    nWorlds++;
                    clients += ww.online;
                }
            }
            double projected = nWorlds == 0 ? 0 : cores * 10 / nWorlds;
            b.append("| ").append(w.getKey()).append(" | ").append(nWorlds).append(" | ").append(clients).append(" | ")
                    .append(String.format("%.2f cores", cores)).append(" | ").append(String.format("%.0f%%", cores / 4 * 100)).append(" | ")
                    .append(String.format("%.2f cores", projected)).append(" | ").append(String.format("%.2f", projected / 2.0)).append(" |\n");
        }
        b.append("\n## Summary\n\n| Window | Worlds | Clients | Worst mean | Worst p99 | Worst max | Game threads (Σ mean/tick) | Game threads (CPU)"
                + " | Servers + Postgres | JVM RSS + Postgres PSS | Out |\n|---|---|---|---|---|---|---|---|---|---|---|\n");
        for (var w : procs.entrySet()) {
            int nWorlds = 0;
            int clients = 0;
            double worstMean = 0;
            double worstP99 = 0;
            double worstMax = 0;
            double gameCores = 0;
            double gameCpu = 0;
            double out = 0;
            for (WorldWindow ww : worlds) {
                if (!ww.window.equals(w.getKey())) {
                    continue;
                }
                List<Long> t = new ArrayList<>(ww.ticks);
                Collections.sort(t);
                nWorlds++;
                clients += ww.online;
                worstMean = Math.max(worstMean, mean(t) / 1e6);
                worstP99 = Math.max(worstP99, pct(t, 0.99) / 1e6);
                worstMax = Math.max(worstMax, t.isEmpty() ? 0 : t.getLast() / 1e6);
                double busy = 0;
                for (long v : t) {
                    busy += v;
                }
                gameCores += busy / 1e9 / ww.seconds();
                gameCpu += Math.max(0, gameCores(ww, processors));
                out += ww.bytesIn / ww.seconds();
            }
            double cores = 0;
            long memory = 0;
            for (String[] f : w.getValue().values()) {
                if (!f[1].equals("generator")) {
                    cores += Double.parseDouble(f[2]);
                    memory += Long.parseLong(f[3]);
                }
            }
            b.append("| ").append(w.getKey()).append(" | ").append(nWorlds).append(" | ").append(clients).append(" | ")
                    .append(String.format("%.1f ms", worstMean)).append(" | ").append(String.format("%.1f ms", worstP99)).append(" | ")
                    .append(String.format("%.1f ms", worstMax)).append(" | ").append(String.format("%.2f cores", gameCores)).append(" | ")
                    .append(String.format("%.2f cores", gameCpu)).append(" | ").append(String.format("%.2f cores", cores)).append(" | ").append(String.format("%,d MB", memory)).append(" | ")
                    .append(String.format("%.1f MB/s", out / (1 << 20))).append(" |\n");
        }
        b.append("\n## Box\n\n| Window | At start | At end |\n|---|---|---|\n");
        for (String line : lines(dir.resolve("box.tsv"))) {
            String[] f = line.split("\t");
            b.append("| ").append(f[0]).append(" | ").append(f[1]).append(", ").append(f[2]).append(" | ").append(f[3]).append(", ")
                    .append(f[4]).append(" |\n");
        }
        Map<String, Map<String, Long>> acts = new java.util.TreeMap<>();
        String lastWindow = null;
        for (String line : lines(dir.resolve("actions.tsv"))) {
            String[] f = line.split("\t");
            lastWindow = f[0];
        }
        double lastSeconds = 1;
        for (WorldWindow w : worlds) {
            if (w.window.equals(lastWindow)) {
                lastSeconds = w.seconds();
            }
        }
        for (String line : lines(dir.resolve("actions.tsv"))) {
            String[] f = line.split("\t");
            if (f[0].equals(lastWindow)) {
                acts.computeIfAbsent(f[2], k -> new LinkedHashMap<>()).merge(f[1], Long.parseLong(f[3]), Long::sum);
            }
        }
        if (!acts.isEmpty()) {
            b.append("\n## What the clients did in ").append(lastWindow).append(", per minute, all worlds\n\n| Action | Per minute |\n|---|---|\n");
            for (var e : acts.entrySet()) {
                long total = e.getValue().values().stream().mapToLong(Long::longValue).sum();
                b.append("| ").append(e.getKey()).append(" | ").append(String.format("%.0f", total / lastSeconds * 60)).append(" |\n");
            }
        }
        List<String> msgs = lines(dir.resolve("messages.tsv"));
        if (!msgs.isEmpty()) {
            b.append("\n## Server messages to one client in ").append(Population.SAMPLE).append(", first world, cumulative\n\n| Count | Message |\n|---|---|\n");
            for (String line : msgs) {
                String[] f = line.split("\t");
                if (f[0].equals(lastWindow)) {
                    b.append("| ").append(f[2]).append(" | `").append(f.length > 3 ? f[3].replace("|", "/") : "").append("` |\n");
                }
            }
        }
        for (var j : jvms.entrySet()) {
            JvmWindow v = j.getValue().get(lastWindow);
            if (v != null && v.samples > 0) {
                b.append("\n## ").append(j.getKey()).append(": game threads, ").append(v.samples).append(" samples in ").append(lastWindow)
                        .append(", top frames\n\n");
                top(b, v.self, v.samples, 25);
                b.append("\nTop lines (with -XX:+DebugNonSafepoints a sample's own line, else the nearest debug point's):\n\n");
                top(b, v.lines, v.samples, 25);
                b.append("\nInclusive (each method once per sample):\n\n");
                top(b, v.inclusive, v.samples, 40);
            }
            if (v != null && v.otherSamples > 0) {
                b.append("\n## ").append(j.getKey()).append(": the other threads (carriers, writers, compilers), ").append(v.otherSamples)
                        .append(" samples in ").append(lastWindow).append(", Java frames only\n\n");
                top(b, v.otherSelf, v.otherSamples, 15);
                b.append("\nInclusive:\n\n");
                top(b, v.otherInclusive, v.otherSamples, 30);
            }
        }
        return b.toString();
    }

    /**
     * The reference's ticks, for its one world: each poll that holds an NPC pass, which runs once a tick
     * (Server.java:695-770); what its traced phases leave of the tick goes to players, logouts and updates together, and
     * its game thread's allocation is the thread's own statistics.
     */
    private static void referenceTicks(String window, String jvm, JvmWindow v, List<WorldWindow> worlds) {
        if (v.runs.isEmpty()) {
            return;
        }
        for (WorldWindow w : worlds) {
            if (!w.window.equals(window) || !w.jvm.equals(jvm) || !w.ticks.isEmpty()) {
                continue;
            }
            v.runs.sort((a, c) -> Long.compare(a[0], c[0]));
            Collections.sort(v.npcStarts);
            long total = 0;
            int n = 0;
            for (long[] r : v.runs) {
                while (n < v.npcStarts.size() && v.npcStarts.get(n) < r[0]) {
                    n++;
                }
                if (n < v.npcStarts.size() && v.npcStarts.get(n) <= r[0] + r[1]) {
                    w.ticks.add(r[1]);
                    total += r[1];
                }
            }
            long known = 0;
            for (int i = 0; i < PHASES.length; i++) {
                w.phases[i] += v.refPhases[i];
                known += v.refPhases[i];
            }
            w.phases[3] += Math.max(0, total - known);
            for (long id : v.gameThreads) {
                long[] a = v.threadAlloc.get(id);
                if (a != null) {
                    w.allocated += a[1] - a[0];
                }
            }
        }
    }

    private static List<String> lines(Path f) throws IOException {
        return Files.exists(f) ? Files.readAllLines(f).stream().filter(l -> !l.isBlank()).toList() : List.of();
    }

    private static void add(String window, String jvm, JvmWindow v, List<WorldWindow> worlds, RecordedEvent e) {
        switch (e.getEventType().getName()) {
            case "fastrsc.Tick" -> {
                RecordedThread t = e.getThread();
                String name = t == null ? "" : t.getJavaName();
                for (WorldWindow w : worlds) {
                    if (w.window.equals(window) && w.jvm.equals(jvm) && name != null && name.startsWith(w.world + " :")) {
                        w.ticks.add(e.getDuration().toNanos());
                        for (int i = 0; i < PHASES.length; i++) {
                            w.phases[i] += e.getDuration(PHASES[i]).toNanos();
                        }
                        w.allocated += e.getLong("allocated");
                        w.flushed += e.getLong("flushed");
                    }
                }
            }
            case "jdk.MethodTrace" -> {
                if (e.getValue("method") instanceof jdk.jfr.consumer.RecordedMethod m) {
                    String name = m.getType().getName() + "::" + m.getName();
                    long start = e.getStartTime().getEpochSecond() * 1_000_000_000L + e.getStartTime().getNano();
                    long d = e.getDuration().toNanos();
                    if (name.equals(Servers.REFERENCE_TICK)) {
                        v.runs.add(new long[] {start, d});
                    } else {
                        int at = java.util.Arrays.asList(Servers.REFERENCE_PHASES).indexOf(name);
                        if (at >= 0) {
                            v.refPhases[REFERENCE_PHASE_SLOT[at]] += d;
                            if (at == 1) {
                                v.npcStarts.add(start);
                            }
                        }
                    }
                }
            }
            case "jdk.ThreadCPULoad" -> {
                RecordedThread t = e.getThread();
                String name = t == null ? null : t.getJavaName();
                if (name != null) {
                    v.osNames.put(t.getOSThreadId(), name);
                    v.threadSamples.merge(t.getId(), 1, Integer::sum);
                    v.threadLoad.computeIfAbsent(name.replaceAll("[0-9]+", "#"), k -> new ArrayList<>()).add(e.getDouble("user") + e.getDouble("system"));
                }
                if (name != null && name.contains("GameThread")) {
                    for (WorldWindow w : worlds) {
                        if (w.window.equals(window) && w.jvm.equals(jvm) && gameThreadOf(name, w, worlds)) {
                            w.cpuLoad.add(e.getDouble("user") + e.getDouble("system"));
                        }
                    }
                }
            }
            case "jdk.GCPhasePause" -> v.pauses.add(e.getDuration().toNanos());
            case "jdk.GarbageCollection" -> v.gcs++;
            case "jdk.GCHeapSummary" -> {
                if ("After GC".equals(e.getString("when"))) {
                    v.heapAfterGc.add(e.getLong("heapUsed"));
                }
            }
            case "jdk.ThreadAllocationStatistics" -> {
                RecordedThread t = e.getThread("thread");
                if (t != null) {
                    if (t.getJavaName() != null && t.getJavaName().contains("GameThread")) {
                        v.gameThreads.add(t.getId());
                    }
                    long a = e.getLong("allocated");
                    long[] r = v.threadAlloc.computeIfAbsent(t.getId(), k -> new long[] {a, a});
                    r[0] = Math.min(r[0], a);
                    r[1] = Math.max(r[1], a);
                }
            }
            case "jdk.ExecutionSample" -> {
                RecordedThread t = e.getThread("sampledThread");
                RecordedStackTrace st = e.getStackTrace();
                if (t != null && st != null && t.getJavaName() != null && !t.getJavaName().contains("GameThread")) {
                    v.otherSamples++;
                    List<RecordedFrame> frames = st.getFrames();
                    if (!frames.isEmpty()) {
                        v.otherSelf.merge(name(frames.getFirst()), 1, Integer::sum);
                    }
                    java.util.Set<String> seen = new java.util.HashSet<>();
                    for (RecordedFrame f : frames) {
                        if (seen.add(name(f))) {
                            v.otherInclusive.merge(name(f), 1, Integer::sum);
                        }
                    }
                } else if (t != null && st != null && t.getJavaName() != null) {
                    v.samples++;
                    List<RecordedFrame> frames = st.getFrames();
                    if (!frames.isEmpty()) {
                        v.self.merge(name(frames.getFirst()), 1, Integer::sum);
                        v.lines.merge(name(frames.getFirst()) + ":" + frames.getFirst().getLineNumber(), 1, Integer::sum);
                    }
                    java.util.Set<String> seen = new java.util.HashSet<>();
                    for (RecordedFrame f : frames) {
                        String n = name(f);
                        if (seen.add(n)) {
                            v.inclusive.merge(n, 1, Integer::sum);
                        }
                    }
                }
            }
            default -> {}
        }
    }

    private static void top(StringBuilder b, Map<String, Integer> counts, int samples, int n) {
        List<Map.Entry<String, Integer>> l = new ArrayList<>(counts.entrySet());
        l.sort(Map.Entry.<String, Integer>comparingByValue().reversed());
        b.append("| Share | Method |\n|---|---|\n");
        for (int i = 0; i < Math.min(n, l.size()); i++) {
            b.append(String.format("| %.1f%% | `%s` |%n", 100.0 * l.get(i).getValue() / samples, l.get(i).getKey()));
        }
    }

    private static String name(RecordedFrame f) {
        String c = f.getMethod().getType().getName();
        return c.substring(c.lastIndexOf('.') + 1) + "." + f.getMethod().getName();
    }

    private static double mean(List<Long> l) {
        if (l.isEmpty()) {
            return 0;
        }
        double s = 0;
        for (long v : l) {
            s += v;
        }
        return s / l.size();
    }

    /** Whether a game thread's name (or its comm, cut to 15 characters) is the world's: its own, or its JVM's only world's. */
    private static boolean gameThreadOf(String name, WorldWindow w, List<WorldWindow> worlds) {
        if (name.startsWith(w.world + " :")) {
            return true;
        }
        return worlds.stream().filter(o -> o.window.equals(w.window) && o.jvm.equals(w.jvm)).count() == 1;
    }

    /** The game thread's CPU in cores: schedstat's where probed, else jdk.ThreadCPULoad's; -1 if neither. */
    private static double gameCores(WorldWindow w, int processors) {
        if (w.schedCpu >= 0) {
            return w.schedCpu / 1e9 / w.seconds();
        }
        return w.cpuLoad.isEmpty() ? -1 : meanOf(w.cpuLoad) * processors;
    }

    /** {@link #gameCores} as milliseconds per tick run. */
    private static double cpuPerTick(WorldWindow w, int processors, int ticks) {
        double c = gameCores(w, processors);
        return c < 0 ? -1 : ticks == 0 ? 0 : c * w.seconds() * 1e3 / ticks;
    }

    private static double meanOf(List<Double> l) {
        double s = 0;
        for (double v : l) {
            s += v;
        }
        return l.isEmpty() ? 0 : s / l.size();
    }

    /** The CPUs in a list such as {@code 6-9,16-19}. */
    private static int cpuCount(String spec) {
        int n = 0;
        for (String part : spec.split(",")) {
            String[] r = part.split("-");
            n += r.length == 1 ? 1 : Integer.parseInt(r[1]) - Integer.parseInt(r[0]) + 1;
        }
        return n;
    }

    private static double pct(List<Long> sorted, double q) {
        if (sorted.isEmpty()) {
            return 0;
        }
        return sorted.get(Math.min(sorted.size() - 1, (int) Math.ceil(sorted.size() * q) - 1));
    }

    private static String ms(double ns) {
        return String.format("%.2f ms", ns / 1e6);
    }

    private static String mb(double bytes) {
        return bytes >= 1 << 20 ? String.format("%.1f MB", bytes / (1 << 20)) : String.format("%.0f kB", bytes / 1024);
    }

    private static String rate(long bytes, double s) {
        return String.format("%.2f MB/s", bytes / s / (1 << 20));
    }
}
