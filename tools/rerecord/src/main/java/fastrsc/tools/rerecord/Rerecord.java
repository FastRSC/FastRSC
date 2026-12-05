package fastrsc.tools.rerecord;

import fastrsc.harness.recording.Meta;
import fastrsc.harness.replay.Boot;
import fastrsc.harness.replay.TargetServer;
import fastrsc.harness.rrec.Rec;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import tools.jackson.databind.node.ObjectNode;

/**
 * Drives a recording's sessions, translated into authentic clients of one version ({@link Translation}), into a
 * reference jar open loop, and has the reference record the run itself ({@code EmbeddedServer.recordTo}):
 * before each recorded tick, the host's seeds, the connections opened, the translated bytes delivered
 * and the client closes, as the recording has them; then the tick. The server's output is read and
 * dropped, but for the session id a client of 115 to 177 logs in with, and for the answer a client waits for before it
 * closes ({@link #readBeforeClose}). Each open waits for the server to queue the accept for its admission
 * ({@link TargetServer#awaitAcceptsQueued}). The run is booted from the recording's confs and overrides, plus any given.
 * Prints one
 * {@code RESULT} line of JSON: the translation's counts, the recording's summary and {@link Check}'s
 * problems.
 *
 * <p>usage: Rerecord [--data-root &lt;dir&gt;] &lt;source.rrec&gt; &lt;reference.jar&gt; &lt;out.rrec&gt; &lt;logDir&gt; &lt;test suffix&gt;
 * &lt;sequence&gt; &lt;client version&gt; [key=value...]
 *
 * <p>The run boots the data root the source's META names, which holds the source jar's {@code plugins.jar}: on another
 * jar the server's own code is that jar's and the plugins stay the source's. {@code --data-root} boots the reference
 * jar's own instead ({@link #dataRoot}), as the bot's ITs extract it from the jar: {@code
 * /tmp/openrsc-server-embedded-<user>/<the first 16 hex digits of the jar's sha256>} for a source whose META root is a
 * plain one, and the {@code -custom-<recipe>} directory beside it (the ITs' {@code EmbeddedServers.customData}: the custom
 * add-ons' tables in {@code core.sqlite}) for a source whose root ends in {@code -custom-<recipe>}, the same suffix. The
 * RSA pair stays the source's: its logins were recorded under the source root's {@code server.pem}, so the root given
 * must hold the same {@code server.pem} and {@code client.pem}, and one that does not is refused.
 */
public final class Rerecord {

    private static final long TICK_TIMEOUT_MS = 60_000;
    private static final long ACCEPT_TIMEOUT_MS = 10_000;

    private Rerecord() {}

    public static void main(String[] args) throws Exception {
        Args parsed = Args.of(args);
        Path rootGiven = parsed.dataRoot();
        String[] a = parsed.rest();
        Path src = Path.of(a[0]);
        Path jar = Path.of(a[1]);
        Path out = Path.of(a[2]);
        Path logDir = Files.createDirectories(Path.of(a[3]));
        String suffix = a[4];
        int sequence = Integer.parseInt(a[5]);
        int version = Integer.parseInt(a[6]);
        Map<String, String> extra = new TreeMap<>();
        for (int i = 7; i < a.length; i++) {
            String[] kv = a[i].split("=", 2);
            extra.put(kv[0], kv[1]);
        }
        System.setProperty("openrsc.record", "true");
        System.setProperty("openrsc.record.digest", "true");

        Meta meta = fastrsc.harness.recording.Recording.scan(src).meta();
        Path dataRoot = dataRoot(Path.of(meta.dataRootPath()), rootGiven);
        Translation t = Translation.of(src, version, Client235.Rsa.load(dataRoot), fastrsc.server.protocol.JagWords.load(dataRoot).good());
        Boot boot = Boot.plan(meta, dataRoot, logDir.resolve("confs"), true, Boot.Place.here());
        if (boot.refusal() != null) {
            throw new IllegalStateException(boot.refusal());
        }
        Map<String, String> overrides = new TreeMap<>(boot.overrides());
        overrides.putAll(extra);

        TargetServer target = TargetServer.load(jar, dataRoot, logDir, "rerecord");
        target.start(boot.conf(), overrides);
        Object handle = handle(target);
        Method recordTo = handle.getClass().getMethod("recordTo", String.class, String.class);
        recordTo.invoke(handle, out.toString(), label(meta, src, suffix, sequence, extra, t).toString());
        target.hostExclusive(true);
        Map<Integer, Socket> sockets = drive(t, target);
        String summary = (String) recordTo.invoke(handle, null, "{\"status\":\"passed\"}");
        for (Socket s : sockets.values()) {
            s.close();
        }
        target.stop();
        target.close();

        ObjectNode result = Meta.JSON.createObjectNode();
        result.put("out", out.getFileName().toString());
        result.put("source", src.toString());
        result.put("ticks", t.ticks.size());
        result.put("conns", t.conns.size() - t.droppedConns());
        result.put("connsDropped", t.droppedConns());
        result.put("translated", t.translatedCount());
        result.put("dropped", t.droppedTotals().values().stream().mapToInt(Integer::intValue).sum());
        result.set("droppedBy", Meta.JSON.valueToTree(t.droppedTotals()));
        result.put("held", t.heldCount());
        result.set("summary", Meta.JSON.readTree(summary));
        result.set("problems", Meta.JSON.valueToTree(Check.run(t, out)));
        result.set("runs", Cases.tally(t, fastrsc.harness.recording.Recording.load(out)));
        System.out.println("RESULT " + result);
    }

    /**
     * A tool's arguments: a leading {@code --data-root <dir>} taken off (null without one), and the rest. Rerecord,
     * {@link Hostile} and {@link Members} take it alike.
     */
    record Args(Path dataRoot, String[] rest) {

        static Args of(String[] args) {
            if (args.length > 1 && args[0].equals("--data-root")) {
                return new Args(Path.of(args[1]), java.util.Arrays.copyOfRange(args, 2, args.length));
            }
            return new Args(null, args);
        }
    }

    /**
     * The data root the run boots: the source's, or {@code given} when there is one. A given root must be a data root
     * (its {@code plugins.jar}) holding the source root's {@code server.pem} and {@code client.pem}, byte for byte, when
     * the source root holds them: the source's logins were recorded under that pair.
     */
    static Path dataRoot(Path source, Path given) throws IOException {
        if (given == null) {
            return source;
        }
        if (!Files.isRegularFile(given.resolve("plugins.jar"))) {
            throw new IllegalArgumentException(given + " is no data root: it has no plugins.jar");
        }
        for (String key : List.of("server.pem", "client.pem")) {
            Path theirs = source.resolve(key);
            if (Files.isRegularFile(theirs) && (!Files.isRegularFile(given.resolve(key)) || Files.mismatch(theirs, given.resolve(key)) != -1)) {
                throw new IllegalArgumentException(given + "'s " + key + " is not the source root's (" + theirs
                        + "): the source's logins were recorded under that pair");
            }
        }
        return given;
    }

    private static Object handle(TargetServer target) throws ReflectiveOperationException {
        Field f = TargetServer.class.getDeclaredField("handle");
        f.setAccessible(true);
        return f.get(target);
    }

    /** The new file's lease label: the source's test with the suffix, and where it came from. */
    private static ObjectNode label(Meta meta, Path src, String suffix, int sequence, Map<String, String> extra, Translation t) {
        ObjectNode label = Meta.JSON.createObjectNode();
        label.put("test", meta.leaseField("test") + suffix);
        label.put("world", meta.leaseField("world"));
        label.put("kind", meta.leaseField("kind"));
        label.put("seed", meta.leaseField("seed"));
        label.put("sequence", sequence);
        label.put("source", src.getFileName().toString());
        label.put("sourceReference", meta.json().path("reference").path("git").asString());
        label.put("client", t.version);
        label.put("overrides", extra.toString());
        label.put("translated", t.translatedCount());
        label.put("dropped", t.droppedTotals().values().stream().mapToInt(Integer::intValue).sum());
        return label;
    }

    /** Writes the login of a client of 115 to 177 into its bytes, under the session id the server sent it. */
    private static void writeSessionLogin(Translation.Conn c, CompletableFuture<Integer> sessionId) {
        int id;
        try {
            id = sessionId.get(TICK_TIMEOUT_MS, TimeUnit.MILLISECONDS);
        } catch (InterruptedException | ExecutionException | TimeoutException e) {
            throw new IllegalStateException("conn " + c.source + " (#" + c.ordinal + "): no session id before its login", e);
        }
        byte[] login = c.sessionLogin.apply(id);
        byte[] placeholder = c.sessionLogin.apply(0);
        if (login.length != placeholder.length) {
            throw new IllegalStateException("conn " + c.source + ": a login of " + login.length + " bytes for " + placeholder.length);
        }
        System.arraycopy(login, 0, c.bytes, (int) c.sessionLoginStart, login.length);
        c.sessionLogin = null;
    }

    /**
     * How much of the server's output a connection must have read before the driver closes it, or 0 for none. When the
     * source's client read output the server wrote after its last input before it closed (the answer to a config
     * request, sent by the pass between ticks that handles it), the close waits for the first byte past what the
     * connection had read when it last wrote: else the pass and the close race, and the answer is recorded or not. A
     * session whose bytes go as recorded also waits past the session id its source's client had read by then, which the
     * server sends first and which is no answer; past it the new jar's output is not the source's byte for byte, nor a
     * translated session's at all.
     */
    static long readBeforeClose(Translation t, Translation.Conn c, long readAtLastWrite) {
        if (c.sourceOutAtPeerClose < 0 || c.sourceOutAtPeerClose <= c.sourceOutSeen) {
            return 0;
        }
        return 1 + Math.max(readAtLastWrite, t.version == Translation.CUSTOM ? Math.min(c.sourceOutSeen, c.sourceSessionId) : 0);
    }

    /**
     * The output a connection must have read before the driver writes the source's piece {@code seen}, when the piece
     * goes out in {@code [from, to)}: the session id, when the source's client had it by then. The server sends it first,
     * at admission, the same width on any jar; without the wait, whether it had gone when the bytes arrived is a race, and
     * the IN record's {@code outSeen} with it. Past the session id the source's output is not the new jar's byte for byte,
     * and a translated session's never is, so nothing else is waited for.
     */
    static long seenBefore(Translation t, Translation.Conn c, Translation.Seen seen, long from, long to) {
        if (t.version != Translation.CUSTOM || seen.start() < from || seen.start() >= to) {
            return 0;
        }
        return Math.min(seen.outSeen(), c.sourceSessionId);
    }

    /** A connection's output, read and dropped: how much has come, and whether the stream ended. */
    static final class Drain {
        private long read;
        private boolean ended;

        synchronized void add(long n) {
            read += n;
            notifyAll();
        }

        synchronized void end() {
            ended = true;
            notifyAll();
        }

        synchronized long read() {
            return read;
        }

        /** Waits until {@code bytes} have come or the stream ended; false when {@code timeoutMs} passes first. */
        synchronized boolean await(long bytes, long timeoutMs) {
            long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(timeoutMs);
            while (read < bytes && !ended) {
                long left = end - System.nanoTime();
                if (left <= 0) {
                    return false;
                }
                try {
                    TimeUnit.NANOSECONDS.timedWait(this, left);
                } catch (InterruptedException ex) {
                    Thread.currentThread().interrupt();
                    return false;
                }
            }
            return true;
        }
    }

    /** Every recorded tick, its inputs before it; returns the sockets still open. */
    static Map<Integer, Socket> drive(Translation t, TargetServer target) throws IOException {
        Map<Integer, Socket> sockets = new HashMap<>();
        Map<Integer, CompletableFuture<Integer>> sessionIds = new HashMap<>();
        Map<Integer, Long> written = new HashMap<>();
        Map<Integer, Drain> drains = new HashMap<>();
        Map<Integer, Long> readAtWrite = new HashMap<>();
        List<Translation.Conn> kept = new ArrayList<>();
        for (Translation.Conn c : t.conns.values()) {
            if (c.kept()) {
                kept.add(c);
            }
        }
        Map<Integer, Integer> nextDelivery = new HashMap<>();
        long last = Rec.NO_TICK;
        for (long k : t.ticks) {
            for (Map.Entry<Long, List<Long>> e : t.seeds.subMap(last, false, k, true).entrySet()) {
                for (long seed : e.getValue()) {
                    target.seed(seed);
                }
            }
            boolean opened = false;
            for (Translation.Conn c : kept) {
                if (c.openDue != Rec.NO_TICK && c.openDue > last && c.openDue <= k) {
                    opened = true;
                    Socket s = new Socket("127.0.0.1", target.port());
                    s.setTcpNoDelay(true);
                    int ordinal = target.awaitAccepted(s.getLocalPort(), ACCEPT_TIMEOUT_MS);
                    if (ordinal != c.ordinal) {
                        throw new IllegalStateException("conn " + c.source + " (#" + c.ordinal + ") accepted as " + ordinal);
                    }
                    sockets.put(c.ordinal, s);
                    written.put(c.ordinal, 0L);
                    CompletableFuture<Integer> sessionId = new CompletableFuture<>();
                    sessionIds.put(c.ordinal, sessionId);
                    boolean readsId = c.sessionLogin != null;
                    Drain drain = new Drain();
                    drains.put(c.ordinal, drain);
                    Thread.ofVirtual().start(() -> {
                        try {
                            InputStream in = s.getInputStream();
                            if (readsId) {
                                byte[] id = in.readNBytes(4);
                                drain.add(id.length);
                                if (id.length == 4) {
                                    sessionId.complete(ByteBuffer.wrap(id).getInt());
                                }
                            }
                            byte[] buf = new byte[8192];
                            for (int n; (n = in.read(buf)) >= 0; ) {
                                drain.add(n);
                            }
                        } catch (IOException e) {
                            // closed
                        } finally {
                            sessionId.completeExceptionally(new IOException("closed before a session id"));
                            drain.end();
                        }
                    });
                }
            }
            if (opened) {
                target.awaitAcceptsQueued(ACCEPT_TIMEOUT_MS);
            }
            for (Translation.Conn c : kept) {
                Socket s = sockets.get(c.ordinal);
                int i = nextDelivery.getOrDefault(c.ordinal, 0);
                long to = -1;
                while (i < c.deliveries.size() && c.deliveries.get(i).tick() <= k) {
                    to = Math.max(to, c.deliveries.get(i).offset());
                    i++;
                }
                nextDelivery.put(c.ordinal, i);
                long from = written.getOrDefault(c.ordinal, 0L);
                if (s == null || s.isClosed() || to <= from) {
                    continue;
                }
                if (c.sessionLogin != null && to > c.sessionLoginStart) {
                    writeSessionLogin(c, sessionIds.get(c.ordinal));
                }
                Drain drain = drains.get(c.ordinal);
                try {
                    long pending = from;
                    for (Translation.Seen seen : c.sourceSeen) {
                        long barrier = seenBefore(t, c, seen, from, to);
                        if (barrier > drain.read()) {
                            s.getOutputStream().write(c.bytes, (int) pending, (int) (seen.start() - pending));
                            s.getOutputStream().flush();
                            pending = seen.start();
                            if (!drain.await(barrier, ACCEPT_TIMEOUT_MS)) {
                                System.err.println("WARN conn " + c.source + " (#" + c.ordinal + "): " + drain.read() + " B read in "
                                        + ACCEPT_TIMEOUT_MS + " ms, not the " + barrier + " its client had read when it wrote at " + seen.start());
                            }
                        }
                    }
                    readAtWrite.put(c.ordinal, drain.read());
                    s.getOutputStream().write(c.bytes, (int) pending, (int) (to - pending));
                    s.getOutputStream().flush();
                    written.put(c.ordinal, to);
                    target.wroteOn(s.getLocalPort(), to);
                } catch (IOException e) {
                    // the server closed it first
                    s.close();
                    target.closedOn(s.getLocalPort());
                }
            }
            for (Translation.Conn c : kept) {
                Socket s = sockets.get(c.ordinal);
                if (c.closeDue != Rec.NO_TICK && c.closeDue > last && c.closeDue <= k && s != null && !s.isClosed()) {
                    long answer = readBeforeClose(t, c, readAtWrite.getOrDefault(c.ordinal, 0L));
                    // Answered before it joined, a connection also waits for the server's own close: the server
                    // closes one it answers without letting it in, after the config answer (ActionSender.java:788-789)
                    // and a refused login or registration (LoginPacketHandler.java:202-203, 282-285, 369-372, 397-400,
                    // 437-440, 546-547 at 273e630b6), as a task right behind the answer's, which a close made as soon
                    // as the answer came raced.
                    if (answer > 0 && !drains.get(c.ordinal).await(answer, ACCEPT_TIMEOUT_MS)) {
                        System.err.println("WARN conn " + c.source + " (#" + c.ordinal + "): no answer from the server in "
                                + ACCEPT_TIMEOUT_MS + " ms before its client's close; closing");
                    } else if (answer > 0 && c.joinTick == Rec.NO_TICK
                            && !drains.get(c.ordinal).await(Long.MAX_VALUE, ACCEPT_TIMEOUT_MS)) {
                        System.err.println("WARN conn " + c.source + " (#" + c.ordinal + "): answered before a login, but not closed by"
                                + " the server in " + ACCEPT_TIMEOUT_MS + " ms; closing");
                    }
                    s.close();
                    target.closedOn(s.getLocalPort());
                }
            }
            if (!target.tickOnce(TICK_TIMEOUT_MS)) {
                throw new IllegalStateException("tick " + k + " did not run");
            }
            last = k;
        }
        return sockets;
    }
}
