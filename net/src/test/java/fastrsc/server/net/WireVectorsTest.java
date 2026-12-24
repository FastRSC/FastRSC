package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ProtocolException;
import java.net.Socket;
import java.nio.channels.ServerSocketChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;
import java.util.zip.Deflater;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

/**
 * The parity vectors the Rust connection layer ({@code rust/net}) is held to: address literals as {@link TrustedPeers}
 * reads and writes them, PROXY headers as {@link ProxyHeader} reads them, WebSocket upgrades as {@link WebSocketWire}
 * answers them, and transcripts of its links: every byte a scripted client sent and the wire answered, what the link's
 * reader was handed, and how each ended. Each set is made here from fixed inputs, a line a step, its fields
 * tab-separated, bytes and text in hex, and held to its file under {@code rust/net/tests/vectors}; what this makes is
 * always written to {@code build/vectors-made}, to copy over the files when they are meant to change.
 *
 * <p>A transcript's lines: {@code case} names it; {@code c} the client's bytes; {@code h} the upgrade's answer;
 * {@code s} one frame the wire sent; {@code r} bytes its reader was handed; {@code w} bytes written to the link and
 * flushed; {@code m} a whole frame sent on a map link; {@code d} {@code stopDeflating}; {@code x} the link's close with a
 * status; {@code ceof} the client's end of stream; {@code e} the reader's end, {@code -1} or {@code io}; {@code eof} the
 * socket's close as the client saw it, {@code now} or after the close wait.
 */
class WireVectorsTest {

    private static final Path FROZEN = Path.of("../rust/net/tests/vectors");
    private static final Path MADE = Path.of("build/vectors-made");
    private static final HexFormat HEX = HexFormat.of();
    private static final String KEY = "dGhlIHNhbXBsZSBub25jZQ==";

    private static SocketTransport shards;
    private static ServerSocketChannel server;

    @BeforeAll
    static void open() throws Exception {
        // A map link's channel is a shard's, and the shards run while a transport holds them.
        shards = new SocketTransport(false, line -> {});
        shards.start(0, e -> {});
        server = ServerSocketChannel.open();
        server.bind(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0));
    }

    @AfterAll
    static void close() throws Exception {
        server.close();
        shards.close();
    }

    private static void check(String name, StringBuilder out) throws IOException {
        byte[] made = out.toString().getBytes(StandardCharsets.UTF_8);
        Path now = Files.createDirectories(MADE).resolve(name);
        Files.write(now, made);
        Path frozen = FROZEN.resolve(name);
        assertTrue(Files.isRegularFile(frozen), frozen + " is missing: " + now + " is what this code makes");
        assertTrue(Arrays.equals(made, Files.readAllBytes(frozen)), frozen + " is not what this code makes now, " + now);
    }

    private static void line(StringBuilder out, String... fields) {
        out.append(String.join("\t", fields)).append('\n');
    }

    private static String hex(byte[] b) {
        return b.length == 0 ? "\"\"" : HEX.formatHex(b);
    }

    private static String text(String s) {
        return s == null ? "-" : hex(s.getBytes(StandardCharsets.UTF_8));
    }

    private static byte[] latin(String s) {
        return s.getBytes(StandardCharsets.ISO_8859_1);
    }

    // ---- addresses ----

    @Test
    void addresses() throws Exception {
        StringBuilder out = new StringBuilder();
        List<String> in = new ArrayList<>(List.of("198.51.100.7", "0.0.0.0", "255.255.255.255", "256.1.1.1", "1.2.3", "127.1",
                "2130706433", "01.2.3.4", "1.2.3.04", "1.2.3.4.", ".1.2.3.4", "1..2.3", "1.2.3.4 ", " 1.2.3.4", "0x7f.0.0.1",
                "1.2.3.-4", "+1.2.3.4", "１.2.3.4", "", "::", "::1", "0:0:0:0:0:0:0:1", "2001:db8::7", "2001:DB8::7",
                "2001:db8:0:0:0:0:0:7", "2001:0db8:0000:0000:0000:0000:0000:0007", "2a01:4f8:1:2:3:4:5:6", "fe80::1%1",
                "fe80::1%eth0", "[::1]", "[2001:db8::7]", "[::1", "::1]", "[]", "[1.2.3.4]", "::ffff:1.2.3.4",
                "::ffff:102:304", "0:0:0:0:0:ffff:1.2.3.4", "::1.2.3.4", "::ffff:1.2.3", "::ffff:256.2.3.4",
                "64:ff9b::1.2.3.4", "1:2:3:4:5:6:1.2.3.4", "1:2:3:4:5:6:7:1.2.3.4", "1:2:3:4:5:6:7", "1:2:3:4:5:6:7:8",
                "1:2:3:4:5:6:7:8:9", "1::2::3", ":::", ":", "::g", "1:2:3:4:5:6:7::", "::2:3:4:5:6:7:8", "1::8",
                "1:2:3:4::5:6:7:8", "12345::", "::00001", "0001::", "1:2:3:4:5:6:7:", ":1:2:3:4:5:6:7", "::ffff:0:0",
                "::ffff:0.0.0.0", "ffff::", "ff02::1", "localhost", "example.org", "1.2.3.4:80", "::1:", "a", "1",
                "999999999999", "::%", "%", "2001:db8::7 ", "2001:db8:1:2:ffff:ffff:ffff:ffff", "::ffff:7f00:1",
                "0:0:0:0:0:0:127.0.0.1", "::127.0.0.1", "1.2.3.4%1", "::FFFF:1.2.3.4", "0::0", "0:0::0:0",
                "2001:db8:85a3:8d3:1319:8a2e:370:7348", "2001:db8:85a3:8d3:1319:8a2e:370:73480", "abcd:ef01:2345:6789:abcd:ef01:2345:6789",
                "::0.0.0.1", "::0.0.1.0", "1.2.3.4.5", "00.0.0.0", "0.00.0.0", "192.168.000.1", "1.2.3.256", "09.1.1.1",
                "::ffff:1.2.3.4:5", "1:2:3:4:5:1.2.3.4", "1:2:3:4:5:6:7:8%", "::1/128", "2001:db8::/64"));
        in.add("1".repeat(46));
        in.add("0:".repeat(22) + "1");
        for (String s : in) {
            InetAddress a = TrustedPeers.literal(s);
            if (a == null) {
                line(out, "literal", text(s), "-");
            } else {
                line(out, "literal", text(s), a instanceof java.net.Inet4Address ? "4" : "6", a.getHostAddress(),
                        TrustedPeers.host(a), TrustedPeers.counted(a).getHostAddress(), TrustedPeers.prefix(a, 6).getHostAddress(),
                        String.valueOf(a.isLoopbackAddress()));
            }
        }
        check("addresses.txt", out);
    }

    // ---- PROXY headers ----

    @Test
    void proxyHeaders() throws Exception {
        StringBuilder out = new StringBuilder();
        List<byte[]> in = new ArrayList<>();
        for (String s : new String[] {"PROXY TCP4 198.51.100.7 192.168.0.10 51234 43591\r\n",
            "PROXY TCP6 2001:db8::7 2001:db8::1 51234 43591\r\n", "PROXY UNKNOWN\r\n", "PROXY UNKNOWN ffff::1 ffff::2 1 2\r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 1 2\r\n\u0000\u0001\u0013", "PROXY TCP4 198.51.100.7 10.0.0.1 1\r\n",
            "PROXY TCP4 2001:db8::7 10.0.0.1 1 2\r\n", "PROXY TCP6 198.51.100.7 2001:db8::1 1 2\r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 1 65536\r\n", "PROXY TCP4 198.51.100.7 10.0.0.1 1 65535\r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 0 0\r\n", "PROXY TCP4 198.51.100.7 10.0.0.1 01 2\r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 1 123456\r\n", "PROXY TCP4 198.51.100.7 10.0.0.1 1 \r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 1 2 \r\n", "PROXY TCP4 198.51.100.7 10.0.0.1 1 2 3\r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 -1 2\r\n", "PROXY TCP4 198.51.100.7 10.0.0.1 1a 2\r\n",
            "PROXY TCP4 host.example 10.0.0.1 1 2\r\n", "PROXY TCP4 127.1 10.0.0.1 1 2\r\n",
            "PROXY TCP6 fe80::1%1 2001:db8::1 1 2\r\n", "PROXY UDP4 198.51.100.7 10.0.0.1 1 2\r\n",
            "PROXY TCP4  198.51.100.7 10.0.0.1 1 2\r\n", "PROXY TCP4 198.51.100.7 10.0.0.1 1 2\rX",
            "PROXY TCP4 198.51.100.7\u0000 10.0.0.1 1 2\r\n", "PROXY TCP4 198.51.100.7 10.0.0.1 1 2\n",
            "PROXY TCP4 198.51.100.7\u007f 10.0.0.1 1 2\r\n", "PROXY TCP4 198.51.100.7\u0080 10.0.0.1 1 2\r\n",
            "PROXY TCP6 ::ffff:1.2.3.4 2001:db8::1 1 2\r\n", "PROXY TCP6 2001:db8::7 ::ffff:1.2.3.4 1 2\r\n",
            "PROXY TCP4 ::ffff:1.2.3.4 10.0.0.1 1 2\r\n", "PROXY TCP6 [2001:db8::7] 2001:db8::1 1 2\r\n",
            "PROXY TCP6 2001:db8:1:2:3:4:5:6 2001:db8::1 1 2\r\n", "PROXY TCP6 ::1 ::1 1 2\r\n", "PROXY \r\n", "PROXY\r\n",
            "PROXY UNKNOWN\r", "PROXY UNKNOWNX\r\n", "PROXY unknown\r\n", "PROXY tcp4 198.51.100.7 10.0.0.1 1 2\r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 1 2", "PROXZ", "PROX", "P", "Q", "", "proxy TCP4 1.2.3.4 1.2.3.4 1 2\r\n",
            "PROXY " + "A".repeat(ProxyHeader.V1_MAX) + "\r\n", "PROXY " + "A".repeat(99) + "\r\n",
            "PROXY " + "A".repeat(100) + "\r\n", "PROXY UNKNOWN" + " ".repeat(92) + "\r\n",
            "PROXY UNKNOWN" + " ".repeat(91) + "\r\n"}) {
            in.add(latin(s));
        }
        in.add(new byte[] {0, 1, 19});
        in.add(new byte[] {0x0D, 0x0A, 0x0D, 0x0B, 9});
        in.add(new byte[] {0x0D});
        in.add(NetFixtures.proxyV2("198.51.100.7", "192.168.0.10", new byte[0]));
        in.add(NetFixtures.proxyV2("2001:db8::7", "2001:db8::1", new byte[0]));
        in.add(NetFixtures.proxyV2("2001:db8:1:2:3:4:5:6", "2001:db8::1", new byte[0]));
        in.add(NetFixtures.proxyV2("::ffff:1.2.3.4", "10.0.0.1", new byte[0]));
        byte[] mapped = new byte[36];
        mapped[10] = (byte) 0xFF;
        mapped[11] = (byte) 0xFF;
        mapped[12] = 1;
        mapped[13] = 2;
        mapped[14] = 3;
        mapped[15] = 4;
        in.add(NetFixtures.proxyV2(1, 0x21, mapped));
        byte[] withTlvs = NetFixtures.proxyV2("198.51.100.7", "192.168.0.10", new byte[] {0x04, 0x00, 0x03, 'a', 'b', 'c', (byte) 0xE0, 0x00, 0x01, 0x00});
        in.add(cat(withTlvs, new byte[] {0, 1, 19}));
        in.add(NetFixtures.proxyV2(0, 0x00, new byte[0]));
        in.add(NetFixtures.proxyV2(0, 0x11, new byte[12]));
        in.add(NetFixtures.proxyV2(1, 0x00, new byte[0]));
        in.add(NetFixtures.proxyV2(1, 0x31, new byte[216]));
        in.add(NetFixtures.proxyV2(1, 0x10, new byte[12]));
        in.add(NetFixtures.proxyV2(1, 0x32, new byte[216]));
        in.add(NetFixtures.proxyV2(2, 0x11, new byte[12]));
        byte[] v1 = NetFixtures.proxyV2(1, 0x11, new byte[12]);
        v1[12] = 0x11;
        in.add(v1);
        in.add(NetFixtures.proxyV2(1, 0x11, new byte[11]));
        in.add(NetFixtures.proxyV2(1, 0x11, new byte[12]));
        in.add(NetFixtures.proxyV2(1, 0x21, new byte[35]));
        in.add(NetFixtures.proxyV2(1, 0x21, new byte[36]));
        in.add(NetFixtures.proxyV2(1, 0x41, new byte[12]));
        in.add(NetFixtures.proxyV2(1, 0x12, new byte[12]));
        in.add(NetFixtures.proxyV2(1, 0x22, new byte[36]));
        in.add(NetFixtures.proxyV2(1, 0x11, new byte[ProxyHeader.V2_MAX + 1]));
        in.add(NetFixtures.proxyV2(1, 0x11, new byte[ProxyHeader.V2_MAX]));
        byte[] whole = NetFixtures.proxyV2("198.51.100.7", "192.168.0.10", new byte[0]);
        for (int n = 1; n < whole.length; n++) {
            in.add(Arrays.copyOf(whole, n));
        }
        String v1line = "PROXY TCP4 198.51.100.7 10.0.0.1 1 2\r\n";
        for (int n = 1; n < v1line.length(); n++) {
            in.add(latin(v1line.substring(0, n)));
        }
        for (byte[] b : in) {
            InputStream s = new ByteArrayInputStream(b);
            String kind;
            String detail;
            try {
                switch (ProxyHeader.read(s)) {
                    case ProxyHeader.Proxied p -> {
                        kind = "proxied";
                        detail = p.client().getHostAddress();
                    }
                    case ProxyHeader.Local _ -> {
                        kind = "local";
                        detail = "-";
                    }
                    case ProxyHeader.Absent a -> {
                        kind = "absent";
                        detail = hex(a.read());
                    }
                }
            } catch (EOFException e) {
                kind = "eof";
                detail = text(e.getMessage());
            } catch (ProtocolException e) {
                kind = "protocol";
                detail = text(e.getMessage());
            }
            line(out, "proxy", hex(b), kind, detail, String.valueOf(s.available()));
        }
        check("proxy.txt", out);
    }

    private static byte[] cat(byte[]... parts) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        for (byte[] p : parts) {
            b.writeBytes(p);
        }
        return b.toByteArray();
    }

    // ---- the wire ----

    /** A deployment's options, as a transcript names them: fresh for each case, as its permits are taken. */
    private record Opts(String path, Set<String> kept, Set<String> origins, boolean bot, boolean only, int permits) {
        static final Opts UPSTREAM = new Opts("/", Set.of(), Set.of(), false, false, -1);
        static final Opts PATH = new Opts("/ws/1001", Set.of(), Set.of(), false, false, -1);
        static final Opts ORIGINS = new Opts("/", Set.of(), Set.of("https://Play.Example.org", "http://localhost:8080"), false, false, -1);
        static final Opts KEPT = new Opts("/", Set.of("X-Real-IP", "cf-connecting-ip", "Forwarded"), Set.of(), false, false, -1);
        static final Opts BOT = new Opts("/", Set.of(), Set.of(), true, false, -1);
        static final Opts BOT_ONLY = new Opts("/", Set.of(), Set.of(), true, true, -1);
        static final Opts BOT_DEFLATE = new Opts("/", Set.of(), Set.of(), true, false, 1);
        static final Opts BOT_NO_PERMIT = new Opts("/", Set.of(), Set.of(), true, false, 0);

        Semaphore semaphore() {
            return permits < 0 ? null : new Semaphore(permits);
        }

        String[] fields() {
            return new String[] {text(path), kept.isEmpty() ? "-" : String.join(",", new java.util.TreeSet<>(kept)),
                origins.isEmpty() ? "-" : String.join(",", new java.util.TreeSet<>(origins)), bot ? "1" : "0", only ? "1" : "0",
                String.valueOf(permits)};
        }
    }

    /** One connection to the wire: the client's socket, and the wire's side opened on a thread of its own. */
    private static final class Peer implements AutoCloseable {
        final Socket client;
        final Socket accepted;
        final Semaphore permits;
        volatile Wire.Link link;
        volatile String failed;
        final Thread opener;
        final java.util.concurrent.CountDownLatch settled = new java.util.concurrent.CountDownLatch(1);
        final ByteArrayOutputStream stream = new ByteArrayOutputStream();
        volatile String ended;
        Thread reader;
        long lastAction = System.nanoTime();

        Peer(Opts o) throws Exception {
            client = new Socket(InetAddress.getLoopbackAddress(), server.socket().getLocalPort());
            client.setSoTimeout(15_000);
            client.setTcpNoDelay(true);
            accepted = server.accept().socket();
            accepted.setTcpNoDelay(true);
            permits = o.semaphore();
            WebSocketWire wire = new WebSocketWire(NetFixtures::tls, WebSocketWire.HANDSHAKE_TIMEOUT_MS,
                    new WebSocketWire.Options(o.path, o.kept, o.origins, o.bot, o.only, permits));
            opener = Thread.ofPlatform().daemon().start(() -> {
                try {
                    link = wire.open(accepted);
                } catch (IOException e) {
                    failed = "refused";
                } catch (RuntimeException e) {
                    failed = "throw";
                }
                settled.countDown();
                if (link == null) {
                    refuse();
                }
            });
        }

        /** Ends a refused connection once its client has ended, so that what was answered is read whole. */
        void refuse() {
            try {
                accepted.shutdownOutput();
                accepted.setSoTimeout(3000);
                InputStream in = accepted.getInputStream();
                byte[] b = new byte[4096];
                while (in.read(b) >= 0) {
                    // what the client still sends is dropped
                }
            } catch (IOException e) {
                // closing anyway
            }
            closeAccepted();
        }

        void closeAccepted() {
            try {
                accepted.close();
            } catch (IOException e) {
                // closing anyway
            }
        }

        void send(byte[] b) throws IOException {
            client.getOutputStream().write(b);
            client.getOutputStream().flush();
            lastAction = System.nanoTime();
        }

        /** The response's head, and the body its content-length names. */
        byte[] head() throws IOException {
            InputStream in = client.getInputStream();
            ByteArrayOutputStream head = new ByteArrayOutputStream();
            while (!head.toString(StandardCharsets.ISO_8859_1).endsWith("\r\n\r\n")) {
                int c = in.read();
                if (c < 0) {
                    return head.toByteArray();
                }
                head.write(c);
            }
            java.util.regex.Matcher m = java.util.regex.Pattern.compile("content-length: (\\d+)").matcher(head.toString(StandardCharsets.ISO_8859_1));
            if (m.find()) {
                head.writeBytes(in.readNBytes(Integer.parseInt(m.group(1))));
            }
            return head.toByteArray();
        }

        /** The wire's link once its open has ended; null when it refused. */
        Wire.Link opened() throws InterruptedException {
            assertTrue(settled.await(15, TimeUnit.SECONDS), "the wire's open has not ended");
            return link;
        }

        /** Starts the link's reader, which ends the connection as its transport does once the stream has ended. */
        void read() {
            reader = Thread.ofPlatform().daemon().start(() -> {
                byte[] buf = new byte[8192];
                try {
                    int n;
                    while ((n = link.read(buf)) > 0) {
                        synchronized (stream) {
                            stream.write(buf, 0, n);
                            stream.notifyAll();
                        }
                    }
                    ended = "-1";
                } catch (IOException e) {
                    ended = "io";
                }
                if (link instanceof ChannelLink map) {
                    // What the wire answered is its shard's to write before the channel goes.
                    try {
                        for (int i = 0; i < 100 && map.queued() > 0; i++) {
                            Thread.sleep(10);
                        }
                        Thread.sleep(200);
                    } catch (InterruptedException e) {
                        Thread.currentThread().interrupt();
                    }
                    map.abort();
                } else {
                    closeAccepted();
                }
            });
        }

        byte[] stream(int n) throws InterruptedException {
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(15);
            synchronized (stream) {
                while (stream.size() < n) {
                    long left = deadline - System.nanoTime();
                    assertTrue(left > 0, "the reader was handed " + stream.size() + " of " + n + " bytes");
                    TimeUnit.NANOSECONDS.timedWait(stream, left);
                }
                byte[] all = stream.toByteArray();
                stream.reset();
                stream.write(all, n, all.length - n);
                return Arrays.copyOf(all, n);
            }
        }

        /** One frame the wire sent, whole; null at the end of the stream. */
        byte[] frame() throws IOException {
            InputStream in = client.getInputStream();
            ByteArrayOutputStream f = new ByteArrayOutputStream();
            int b0 = in.read();
            if (b0 < 0) {
                return null;
            }
            int b1 = in.read();
            f.write(b0);
            f.write(b1);
            long len = b1 & 0x7F;
            if (len == 126 || len == 127) {
                byte[] ext = in.readNBytes(len == 126 ? 2 : 8);
                f.writeBytes(ext);
                len = 0;
                for (byte x : ext) {
                    len = len << 8 | x & 0xFF;
                }
            }
            f.writeBytes(in.readNBytes((int) len));
            return f.toByteArray();
        }

        @Override
        public void close() throws IOException {
            client.close();
            closeAccepted();
            if (link instanceof ChannelLink map) {
                map.abort();
            }
            try {
                opener.join(15_000);
                if (reader != null) {
                    reader.join(15_000);
                }
            } catch (InterruptedException e) {
                throw new IOException(e);
            }
            if (link != null) {
                // The link's end gives its compressor's permit back.
                link.stopDeflating();
            }
        }
    }

    private static String request(String... lines) {
        return String.join("\r\n", lines) + "\r\n\r\n";
    }

    private static final String[] USUAL = {"Host: localhost", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + KEY,
        "Sec-WebSocket-Version: 13"};

    private static String usual(String first, String... more) {
        List<String> l = new ArrayList<>();
        l.add(first);
        l.addAll(List.of(USUAL));
        l.addAll(List.of(more));
        return request(l.toArray(String[]::new));
    }

    @Test
    void upgrades() throws Exception {
        StringBuilder out = new StringBuilder();
        String bot = "Sec-WebSocket-Protocol: " + WebSocketWire.BOT_SUBPROTOCOL;
        String map = "Sec-WebSocket-Protocol: " + WebSocketWire.MAP_SUBPROTOCOL;
        Object[][] cases = {
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: binary")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.0")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "sec-websocket-key:" + KEY, "SEC-WEBSOCKET-VERSION:   13  ")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 8")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 7")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 12")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13", "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY)},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key:", "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: short", "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: a", "Sec-WebSocket-Key: b", "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET /index.html HTTP/1.1", "Host: localhost")},
            {Opts.UPSTREAM, request("GET /index.html HTTP/1.0", "Host: localhost")},
            {Opts.UPSTREAM, request("GET /index.html nonsense\u00e9", "Host: localhost")},
            {Opts.UPSTREAM, request("POST / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("get / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET  / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1 ", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET /", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request(" GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, request("GET / HTTP/1.1 extra", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13")},
            {Opts.UPSTREAM, "\r\n\r\nGET / HTTP/1.1\r\nSec-WebSocket-Key: " + KEY + "\r\nSec-WebSocket-Version: 13\r\n\r\n"},
            {Opts.UPSTREAM, "GET / HTTP/1.1\nSec-WebSocket-Key: " + KEY + "\nSec-WebSocket-Version: 13\n\n"},
            {Opts.UPSTREAM, "GET / HTTP/1.1\r\nno colon here\r\n: empty name\r\nSec-WebSocket-Key : " + KEY
                    + "\r\nSec-WebSocket-Version\t:\t13\r\n\r\n"},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13", "X: " + "a".repeat(13000))},
            {Opts.UPSTREAM, request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13", "X: " + "a".repeat(12200))},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: chat, binary , other")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: chat", "Sec-WebSocket-Protocol: binary")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: Binary")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: chat")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", bot)},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits=10; client_no_context_takeover")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; server_max_window_bits=10")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; server_max_window_bits=15")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; server_max_window_bits=\"15\"")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; server_max_window_bits = +15 ")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; server_max_window_bits")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; server_max_window_bits=x")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; server_no_context_takeover, deflate-frame")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits, x-webkit-deflate-frame")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: x-webkit-deflate-frame, permessage-deflate")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: deflate-frame")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: deflate-frame; x")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: unknown, , permessage-deflate;")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: Permessage-Deflate")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: permessage-deflate; ; client_max_window_bits")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: ;")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "Sec-WebSocket-Extensions: unknown", "Sec-WebSocket-Extensions: permessage-deflate")},
            {Opts.UPSTREAM, usual("GET / HTTP/1.1", "User-Agent: A Browser/1.0", "Origin: https://play.example.org",
                    "X-Forwarded-For: 198.51.100.7, 10.0.0.1", "X-Real-IP: 198.51.100.7")},
            {Opts.PATH, usual("GET /WS/1001 HTTP/1.1")},
            {Opts.PATH, usual("GET /ws/1001 HTTP/1.1")},
            {Opts.PATH, usual("GET / HTTP/1.1")},
            {Opts.PATH, usual("GET /ws/1001/ HTTP/1.1")},
            {Opts.PATH, usual("GET /ws/1001?x=1 HTTP/1.1")},
            {Opts.PATH, usual("GET /ws/1002 HTTP/1.1")},
            {Opts.ORIGINS, usual("GET / HTTP/1.1", "Origin: https://play.example.org")},
            {Opts.ORIGINS, usual("GET / HTTP/1.1", "Origin: HTTPS://PLAY.EXAMPLE.ORG")},
            {Opts.ORIGINS, usual("GET / HTTP/1.1", "Origin: https://evil.example")},
            {Opts.ORIGINS, usual("GET / HTTP/1.1")},
            {Opts.ORIGINS, usual("GET / HTTP/1.1", "Origin: https://play.example.org", "Origin: https://play.example.org")},
            {Opts.KEPT, usual("GET / HTTP/1.1", "X-Real-IP: 198.51.100.7", "CF-Connecting-IP:  2001:db8::7 ", "Forwarded: for=1.2.3.4",
                    "Forwarded: for=5.6.7.8", "X-Other: dropped", "User-Agent: caf\u00e9")},
            {Opts.BOT, usual("GET / HTTP/1.1", bot)},
            {Opts.BOT, usual("GET / HTTP/1.1", map)},
            {Opts.BOT, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: " + WebSocketWire.MAP_SUBPROTOCOL + ", " + WebSocketWire.BOT_SUBPROTOCOL)},
            {Opts.BOT, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: binary, " + WebSocketWire.BOT_SUBPROTOCOL)},
            {Opts.BOT, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: binary")},
            {Opts.BOT, usual("GET / HTTP/1.1")},
            {Opts.BOT, request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + KEY,
                    "Sec-WebSocket-Version: 8", bot)},
            {Opts.BOT, request("GET / HTTP/1.1", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + KEY,
                    "Sec-WebSocket-Version: 13", bot)},
            {Opts.BOT, request("GET / HTTP/1.1", "Host: x", "Connection: Upgrade", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13", bot)},
            {Opts.BOT, request("GET / HTTP/1.1", "Host: x", "Upgrade: WebSocket ", "Connection: keep-alive, UPGRADE", "Sec-WebSocket-Key: " + KEY,
                    "Sec-WebSocket-Version: 13", bot)},
            {Opts.BOT, request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 13", bot)},
            {Opts.BOT, request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: c2hvcnQ=",
                    "Sec-WebSocket-Version: 13", bot)},
            {Opts.BOT, request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: not base64!",
                    "Sec-WebSocket-Version: 13", bot)},
            {Opts.BOT, request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + KEY.replace("==", ""),
                    "Sec-WebSocket-Version: 13", bot)},
            {Opts.BOT, request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + KEY + "=",
                    "Sec-WebSocket-Version: 13", bot)},
            {Opts.BOT, request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Version: 13", bot)},
            {Opts.BOT, usual("GET / HTTP/1.1", bot, "Sec-WebSocket-Extensions: permessage-deflate")},
            {Opts.BOT, usual("GET / HTTP/1.1", map, "Sec-WebSocket-Extensions: permessage-deflate")},
            {Opts.BOT, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: binary", "Sec-WebSocket-Extensions: permessage-deflate")},
            {Opts.BOT_ONLY, usual("GET / HTTP/1.1", bot)},
            {Opts.BOT_ONLY, usual("GET / HTTP/1.1", map)},
            {Opts.BOT_ONLY, usual("GET / HTTP/1.1")},
            {Opts.BOT_ONLY, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: binary")},
            {Opts.BOT_ONLY, request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + KEY, "Sec-WebSocket-Version: 8")},
            {Opts.BOT_ONLY, usual("POST / HTTP/1.1")},
            {Opts.BOT_ONLY, usual("GET /other HTTP/1.1", bot)},
            {Opts.BOT_DEFLATE, usual("GET / HTTP/1.1", bot, "Sec-WebSocket-Extensions: x-webkit-deflate-frame, permessage-deflate; client_max_window_bits")},
            {Opts.BOT_DEFLATE, usual("GET / HTTP/1.1", bot, "Sec-WebSocket-Extensions: deflate-frame")},
            {Opts.BOT_DEFLATE, usual("GET / HTTP/1.1", bot)},
            {Opts.BOT_DEFLATE, usual("GET / HTTP/1.1", map, "Sec-WebSocket-Extensions: permessage-deflate")},
            {Opts.BOT_DEFLATE, usual("GET / HTTP/1.1", "Sec-WebSocket-Protocol: binary", "Sec-WebSocket-Extensions: deflate-frame")},
            {Opts.BOT_NO_PERMIT, usual("GET / HTTP/1.1", bot, "Sec-WebSocket-Extensions: permessage-deflate")},
        };
        for (Object[] c : cases) {
            Opts o = (Opts) c[0];
            byte[] request = latin((String) c[1]);
            try (Peer p = new Peer(o)) {
                p.send(request);
                byte[] response = p.head();
                Wire.Link link = p.opened();
                List<String> f = new ArrayList<>(List.of("upgrade"));
                f.addAll(List.of(o.fields()));
                f.add(hex(request));
                f.add(hex(response));
                if (link == null) {
                    f.add(p.failed == null ? "refused" : p.failed);
                } else {
                    Wire.Handshake h = link.handshake();
                    StringBuilder kept = new StringBuilder();
                    for (var e : new TreeMap<>(h.headers()).entrySet()) {
                        kept.append(kept.isEmpty() ? "" : ",").append(e.getKey()).append('=').append(text(e.getValue()));
                    }
                    f.addAll(List.of("link", link.subprotocol() == null ? "-" : link.subprotocol(), text(h.userAgent()), text(h.origin()),
                            text(h.forwardedFor()), kept.isEmpty() ? "-" : kept.toString(),
                            p.permits == null ? "-" : String.valueOf(p.permits.availablePermits())));
                }
                line(out, f.toArray(String[]::new));
            }
        }
        check("upgrades.txt", out);
    }

    /** A scripted client and the wire's link, each step a line of the transcript. */
    private static final class Script implements AutoCloseable {
        final StringBuilder out;
        final Peer peer;
        final Random masks;
        final Deflater deflater = new Deflater(Deflater.DEFAULT_COMPRESSION, true);
        final String name;

        Script(StringBuilder out, String name, Opts o, String... headers) throws Exception {
            this.out = out;
            this.name = name;
            this.masks = new Random(name.hashCode());
            List<String> f = new ArrayList<>(List.of("case", name));
            f.addAll(List.of(o.fields()));
            line(out, f.toArray(String[]::new));
            peer = new Peer(o);
            byte[] request = latin(usual("GET " + o.path + " HTTP/1.1", headers));
            peer.send(request);
            line(out, "c", hex(request));
            line(out, "h", hex(peer.head()));
            assertTrue(peer.opened() != null, name + ": no link");
            peer.read();
        }

        /** One frame of the client's as it goes on the wire. */
        byte[] frame(boolean fin, boolean rsv1, int opcode, byte[] payload, boolean masked) {
            ByteArrayOutputStream f = new ByteArrayOutputStream();
            f.write((fin ? 0x80 : 0) | (rsv1 ? 0x40 : 0) | opcode);
            int maskBit = masked ? 0x80 : 0;
            if (payload.length < 126) {
                f.write(maskBit | payload.length);
            } else if (payload.length < 65536) {
                f.write(maskBit | 126);
                f.write(payload.length >> 8);
                f.write(payload.length);
            } else {
                f.write(maskBit | 127);
                for (int i = 7; i >= 0; i--) {
                    f.write((int) ((long) payload.length >> (i * 8)));
                }
            }
            byte[] mask = new byte[4];
            if (masked) {
                masks.nextBytes(mask);
                f.write(mask, 0, 4);
            }
            for (int i = 0; i < payload.length; i++) {
                f.write(payload[i] ^ (masked ? mask[i & 3] : 0));
            }
            return f.toByteArray();
        }

        /** {@code b} deflated in the client's context with a sync flush, its tail taken off. */
        byte[] deflated(byte[] b) {
            if (b.length == 0) {
                // RFC 7692 §7.2.3.6: a message of no bytes is one empty block's head.
                return new byte[] {0};
            }
            deflater.setInput(b);
            byte[] buf = new byte[b.length + 1024];
            int n = deflater.deflate(buf, 0, buf.length, Deflater.SYNC_FLUSH);
            return Arrays.copyOf(buf, n - 4);
        }

        /** {@code b} deflated in the client's context and its stream finished, the last block final. */
        byte[] finished(byte[] b) {
            deflater.setInput(b);
            deflater.finish();
            byte[] buf = new byte[b.length + 1024];
            int n = deflater.deflate(buf, 0, buf.length, Deflater.FULL_FLUSH);
            return Arrays.copyOf(buf, n);
        }

        Script raw(byte[] b) throws IOException {
            peer.send(b);
            line(out, "c", hex(b));
            return this;
        }

        Script send(int opcode, byte[] payload) throws IOException {
            return raw(frame(true, false, opcode, payload, true));
        }

        Script send(boolean fin, boolean rsv1, int opcode, byte[] payload) throws IOException {
            return raw(frame(fin, rsv1, opcode, payload, true));
        }

        /** A whole message compressed, RSV1 set. */
        Script compressed(int opcode, byte[] payload) throws IOException {
            return raw(frame(true, true, opcode, deflated(payload), true));
        }

        Script frames(int n) throws IOException {
            for (int i = 0; i < n; i++) {
                byte[] f = peer.frame();
                assertTrue(f != null, name + ": the stream ended before frame " + i + " of " + n);
                line(out, "s", hex(f));
            }
            return this;
        }

        Script stream(int n) throws InterruptedException {
            line(out, "r", hex(peer.stream(n)));
            return this;
        }

        Script write(byte[] b) throws IOException {
            line(out, "w", hex(b));
            peer.link.write(b);
            peer.link.flush();
            peer.lastAction = System.nanoTime();
            return this;
        }

        Script map(byte[] payload) {
            line(out, "m", hex(payload));
            assertTrue(((ChannelLink) peer.link).send(WebSocketWire.binary(payload, payload.length)));
            return this;
        }

        Script stopDeflating() {
            line(out, "d");
            peer.link.stopDeflating();
            return this;
        }

        Script close(int status) {
            line(out, "x", String.valueOf(status));
            assertTrue(peer.link.close(status));
            peer.lastAction = System.nanoTime();
            return this;
        }

        Script clientEnds() throws IOException {
            line(out, "ceof");
            peer.client.shutdownOutput();
            peer.lastAction = System.nanoTime();
            return this;
        }

        Script ended() throws InterruptedException {
            peer.reader.join(15_000);
            assertTrue(peer.ended != null, name + ": the reader has not ended");
            line(out, "e", peer.ended);
            return this;
        }

        Script eof() throws IOException {
            int b;
            try {
                b = peer.client.getInputStream().read();
            } catch (java.net.SocketException e) {
                b = -1;
            }
            assertTrue(b < 0, name + ": a byte where the stream was to end: " + b);
            long ms = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - peer.lastAction);
            line(out, "eof", ms >= WebSocketWire.CLOSE_WAIT_MS - 500 ? "wait" : "now");
            return this;
        }

        @Override
        public void close() throws IOException {
            peer.close();
            deflater.end();
            synchronized (peer.stream) {
                assertTrue(peer.stream.size() == 0, name + ": bytes the reader was handed that the script did not expect: "
                        + HEX.formatHex(peer.stream.toByteArray(), 0, Math.min(64, peer.stream.size())));
            }
        }
    }

    private static final byte[] CONFIG_REQUEST = {0, 1, 19};
    private static final byte[] PACKET = {0, 3, 45, 7, 8};

    private static byte[] closeBody(int status, String reason) {
        return cat(new byte[] {(byte) (status >> 8), (byte) status}, reason.getBytes(StandardCharsets.UTF_8));
    }

    private static byte[] utf8(String s) {
        return s.getBytes(StandardCharsets.UTF_8);
    }

    private static byte[] pattern(int n, int seed) {
        byte[] b = new byte[n];
        new Random(seed).nextBytes(b);
        return b;
    }

    private interface Step {
        void run(Script s) throws Exception;
    }

    @Test
    void links() throws Exception {
        StringBuilder out = new StringBuilder();
        try {
            links(out);
        } finally {
            Files.write(Files.createDirectories(MADE).resolve("links.txt"), out.toString().getBytes(StandardCharsets.UTF_8));
        }
        check("links.txt", out);
    }

    private void links(StringBuilder out) throws Exception {
        String binary = "Sec-WebSocket-Protocol: binary";
        String bot = "Sec-WebSocket-Protocol: " + WebSocketWire.BOT_SUBPROTOCOL;
        String map = "Sec-WebSocket-Protocol: " + WebSocketWire.MAP_SUBPROTOCOL;
        String pmd = "Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits";
        byte[] all = cat(CONFIG_REQUEST, PACKET);
        byte[] reply = "the same bytes, twice, so the second is mostly a back reference".getBytes(StandardCharsets.US_ASCII);

        try (Script s = new Script(out, "stream", Opts.UPSTREAM, binary)) {
            s.send(2, new byte[] {all[0]}).send(2, Arrays.copyOfRange(all, 1, 4)).send(2, Arrays.copyOfRange(all, 4, all.length)).stream(all.length);
            s.send(2, new byte[0]).send(2, pattern(125, 1)).send(2, pattern(126, 2)).send(2, pattern(65535, 3)).send(2, pattern(65536, 4))
                    .stream(125 + 126 + 65535 + 65536);
            s.write(pattern(300, 5)).frames(1).write(pattern(125, 6)).frames(1).write(pattern(126, 7)).frames(1);
            s.write(pattern(65535, 8)).frames(1).write(pattern(65536, 9)).frames(1).write(pattern(200_000, 10)).frames(1);
            s.send(9, new byte[] {1, 2, 3}).frames(1).send(9, new byte[0]).frames(1).send(9, pattern(125, 11)).frames(1);
            s.send(10, new byte[] {4}).send(1, utf8("héllo, world")).frames(1).send(1, utf8("straße ǆ ﬁ")).frames(1).send(1, new byte[0]).frames(1);
            s.send(8, closeBody(1000, "")).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "pipelined", Opts.UPSTREAM, binary)) {
            s.raw(cat(s.frame(true, false, 2, CONFIG_REQUEST, true), s.frame(true, false, 9, new byte[] {7}, true),
                    s.frame(true, false, 2, PACKET, true), s.frame(true, false, 8, closeBody(1001, "bye"), true),
                    s.frame(true, false, 2, PACKET, true)));
            s.stream(all.length).frames(2).ended().eof();
        }
        Object[][] closes = {{"close-empty", new byte[0]}, {"close-1000-reason", closeBody(1000, "done, thanks")},
            {"close-1001", closeBody(1001, "")}, {"close-1003", closeBody(1003, "")}, {"close-1007", closeBody(1007, "")},
            {"close-1011", closeBody(1011, "")}, {"close-3000", closeBody(3000, "")}, {"close-4999", closeBody(4999, "x")},
            {"close-5000", closeBody(5000, "")}, {"close-65535", closeBody(65535, "")}, {"close-125", closeBody(1000, "r".repeat(123))}};
        for (Object[] c : closes) {
            try (Script s = new Script(out, (String) c[0], Opts.UPSTREAM, binary)) {
                s.send(8, (byte[]) c[1]).frames(1).ended().eof();
            }
        }
        // RFC 6455's protocol errors, and WebSocket08FrameDecoder's.
        Object[][] errors = {
            {"error-unmasked", (Step) s -> s.raw(s.frame(true, false, 2, CONFIG_REQUEST, false))},
            {"error-continuation-first", (Step) s -> s.send(true, false, 0, CONFIG_REQUEST)},
            {"error-message-inside-message", (Step) s -> s.send(false, false, 2, new byte[] {0}).stream(1).send(true, false, 2, new byte[] {1, 19})},
            {"error-text-inside-message", (Step) s -> s.send(false, false, 2, new byte[] {0}).stream(1).send(true, false, 1, new byte[] {65})},
            {"error-opcode-3", (Step) s -> s.send(true, false, 3, CONFIG_REQUEST)},
            {"error-opcode-7", (Step) s -> s.send(true, false, 7, CONFIG_REQUEST)},
            {"error-opcode-11", (Step) s -> s.send(true, false, 11, new byte[0])},
            {"error-opcode-15", (Step) s -> s.send(true, false, 15, new byte[0])},
            {"error-ping-fragmented", (Step) s -> s.send(false, false, 9, new byte[] {1})},
            {"error-ping-long", (Step) s -> s.send(true, false, 9, new byte[126])},
            {"error-close-long", (Step) s -> s.send(true, false, 8, closeBody(1000, "r".repeat(124)))},
            {"error-rsv1-no-extension", (Step) s -> s.send(true, true, 2, CONFIG_REQUEST)},
            {"error-rsv2", (Step) s -> s.raw(new byte[] {(byte) 0xA2, (byte) 0x80, 1, 2, 3, 4})},
            {"error-rsv3", (Step) s -> s.raw(new byte[] {(byte) 0x92, (byte) 0x80, 1, 2, 3, 4})},
            {"error-close-one-byte", (Step) s -> s.send(8, new byte[] {3})},
            {"error-close-999", (Step) s -> s.send(8, closeBody(999, ""))},
            {"error-close-0", (Step) s -> s.send(8, closeBody(0, ""))},
            {"error-close-1004", (Step) s -> s.send(8, closeBody(1004, ""))},
            {"error-close-1005", (Step) s -> s.send(8, closeBody(1005, ""))},
            {"error-close-1006", (Step) s -> s.send(8, closeBody(1006, ""))},
            {"error-close-1012", (Step) s -> s.send(8, closeBody(1012, ""))},
            {"error-close-2000", (Step) s -> s.send(8, closeBody(2000, ""))},
            {"error-close-2999", (Step) s -> s.send(8, closeBody(2999, ""))},
            {"error-close-reason-not-utf8", (Step) s -> s.send(8, new byte[] {3, (byte) 0xE8, (byte) 0xC3, 0x28})},
            {"error-too-long", (Step) s -> s.raw(new byte[] {(byte) 0x82, (byte) 0xFF, 0, 0, 0, 0, 0, 1, 0, 1, 1, 2, 3, 4})},
            {"error-length-negative", (Step) s -> s.raw(new byte[] {(byte) 0x82, (byte) 0xFF, (byte) 0x80, 0, 0, 0, 0, 0, 0, 1, 1, 2, 3, 4})},
            {"error-text-past-the-limit", (Step) s -> s.send(false, false, 1, new byte[40_000]).send(true, false, 0, new byte[40_000])},
        };
        for (Object[] e : errors) {
            try (Script s = new Script(out, (String) e[0], Opts.UPSTREAM, binary)) {
                ((Step) e[1]).run(s);
                s.frames(1).ended().eof();
            }
        }
        Object[][] badText = {{"text-not-utf8", new byte[] {(byte) 0xC3, 0x28}}, {"text-overlong", new byte[] {(byte) 0xC0, (byte) 0x80}},
            {"text-surrogate", new byte[] {(byte) 0xED, (byte) 0xA0, (byte) 0x80}}, {"text-cut", new byte[] {(byte) 0xE2, (byte) 0x82}},
            {"text-past-10ffff", new byte[] {(byte) 0xF4, (byte) 0x90, (byte) 0x80, (byte) 0x80}}};
        for (Object[] t : badText) {
            try (Script s = new Script(out, (String) t[0], Opts.UPSTREAM, binary)) {
                s.send(1, (byte[]) t[1]).frames(1).ended().eof();
            }
        }
        try (Script s = new Script(out, "fragments", Opts.UPSTREAM, binary)) {
            s.send(false, false, 2, Arrays.copyOfRange(all, 0, 2)).send(9, new byte[] {9}).frames(1);
            s.send(false, false, 0, Arrays.copyOfRange(all, 2, 5)).send(true, false, 0, Arrays.copyOfRange(all, 5, all.length)).stream(all.length);
            s.send(false, false, 1, utf8("hé")).send(false, false, 0, new byte[0]).send(true, false, 0, utf8("llo")).frames(1);
            // A character cut across two fragments is whole in the message.
            byte[] e = utf8("é");
            s.send(false, false, 1, new byte[] {e[0]}).send(true, false, 0, new byte[] {e[1]}).frames(1);
            s.send(false, false, 2, new byte[0]).send(true, false, 0, new byte[0]).send(2, PACKET).stream(PACKET.length);
        }
        try (Script s = new Script(out, "ends-between-frames", Opts.UPSTREAM, binary)) {
            s.send(2, PACKET).stream(PACKET.length).clientEnds().ended().eof();
        }
        try (Script s = new Script(out, "ends-inside-a-header", Opts.UPSTREAM, binary)) {
            s.raw(new byte[] {(byte) 0x82}).clientEnds().ended().eof();
        }
        try (Script s = new Script(out, "ends-inside-a-long-header", Opts.UPSTREAM, binary)) {
            s.raw(new byte[] {(byte) 0x82, (byte) 0xFE, 1}).clientEnds().ended().eof();
        }
        try (Script s = new Script(out, "ends-inside-a-mask", Opts.UPSTREAM, binary)) {
            s.raw(new byte[] {(byte) 0x82, (byte) 0x83, 1, 2}).clientEnds().ended().eof();
        }
        try (Script s = new Script(out, "ends-inside-a-payload", Opts.UPSTREAM, binary)) {
            s.raw(new byte[] {(byte) 0x82, (byte) 0x83, 1, 2, 3, 4, 9}).clientEnds().ended().eof();
        }
        try (Script s = new Script(out, "server-close-answered", Opts.UPSTREAM, binary)) {
            s.send(9, new byte[] {1}).frames(1).write(PACKET).frames(1).close(1000).frames(1);
            // After this side's Close: data is dropped, a ping is not answered, nothing written is sent.
            s.send(2, PACKET).send(9, new byte[] {2}).send(1, utf8("late")).write(PACKET);
            s.send(8, closeBody(1000, "")).ended().eof();
        }
        try (Script s = new Script(out, "server-close-unanswered", Opts.UPSTREAM, binary)) {
            s.send(9, new byte[] {1}).frames(1).close(1000).frames(1).send(2, CONFIG_REQUEST).ended().eof();
        }
        try (Script s = new Script(out, "server-close-then-error", Opts.UPSTREAM, binary)) {
            s.send(9, new byte[] {1}).frames(1).close(1000).frames(1).send(true, false, 3, CONFIG_REQUEST).ended().eof();
        }
        try (Script s = new Script(out, "server-close-then-bad-close", Opts.UPSTREAM, binary)) {
            s.send(9, new byte[] {1}).frames(1).close(1000).frames(1).send(8, closeBody(1005, "")).ended().eof();
        }

        try (Script s = new Script(out, "permessage-deflate", Opts.UPSTREAM, binary, pmd)) {
            s.compressed(2, CONFIG_REQUEST).compressed(2, PACKET).stream(all.length);
            s.write(reply).frames(1).write(reply).frames(1).write(new byte[] {1}).frames(1).write(pattern(70_000, 12)).frames(1);
            s.write(new byte[100_000]).frames(1);
            // A message its sender did not compress, and one of no bytes.
            s.send(2, PACKET).stream(PACKET.length).compressed(2, new byte[0]).compressed(2, PACKET).stream(PACKET.length);
            byte[] z = s.deflated(all);
            s.send(false, true, 2, Arrays.copyOfRange(z, 0, 3)).send(9, new byte[] {5}).frames(1);
            s.send(true, false, 0, Arrays.copyOfRange(z, 3, z.length)).stream(all.length);
            z = s.deflated(pattern(3000, 13));
            s.send(false, true, 2, Arrays.copyOfRange(z, 0, 1)).send(false, false, 0, Arrays.copyOfRange(z, 1, 1500))
                    .send(false, false, 0, new byte[0]).send(true, false, 0, Arrays.copyOfRange(z, 1500, z.length)).stream(3000);
            s.compressed(1, utf8("héllo, world")).frames(1).send(1, utf8("plain")).frames(1);
            s.send(9, new byte[] {6}).frames(1);
            s.stopDeflating().write(reply).frames(1).compressed(2, PACKET).stream(PACKET.length).send(1, utf8("after")).frames(1);
            s.send(8, closeBody(1000, "")).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "permessage-deflate-bound", Opts.UPSTREAM, binary, pmd)) {
            s.compressed(2, new byte[65536]).stream(65536).compressed(2, PACKET).stream(PACKET.length);
            s.compressed(2, new byte[65537]).ended().eof();
        }
        try (Script s = new Script(out, "permessage-deflate-bound-across-fragments", Opts.UPSTREAM, binary, pmd)) {
            byte[] a = s.deflated(new byte[40_000]);
            byte[] b = s.deflated(new byte[40_000]);
            // Two flushes in one message: the first fragment's tail is the message's own bytes.
            s.send(false, true, 2, cat(a, new byte[] {0, 0, (byte) 0xFF, (byte) 0xFF})).stream(40_000).send(true, false, 0, b).ended().eof();
        }
        try (Script s = new Script(out, "permessage-deflate-zeros", Opts.UPSTREAM, binary, pmd)) {
            s.compressed(2, new byte[4 << 20]).ended().eof();
        }
        try (Script s = new Script(out, "permessage-deflate-rsv1-on-a-continuation", Opts.UPSTREAM, binary, pmd)) {
            s.send(false, true, 2, new byte[0]).send(true, true, 0, s.deflated(all)).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "permessage-deflate-rsv1-on-a-ping", Opts.UPSTREAM, binary, pmd)) {
            s.send(true, true, 9, new byte[] {1}).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "permessage-deflate-not-deflate", Opts.UPSTREAM, binary, pmd)) {
            s.send(true, true, 2, new byte[] {(byte) 0xFF, (byte) 0xFF, (byte) 0xFF, (byte) 0xFF, 1, 2, 3}).ended().eof();
        }
        try (Script s = new Script(out, "permessage-deflate-final-block", Opts.UPSTREAM, binary, pmd)) {
            s.send(true, true, 2, s.finished(all)).stream(all.length);
            // The stream's last block has gone by: what comes after it inflates to nothing.
            s.send(true, true, 2, new byte[] {0x02, 0x00}).send(2, PACKET).stream(PACKET.length).send(9, new byte[] {1}).frames(1);
        }
        try (Script s = new Script(out, "permessage-deflate-text-past-the-limit", Opts.UPSTREAM, binary, pmd)) {
            s.compressed(1, new byte[65537]).ended().eof();
        }
        for (String name : new String[] {"deflate-frame", "x-webkit-deflate-frame"}) {
            try (Script s = new Script(out, name, Opts.UPSTREAM, binary, "Sec-WebSocket-Extensions: " + name)) {
                s.compressed(2, CONFIG_REQUEST).compressed(2, PACKET).stream(all.length).send(2, PACKET).stream(PACKET.length);
                // Each frame is compressed for itself, a continuation too.
                s.send(false, true, 2, s.deflated(Arrays.copyOfRange(all, 0, 4))).send(false, false, 0, Arrays.copyOfRange(all, 4, 6))
                        .send(true, true, 0, s.deflated(Arrays.copyOfRange(all, 6, all.length))).stream(all.length);
                s.write(reply).frames(1).write(reply).frames(1);
                s.compressed(1, utf8("héllo")).frames(1).send(9, new byte[] {1}).frames(1);
                s.send(8, closeBody(1000, "")).frames(1).ended().eof();
            }
        }
        try (Script s = new Script(out, "deflate-frame-bound", Opts.UPSTREAM, binary, "Sec-WebSocket-Extensions: deflate-frame")) {
            // The bound is a frame's here: two frames of one message, each under it.
            s.send(false, true, 2, s.deflated(new byte[40_000])).send(true, true, 0, s.deflated(new byte[40_000])).stream(80_000);
            s.compressed(2, new byte[65537]).ended().eof();
        }

        try (Script s = new Script(out, "bot", Opts.BOT, bot)) {
            s.send(2, PACKET).stream(PACKET.length).write(reply).frames(1).send(9, new byte[] {1}).frames(1);
            s.close(WebSocketWire.GOING_AWAY).frames(1).send(8, closeBody(1001, "")).ended().eof();
        }
        try (Script s = new Script(out, "bot-text", Opts.BOT, bot)) {
            s.send(1, utf8("hi")).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "bot-text-fragment", Opts.BOT, bot)) {
            s.send(false, false, 1, utf8("hi")).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "bot-too-big", Opts.BOT, bot)) {
            s.raw(Arrays.copyOf(s.frame(true, false, 2, new byte[70_000], true), 14)).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "bot-close-reason-not-utf8", Opts.BOT, bot)) {
            s.send(8, new byte[] {3, (byte) 0xE8, (byte) 0xC3, 0x28}).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "bot-close-internal-error", Opts.BOT, bot)) {
            s.send(9, new byte[] {1}).frames(1).close(WebSocketWire.INTERNAL_ERROR).frames(1).close(WebSocketWire.NORMAL);
            s.send(8, closeBody(1011, "")).ended().eof();
        }
        try (Script s = new Script(out, "bot-deflate", Opts.BOT_DEFLATE, bot, "Sec-WebSocket-Extensions: x-webkit-deflate-frame, permessage-deflate; client_max_window_bits")) {
            s.write(reply).frames(1).write(reply).frames(1).compressed(2, PACKET).stream(PACKET.length);
            s.stopDeflating().write(reply).frames(1).compressed(2, PACKET).stream(PACKET.length).stopDeflating().write(reply).frames(1);
            s.compressed(1, utf8("hi")).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "map", Opts.BOT, map)) {
            s.send(2, PACKET).stream(PACKET.length).map(reply).frames(1).map(new byte[0]).frames(1).map(pattern(70_000, 14)).frames(1);
            s.write(PACKET).frames(1).send(9, new byte[] {1}).frames(1).send(1, utf8("hi")).frames(1).ended().eof();
        }
        try (Script s = new Script(out, "map-close", Opts.BOT, map)) {
            s.send(9, new byte[] {1}).frames(1).map(reply).frames(1).close(WebSocketWire.GOING_AWAY).frames(1);
            s.send(8, closeBody(1001, "")).ended().eof();
        }
    }
}
