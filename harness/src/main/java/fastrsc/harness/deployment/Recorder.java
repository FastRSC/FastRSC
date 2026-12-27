package fastrsc.harness.deployment;

import fastrsc.harness.recording.Meta;
import fastrsc.harness.replay.Boot;
import fastrsc.harness.replay.DataRoots;
import fastrsc.harness.replay.DeploymentTarget;
import fastrsc.harness.replay.TargetServer;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Layout;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.Rec.FenceKind;
import fastrsc.harness.rrec.RecordCodec;
import fastrsc.harness.rrec.RrecWriter;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * Records a deployment's worlds stepped in lockstep from the host's side (record/replay §10.11): the host is every
 * client, so it knows what it wrote and when, and each world tells it the bytes it had handed its connections as each
 * tick started and ended ({@code fences}). What it writes is what a replay reads: per world an ordinary recording (META
 * that boots the world, INIT, inputs with their DELIVER ticks, outputs with their fences, digests, BUS, SAVED) and the
 * manifest beside them.
 *
 * <p>Between steps the host connects, writes, reads and closes through {@link Conn}; {@link #step} runs one tick of
 * every world as {@link Manifest#ORDER} says, then reads each connection's output of the tick.
 */
public final class Recorder implements AutoCloseable {

    /** One world to boot: its conf under the data root and its overrides, {@code boot_seed} and {@code clock_origin} among them. */
    public record WorldSpec(int number, String name, String realm, String conf, Map<String, String> overrides, int storeLanes) {}

    private static final long TICK_TIMEOUT_MS = 30_000;
    private static final long READ_TIMEOUT_MS = 10_000;

    private final DeploymentTarget deployment;
    private final Path dataRoot;
    private final Path outDir;
    private final String bus;
    private final List<String> realms;
    private final String label;
    private final List<WorldState> worlds = new ArrayList<>();
    private long tick;
    private long lastTick = Rec.NO_TICK;

    private final class WorldState {
        final WorldSpec spec;
        final TargetServer target;
        final RrecWriter writer;
        final TreeMap<Integer, Conn> conns = new TreeMap<>();
        RecordCodec.ServerDigest last;

        WorldState(WorldSpec spec, TargetServer target, RrecWriter writer) {
            this.spec = spec;
            this.target = target;
            this.writer = writer;
        }

        void emit(Rec r) throws IOException {
            writer.write(r);
        }

        DigestFrame digestFrame() {
            RecordCodec.ServerDigest d = RecordCodec.parseServerDigest(target.digest());
            long[] hashes = d.hashes();
            int mask = 0;
            List<Long> changed = new ArrayList<>();
            for (int c = 0; c < hashes.length; c++) {
                if (last == null || last.hashes()[c] != hashes[c]) {
                    mask |= 1 << c;
                    changed.add(hashes[c]);
                }
            }
            last = d;
            return new DigestFrame(d.tick(), d.nowMs(), mask, changed.stream().mapToLong(Long::longValue).toArray(),
                new DigestFrame.Rows(d.rng()));
        }
    }

    private Recorder(DeploymentTarget deployment, Path dataRoot, Path outDir, String bus, List<String> realms, String label) {
        this.deployment = deployment;
        this.dataRoot = dataRoot;
        this.outDir = outDir;
        this.bus = bus;
        this.realms = List.copyOf(realms);
        this.label = label;
    }

    /**
     * Boots the worlds on the database at {@code databaseUrl}, which must be empty, and opens a recording of each in
     * {@code outDir}.
     */
    public static Recorder start(Path jar, Path dataRoot, Path logDir, String databaseUrl, String databaseUser, String bus,
            List<String> realms, List<WorldSpec> specs, Path outDir, String label) throws IOException {
        Files.createDirectories(outDir);
        DeploymentTarget d = DeploymentTarget.load(jar, dataRoot, Files.createDirectories(logDir), "record-" + label);
        Recorder r = new Recorder(d, dataRoot, outDir, bus, realms, label);
        try {
            d.start(spec(databaseUrl, databaseUser, bus, realms, specs));
            String jarSha = DataRoots.sha256(jar);
            String rootSha = DataRoots.digest(dataRoot);
            for (WorldSpec s : specs.stream().sorted((a, b) -> Integer.compare(a.number(), b.number())).toList()) {
                WorldState w = r.new WorldState(s, d.world(s.number()),
                        new RrecWriter(outDir.resolve(file(s.number())), 0, RrecWriter.Options.recording()));
                r.worlds.add(w);
                w.emit(new Rec.Meta(meta(s, jar, jarSha, dataRoot, rootSha, label)));
                w.target.initDigest();
                w.emit(new Rec.Init(w.digestFrame()));
            }
        } catch (IOException | RuntimeException e) {
            r.close();
            throw e;
        }
        return r;
    }

    static String file(int world) {
        return "world" + world + ".rrec";
    }

    /** The deployment contract's spec for these worlds, every override as given plus the contract's own two. */
    static Map<String, String> spec(String url, String user, String bus, List<String> realms, List<WorldSpec> specs) {
        Map<String, String> spec = new LinkedHashMap<>();
        spec.put("database.url", url);
        spec.put("database.user", user);
        spec.put("database.pool", "8");
        spec.put("bus", bus);
        spec.put("realms", String.join(",", realms));
        spec.put("worlds", String.join(",", specs.stream().map(s -> Integer.toString(s.number())).toList()));
        for (WorldSpec s : specs) {
            String at = "world." + s.number() + ".";
            spec.put(at + "name", s.name());
            spec.put(at + "realm", s.realm());
            spec.put(at + "conf", s.conf());
            spec.put(at + "store_lanes", Integer.toString(s.storeLanes()));
            booted(s.overrides()).forEach((k, v) -> spec.put(at + "override." + k, v));
        }
        return spec;
    }

    /** The overrides a world of the deployment boots with: the contract turns the test capability and lockstep on. */
    static Map<String, String> booted(Map<String, String> overrides) {
        Map<String, String> o = new TreeMap<>(overrides);
        o.put("test_capability", "true");
        o.put("lockstep", "true");
        o.put("server_port", "0");
        return o;
    }

    /** META (record/replay §10.5) as a replay boots the world from it: its confs' texts, its overrides, its seeds. */
    private static String meta(WorldSpec s, Path jar, String jarSha, Path dataRoot, String rootSha, String label) throws IOException {
        ObjectNode m = Meta.JSON.createObjectNode();
        m.put("format", Layout.FORMAT_VERSION);
        ObjectNode rec = m.putObject("recorder");
        rec.put("chunkTicks", 1000);
        rec.put("chunkBytes", 8 << 20);
        rec.put("digestVersion", 2);
        ObjectNode ref = m.putObject("reference");
        ref.put("git", "fastrsc-deployment");
        ref.put("jar", jar.toAbsolutePath().toString());
        ref.put("jarSha256", jarSha);
        ObjectNode root = m.putObject("dataRoot");
        root.put("path", dataRoot.toAbsolutePath().toString());
        root.put("sha256", rootSha);
        Map<String, String> overrides = booted(s.overrides());
        List<String> shas = new ArrayList<>();
        ArrayNode confs = m.putArray("confs");
        for (String name : List.of("connections.conf", s.conf())) {
            Path p = dataRoot.resolve(name);
            byte[] text = Files.readAllBytes(p);
            String sha = DataRoots.sha256Hex(text);
            shas.add(sha);
            ObjectNode c = confs.addObject();
            c.put("name", name);
            c.put("path", p.toAbsolutePath().toString());
            c.put("sha256", sha);
            c.put("text", new String(text, StandardCharsets.UTF_8));
        }
        ObjectNode conf = m.putObject("conf");
        conf.put("base", s.conf());
        conf.put("sha256", shas.get(1));
        ObjectNode o = m.putObject("overrides");
        overrides.forEach(o::put);
        m.put("confsSha256", Boot.confsSha256(shas, overrides));
        m.put("serverName", overrides.getOrDefault("server_name", s.name()));
        m.put("bootSeed", Long.parseLong(overrides.get("boot_seed")));
        m.put("clockOrigin", Long.parseLong(overrides.get("clock_origin")));
        m.put("lockstep", true);
        Boot.Place here = Boot.Place.here();
        m.put("zone", here.zone());
        m.put("locale", here.locale());
        ObjectNode jdk = m.putObject("jdk");
        jdk.put("version", System.getProperty("java.version"));
        jdk.put("vendor", System.getProperty("java.vendor"));
        ObjectNode lease = m.putObject("lease");
        lease.put("test", label);
        lease.put("world", s.name());
        lease.put("kind", "deployment");
        ObjectNode dep = lease.putObject("deployment");
        dep.put("manifest", Manifest.FILE);
        dep.put("world", s.number());
        return Meta.JSON.writeValueAsString(m);
    }

    /** The tick the next {@link #step} runs. */
    public long tick() {
        return tick;
    }

    /** A new connection to world {@code number}, between steps; it is accepted before this returns. */
    public Conn connect(int number) throws IOException {
        WorldState w = world(number);
        Socket s = new Socket("127.0.0.1", w.target.port());
        s.setTcpNoDelay(true);
        int ordinal = w.target.awaitAccepted(s.getLocalPort(), READ_TIMEOUT_MS);
        if (ordinal < 0) {
            s.close();
            throw new IOException("world " + number + " did not accept the connection from port " + s.getLocalPort());
        }
        Conn c = new Conn(w, ordinal, s.getLocalPort(), socketIo(s));
        w.conns.put(ordinal, c);
        w.emit(new Rec.ConnOpen(ordinal, s.getLocalPort(), tick, false));
        return c;
    }

    /**
     * A link to world {@code number} as the hosted engine's (docs/hosted-engine.md), which the world carries in memory:
     * what is written on it reaches the world at the next {@link #step}, as a socket's bytes do.
     */
    public Conn engine(int number) throws IOException {
        WorldState w = world(number);
        int ordinal = w.target.engineOpen();
        TargetServer t = w.target;
        Conn c = new Conn(w, ordinal, Rec.ConnOpen.ENGINE, new Io() {
            private byte[] got = new byte[0];
            private int at;

            public void write(byte[] b) {
                t.engineWrite(ordinal, b);
            }

            public int read(byte[] buf, int max, int waitMs) {
                if (at == got.length) {
                    byte[] more = t.engineRead(ordinal);
                    if (more == null) {
                        return -1;
                    }
                    got = more;
                    at = 0;
                }
                int n = Math.min(max, got.length - at);
                System.arraycopy(got, at, buf, 0, n);
                at += n;
                return n;
            }

            public void close() {
                t.engineClose(ordinal);
            }
        });
        w.conns.put(ordinal, c);
        w.emit(new Rec.ConnOpen(ordinal, Rec.ConnOpen.ENGINE, tick, false));
        return c;
    }

    /**
     * A launcher link to world {@code number}'s JVM, which the world carries in memory (bot-transport §6.5): what is
     * written on it, preamble and HELLO first, reaches the world at the next {@link #step}, as a socket's bytes do.
     */
    public Conn link(int number) throws IOException {
        WorldState w = world(number);
        int ordinal = w.target.linkOpen();
        TargetServer t = w.target;
        Conn c = new Conn(w, ordinal, Rec.ConnOpen.LINK, new Io() {
            private byte[] got = new byte[0];
            private int at;

            public void write(byte[] b) {
                t.linkWrite(ordinal, b);
            }

            public int read(byte[] buf, int max, int waitMs) {
                if (at == got.length) {
                    byte[] more = t.linkRead(ordinal);
                    if (more == null) {
                        return -1;
                    }
                    got = more;
                    at = 0;
                }
                int n = Math.min(max, got.length - at);
                System.arraycopy(got, at, buf, 0, n);
                at += n;
                return n;
            }

            public void close() {
                t.linkClose(ordinal);
            }
        });
        w.conns.put(ordinal, c);
        w.emit(new Rec.ConnOpen(ordinal, Rec.ConnOpen.LINK, tick, false));
        return c;
    }

    /**
     * A host call {@code linkToken(username, token)}: {@code token} kept as a launcher's session token of
     * {@code username}'s user, recorded for the replay to make again.
     */
    public void linkToken(int number, String username, String token) throws IOException {
        WorldState w = world(number);
        if (!w.target.linkToken(username, token)) {
            throw new IOException("world " + number + " has no account " + username);
        }
        w.emit(new Rec.Host("linkToken", List.of(username, token), tick, false, Thread.currentThread().getName()));
    }

    /**
     * A host call {@code hostedToken(username, token)}: {@code token} kept as a hosted bot's token for {@code username}'s
     * character on world {@code number}, recorded for the replay to make again.
     */
    public void hostedToken(int number, String username, String token) throws IOException {
        WorldState w = world(number);
        if (!w.target.hostedToken(username, token)) {
            throw new IOException("world " + number + " has no account " + username);
        }
        w.emit(new Rec.Host("hostedToken", List.of(username, token), tick, false, Thread.currentThread().getName()));
    }

    /** A conn's bytes to and from the world. */
    private interface Io {
        void write(byte[] b) throws IOException;

        /** Up to {@code max} bytes into {@code buf} within {@code waitMs}: 0 for none yet, -1 at the end. */
        int read(byte[] buf, int max, int waitMs) throws IOException;

        void close() throws IOException;
    }

    private static Io socketIo(Socket s) throws IOException {
        InputStream in = s.getInputStream();
        OutputStream out = s.getOutputStream();
        return new Io() {
            public void write(byte[] b) throws IOException {
                out.write(b);
                out.flush();
            }

            public int read(byte[] buf, int max, int waitMs) throws IOException {
                s.setSoTimeout(Math.max(1, waitMs));
                try {
                    return in.read(buf, 0, max);
                } catch (SocketTimeoutException e) {
                    return 0;
                }
            }

            public void close() throws IOException {
                s.close();
            }
        };
    }

    private WorldState world(int number) {
        for (WorldState w : worlds) {
            if (w.spec.number() == number) {
                return w;
            }
        }
        throw new IllegalArgumentException("no world " + number);
    }

    /** One tick of every world, the bus between them, then every connection's output of the tick, as recorded. */
    public void step() throws IOException {
        long k = tick;
        for (WorldState w : worlds) {
            for (Conn c : w.conns.values()) {
                if (c.written > c.delivered) {
                    w.emit(new Rec.Deliver(c.ordinal, k, c.written));
                    if (c.memory()) {
                        c.io.write(c.pending.toByteArray());
                        c.pending.reset();
                    } else {
                        w.target.wroteOn(c.clientPort, c.written);
                    }
                    c.delivered = c.written;
                }
            }
            for (Conn c : w.conns.values()) {
                if (c.clientClosed && !c.closeNoted) {
                    w.emit(new Rec.ClientClose(c.ordinal, k));
                    if (c.memory()) {
                        c.io.close();
                    } else {
                        w.target.closedOn(c.clientPort);
                    }
                    c.closeNoted = true;
                }
            }
        }
        for (WorldState w : worlds) {
            if (!w.target.tickOnce(TICK_TIMEOUT_MS)) {
                throw new IOException("world " + w.spec.number() + " did not run tick " + k + " within " + TICK_TIMEOUT_MS + " ms");
            }
        }
        List<byte[]> posted = deployment.exchange();
        for (int i = 0; i < worlds.size(); i++) {
            WorldState w = worlds.get(i);
            w.emit(new Rec.TickStart(k));
            if (posted.get(i).length > 1 || posted.get(i)[0] != 0) {
                w.emit(new Rec.Bus(k, posted.get(i)));
            }
            for (Conn c : w.conns.values()) {
                if (c.clientClosed || c.serverClosed) {
                    continue;
                }
                long[] f = c.clientPort == Rec.ConnOpen.LINK ? w.target.linkFences(c.ordinal)
                        : c.memory() ? w.target.engineFences(c.ordinal) : w.target.fences(c.clientPort);
                long pre = Math.max(0, f[0]);
                long end = Math.max(0, f[1]);
                c.readTo(end, READ_TIMEOUT_MS);
                long have = c.received.size();
                long preEnd = Math.max(c.emitted, Math.min(pre, have));
                long endAt = Math.max(preEnd, Math.min(end, have));
                c.emitTo(preEnd);
                if (preEnd > c.lastFence) {
                    w.emit(new Rec.OutFence(c.ordinal, k, FenceKind.PRE, preEnd));
                    c.lastFence = preEnd;
                }
                c.emitTo(endAt);
                if (endAt > c.lastFence) {
                    w.emit(new Rec.OutFence(c.ordinal, k, FenceKind.END, endAt));
                    c.lastFence = endAt;
                }
                if (f[2] != 0) {
                    c.readToEnd(READ_TIMEOUT_MS);
                    c.emitTo(c.received.size());
                    w.emit(new Rec.ServerClose(c.ordinal, c.received.size(), k, false));
                    c.serverClosed = true;
                }
            }
            w.emit(new Rec.TickEnd(w.digestFrame()));
        }
        lastTick = k;
        tick = k + 1;
    }

    /** Runs {@code n} steps. */
    public void steps(int n) throws IOException {
        for (int i = 0; i < n; i++) {
            step();
        }
    }

    /**
     * Ends the recording as {@code recordTo(null)} ends a lease: each world's saved characters in number order (everyone
     * online saved first), its END, then the deployment's rows and the manifest. The worlds keep running until close.
     */
    public Manifest finish() throws IOException {
        List<Manifest.World> files = new ArrayList<>();
        for (WorldState w : worlds) {
            for (Conn c : w.conns.values()) {
                c.emitTo(c.received.size());
            }
            for (Rec.Saved s : RecordCodec.parseSaved(w.target.saved())) {
                w.emit(s);
            }
            w.writer.finish("finished", lastTick, "{\"status\":\"passed\"}");
            files.add(new Manifest.World(w.spec.number(), w.spec.name(), w.spec.realm(), file(w.spec.number()), w.spec.storeLanes()));
        }
        Manifest m = new Manifest(bus, realms, files, lastTick == Rec.NO_TICK ? 0 : lastTick + 1, Manifest.rows(deployment.rows()), label);
        m.write(outDir);
        return m;
    }

    @Override
    public void close() {
        for (WorldState w : worlds) {
            for (Conn c : w.conns.values()) {
                if (c.memory()) {
                    continue;
                }
                try {
                    c.io.close();
                } catch (IOException ignored) {
                    // closing anyway
                }
            }
            try {
                w.writer.close();
            } catch (IOException ignored) {
                // a finished writer is closed already
            }
        }
        deployment.close();
    }

    /** One client connection the host drives between steps. */
    public final class Conn {
        private final WorldState world;
        private final int ordinal;
        private final int clientPort;
        private final Io io;
        private final ByteArrayOutputStream pending = new ByteArrayOutputStream();
        private final ByteArrayOutputStream received = new ByteArrayOutputStream();
        private long emitted;
        private long lastFence;
        private long written;
        private long delivered;
        private boolean eof;
        private boolean clientClosed;
        private boolean closeNoted;
        private boolean serverClosed;

        private Conn(WorldState world, int ordinal, int clientPort, Io io) {
            this.world = world;
            this.ordinal = ordinal;
            this.clientPort = clientPort;
            this.io = io;
        }

        /** Whether this is a link in memory, a hosted engine's or a launcher's: written at the next step, read as the world writes. */
        boolean memory() {
            return clientPort == Rec.ConnOpen.ENGINE || clientPort == Rec.ConnOpen.LINK;
        }

        public int world() {
            return world.spec.number();
        }

        public int ordinal() {
            return ordinal;
        }

        /** Writes {@code bytes} now; they are delivered before the next tick. */
        public void write(byte[] bytes) throws IOException {
            if (clientClosed) {
                throw new IllegalStateException("conn #" + ordinal + " of world " + world() + " is closed");
            }
            world.emit(new Rec.In(ordinal, received.size(), bytes.clone()));
            if (memory()) {
                pending.writeBytes(bytes);
            } else {
                io.write(bytes);
            }
            written += bytes.length;
        }

        /** Everything the server sent so far. */
        public byte[] received() {
            return received.toByteArray();
        }

        /** Reads until {@code n} bytes in all have come, between steps; false when the connection ended or time ran out first. */
        public boolean await(long n, Duration within) throws IOException {
            readTo(n, within.toMillis());
            return received.size() >= n;
        }

        /** Whether the server closed the connection, as the last step saw. */
        public boolean serverClosed() {
            return serverClosed;
        }

        /** Closes the client's end now; the server is told before the next tick. */
        public void close() throws IOException {
            if (!clientClosed) {
                emitTo(received.size());
                clientClosed = true;
                if (!memory()) {
                    io.close();
                }
            }
        }

        private void readTo(long n, long timeoutMs) throws IOException {
            long deadline = System.nanoTime() + timeoutMs * 1_000_000;
            byte[] buf = new byte[1 << 20];
            while (received.size() < n && !eof) {
                long left = (deadline - System.nanoTime()) / 1_000_000;
                if (left <= 0) {
                    throw new IOException("conn #" + ordinal + " of world " + world() + ": " + received.size() + " of " + n
                            + " bytes within " + timeoutMs + " ms");
                }
                int r = io.read(buf, memory() ? buf.length : (int) Math.min(buf.length, n - received.size()), (int) Math.max(1, left));
                if (r < 0) {
                    eof = true;
                } else if (r > 0) {
                    received.write(buf, 0, r);
                } else if (memory()) {
                    // What the world wrote is all there: there is nothing to wait for.
                    throw new IOException("conn #" + ordinal + " of world " + world() + ": " + received.size() + " of " + n + " bytes");
                }
            }
        }

        private void readToEnd(long timeoutMs) throws IOException {
            long deadline = System.nanoTime() + timeoutMs * 1_000_000;
            byte[] buf = new byte[1 << 20];
            while (!eof) {
                long left = (deadline - System.nanoTime()) / 1_000_000;
                if (left <= 0) {
                    throw new IOException("conn #" + ordinal + " of world " + world() + ": the server asked to close it, but it"
                            + " was still open after " + timeoutMs + " ms");
                }
                try {
                    int r = io.read(buf, buf.length, (int) Math.max(1, left));
                    if (r < 0) {
                        eof = true;
                    } else {
                        received.write(buf, 0, r);
                    }
                } catch (IOException e) {
                    eof = true;
                }
            }
        }

        private void emitTo(long to) throws IOException {
            if (to > emitted) {
                byte[] all = received.toByteArray();
                byte[] part = java.util.Arrays.copyOfRange(all, (int) emitted, (int) to);
                world.emit(new Rec.Out(ordinal, part));
                emitted = to;
            }
        }
    }
}
