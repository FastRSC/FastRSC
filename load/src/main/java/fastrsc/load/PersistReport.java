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
import java.util.TreeMap;
import jdk.jfr.consumer.RecordedEvent;
import jdk.jfr.consumer.RecordedMethod;
import jdk.jfr.consumer.RecordedThread;
import jdk.jfr.consumer.RecordingFile;

/**
 * The persistence bench's numbers from its files and flight recording: per stretch, the store's calls (saves, loads,
 * claims, logins) with their latencies and round trips, the round trips and their time on each thread (the game
 * thread's among them), the ticks, the database's counters per second and per save, its CPU and bytes written, the
 * clients' login latencies, and the shutdown's timeline.
 */
final class PersistReport {

    private PersistReport() {}

    /** One traced call: its method, thread, start and duration in nanoseconds, and for a batch its writes. */
    record Call(String kind, String thread, long threadId, long start, long nanos, int n) {
        Call(String kind, String thread, long threadId, long start, long nanos) {
            this(kind, thread, threadId, start, nanos, 1);
        }

        long end() {
            return start + nanos;
        }
    }

    static String run(Path dir) throws IOException {
        Map<String, long[]> phases = new LinkedHashMap<>();
        for (String l : Files.readAllLines(dir.resolve("phases.tsv"))) {
            String[] f = l.split("\t");
            phases.put(f[0], new long[] {Long.parseLong(f[1]), Long.parseLong(f[2])});
        }
        Map<String, Map<String, Long>> snaps = new HashMap<>();
        for (String l : Files.readAllLines(dir.resolve("db-snapshots.tsv"))) {
            String[] f = l.split("\t");
            snaps.computeIfAbsent(f[0], k -> new TreeMap<>()).put(f[1], Long.parseLong(f[2]));
        }
        boolean reference = Files.exists(dir.resolve("refroot"));
        List<Call> calls = new ArrayList<>();
        List<long[]> ticks = new ArrayList<>();
        List<long[]> refPolls = new ArrayList<>();
        List<Long> npcPasses = new ArrayList<>();
        List<long[]> pauses = new ArrayList<>();
        Path jfr = dir.resolve("server.jfr");
        if (Files.exists(jfr)) {
            try (RecordingFile rf = new RecordingFile(jfr)) {
                while (rf.hasMoreEvents()) {
                    RecordedEvent e = rf.readEvent();
                    long start = e.getStartTime().getEpochSecond() * 1_000_000_000L + e.getStartTime().getNano();
                    long d = e.getDuration().toNanos();
                    switch (e.getEventType().getName()) {
                        case "jdk.MethodTrace" -> {
                            if (!(e.getValue("method") instanceof RecordedMethod m)) {
                                continue;
                            }
                            String name = m.getType().getName() + "::" + m.getName();
                            RecordedThread t = e.getThread();
                            String thread = t == null ? "?" : t.getJavaName() == null ? "?" : t.getJavaName();
                            long tid = t == null ? -1 : t.getJavaThreadId();
                            if (name.equals(PersistServers.REF_TICK)) {
                                refPolls.add(new long[] {start, d});
                                continue;
                            }
                            if (name.equals(PersistServers.REF_NPCS)) {
                                npcPasses.add(start);
                                continue;
                            }
                            String kind = kind(name, m.getDescriptor());
                            if (kind != null) {
                                calls.add(new Call(kind, thread, tid, start, d));
                            }
                        }
                        case "fastrsc.Tick" -> ticks.add(new long[] {start, d});
                        case "fastrsc.StoreWrite", "fastrsc.StoreBatch", "fastrsc.StoreCall" -> {
                            RecordedThread t = e.getThread();
                            String thread = t == null ? "?" : t.getJavaName() == null ? "?" : t.getJavaName();
                            long tid = t == null ? -1 : t.getJavaThreadId();
                            switch (e.getEventType().getName()) {
                                case "fastrsc.StoreWrite" -> calls.add(new Call("save", thread, tid, start, d));
                                case "fastrsc.StoreBatch" -> calls.add(new Call("batch", thread, tid, start, d, e.getInt("writes")));
                                default -> calls.add(new Call(switch (e.getString("kind")) {
                                    case "load" -> "load";
                                    case "claim" -> "claim";
                                    case "login" -> "login-read";
                                    default -> "store-other";
                                }, thread, tid, start, d));
                            }
                        }
                        case "jdk.GCPhasePause" -> pauses.add(new long[] {start, d});
                        default -> {}
                    }
                }
            }
        }
        if (reference) {
            refPolls.sort((a, b) -> Long.compare(a[0], b[0]));
            Collections.sort(npcPasses);
            int n = 0;
            for (long[] p : refPolls) {
                while (n < npcPasses.size() && npcPasses.get(n) < p[0]) {
                    n++;
                }
                if (n < npcPasses.size() && npcPasses.get(n) <= p[0] + p[1]) {
                    ticks.add(p);
                }
            }
        }
        calls.sort((a, b) -> Long.compare(a.start, b.start));
        boolean events = calls.stream().anyMatch(c -> c.kind.equals("batch"));
        calls = classify(calls, events);
        List<long[]> logins = new ArrayList<>();
        if (Files.exists(dir.resolve("logins.tsv"))) {
            for (String l : Files.readAllLines(dir.resolve("logins.tsv"))) {
                String[] f = l.split("\t");
                logins.add(new long[] {Long.parseLong(f[0]), Long.parseLong(f[1])});
            }
        }
        StringBuilder b = new StringBuilder();
        b.append("# Persistence bench: ").append(reference ? "reference on MariaDB" : "fastrsc on Postgres").append("\n\n");
        if (events) {
            b.append("A save's latency is from its call to its commit, its lane's queue included; a transaction's (Tx) is its"
                    + " batch's, as the store without batches measured a save.\n\n");
        }
        b.append("| Stretch | Seconds | Saves | Saves/s | Save p50 | p99 | max | Round trips/save | Saves/tx | Tx p50 | Tx p99 | Loads"
                + " | Load p99 | Login reads | Login read p99 | Claims | Claim p99 | Logins (client) | Login p50 | p99 | max | Ticks"
                + " | Tick mean | p99 | max |\n");
        b.append("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
        for (Map.Entry<String, long[]> p : phases.entrySet()) {
            long from = p.getValue()[0] * 1_000_000L;
            long to = p.getValue()[1] * 1_000_000L;
            double secs = (p.getValue()[1] - p.getValue()[0]) / 1000.0;
            List<Long> saves = durations(calls, "save", from, to);
            List<Long> loads = durations(calls, "load", from, to);
            List<Long> claims = durations(calls, "claim", from, to);
            List<Long> reads = durations(calls, "login-read", from, to);
            List<Long> batches = durations(calls, events ? "batch" : "save", from, to);
            long batchWrites = 0;
            for (Call c : calls) {
                if (c.kind.equals(events ? "batch" : "save") && c.start >= from && c.start < to) {
                    batchWrites += c.n;
                }
            }
            List<Long> login = new ArrayList<>();
            for (long[] l : logins) {
                if (l[0] * 1_000_000L >= from && l[0] * 1_000_000L < to) {
                    login.add(l[1]);
                }
            }
            Collections.sort(login);
            List<Long> t = new ArrayList<>();
            for (long[] k : ticks) {
                if (k[0] >= from && k[0] < to) {
                    t.add(k[1]);
                }
            }
            Collections.sort(t);
            long rt = roundTripsIn(calls, events ? "batch" : "save", from, to);
            b.append(String.format("| %s | %.0f | %d | %.2f | %s | %s | %s | %s | %s | %s | %s | %d | %s | %d | %s | %d | %s | %d | %s | %s | %s | %d"
                    + " | %s | %s | %s |%n",
                    p.getKey(), secs, saves.size(), saves.size() / secs, ms(pct(saves, 0.5)), ms(pct(saves, 0.99)), ms(max(saves)),
                    saves.isEmpty() ? "" : String.format("%.2f", (double) rt / saves.size()),
                    batches.isEmpty() ? "" : String.format("%.2f", (double) batchWrites / batches.size()), ms(pct(batches, 0.5)),
                    ms(pct(batches, 0.99)), loads.size(), ms(pct(loads, 0.99)), reads.size(), ms(pct(reads, 0.99)),
                    claims.size(), ms(pct(claims, 0.99)), login.size(), ms(pct(login, 0.5)), ms(pct(login, 0.99)), ms(max(login)),
                    t.size(), ms(mean(t)), ms(pct(t, 0.99)), ms(max(t))));
        }
        for (String stretch : List.of("window", "storm", "ramp")) {
            long[] w = phases.get(stretch);
            if (w == null) {
                continue;
            }
            long from = w[0] * 1_000_000L;
            long to = w[1] * 1_000_000L;
            double secs = (w[1] - w[0]) / 1000.0;
            b.append("\n## ").append(stretch).append(": round trips by thread\n\n| Thread | Round trips | per s | Time in them | share of wall |\n|---|---|---|---|---|\n");
            Map<String, long[]> byThread = new TreeMap<>();
            for (Call c : calls) {
                if (c.kind.equals("rt") && c.start >= from && c.start < to) {
                    long[] a = byThread.computeIfAbsent(threadGroup(c.thread), k -> new long[2]);
                    a[0]++;
                    a[1] += c.nanos;
                }
            }
            for (Map.Entry<String, long[]> e : byThread.entrySet()) {
                b.append(String.format("| %s | %d | %.1f | %.2f s | %.2f%% |%n", e.getKey(), e.getValue()[0], e.getValue()[0] / secs,
                        e.getValue()[1] / 1e9, 100.0 * e.getValue()[1] / 1e9 / secs));
            }
            List<long[]> inTicks = new ArrayList<>();
            for (long[] k : ticks) {
                if (k[0] >= from && k[0] < to) {
                    inTicks.add(k);
                }
            }
            inTicks.sort((x, y) -> Long.compare(x[0], y[0]));
            long blocked = 0;
            long blockedCalls = 0;
            long worst = 0;
            int ti = 0;
            long[] perTick = new long[inTicks.size()];
            for (Call c : calls) {
                if (!c.kind.equals("rt") || c.start < from || c.start >= to || !onTick(c.thread)) {
                    continue;
                }
                blocked += c.nanos;
                blockedCalls++;
                while (ti < inTicks.size() && inTicks.get(ti)[0] + inTicks.get(ti)[1] < c.start) {
                    ti++;
                }
                if (ti < inTicks.size() && inTicks.get(ti)[0] <= c.start) {
                    perTick[ti] += c.nanos;
                    worst = Math.max(worst, perTick[ti]);
                }
            }
            b.append(String.format("%nThe tick blocked on the database (round trips on the game thread, and on the event threads the"
                    + " tick awaits): %d round trips, %.3f s in all, %.2f ms per tick on average over %d ticks, %.2f ms in the worst tick%n",
                    blockedCalls, blocked / 1e9, inTicks.isEmpty() ? 0 : blocked / 1e6 / inTicks.size(), inTicks.size(), worst / 1e6));
            int claimed = durations(calls, "claim", from, to).size();
            if (events && claimed > 0) {
                long rts = roundTripsIn(calls, "login-read", from, to) + roundTripsIn(calls, "load", from, to)
                        + roundTripsIn(calls, "claim", from, to);
                b.append(String.format("%nThe store's logins: %d claims, %.2f round trips a claim inside its reads and its claim"
                        + " (a store whose login reads its login data in a call of its own has those round trips too)%n", claimed,
                        (double) rts / claimed));
            }
            List<Long> requests = durations(calls, "login", from, to);
            if (!requests.isEmpty()) {
                b.append(String.format("%nThe login thread's login requests: %d, p50 %s, p99 %s, max %s%n", requests.size(),
                        ms(pct(requests, 0.5)), ms(pct(requests, 0.99)), ms(max(requests))));
            }
            Map<String, Long> a = snaps.get(stretch + ".from");
            Map<String, Long> z = snaps.get(stretch + ".to");
            if (a == null || z == null) {
                continue;
            }
            int saves = durations(calls, "save", from, to).size();
            b.append("\n## ").append(stretch).append(": the database\n\n| Counter | Total | per s | per save |\n|---|---|---|---|\n");
            for (String key : reference ? MY_KEYS : PG_KEYS) {
                Long v0 = a.get(key);
                Long v1 = z.get(key);
                if (v0 == null || v1 == null) {
                    continue;
                }
                long d = v1 - v0;
                b.append(String.format("| %s | %d | %.1f | %s |%n", key, d, d / secs, saves == 0 ? "" : String.format("%.1f", (double) d / saves)));
            }
            for (Map.Entry<String, Long> e : z.entrySet()) {
                if (e.getKey().startsWith("proc.")) {
                    long d = e.getValue() - a.getOrDefault(e.getKey(), 0L);
                    b.append(String.format("| %s | %d | %.1f | %s |%n", e.getKey(), d, d / secs,
                            saves == 0 ? "" : String.format("%.1f", (double) d / saves)));
                }
            }
            long cpu = z.getOrDefault("db.cpu", 0L) - a.getOrDefault("db.cpu", 0L);
            long scpu = z.getOrDefault("server.cpu", 0L) - a.getOrDefault("server.cpu", 0L);
            b.append(String.format("| database CPU | %.2f s | %.3f cores | %s ms |%n", cpu / 100.0, cpu / 100.0 / secs,
                    saves == 0 ? "" : String.format("%.2f", cpu * 10.0 / saves)));
            b.append(String.format("| server CPU | %.2f s | %.3f cores | |%n", scpu / 100.0, scpu / 100.0 / secs));
            b.append(String.format("| server RSS | %d MB | | |%n", z.getOrDefault("server.rss_kb", 0L) / 1024));
        }
        Path statements = dir.resolve("statements.tsv");
        if (Files.exists(statements)) {
            b.append("\n## window: pg_stat_statements, by total time\n\n| Calls | Total ms | Mean ms | Rows | WAL bytes | Dirtied | Query |\n|---|---|---|---|---|---|---|\n");
            int n = 0;
            for (String l : Files.readAllLines(statements)) {
                String[] f = l.split("\t", 9);
                long callsN = Long.parseLong(f[0]);
                double total = Double.parseDouble(f[1]);
                String q = f[8].length() > 140 ? f[8].substring(0, 140) + "…" : f[8];
                b.append(String.format("| %d | %.1f | %.3f | %s | %s | %s | `%s` |%n", callsN, total, callsN == 0 ? 0 : total / callsN, f[2], f[3], f[6],
                        q.replace("|", "\\|")));
                if (++n == 30) {
                    break;
                }
            }
        }
        Path waits = dir.resolve("waits.tsv");
        if (Files.exists(waits)) {
            b.append("\n## The database's sessions, sampled every 200 ms over the run\n\n| State | Samples |\n|---|---|\n");
            List<String[]> rows = new ArrayList<>();
            for (String l : Files.readAllLines(waits)) {
                rows.add(l.split("\t"));
            }
            rows.sort((x, y) -> Long.compare(Long.parseLong(y[1]), Long.parseLong(x[1])));
            for (String[] r : rows) {
                b.append("| ").append(r[0]).append(" | ").append(r[1]).append(" |\n");
            }
        }
        Path shutdown = dir.resolve("shutdown.tsv");
        if (Files.exists(shutdown) && phases.containsKey("shutdown")) {
            long t0 = phases.get("shutdown")[0];
            long lastChange = -1;
            long exited = -1;
            long first = -1;
            String saved = null;
            long prev = -1;
            long cpu0 = -1;
            long cpu1 = -1;
            long w0 = -1;
            long w1 = -1;
            for (String l : Files.readAllLines(shutdown)) {
                String[] f = l.split("\t");
                switch (f[0]) {
                    case "exited" -> exited = Long.parseLong(f[1]);
                    case "saved_after" -> saved = f[1] + " sessions saved, the last at +" + f[2] + " ms";
                    default -> {
                        long t = Long.parseLong(f[0]);
                        long c = Long.parseLong(f[1]);
                        if (prev >= 0 && c != prev) {
                            lastChange = t;
                            if (first < 0) {
                                first = t;
                            }
                        }
                        prev = c;
                        cpu1 = Long.parseLong(f[2]);
                        w1 = Long.parseLong(f[3]);
                        if (cpu0 < 0) {
                            cpu0 = cpu1;
                            w0 = w1;
                        }
                    }
                }
            }
            List<Long> saves = durations(calls, "save", t0 * 1_000_000L, Long.MAX_VALUE);
            b.append("\n## Shutdown\n\n");
            b.append("- the stop at +0 (").append(reference ? "`::shutdown 30`: a 30 s countdown first" : "SIGTERM").append(")\n");
            b.append("- commits first seen moving at +").append(first).append(" ms, last at +").append(lastChange).append(" ms\n");
            b.append("- the server exited at +").append(exited).append(" ms\n");
            if (saved != null) {
                b.append("- ").append(saved).append("\n");
            }
            b.append("- saves in the recording after the stop: ").append(saves.size()).append(", p50 ").append(ms(pct(saves, 0.5)))
                    .append(", p99 ").append(ms(pct(saves, 0.99))).append("\n");
            b.append(String.format("- database CPU over the shutdown: %.2f s; bytes written %d%n", (cpu1 - cpu0) / 100.0, w1 - w0));
            Map<String, Long> a = snaps.get("shutdown.from");
            Map<String, Long> z = snaps.get("shutdown.to");
            if (a != null && z != null) {
                for (String key : reference ? MY_KEYS : PG_KEYS) {
                    if (a.containsKey(key) && z.containsKey(key)) {
                        b.append("- ").append(key).append(": ").append(z.get(key) - a.get(key)).append("\n");
                    }
                }
            }
        }
        long[] totals = new long[2];
        for (long[] p : pauses) {
            totals[0]++;
            totals[1] = Math.max(totals[1], p[1]);
        }
        b.append(String.format("%nGC pauses over the run: %d, max %.3f ms%n", totals[0], totals[1] / 1e6));
        return b.toString();
    }

    static final List<String> MY_KEYS = List.of("my.Questions", "my.Com_select", "my.Com_insert", "my.Com_delete", "my.Com_delete_multi",
            "my.Com_update", "my.Com_update_multi", "my.Com_replace", "my.Com_commit", "my.Com_begin", "my.Innodb_rows_inserted",
            "my.Innodb_rows_deleted", "my.Innodb_rows_updated", "my.Innodb_rows_read", "my.Innodb_os_log_written", "my.Innodb_data_written",
            "my.Innodb_data_writes", "my.Innodb_log_writes", "my.Innodb_os_log_fsyncs", "my.Innodb_data_fsyncs", "my.Innodb_pages_written",
            "my.Innodb_row_lock_waits", "my.Innodb_row_lock_time", "my.Bytes_received", "my.Bytes_sent", "db.write_bytes", "db.read_bytes");
    static final List<String> PG_KEYS = List.of("pg.db.xact_commit", "pg.db.xact_rollback", "pg.db.tup_inserted", "pg.db.tup_updated",
            "pg.db.tup_deleted", "pg.db.tup_returned", "pg.db.tup_fetched", "pg.db.blks_hit", "pg.db.blks_read", "pg.db.deadlocks",
            "pg.wal.wal_records", "pg.wal.wal_fpi", "pg.wal.wal_bytes", "pg.wal.wal_buffers_full", "pg.io.wal.writes", "pg.io.wal.write_bytes",
            "pg.io.wal.fsyncs", "pg.io.relation.writes", "pg.io.relation.write_bytes", "pg.io.relation.fsyncs", "pg.ckpt.num_timed",
            "pg.ckpt.buffers_written", "db.write_bytes", "db.read_bytes");

    /** A traced method's place: a store call, a round trip, or nothing to count. */
    private static String kind(String name, String descriptor) {
        if (name.equals(PersistServers.REF_SAVE)) {
            return "save";
        }
        if (name.equals(PersistServers.REF_LOAD)) {
            return "load";
        }
        if (name.equals(PersistServers.REF_LOGIN)) {
            return "login";
        }
        if (name.equals(PersistServers.REF_ROUND_TRIP) || name.equals(PersistServers.PG_ROUND_TRIP)) {
            return "rt";
        }
        if (name.equals(PersistServers.PG_TX)) {
            return "tx";
        }
        if (name.equals(PersistServers.PG_CHECK)) {
            return "m.check";
        }
        if (name.equals(PersistServers.PG_ALIVE)) {
            return "m.alive";
        }
        if (name.equals(PersistServers.PG_READ)) {
            return "m.read";
        }
        return null;
    }

    /**
     * fastrsc's transactions named by what ran inside them on their thread: a session check makes a save, a holder's
     * liveness a claim, a character read alone a load; any other is the store's or the backbone's other work. A store
     * that records its own calls ({@code events}) is counted by them instead.
     */
    private static List<Call> classify(List<Call> calls, boolean events) {
        Map<Long, List<Call>> markers = new HashMap<>();
        for (Call c : calls) {
            if (c.kind.startsWith("m.")) {
                markers.computeIfAbsent(c.threadId, k -> new ArrayList<>()).add(c);
            }
        }
        List<Call> out = new ArrayList<>(calls.size());
        for (Call c : calls) {
            if (c.kind.startsWith("m.")) {
                continue;
            }
            if (!c.kind.equals("tx")) {
                out.add(c);
                continue;
            }
            if (events) {
                out.add(new Call("tx-other", c.thread, c.threadId, c.start, c.nanos));
                continue;
            }
            boolean check = false;
            boolean alive = false;
            boolean read = false;
            List<Call> ms = markers.getOrDefault(c.threadId, List.of());
            int lo = 0;
            int hi = ms.size();
            while (lo < hi) {
                int mid = (lo + hi) >>> 1;
                if (ms.get(mid).start < c.start) {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            for (int i = lo; i < ms.size() && ms.get(i).start <= c.end(); i++) {
                Call m = ms.get(i);
                check |= m.kind.equals("m.check");
                alive |= m.kind.equals("m.alive");
                read |= m.kind.equals("m.read");
            }
            String kind = check ? "save" : alive ? "claim" : read ? "load" : "tx-other";
            out.add(new Call(kind, c.thread, c.threadId, c.start, c.nanos));
        }
        return out;
    }

    /**
     * The threads a tick waits on: its game thread, and the reference's event threads, which run each tick's events
     * under {@code invokeAll} (GameEventHandler.java:87, :111).
     */
    private static boolean onTick(String thread) {
        return thread.endsWith(": GameThread") || thread.contains(": EventHandler-");
    }

    private static String threadGroup(String thread) {
        return thread.replaceAll("\\d+", "N");
    }

    private static List<Long> durations(List<Call> calls, String kind, long from, long to) {
        List<Long> out = new ArrayList<>();
        for (Call c : calls) {
            if (c.kind.equals(kind) && c.start >= from && c.start < to) {
                out.add(c.nanos);
            }
        }
        Collections.sort(out);
        return out;
    }

    /** Round trips on the same thread inside a call of {@code kind} that starts in the stretch. */
    private static long roundTripsIn(List<Call> calls, String kind, long from, long to) {
        Map<Long, List<Call>> spans = new HashMap<>();
        for (Call c : calls) {
            if (c.kind.equals(kind) && c.start >= from && c.start < to) {
                spans.computeIfAbsent(c.threadId, k -> new ArrayList<>()).add(c);
            }
        }
        long n = 0;
        for (Call c : calls) {
            if (!c.kind.equals("rt")) {
                continue;
            }
            List<Call> s = spans.get(c.threadId);
            if (s == null) {
                continue;
            }
            int lo = 0;
            int hi = s.size() - 1;
            while (lo <= hi) {
                int mid = (lo + hi) >>> 1;
                Call m = s.get(mid);
                if (c.start < m.start) {
                    hi = mid - 1;
                } else if (c.start > m.end()) {
                    lo = mid + 1;
                } else {
                    n++;
                    break;
                }
            }
        }
        return n;
    }

    private static double pct(List<Long> sorted, double q) {
        if (sorted.isEmpty()) {
            return 0;
        }
        return sorted.get(Math.min(sorted.size() - 1, Math.max(0, (int) Math.ceil(sorted.size() * q) - 1)));
    }

    private static double max(List<Long> sorted) {
        return sorted.isEmpty() ? 0 : sorted.getLast();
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

    private static String ms(double ns) {
        return ns == 0 ? "" : String.format("%.2f ms", ns / 1e6);
    }
}
