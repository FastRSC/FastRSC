package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import com.sun.net.httpserver.HttpServer;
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
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import openrsc.botlink.Wire;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The native {@code fastrsc-cli} (launcher-rs) end to end, held to the Java tunnel it was ported from: run as a
 * subprocess, {@code tunnel}, against a stand-in website and a stand-in world JVM's bot-transport endpoint (ws:// on
 * loopback), clients of every family scripted against it, and what it wrote, printed, answered the clients and sent the
 * world compared, byte for byte but for the home folder and the ports, with the transcript the Java tunnel made of the
 * same run, frozen in {@code launcher-rs/tests/vectors/tunnel.txt}. With {@code FASTRSC_WRITE_VECTORS=1} the native
 * one's is written there instead.
 */
class NativeCliTunnelTest {

    private static final String TOKEN = "abcdefghij0123456789";
    /** The ISAAC keys every scripted client of an ISAAC family logs in with. */
    private static final int[] KEYS = {0x11223344, -2, 0x7fffffff, 9};
    private static final Path TRANSCRIPT = Path.of("tests/vectors/tunnel.txt");
    private static final HexFormat HEX = HexFormat.of();

    @TempDir
    Path dir;

    @Test
    void the_native_tunnel_answers_clients_and_the_world_as_the_java_one_did() throws Exception {
        Path nativeCli = Path.of(System.getProperty("fastrsc.nativeCli", "fastrsc.nativeCli is not set"));
        assertTrue(Files.isRegularFile(nativeCli), "the native fastrsc-cli is built first (:launcher-rs:cargoBuild): " + nativeCli);
        List<String> r = new Rig("native", List.of(nativeCli.toAbsolutePath().toString()), dir.resolve("native")).run();
        String made = String.join("\n", r) + "\n";
        if ("1".equals(System.getenv("FASTRSC_WRITE_VECTORS"))) {
            Files.writeString(TRANSCRIPT, made);
            return;
        }
        List<String> j = List.of(Files.readString(TRANSCRIPT).split("\n(?=[a-z0-9-]+: [^=]+ = )"));
        r = List.of(made.split("\n(?=[a-z0-9-]+: [^=]+ = )"));
        for (int i = 0; i < Math.max(j.size(), r.size()); i++) {
            String a = i < j.size() ? untimed(j.get(i)) : "(none)";
            String b = i < r.size() ? untimed(r.get(i)) : "(none)";
            assertEquals(a.strip(), b.strip(), "entry " + i + ": the Java tunnel's, then the native one's\n" + made);
        }
    }

    /** {@code s} without the wall clock's seconds a link lived, which depend on how fast the machine ran the scenarios. */
    static String untimed(String s) {
        return LINK_AGE.matcher(s).replaceAll("lost after N s");
    }

    private static final Pattern LINK_AGE = Pattern.compile("lost after \\d+ s");

    @Test
    void a_link_s_age_is_not_compared() {
        String java = "bot link #1 to ws://WORLD/ws/w lost after 14 s (1 channels, 0 opens waiting, 3 KiB in): x";
        String slower = "bot link #1 to ws://WORLD/ws/w lost after 15 s (1 channels, 0 opens waiting, 3 KiB in): x";
        assertEquals(untimed(java), untimed(slower));
        assertNotEquals(untimed(java), untimed(slower.replace("3 KiB", "4 KiB")), "the rest of the line is compared");
    }

    /** One CLI's run: its website, its world, its home, the scenarios' transcript. */
    private static final class Rig {
        final String name;
        final List<String> command;
        final Path home;
        final List<String> log = new ArrayList<>();
        HttpServer site;
        FakeWorld world;
        int kimchi;
        int radium;
        Process process;
        Path stdout;
        Path stderr;

        Rig(String name, List<String> command, Path home) {
            this.name = name;
            this.command = command;
            this.home = home;
        }

        void note(String scenario, String what, Object value) {
            log.add(scenario + ": " + what + " = " + normalise(String.valueOf(value)));
        }

        String normalise(String s) {
            return s.replace(home.toAbsolutePath().toString(), "HOME").replace(home.toString(), "HOME")
                    .replace("127.0.0.1:" + site.getAddress().getPort(), "SITE")
                    .replace("127.0.0.1:" + world.port(), "WORLD")
                    .replace(":" + kimchi, ":KIMCHI").replace(":" + radium, ":RADIUM")
                    .replace("=" + kimchi, "=KIMCHI").replace("=" + radium, "=RADIUM")
                    .replace(" " + kimchi, " KIMCHI").replace(" " + radium, " RADIUM");
        }

        List<String> run() throws Exception {
            world = new FakeWorld();
            site = site(world.port());
            kimchi = freePort();
            radium = freePort();
            Files.createDirectories(home.resolve("FastRSC"));
            Files.writeString(home.resolve("FastRSC/.token"), TOKEN + "\n");
            Files.createDirectories(home.resolve("config"));
            Files.writeString(home.resolve("config/settings.properties"), "port.kimchi=" + kimchi + "\nport.radium=" + radium + "\n");
            Files.createDirectories(home.resolve("FastRSC/Kimchi/characters"));
            Files.writeString(home.resolve("FastRSC/Kimchi/characters/Wren.properties"), "# mine\nworld=2\n");
            stdout = home.resolve("stdout.txt");
            stderr = home.resolve("stderr.txt");
            List<String> cmd = new ArrayList<>(command);
            cmd.addAll(List.of("tunnel", "--home", home.toString(), "--site", "http://127.0.0.1:" + site.getAddress().getPort(),
                    "--release", "http://127.0.0.1:" + site.getAddress().getPort() + "/rel/"));
            ProcessBuilder b = new ProcessBuilder(cmd).redirectOutput(stdout.toFile()).redirectError(stderr.toFile());
            b.environment().remove("FASTRSC_TOKEN_FILE");
            b.environment().remove("FASTRSC_BIND");
            b.environment().put("FASTRSC_NO_UPDATE", "1");
            process = b.start();
            try {
                waitFor("readme", 20_000);
                scenarios();
            } finally {
                process.destroyForcibly();
                site.stop(0);
                world.close();
            }
            return log;
        }

        void waitFor(String start, long ms) throws Exception {
            long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(ms);
            while (System.nanoTime() < end) {
                if (Files.readAllLines(stdout).stream().anyMatch(l -> l.startsWith(start))) {
                    return;
                }
                if (!process.isAlive()) {
                    break;
                }
                Thread.sleep(20);
            }
            fail(name + ": no '" + start + "' line: " + Files.readString(stdout) + Files.readString(stderr));
        }

        void scenarios() throws Exception {
            // (a) what it printed up to its connection block, and the files it wrote.
            List<String> lines = Files.readAllLines(stdout);
            note("a", "stdout", String.join("\n", lines));
            note("a", "stderr", String.join("\n", Files.readAllLines(stderr).stream().filter(l -> !l.startsWith("WARNING")).toList()));
            files("a");

            LoginKey rsa = LoginKey.LAUNCHER;
            // (b) the custom family: the configs request, then a login.
            try (Socket s = connect(kimchi)) {
                s.getOutputStream().write(new byte[] {0, 1, 19});
                note("b-custom", "configs", HEX.formatHex(s.getInputStream().readAllBytes()));
            }
            note("b-custom", "world opens before a login", world.opens.size());
            try (Socket s = connect(kimchi)) {
                s.getOutputStream().write(customLogin(10011, "Wren", TOKEN, rsa, 77, new byte[] {1, 2, 3}));
                note("b-custom", "client got", HEX.formatHex(readQuiet(s, 400)));
                Thread.sleep(100);
                s.getOutputStream().write(customOut(38, "hello there\n".getBytes(StandardCharsets.ISO_8859_1)));
                s.getOutputStream().write(customOut(67, new byte[0]));
                Thread.sleep(200);
                note("b-custom", "world", world.drain());
            }
            Thread.sleep(200);
            note("b-custom", "world after the client left", world.drain());

            // (b) 235, 203, 177 and 69 on the authentic realm's port.
            for (int version : new int[] {235, 203, 69}) {
                String sc = "b-" + version;
                try (Socket s = connect(radium)) {
                    s.getOutputStream().write(login(version, rsa));
                    note(sc, "client got", HEX.formatHex(readQuiet(s, 400)));
                    Isaac toWorld = version >= 196 ? new Isaac(KEYS) : null;
                    s.getOutputStream().write(clientFrames(version, toWorld));
                    Thread.sleep(200);
                    note(sc, "world", world.drain());
                }
                Thread.sleep(200);
                note(sc, "world after the client left", world.drain());
            }
            try (Socket s = connect(radium)) {
                long t0 = System.nanoTime();
                byte[] id = s.getInputStream().readNBytes(4);
                long ms = (System.nanoTime() - t0) / 1_000_000;
                assertTrue(ms >= 600 && ms <= 760, name + ": the session id at 640 ms, not " + ms);
                note("b-177", "session id bytes", id.length);
                s.getOutputStream().write(login177(177, rsa, ByteBuffer.wrap(id).getInt()));
                note("b-177", "client got", HEX.formatHex(readQuiet(s, 400)));
                s.getOutputStream().write(clientFrames(177, null));
                Thread.sleep(200);
                note("b-177", "world", world.drain());
            }
            Thread.sleep(200);
            note("b-177", "world after the client left", world.drain());

            // (c) ::world typed by a 235 client and a custom one: answered here, nothing to the world, the file written.
            try (Socket s = connect(radium)) {
                Isaac toWorld = new Isaac(KEYS);
                s.getOutputStream().write(login(235, rsa));
                readQuiet(s, 400);
                world.drain();
                for (String line : new String[] {"world 12", "world", "world 2", "world default", "world two"}) {
                    s.getOutputStream().write(ciphered(ChannelFrames.encode(38, ("\0" + line + "\0").getBytes(StandardCharsets.ISO_8859_1),
                            FrameReader.Head.ONE), toWorld));
                    note("c-235", "answer to ::" + line, HEX.formatHex(readQuiet(s, 300)));
                }
                note("c-235", "world", world.drain());
                note("c-235", "file", Files.readString(home.resolve("FastRSC/Radium/characters/Wren.properties")));
            }
            Thread.sleep(200);
            world.drain();
            try (Socket s = connect(kimchi)) {
                s.getOutputStream().write(customLogin(10011, "Wren", TOKEN, rsa, 1, new byte[0]));
                readQuiet(s, 400);
                world.drain();
                for (String line : new String[] {"world 1", "world"}) {
                    s.getOutputStream().write(customOut(38, (line + "\n").getBytes(StandardCharsets.ISO_8859_1)));
                    note("c-custom", "answer to ::" + line, HEX.formatHex(readQuiet(s, 300)));
                }
                note("c-custom", "world", world.drain());
                note("c-custom", "file", Files.readString(home.resolve("FastRSC/Kimchi/characters/Wren.properties")));
            }
            Thread.sleep(200);
            world.drain();

            // (d) refusals: a wrong token, another user's character.
            try (Socket s = connect(radium)) {
                s.getOutputStream().write(login235(rsa, "zzzzzzzzzzzzzzzzzzzz", "Wren"));
                note("d", "wrong token", HEX.formatHex(s.getInputStream().readAllBytes()));
            }
            try (Socket s = connect(radium)) {
                s.getOutputStream().write(login235(rsa, TOKEN, "Otto"));
                note("d", "another's character", HEX.formatHex(s.getInputStream().readAllBytes()));
            }
            note("d", "world", world.drain());

            // (e) the HTTP API on the port, and a /play upgrade's login.
            for (String req : new String[] {
                    "GET /worlds?character=Wren HTTP/1.1\r\nHost: 127.0.0.1:" + radium + "\r\nAuthorization: Bearer " + TOKEN + "\r\n\r\n",
                    "GET /characters HTTP/1.1\r\nHost: localhost:" + radium + "\r\nX-Api-Key: " + TOKEN + "\r\n\r\n",
                    "GET /worlds HTTP/1.1\r\nHost: 127.0.0.1:" + radium + "\r\nAuthorization: Bearer " + TOKEN + "\r\nOrigin: http://x\r\n\r\n",
                    "GET /worlds HTTP/1.1\r\nHost: 127.0.0.1:" + radium + "\r\nAuthorization: Bearer wrong\r\n\r\n"}) {
                try (Socket s = connect(radium)) {
                    s.getOutputStream().write(req.getBytes(StandardCharsets.ISO_8859_1));
                    note("e", "answer", new String(s.getInputStream().readAllBytes(), StandardCharsets.ISO_8859_1));
                }
            }
            try (Socket s = connect(radium)) {
                s.getOutputStream().write(play(radium, TOKEN, "{\"world\":12}", "").getBytes(StandardCharsets.ISO_8859_1));
                Thread.sleep(100);
                s.getOutputStream().write(login235(rsa, TOKEN, "Robin"));
                note("e", "play then login", new String(readQuiet(s, 400), StandardCharsets.ISO_8859_1));
                note("e", "world", world.drain());
                note("e", "file", Files.readString(home.resolve("FastRSC/Radium/characters/Robin.properties")));
            }
            Thread.sleep(200);
            world.drain();

            // (f) the world ends a channel: every frame before it written, then the client's socket closed.
            try (Socket s = connect(radium)) {
                s.getOutputStream().write(login235(rsa, TOKEN, "Robin"));
                readQuiet(s, 400);
                world.drain();
                int id = world.lastOpen;
                world.send(id, ChannelFrames.encode(51, new byte[] {9, 9, 9}, FrameReader.Head.ONE));
                world.closed(id, 0);
                note("f", "client got to its end", HEX.formatHex(s.getInputStream().readAllBytes()));
                note("f", "world", world.drain());
            }

            // (i) the requests before a login, answered as the world answers them.
            try (Socket s = connect(kimchi)) {
                s.getOutputStream().write(customOut(4, "wren\n".getBytes(StandardCharsets.ISO_8859_1)));
                note("i", "a custom forgotten password", HEX.formatHex(s.getInputStream().readAllBytes()));
            }
            try (Socket s = connect(kimchi)) {
                s.getOutputStream().write(ChannelFrames.encode(4, new byte[8], FrameReader.Head.ONE));
                note("i", "an authentic one", HEX.formatHex(s.getInputStream().readAllBytes()));
            }
            try (Socket s = connect(kimchi)) {
                s.getOutputStream().write(customOut(8, "wren\nold\nnew\n12345678a\nb\nc\nd\ne\n".getBytes(StandardCharsets.ISO_8859_1)));
                note("i", "a custom recovery", HEX.formatHex(s.getInputStream().readAllBytes()));
            }
            try (Socket s = connect(kimchi)) {
                s.getOutputStream().write(customOut(8, "wren\nold\nnew\n123".getBytes(StandardCharsets.ISO_8859_1)));
                note("i", "one too short for its uid", HEX.formatHex(s.getInputStream().readAllBytes()));
            }
            try (Socket s = connect(kimchi)) {
                s.getOutputStream().write(customOut(77, new byte[20]));
                s.getOutputStream().write(customLogin(10011, "Wren", TOKEN, rsa, 1, new byte[0]));
                note("i", "an opcode of no request, then a login", HEX.formatHex(readQuiet(s, 400)));
            }
            Thread.sleep(200);
            note("i", "world", world.drain());

            // (j) the world's refusal and a throttled open: the login's answer, then the connection closed.
            for (String who : new String[] {"Refused", "Throttled"}) {
                try (Socket s = connect(kimchi)) {
                    s.getOutputStream().write(customLogin(10011, who, TOKEN, rsa, 1, new byte[0]));
                    note("j", who, HEX.formatHex(s.getInputStream().readAllBytes()));
                }
            }
            note("j", "world", world.drain());

            // (k) a connection waits for its login as long as it likes: no time-out after the session id.
            try (Socket s = connect(kimchi)) {
                note("k", "session id bytes", s.getInputStream().readNBytes(4).length);
                Thread.sleep(3000);
                s.getOutputStream().write(customLogin(10011, "Wren", TOKEN, rsa, 1, new byte[0]));
                note("k", "client got", HEX.formatHex(readQuiet(s, 400)));
            }
            Thread.sleep(200);
            note("k", "world", world.drain());

            // (l) the link dropped and the reopen refused, a world holding no such player: the client's socket ends.
            try (Socket s = connect(radium)) {
                s.getOutputStream().write(login235(rsa, TOKEN, "Robin"));
                readQuiet(s, 400);
                world.drain();
                world.refuseReopens = true;
                world.dropLinks();
                s.setSoTimeout(10_000);
                note("l", "client got to its end", HEX.formatHex(s.getInputStream().readAllBytes()));
                world.refuseReopens = false;
            }
            Thread.sleep(200);
            note("l", "world", world.drain());

            // (g) the link dropped: reopened reattach only, the client's frames meanwhile sent once it is reattached.
            try (Socket s = connect(radium)) {
                Isaac toWorld = new Isaac(KEYS);
                s.getOutputStream().write(login235(rsa, TOKEN, "Robin"));
                note("g", "client got", HEX.formatHex(readQuiet(s, 400)));
                world.drain();
                world.holdReopens = true;
                world.dropLinks();
                Thread.sleep(250);
                s.getOutputStream().write(ciphered(ChannelFrames.encode(67, new byte[0], FrameReader.Head.ONE), toWorld));
                s.getOutputStream().write(ciphered(ChannelFrames.encode(187, new byte[] {1, 2, 3, 4, 5}, FrameReader.Head.ONE), toWorld));
                Thread.sleep(1200);
                note("g", "client got after the reattach", HEX.formatHex(readQuiet(s, 300)));
                note("g", "world", world.drain());
                world.holdReopens = false;

                // (h) stopped with a client on: each channel's CLOSE reaches the world, and it ends 0.
                process.destroy();
                assertTrue(process.waitFor(10, TimeUnit.SECONDS), name + ": stops on SIGTERM");
                note("h", "exit", process.exitValue());
                Thread.sleep(200);
                note("h", "world", world.drain());
                note("h", "client", HEX.formatHex(readQuiet(s, 300)));
            }
            note("all", "stdout", String.join("\n", Files.readAllLines(stdout)));
            note("all", "stderr", String.join("\n", Files.readAllLines(stderr).stream().filter(l -> !l.startsWith("WARNING")).toList()));
            files("all");
        }

        void files(String scenario) throws IOException {
            Path root = home.resolve("FastRSC");
            try (Stream<Path> all = Files.walk(root)) {
                for (Path p : all.filter(Files::isRegularFile).sorted().toList()) {
                    String mode = Files.getFileAttributeView(p, java.nio.file.attribute.PosixFileAttributeView.class) == null ? ""
                            : PosixFilePermissions.toString(Files.getPosixFilePermissions(p));
                    note(scenario, "file " + root.relativize(p) + " " + mode, Files.readString(p));
                }
            }
        }

        Socket connect(int port) throws IOException {
            Socket s = new Socket(InetAddress.getLoopbackAddress(), port);
            s.setSoTimeout(5000);
            s.setTcpNoDelay(true);
            return s;
        }
    }

    /** Everything that comes until nothing has for {@code quietMs}, or the end. */
    static byte[] readQuiet(Socket s, int quietMs) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        int was = s.getSoTimeout();
        s.setSoTimeout(quietMs);
        byte[] buf = new byte[8192];
        try {
            while (true) {
                int n = s.getInputStream().read(buf);
                if (n < 0) {
                    b.writeBytes("<end>".getBytes(StandardCharsets.ISO_8859_1));
                    break;
                }
                b.write(buf, 0, n);
            }
        } catch (SocketTimeoutException e) {
            // quiet
        } finally {
            s.setSoTimeout(was);
        }
        return b.toByteArray();
    }

    /** A custom client's frame: a u16 length counting itself, the opcode, the payload. */
    static byte[] custom(int opcode, byte[] payload) {
        byte[] f = new byte[3 + payload.length];
        f[0] = (byte) (f.length >> 8);
        f[1] = (byte) f.length;
        f[2] = (byte) opcode;
        System.arraycopy(payload, 0, f, 3, payload.length);
        return f;
    }

    /** A client's custom-family frame as it sends it: a u16 length counting the opcode and the payload. */
    static byte[] customOut(int opcode, byte[] payload) {
        return ChannelFrames.encode(opcode, payload, FrameReader.Head.U16);
    }

    static byte[] ciphered(byte[] f, Isaac isaac) {
        if (isaac != null) {
            int op = f[0] == 1 ? 1 : 2;
            f[op] = (byte) isaac.encode(f[op] & 0xFF);
        }
        return f;
    }

    /** A few frames of the family's framing, as its client sends them after its login. */
    static byte[] clientFrames(int version, Isaac toWorld) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        if (version < 93) {
            b.writeBytes(ChannelFrames.encode(5, new byte[0], FrameReader.Head.U16));
            b.writeBytes(ChannelFrames.encode(3, "hi\n".getBytes(StandardCharsets.ISO_8859_1), FrameReader.Head.U16));
            return b.toByteArray();
        }
        int heartbeat = version >= 233 ? 67 : version == 203 ? 67 : 5;
        int walk = version >= 233 ? 187 : version == 203 ? 187 : 9;
        b.writeBytes(ciphered(ChannelFrames.encode(heartbeat, new byte[0], FrameReader.Head.ONE), toWorld));
        b.writeBytes(ciphered(ChannelFrames.encode(walk, new byte[] {1, 2, 3, 4, 5, 6, 7, 8}, FrameReader.Head.ONE), toWorld));
        byte[] big = new byte[300];
        for (int i = 0; i < big.length; i++) {
            big[i] = (byte) i;
        }
        b.writeBytes(ciphered(ChannelFrames.encode(version >= 233 ? 216 : walk, big, FrameReader.Head.TWO), toWorld));
        return b.toByteArray();
    }

    static byte[] customLogin(int version, String name, String password, LoginKey keys, long uid, byte[] limits) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(version);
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

    static byte[] rsa(byte[] plain, LoginKey keys) {
        return new BigInteger(1, plain).modPow(keys.exponent(), keys.modulus()).toByteArray();
    }

    /** 93 to 177's login with the session id the launcher sent: three RSA blocks of fifteen bytes. */
    static byte[] login177(int version, LoginKey keys, int sessionId) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        b.write(0);
        b.write(version);
        if (version > 135) {
            b.writeBytes(new byte[2]);
        }
        long hash = 0;
        for (char c : "wren".toCharArray()) {
            hash = hash * 37 + 1 + c - 'a';
        }
        b.writeBytes(ByteBuffer.allocate(8).putLong(hash).array());
        String password = TOKEN + " ";
        for (int i = 0; i < 3; i++) {
            ByteBuffer plain = ByteBuffer.allocate(15);
            plain.put(new byte[] {0x11, 0x22, 0x33, 0x44}).putInt(sessionId);
            plain.put(password.substring(i * 7, i * 7 + 7).getBytes(StandardCharsets.ISO_8859_1));
            byte[] block = rsa(plain.array(), keys);
            b.write(block.length);
            b.writeBytes(block);
        }
        b.writeBytes(new byte[4]);
        byte[] p = b.toByteArray();
        return ChannelFrames.encode(0, p, p.length + 1 < 160 ? FrameReader.Head.ONE : FrameReader.Head.TWO);
    }

    /** Each family's login, as its client sends it with the launcher's key, its character Wren. */
    static byte[] login(int version, LoginKey rsa) {
        if (version >= 233) {
            return login235(version, rsa, TOKEN, "Wren");
        }
        if (version >= 178) {
            return login203(version, rsa);
        }
        return login69(version);
    }

    /** A 235 client's login frame (LoginPacketHandler.java:105-196): the RSA block, the XTEA block under its keys. */
    static byte[] login235(LoginKey rsa, String password, String username) {
        return login235(235, rsa, password, username);
    }

    static byte[] login235(int version, LoginKey rsa, String password, String username) {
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

    /** {@code DataConversions.usernameToHash}: base 37, a letter 1 to 26, a digit 27 to 36. */
    private static long hash(String name) {
        long l = 0;
        for (char c : name.toLowerCase(Locale.ROOT).toCharArray()) {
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
    private static byte[] login203(int version, LoginKey keys) {
        ByteBuffer plain = ByteBuffer.allocate(1 + 16 + 4 + 5 + 21);
        plain.put((byte) 10);
        for (int k : KEYS) {
            plain.putInt(k);
        }
        plain.putInt(7);
        plain.put("Wren\n".getBytes(StandardCharsets.ISO_8859_1));
        plain.put((TOKEN + "\n").getBytes(StandardCharsets.ISO_8859_1));
        byte[] block = rsa(plain.array(), keys);
        ByteBuffer p = ByteBuffer.allocate(5 + 2 + block.length);
        p.put(new byte[] {0, 0, 0, 0, (byte) version}).putShort((short) 0).put(block);
        byte[] payload = p.array();
        return ChannelFrames.encode(0, payload, payload.length + 1 < 160 ? FrameReader.Head.ONE : FrameReader.Head.TWO);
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
        p.put(TOKEN.getBytes(StandardCharsets.ISO_8859_1));
        p.putShort((short) protocol);
        return ChannelFrames.encode(0, p.array(), FrameReader.Head.U16);
    }

    /** A {@code POST /play} upgrade's request (docs/launcher-tunnel.md §7). */
    static String play(int port, String token, String body, String extra) {
        return "POST /play HTTP/1.1\r\nHost: 127.0.0.1:" + port + "\r\n"
                + (token == null ? "" : "Authorization: Bearer " + token + "\r\n") + extra
                + "Connection: Upgrade\r\nUpgrade: fastrsc-game\r\nContent-Type: application/json\r\nContent-Length: "
                + body.length() + "\r\n\r\n" + body;
    }

    static int freePort() throws IOException {
        try (ServerSocket s = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
            return s.getLocalPort();
        }
    }

    /** The website: two realms, their worlds on the stand-in world's one link, the user's characters, a sign-in at once. */
    static HttpServer site(int worldPort) throws IOException {
        HttpServer site = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        String link = "ws://127.0.0.1:" + worldPort + "/ws/w";
        Map<String, String> routes = new LinkedHashMap<>();
        routes.put("/api/site", """
                {"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false},
                           {"realm":"radium","label":"Radium","authenticClients":true}]}""");
        routes.put("/api/worlds", """
                [{"world":1,"realm":"kimchi","name":"1","live":true,"players":3,"full":false},
                 {"world":2,"realm":"kimchi","name":"2","live":true,"players":9,"full":false},
                 {"world":11,"realm":"radium","name":"11","live":true,"players":5,"full":false},
                 {"world":12,"realm":"radium","name":"12","live":true,"players":2,"full":false},
                 {"world":13,"realm":"radium","name":"13","live":false,"players":null,"full":false}]""");
        routes.put("/api/launcher/device", """
                {"deviceCode":"device-1","userCode":"WXYZ-1234","interval":1,"expiresIn":600}""");
        routes.put("/api/launcher/token", """
                {"token":"session-token","session":{"id":1,"kind":"launcher","label":"pc"}}""");
        routes.put("/api/launcher/label", "{\"label\":\"pc\"}");
        routes.put("/api/launcher/me", """
                {"user":{"label":"wren","name":"Wren"},"session":{"id":1,"kind":"launcher","label":"pc"},
                 "characters":[{"id":1,"account":"Wren","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null},
                               {"id":2,"account":"Wren","realm":"radium","combatLevel":3,"totalLevel":32,"online":11},
                               {"id":3,"account":"Robin","realm":"radium","combatLevel":3,"totalLevel":32,"online":null},
                               {"id":4,"account":"Refused","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null},
                               {"id":5,"account":"Throttled","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null}],
                 "worlds":[{"world":1,"realm":"kimchi","players":3,"full":false,"link":"LINK"},
                           {"world":2,"realm":"kimchi","players":9,"full":false,"link":"LINK"},
                           {"world":11,"realm":"radium","players":5,"full":false,"link":"LINK"},
                           {"world":12,"realm":"radium","players":2,"full":false,"link":"LINK"},
                           {"world":13,"realm":"radium","players":null,"full":false,"link":"LINK"}]}""".replace("LINK", link));
        site.createContext("/", e -> {
            e.getRequestBody().readAllBytes();
            String body = routes.get(e.getRequestURI().getPath());
            boolean me = e.getRequestURI().getPath().equals("/api/launcher/me");
            if (me && !"Bearer session-token".equals(e.getRequestHeaders().getFirst("Authorization"))) {
                body = null;
            }
            byte[] b = (body != null ? body : "{\"error\":\"not_found\",\"message\":\"no such thing here\"}").getBytes(StandardCharsets.UTF_8);
            e.getResponseHeaders().set("Content-Type", "application/json");
            e.sendResponseHeaders(body != null ? 200 : me ? 401 : 404, b.length);
            e.getResponseBody().write(b);
            e.close();
        });
        site.start();
        return site;
    }

    /**
     * A world JVM's bot-transport endpoint (docs/bot-transport.md §12.2, protocol 2) over ws://: WELCOME with a custom
     * configs frame, each OPEN recorded and answered OK with a login state in the family's framing, DATA recorded, PING
     * answered, CLOSE answered CLOSED; a channel closed and the links dropped on cue.
     */
    static final class FakeWorld implements AutoCloseable {
        private final ServerSocket server;
        final List<String> events = new CopyOnWriteArrayList<>();
        final Map<Integer, String> opens = new ConcurrentHashMap<>();
        private final List<Link> links = new CopyOnWriteArrayList<>();
        volatile int lastOpen = -1;
        volatile boolean holdReopens;
        /** A reopen, flagged reattach only, refused as a world that holds no such player refuses it. */
        volatile boolean refuseReopens;

        FakeWorld() throws IOException {
            server = new ServerSocket(0, 50, InetAddress.getLoopbackAddress());
            Thread.ofPlatform().daemon().start(() -> {
                while (!server.isClosed()) {
                    try {
                        Socket s = server.accept();
                        Link l = new Link(s);
                        links.add(l);
                        Thread.ofPlatform().daemon().start(l::run);
                    } catch (IOException e) {
                        return;
                    }
                }
            });
        }

        int port() {
            return server.getLocalPort();
        }

        /** The events since the last drain, DATA joined per channel. */
        synchronized String drain() {
            List<String> out = new ArrayList<>();
            Map<String, StringBuilder> data = new LinkedHashMap<>();
            for (String e : events) {
                if (e.startsWith("DATA ")) {
                    String[] p = e.split(" ");
                    data.computeIfAbsent(p[1], k -> {
                        StringBuilder sb = new StringBuilder();
                        out.add("DATA " + k + " ");
                        return sb;
                    }).append(p.length > 2 ? p[2] : "");
                } else {
                    out.add(e);
                }
            }
            events.clear();
            List<String> joined = new ArrayList<>();
            for (String o : out) {
                if (o.startsWith("DATA ")) {
                    joined.add(o + data.get(o.substring(5).strip()));
                } else {
                    joined.add(o);
                }
            }
            return String.join(" | ", joined);
        }

        void send(int channel, byte[] payload) throws IOException {
            for (Link l : links) {
                if (l.channels.containsKey(channel)) {
                    l.send(Wire.frame(Wire.dataHead(channel), payload));
                }
            }
        }

        void closed(int channel, int reason) throws IOException {
            for (Link l : links) {
                if (l.channels.remove(channel) != null) {
                    l.send(new Wire.Out().uv(channel).u8(reason).control(Wire.CLOSED));
                }
            }
        }

        void dropLinks() throws IOException {
            for (Link l : links) {
                links.remove(l);
                l.socket.close();
            }
        }

        @Override
        public void close() throws IOException {
            server.close();
            dropLinks();
        }

        /** The login state a world sends a fresh or reattached channel of {@code version}, in the clear. */
        static byte[] loginState(int version, boolean reattached) {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            byte r = (byte) (reattached ? 1 : 0);
            if (version > 10000) {
                String configs = "a setting\n7\n65537\n12345678901234567890\n";
                byte[] body = new byte[configs.length() + 2];
                System.arraycopy(configs.getBytes(StandardCharsets.ISO_8859_1), 0, body, 0, configs.length());
                body[body.length - 2] = 1;
                body[body.length - 1] = r;
                b.writeBytes(custom(19, body));
                b.writeBytes(custom(131, "Welcome\n".getBytes(StandardCharsets.ISO_8859_1)));
                b.writeBytes(custom(4, new byte[] {r}));
            } else if (version < 93) {
                b.writeBytes(ChannelFrames.encode(8, "Welcome".getBytes(StandardCharsets.ISO_8859_1), FrameReader.Head.U16));
                b.writeBytes(ChannelFrames.encode(4, new byte[] {r, 2}, FrameReader.Head.U16));
            } else {
                byte[] big = new byte[400];
                for (int i = 0; i < big.length; i++) {
                    big[i] = (byte) (i * 7);
                }
                b.writeBytes(ChannelFrames.encode(191, big, FrameReader.Head.TWO));
                b.writeBytes(ChannelFrames.encode(131, new byte[] {r, 1, 2}, FrameReader.Head.ONE));
                b.writeBytes(ChannelFrames.encode(48, new byte[0], FrameReader.Head.ONE));
            }
            return b.toByteArray();
        }

        private final class Link {
            final Socket socket;
            OutputStream out;
            final Map<Integer, Integer> channels = new ConcurrentHashMap<>();

            Link(Socket socket) {
                this.socket = socket;
            }

            synchronized void send(byte[] b) throws IOException {
                out.write(b);
                out.flush();
            }

            void run() {
                try (InputStream raw = socket.getInputStream()) {
                    InputStream ws = Ws.accept(raw, socket.getOutputStream());
                    out = new Ws.Out(socket.getOutputStream());
                    byte[] pre = ws.readNBytes(5);
                    events.add("PREAMBLE " + HEX.formatHex(pre));
                    Wire.Reader rd = new Wire.Reader(Wire.MAX_FRAME);
                    byte[] buf = new byte[65536];
                    int n;
                    while ((n = ws.read(buf)) > 0) {
                        rd.feed(buf, 0, n, this::frame);
                    }
                } catch (IOException e) {
                    // gone
                } finally {
                    try {
                        socket.close();
                    } catch (IOException ignored) {
                        // closing anyway
                    }
                }
            }

            void frame(Wire.Reader.Frame f) throws IOException {
                if (f.data()) {
                    events.add("DATA " + f.channel() + " " + HEX.formatHex(f.payload()));
                    return;
                }
                Wire.In in = new Wire.In(f.payload());
                switch (f.type()) {
                    case Wire.HELLO -> {
                        String client = in.str();
                        String session = in.str();
                        long caps = in.uv();
                        events.add("HELLO " + client + " " + session + " caps " + caps);
                        String configs = "a setting\n7\n65537\n12345678901234567890\n";
                        byte[] body = configs.getBytes(StandardCharsets.ISO_8859_1);
                        byte[] frame = new byte[3 + body.length + 2];
                        frame[0] = (byte) (frame.length >> 8);
                        frame[1] = (byte) frame.length;
                        frame[2] = 19;
                        System.arraycopy(body, 0, frame, 3, body.length);
                        frame[frame.length - 2] = 1;
                        frame[frame.length - 1] = 0;
                        send(new Wire.Out().uv(Wire.PROTOCOL).uv(0).str("Kimchi").uv(4).uv(1).uv(2).uv(11).uv(12).uv(64)
                                .uv(Wire.MAX_FRAME).uv(8).uv(30).uv(15).bytes(frame).control(Wire.WELCOME));
                    }
                    case Wire.PING -> send(new Wire.Out().uv(in.uv()).control(Wire.PONG));
                    case Wire.OPEN -> {
                        int id = in.uvInt();
                        int w = in.uvInt();
                        int version = in.uvInt();
                        String user = in.str();
                        long uid = in.i64();
                        byte[] limits = in.bytes();
                        long flags = in.remaining() > 0 ? in.uv() : 0;
                        String o = "OPEN " + id + " world " + w + " version " + version + " " + user + " uid " + uid + " limits "
                                + HEX.formatHex(limits) + " flags " + flags;
                        events.add(o);
                        opens.put(id, o);
                        lastOpen = id;
                        // OPENED's status (BotLink.Status: 1 REFUSED, 4 THROTTLED) and the family's code.
                        boolean refusedReopen = flags != 0 && refuseReopens;
                        int status = refusedReopen ? 1 : user.equals("Refused") ? 1 : user.equals("Throttled") ? 4 : 0;
                        if (status != 0) {
                            int code = refusedReopen ? 0 : status == 1 ? 4 : 7;
                            send(new Wire.Out().uv(id).u8(status).u8(code).uv(status == 4 ? 5 : 0).control(Wire.OPENED));
                            return;
                        }
                        channels.put(id, version);
                        if (flags != 0 && holdReopens) {
                            try {
                                Thread.sleep(500);
                            } catch (InterruptedException e) {
                                Thread.currentThread().interrupt();
                            }
                        }
                        byte[] state = loginState(version, flags != 0);
                        int cut = state.length / 3 + 1;
                        ByteArrayOutputStream b = new ByteArrayOutputStream();
                        b.writeBytes(new Wire.Out().uv(id).u8(0).u8(0).uv(0).control(Wire.OPENED));
                        b.writeBytes(Wire.frame(Wire.dataHead(id), java.util.Arrays.copyOfRange(state, 0, cut)));
                        b.writeBytes(Wire.frame(Wire.dataHead(id), java.util.Arrays.copyOfRange(state, cut, state.length)));
                        b.writeBytes(new Wire.Out().uv(1).control(Wire.BATCH));
                        send(b.toByteArray());
                    }
                    case Wire.CLOSE -> {
                        int id = in.uvInt();
                        events.add("CLOSE " + id);
                        channels.remove(id);
                        send(new Wire.Out().uv(id).u8(Wire.CLOSED_ANSWER).control(Wire.CLOSED));
                    }
                    case Wire.BATCH -> {}
                    default -> events.add("CONTROL " + f.type());
                }
            }
        }
    }

    /** A WebSocket server's side of one connection: the upgrade, the client's binary payloads, binary frames out. */
    static final class Ws {
        private Ws() {}

        static InputStream accept(InputStream in, OutputStream out) throws IOException {
            String key = null;
            String protocols = "";
            ByteArrayOutputStream line = new ByteArrayOutputStream();
            while (true) {
                int b = in.read();
                if (b < 0) {
                    throw new IOException("no upgrade");
                }
                if (b != '\n') {
                    line.write(b);
                    continue;
                }
                String l = line.toString(StandardCharsets.ISO_8859_1).strip();
                line.reset();
                if (l.isEmpty()) {
                    break;
                }
                int colon = l.indexOf(':');
                if (colon > 0) {
                    String name = l.substring(0, colon).strip().toLowerCase(Locale.ROOT);
                    String value = l.substring(colon + 1).strip();
                    if (name.equals("sec-websocket-key")) {
                        key = value;
                    } else if (name.equals("sec-websocket-protocol")) {
                        protocols = value;
                    }
                }
            }
            String accept;
            try {
                accept = Base64.getEncoder().encodeToString(MessageDigest.getInstance("SHA-1")
                        .digest((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").getBytes(StandardCharsets.US_ASCII)));
            } catch (java.security.NoSuchAlgorithmException e) {
                throw new IOException(e);
            }
            String proto = protocols.contains(Wire.SUBPROTOCOL) ? "sec-websocket-protocol: " + Wire.SUBPROTOCOL + "\r\n" : "";
            out.write(("HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: upgrade\r\nsec-websocket-accept: "
                    + accept + "\r\n" + proto + "\r\n").getBytes(StandardCharsets.ISO_8859_1));
            out.flush();
            return new In(in);
        }

        static final class In extends InputStream {
            private final InputStream in;
            private byte[] pending = new byte[0];
            private int at;

            In(InputStream in) {
                this.in = in;
            }

            @Override
            public int read() throws IOException {
                byte[] one = new byte[1];
                return read(one, 0, 1) < 0 ? -1 : one[0] & 0xFF;
            }

            @Override
            public int read(byte[] b, int off, int len) throws IOException {
                while (at >= pending.length) {
                    int b0 = in.read();
                    if (b0 < 0) {
                        return -1;
                    }
                    long n = in.read() & 0x7F;
                    if (n == 126) {
                        n = in.read() * 256L + in.read();
                    } else if (n == 127) {
                        n = 0;
                        for (int i = 0; i < 8; i++) {
                            n = n << 8 | in.read();
                        }
                    }
                    byte[] mask = in.readNBytes(4);
                    byte[] p = in.readNBytes((int) n);
                    for (int i = 0; i < p.length; i++) {
                        p[i] ^= mask[i & 3];
                    }
                    int opcode = b0 & 0x0F;
                    if (opcode == 8) {
                        return -1;
                    }
                    if (opcode == 2 || opcode == 0) {
                        pending = p;
                        at = 0;
                    }
                }
                int n = Math.min(len, pending.length - at);
                System.arraycopy(pending, at, b, off, n);
                at += n;
                return n;
            }
        }

        static final class Out extends OutputStream {
            private final OutputStream out;

            Out(OutputStream out) {
                this.out = out;
            }

            @Override
            public void write(int b) throws IOException {
                write(new byte[] {(byte) b}, 0, 1);
            }

            @Override
            public void write(byte[] b, int off, int len) throws IOException {
                ByteArrayOutputStream f = new ByteArrayOutputStream(len + 10);
                f.write(0x82);
                if (len < 126) {
                    f.write(len);
                } else if (len < 65536) {
                    f.write(126);
                    f.write(len >> 8);
                    f.write(len);
                } else {
                    f.write(127);
                    for (int i = 7; i >= 0; i--) {
                        f.write((int) ((long) len >> (i * 8)));
                    }
                }
                f.write(b, off, len);
                out.write(f.toByteArray());
            }

            @Override
            public void flush() throws IOException {
                out.flush();
            }
        }
    }
}
