package fastrsc.harness.replay;

import java.io.FileDescriptor;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.ZoneId;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.Locale;
import java.util.Map;
import java.util.TimeZone;

/**
 * {@code rrec-host <jar>}: a contract jar's server behind the control protocol ({@link ControlProtocol}), the child a
 * {@link ProcessTarget} asks. The jar is loaded as a replay in the harness's own JVM loads it ({@link TargetServer#load}),
 * in this JVM, and each request is the contract call of its name, so a replay through this process differs from one in
 * the harness's JVM only in where the server runs.
 *
 * <p>The JVM's own standard output is pointed at its standard error before the jar loads: what a server prints is its
 * log, and the protocol has the output to itself.
 */
public final class ProcessHost {

    /** The name of the loader the jar gets, as the first replay's in a harness. */
    private static final String LOADER = "rrec-1";

    private final Path jar;
    private final byte[] identity;
    private TargetServer target;

    private ProcessHost(Path jar, byte[] identity) {
        this.jar = jar;
        this.identity = identity;
    }

    public static void main(String[] argv) throws IOException {
        if (argv.length != 1) {
            System.err.println("usage: rrec-host <contract jar>, asked over standard input and output (rrec verify --target process:rrec-host --target-arg <jar>)");
            System.exit(2);
        }
        Path jar = Path.of(argv[0]);
        if (!Files.isRegularFile(jar)) {
            System.err.println("rrec-host: no jar at " + jar);
            System.exit(2);
        }
        InputStream in = new FileInputStream(FileDescriptor.in);
        OutputStream out = new FileOutputStream(FileDescriptor.out);
        System.setOut(System.err);
        int status = serve(in, out, jar, HexFormat.of().parseHex(DataRoots.sha256(jar)));
        // A server's threads left running do not keep the process.
        System.exit(status);
    }

    /**
     * Serves {@code jar} to the harness at the other end of the streams until it closes or its requests end.
     *
     * @param identity what {@link ControlProtocol#DESCRIBE} answers
     * @return the process's exit status: 0 after {@link ControlProtocol#CLOSE}, 2 after a handshake that is not the
     *     protocol's, 1 when the requests ended without a close
     */
    static int serve(InputStream in, OutputStream out, Path jar, byte[] identity) throws IOException {
        byte[] ours = ControlProtocol.greeting(ControlProtocol.VERSION);
        byte[] theirs = in.readNBytes(4);
        out.write(ours);
        out.flush();
        if (!Arrays.equals(theirs, ours)) {
            System.err.println("rrec-host: the handshake was " + HexFormat.of().formatHex(theirs) + ", not " + HexFormat.of().formatHex(ours));
            return 2;
        }
        ProcessHost host = new ProcessHost(jar, identity);
        try {
            while (true) {
                byte[] frame;
                try {
                    frame = ControlProtocol.readFrame(in);
                } catch (IOException | ControlProtocol.Malformed e) {
                    System.err.println("rrec-host: the requests broke off: " + e);
                    return 1;
                }
                if (frame == null) {
                    System.err.println("rrec-host: the requests ended without a close");
                    return 1;
                }
                ControlProtocol.Out answer;
                int opcode = frame[0] & 0xFF;
                try {
                    answer = host.answer(opcode, new ControlProtocol.In(frame));
                } catch (ControlProtocol.Malformed e) {
                    answer = failed("the request " + ControlProtocol.name(opcode) + " does not parse: " + e.getMessage());
                } catch (Throwable t) {
                    answer = failed(Failures.describe(t));
                }
                answer.frame(out);
                if (opcode == ControlProtocol.CLOSE) {
                    return 0;
                }
            }
        } finally {
            host.closeTarget();
        }
    }

    private static ControlProtocol.Out failed(String line) {
        return new ControlProtocol.Out().u8(ControlProtocol.FAILED).string(line);
    }

    private static ControlProtocol.Out ok() {
        return new ControlProtocol.Out().u8(ControlProtocol.OK);
    }

    private void closeTarget() {
        if (target != null) {
            TargetServer t = target;
            target = null;
            t.close();
        }
    }

    private TargetServer loaded() {
        if (target == null) {
            throw new IllegalStateException("init first");
        }
        return target;
    }

    private ControlProtocol.Out answer(int opcode, ControlProtocol.In in) throws IOException {
        in.u8();
        switch (opcode) {
            case ControlProtocol.DESCRIBE -> {
                in.end();
                return ok().bytes(identity).i32("postgres".equals(StoreServer.store(jar)) ? ControlProtocol.NEEDS_POSTGRES : 0);
            }
            case ControlProtocol.INIT -> {
                Map<String, String> environment = in.map();
                in.end();
                return ok().i32(init(environment));
            }
            case ControlProtocol.START -> {
                String conf = in.string();
                Map<String, String> overrides = in.map();
                in.end();
                loaded().start(conf, overrides);
                return ok();
            }
            case ControlProtocol.PORT -> {
                in.end();
                return ok().i32(loaded().port());
            }
            case ControlProtocol.HOST_EXCLUSIVE -> {
                boolean on = in.bool();
                in.end();
                loaded().hostExclusive(on);
                return ok();
            }
            case ControlProtocol.TICK_ONCE -> {
                long timeoutMs = in.i64();
                in.end();
                return ok().bool(loaded().tickOnce(timeoutMs));
            }
            case ControlProtocol.AWAIT_ACCEPTED -> {
                int clientPort = in.i32();
                long timeoutMs = in.i64();
                in.end();
                return ok().i32(loaded().awaitAccepted(clientPort, timeoutMs));
            }
            case ControlProtocol.AWAIT_ACCEPTS_QUEUED -> {
                long timeoutMs = in.i64();
                in.end();
                loaded().awaitAcceptsQueued(timeoutMs);
                return ok();
            }
            case ControlProtocol.WROTE_ON -> {
                int clientPort = in.i32();
                long totalBytes = in.i64();
                in.end();
                loaded().wroteOn(clientPort, totalBytes);
                return ok();
            }
            case ControlProtocol.CLOSED_ON -> {
                int clientPort = in.i32();
                in.end();
                loaded().closedOn(clientPort);
                return ok();
            }
            case ControlProtocol.INIT_DIGEST -> {
                in.end();
                loaded().initDigest();
                return ok();
            }
            case ControlProtocol.DIGEST -> {
                in.end();
                return ok().bytes(loaded().digest());
            }
            case ControlProtocol.DUMP -> {
                in.end();
                return ok().string(loaded().dump());
            }
            case ControlProtocol.SEED -> {
                long seed = in.i64();
                in.end();
                loaded().seed(seed);
                return ok();
            }
            case ControlProtocol.SAVED -> {
                in.end();
                return ok().bytes(loaded().saved());
            }
            case ControlProtocol.FENCES -> {
                int clientPort = in.i32();
                in.end();
                long[] f = loaded().fences(clientPort);
                if (f.length != 3) {
                    throw new IllegalStateException("fences answered " + f.length + " offsets, not 3");
                }
                return ok().i64(f[0]).i64(f[1]).i64(f[2]);
            }
            case ControlProtocol.LOG_FILE -> {
                in.end();
                String log = loaded().logFile();
                if (log == null) {
                    throw new IllegalStateException("the target has no log file: no server runs");
                }
                return ok().string(log);
            }
            case ControlProtocol.LINK_OPEN -> {
                in.end();
                return ok().i32(loaded().linkOpen());
            }
            case ControlProtocol.LINK_WRITE -> {
                int ordinal = in.i32();
                byte[] bytes = in.bytes();
                in.end();
                loaded().linkWrite(ordinal, bytes);
                return ok();
            }
            case ControlProtocol.LINK_READ -> {
                int ordinal = in.i32();
                in.end();
                byte[] read = loaded().linkRead(ordinal);
                return ok().bool(read == null).bytes(read == null ? new byte[0] : read);
            }
            case ControlProtocol.LINK_CLOSE -> {
                int ordinal = in.i32();
                in.end();
                loaded().linkClose(ordinal);
                return ok();
            }
            case ControlProtocol.LINK_FENCES -> {
                int ordinal = in.i32();
                in.end();
                long[] f = loaded().linkFences(ordinal);
                if (f.length != 3) {
                    throw new IllegalStateException("linkFences answered " + f.length + " offsets, not 3");
                }
                return ok().i64(f[0]).i64(f[1]).i64(f[2]);
            }
            case ControlProtocol.LINK_TOKEN -> {
                String username = in.string();
                String token = in.string();
                in.end();
                return ok().bool(loaded().linkToken(username, token));
            }
            case ControlProtocol.STOP -> {
                in.end();
                if (target != null) {
                    target.stop();
                }
                return ok();
            }
            case ControlProtocol.CLOSE -> {
                in.end();
                closeTarget();
                return ok();
            }
            default -> throw new IllegalStateException("unknown " + ControlProtocol.name(opcode));
        }
    }

    /**
     * Takes on the zone, the locale, the store and the properties as this JVM's, loads the jar and answers what its
     * contract has. The zone and locale are set before any class of the jar's loads, as the JVM's options set them for a
     * harness.
     */
    private int init(Map<String, String> environment) throws IOException {
        if (target != null) {
            throw new IllegalStateException("initialised already");
        }
        String dataRoot = environment.get("data_root");
        String logDir = environment.get("log_dir");
        if (dataRoot == null || logDir == null) {
            throw new IllegalStateException("init names no data_root or no log_dir");
        }
        String zone = environment.get("zone");
        if (zone != null) {
            TimeZone.setDefault(TimeZone.getTimeZone(ZoneId.of(zone)));
        }
        String locale = environment.get("locale");
        if (locale != null) {
            Locale.setDefault(Locale.forLanguageTag(locale));
        }
        environment.forEach((k, v) -> {
            if (k.startsWith("property.")) {
                System.setProperty(k.substring("property.".length()), v);
            }
        });
        if (environment.containsKey("store_host")) {
            System.setProperty(StoreServer.HOST_PROPERTY, environment.get("store_host"));
        }
        if (environment.containsKey("store_user")) {
            System.setProperty(StoreServer.USER_PROPERTY, environment.get("store_user"));
        }
        target = TargetServer.load(jar, Path.of(dataRoot), Path.of(logDir), LOADER);
        return (target.hasSaved() ? ControlProtocol.HAS_SAVED : 0)
                | (target.has("fences", 1) ? ControlProtocol.HAS_FENCES : 0)
                | (target.has("logFile", 0) ? ControlProtocol.HAS_LOG_FILE : 0);
    }
}
