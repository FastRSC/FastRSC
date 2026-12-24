import fastrsc.harness.replay.StoreServer;
import fastrsc.harness.replay.TargetServer;
import java.io.PrintWriter;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Writes the golden runs the Rust engine's tests replay: for each conf, a world of the Java server booted in lockstep
 * from a set seed and clock origin with no connection ever made, and the SHA-256 of {@code digest()}'s bytes at boot and
 * after each tick, one a line.
 *
 * <p>{@code java -cp 'harness/build/install/rrec/lib/*' rust/server/tests/golden/Golden.java <server fat jar> <data root>
 * <out dir> <ticks> <conf>...}, one JVM for the confs of one skill table; with the system property {@code golden.full} set to a directory, the digests' own bytes
 * go there too, in hex, for telling where a run parts.
 */
public final class Golden {
    public static final long SEED = 20260112L;
    public static final long CLOCK_ORIGIN = 1_750_000_000_000L;

    public static void main(String[] args) throws Exception {
        Path jar = Path.of(args[0]);
        Path dataRoot = Path.of(args[1]);
        Path out = Path.of(args[2]);
        int ticks = Integer.parseInt(args[3]);
        String full = System.getProperty("golden.full");
        Path logs = Files.createTempDirectory("golden-logs");
        StoreServer store = StoreServer.forProcesses();
        int status = 0;
        try {
            System.setProperty("fastrsc.store.host", store.host());
            System.setProperty("fastrsc.store.user", store.user());
            TargetServer target = TargetServer.load(jar, dataRoot, logs, "golden");
            for (int a = 4; a < args.length; a++) {
                String conf = args[a];
                Map<String, String> overrides = new LinkedHashMap<>();
                overrides.put("lockstep", "true");
                overrides.put("boot_seed", Long.toString(SEED));
                overrides.put("clock_origin", Long.toString(CLOCK_ORIGIN));
                overrides.put("server_port", "0");
                target.start(conf, overrides);
                String name = conf.replace(".conf", "");
                MessageDigest sha = MessageDigest.getInstance("SHA-256");
                try (PrintWriter w = new PrintWriter(Files.newBufferedWriter(out.resolve(name + ".sha256")));
                        PrintWriter f = full == null ? null : new PrintWriter(Files.newBufferedWriter(Path.of(full, name + ".hex")))) {
                    for (int t = 0; t <= ticks; t++) {
                        if (t > 0 && !target.tickOnce(60_000)) {
                            throw new IllegalStateException(conf + ": tick " + t + " timed out");
                        }
                        byte[] d = target.digest();
                        w.println(HexFormat.of().formatHex(sha.digest(d)));
                        if (f != null) {
                            f.println(HexFormat.of().formatHex(d));
                        }
                    }
                }
                if (full != null) {
                    Files.writeString(Path.of(full, name + ".dump.json"), target.dump());
                }
                target.stop();
                System.err.println(conf + ": " + ticks + " ticks");
            }
            target.close();
        } catch (Throwable t) {
            t.printStackTrace();
            status = 1;
        } finally {
            store.close();
        }
        System.exit(status);
    }
}
