import fastrsc.harness.replay.ProcessTarget;
import fastrsc.harness.replay.StoreServer;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The Rust daemon beside the Java server, both asked over the replay control protocol in step: the same boot, the same
 * ticks, the same connections up to the login boundary, and after every step {@code digest()}'s bytes and what each
 * connection was sent compared. Prints each step and how it compared; exits 1 on any difference.
 *
 * <p>{@code java -cp 'harness/build/install/rrec/lib/*' rust/server/tests/differential/Differential.java
 * target/debug/fastrsc-server harness/build/install/rrec/bin/rrec-host server/build/libs/fastrsc-server.jar
 * <data root> <conf>...}
 */
public final class Differential {
    static ProcessTarget rust;
    static ProcessTarget java;
    static int differences;
    static int steps;

    static void compare(String step, byte[] ours, byte[] theirs) {
        steps++;
        if (!Arrays.equals(ours, theirs)) {
            differences++;
            System.out.println("DIFFERS  " + step + ": rust " + show(ours) + ", java " + show(theirs));
        } else {
            System.out.println("same     " + step + ": " + show(ours));
        }
    }

    static String show(byte[] b) {
        String hex = HexFormat.of().formatHex(b);
        return b.length + " B " + (hex.length() > 48 ? hex.substring(0, 48) + "…" : hex);
    }

    static void digests(String step) {
        compare(step + " digest", rust.digest(), java.digest());
    }

    static void tick(String step, int ticks) {
        for (int t = 0; t < ticks; t++) {
            boolean a = rust.tickOnce(60_000);
            boolean b = java.tickOnce(60_000);
            if (!a || !b) {
                throw new IllegalStateException(step + ": a tick timed out, rust " + a + ", java " + b);
            }
            digests(step + " tick " + (t + 1));
        }
    }

    /** What the server has sent since the last read, once nothing more comes for a while. */
    static byte[] sent(Socket s) throws Exception {
        s.setSoTimeout(300);
        InputStream in = s.getInputStream();
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        byte[] buf = new byte[4096];
        try {
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
            out.write("<closed>".getBytes());
        } catch (SocketTimeoutException quiet) {
            // Nothing more for now.
        }
        return out.toByteArray();
    }

    /** One client on each server. */
    record Pair(Socket rust, Socket java, long[] written) {
        static Pair open(String step) throws Exception {
            Socket a = new Socket(InetAddress.getLoopbackAddress(), Differential.rust.port());
            Socket b = new Socket(InetAddress.getLoopbackAddress(), Differential.java.port());
            int oa = Differential.rust.awaitAccepted(a.getLocalPort(), 10_000);
            int ob = Differential.java.awaitAccepted(b.getLocalPort(), 10_000);
            Differential.rust.awaitAcceptsQueued(10_000);
            Differential.java.awaitAcceptsQueued(10_000);
            compare(step + " accept ordinal", new byte[] {(byte) oa}, new byte[] {(byte) ob});
            return new Pair(a, b, new long[1]);
        }

        void write(byte[] bytes) throws Exception {
            rust.getOutputStream().write(bytes);
            rust.getOutputStream().flush();
            java.getOutputStream().write(bytes);
            java.getOutputStream().flush();
            written[0] += bytes.length;
            Differential.rust.wroteOn(rust.getLocalPort(), written[0]);
            Differential.java.wroteOn(java.getLocalPort(), written[0]);
        }

        void sent(String step) throws Exception {
            compare(step + " sent", Differential.sent(rust), Differential.sent(java));
        }

        void close() throws Exception {
            Differential.rust.closedOn(rust.getLocalPort());
            Differential.java.closedOn(java.getLocalPort());
            rust.close();
            java.close();
        }
    }

    public static void main(String[] args) throws Exception {
        Path logs = Files.createTempDirectory("differential-logs");
        StoreServer store = StoreServer.forProcesses();
        int status = 1;
        try {
            Map<String, String> environment = new LinkedHashMap<>();
            environment.put("data_root", args[3]);
            environment.put("log_dir", logs.toString());
            environment.put("zone", "UTC");
            environment.put("locale", "en-US");
            environment.put("store_host", store.host());
            environment.put("store_user", store.user());
            rust = ProcessTarget.launch(List.of(args[0]), logs.resolve("rust.stderr.log"), ProcessTarget.Timeouts.defaults());
            java = ProcessTarget.launch(List.of(args[1], args[2]), logs.resolve("java.stderr.log"), ProcessTarget.Timeouts.defaults());
            rust.describe();
            java.describe();
            rust.init(environment);
            java.init(environment);
            for (int c = 4; c < args.length; c++) {
                String conf = args[c];
                Map<String, String> overrides = new LinkedHashMap<>();
                overrides.put("lockstep", "true");
                overrides.put("boot_seed", "987654321");
                overrides.put("clock_origin", "1750000000000");
                overrides.put("server_port", "0");
                rust.start(conf, overrides);
                java.start(conf, overrides);
                rust.hostExclusive(true);
                java.hostExclusive(true);
                rust.initDigest();
                java.initDigest();
                digests(conf + " boot");
                compare(conf + " boot dump", rust.dump().getBytes(), java.dump().getBytes());
                tick(conf + " idle", 20);
                rust.seed(-367920723L);
                java.seed(-367920723L);
                tick(conf + " seeded", 5);
                // A client that says nothing: its session id comes at the tick start after the timer's game time.
                Pair quiet = Pair.open(conf + " quiet client");
                for (int t = 1; t <= 3; t++) {
                    tick(conf + " quiet client", 1);
                    quiet.sent(conf + " quiet client after tick " + t);
                }
                // A session request of the long form, in each byte order a client family frames it.
                List<byte[]> requests = new ArrayList<>();
                requests.add(new byte[] {2, 32, 5});
                requests.add(new byte[] {2, 5, 32});
                requests.add(new byte[] {0, 2, 32, 5});
                List<Pair> asked = new ArrayList<>();
                for (byte[] request : requests) {
                    String step = conf + " session request " + HexFormat.of().formatHex(request);
                    Pair p = Pair.open(step);
                    p.write(request);
                    asked.add(p);
                    for (int t = 1; t <= 3; t++) {
                        tick(step, 1);
                        p.sent(step + " after tick " + t);
                    }
                }
                // A client that leaves before its session id, and one that leaves after.
                Pair early = Pair.open(conf + " early leaver");
                early.close();
                tick(conf + " early leaver", 2);
                quiet.close();
                tick(conf + " quiet client closed", 2);
                for (Pair p : asked) {
                    p.close();
                }
                tick(conf + " all closed", 3);
                compare(conf + " last dump", rust.dump().getBytes(), java.dump().getBytes());
                rust.stop();
                java.stop();
            }
            rust.close();
            java.close();
            System.out.println(steps + " comparisons, " + differences + " differ");
            status = differences == 0 ? 0 : 1;
        } catch (Throwable t) {
            t.printStackTrace(System.out);
        } finally {
            store.close();
        }
        System.exit(status);
    }
}
