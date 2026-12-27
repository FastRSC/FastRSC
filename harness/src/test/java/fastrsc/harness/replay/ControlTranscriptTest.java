package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.FileDescriptor;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.FilterInputStream;
import java.io.FilterOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * One conversation of every request of the control protocol, between a {@link ProcessTarget} and a
 * {@link ProcessHost} in a process of its own serving a scripted contract, byte for byte as the Rust crate
 * {@code fastrsc-replay-control} holds it: {@code rust/replay-control/tests/vectors/session.requests.bin} is what the
 * harness wrote, {@code session.answers.bin} what the host answered, and the crate's tests serve the same script from
 * Rust and are held to the same answers. {@link #main} writes the two files anew.
 */
public class ControlTranscriptTest {

    private static final Path VECTORS = Path.of("..", "rust", "replay-control", "tests", "vectors");

    /** What the host's {@code describe} answers for the scripted jar, whose own bytes differ from build to build. */
    private static final byte[] IDENTITY = new byte[32];

    static {
        for (int i = 0; i < 32; i++) {
            IDENTITY[i] = (byte) (0xA0 + i);
        }
    }

    /**
     * The contract the conversation is held with: every answer a constant or what the script gave it, so that
     * {@code rust/replay-control/tests/session.rs} can answer the same. Its manifest asks for a Postgres server.
     */
    private static final String SCRIPTED = """
            package stub;

            import java.nio.charset.StandardCharsets;
            import java.util.Map;
            import java.util.TreeMap;

            public class Contract {
                private static String logs;
                private static int starts;
                private final int number = ++starts;
                private final String conf;
                private final Map<String, String> overrides;
                private int ticks;
                private long seed;
                private boolean exclusive;
                private boolean digesting;
                private final Map<Integer, Long> wrote = new TreeMap<>();
                private final Map<Integer, java.io.ByteArrayOutputStream> links = new TreeMap<>();
                private final java.util.Set<Integer> linksClosed = new java.util.TreeSet<>();

                public static void init(String dataRoot, String logDir) {
                    logs = logDir;
                }

                public static Contract start(String conf, Map<String, String> overrides) {
                    return new Contract(conf, overrides);
                }

                private Contract(String conf, Map<String, String> overrides) {
                    this.conf = conf;
                    this.overrides = new TreeMap<>(overrides);
                }

                public int port() { return 43593 + number; }
                public String logFile() { return logs + "/embedded" + number + ".log"; }
                public void hostExclusive(boolean on) { exclusive = on; }

                public boolean tickOnce(long timeoutMs) {
                    if (timeoutMs < 10) {
                        return false;
                    }
                    ticks++;
                    return true;
                }

                public int awaitAccepted(int clientPort, long timeoutMs) { return clientPort == 40001 ? 0 : -1; }

                public void wroteOn(int clientPort, long totalBytes) { wrote.put(clientPort, totalBytes); }

                public void closedOn(int clientPort) {
                    if (wrote.remove(clientPort) == null) {
                        throw new IllegalStateException("no connection from port " + clientPort);
                    }
                }

                public void initDigest() { digesting = true; }

                public byte[] digest() {
                    return new byte[] {2, (byte) ticks, 0, (byte) 0xFF, (byte) 0x80, 0x7F, (byte) (seed >>> 56), (byte) seed};
                }

                public String dump() {
                    return "{\\"conf\\":\\"" + conf + "\\",\\"overrides\\":" + overrides.size() + ",\\"boot_seed\\":" + overrides.get("boot_seed")
                            + ",\\"exclusive\\":" + exclusive + ",\\"digesting\\":" + digesting + ",\\"ticks\\":" + ticks + ",\\"wrote\\":\\"" + wrote
                            + "\\",\\"zone\\":\\"" + java.util.TimeZone.getDefault().getID() + "\\",\\"locale\\":\\""
                            + java.util.Locale.getDefault().toLanguageTag() + "\\",\\"store\\":\\"" + System.getProperty("fastrsc.store.user")
                            + "@" + System.getProperty("fastrsc.store.host") + "\\",\\"digest\\":\\"" + System.getProperty("openrsc.record.digest")
                            + "\\",\\"name\\":\\"\\u017c\\u00f3\\u0142w \\ud83d\\udc22\\"}";
                }

                public void seed(long seed) throws Exception {
                    if (seed == 13) {
                        throw new java.util.concurrent.TimeoutException("the game thread did not answer");
                    }
                    this.seed = seed;
                }

                public byte[] saved() { return new byte[] {1, 5, 'b', 'o', 't', '_', 'a', 1, 0, 0, 0, 0, 0, 0, 0, 11}; }

                public long[] fences(int clientPort) {
                    Long w = wrote.get(clientPort);
                    return w == null ? new long[] {-1, -1, 0} : new long[] {12, w, 1};
                }

                public int linkOpen() {
                    int ordinal = 40 + links.size();
                    links.put(ordinal, new java.io.ByteArrayOutputStream());
                    return ordinal;
                }

                private java.io.ByteArrayOutputStream link(int ordinal) {
                    java.io.ByteArrayOutputStream l = links.get(ordinal);
                    if (l == null) {
                        throw new IllegalStateException("no memory link " + ordinal);
                    }
                    return l;
                }

                public void linkWrite(int ordinal, byte[] bytes) {
                    java.io.ByteArrayOutputStream l = link(ordinal);
                    for (int i = bytes.length - 1; i >= 0; i--) {
                        l.write(bytes[i]);
                    }
                }

                public byte[] linkRead(int ordinal) {
                    java.io.ByteArrayOutputStream l = link(ordinal);
                    if (l.size() == 0 && linksClosed.contains(ordinal)) {
                        return null;
                    }
                    byte[] out = l.toByteArray();
                    l.reset();
                    return out;
                }

                public void linkClose(int ordinal) {
                    link(ordinal);
                    linksClosed.add(ordinal);
                }

                public long[] linkFences(int ordinal) {
                    return new long[] {ordinal, link(ordinal).size(), linksClosed.contains(ordinal) ? 1 : 0};
                }

                public boolean linkToken(String username, String token) {
                    return username.equals("alice") && token.length() == 20;
                }

                public void stop() {}
            }
            """;

    static Path scriptedJar(Path dir) throws IOException {
        return StubContract.jarOf(dir, "scripted", SCRIPTED, Map.of(StoreServer.ATTRIBUTE, "postgres"));
    }

    /** What the script hears back, call by call, in words: what a reader of a changed transcript looks at first. */
    private static List<String> script(ProcessTarget t) {
        List<String> said = new ArrayList<>();
        ProcessTarget.Description d = t.describe();
        said.add("describe " + d.identity() + " " + d.needsPostgres());
        Map<String, String> environment = new TreeMap<>();
        environment.put("data_root", "/data/root");
        environment.put("log_dir", "/data/logs");
        environment.put("zone", "Europe/Amsterdam");
        environment.put("locale", "nl-NL");
        environment.put("store_host", "localhost:54321");
        environment.put("store_user", "replay");
        environment.put("property.openrsc.record.digest", "true");
        t.init(environment);
        said.add("init saved " + t.hasSaved());
        said.add("logFile " + t.logFile());
        Map<String, String> overrides = new TreeMap<>();
        overrides.put("boot_seed", "7");
        overrides.put("clock_origin", "0");
        overrides.put("lockstep", "true");
        overrides.put("monitor_online", "false");
        overrides.put("server_port", "0");
        t.start("/data/logs/confs/lease/test.conf", overrides);
        said.add("port " + t.port());
        t.hostExclusive(true);
        t.initDigest();
        said.add("digest " + java.util.HexFormat.of().formatHex(t.digest()));
        said.add("accepted " + t.awaitAccepted(40001, 5_000));
        said.add("accepted " + t.awaitAccepted(40002, 5_000));
        t.awaitAcceptsQueued(5_000);
        t.wroteOn(40001, 5_000_000_000L);
        said.add("tick " + t.tickOnce(10_000));
        said.add("tick " + t.tickOnce(1));
        said.add("fences " + java.util.Arrays.toString(t.fences(40001)));
        said.add("fences " + java.util.Arrays.toString(t.fences(40009)));
        int link = t.linkOpen();
        said.add("linkOpen " + link);
        t.linkWrite(link, new byte[] {1, 2, (byte) 0xFF});
        said.add("linkFences " + java.util.Arrays.toString(t.linkFences(link)));
        said.add("linkRead " + java.util.HexFormat.of().formatHex(t.linkRead(link)));
        said.add("linkRead " + java.util.HexFormat.of().formatHex(t.linkRead(link)));
        said.add("linkToken " + t.linkToken("alice", "Launcheralicealicexx"));
        said.add("linkToken " + t.linkToken("b\u00f6b", "short"));
        t.linkWrite(link, new byte[] {7});
        t.linkClose(link);
        said.add("linkFences " + java.util.Arrays.toString(t.linkFences(link)));
        said.add("linkRead " + java.util.HexFormat.of().formatHex(t.linkRead(link)));
        said.add("linkRead " + t.linkRead(link));
        said.add("linkWrite " + assertThrows(ProcessTarget.RemoteFailure.class, () -> t.linkWrite(99, new byte[0])));
        t.seed(-2);
        said.add("digest " + java.util.HexFormat.of().formatHex(t.digest()));
        said.add("seed " + assertThrows(ProcessTarget.RemoteFailure.class, () -> t.seed(13)));
        t.closedOn(40001);
        said.add("closed " + assertThrows(ProcessTarget.RemoteFailure.class, () -> t.closedOn(40001)));
        said.add("dump " + t.dump());
        said.add("saved " + java.util.HexFormat.of().formatHex(t.saved()));
        said.add("logFile " + t.logFile());
        t.stop();
        said.add("port " + assertThrows(IllegalStateException.class, t::port).getMessage());
        t.start("uranium.conf", Map.of());
        said.add("port " + t.port());
        said.add("logFile " + t.logFile());
        said.add("dump " + t.dump());
        t.stop();
        t.close();
        return said;
    }

    private static final List<String> SAID = List.of(
            "describe a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebf true",
            "init saved true",
            "logFile null",
            "port 43594",
            "digest 020000ff807f0000",
            "accepted 0",
            "accepted -1",
            "tick true",
            "tick false",
            "fences [12, 5000000000, 1]",
            "fences [-1, -1, 0]",
            "linkOpen 40",
            "linkFences [40, 3, 0]",
            "linkRead ff0201",
            "linkRead ",
            "linkToken true",
            "linkToken false",
            "linkFences [40, 1, 1]",
            "linkRead 07",
            "linkRead null",
            "linkWrite java.lang.IllegalStateException: no memory link 99",
            "digest 020100ff807ffffe",
            "seed fastrsc.harness.replay.TargetServer$TargetException: seed failed in the target:"
                    + " java.util.concurrent.TimeoutException: the game thread did not answer",
            "closed java.lang.IllegalStateException: no connection from port 40001",
            "dump {\"conf\":\"/data/logs/confs/lease/test.conf\",\"overrides\":5,\"boot_seed\":7,\"exclusive\":true,\"digesting\":true,"
                    + "\"ticks\":1,\"wrote\":\"{}\",\"zone\":\"Europe/Amsterdam\",\"locale\":\"nl-NL\",\"store\":\"replay@localhost:54321\","
                    + "\"digest\":\"true\",\"name\":\"żółw 🐢\"}",
            "saved 0105626f745f6101000000000000000b",
            "logFile /data/logs/embedded1.log",
            "port port: no server runs in the target process",
            "port 43595",
            "logFile /data/logs/embedded2.log",
            "dump {\"conf\":\"uranium.conf\",\"overrides\":0,\"boot_seed\":null,\"exclusive\":false,\"digesting\":false,\"ticks\":0,"
                    + "\"wrote\":\"{}\",\"zone\":\"Europe/Amsterdam\",\"locale\":\"nl-NL\",\"store\":\"replay@localhost:54321\","
                    + "\"digest\":\"true\",\"name\":\"żółw 🐢\"}");

    /** The conversation's two sides, as a host in a process of its own had them: {@code {requests, answers}}. */
    static byte[][] converse(Path dir) throws IOException {
        Path jar = scriptedJar(dir);
        Path requests = dir.resolve("requests.bin");
        Path answers = dir.resolve("answers.bin");
        List<String> command = List.of(Path.of(System.getProperty("java.home"), "bin", "java").toString(),
                "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED", "-cp", System.getProperty("java.class.path"),
                ControlTranscriptTest.class.getName(), "--host", jar.toString(), requests.toString(), answers.toString());
        ProcessTarget t = ProcessTarget.launch(command, dir.resolve("host.stderr.log"), ProcessTarget.Timeouts.defaults());
        List<String> said;
        try {
            said = script(t);
        } finally {
            t.close();
        }
        assertEquals(SAID, said);
        return new byte[][] {Files.readAllBytes(requests), Files.readAllBytes(answers)};
    }

    @TempDir
    Path dir;

    @Test
    void theConversationIsTheOneTheRustCrateHolds() throws IOException {
        byte[][] sides = converse(dir);
        assertArrayEquals(Files.readAllBytes(VECTORS.resolve("session.requests.bin")), sides[0],
                "what the harness asks changed: a new protocol version, and the crate's vectors written anew (ControlTranscriptTest.main)");
        assertArrayEquals(Files.readAllBytes(VECTORS.resolve("session.answers.bin")), sides[1],
                "what the host answers changed: a new protocol version, and the crate's vectors written anew (ControlTranscriptTest.main)");
    }

    /** The host's answers to {@code requests} after a good handshake, as frames' bytes after their lengths. */
    private List<byte[]> serve(Path jar, ControlProtocol.Out... requests) throws IOException {
        ByteArrayOutputStream in = new ByteArrayOutputStream();
        in.write(ControlProtocol.greeting(ControlProtocol.VERSION));
        for (ControlProtocol.Out r : requests) {
            r.frame(in);
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ProcessHost.serve(new ByteArrayInputStream(in.toByteArray()), out, jar, IDENTITY);
        InputStream answers = new ByteArrayInputStream(out.toByteArray());
        assertArrayEquals(ControlProtocol.greeting(ControlProtocol.VERSION), answers.readNBytes(4));
        List<byte[]> frames = new ArrayList<>();
        for (byte[] f = ControlProtocol.readFrame(answers); f != null; f = ControlProtocol.readFrame(answers)) {
            frames.add(f);
        }
        return frames;
    }

    private static String failure(byte[] answer) {
        ControlProtocol.In in = new ControlProtocol.In(answer);
        assertEquals(ControlProtocol.FAILED, in.u8());
        String line = in.string();
        in.end();
        return line;
    }

    @Test
    void theHostFailsWhatItCannotReadAndStaysInStep() throws IOException {
        Path jar = scriptedJar(dir);
        List<byte[]> answers = serve(jar,
                new ControlProtocol.Out().u8(0x7E),
                new ControlProtocol.Out().u8(ControlProtocol.TICK_ONCE).i32(5),
                new ControlProtocol.Out().u8(ControlProtocol.DESCRIBE).u8(0),
                new ControlProtocol.Out().u8(ControlProtocol.TICK_ONCE).i64(5),
                new ControlProtocol.Out().u8(ControlProtocol.STOP),
                new ControlProtocol.Out().u8(ControlProtocol.DESCRIBE));
        assertEquals(6, answers.size());
        assertEquals("java.lang.IllegalStateException: unknown opcode 0x7E", failure(answers.get(0)));
        assertEquals("the request tickOnce does not parse: needs 8 more bytes at 1 of 5", failure(answers.get(1)));
        assertEquals("the request describe does not parse: 1 bytes too many", failure(answers.get(2)));
        assertEquals("java.lang.IllegalStateException: init first", failure(answers.get(3)));
        assertArrayEquals(new byte[] {ControlProtocol.OK}, answers.get(4), "a stop with nothing running");
        assertEquals(ControlProtocol.OK, answers.get(5)[0], "the host answers on after the failures");
    }

    @Test
    void theHostLeavesAHandshakeThatIsNotTheProtocols() throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int status = ProcessHost.serve(new ByteArrayInputStream(ControlProtocol.greeting(ControlProtocol.VERSION + 1)), out,
                scriptedJar(dir), IDENTITY);
        assertEquals(2, status);
        assertArrayEquals(ControlProtocol.greeting(ControlProtocol.VERSION), out.toByteArray(), "its own version, for the harness to name");
        assertEquals(1, ProcessHost.serve(new ByteArrayInputStream(ControlProtocol.greeting(ControlProtocol.VERSION)),
                new ByteArrayOutputStream(), scriptedJar(dir), IDENTITY), "requests that end without a close");
    }

    @Test
    void aMapIsWrittenInItsKeysByteOrderAndReadOnlySo() {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        Map<String, String> m = Map.of("b", "2", "a", "1", "B", "0");
        ControlProtocol.Out out = new ControlProtocol.Out().map(m);
        try {
            out.frame(bytes);
        } catch (IOException e) {
            throw new AssertionError(e);
        }
        byte[] framed = bytes.toByteArray();
        byte[] body = java.util.Arrays.copyOfRange(framed, 4, framed.length);
        assertArrayEquals(new byte[] {0, 0, 0, 3, 0, 0, 0, 1, 'B', 0, 0, 0, 1, '0', 0, 0, 0, 1, 'a', 0, 0, 0, 1, '1', 0, 0, 0, 1, 'b', 0, 0, 0, 1, '2'},
                body);
        assertEquals(new TreeMap<>(m), new ControlProtocol.In(body).map());
        byte[] unordered = {0, 0, 0, 2, 0, 0, 0, 1, 'b', 0, 0, 0, 0, 0, 0, 0, 1, 'a', 0, 0, 0, 0};
        ControlProtocol.Malformed e = assertThrows(ControlProtocol.Malformed.class, () -> new ControlProtocol.In(unordered).map());
        assertTrue(e.getMessage().contains("the map's key a after b"), e.getMessage());
    }

    /**
     * {@code ControlTranscriptTest <vectors dir>} writes the crate's vectors from a conversation held now;
     * {@code --host <jar> <requests> <answers>} is the host of that conversation, which keeps both sides as files.
     */
    public static void main(String[] argv) throws IOException {
        if (argv.length == 4 && argv[0].equals("--host")) {
            host(Path.of(argv[1]), Path.of(argv[2]), Path.of(argv[3]));
            return;
        }
        Path to = Files.createDirectories(Path.of(argv[0]));
        Path work = Files.createTempDirectory("control-transcript-");
        byte[][] sides = converse(work);
        Files.write(to.resolve("session.requests.bin"), sides[0]);
        Files.write(to.resolve("session.answers.bin"), sides[1]);
        System.out.println("wrote " + sides[0].length + " B of requests and " + sides[1].length + " B of answers to " + to);
    }

    private static void host(Path jar, Path requests, Path answers) throws IOException {
        OutputStream asked = Files.newOutputStream(requests);
        OutputStream answered = Files.newOutputStream(answers);
        InputStream in = new FilterInputStream(new FileInputStream(FileDescriptor.in)) {
            @Override
            public int read() throws IOException {
                int b = super.read();
                if (b >= 0) {
                    asked.write(b);
                }
                return b;
            }

            @Override
            public int read(byte[] to, int off, int len) throws IOException {
                int n = super.read(to, off, len);
                if (n > 0) {
                    asked.write(to, off, n);
                }
                return n;
            }
        };
        OutputStream out = new FilterOutputStream(new FileOutputStream(FileDescriptor.out)) {
            @Override
            public void write(int b) throws IOException {
                super.write(b);
                answered.write(b);
            }

            @Override
            public void write(byte[] from, int off, int len) throws IOException {
                super.out.write(from, off, len);
                answered.write(from, off, len);
            }
        };
        System.setOut(System.err);
        int status = ProcessHost.serve(in, out, jar, IDENTITY);
        asked.close();
        answered.close();
        System.exit(status);
    }
}
