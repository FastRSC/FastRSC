package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.harness.Leases;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.Rec.FenceKind;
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
 * A connection opened before a tick, sending nothing then, is admitted in the pass before that tick on a target shaped
 * as the reference: its accept runs as one task on the server's worker event loop, which marks the connection accepted
 * ({@code awaitAccepted} answers) and only some time later queues it for admission (reference
 * RSCConnectionHandler.channelActive). The stub sends the session id at admission, in the pass before a tick, and its
 * digest counts the connections it admitted, as the reference's draws from {@code session-id} do: the replay reads only the
 * recorded bytes of a tick, so a session id sent a tick early would only move into the next tick's segment.
 */
class AdmitReplayTest {

    private static final long[] HASHES = new long[16];
    /** Category 0's hash once the stub has admitted the connection. */
    private static final long ADMITTED = 2000;
    private static final byte[] SESSION_ID = {0x0f, 0x04, (byte) 0x9a, 0x08};
    private static final int TICKS = 3;

    static {
        for (int i = 0; i < 16; i++) {
            HASHES[i] = 1000 + i;
        }
    }

    @TempDir
    Path dir;

    /**
     * Ticks 1 to 3; the connection opens between ticks 1 and 2, and is admitted, and sent its session id, in the pass
     * before tick {@code admit}: 2, or 3 when it was accepted after the pass before tick 2 had begun. The recorder fences
     * it at 0 in the tick it waits through.
     */
    private Path recording(long admit) throws IOException {
        Path file = dir.resolve("admit-" + admit + ".rrec");
        RrecWriter w = new RrecWriter(file, 0, RrecWriter.Options.recording());
        w.write(new Rec.Meta(Leases.META));
        w.write(new Rec.Init(new DigestFrame(0, 0, 0xFFFF, HASHES, DigestFrame.Rows.NONE)));
        for (long k = 1; k <= TICKS; k++) {
            if (k == 2) {
                w.write(new Rec.ConnOpen(0, 40_000, 2, false));
            }
            if (k == admit) {
                w.write(new Rec.Admit(0, admit));
                w.write(new Rec.SessionId(0, 7, SESSION_ID.length));
                w.write(new Rec.Out(0, SESSION_ID));
            }
            w.write(new Rec.TickStart(k));
            if (k >= 2 && k <= admit) {
                w.write(new Rec.OutFence(0, k, FenceKind.PRE, k == admit ? SESSION_ID.length : 0));
            }
            w.write(new Rec.TickEnd(k == admit ? new DigestFrame(k, 640 * k, 1, new long[] {ADMITTED}, DigestFrame.Rows.NONE)
                    : new DigestFrame(k, 640 * k, 0, new long[0], DigestFrame.Rows.NONE)));
        }
        w.finish("lease-end", TICKS, "{\"status\":\"passed\"}");
        return file;
    }

    /** {@code digest-<tick>-<admitted>.bin}: the stub's digest after a tick, by how many connections it admitted. */
    private Path dataRoot() throws IOException {
        Path root = Files.createDirectories(dir.resolve("root"));
        long[] admitted = HASHES.clone();
        admitted[0] = ADMITTED;
        for (long k = 0; k <= TICKS; k++) {
            for (int n = 0; n <= 1; n++) {
                Files.write(root.resolve("digest-" + k + "-" + n + ".bin"), RecordCodec.encodeServerDigest(
                        new RecordCodec.ServerDigest(2, k, 640 * k, n == 0 ? HASHES : admitted, List.of())));
            }
        }
        return root;
    }

    private Path stubJar() throws IOException {
        Path src = Files.createDirectories(dir.resolve("src/stub")).resolve("Contract.java");
        Files.writeString(src, """
                package stub;

                import java.net.InetAddress;
                import java.net.ServerSocket;
                import java.net.Socket;
                import java.nio.file.Files;
                import java.nio.file.Path;
                import java.util.ArrayList;
                import java.util.List;
                import java.util.Map;
                import java.util.concurrent.ConcurrentHashMap;
                import java.util.concurrent.CopyOnWriteArrayList;
                import java.util.concurrent.ExecutorService;
                import java.util.concurrent.Executors;

                public class Contract {
                    private static Path root;

                    /** The reference's Server, as far as a host reaches into it. */
                    static final class Server {
                        final List<ExecutorService> workerGroup = List.of(Executors.newSingleThreadExecutor());
                    }

                    final Server server = new Server();
                    private final ServerSocket listener;
                    private final List<Socket> accepted = new CopyOnWriteArrayList<>();
                    private final Map<Integer, Integer> byPort = new ConcurrentHashMap<>();
                    private final List<Socket> queued = new ArrayList<>();
                    private int ticks;
                    private int admitted;

                    public static void init(String dataRoot, String logDir) {
                        root = Path.of(dataRoot);
                    }

                    public static Contract start(String conf, Map<String, String> overrides) throws Exception {
                        return new Contract();
                    }

                    private Contract() throws Exception {
                        listener = new ServerSocket(0, 50, InetAddress.getLoopbackAddress());
                        Thread t = new Thread(this::accept, "stub-accept");
                        t.setDaemon(true);
                        t.start();
                    }

                    private void accept() {
                        try {
                            while (true) {
                                Socket s = listener.accept();
                                int ordinal = accepted.size();
                                accepted.add(s);
                                server.workerGroup.get(0).submit(() -> {
                                    byPort.put(s.getPort(), ordinal);
                                    try {
                                        Thread.sleep(200);
                                    } catch (InterruptedException e) {
                                        return;
                                    }
                                    synchronized (queued) {
                                        queued.add(s);
                                    }
                                });
                            }
                        } catch (Exception e) {
                            // closed by stop()
                        }
                    }

                    public int port() { return listener.getLocalPort(); }
                    public void hostExclusive(boolean on) {}

                    public int awaitAccepted(int clientPort, long timeoutMs) throws Exception {
                        long end = System.currentTimeMillis() + timeoutMs;
                        while (System.currentTimeMillis() < end) {
                            Integer ordinal = byPort.get(clientPort);
                            if (ordinal != null) {
                                return ordinal;
                            }
                            Thread.sleep(1);
                        }
                        return -1;
                    }

                    public void wroteOn(int clientPort, long totalBytes) {}
                    public void closedOn(int clientPort) {}

                    /** The pass before the tick admits what is queued, sending each its session id; then the tick. */
                    public boolean tickOnce(long timeoutMs) throws Exception {
                        synchronized (queued) {
                            for (Socket s : queued) {
                                s.getOutputStream().write(new byte[] {0x0f, 0x04, (byte) 0x9a, 0x08});
                                s.getOutputStream().flush();
                                admitted++;
                            }
                            queued.clear();
                        }
                        ticks++;
                        return true;
                    }

                    public void initDigest() {}
                    public byte[] digest() throws Exception { return Files.readAllBytes(root.resolve("digest-" + ticks + "-" + admitted + ".bin")); }
                    public String dump() { return "{}"; }
                    public void seed(long seed) {}

                    public void stop() throws Exception {
                        listener.close();
                        server.workerGroup.get(0).shutdownNow();
                        for (Socket s : accepted) {
                            s.close();
                        }
                    }
                }
                """);
        Path classes = Files.createDirectories(dir.resolve("classes"));
        assertEquals(0, ToolProvider.getSystemJavaCompiler().run(null, null, null, "-d", classes.toString(), src.toString()), "javac");
        Manifest m = new Manifest();
        m.getMainAttributes().put(Attributes.Name.MANIFEST_VERSION, "1.0");
        m.getMainAttributes().putValue(TargetServer.CONTRACT_ATTRIBUTE, "stub.Contract");
        Path jar = dir.resolve("admit.jar");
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
    void aConnectionOpenedBeforeATickIsAdmittedInThePassBeforeIt() throws IOException {
        Verifier.FileResult r = verify(recording(2));
        assertEquals(Verifier.Status.CLEAN, r.status(), r.detail() + (r.report() == null ? "" : "\n" + r.report().text()));
        assertEquals(TICKS, r.ticks());
    }

    /** One the recording admitted a tick after the one it was due before is admitted there: the replay opens it then. */
    @Test
    void aConnectionIsAdmittedInThePassItsAdmitNames() throws IOException {
        Verifier.FileResult r = verify(recording(3));
        assertEquals(Verifier.Status.CLEAN, r.status(), r.detail() + (r.report() == null ? "" : "\n" + r.report().text()));
        assertEquals(TICKS, r.ticks());
    }
}
