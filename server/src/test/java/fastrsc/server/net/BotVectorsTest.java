package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;
import org.junit.jupiter.api.Test;

/**
 * The parity vectors the Rust bot transport ({@code rust/botlink}, {@code rust/bot-transport}) is held to: the wire's
 * frames as {@link BotWire} writes and reads them, the switches as {@link BotSettings} reads them, an OPEN's login packet,
 * the account's name, the login codes, the families and a bucket as {@link BotTransport} has them, and transcripts of
 * links on scripted pipes: every byte a client sent, each frame the link wrote, what its worlds were handed and what it
 * logged. Each set is made here from fixed inputs, a line a step, its fields tab-separated, bytes and text in hex, and
 * held to its file under {@code rust/botlink/tests/vectors} or {@code rust/bot-transport/tests/vectors}; what this makes
 * is always written to {@code build/vectors-made}, to copy over the files when they are meant to change.
 */
class BotVectorsTest {

    private static final Path WIRE = Path.of("../rust/botlink/tests/vectors");
    private static final Path TRANSPORT = Path.of("../rust/bot-transport/tests/vectors");
    private static final Path MADE = Path.of("build/vectors-made");
    private static final HexFormat HEX = HexFormat.of();
    private static final String SESSION = "Abcdefghij0123456789";

    private static void check(Path frozenIn, String name, StringBuilder out) throws IOException {
        byte[] made = out.toString().getBytes(StandardCharsets.UTF_8);
        Path now = Files.createDirectories(MADE).resolve(name);
        Files.write(now, made);
        Path frozen = frozenIn.resolve(name);
        assertTrue(Files.isRegularFile(frozen), frozen + " is missing: " + now + " is what this code makes");
        assertTrue(Arrays.equals(made, Files.readAllBytes(frozen)), frozen + " is not what this code makes now, " + now);
    }

    private static void line(StringBuilder out, String... fields) {
        synchronized (out) {
            out.append(String.join("\t", fields)).append('\n');
        }
    }

    private static String hex(byte[] b) {
        return HEX.formatHex(b);
    }

    private static String hex(String s) {
        return HEX.formatHex(s.getBytes(StandardCharsets.UTF_8));
    }

    private static byte[] bytes(BotWire.Out o) {
        return Arrays.copyOf(o.array(), o.size());
    }

    private static byte[] unhex(String s) {
        return HEX.parseHex(s);
    }

    // ---- the wire ----

    /** A buffer written by {@code ops}: {@code u8:N}, {@code uv:N}, {@code i64:N}, {@code raw:HEX}, {@code bytes:HEX}, {@code str:HEX}. */
    private static BotWire.Out write(String ops) {
        BotWire.Out o = new BotWire.Out(4);
        for (String op : ops.isEmpty() ? new String[0] : ops.split(" ")) {
            String arg = op.substring(op.indexOf(':') + 1);
            switch (op.substring(0, op.indexOf(':'))) {
                case "u8" -> o.u8(Integer.parseInt(arg));
                case "uv" -> o.uv(Long.parseLong(arg));
                case "i64" -> o.i64(Long.parseLong(arg));
                case "raw" -> o.raw(unhex(arg), 0, unhex(arg).length);
                case "bytes" -> o.bytes(unhex(arg));
                case "str" -> o.str(new String(unhex(arg), StandardCharsets.UTF_8));
                default -> throw new IllegalArgumentException(op);
            }
        }
        return o;
    }

    /**
     * What {@code ops} read of {@code payload}: {@code u8}, {@code uv}, {@code uvInt:MAX}, {@code i64}, {@code bytes:MAX},
     * {@code str:MAX}, {@code more}, {@code rest}; a refusal ends it, as {@code !code:message}.
     */
    private static String read(byte[] payload, String ops) {
        BotWire.In in = new BotWire.In(payload);
        List<String> out = new ArrayList<>();
        try {
            for (String op : ops.split(" ")) {
                int colon = op.indexOf(':');
                int max = colon < 0 ? 0 : Integer.parseInt(op.substring(colon + 1));
                switch (colon < 0 ? op : op.substring(0, colon)) {
                    case "u8" -> out.add(String.valueOf(in.u8()));
                    case "uv" -> out.add(String.valueOf(in.uv()));
                    case "uvInt" -> out.add(String.valueOf(in.uvInt(max)));
                    case "i64" -> out.add(String.valueOf(in.i64()));
                    case "bytes" -> out.add("x" + hex(in.bytes(max)));
                    case "str" -> out.add("s" + hex(in.str(max)));
                    case "more" -> out.add(String.valueOf(in.more()));
                    case "rest" -> out.add("x" + hex(in.rest()));
                    default -> throw new IllegalArgumentException(op);
                }
            }
        } catch (BotWire.ProtocolException e) {
            out.add("!" + e.code + ":" + hex(e.getMessage()));
        } catch (RuntimeException e) {
            out.add("!other:" + e.getClass().getSimpleName());
        }
        return String.join(" ", out);
    }

    /** Every frame of {@code stream} until its end or a refusal. */
    private static String frames(byte[] stream, int max) {
        ByteArrayInputStream in = new ByteArrayInputStream(stream);
        List<String> out = new ArrayList<>();
        try {
            for (BotWire.Frame f; (f = BotWire.read(in, max)) != null;) {
                out.add("f:" + f.head() + ":" + hex(f.payload()) + ":" + (f.data() ? 1 : 0) + ":" + f.channel() + ":" + f.type());
            }
            out.add("end");
        } catch (BotWire.ProtocolException e) {
            out.add("!p:" + e.code + ":" + hex(e.getMessage()));
        } catch (EOFException e) {
            out.add("!eof:" + hex(e.getMessage()));
        } catch (IOException | RuntimeException e) {
            out.add("!other:" + e.getClass().getSimpleName());
        }
        return String.join(" ", out);
    }

    /** Frames by {@code spec}: {@code d:CHANNEL:HEX} a DATA frame, {@code c:TYPE:HEX} a control frame. */
    private static BotWire.Out build(String spec) {
        BotWire.Out o = new BotWire.Out(4);
        for (String f : spec.split(" ")) {
            String[] p = f.split(":", -1);
            byte[] b = unhex(p[2]);
            if (p[0].equals("d")) {
                o.data(Integer.parseInt(p[1]), b, 0, b.length);
            } else {
                o.frame(BotWire.control(Integer.parseInt(p[1])), new BotWire.Out(4).raw(b, 0, b.length));
            }
        }
        return o;
    }

    @Test
    void the_wire() throws Exception {
        StringBuilder out = new StringBuilder();
        line(out, "const", "PREAMBLE", hex(BotWire.PREAMBLE));
        Map<String, Integer> consts = new LinkedHashMap<>();
        consts.put("PROTOCOL", BotWire.PROTOCOL);
        consts.put("MAX_FRAME", BotWire.MAX_FRAME);
        consts.put("ZSTD", BotWire.ZSTD);
        consts.put("MIN_WINDOW_LOG", BotWire.MIN_WINDOW_LOG);
        consts.put("MAX_WINDOW_LOG", BotWire.MAX_WINDOW_LOG);
        consts.put("HELLO", BotWire.HELLO);
        consts.put("WELCOME", BotWire.WELCOME);
        consts.put("OPEN", BotWire.OPEN);
        consts.put("OPENED", BotWire.OPENED);
        consts.put("CLOSE", BotWire.CLOSE);
        consts.put("CLOSED", BotWire.CLOSED);
        consts.put("BATCH", BotWire.BATCH);
        consts.put("PING", BotWire.PING);
        consts.put("PONG", BotWire.PONG);
        consts.put("ERROR", BotWire.ERROR);
        consts.put("ACK", BotWire.ACK);
        consts.put("ACK_WANTED", BotWire.ACK_WANTED);
        consts.put("REATTACH_ONLY", BotWire.REATTACH_ONLY);
        consts.put("OK", BotWire.OK);
        consts.put("REFUSED", BotWire.REFUSED);
        consts.put("NOT_YOURS", BotWire.NOT_YOURS);
        consts.put("BOT_LIMIT", BotWire.BOT_LIMIT);
        consts.put("THROTTLED", BotWire.THROTTLED);
        consts.put("NOT_TAKEN", BotWire.NOT_TAKEN);
        consts.put("NO_WORLD", BotWire.NO_WORLD);
        consts.put("BY_SERVER", BotWire.BY_SERVER);
        consts.put("ANSWER", BotWire.ANSWER);
        consts.put("LINK_RULES", BotWire.LINK_RULES);
        consts.put("TAKEN_OVER", BotWire.TAKEN_OVER);
        consts.put("BAD_PREAMBLE", BotWire.BAD_PREAMBLE);
        consts.put("UNSUPPORTED", BotWire.UNSUPPORTED);
        consts.put("PROTOCOL_ERROR", BotWire.PROTOCOL_ERROR);
        consts.put("TOO_LONG", BotWire.TOO_LONG);
        consts.put("QUEUE_BOUND", BotWire.QUEUE_BOUND);
        consts.put("TOO_MANY", BotWire.TOO_MANY);
        consts.put("STOPPING", BotWire.STOPPING);
        consts.put("BANNED", BotWire.BANNED);
        consts.put("TLS_REQUIRED", BotWire.TLS_REQUIRED);
        consts.put("COMPRESSION_REQUIRED", BotWire.COMPRESSION_REQUIRED);
        consts.put("SESSION_REJECTED", BotWire.SESSION_REJECTED);
        consts.forEach((name, value) -> line(out, "const", name, String.valueOf(value)));
        line(out, "const", "SUBPROTOCOL", hex(BotWire.SUBPROTOCOL));

        long[] values = {0, 1, 127, 128, 16_383, 16_384, 2_097_151, 2_097_152, Integer.MAX_VALUE, 1L << 31, 1L << 35, (1L << 56) - 1,
                1L << 56, 1L << 62, Long.MAX_VALUE, Long.MIN_VALUE, -1, -2};
        for (long v : values) {
            line(out, "out", "uv:" + v, hex(bytes(write("uv:" + v))));
        }
        for (String ops : List.of("", "u8:0", "u8:255 u8:128", "i64:0", "i64:-1", "i64:" + Long.MIN_VALUE, "i64:72623859790382856",
                "raw:", "raw:0001ff", "bytes:", "bytes:616263", "bytes:" + "ab".repeat(200), "str:", "str:" + hex("test/1"),
                "str:" + hex("Zo\u00eb \u20ac \uD83D\uDE00"),
                "uv:2 uv:0 str:" + hex("kimchi") + " uv:2 uv:1 uv:2 uv:256 uv:1048576 uv:32 uv:15 uv:30 bytes:000313",
                "str:" + hex("test/1") + " str:" + hex(SESSION) + " uv:1 u8:20", "uv:7 u8:2 u8:3 uv:1000")) {
            line(out, "out", ops, hex(bytes(write(ops))));
        }
        for (int type : new int[] {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 63, 64, 99, 1 << 20}) {
            line(out, "control", String.valueOf(type), String.valueOf(BotWire.control(type)));
        }
        for (int head : new int[] {0, 1, 2, 126, 127, 128, 300, BotWire.control(BotWire.ERROR), Integer.MAX_VALUE, -1}) {
            for (String body : List.of("", "07", "00".repeat(127), "5a".repeat(128), "c3".repeat(16384))) {
                byte[] b = unhex(body);
                line(out, "frame", String.valueOf(head), body, hex(bytes(new BotWire.Out(1).frame(head, new BotWire.Out(1).raw(b, 0, b.length)))));
            }
        }
        for (int channel : new int[] {0, 1, 63, 64, 8191, 8192, Integer.MAX_VALUE >> 1, Integer.MAX_VALUE, -1}) {
            for (String body : List.of("", "010203", "ee".repeat(300))) {
                byte[] b = unhex(body);
                line(out, "data", String.valueOf(channel), body, hex(bytes(new BotWire.Out(1).data(channel, b, 0, b.length))));
            }
        }
        String[][] drops = {
                {"d:7:0102 d:8:03 c:3:0700 d:7: d:7:" + "aa".repeat(200) + " c:6:05 d:70:0707", "7"},
                {"d:7:0102 d:8:03 c:3:0700", "9"},
                {"d:0:00 d:0:01 d:0:02", "0"},
                {"c:5:0302 d:64:" + "11".repeat(130) + " d:1:22 d:64:33 c:6:00", "64"},
                {"d:3:0102", "3"},
                {"c:6:00", "3"},
                {"d:1:01 d:1073741823:02 d:2:03", "1073741823"},
        };
        for (String[] d : drops) {
            BotWire.Out o = build(d[0]);
            String before = hex(bytes(o));
            int dropped = o.dropData(Integer.parseInt(d[1]));
            line(out, "drop", d[0], d[1], before, hex(bytes(o)), String.valueOf(dropped));
        }

        for (long v : values) {
            line(out, "in", hex(bytes(write("uv:" + v))), "uv more", read(bytes(write("uv:" + v)), "uv more"));
        }
        String[][] reads = {
                {"", "more u8"},
                {"80", "uv"},
                {"8080808080808080808080", "uv"},
                {"ffffffffffffffffff7f", "uv more"},
                {"80808080808080808002", "uv more"},
                {"ffffffffffffffffffff01", "uv more"},
                {hex(bytes(write("uv:100"))), "uvInt:100 more"},
                {hex(bytes(write("uv:100"))), "uvInt:99"},
                {hex(bytes(write("uv:-1"))), "uvInt:2147483647"},
                {hex(bytes(write("uv:2147483648"))), "uvInt:2147483647"},
                {hex(bytes(write("uv:2147483647"))), "uvInt:2147483647 more"},
                {hex(bytes(write("uv:1073741824"))), "uvInt:1073741823"},
                {"0102030405060708", "i64 more"},
                {"ffffffffffffffff", "i64"},
                {"8000000000000000ff", "i64 more u8 more"},
                {"01020304050607", "i64"},
                {"03616263", "bytes:10 more"},
                {"03616263", "bytes:2"},
                {"03616263", "bytes:3"},
                {"0a01", "bytes:100"},
                {"00", "bytes:0 more"},
                {"00", "str:0 more"},
                {hex(bytes(write("str:" + hex("Zo\u00eb \u20ac \uD83D\uDE00")))), "str:64 more"},
                {"03e282", "str:8"},
                {"02c0af", "str:8"},
                {"03eda080", "str:8"},
                {"05f888808080", "str:8"},
                {"04f0288c28", "str:8"},
                {"06e282ace28241", "str:8"},
                {"04f09f9841", "str:8"},
                {"01ff", "str:8"},
                {"03410042", "str:8"},
                {"07" + hex("test/1") + "00" + "14" + hex(SESSION) + "0114", "u8 uv str:10 more"},
                {hex(bytes(write("str:" + hex("test/1") + " str:" + hex(SESSION) + " uv:1 u8:20"))), "str:256 str:64 more uv u8 more"},
                {hex(bytes(write("str:" + hex("test/1") + " str:" + hex(SESSION)))), "str:256 str:64 more"},
                {hex(bytes(write("uv:3 uv:1 uv:10010 str:" + hex("Some Bot") + " i64:42 bytes:0102"))),
                        "uvInt:1073741823 uvInt:2147483647 uvInt:2147483647 str:64 i64 bytes:1024 more"},
                {"0102030405", "u8 rest more rest"},
                {"41" + hex("a".repeat(65)), "str:64"},
        };
        for (String[] r : reads) {
            line(out, "in", r[0], r[1], read(unhex(r[0]), r[1]));
        }

        BotWire.Out three = new BotWire.Out(16);
        three.data(0, new byte[] {1, 2, 3}, 0, 3);
        three.data(64, new byte[] {4}, 0, 1);
        three.frame(BotWire.control(BotWire.PING), new BotWire.Out(4).uv(300));
        String[][] streams = {
                {String.valueOf(BotWire.MAX_FRAME), hex(bytes(three))},
                {String.valueOf(BotWire.MAX_FRAME), ""},
                {String.valueOf(BotWire.MAX_FRAME), hex(bytes(new BotWire.Out(8).uv(0).uv(BotWire.MAX_FRAME + 1)))},
                {"5", "00050102030405" + "00060102030405"},
                {"0", "0000" + "0300" + "000100"},
                {String.valueOf(BotWire.MAX_FRAME), hex(bytes(new BotWire.Out(8).uv(0).uv(5).u8(1)))},
                {String.valueOf(BotWire.MAX_FRAME), "02"},
                {String.valueOf(BotWire.MAX_FRAME), "80"},
                {String.valueOf(BotWire.MAX_FRAME), "0280"},
                {String.valueOf(BotWire.MAX_FRAME), hex(bytes(new BotWire.Out(8).uv(1L << 31).uv(0)))},
                {String.valueOf(BotWire.MAX_FRAME), hex(bytes(new BotWire.Out(8).uv(Integer.MAX_VALUE).uv(1).u8(9)))},
                {String.valueOf(BotWire.MAX_FRAME), hex(bytes(new BotWire.Out(8).uv(Integer.MAX_VALUE - 1).uv(1).u8(9)))},
                {String.valueOf(BotWire.MAX_FRAME), "80808080808080808080" + "0100"},
                {String.valueOf(BotWire.MAX_FRAME), "00" + "80808080808080808080" + "01"},
                {String.valueOf(BotWire.MAX_FRAME), "00" + "ffffffffffffffffff01"},
                {String.valueOf(BotWire.MAX_FRAME), "00" + "83808080808080808001" + "0a0b0c" + "0000"},
                {String.valueOf(BotWire.MAX_FRAME), hex(bytes(new BotWire.Out(8).uv(-2).uv(1).u8(9).uv(-1).uv(0)))},
                {String.valueOf(BotWire.MAX_FRAME), hex(bytes(new BotWire.Out(8).uv(1L << 62).uv(0)))},
                {"1048576", "0b" + "0102" + "0d" + "00"},
        };
        for (String[] s : streams) {
            line(out, "read", s[0], s[1], frames(unhex(s[1]), Integer.parseInt(s[0])));
        }
        check(WIRE, "bot-wire.tsv", out);
    }

    // ---- the switches ----

    private static Map<String, String> lines(String text) {
        Map<String, String> m = new LinkedHashMap<>();
        for (String l : text.isEmpty() ? new String[0] : text.split("\n")) {
            m.put(l.substring(0, l.indexOf('=')), l.substring(l.indexOf('=') + 1));
        }
        return m;
    }

    private static ConfSettings conf(String text) {
        return ConfSettings.empty().override(lines(text));
    }

    private static String settings(BotSettings s) {
        return String.join(",", String.valueOf(s.enabled()), String.valueOf(s.port()), String.valueOf(s.maxChannels()),
                String.valueOf(s.opensInFlight()), String.valueOf(s.openBurst()), String.valueOf(s.openRefill()),
                String.valueOf(s.maxPlayersPerIp()), String.valueOf(s.maxLinksPerIp()), String.valueOf(s.maxPendingPerIp()),
                String.valueOf(s.handshakeBurst()), String.valueOf(s.handshakesPerSecond()), String.valueOf(s.heartbeatSeconds()),
                String.valueOf(s.queueKibPerPlayer()), String.join("|", s.exemptHosts()), String.valueOf(s.compression()),
                String.valueOf(s.zstdLevel()), String.valueOf(s.maxBrowserLinksPerIp()), String.valueOf(s.upstreamWebSocket()),
                String.valueOf(s.maxDeflateLinks()), String.valueOf(s.endpointPort()), String.valueOf(s.endpointName()));
    }

    @Test
    void the_switches() throws Exception {
        StringBuilder out = new StringBuilder();
        line(out, "off", settings(BotSettings.OFF));
        List<String> confs = new ArrayList<>(List.of("", "fastrsc_websocket=true", "fastrsc_websocket= TRUE ", "fastrsc_websocket=False",
                "fastrsc_websocket=yes", "fastrsc_websocket=", "fastrsc_websocket=   ", "bot_transport_port=43700",
                "fastrsc_websocket=true\nbot_transport_port=43700", "fastrsc_websocket=true\nbot_transport_port= 12 ",
                "fastrsc_websocket=true\nbot_transport_port=+12", "fastrsc_websocket=true\nbot_transport_port=1 2",
                "fastrsc_websocket=true\nbot_transport_port=abc", "fastrsc_websocket=true\nbot_transport_port=12.0",
                "fastrsc_websocket=true\nbot_transport_port=99999999999", "fastrsc_websocket=true\nbot_transport_port=-0",
                "fastrsc_websocket=true\nbot_transport_port=\t7\t", "bot_transport_max_channels=\u0663",
                "bot_transport_max_channels= x ", "bot_transport_max_queued_mib=256", "bot_transport_hold_seconds=15",
                "bot_transport=true", "ws_bot_links_only=true", "bot_transport=", "bot_transport_hold_seconds=15\nbot_transport=true",
                "fastrsc_websocket=true\nbot_transport_port=43700\nbot_transport_exempt_hosts=203.0.113.7, 198.51.100.1",
                "bot_transport_exempt_hosts=example.com", "bot_transport_exempt_hosts=::1", "bot_transport_exempt_hosts=2001:db8::1 10.0.0.1",
                "bot_transport_exempt_hosts=2001:DB8:0:0:0:0:0:1,::", "bot_transport_exempt_hosts=::ffff:102:304",
                "bot_transport_exempt_hosts=1:2", "bot_transport_exempt_hosts=,, ,", "bot_transport_exempt_hosts=127.0.0.1\t10.0.0.2",
                "bot_transport_exempt_hosts=0x10", "bot_transport_exempt_hosts=10.0.0.1;10.0.0.2", "bot_transport_exempt_hosts=",
                "bot_transport_exempt_hosts= 10.1.2.3 ", "bot_transport_exempt_hosts=10.0.0.1,example.com",
                "bot_transport_exempt_hosts=[::1]", "bot_transport_exempt_hosts=::1%1", "bot_transport_exempt_hosts=1.2.3.4,1.2.3.4",
                "bot_transport_compression=off", "bot_transport_compression=OFF", "bot_transport_compression= Required ",
                "bot_transport_compression=zstd", "bot_transport_compression=", "bot_transport_compression=ZSTD On",
                "bot_transport_compression=off\nbot_transport_zstd_level=3", "max_connections_per_ip=50", "max_connections_per_ip=0",
                "max_connections_per_ip=-5", "max_connections_per_ip=70000", "max_connections_per_ip=abc",
                "max_connections_per_ip=50\nbot_transport_max_browser_links_per_ip=3", "bot_transport_max_browser_links_per_ip=0",
                "max_connections_per_ip=abc\nbot_transport_max_browser_links_per_ip=3", "upstream_websocket=false",
                "upstream_websocket=no", "fastrsc_websocket=true\nupstream_websocket=false",
                "fastrsc_websocket=true\nupstream_websocket=false\nws_server_path=/ws/1", "ws_server_path=/ws/1",
                "fastrsc_websocket=true\nupstream_websocket=false\nws_server_port=43491",
                "fastrsc_websocket_port=43490\nfastrsc_websocket_name=radium-1", "fastrsc_websocket_name=radium-1",
                "fastrsc_websocket=true\nfastrsc_websocket_port=43490", "fastrsc_websocket=true\nfastrsc_websocket_name=radium-1",
                "fastrsc_websocket=true\nfastrsc_websocket_port=70000\nfastrsc_websocket_name=radium-1",
                "fastrsc_websocket=true\nfastrsc_websocket_port=43490\nfastrsc_websocket_name= radium-1 ",
                "fastrsc_websocket=true\nfastrsc_websocket_port=43490\nfastrsc_websocket_name=   ",
                "bot_transport_port=43700\nupstream_websocket=false\nfastrsc_websocket_port=1"));
        for (String name : List.of("Radium", "radium/1", "-radium", "radium-", "a".repeat(33), "a".repeat(32), "1 2", "a", "a-b", "ab",
                "a--b", "9", "\u00e9")) {
            confs.add("fastrsc_websocket=true\nfastrsc_websocket_port=43490\nfastrsc_websocket_name=" + name);
        }
        Object[][] bounds = {{"bot_transport_port", 0, 65535}, {"fastrsc_websocket_port", 0, 65535},
                {"bot_transport_max_channels", 1, 1 << 16}, {"bot_transport_opens_in_flight", 1, 1 << 16},
                {"bot_transport_open_burst", 1, 1 << 20}, {"bot_transport_open_refill", 1, 1 << 20},
                {"bot_transport_max_players_per_ip", 1, 1 << 20}, {"bot_transport_max_links_per_ip", 1, 1 << 16},
                {"bot_transport_max_pending_per_ip", 1, 1 << 16}, {"bot_transport_handshakes_per_ip", 1, 1 << 16},
                {"bot_transport_handshakes_per_second", 1, 1 << 20}, {"bot_transport_heartbeat_seconds", 1, 600},
                {"bot_transport_queue_kib_per_player", 1, 1 << 20}, {"bot_transport_zstd_level", -7, 19},
                {"bot_transport_max_browser_links_per_ip", 1, 1 << 16}, {"bot_transport_max_deflate_links", 0, 1 << 20}};
        for (Object[] b : bounds) {
            int min = (Integer) b[1];
            int max = (Integer) b[2];
            for (int v : new int[] {min - 1, min, max, max + 1}) {
                confs.add("fastrsc_websocket=true\nfastrsc_websocket_name=w\n" + b[0] + "=" + v
                        + (b[0].equals("fastrsc_websocket_port") ? "" : "\nfastrsc_websocket_port=9"));
            }
        }
        for (String c : confs) {
            try {
                line(out, "read", hex(c), "ok", settings(BotSettings.read(conf(c))));
            } catch (ConfigException e) {
                line(out, "read", hex(c), "err", hex(e.getMessage()));
            } catch (RuntimeException e) {
                line(out, "read", hex(c), "other", e.getClass().getSimpleName());
            }
        }
        String[][] overrides = {
                {"fastrsc_websocket=true\nupstream_websocket=false", "fastrsc_websocket=true\nupstream_websocket=false\nws_server_port=43491"},
                {"fastrsc_websocket=true\nupstream_websocket=false", "fastrsc_websocket=true\nupstream_websocket=false"},
                {"ws_server_path=/ws/1", "ws_server_port=43491"},
                {"fastrsc_websocket=true\nupstream_websocket=false", ""},
        };
        for (String[] o : overrides) {
            BotSettings s = BotSettings.read(conf(o[0]));
            try {
                BotSettings.checkOverrides(lines(o[1]), s);
                line(out, "overrides", hex(o[0]), hex(o[1]), "ok", "");
            } catch (ConfigException e) {
                line(out, "overrides", hex(o[0]), hex(o[1]), "err", hex(e.getMessage()));
            }
        }
        BotSettings required = BotSettings.OFF;
        BotSettings off = BotSettings.read(conf("bot_transport_compression=off"));
        for (String host : List.of("203.0.113.7", "2001:db8:0:0:0:0:0:0", "127.0.0.1", "127.3.0.1", "0:0:0:0:0:0:0:1", "::1", "",
                "localhost", "127.1", "::ffff:127.0.0.1", "[::1]", "0:0:0:0:0:0:0:0", "10.0.0.1", "2130706433", "::ffff:7f00:1",
                "127.0.0.1 ", "1.2.3", "256.0.0.1", "fe80:0:0:0:0:0:0:1")) {
            line(out, "required", hex(host), String.valueOf(required.compressionRequired(host)), String.valueOf(off.compressionRequired(host)));
        }
        BotSettings exempting = BotSettings.read(conf("bot_transport_exempt_hosts=203.0.113.7 2001:db8::1"));
        for (String host : List.of("203.0.113.7", "127.0.0.1", "0:0:0:0:0:0:0:1", "203.0.113.8", "2001:db8:0:0:0:0:0:1",
                "2001:db8:0:0:0:0:0:0", "::1", "127.0.0.2", "")) {
            line(out, "exempt", hex(host), String.valueOf(exempting.exempt(host)), String.valueOf(BotSettings.OFF.exempt(host)));
        }
        line(out, "path", hex("radium-1"), hex(BotSettings.endpointPath("radium-1")));
        check(TRANSPORT, "bot-settings.tsv", out);
    }

    // ---- what the transport works out ----

    /** {@code ops} on a bucket, each {@code t}ake, {@code i}dle or {@code g}ive, all within half a millisecond: their answers. */
    private static String bucket(double burst, double refill, String ops) {
        for (int attempt = 0; attempt < 100_000; attempt++) {
            List<String> out = new ArrayList<>();
            long started = System.nanoTime();
            BotTransport.Bucket b = new BotTransport.Bucket(burst, refill);
            for (String op : ops.split(",")) {
                switch (op) {
                    case "t" -> out.add(String.valueOf(b.take()));
                    case "i" -> out.add(String.valueOf(b.idle()));
                    case "g" -> {
                        b.give();
                        out.add("-");
                    }
                    default -> throw new IllegalArgumentException(op);
                }
            }
            if (System.nanoTime() - started < 500_000) {
                return String.join(",", out);
            }
        }
        throw new AssertionError("no run of " + ops + " within half a millisecond");
    }

    private static String takeUp(boolean publicOnly, String link, String channel) {
        try {
            return String.valueOf(BotTransport.mayTakeUp(publicOnly, link, channel));
        } catch (RuntimeException e) {
            return "!" + e.getClass().getSimpleName();
        }
    }

    @Test
    void what_the_transport_works_out() throws Exception {
        StringBuilder out = new StringBuilder();
        byte[] big = new byte[1024];
        for (int i = 0; i < big.length; i++) {
            big[i] = (byte) (i * 31);
        }
        Object[][] logins = {{10010, "Some Bot", SESSION, 42L, new byte[0]}, {10009, "x", SESSION, 0L, new byte[0]},
                {10069, "y", "tok", -1L, new byte[] {1, 2, 3}}, {10070, "y", "tok", 1L, new byte[] {1, 2, 3}},
                {235, "old", "", Long.MIN_VALUE, new byte[0]}, {10010, "Zo\u00eb \u20ac \uD83D\uDE00", "t\u00f8k\u0100", 7L, new byte[] {9}},
                {10010, "", "", 0L, new byte[0]}, {19999, "a".repeat(64), SESSION, Long.MAX_VALUE, big}, {38, "retro", SESSION, 5L, big},
                {-1, "n", "p", 2L, new byte[0]}};
        for (Object[] l : logins) {
            byte[] frame = BotTransport.loginFrame((Integer) l[0], (String) l[1], (String) l[2], (Long) l[3], (byte[]) l[4]);
            line(out, "login", String.valueOf(l[0]), hex((String) l[1]), hex((String) l[2]), String.valueOf(l[3]), hex((byte[]) l[4]), hex(frame));
        }
        for (String name : List.of("Some_Bot", "a\nb", "a\rb", "  Lead  ", "a,b", " a, b", "a,\tb", "a\tb", "A=B", "x\u00e9y", "\uD83D\uDE00z",
                "a,,  b", "", "   ", "a.b-c", "a, b ,c", "a\u000bb", "a,\u000bb", "a,\fb", "\u0130stanbul", "QWERTY uiop 0123456789",
                ",", ", ", " ,", "a,\u00a0b", "a,\u2003b", "\t\tx", "x,\t", "x, ,y", "=,=", "abcdefghijklmnopqrstu", "a\u0000b")) {
            line(out, "sanitize", hex(name), hex(BotTransport.sanitize(name)));
        }
        for (int version : new int[] {-1, 0, 14, 38, 69, 92, 93, 115, 177, 204, 205, 235, 10010}) {
            List<String> codes = new ArrayList<>();
            for (int response = -1; response <= 110; response++) {
                codes.add(String.valueOf(BotTransport.code(version, response)));
            }
            line(out, "code", String.valueOf(version), String.join(",", codes));
        }
        List<String> hosts = List.of("203.0.113.7", "10.0.0.1", "127.0.0.1", "2001:db8:0:0:0:0:0:0", "fd00:0:0:0:0:0:0:0", "", "garbage",
                "8.8.8.8", "192.168.1.1", "169.254.1.1", "100.64.0.1", "2a01:4f8:1:2:0:0:0:0", "0:0:0:0:0:0:0:1");
        for (String a : hosts) {
            for (String b : hosts) {
                line(out, "takeup", hex(a), hex(b), takeUp(true, a, b), takeUp(false, a, b));
            }
        }
        List<Integer> versions = new ArrayList<>();
        for (int v = -1; v <= 300; v++) {
            versions.add(v);
        }
        versions.addAll(List.of(9999, 10000, 10001, 10002, 10009, 10010, 10069, 19998, 19999, 20000, 20001, Integer.MAX_VALUE,
                Integer.MIN_VALUE));
        for (int v : versions) {
            ClientProfile.Family f = ClientProfile.Family.of(v);
            line(out, "family", String.valueOf(v), f == null ? "null" : f.name(), f == null ? "null" : Codecs.channelFraming(f).name());
        }
        String[][] buckets = {{"2", "1", "i,t,i,t,t,g,t,t,i"}, {"1", "10", "t,t,t"}, {"3", "0.5", "t,t,t,t"}, {"1", "1", "g,i,t,t"},
                {"600", "10", "t,i,g,i"}, {"4", "1", "t,t,t,t,t,g,g,t,t,t"}, {"50", "50", "i,t,t"}};
        for (String[] b : buckets) {
            line(out, "bucket", b[0], b[1], b[2], bucket(Double.parseDouble(b[0]), Double.parseDouble(b[1]), b[2]));
        }
        check(TRANSPORT, "bot-transport.tsv", out);
    }

    // ---- links on scripted pipes ----

    /** A link's pipe: what the script hands it to read, each write it made, and whether its reader waits for more. */
    private static final class ScriptPipe implements BotLink.Pipe {
        final BlockingQueue<byte[]> toRead = new LinkedBlockingQueue<>();
        final List<BotWire.Frame> written = new CopyOnWriteArrayList<>();
        final Semaphore idle = new Semaphore(0);
        private final ByteArrayOutputStream writing = new ByteArrayOutputStream();
        private byte[] cur = new byte[0];
        private int at;
        volatile boolean closed;

        @Override
        public int read(byte[] buf, int off, int len) throws IOException {
            try {
                while (at >= cur.length) {
                    byte[] next = toRead.poll();
                    if (next == null) {
                        idle.release();
                        next = toRead.take();
                    }
                    cur = next;
                    at = 0;
                    if (cur.length == 0) {
                        return -1;
                    }
                }
            } catch (InterruptedException e) {
                throw new IOException(e);
            }
            int n = Math.min(len, cur.length - at);
            System.arraycopy(cur, at, buf, off, n);
            at += n;
            return n;
        }

        @Override
        public void write(byte[] b, int len) {
            writing.write(b, 0, len);
        }

        @Override
        public void flush() throws IOException {
            ByteArrayInputStream in = new ByteArrayInputStream(writing.toByteArray());
            writing.reset();
            for (BotWire.Frame f; (f = BotWire.read(in, Integer.MAX_VALUE)) != null;) {
                written.add(f);
            }
        }

        @Override
        public void close() {
            closed = true;
            toRead.add(new byte[0]);
        }
    }

    /** One transport, its worlds 1 and 2, and what they were handed and logged, a line each. */
    private static final class Stage implements AutoCloseable {
        final StringBuilder out;
        final List<String> events = new CopyOnWriteArrayList<>();
        final List<String> logs = new CopyOnWriteArrayList<>();
        final List<Connection> accepted = new CopyOnWriteArrayList<>();
        final AtomicInteger ordinals = new AtomicInteger(100);
        final BotTransport transport;
        final BotTransport.World one;
        final BotTransport.World two;
        /** What a reattach is answered with. */
        volatile boolean reattaches = true;
        private int nonce = 1_000_000;
        private int links;
        /** The link the lines from here on are of, as the last {@code link} or {@code on} line says. */
        private int current;
        private int eventsTold;
        private int logsTold;

        Stage(StringBuilder out, String name, boolean compression) {
            this.out = out;
            line(out, "case", name);
            BotSettings s = new BotSettings(true, 0, 4, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), compression, 1, 20, false, 1000);
            transport = new BotTransport(s, "kimchi");
            one = attach(1);
            two = attach(2);
        }

        private BotTransport.World attach(int number) {
            // A failing link's end names its ERROR or says that it was written, whichever of its reader and its writer
            // said so first: told here as ERROR alone, the frame before it saying which.
            return transport.attach(new TestHooks(l -> logs.add(l.replaceAll("link \\d+", "link #").replaceAll("after \\d+ s", "after # s")
                    .replaceAll("\\d+ KiB out", "# KiB out").replaceAll("last write \\d+ ms ago", "last write # ms ago")
                    .replaceAll(", a write under way \\d+ ms", "")
                    .replaceAll(" s: (?:its ERROR written|ERROR \\d+ .*?); (\\d+ channels,)", " s: ERROR; $1"))) {
                public int world() {
                    return number;
                }

                public byte[] configFrame() {
                    return new byte[] {0, 3, 19};
                }

                public void reattach(Connection c, Consumer<Boolean> done) {
                    events.add("reattach\t" + number + "\t" + c.ordinal());
                    done.accept(reattaches);
                }
            }, e -> {
                switch (e) {
                    case NetEvent.Accepted a -> {
                        accepted.add(a.connection());
                        events.add("accepted\t" + number + "\t" + a.connection().ordinal() + "\t" + hex(a.connection().toString())
                                + "\t" + hex(a.connection().hostAddress()) + "\t" + hex(a.connection().handshake().userAgent()));
                    }
                    case NetEvent.Read r -> events.add("read\t" + number + "\t" + r.connection().ordinal() + "\t" + r.frame().opcode() + "\t"
                            + hex(r.frame().payload()) + "\t" + r.frame().wireBytes() + "\t" + r.frame().joined() + "\t" + r.frame().length());
                    case NetEvent.Closed c -> events.add("closed\t" + number + "\t" + c.connection().ordinal());
                    default -> events.add("other");
                }
            }, ordinals::getAndIncrement);
        }

        /** The connection accepted with {@code ordinal}, or null with a line saying there is none. */
        Connection connection(int ordinal) {
            for (Connection c : accepted) {
                if (c.ordinal() == ordinal) {
                    return c;
                }
            }
            line(out, "none", String.valueOf(ordinal));
            return null;
        }

        /** What a reattach is answered with from now on. */
        void reattaches(boolean answer) {
            line(out, "r", String.valueOf(answer));
            reattaches = answer;
        }

        /** What the worlds were handed and logged since the last telling. */
        void tell() {
            for (; eventsTold < events.size(); eventsTold++) {
                line(out, "e", events.get(eventsTold));
            }
            List<String> told = new ArrayList<>(logs.subList(logsTold, logs.size()));
            logsTold += told.size();
            told.sort(null);
            told.forEach(l -> line(out, "l", hex(l)));
        }

        @Override
        public void close() {
            transport.close();
        }

        /** One link of the stage from {@code host}. */
        final class Link {
            final ScriptPipe pipe = new ScriptPipe();
            final BotLink link;
            private int framesTold;
            /** The link ended, and its end is told: what the script does to it after is left out. */
            private boolean ended;

            private final int index = links++;

            Link(String host, boolean tls) throws Exception {
                line(out, "link", hex(host), String.valueOf(tls));
                current = index;
                link = new BotLink(transport, pipe, host, tls, false);
                link.start();
                assertTrue(pipe.idle.tryAcquire(10, TimeUnit.SECONDS), "the reader waits for its first bytes");
            }

            /**
             * The frames written since the last telling, but BATCH and the script's own PONGs: the link's own first, then
             * each channel's, in the order written. Two batches of a link, its own and a world's, are written in no order
             * the wire fixes.
             */
            private void frames() {
                List<Map.Entry<Long, String>> told = new ArrayList<>();
                for (; framesTold < pipe.written.size(); framesTold++) {
                    BotWire.Frame f = pipe.written.get(framesTold);
                    if (f.data()) {
                        told.add(Map.entry((long) f.channel(), "s\tD\t" + f.channel() + "\t" + hex(f.payload())));
                    } else if (f.type() != BotWire.BATCH && !(f.type() == BotWire.PONG && first(f) >= 1_000_000)) {
                        boolean channels = f.type() == BotWire.OPENED || f.type() == BotWire.CLOSED;
                        told.add(Map.entry(channels ? first(f) : -1L, "s\t" + f.type() + "\t\t" + hex(f.payload())));
                    }
                }
                told.sort(Map.Entry.comparingByKey());
                told.forEach(e -> line(out, e.getValue()));
            }

            private long first(BotWire.Frame f) {
                try {
                    return new BotWire.In(f.payload()).uv();
                } catch (BotWire.ProtocolException e) {
                    throw new AssertionError(e);
                }
            }

            /** Says that the lines from here on are this link's. */
            private void use() {
                if (current != index) {
                    current = index;
                    line(out, "on", String.valueOf(index));
                }
            }

            private long ends() {
                return logs.stream().filter(x -> x.contains(" ended after ")).count();
            }

            /** The link's end: every frame it wrote, its pipe closed, and its end's line. */
            private void end(long endsBefore) throws Exception {
                long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
                while (!pipe.closed || ends() == endsBefore) {
                    assertTrue(System.nanoTime() < deadline, "the link ended: " + logs);
                    Thread.sleep(1);
                }
                frames();
                tell();
                line(out, "x");
                ended = true;
            }

            /** Hands {@code b} to the reader and waits until it has read it all: false for a link that ended instead. */
            private boolean feed(byte[] b) throws Exception {
                long endsBefore = ends();
                pipe.idle.drainPermits();
                pipe.toRead.add(b);
                long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
                while (!pipe.idle.tryAcquire(1, TimeUnit.MILLISECONDS)) {
                    if (pipe.closed || ends() != endsBefore) {
                        end(endsBefore);
                        return false;
                    }
                    assertTrue(System.nanoTime() < deadline, "the reader read its bytes");
                }
                return true;
            }

            /**
             * Waits until the link has written all it had: nothing waits in a buffer of its, and a PING sent now is
             * answered, which its one writer writes after everything before it. Then tells what came.
             */
            void settle() throws Exception {
                if (ended) {
                    return;
                }
                use();
                long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
                while (!pipe.closed && link.pendingBytes(null).length + link.pendingBytes(one).length + link.pendingBytes(two).length > 0) {
                    assertTrue(System.nanoTime() < deadline, "the link wrote what waited");
                    Thread.sleep(1);
                }
                int mine = nonce++;
                BotWire.Out ping = new BotWire.Out(8);
                ping.frame(BotWire.control(BotWire.PING), new BotWire.Out(8).uv(mine));
                if (!feed(bytes(ping))) {
                    return;
                }
                while (true) {
                    boolean seen = false;
                    for (BotWire.Frame f : pipe.written) {
                        seen |= !f.data() && f.type() == BotWire.PONG && first(f) == mine;
                    }
                    if (seen) {
                        break;
                    }
                    assertTrue(System.nanoTime() < deadline, "the link answered a PING");
                    Thread.sleep(1);
                }
                frames();
                tell();
                line(out, "-");
            }

            /** The client sends {@code b}; then what the link wrote and its worlds saw. */
            void client(byte[] b) throws Exception {
                if (ended) {
                    return;
                }
                use();
                line(out, "c", hex(b));
                if (feed(b)) {
                    settle();
                }
            }

            void client(BotWire.Out o) throws Exception {
                client(bytes(o));
            }

            /** The client's bytes that end the link, with {@code eof} its end of stream after them. */
            void last(byte[] b, boolean eof) throws Exception {
                if (ended) {
                    return;
                }
                use();
                line(out, "c", hex(b));
                long endsBefore = ends();
                pipe.toRead.add(b);
                if (eof) {
                    line(out, "ceof");
                    pipe.toRead.add(new byte[0]);
                }
                end(endsBefore);
            }

            /** The world writes {@code b} to the connection accepted with {@code ordinal}. */
            void world(int ordinal, byte[] b) throws Exception {
                Connection c = connection(ordinal);
                if (c != null && !ended) {
                    use();
                    line(out, "w", String.valueOf(ordinal), hex(b));
                    c.write(b);
                    settle();
                }
            }

            /** The world closes the connection accepted with {@code ordinal}. */
            void closes(int ordinal) throws Exception {
                Connection c = connection(ordinal);
                if (c != null && !ended) {
                    use();
                    line(out, "k", String.valueOf(ordinal));
                    c.close();
                    settle();
                }
            }

            /** The world's player of the connection accepted with {@code ordinal} has joined. */
            void joined(int ordinal) {
                Connection c = connection(ordinal);
                if (c != null) {
                    line(out, "j", String.valueOf(ordinal));
                    c.joined(true);
                }
            }
        }
    }

    private static BotWire.Out hello(String client, String session, long capabilities, int window) {
        BotWire.Out body = new BotWire.Out(48).str(client).str(session).uv(capabilities);
        if ((capabilities & BotWire.ZSTD) != 0) {
            body.u8(window);
        }
        BotWire.Out o = new BotWire.Out(64).raw(BotWire.PREAMBLE, 0, 5);
        return o.frame(BotWire.control(BotWire.HELLO), body);
    }

    private static BotWire.Out control(int type, BotWire.Out body) {
        return new BotWire.Out(16).frame(BotWire.control(type), body);
    }

    private static BotWire.Out open(int channel, int world, int version, String user, long uid, byte[] limits) {
        return control(BotWire.OPEN, new BotWire.Out(64).uv(channel).uv(world).uv(version).str(user).i64(uid).bytes(limits));
    }

    private static BotWire.Out data(int channel, byte... b) {
        return new BotWire.Out(16).data(channel, b, 0, b.length);
    }

    /** A link that ends at its first bytes: what it answers {@code first} with. */
    private static void refused(StringBuilder out, String name, String host, boolean compression, byte[] first) throws Exception {
        try (Stage stage = new Stage(out, name, compression)) {
            Stage.Link l = stage.new Link(host, false);
            l.last(first, name.equals("a short preamble") || name.equals("no hello"));
        }
    }

    @Test
    void links_on_scripted_pipes() throws Exception {
        StringBuilder out = new StringBuilder();
        try {
            script(out);
        } catch (Exception | AssertionError e) {
            // What the script made before it failed, for whoever reads the failure.
            Files.write(Files.createDirectories(MADE).resolve("bot-links.partial.tsv"), out.toString().getBytes(StandardCharsets.UTF_8));
            throw e;
        }
        check(TRANSPORT, "bot-links.tsv", out);
    }

    private static void script(StringBuilder out) throws Exception {
        refused(out, "not a link", "127.0.0.1", true, new byte[] {'F', 'R', 'B', 'X', 2, 1, 0});
        refused(out, "protocol 3", "127.0.0.1", true, new byte[] {'F', 'R', 'B', 'T', 3, 1, 0});
        refused(out, "protocol 200", "127.0.0.1", true, new byte[] {'F', 'R', 'B', 'T', (byte) 200, 1, 0});
        refused(out, "a short preamble", "127.0.0.1", true, new byte[] {'F', 'R', 'B'});
        refused(out, "no hello", "127.0.0.1", true, BotWire.PREAMBLE);
        refused(out, "a ping first", "127.0.0.1", true,
                bytes(new BotWire.Out(16).raw(BotWire.PREAMBLE, 0, 5).frame(BotWire.control(BotWire.PING), new BotWire.Out(4).uv(1))));
        refused(out, "data first", "127.0.0.1", true, bytes(new BotWire.Out(16).raw(BotWire.PREAMBLE, 0, 5).data(0, new byte[] {1}, 0, 1)));
        refused(out, "a hello cut short", "127.0.0.1", true,
                bytes(new BotWire.Out(16).raw(BotWire.PREAMBLE, 0, 5).frame(BotWire.control(BotWire.HELLO), new BotWire.Out(4).uv(6).u8('t'))));
        refused(out, "a frame too long", "127.0.0.1", true,
                bytes(new BotWire.Out(16).raw(BotWire.PREAMBLE, 0, 5).uv(BotWire.control(BotWire.HELLO)).uv(BotWire.MAX_FRAME + 1)));
        refused(out, "remote without zstd", "203.0.113.7", true, bytes(hello("test/1", SESSION, 0, 0)));
        refused(out, "remote with the name alone", "198.51.100.1", true, bytes(new BotWire.Out(16).raw(BotWire.PREAMBLE, 0, 5)
                .frame(BotWire.control(BotWire.HELLO), new BotWire.Out(48).str("old/1").str(SESSION))));
        refused(out, "a window below zstd's least", "203.0.113.7", true, bytes(hello("test/1", SESSION, BotWire.ZSTD, 9)));
        refused(out, "zstd offered with no window", "203.0.113.7", true, bytes(new BotWire.Out(16).raw(BotWire.PREAMBLE, 0, 5)
                .frame(BotWire.control(BotWire.HELLO), new BotWire.Out(48).str("t").str(SESSION).uv(1))));
        refused(out, "a token of no token's shape", "127.0.0.1", true, bytes(hello("test/1", "short", 0, 0)));
        refused(out, "a token of twenty other characters", "127.0.0.1", true, bytes(hello("test/1", "Abcdefghij012345678-", 0, 0)));
        refused(out, "a shapeless token from a remote host without zstd", "203.0.113.7", true, bytes(hello("test/1", "short", 0, 0)));
        refused(out, "a shapeless token under compression off", "203.0.113.7", false, bytes(hello("test/1", "short", BotWire.ZSTD, 20)));
        refused(out, "a session too long", "127.0.0.1", true, bytes(hello("test/1", "a".repeat(65), 0, 0)));

        try (Stage stage = new Stage(out, "pings and batches", true)) {
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1 \u00e9\uD83D\uDE00\u0001", SESSION, 0, 0));
            l.client(control(BotWire.PING, new BotWire.Out(4).uv(77)));
            l.client(control(BotWire.PONG, new BotWire.Out(4).uv(5)));
            l.client(control(BotWire.BATCH, new BotWire.Out(4).uv(299)));
            l.client(control(BotWire.BATCH, new BotWire.Out(4).uv(300).uv(BotWire.ACK_WANTED)));
            l.client(control(BotWire.BATCH, new BotWire.Out(4).uv(301).uv(2)));
            l.last(bytes(control(BotWire.ERROR, new BotWire.Out(16).uv(5).str("bye\u0001\u00e9"))), false);
        }
        try (Stage stage = new Stage(out, "a link over tls, closed by its client", true)) {
            Stage.Link l = stage.new Link("203.0.113.7", true);
            l.client(hello("test/1", SESSION, 0, 0));
            l.last(new byte[0], true);
        }
        try (Stage stage = new Stage(out, "opens the transport refuses", true)) {
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1", SESSION, 0, 0));
            l.client(open(1, 1, 204, "nobody", 0, new byte[0]));
            l.client(open(1, 1, 20000, "nobody", 0, new byte[0]));
            l.client(open(2, 9, 10010, "nobody", 0, new byte[0]));
            l.client(open(2, 9, 69, "nobody", 0, new byte[0]));
            l.client(open(2, 9, 177, "nobody", 0, new byte[0]));
            l.client(open(2, 1, 10010, "a".repeat(21), 0, new byte[0]));
            l.client(open(2, 1, 177, "", 0, new byte[0]));
            l.client(open(2, 2, 38, "   ", 0, new byte[0]));
            l.client(open(9, 1, 10010, "ghost", 0, new byte[0], BotWire.REATTACH_ONLY));
            l.client(open(9, 1, 235, "ghost", 0, new byte[0], BotWire.REATTACH_ONLY));
            l.client(open(9, 1, 10010, "ghost", 0, new byte[0], 2));
            l.last(new byte[0], true);
        }
        // The custom client's login, answered with a code that joins, then the world's bytes and the client's.
        try (Stage stage = new Stage(out, "a custom client's channel", true)) {
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1", SESSION, 0, 0));
            l.client(open(3, 1, 10010, "Some_Bot", 42, new byte[] {1, 2, 3, 4}));
            l.world(100, new byte[] {0x40, 9, 8, 7});
            l.joined(100);
            l.world(100, new byte[] {1, 2});
            l.world(100, new byte[0]);
            l.client(data(3, (byte) 0, (byte) 1, (byte) 67));
            l.client(data(3, (byte) 0, (byte) 3, (byte) 67, (byte) 1));
            l.client(data(3, (byte) 2, (byte) 0, (byte) 4, (byte) 10, (byte) 11, (byte) 12, (byte) 13));
            l.client(data(3));
            l.client(control(BotWire.CLOSE, new BotWire.Out(4).uv(3)));
            l.last(bytes(control(BotWire.CLOSE, new BotWire.Out(4).uv(3))), false);
        }
        // Another family's, on world 2: its frames in its own framing.
        try (Stage stage = new Stage(out, "a 235 client's channel", true)) {
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1", SESSION, 0, 0));
            l.client(open(4, 2, 235, "old", 7, new byte[] {5, 5}));
            l.world(100, new byte[] {0x40});
            l.joined(100);
            l.world(100, new byte[] {3, 2, 1});
            l.client(data(4, (byte) 2, (byte) 67, (byte) 5));
            l.client(data(4, (byte) 1, (byte) 67, (byte) 3, (byte) 9, (byte) 67, (byte) 4));
            l.last(new byte[0], true);
        }
        try (Stage stage = new Stage(out, "a retro client's channel", true)) {
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1", SESSION, 0, 0));
            l.client(open(5, 1, 69, "retro", 0, new byte[0]));
            l.world(100, new byte[] {0, 55});
            l.joined(100);
            l.client(data(5, (byte) 0, (byte) 2, (byte) 67, (byte) 5));
            l.closes(100);
            l.last(new byte[0], true);
        }
        // What the world answers a login with, as each family's client is told it.
        try (Stage stage = new Stage(out, "logins the world refuses", true)) {
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1", SESSION, 0, 0));
            int ordinal = 100;
            for (int version : new int[] {10010, 235, 177, 69}) {
                for (int answer : new int[] {3, 7, 5, 11, 4, 14}) {
                    l.client(open(ordinal, version < 100 ? 2 : 1, version, "wrong", 0, new byte[0]));
                    l.world(ordinal++, new byte[] {(byte) answer, 1});
                }
            }
            l.client(open(6, 1, 10010, "unanswered", 0, new byte[0]));
            l.closes(ordinal);
            l.last(new byte[0], true);
        }
        // Four channels are the link's most; the world closes one, the client one, and what crosses a CLOSED is dropped.
        try (Stage stage = new Stage(out, "a link's channels", true)) {
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1", SESSION, 0, 0));
            for (int i = 0; i < 4; i++) {
                l.client(open(i, 1 + i % 2, 10010, "bot" + i, i, new byte[0]));
                l.world(100 + i, new byte[] {0x40});
                l.joined(100 + i);
            }
            l.client(open(7, 1, 10010, "fifth", 0, new byte[0]));
            l.closes(102);
            l.client(data(2, (byte) 0, (byte) 1, (byte) 67));
            l.client(control(BotWire.CLOSE, new BotWire.Out(4).uv(2)));
            l.client(control(BotWire.CLOSE, new BotWire.Out(4).uv(1)));
            l.client(open(2, 1, 10010, "bot2", 2, new byte[0]));
            l.world(104, new byte[] {0x40});
            l.client(data(2, (byte) 0, (byte) 1, (byte) 67));
            l.last(new byte[0], true);
        }
        // A second OPEN of the account takes the channel up: the old id closed as taken over.
        try (Stage stage = new Stage(out, "a reattach", true)) {
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1", SESSION, 0, 0));
            l.client(open(3, 1, 10010, "Some_Bot", 42, new byte[0]));
            l.world(100, new byte[] {0x40});
            l.joined(100);
            l.client(open(8, 1, 10010, "some bot", 42, new byte[0]));
            l.world(100, new byte[] {6, 6});
            l.client(data(3, (byte) 0, (byte) 1, (byte) 67));
            l.client(data(8, (byte) 0, (byte) 1, (byte) 67));
            Stage.Link other = stage.new Link("127.0.0.1", false);
            other.client(hello("test/2", SESSION, 0, 0));
            other.client(open(1, 1, 10010, "SOME BOT", 42, new byte[0], BotWire.REATTACH_ONLY));
            other.world(100, new byte[] {7});
            l.settle();
            other.client(data(1, (byte) 0, (byte) 1, (byte) 68));
            // One the world will not hand back is refused, and ends.
            stage.reattaches(false);
            l.client(open(9, 1, 10010, "Some Bot", 42, new byte[0]));
            other.settle();
            other.last(new byte[0], true);
            l.last(new byte[0], true);
        }
        // A link lost with a joined player: held, and taken up by the next link's OPEN.
        try (Stage stage = new Stage(out, "a lost link's player taken up", true)) {
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1", SESSION, 0, 0));
            l.client(open(3, 1, 10010, "held", 1, new byte[0]));
            l.world(100, new byte[] {0x40});
            l.joined(100);
            l.client(open(4, 1, 10010, "unjoined", 1, new byte[0]));
            l.world(101, new byte[] {0x40});
            l.client(open(5, 1, 10010, "asking", 1, new byte[0]));
            l.last(new byte[0], true);
            Stage.Link next = stage.new Link("127.0.0.1", false);
            next.client(hello("test/1", SESSION, 0, 0));
            next.client(open(1, 1, 10010, "held", 1, new byte[0], BotWire.REATTACH_ONLY));
            next.world(100, new byte[] {5});
            next.client(open(2, 1, 10010, "unjoined", 1, new byte[0], BotWire.REATTACH_ONLY));
            next.last(new byte[0], true);
        }

        try (Stage stage = new Stage(out, "the link's own failures", true)) {
            for (BotWire.Out bad : List.of(data(3, (byte) 1), control(BotWire.CLOSE, new BotWire.Out(4).uv(3)),
                    control(99, new BotWire.Out(4)), control(BotWire.WELCOME, new BotWire.Out(4)), control(BotWire.CLOSE, new BotWire.Out(4)),
                    control(BotWire.HELLO, new BotWire.Out(4).str("again").str(SESSION)),
                    control(BotWire.OPEN, new BotWire.Out(4).uv(1L << 30)), control(BotWire.OPEN, new BotWire.Out(4).uv(1).uv(1)),
                    control(BotWire.PING, new BotWire.Out(4)), control(BotWire.BATCH, new BotWire.Out(4)),
                    control(BotWire.ERROR, new BotWire.Out(4)), new BotWire.Out(4).uv(1L << 31).uv(0),
                    new BotWire.Out(4).uv(BotWire.control(BotWire.PING)).uv(BotWire.MAX_FRAME + 1))) {
                Stage.Link l = stage.new Link("127.0.0.1", false);
                l.client(hello("test/1", SESSION, 0, 0));
                l.last(bytes(bad), false);
            }
            Stage.Link l = stage.new Link("127.0.0.1", false);
            l.client(hello("test/1", SESSION, 0, 0));
            l.client(open(1, 1, 10010, "twice", 0, new byte[0]));
            l.last(bytes(open(1, 1, 10010, "twice", 0, new byte[0])), false);
            Stage.Link early = stage.new Link("127.0.0.1", false);
            early.client(hello("test/1", SESSION, 0, 0));
            early.client(open(1, 1, 10010, "early", 0, new byte[0]));
            early.last(bytes(data(1, (byte) 0, (byte) 1, (byte) 67)), false);
        }
    }

    private static BotWire.Out open(int channel, int world, int version, String user, long uid, byte[] limits, int flags) {
        return control(BotWire.OPEN,
                new BotWire.Out(64).uv(channel).uv(world).uv(version).str(user).i64(uid).bytes(limits).uv(flags));
    }
}
