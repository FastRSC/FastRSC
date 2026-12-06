package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.ChannelFrames;
import fastrsc.server.net.FrameReader;
import fastrsc.server.protocol.ClientCommand;
import fastrsc.server.protocol.Families;
import fastrsc.server.protocol.Isaac;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.math.BigInteger;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * {@code ::world} typed in a client of every family the launcher's ports take: answered by the launcher with a game
 * message between the world's frames, the character's file written, the frame never reaching the world, and every other
 * frame carried as ever.
 */
class WorldCommandTest {

    @TempDir
    Path dir;

    private FakeLauncher launcher;
    private LocalPort port;

    @BeforeEach
    void open() throws IOException {
        launcher = new FakeLauncher(dir);
        port = LocalPort.open(InetAddress.getLoopbackAddress(), 0, FakeLauncher.REALM, launcher, launcher);
    }

    @AfterEach
    void close() {
        port.close();
    }

    /** A client logged in through the port: its socket, and an ISAAC family's ciphers. */
    private final class Client implements AutoCloseable {
        final int version;
        final Socket socket;
        final OutputStream out;
        final InputStream in;
        final FrameReader.Framing framing;
        final Isaac toWorld;
        final Isaac fromWorld;

        Client(int version, String play) throws Exception {
            this.version = version;
            framing = Families.framing(version);
            socket = new Socket(InetAddress.getLoopbackAddress(), port.port());
            socket.setSoTimeout(5000);
            out = socket.getOutputStream();
            in = socket.getInputStream();
            if (play != null) {
                out.write(GameSessionTest.play(port.port(), FakeLauncher.TOKEN, play, "").getBytes(StandardCharsets.ISO_8859_1));
                ByteArrayOutputStream head = new ByteArrayOutputStream();
                while (!head.toString(StandardCharsets.ISO_8859_1).endsWith("\r\n\r\n")) {
                    head.write(in.read());
                }
            }
            out.write(login(version, launcher.rsa));
            if (version >= 93 && version <= 177) {
                assertEquals(0, in.read(), "93 to 177's 00 before the code");
            } else if (version < 93) {
                assertArrayEquals(new byte[] {0, 0}, in.readNBytes(2), "below 93's 00 00 before the code");
            }
            assertEquals(0, in.read(), "the login's answer");
            boolean isaac = framing == FrameReader.Framing.ISAAC;
            toWorld = isaac ? new Isaac(GameSessionTest.KEYS) : null;
            fromWorld = isaac ? new Isaac(GameSessionTest.KEYS) : null;
        }

        /** A frame as the client sends it: its family's framing, an ISAAC family's opcode ciphered. */
        void send(int opcode, byte[] payload) throws IOException {
            if (framing == FrameReader.Framing.CUSTOM || framing == FrameReader.Framing.U16) {
                out.write(ChannelFrames.encode(opcode, payload, FrameReader.Head.U16));
                return;
            }
            byte[] f = ChannelFrames.encode(opcode, payload, payload.length + 1 < 160 ? FrameReader.Head.ONE : FrameReader.Head.TWO);
            cipher(f, toWorld);
            out.write(f);
        }

        /** The next frame the client reads, an ISAAC family's opcode deciphered: as the world wrote it on the channel. */
        byte[] read() throws IOException {
            byte[] f;
            switch (framing) {
                case CUSTOM -> {
                    byte[] h = in.readNBytes(2);
                    int n = (h[0] & 0xFF) << 8 | h[1] & 0xFF;
                    f = concat(h, in.readNBytes(n - 2));
                }
                case U16 -> {
                    byte[] h = in.readNBytes(2);
                    f = concat(h, in.readNBytes((h[0] & 0xFF) << 8 | h[1] & 0xFF));
                }
                default -> {
                    int b0 = in.read();
                    if (b0 < 160) {
                        f = concat(new byte[] {(byte) b0}, in.readNBytes(b0));
                    } else {
                        int b1 = in.read();
                        f = concat(new byte[] {(byte) b0, (byte) b1}, in.readNBytes((b0 - 160) * 256 + b1));
                    }
                    if (fromWorld != null) {
                        int op = f[0] == 1 ? 1 : 2;
                        f[op] = (byte) fromWorld.decode(f[op] & 0xFF);
                    }
                }
            }
            return f;
        }

        /** {@code ::<line>} as the client sends it. */
        void command(String line) throws IOException {
            send(commandOpcode(version), commandPayload(version, line));
        }

        /** What the channel carries of {@code ::<line>}: the client's frame, its opcode in the clear. */
        byte[] carried(String line) {
            byte[] p = commandPayload(version, line);
            FrameReader.Head head = framing == FrameReader.Framing.CUSTOM || framing == FrameReader.Framing.U16 ? FrameReader.Head.U16
                    : p.length + 1 < 160 ? FrameReader.Head.ONE : FrameReader.Head.TWO;
            return ChannelFrames.encode(commandOpcode(version), p, head);
        }

        @Override
        public void close() throws IOException {
            socket.close();
        }
    }

    private static void cipher(byte[] f, Isaac isaac) {
        if (isaac != null) {
            int op = f[0] == 1 ? 1 : 2;
            f[op] = (byte) isaac.encode(f[op] & 0xFF);
        }
    }

    private static byte[] concat(byte[] a, byte[] b) {
        byte[] out = new byte[a.length + b.length];
        System.arraycopy(a, 0, out, 0, a.length);
        System.arraycopy(b, 0, out, a.length, b.length);
        return out;
    }

    /** Each family's COMMAND opcode, the clients' own (38 to 69: a chat line), by the families' inbound maps. */
    private static int commandOpcode(int version) {
        if (version > 10000) {
            return 38;
        }
        return switch (version) {
            case 38, 39, 40, 69 -> 3;
            case 115, 140, 177 -> 7;
            case 196 -> 171;
            case 197, 198 -> 195;
            case 199 -> 6;
            case 200, 201 -> 32;
            case 202 -> 90;
            default -> 38;
        };
    }

    /** The command as each family's client writes it: 233 to 235's between zeros, 38 to 69's a chat line, else to a newline. */
    private static byte[] commandPayload(int version, String line) {
        String s;
        if (version >= 233 && version <= 235) {
            s = "\u0000" + line + "\u0000";
        } else if (version < 93) {
            s = "::" + line + "\n";
        } else {
            s = line + "\n";
        }
        return s.getBytes(StandardCharsets.ISO_8859_1);
    }

    // ---- each family's login, as its client sends it with the launcher's key ----

    static byte[] login(int version, RsaKeys rsa) throws IOException {
        if (version > 10000) {
            return GameSessionTest.customLogin("Wren", FakeLauncher.TOKEN, rsa, 1, new byte[0]);
        }
        if (version >= 233) {
            return GameSessionTest.login235(version, rsa, FakeLauncher.TOKEN, "Wren");
        }
        if (version >= 178) {
            return login203(version, rsa);
        }
        if (version >= 93) {
            return login177(version, rsa);
        }
        return login69(version);
    }

    private static byte[] authentic(byte[] payload) {
        return ChannelFrames.encode(0, payload, payload.length + 1 < 160 ? FrameReader.Head.ONE : FrameReader.Head.TWO);
    }

    private static byte[] rsa(byte[] plain, RsaKeys keys) {
        return new BigInteger(1, plain).modPow(keys.exponent(), keys.modulus()).toByteArray();
    }

    /** {@code DataConversions.usernameToHash}: base 37, a letter 1 to 26, a digit 27 to 36. */
    private static long hash(String name) {
        long l = 0;
        for (char c : name.toLowerCase(java.util.Locale.ROOT).toCharArray()) {
            l *= 37;
            if (c >= 'a' && c <= 'z') {
                l += 1 + c - 'a';
            } else if (c >= '0' && c <= '9') {
                l += 27 + c - '0';
            }
        }
        return l;
    }

    /** 178 to 204 (LoginPacketHandler.java:234-315): the flag and the version, two bytes, one RSA block to the end. */
    private static byte[] login203(int version, RsaKeys keys) {
        ByteBuffer plain = ByteBuffer.allocate(1 + 16 + 4 + 5 + 21);
        plain.put((byte) 10);
        for (int k : GameSessionTest.KEYS) {
            plain.putInt(k);
        }
        plain.putInt(7);
        plain.put("Wren\n".getBytes(StandardCharsets.ISO_8859_1));
        plain.put((FakeLauncher.TOKEN + "\n").getBytes(StandardCharsets.ISO_8859_1));
        byte[] block = rsa(plain.array(), keys);
        ByteBuffer p = ByteBuffer.allocate(5 + 2 + block.length);
        p.put(new byte[] {0, 0, 0, 0, (byte) version}).putShort((short) 0).put(block);
        return authentic(p.array());
    }

    /**
     * 93 to 177 (LoginPacketHandler.java:316-402): the version, past 135 a refer id, the name's hash, three RSA blocks of
     * fifteen bytes (four, the session id, seven of the password), random.dat's hash.
     */
    private static byte[] login177(int version, RsaKeys keys) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        b.write(0);
        b.write(version);
        if (version > 135) {
            b.writeBytes(new byte[2]);
        }
        b.writeBytes(ByteBuffer.allocate(8).putLong(hash("Wren")).array());
        String password = FakeLauncher.TOKEN + " ";
        for (int i = 0; i < 3; i++) {
            ByteBuffer plain = ByteBuffer.allocate(15);
            plain.put(new byte[] {0x11, 0x22, 0x33, 0x44}).putInt(1234);
            plain.put(password.substring(i * 7, i * 7 + 7).getBytes(StandardCharsets.ISO_8859_1));
            byte[] block = rsa(plain.array(), keys);
            b.write(block.length);
            b.writeBytes(block);
        }
        b.writeBytes(new byte[4]);
        return authentic(b.toByteArray());
    }

    /** 14 to 92 (LoginPacketHandler.java:403-465): the name's hash, 20 bytes of password, the protocol, u16 framed. */
    private static byte[] login69(int version) {
        int protocol = switch (version) {
            case 38 -> 5;
            case 39 -> 6;
            default -> version;
        };
        ByteBuffer p = ByteBuffer.allocate(30);
        p.putLong(hash("Wren"));
        p.put(FakeLauncher.TOKEN.getBytes(StandardCharsets.ISO_8859_1));
        p.putShort((short) protocol);
        return ChannelFrames.encode(0, p.array(), FrameReader.Head.U16);
    }

    // ---- the tests ----

    @ParameterizedTest
    @ValueSource(ints = {10010, 38, 39, 40, 69, 115, 140, 177, 196, 197, 198, 199, 200, 201, 202, 203, 233, 234, 235})
    void a_world_command_is_answered_by_the_launcher_and_never_reaches_the_world(int version) throws Exception {
        try (Client c = new Client(version, null)) {
            FakeLauncher.FakeLink.Open o = launcher.link.opens.poll(5, TimeUnit.SECONDS);
            assertNotNull(o);
            assertEquals(version, o.version());
            assertEquals(1, o.world(), "the file's default");

            byte[] welcome = ClientCommand.serverMessage(version, "Welcome");
            launcher.link.channel.data(welcome, 0, welcome.length);
            assertArrayEquals(welcome, c.read(), "the world's frame");

            c.command("world 2");
            assertArrayEquals(ClientCommand.serverMessage(version, "Log out and back in to switch to world 2"), c.read(),
                    "the launcher's game message, its opcode ciphered in turn");
            assertEquals("2", launcher.characters.world("Wren", FakeLauncher.REALM), "the file written");
            assertNull(launcher.link.sent.poll(200, TimeUnit.MILLISECONDS), "nothing of it sent to the world");

            c.command("worlds 2");
            assertArrayEquals(c.carried("worlds 2"), launcher.link.sent.poll(5, TimeUnit.SECONDS), "another command, as sent");
            if (version < 93) {
                c.send(3, "hello\n".getBytes(StandardCharsets.ISO_8859_1));
                assertArrayEquals(ChannelFrames.encode(3, "hello\n".getBytes(StandardCharsets.ISO_8859_1), FrameReader.Head.U16),
                        launcher.link.sent.poll(5, TimeUnit.SECONDS), "chat, as sent");
            }

            launcher.link.channel.data(welcome, 0, welcome.length);
            assertArrayEquals(welcome, c.read(), "the world's frames after it, an ISAAC family's cipher still in step");
        }
    }

    /** A {@code ::world} read while a frame of the world's is part-way in is answered once that frame is whole. */
    @Test
    void the_answer_waits_for_the_worlds_frame_in_progress() throws Exception {
        try (Client c = new Client(235, null)) {
            assertNotNull(launcher.link.opens.poll(5, TimeUnit.SECONDS));
            byte[] big = ClientCommand.serverMessage(235, "m".repeat(300));
            launcher.link.channel.data(big, 0, 100);
            c.command("world 2");
            assertEquals("2", waitForFile("2"));
            launcher.link.channel.data(big, 100, big.length - 100);
            assertArrayEquals(big, c.read(), "the world's frame whole first");
            assertArrayEquals(ClientCommand.serverMessage(235, "Log out and back in to switch to world 2"), c.read());
        }
    }

    private String waitForFile(String want) throws Exception {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        String w;
        while (!(w = launcher.characters.world("Wren", FakeLauncher.REALM)).equals(want) && System.nanoTime() < deadline) {
            Thread.sleep(10);
        }
        return w;
    }

    @Test
    void its_answers() throws Exception {
        int v = 10010;
        try (Client c = new Client(v, null)) {
            assertNotNull(launcher.link.opens.poll(5, TimeUnit.SECONDS));
            c.command("world");
            assertArrayEquals(ClientCommand.serverMessage(v, "You are on world 1; your next login goes to the default world (1)"), c.read());
            assertArrayEquals(ClientCommand.serverMessage(v, "Worlds: 1, 2, 3 (full)"), c.read());

            c.command("WORLD 3");
            assertArrayEquals(ClientCommand.serverMessage(v, "Log out and back in to switch to world 3"), c.read(), "any case; a full world too");
            c.command("world");
            assertArrayEquals(ClientCommand.serverMessage(v, "You are on world 1; your next login goes to world 3"), c.read());
            c.read();

            c.command("world 9");
            assertArrayEquals(ClientCommand.serverMessage(v, "There is no world 9"), c.read());
            c.command("world two");
            assertArrayEquals(ClientCommand.serverMessage(v, "::world takes a world's number or default"), c.read());
            c.command("world 2 3");
            assertArrayEquals(ClientCommand.serverMessage(v, "::world takes a world's number or default"), c.read());
            assertEquals("3", launcher.characters.world("Wren", FakeLauncher.REALM), "nothing written for those");

            int told = launcher.worldsSet.get();
            c.command("world Default");
            assertArrayEquals(ClientCommand.serverMessage(v, "Log out and back in to switch to the default world"), c.read());
            assertEquals("default", launcher.characters.world("Wren", FakeLauncher.REALM));
            assertEquals(told + 1, launcher.worldsSet.get(), "the window told");
            assertNull(launcher.link.sent.poll(200, TimeUnit.MILLISECONDS), "none of them sent to the world");
        }
        assertEquals(List.of(), launcher.log.stream().filter(l -> l.contains("could not")).toList());
    }

    /**
     * A GUI client sends its own choice of world with each login of its session ({@code POST /play}): a {@code ::world}
     * typed on its connection leads its next logins while it sends the same choice and the file says what was typed.
     */
    @Test
    void a_world_command_leads_the_clients_own_choice_until_either_changes() throws Exception {
        try (Client c = new Client(10010, "{\"world\":2}")) {
            assertEquals(2, launcher.link.opens.poll(5, TimeUnit.SECONDS).world());
            c.command("world 1");
            c.read();
            assertEquals("1", launcher.characters.world("Wren", FakeLauncher.REALM));
        }
        try (Client c = new Client(10010, "{\"world\":2}")) {
            assertEquals(1, launcher.link.opens.poll(5, TimeUnit.SECONDS).world(), "the command's world, the client's choice the same");
            c.command("world");
            assertArrayEquals(ClientCommand.serverMessage(10010, "You are on world 1; your next login goes to world 1"), c.read());
            c.read();
        }
        assertEquals("1", launcher.characters.world("Wren", FakeLauncher.REALM), "written as the world it went to");
        launcher.characters.write("Wren", FakeLauncher.REALM, "default");
        try (Client _ = new Client(10010, "{\"world\":2}")) {
            assertEquals(2, launcher.link.opens.poll(5, TimeUnit.SECONDS).world(), "the file written since: the client's choice");
        }

        try (Client c = new Client(10010, "{\"world\":2}")) {
            assertEquals(2, launcher.link.opens.poll(5, TimeUnit.SECONDS).world());
            c.command("world 1");
            c.read();
        }
        try (Client _ = new Client(10010, "{\"world\":\"default\"}")) {
            assertEquals(1, launcher.link.opens.poll(5, TimeUnit.SECONDS).world(), "another choice: the client's");
        }
        try (Client _ = new Client(10010, "{\"world\":2}")) {
            assertEquals(2, launcher.link.opens.poll(5, TimeUnit.SECONDS).world(), "and the command's ended");
        }
    }
}
