package fastrsc.harness.cli;

import fastrsc.harness.replay.StoreServer;
import fastrsc.harness.replay.TargetServer;
import fastrsc.harness.wire.Hex;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * {@code rrec probe}: which calls of the server contract a jar has, and, given a data root, whether it
 * boots under the driver, ticks host-exclusive and accepts a client.
 */
final class ProbeCommand {

    private ProbeCommand() {}

    static int run(List<String> argv, PrintStream out) throws IOException {
        Args args = new Args(argv, Set.of("target", "data-root", "conf", "ticks", "log-dir"), Set.of());
        Path jar = Path.of(args.required("target"));
        Path dataRoot = args.path("data-root");
        Path logDir = args.path("log-dir") != null ? args.path("log-dir")
                : Files.createTempDirectory("rrec-probe-");
        VerifyCommand.TARGET_PROPERTIES.forEach(System::setProperty);
        out.println("contract: " + TargetServer.contractClass(jar));
        try (StoreServer store = dataRoot == null ? null : StoreServer.forJars(List.of(jar));
                TargetServer t = TargetServer.load(jar, dataRoot != null ? dataRoot : logDir, logDir, "rrec-probe", false)) {
            List<String> missing = t.missing();
            for (TargetServer.Call c : TargetServer.CONTRACT) {
                String id = c.id() + " " + c.name() + "/" + c.params();
                out.printf("  %-24s %s%n", id, missing.contains(id) ? "MISSING" : "ok");
            }
            out.printf("  %-24s %s%n", "C8 stop/0", missing.contains("C8 stop/0") ? "MISSING" : "ok");
            if (dataRoot == null) {
                return missing.isEmpty() ? 0 : 1;
            }
            Map<String, String> overrides = new HashMap<>();
            overrides.put("lockstep", "true");
            overrides.put("session_id_sender_timer", "0");
            long t0 = System.nanoTime();
            t.start(args.option("conf") != null ? args.option("conf") : "uranium.conf", overrides);
            out.printf("booted in %d ms on port %d%s%n", (System.nanoTime() - t0) / 1_000_000, t.port(),
                    store == null ? "" : ", its rows on " + store.url());
            t.hostExclusive(true);
            int ticks = (int) args.number("ticks", 5);
            for (int i = 0; i < ticks; i++) {
                long s = System.nanoTime();
                boolean ok = t.tickOnce(10_000);
                out.printf("tickOnce %d: %s in %.1f ms%n", i, ok, (System.nanoTime() - s) / 1e6);
            }
            try (Socket socket = new Socket()) {
                socket.connect(new InetSocketAddress(InetAddress.getLoopbackAddress(), t.port()), 5_000);
                if (!missing.contains("C4 awaitAccepted/2")) {
                    out.println("awaitAccepted: ordinal " + t.awaitAccepted(socket.getLocalPort(), 5_000));
                }
                socket.setSoTimeout(1_000);
                byte[] buf = new byte[64];
                InputStream in = socket.getInputStream();
                int n;
                try {
                    n = in.read(buf);
                } catch (SocketTimeoutException e) {
                    n = 0;
                }
                out.println("first bytes from the server: " + (n <= 0 ? "none within 1 s" : Hex.of(Arrays.copyOf(buf, n))));
            }
            if (!missing.contains("C6 initDigest/0") && !missing.contains("C6 digest/0")) {
                t.initDigest();
                fastrsc.harness.rrec.RecordCodec.ServerDigest d = fastrsc.harness.rrec.RecordCodec.parseServerDigest(t.digest());
                out.println("digest: version " + d.version() + ", tick " + d.tick() + ", " + d.hashes().length
                        + " categories, " + d.rng().size() + " rng rows "
                        + d.rng().subList(0, Math.min(d.rng().size(), 10)));
                if (!missing.contains("C6 dump/0")) {
                    String dump = t.dump();
                    out.println("dump: " + dump.length() + " chars: " + dump.substring(0, Math.min(dump.length(), 1500)));
                }
            }
            String log = t.logFile();
            if (log != null) {
                out.println("server log: " + log);
            }
            return missing.isEmpty() ? 0 : 1;
        }
    }
}
