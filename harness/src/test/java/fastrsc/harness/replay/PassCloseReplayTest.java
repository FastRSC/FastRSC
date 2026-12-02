package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.harness.Leases;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RecordCodec;
import fastrsc.harness.rrec.RrecWriter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.jar.Attributes;
import java.util.jar.JarEntry;
import java.util.jar.JarOutputStream;
import java.util.jar.Manifest;
import javax.tools.ToolProvider;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A client that reads its login answer and closes, all between two ticks (record/replay §10.7): the server answers a
 * login only in the pass right before a tick, inside {@code tickOnce}, so the replay closes the client after that tick
 * rather than before it. The target is a stub server on a real socket: it writes a 4-byte session ID when it accepts a
 * connection, and the answer {@code 04} to each connection that wrote something and is still open when a tick runs.
 */
class PassCloseReplayTest {

    private static final long[] HASHES = new long[16];
    private static final byte[] SESSION_ID = {0x0f, 0x04, (byte) 0x9a, 0x08};
    private static final byte[] LOGIN = Leases.inFrame(0, 1, 2, 3, 4);
    private static final byte[] ANSWER = {0x04};
    private static final int TICKS = 3;

    static {
        for (int i = 0; i < 16; i++) {
            HASHES[i] = 1000 + i;
        }
    }

    @TempDir
    Path dir;

    /**
     * Ticks 1 to 3; the connection opens during tick 1 and is let in, answered and closed before tick 2. With
     * {@code answered}, the answer went out before the server saw the close.
     */
    private Path recording(String name, boolean answered) throws IOException {
        Path file = dir.resolve(name);
        RrecWriter w = new RrecWriter(file, 0, RrecWriter.Options.recording());
        w.write(new Rec.Meta(Leases.META));
        w.write(new Rec.Init(new DigestFrame(0, 0, 0xFFFF, HASHES, DigestFrame.Rows.NONE)));
        for (long k = 1; k <= TICKS; k++) {
            w.write(new Rec.TickStart(k));
            if (k == 1) {
                w.write(new Rec.ConnOpen(0, 40_000, 1, true));
            }
            if (k == 2) {
                w.write(new Rec.Deliver(0, 2, LOGIN.length));
                w.write(new Rec.ClientClose(0, 2));
            }
            w.write(new Rec.TickEnd(new DigestFrame(k, 640 * k, 0, new long[0], DigestFrame.Rows.NONE)));
            if (k == 1) {
                w.write(new Rec.Admit(0, 2));
                w.write(new Rec.SessionId(0, 7, SESSION_ID.length));
                w.write(new Rec.Out(0, SESSION_ID));
                w.write(new Rec.In(0, SESSION_ID.length, LOGIN));
                if (answered) {
                    w.write(new Rec.Out(0, ANSWER));
                }
                w.write(new Rec.PeerClose(0, 2, false));
                w.write(new Rec.Login(0, "bot", 10010, 4, null));
            }
        }
        w.finish("lease-end", TICKS, "{\"status\":\"passed\"}");
        return file;
    }

    /**
     * Ticks 1 to 3; the connection opens before tick 2, is sent its session id, and its client writes its login and
     * closes before the pass that would answer it; the recorder fences the closed connection in tick 2.
     */
    private Path closedBeforeThePass(String name) throws IOException {
        Path file = dir.resolve(name);
        RrecWriter w = new RrecWriter(file, 0, RrecWriter.Options.recording());
        w.write(new Rec.Meta(Leases.META));
        w.write(new Rec.Init(new DigestFrame(0, 0, 0xFFFF, HASHES, DigestFrame.Rows.NONE)));
        for (long k = 1; k <= TICKS; k++) {
            if (k == 2) {
                w.write(new Rec.ConnOpen(0, 40_000, 2, false));
                w.write(new Rec.Admit(0, 2));
                w.write(new Rec.SessionId(0, 7, SESSION_ID.length));
                w.write(new Rec.Out(0, SESSION_ID));
                w.write(new Rec.In(0, SESSION_ID.length, LOGIN));
                w.write(new Rec.PeerClose(0, 2, false));
                w.write(new Rec.Login(0, "bot", 10010, 4, null));
            }
            w.write(new Rec.TickStart(k));
            if (k == 2) {
                w.write(new Rec.Deliver(0, 2, LOGIN.length));
                w.write(new Rec.ClientClose(0, 2));
                w.write(new Rec.OutFence(0, 2, Rec.FenceKind.PRE, SESSION_ID.length));
            }
            w.write(new Rec.TickEnd(new DigestFrame(k, 640 * k, 0, new long[0], DigestFrame.Rows.NONE)));
        }
        w.finish("lease-end", TICKS, "{\"status\":\"passed\"}");
        return file;
    }

    private Path dataRoot() throws IOException {
        Path root = Files.createDirectories(dir.resolve("root"));
        for (long k = 0; k <= TICKS; k++) {
            Files.write(root.resolve("digest-" + k + ".bin"),
                    RecordCodec.encodeServerDigest(new RecordCodec.ServerDigest(2, k, 640 * k, HASHES, List.of())));
        }
        return root;
    }

    private Path stubJar() throws IOException {
        Path src = Files.createDirectories(dir.resolve("src/stub")).resolve("Contract.java");
        Files.writeString(src, """
                package stub;

                import java.io.InputStream;
                import java.net.InetAddress;
                import java.net.ServerSocket;
                import java.net.Socket;
                import java.nio.file.Files;
                import java.nio.file.Path;
                import java.util.List;
                import java.util.Map;
                import java.util.concurrent.ConcurrentHashMap;
                import java.util.concurrent.CopyOnWriteArrayList;

                public class Contract {
                    private static Path root;

                    static final class Conn {
                        final Socket socket;
                        final int ordinal;
                        volatile long read;
                        volatile boolean eof;
                        boolean answered;

                        Conn(Socket socket, int ordinal) {
                            this.socket = socket;
                            this.ordinal = ordinal;
                        }
                    }

                    private final ServerSocket server;
                    private final List<Conn> accepted = new CopyOnWriteArrayList<>();
                    private final Map<Integer, Conn> byPort = new ConcurrentHashMap<>();
                    private final Map<Integer, Long> written = new ConcurrentHashMap<>();
                    private int ticks;

                    public static void init(String dataRoot, String logDir) {
                        root = Path.of(dataRoot);
                    }

                    public static Contract start(String conf, Map<String, String> overrides) throws Exception {
                        return new Contract();
                    }

                    private Contract() throws Exception {
                        server = new ServerSocket(0, 50, InetAddress.getLoopbackAddress());
                        Thread t = new Thread(this::accept, "stub-accept");
                        t.setDaemon(true);
                        t.start();
                    }

                    private void accept() {
                        try {
                            while (true) {
                                Socket s = server.accept();
                                Conn c = new Conn(s, accepted.size());
                                s.getOutputStream().write(new byte[] {0x0f, 0x04, (byte) 0x9a, 0x08});
                                s.getOutputStream().flush();
                                accepted.add(c);
                                byPort.put(s.getPort(), c);
                                Thread r = new Thread(() -> read(c), "stub-read-" + c.ordinal);
                                r.setDaemon(true);
                                r.start();
                            }
                        } catch (Exception e) {
                            // closed by stop()
                        }
                    }

                    private void read(Conn c) {
                        try (InputStream in = c.socket.getInputStream()) {
                            byte[] buf = new byte[256];
                            int n;
                            while ((n = in.read(buf)) >= 0) {
                                c.read += n;
                            }
                        } catch (Exception e) {
                            // the socket went
                        }
                        c.eof = true;
                    }

                    public int port() { return server.getLocalPort(); }
                    public void hostExclusive(boolean on) {}

                    public int awaitAccepted(int clientPort, long timeoutMs) throws Exception {
                        long end = System.currentTimeMillis() + timeoutMs;
                        while (System.currentTimeMillis() < end) {
                            Conn c = byPort.get(clientPort);
                            if (c != null) {
                                return c.ordinal;
                            }
                            Thread.sleep(1);
                        }
                        return -1;
                    }

                    public void wroteOn(int clientPort, long totalBytes) { written.merge(clientPort, totalBytes, Math::max); }
                    public void closedOn(int clientPort) {}

                    /** The pass before the tick: every connection whose bytes are all read and that is still open gets its answer. */
                    public boolean tickOnce(long timeoutMs) throws Exception {
                        long end = System.currentTimeMillis() + timeoutMs;
                        for (Map.Entry<Integer, Long> e : written.entrySet()) {
                            Conn c = byPort.get(e.getKey());
                            while (c != null && !c.eof && c.read < e.getValue() && System.currentTimeMillis() < end) {
                                Thread.sleep(1);
                            }
                        }
                        for (Conn c : accepted) {
                            if (c.read > 0 && !c.answered && !c.eof) {
                                c.answered = true;
                                try {
                                    c.socket.getOutputStream().write(4);
                                    c.socket.getOutputStream().flush();
                                } catch (Exception gone) {
                                    // the client closed first
                                }
                            }
                        }
                        ticks++;
                        return true;
                    }

                    public void initDigest() {}
                    public byte[] digest() throws Exception { return Files.readAllBytes(root.resolve("digest-" + ticks + ".bin")); }
                    public String dump() { return "{}"; }
                    public void seed(long seed) {}

                    public void stop() throws Exception {
                        server.close();
                        for (Conn c : accepted) {
                            c.socket.close();
                        }
                    }
                }
                """);
        Path classes = Files.createDirectories(dir.resolve("classes"));
        assertEquals(0, ToolProvider.getSystemJavaCompiler().run(null, null, null, "-d", classes.toString(), src.toString()), "javac");
        Manifest m = new Manifest();
        m.getMainAttributes().put(Attributes.Name.MANIFEST_VERSION, "1.0");
        m.getMainAttributes().putValue(TargetServer.CONTRACT_ATTRIBUTE, "stub.Contract");
        Path jar = dir.resolve("pass.jar");
        try (JarOutputStream out = new JarOutputStream(Files.newOutputStream(jar), m)) {
            try (var classFiles = Files.list(classes.resolve("stub"))) {
                for (Path c : classFiles.toList()) {
                    out.putNextEntry(new JarEntry("stub/" + c.getFileName()));
                    out.write(Files.readAllBytes(c));
                    out.closeEntry();
                }
            }
        }
        return jar;
    }

    private Verifier.FileResult verify(Path file) throws IOException {
        ReplayDriver.Options d = ReplayDriver.Options.defaults();
        ReplayDriver.Options options = new ReplayDriver.Options(d.tickTimeoutMs(), 500, d.acceptTimeoutMs(), d.quietMs(), d.normalisers());
        Verifier.Config config = new Verifier.Config(stubJar(), List.of(dataRoot()), null, dir.resolve("logs"), null, false, false,
                options, Map.of(), false);
        try (Verifier v = new Verifier(config)) {
            return v.verify(file);
        }
    }

    @Test
    void aCloseAfterTheLoginAnswerIsMadeAfterThePassThatWritesIt() throws IOException {
        Verifier.FileResult r = verify(recording("answered.rrec", true));
        assertEquals(Verifier.Status.CLEAN, r.status(), r.detail() + (r.report() == null ? "" : "\n" + r.report().text()));
        assertEquals(TICKS, r.ticks());
    }

    /** A connection its client closed before the tick keeps the recording's fences of that tick, where it ended. */
    @Test
    void aClosedConnectionIsFencedWhereItEnded() throws IOException {
        Verifier.FileResult r = verify(closedBeforeThePass("closed.rrec"));
        assertEquals(Verifier.Status.CLEAN, r.status(), r.detail() + (r.report() == null ? "" : "\n" + r.report().text()));
        assertEquals(TICKS, r.ticks());
    }

    /** The close came before the answer: it stays before the tick, and the server's answer finds the client gone. */
    @Test
    void aCloseBeforeTheAnswerStaysBeforeTheTick() throws IOException {
        Verifier.FileResult r = verify(recording("unanswered.rrec", false));
        assertEquals(Verifier.Status.CLEAN, r.status(), r.detail() + (r.report() == null ? "" : "\n" + r.report().text()));
        assertEquals(TICKS, r.ticks());
    }
}
