package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.ChannelFrames;
import fastrsc.server.net.FrameReader;
import fastrsc.server.protocol.Isaac;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.math.BigInteger;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Logins ended on a realm's port (docs/launcher-tunnel.md §4), each block encrypted as its client encrypts it with the
 * key the launcher hands out: the custom client's and a 235 client's; then the frames carried whole both ways. What a
 * client sees is what the world's own port would show it (§13): the pre-login requests answered as the world answers
 * them, no wait for a login, the forced close after the world ends a channel, and a link's gap passed over.
 */
class GameSessionTest {

    static final int[] KEYS = {0x11223344, -2, 0x7fffffff, 9};

    @TempDir
    Path dir;

    private FakeLauncher launcher;
    private LocalPort port;

    @BeforeEach
    void open() throws IOException {
        launcher = new FakeLauncher(dir);
        port = LocalPort.open(java.net.InetAddress.getLoopbackAddress(), 0, FakeLauncher.REALM, launcher, launcher);
    }

    @AfterEach
    void close() {
        port.close();
    }

    private Socket connect() throws IOException {
        Socket s = new Socket(InetAddress.getLoopbackAddress(), port.port());
        s.setSoTimeout(5000);
        return s;
    }

    // ---- the custom client ----

    /** The custom client's login frame (LoginPacketHandler.java:476-535): its password in an RSA block. */
    static byte[] customLogin(String name, String password, RsaKeys keys, long uid, byte[] limits) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(10010);
        d.write((name + "\n").getBytes(StandardCharsets.ISO_8859_1));
        d.writeByte(1);
        byte[] pw = rsa((password + " ".repeat(20 - password.length()) + "nonce").getBytes(StandardCharsets.ISO_8859_1), keys);
        d.writeShort(pw.length);
        d.write(pw);
        byte[] details = rsa("details".getBytes(StandardCharsets.ISO_8859_1), keys);
        d.writeShort(details.length);
        d.write(details);
        d.writeLong(uid);
        d.write(limits);
        return ChannelFrames.encode(0, b.toByteArray(), FrameReader.Head.U16);
    }

    private static byte[] rsa(byte[] plain, RsaKeys keys) {
        return new BigInteger(1, plain).modPow(keys.exponent(), keys.modulus()).toByteArray();
    }

    @Test
    void the_custom_clients_configs_carry_the_launchers_key_and_its_login_opens_the_characters_world() throws Exception {
        RsaKeys keys;
        try (Socket s = connect()) {
            s.getOutputStream().write(new byte[] {0, 1, 19});
            byte[] configs = s.getInputStream().readAllBytes();
            assertEquals(configs.length, (configs[0] & 0xFF) << 8 | configs[1] & 0xFF);
            String text = new String(configs, StandardCharsets.ISO_8859_1);
            assertEquals(true, text.contains("\u0001" + launcher.rsa.exponent() + "\n" + launcher.rsa.modulus() + "\n"), "the launcher's key");
            keys = launcher.rsa;
        }
        launcher.characters.write("Wren", FakeLauncher.REALM, "2");
        try (Socket s = connect()) {
            OutputStream out = s.getOutputStream();
            InputStream in = s.getInputStream();
            out.write(customLogin("wren", FakeLauncher.TOKEN, keys, 77, new byte[] {1, 2, 3}));
            assertEquals(0, in.read(), "OPENED's code is the login's answer");
            FakeLauncher.FakeLink.Open o = launcher.link.opens.poll(5, TimeUnit.SECONDS);
            assertNotNull(o);
            assertEquals(2, o.world(), "the file's world");
            assertEquals(10010, o.version());
            assertEquals("wren", o.username());
            assertEquals(77, o.uid());
            assertArrayEquals(new byte[] {1, 2, 3}, o.limits());

            // A server frame cut in two is written whole; the custom u16 counts itself and the opcode.
            byte[] frame = {0, 5, 42, 9, 9};
            launcher.link.channel.data(frame, 0, 2);
            launcher.link.channel.data(frame, 2, 3);
            assertArrayEquals(frame, in.readNBytes(5));
            out.write(ChannelFrames.encode(50, new byte[] {7, 8}, FrameReader.Head.U16));
            assertArrayEquals(new byte[] {0, 3, 50, 7, 8}, launcher.link.sent.poll(5, TimeUnit.SECONDS));
        }
        assertEquals("wren", launcher.link.closed.poll(5, TimeUnit.SECONDS), "the client gone, its channel closed");
    }

    @Test
    void a_wrong_token_or_another_users_character_is_refused_with_the_familys_code() throws Exception {
        try (Socket s = connect()) {
            s.getOutputStream().write(customLogin("Wren", "zzzzzzzzzzzzzzzzzzzz", launcher.rsa, 1, new byte[0]));
            assertEquals(3, s.getInputStream().read(), "invalid credentials");
            assertEquals(-1, s.getInputStream().read());
        }
        try (Socket s = connect()) {
            s.getOutputStream().write(customLogin("Stranger", FakeLauncher.TOKEN, launcher.rsa, 1, new byte[0]));
            assertEquals(3, s.getInputStream().read(), "invalid credentials");
        }
        assertNull(launcher.link.opens.poll(200, TimeUnit.MILLISECONDS), "no channel opened");
    }

    @Test
    void the_worlds_refusal_is_the_logins_answer() throws Exception {
        launcher.link.status = openrsc.botlink.BotLink.Status.REFUSED;
        launcher.link.code = 4;
        try (Socket s = connect()) {
            s.getOutputStream().write(customLogin("Wren", FakeLauncher.TOKEN, launcher.rsa, 1, new byte[0]));
            assertEquals(4, s.getInputStream().read());
            assertEquals(-1, s.getInputStream().read());
        }
    }

    /**
     * A THROTTLED open is the login's answer at once, its family's code for too many logins, and the connection closed, as
     * the world's own port answers a login over its rate (LoginPacketHandler.java:198-205): bot-link throws it rather than
     * waiting it out ({@link Tunnel#linkOptions}).
     */
    @Test
    void a_throttled_open_is_the_logins_answer_at_once() throws Exception {
        assertEquals(false, Tunnel.linkOptions().waitOutThrottled(), "bot-link leaves THROTTLED to the launcher");
        assertEquals(0, Tunnel.linkOptions().lingerMs(), "no linger for a batch");
        launcher.link.status = openrsc.botlink.BotLink.Status.THROTTLED;
        launcher.link.code = 7;
        try (Socket s = connect()) {
            s.getOutputStream().write(customLogin("Wren", FakeLauncher.TOKEN, launcher.rsa, 1, new byte[0]));
            assertEquals(7, s.getInputStream().read(), "too many logins");
            assertEquals(-1, s.getInputStream().read());
        }
    }

    // ---- a 235 client ----

    /** XTEA's encipher, the inverse of the login block's decipher. */
    private static byte[] encipher(byte[] data, int[] keys) {
        final int delta = 0x9e3779b9;
        ByteBuffer in = ByteBuffer.wrap(data);
        ByteBuffer out = ByteBuffer.allocate(data.length);
        for (int i = 0; i < data.length / 8; i++) {
            int v0 = in.getInt();
            int v1 = in.getInt();
            int sum = 0;
            for (int j = 0; j < 32; j++) {
                v0 += (((v1 << 4) ^ (v1 >>> 5)) + v1) ^ (sum + keys[sum & 3]);
                sum += delta;
                v1 += (((v0 << 4) ^ (v0 >>> 5)) + v0) ^ (sum + keys[(sum >>> 11) & 3]);
            }
            out.putInt(v0).putInt(v1);
        }
        out.put(in);
        return out.array();
    }

    /** A 235 client's login frame (LoginPacketHandler.java:105-196): the RSA block, the XTEA block under its keys. */
    static byte[] login235(RsaKeys rsa, String password, String username) {
        return login235(235, rsa, password, username);
    }

    /** {@link #login235(RsaKeys, String, String)} of a client of {@code version}, 233 to 235. */
    static byte[] login235(int version, RsaKeys rsa, String password, String username) {
        ByteBuffer plain = ByteBuffer.allocate(61);
        plain.put((byte) 10);
        for (int k : KEYS) {
            plain.putInt(k);
        }
        plain.put((password + " ".repeat(20 - password.length())).getBytes(StandardCharsets.UTF_8));
        plain.put((byte) 0);
        for (int i = 0; i < 5; i++) {
            plain.putInt(i + 1);
        }
        plain.put((byte) 1).put((byte) 2).put((byte) 3);
        byte[] block = new BigInteger(plain.array()).modPow(rsa.exponent(), rsa.modulus()).toByteArray();
        ByteArrayOutputStream x = new ByteArrayOutputStream();
        x.write(0);
        for (int i = 0; i < 6; i++) {
            x.writeBytes(ByteBuffer.allocate(4).putInt(100 + i).array());
        }
        x.writeBytes(username.getBytes(StandardCharsets.UTF_8));
        byte[] xtea = encipher(x.toByteArray(), KEYS);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.writeBytes(new byte[] {0, 0, 0, 0, (byte) version});
        out.write(block.length >> 8);
        out.write(block.length);
        out.writeBytes(block);
        out.write(xtea.length >> 8);
        out.write(xtea.length);
        out.writeBytes(xtea);
        byte[] p = out.toByteArray();
        return ChannelFrames.encode(0, p, p.length + 1 >= 160 ? FrameReader.Head.TWO : FrameReader.Head.ONE);
    }

    @Test
    void a_235_login_is_decrypted_with_the_launchers_key_and_its_frames_ciphered_toward_the_client_alone() throws Exception {
        try (Socket s = connect()) {
            OutputStream out = s.getOutputStream();
            InputStream in = s.getInputStream();
            out.write(login235(launcher.rsa, FakeLauncher.TOKEN, "Robin"));
            // The four-byte session id the timer sends a client that sent nothing comes first only when nothing was read.
            assertEquals(0, in.read(), "OPENED's code");
            FakeLauncher.FakeLink.Open o = launcher.link.opens.poll(5, TimeUnit.SECONDS);
            assertNotNull(o);
            assertEquals(235, o.version());
            assertEquals(1, o.world(), "default: the busiest world not full");
            assertEquals("Robin", o.username());

            Isaac fromWorld = new Isaac(KEYS);
            Isaac toWorld = new Isaac(KEYS);
            // The world's join: a one-byte-length frame, the payload's last byte before the opcode, in the clear.
            launcher.link.channel.data(new byte[] {3, 9, 33, 8}, 0, 4);
            byte[] got = in.readNBytes(4);
            assertEquals(3, got[0]);
            assertEquals(9, got[1]);
            assertEquals(33, fromWorld.decode(got[2] & 0xFF), "the opcode ciphered for the client");
            assertEquals(8, got[3]);

            out.write(new byte[] {1, (byte) toWorld.encode(67)});
            byte[] f = launcher.link.sent.poll(5, TimeUnit.SECONDS);
            assertArrayEquals(new byte[] {1, 67}, f, "the client's opcode deciphered for the world");
        }
    }

    /**
     * The world's logout: its confirm, opcode 4 for 235 (Payload235Generator.java:26), written and then the connection
     * closed (ActionSender.java:1130-1146). Here behind a burst the client has still to read, and handed on as the link's
     * reader hands them, the frames and then the channel's end on one thread.
     */
    @Test
    void the_worlds_end_of_a_channel_writes_every_frame_it_sent_then_closes_the_clients_socket() throws Exception {
        try (Socket s = connect()) {
            OutputStream out = s.getOutputStream();
            InputStream in = s.getInputStream();
            out.write(login235(launcher.rsa, FakeLauncher.TOKEN, "Robin"));
            assertEquals(0, in.read(), "OPENED's code");
            assertNotNull(launcher.link.opens.poll(5, TimeUnit.SECONDS));

            int burst = 5000;
            for (int i = 0; i < burst; i++) {
                launcher.link.channel.data(new byte[] {3, 9, 33, 8}, 0, 4);
            }
            launcher.link.channel.data(new byte[] {1, 4}, 0, 2);
            launcher.link.listener.ended(openrsc.botlink.Channel.End.CLOSED_BY_SERVER, null);

            byte[] got = in.readAllBytes();
            assertEquals(burst * 4 + 2, got.length, "every frame before the end, then the end of the stream");
            Isaac fromWorld = new Isaac(KEYS);
            for (int i = 0; i < burst; i++) {
                fromWorld.decode(got[i * 4 + 2] & 0xFF);
            }
            assertEquals(1, got[burst * 4]);
            assertEquals(4, fromWorld.decode(got[burst * 4 + 1] & 0xFF), "the logout's confirm, last");
        }
        assertNull(launcher.link.closed.poll(200, TimeUnit.MILLISECONDS), "no CLOSE for a channel the world ended");
    }

    @Test
    void a_235_login_that_is_not_the_launchers_key_is_closed_unopened() throws Exception {
        java.security.KeyPairGenerator g = java.security.KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        java.security.KeyPair kp = g.generateKeyPair();
        RsaKeys other = new RsaKeys((java.security.interfaces.RSAPublicKey) kp.getPublic(),
                (java.security.interfaces.RSAPrivateKey) kp.getPrivate());
        try (Socket s = connect()) {
            s.getOutputStream().write(login235(other, FakeLauncher.TOKEN, "Robin"));
            int r = s.getInputStream().read();
            assertEquals(true, r == -1 || r == 3, "closed, or refused: " + r);
        }
        assertNull(launcher.link.opens.poll(200, TimeUnit.MILLISECONDS));
    }

    /**
     * The session id at 640 ms from the accept, as the world's own port sends it on the shared timer
     * ({@code PreLoginGate}, RSCSessionIdSender.java:26-44): four bytes to a client that sent nothing, eight after a 196 to
     * 204 client's session request, and from the TCP accept for an upgraded connection too.
     */
    @Test
    void the_session_id_comes_at_640_ms_from_the_accept() throws Exception {
        for (int kind = 0; kind < 3; kind++) {
            long t0 = System.nanoTime();
            try (Socket s = connect()) {
                InputStream in = s.getInputStream();
                if (kind == 1) {
                    s.getOutputStream().write(new byte[] {2, 12, 32});
                } else if (kind == 2) {
                    s.getOutputStream().write(play(port.port(), FakeLauncher.TOKEN, "{\"world\":2}", "")
                            .getBytes(StandardCharsets.ISO_8859_1));
                    head(in);
                }
                byte[] id = in.readNBytes(kind == 1 ? 8 : 4);
                long ms = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - t0);
                assertEquals(kind == 1 ? 8 : 4, id.length);
                assertEquals(true, ms >= 635 && ms <= 740, "kind " + kind + ": " + ms + " ms");
            }
        }
    }

    // ---- POST /play ----

    static String play(int port, String token, String body, String extra) {
        return "POST /play HTTP/1.1\r\nHost: 127.0.0.1:" + port + "\r\n"
                + (token == null ? "" : "Authorization: Bearer " + token + "\r\n") + extra
                + "Connection: Upgrade\r\nUpgrade: fastrsc-game\r\nContent-Type: application/json\r\nContent-Length: "
                + body.length() + "\r\n\r\n" + body;
    }

    private static String head(InputStream in) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        while (!b.toString(StandardCharsets.ISO_8859_1).endsWith("\r\n\r\n")) {
            int c = in.read();
            if (c < 0) {
                break;
            }
            b.write(c);
        }
        return b.toString(StandardCharsets.ISO_8859_1);
    }

    @Test
    void an_upgraded_connections_login_goes_to_its_world_and_writes_it_once_in() throws Exception {
        try (Socket s = connect()) {
            OutputStream out = s.getOutputStream();
            InputStream in = s.getInputStream();
            out.write(play(port.port(), FakeLauncher.TOKEN, "{\"world\":2}", "").getBytes(StandardCharsets.ISO_8859_1));
            assertEquals("HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: fastrsc-game\r\n\r\n", head(in));
            assertEquals("default", launcher.characters.world("Wren", FakeLauncher.REALM), "not written before the login");
            out.write(customLogin("Wren", FakeLauncher.TOKEN, launcher.rsa, 1, new byte[0]));
            assertEquals(0, in.read());
            assertEquals(2, launcher.link.opens.poll(5, TimeUnit.SECONDS).world());
            assertEquals("2", launcher.characters.world("Wren", FakeLauncher.REALM), "written once the login is in");
        }
    }

    @Test
    void an_upgraded_login_refused_writes_nothing() throws Exception {
        launcher.link.status = openrsc.botlink.BotLink.Status.REFUSED;
        launcher.link.code = 4;
        try (Socket s = connect()) {
            OutputStream out = s.getOutputStream();
            InputStream in = s.getInputStream();
            out.write(play(port.port(), FakeLauncher.TOKEN, "{\"world\":2}", "").getBytes(StandardCharsets.ISO_8859_1));
            head(in);
            out.write(customLogin("Wren", FakeLauncher.TOKEN, launcher.rsa, 1, new byte[0]));
            assertEquals(4, in.read());
        }
        assertEquals("default", launcher.characters.world("Wren", FakeLauncher.REALM));
    }

    @Test
    void an_upgrade_is_refused_before_the_101_for_a_bad_token_an_origin_an_unknown_or_full_world() throws Exception {
        String[][] cases = {
            {"zzzzzzzzzzzzzzzzzzzz", "{\"world\":2}", "", "HTTP/1.1 401 "},
            {FakeLauncher.TOKEN, "{\"world\":2}", "Origin: http://evil.example\r\n", "HTTP/1.1 403 "},
            {FakeLauncher.TOKEN, "{\"world\":9}", "", "HTTP/1.1 404 "},
            {FakeLauncher.TOKEN, "{\"world\":3}", "", "HTTP/1.1 409 "},
            {FakeLauncher.TOKEN, "{\"world\":\"x\"}", "", "HTTP/1.1 400 "},
        };
        for (String[] c : cases) {
            try (Socket s = connect()) {
                s.getOutputStream().write(play(port.port(), c[0], c[1], c[2]).getBytes(StandardCharsets.ISO_8859_1));
                String all = new String(s.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
                assertEquals(true, all.startsWith(c[3]) && all.contains("\"error\":"), c[1] + " " + c[2] + ": " + all);
                assertEquals(false, all.toLowerCase(java.util.Locale.ROOT).contains("access-control"), "no CORS header");
            }
        }
        assertNull(launcher.link.opens.poll(200, TimeUnit.MILLISECONDS));
    }

    // ---- what a direct connection would see (docs/launcher-tunnel.md §13) ----

    /** A frame as the transport reads it off a connection with no player. */
    private static fastrsc.server.net.Frame frame(byte[] wire, FrameReader.Head head) {
        byte[] payload = java.util.Arrays.copyOfRange(wire, 3, wire.length);
        return new fastrsc.server.net.Frame(wire[2] & 0xFF, payload, wire.length, false, payload.length, head);
    }

    /** A connection that records what the session does to it. */
    static final class Recorded implements fastrsc.server.net.Connection {
        final java.util.concurrent.LinkedBlockingQueue<byte[]> written = new java.util.concurrent.LinkedBlockingQueue<>();
        volatile long closedAfterWritesAt;
        volatile long closedAt;
        final java.util.concurrent.CountDownLatch closedOutright = new java.util.concurrent.CountDownLatch(1);

        public int ordinal() {
            return 0;
        }

        public int clientPort() {
            return 1;
        }

        public String hostAddress() {
            return "127.0.0.1";
        }

        @Override
        public long acceptedNanos() {
            return 0;
        }

        public long bytesHandled() {
            return 0;
        }

        public boolean closed() {
            return closedAt != 0;
        }

        public void write(byte[] bytes) {
            written.add(bytes);
        }

        public long bytesWritten() {
            return 0;
        }

        public boolean closing() {
            return closedAt != 0 || closedAfterWritesAt != 0;
        }

        public void close() {
            closedAt = System.nanoTime();
            closedOutright.countDown();
        }

        public void closeAfterWrites() {
            closedAfterWritesAt = System.nanoTime();
        }

        public void joined(boolean joined) {}

        public void authentic(Isaac in, FrameReader.OpcodeCheck check) {}

        public void plain(FrameReader.Framing framing) {}

        public fastrsc.server.net.FrameDecoder.Client client() {
            return fastrsc.server.net.FrameDecoder.Client.CUSTOM;
        }
    }

    /**
     * Upstream gives a connection no time-out before its login (Server.java:496-554), nor does the world's own port: once
     * its session id is sent, nothing of the launcher's is left to end a connection that sends nothing.
     */
    @Test
    void a_connection_may_wait_for_its_login_as_long_as_it_likes() throws Exception {
        Recorded c = new Recorded();
        GameSession s = new GameSession(launcher, FakeLauncher.REALM, c, System.nanoTime(), null);
        s.start();
        assertEquals(4, c.written.poll(5, TimeUnit.SECONDS).length, "the session id, to a client that sent nothing");
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (s.timersPending() > 0 && System.nanoTime() < deadline) {
            Thread.sleep(10);
        }
        assertEquals(0, s.timersPending(), "no timer left that could close it");
        assertEquals(false, c.closing());
        s.end();
    }

    /**
     * The world ends a channel: its frames are written and the connection closed after them, and 2.5 s on it is closed
     * outright whatever the client has still to take, as the "Free channel memory" event closes the world's own socket
     * (World.java:895-916).
     */
    @Test
    void a_channel_the_world_ended_is_closed_outright_two_and_a_half_seconds_on() throws Exception {
        Recorded c = new Recorded();
        GameSession s = new GameSession(launcher, FakeLauncher.REALM, c, System.nanoTime(), null);
        s.start();
        s.read(frame(customLogin("Wren", FakeLauncher.TOKEN, launcher.rsa, 1, new byte[0]), FrameReader.Head.U16));
        assertNotNull(launcher.link.opens.poll(5, TimeUnit.SECONDS));
        byte[] answer;
        do {
            answer = c.written.poll(5, TimeUnit.SECONDS);
        } while (answer != null && answer.length != 1);
        assertNotNull(answer, "the login's answer");
        long ended = System.nanoTime();
        launcher.link.listener.ended(openrsc.botlink.Channel.End.CLOSED_BY_SERVER, null);
        assertEquals(true, c.closedAfterWritesAt != 0, "closed once what was written is out");
        assertEquals(true, c.closedOutright.await(5, TimeUnit.SECONDS), "and then outright");
        long ms = TimeUnit.NANOSECONDS.toMillis(c.closedAt - ended);
        assertEquals(true, ms >= GameSession.FREE_CHANNEL_MS - 50 && ms < GameSession.FREE_CHANNEL_MS + 1000, ms + " ms");
    }

    /**
     * A lost link: what the client sends while its channel is between links is kept and goes in order once it is
     * reattached, as a stalled socket's bytes reach the world late rather than not at all.
     */
    @Test
    void frames_sent_while_the_link_is_down_go_once_it_is_reattached() throws Exception {
        try (Socket s = connect()) {
            OutputStream out = s.getOutputStream();
            InputStream in = s.getInputStream();
            out.write(customLogin("Wren", FakeLauncher.TOKEN, launcher.rsa, 1, new byte[0]));
            assertEquals(0, in.read());
            assertNotNull(launcher.link.opens.poll(5, TimeUnit.SECONDS));
            launcher.link.listener.lost();
            out.write(ChannelFrames.encode(50, new byte[] {1}, FrameReader.Head.U16));
            out.write(ChannelFrames.encode(51, new byte[] {2}, FrameReader.Head.U16));
            assertNull(launcher.link.sent.poll(300, TimeUnit.MILLISECONDS), "nothing sent between links");
            launcher.link.listener.reattached(null);
            assertArrayEquals(new byte[] {0, 2, 50, 1}, launcher.link.sent.poll(5, TimeUnit.SECONDS));
            assertArrayEquals(new byte[] {0, 2, 51, 2}, launcher.link.sent.poll(5, TimeUnit.SECONDS));
            out.write(ChannelFrames.encode(52, new byte[] {3}, FrameReader.Head.U16));
            assertArrayEquals(new byte[] {0, 2, 52, 3}, launcher.link.sent.poll(5, TimeUnit.SECONDS), "then as ever");
        }
    }

    /**
     * A lost link whose reopen the world refuses, as it refuses a reattach-only open when it holds no player of the
     * channel's (its JVM restarted, or the activity time-out past): the client's socket closes, the client at its login
     * screen as a direct client whose server went away.
     */
    @Test
    void a_refused_reopen_closes_the_clients_socket() throws Exception {
        try (Socket s = connect()) {
            OutputStream out = s.getOutputStream();
            InputStream in = s.getInputStream();
            out.write(customLogin("Wren", FakeLauncher.TOKEN, launcher.rsa, 1, new byte[0]));
            assertEquals(0, in.read());
            assertNotNull(launcher.link.opens.poll(5, TimeUnit.SECONDS));
            launcher.link.listener.lost();
            launcher.link.listener.ended(openrsc.botlink.Channel.End.LINK_LOST,
                    new openrsc.botlink.BotLink.OpenRefused("Wren", openrsc.botlink.BotLink.Status.REFUSED, 0));
            s.setSoTimeout(5_000);
            assertEquals(-1, in.read(), "the client's connection ends");
        }
    }

    /**
     * The world answers a forgotten password with recovery off as 0 and the close (LoginPacketHandler.java:801-856,
     * D-no-recovery), and takes a request of no opcode it names as nothing (:467-470): so does the launcher.
     */
    @Test
    void the_pre_login_requests_are_answered_as_the_world_answers_them() throws Exception {
        try (Socket s = connect()) {
            s.getOutputStream().write(ChannelFrames.encode(4, "wren\n".getBytes(StandardCharsets.ISO_8859_1), FrameReader.Head.U16));
            assertArrayEquals(new byte[] {0}, s.getInputStream().readAllBytes(), "a custom forgotten password");
        }
        try (Socket s = connect()) {
            s.getOutputStream().write(ChannelFrames.encode(4, new byte[8], FrameReader.Head.ONE));
            assertArrayEquals(new byte[] {0, 0, 0}, s.getInputStream().readAllBytes(), "an authentic one");
        }
        try (Socket s = connect()) {
            byte[] r = "wren\nold\nnew\n12345678a\nb\nc\nd\ne\n".getBytes(StandardCharsets.ISO_8859_1);
            s.getOutputStream().write(ChannelFrames.encode(8, r, FrameReader.Head.U16));
            assertArrayEquals(new byte[] {0}, s.getInputStream().readAllBytes(), "a custom recovery");
        }
        try (Socket s = connect()) {
            s.getOutputStream().write(ChannelFrames.encode(8, "wren\nold\nnew\n123".getBytes(StandardCharsets.ISO_8859_1), FrameReader.Head.U16));
            assertArrayEquals(new byte[0], s.getInputStream().readAllBytes(), "one too short for its uid, closed unanswered");
        }
        try (Socket s = connect()) {
            OutputStream out = s.getOutputStream();
            out.write(ChannelFrames.encode(77, new byte[20], FrameReader.Head.U16));
            out.write(customLogin("Wren", FakeLauncher.TOKEN, launcher.rsa, 1, new byte[0]));
            assertEquals(0, s.getInputStream().read(), "an opcode of no request is nothing; the login after it goes in");
        }
    }
}
