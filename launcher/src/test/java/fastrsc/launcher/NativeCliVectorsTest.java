package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import fastrsc.server.login.CustomLogin;
import fastrsc.server.login.CustomPreLogin;
import fastrsc.server.login.LoginCodes;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.Usernames;
import fastrsc.server.net.ChannelFrames;
import fastrsc.server.net.FrameReader;
import fastrsc.server.protocol.ClientCommand;
import fastrsc.server.protocol.Families;
import fastrsc.server.protocol.Isaac;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.StringReader;
import java.io.StringWriter;
import java.math.BigInteger;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.security.Signature;
import java.security.spec.NamedParameterSpec;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.Random;
import java.util.TreeMap;
import java.util.function.UnaryOperator;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The parity vectors the native {@code fastrsc-cli} (launcher-rs) is tested against: each set made here, deterministically,
 * from this launcher's own classes, and held to the files checked in under {@code launcher-rs/tests/vectors}. With
 * {@code FASTRSC_WRITE_VECTORS=1} the files are written instead.
 */
class NativeCliVectorsTest {

    private static final Path VECTORS = Path.of("../launcher-rs/tests/vectors");
    private static final HexFormat HEX = HexFormat.of();
    private static final RsaKeys RSA = Tunnel.launcherKeys();
    private static final UnaryOperator<byte[]> DECRYPT = RSA::decrypt;
    private static final int[] ISAAC_VERSIONS = {196, 197, 198, 199, 200, 201, 202, 203, 233, 234, 235};
    private static final int[] VERSIONS = {38, 39, 40, 69, 115, 140, 177, 196, 197, 198, 199, 200, 201, 202, 203, 233, 234,
        235, 10009, 10010, 10011};

    @TempDir
    Path dir;

    // ---- the files ----

    @Test
    void isaac() throws Exception {
        check("isaac", isaacSet());
    }

    @Test
    void frames() throws Exception {
        check("frames", framesSet());
    }

    @Test
    void outbound() throws Exception {
        check("outbound", outboundSet());
    }

    @Test
    void logins() throws Exception {
        check("logins", loginsSet());
    }

    @Test
    void text() throws Exception {
        check("text", textSet());
    }

    @Test
    void files() throws Exception {
        check("files", filesSet());
    }

    @Test
    void http() throws Exception {
        check("http", httpSet());
    }

    private static void check(String name, Object set) throws IOException {
        byte[] made = (Json.pretty(set) + "\n").getBytes(StandardCharsets.UTF_8);
        Path f = VECTORS.resolve(name + ".json");
        if ("1".equals(System.getenv("FASTRSC_WRITE_VECTORS"))) {
            Files.createDirectories(VECTORS);
            Files.write(f, made);
            return;
        }
        assertTrue(Files.isRegularFile(f), f + " is missing: FASTRSC_WRITE_VECTORS=1 writes it");
        assertTrue(Arrays.equals(made, Files.readAllBytes(f)), f + " is not what this launcher makes now:"
                + " FASTRSC_WRITE_VECTORS=1 writes it again");
    }

    // ---- helpers ----

    private static Map<String, Object> map(Object... kv) {
        Map<String, Object> m = new LinkedHashMap<>();
        for (int i = 0; i < kv.length; i += 2) {
            m.put((String) kv[i], kv[i + 1]);
        }
        return m;
    }

    private static String hex(byte[] b) {
        return HEX.formatHex(b);
    }

    private static List<Object> ints(int[] a) {
        List<Object> out = new ArrayList<>();
        for (int x : a) {
            out.add((long) x);
        }
        return out;
    }

    private static byte[] bytes(Random r, int n) {
        byte[] b = new byte[n];
        r.nextBytes(b);
        return b;
    }

    private static byte[] cat(byte[]... parts) {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        for (byte[] p : parts) {
            o.writeBytes(p);
        }
        return o.toByteArray();
    }

    private static int[] keys(Random r) {
        return new int[] {r.nextInt(), r.nextInt(), r.nextInt(), r.nextInt()};
    }

    /** {@code b} cut into pieces of 1 byte to a few KB, now and then a run of single bytes. */
    private static List<byte[]> cut(Random r, byte[] b) {
        List<byte[]> out = new ArrayList<>();
        int at = 0;
        while (at < b.length) {
            int n = switch (r.nextInt(4)) {
                case 0 -> 1;
                case 1 -> 1 + r.nextInt(8);
                case 2 -> 1 + r.nextInt(200);
                default -> 1 + r.nextInt(3000);
            };
            n = Math.min(n, b.length - at);
            out.add(Arrays.copyOfRange(b, at, at + n));
            at += n;
        }
        return out;
    }

    private static byte[] authentic(int opcode, byte[] payload) {
        return ChannelFrames.encode(opcode, payload,
                payload.length + 1 < 160 ? FrameReader.Head.ONE : FrameReader.Head.TWO);
    }

    private static byte[] rsa(byte[] plain) {
        return new BigInteger(plain).modPow(RSA.exponent(), RSA.modulus()).toByteArray();
    }

    /** {@code DataConversions.usernameToHash}. */
    private static long usernameHash(String name) {
        String s = name.toLowerCase();
        StringBuilder t = new StringBuilder();
        for (char c : s.toCharArray()) {
            t.append(c >= 'a' && c <= 'z' || c >= '0' && c <= '9' ? c : ' ');
        }
        String u = t.toString().trim();
        if (u.length() > 12) {
            u = u.substring(0, 12);
        }
        long l = 0;
        for (char c : u.toCharArray()) {
            l *= 37;
            if (c >= 'a' && c <= 'z') {
                l += 1 + c - 'a';
            } else if (c >= '0' && c <= '9') {
                l += 27 + c - '0';
            }
        }
        return l;
    }

    private static String token(Random r) {
        String a = "abcdefghijklmnopqrstuvwxyz0123456789";
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < 20; i++) {
            b.append(a.charAt(r.nextInt(a.length())));
        }
        return b.toString();
    }

    private static String name(Random r) {
        String[] names = {"Wren", "Robin", "Bob the Bot", "mr big", "Zezima", "a", "ab12cd34ef56", "X_y-z", "Alice"};
        return names[r.nextInt(names.length)];
    }

    // ---- isaac ----

    private static Object isaacSet() {
        Random r = new Random(1);
        List<int[]> sets = new ArrayList<>(List.of(new int[4], new int[] {-1, -1, -1, -1},
                new int[] {Integer.MIN_VALUE, Integer.MAX_VALUE, 0, 1}, new int[] {0x11223344, -2, 0x7fffffff, 9},
                new int[] {1, 2, 3, 4}));
        while (sets.size() < 12) {
            sets.add(keys(r));
        }
        List<Object> cases = new ArrayList<>();
        for (int[] k : sets) {
            Isaac i = new Isaac(k);
            int[] next = new int[600];
            for (int n = 0; n < next.length; n++) {
                next[n] = i.next();
            }
            cases.add(map("keys", ints(k), "next", ints(next)));
        }
        return map("cases", cases);
    }

    // ---- frames ----

    private record Install(int after, FrameReader.Framing framing, int version, int[] keys) {}

    private static Map<String, Object> runFrames(List<byte[]> chunks, Install inst) {
        FrameReader reader = new FrameReader();
        List<Object> frames = new ArrayList<>();
        int[] count = {0};
        Runnable install = () -> {
            if (inst.framing() == FrameReader.Framing.ISAAC) {
                reader.authentic(new Isaac(inst.keys()), Families.check(inst.version()));
            } else {
                reader.plain(inst.framing());
            }
        };
        if (inst != null && inst.after() == 0) {
            install.run();
        }
        FrameReader.Sink sink = (opcode, payload, length, wire, head) -> {
            frames.add(map("opcode", (long) opcode, "payload", hex(payload), "length", (long) length, "wire", (long) wire,
                    "head", head.name()));
            count[0]++;
            if (inst != null && inst.after() == count[0]) {
                install.run();
            }
        };
        List<Object> hexChunks = new ArrayList<>();
        for (byte[] c : chunks) {
            hexChunks.add(hex(c));
            reader.feed(c, c.length, sink);
        }
        Object install1 = inst == null ? null : map("after", (long) inst.after(), "framing", inst.framing().name(),
                "version", (long) inst.version(), "keys", inst.keys() == null ? null : ints(inst.keys()));
        return map("chunks", hexChunks, "install", install1, "frames", frames, "broken", reader.broken(),
                "stalled", reader.stalled(), "client", reader.client().name());
    }

    /** A frame of an ISAAC family's, its opcode ciphered by the client's cipher; a valid opcode unless {@code wrong}. */
    private static byte[] isaacFrame(Random r, Isaac client, FrameReader.OpcodeCheck check, boolean wrong) {
        if (r.nextInt(6) == 0) {
            return ChannelFrames.encode(client.encode(r.nextInt(256)), bytes(r, 160 + r.nextInt(300)), FrameReader.Head.TWO);
        }
        for (int tries = 0; tries < 20000; tries++) {
            int op = r.nextInt(256);
            int n = r.nextInt(24);
            if (check.possiblyValid(op, n + 1) != wrong) {
                return ChannelFrames.encode(client.encode(op), bytes(r, n), FrameReader.Head.ONE);
            }
        }
        return ChannelFrames.encode(client.encode(0), bytes(r, 3), FrameReader.Head.ONE);
    }

    private static Object framesSet() {
        Random r = new Random(2);
        List<Object> cases = new ArrayList<>();
        for (int i = 0; i < 400; i++) {
            ByteArrayOutputStream s = new ByteArrayOutputStream();
            Install inst = null;
            int pre = 0;
            switch (i % 7) {
                case 0, 1 -> {
                    int version = ISAAC_VERSIONS[r.nextInt(ISAAC_VERSIONS.length)];
                    int[] k = keys(r);
                    if (r.nextBoolean()) {
                        s.writeBytes(authentic(32, new byte[] {(byte) r.nextInt(32)}));
                        pre++;
                    }
                    s.writeBytes(authentic(r.nextInt(5) == 0 ? 19 : 0, bytes(r, 40 + r.nextInt(180))));
                    pre++;
                    inst = new Install(pre, FrameReader.Framing.ISAAC, version, k);
                    Isaac client = new Isaac(k);
                    FrameReader.OpcodeCheck c = Families.check(version);
                    for (int f = 0, n = r.nextInt(12); f < n; f++) {
                        s.writeBytes(isaacFrame(r, client, c, r.nextInt(8) == 0));
                    }
                }
                case 2 -> {
                    int[] clear = {115, 140, 177};
                    int version = clear[r.nextInt(3)];
                    s.writeBytes(authentic(0, bytes(r, 30 + r.nextInt(150))));
                    pre = 1;
                    inst = new Install(pre, FrameReader.Framing.CLEAR, version, null);
                    for (int f = 0, n = r.nextInt(10); f < n; f++) {
                        s.writeBytes(authentic(r.nextInt(256), bytes(r, r.nextInt(8) == 0 ? 160 + r.nextInt(400) : r.nextInt(40))));
                    }
                }
                case 3 -> {
                    int[] u16 = {38, 39, 40, 69};
                    byte[] login = bytes(r, 30 + r.nextInt(10));
                    s.writeBytes(ChannelFrames.encode(0, login, FrameReader.Head.U16));
                    pre = 1;
                    inst = new Install(pre, FrameReader.Framing.U16, u16[r.nextInt(4)], null);
                    for (int f = 0, n = r.nextInt(10); f < n; f++) {
                        s.writeBytes(ChannelFrames.encode(r.nextInt(256), bytes(r, r.nextInt(60)), FrameReader.Head.U16));
                    }
                }
                case 4 -> {
                    if (r.nextBoolean()) {
                        s.writeBytes(new byte[] {0, 1, 19});
                    } else {
                        byte[] login = bytes(r, 38 + r.nextInt(100));
                        s.writeBytes(ChannelFrames.encode(r.nextInt(4) == 0 ? r.nextInt(20) : 0, login, FrameReader.Head.U16));
                        for (int f = 0, n = r.nextInt(8); f < n; f++) {
                            s.writeBytes(ChannelFrames.encode(r.nextInt(256), bytes(r, r.nextInt(80)), FrameReader.Head.U16));
                        }
                    }
                }
                case 5 -> {
                    s.writeBytes(bytes(r, 1 + r.nextInt(600)));
                    if (r.nextBoolean()) {
                        int version = ISAAC_VERSIONS[r.nextInt(ISAAC_VERSIONS.length)];
                        inst = new Install(r.nextInt(3), FrameReader.Framing.ISAAC, version, keys(r));
                    }
                }
                default -> {
                    int version = ISAAC_VERSIONS[r.nextInt(ISAAC_VERSIONS.length)];
                    int[] k = keys(r);
                    inst = new Install(0, FrameReader.Framing.ISAAC, version, k);
                    Isaac client = new Isaac(k);
                    FrameReader.OpcodeCheck c = Families.check(version);
                    for (int f = 0, n = 1 + r.nextInt(12); f < n; f++) {
                        s.writeBytes(isaacFrame(r, client, c, r.nextInt(5) == 0));
                    }
                }
            }
            cases.add(runFrames(cut(r, s.toByteArray()), inst));
        }
        cases.add(runFrames(List.of(new byte[] {(byte) 0xA0, 5, 1}, new byte[] {19, 0, 1, 19}), null));
        cases.add(runFrames(List.of(new byte[] {(byte) 0xA0, 5, 1, 19, 0, 5, 7}), null));
        cases.add(runFrames(List.of(new byte[] {0, 1}, new byte[] {19}), null));
        byte[] zeros = new byte[65600];
        cases.add(runFrames(cut(r, cat(new byte[] {0, 0}, zeros)), null));
        int[] k = {1, 2, 3, 4};
        byte[] login = authentic(0, bytes(r, 80));
        cases.add(runFrames(cut(r, cat(login, new byte[] {0}, zeros)), new Install(1, FrameReader.Framing.ISAAC, 235, k)));
        return map("cases", cases);
    }

    // ---- outbound ----

    private static byte[] customFrame(int opcode, byte[] body) {
        byte[] f = new byte[3 + body.length];
        f[0] = (byte) (f.length >> 8);
        f[1] = (byte) f.length;
        f[2] = (byte) opcode;
        System.arraycopy(body, 0, f, 3, body.length);
        return f;
    }

    private static byte[] configsFrame(Random r, boolean wellFormed) {
        StringBuilder b = new StringBuilder();
        for (int i = 0, n = r.nextInt(6); i < n; i++) {
            b.append("setting").append(r.nextInt(100)).append('\n');
        }
        if (wellFormed) {
            b.append(new BigInteger(17 + r.nextInt(20), r)).append('\n').append(new BigInteger(64 + r.nextInt(200), r)).append('\n');
        } else {
            switch (r.nextInt(4)) {
                case 0 -> b.append("x\n");
                case 1 -> b.append("65537\nabc\n");
                case 2 -> b.append("12");
                default -> b.append("");
            }
        }
        byte[] body = cat(b.toString().getBytes(StandardCharsets.US_ASCII), new byte[] {(byte) r.nextInt(2), (byte) r.nextInt(2)});
        return customFrame(19, body);
    }

    private static int injectVersion(Random r, FrameReader.Framing framing) {
        return switch (framing) {
            case CUSTOM -> 10009 + r.nextInt(3);
            case ISAAC -> ISAAC_VERSIONS[r.nextInt(ISAAC_VERSIONS.length)];
            case CLEAR -> new int[] {115, 140, 177}[r.nextInt(3)];
            case U16 -> new int[] {38, 39, 40, 69}[r.nextInt(4)];
        };
    }

    private static final String[] TEXTS = {"Log out and back in to switch to world 3", "There is no world 9",
        "You are on world 1; your next login goes to the default world (2)", "Worlds: 1, 2 (full), 3 (down)", "",
        "Ünïcödé ✓ text", "x".repeat(170), "Your world could not be set"};

    private static Object outboundSet() {
        Random r = new Random(3);
        List<Object> encode = new ArrayList<>();
        for (int i = 0; i < 60; i++) {
            FrameReader.Head head = FrameReader.Head.values()[i % 3];
            int n = switch (r.nextInt(4)) {
                case 0 -> 0;
                case 1 -> 1;
                case 2 -> r.nextInt(40);
                default -> 150 + r.nextInt(400);
            };
            byte[] p = bytes(r, n);
            int op = r.nextInt(256);
            encode.add(map("opcode", (long) op, "payload", hex(p), "head", head.name(), "out", hex(ChannelFrames.encode(op, p, head))));
        }
        List<Object> withKey = new ArrayList<>();
        for (int i = 0; i < 40; i++) {
            byte[] f = i < 4 ? Arrays.copyOf(new byte[] {0, 5, 19, 10, 0}, i + 1) : configsFrame(r, i % 3 != 0);
            String out;
            try {
                out = hex(ChannelFrames.withKey(f, RSA.exponent(), RSA.modulus()));
            } catch (IllegalArgumentException e) {
                out = null;
            }
            withKey.add(map("frame", hex(f), "out", out));
        }
        List<Object> cases = new ArrayList<>();
        for (int i = 0; i < 300; i++) {
            FrameReader.Framing framing = FrameReader.Framing.values()[i % 4];
            int[] k = framing == FrameReader.Framing.ISAAC ? keys(r) : null;
            boolean key = r.nextInt(3) != 0;
            ByteArrayOutputStream world = new ByteArrayOutputStream();
            for (int f = 0, n = 1 + r.nextInt(8); f < n; f++) {
                switch (framing) {
                    case CUSTOM -> {
                        int c = r.nextInt(10);
                        if (c < 2) {
                            world.writeBytes(configsFrame(r, c == 0 || r.nextInt(6) != 0));
                        } else if (c == 2) {
                            world.writeBytes(new byte[] {0, (byte) r.nextInt(2)});
                        } else {
                            world.writeBytes(customFrame(r.nextInt(256), bytes(r, r.nextInt(c == 3 ? 400 : 40))));
                        }
                    }
                    case U16 -> world.writeBytes(ChannelFrames.encode(r.nextInt(256), bytes(r, r.nextInt(60)), FrameReader.Head.U16));
                    default -> world.writeBytes(authentic(r.nextInt(256), bytes(r, r.nextInt(5) == 0 ? 160 + r.nextInt(300) : r.nextInt(40))));
                }
            }
            byte[] all = world.toByteArray();
            List<Object> ops = new ArrayList<>();
            List<byte[]> steps = new ArrayList<>();
            List<String> kinds = new ArrayList<>();
            for (byte[] piece : cut(r, all)) {
                if (r.nextInt(4) == 0) {
                    kinds.add("inject");
                    steps.add(ClientCommand.serverMessage(injectVersion(r, framing), TEXTS[r.nextInt(TEXTS.length)]));
                }
                if (r.nextInt(25) == 0) {
                    kinds.add("discard");
                    steps.add(null);
                }
                kinds.add("feed");
                steps.add(piece);
            }
            if (r.nextBoolean()) {
                kinds.add("inject");
                steps.add(ClientCommand.serverMessage(injectVersion(r, framing), TEXTS[r.nextInt(TEXTS.length)]));
            }
            ChannelFrames.Outbound o = new ChannelFrames.Outbound(framing, k == null ? null : new Isaac(k),
                    key ? RSA.exponent() : null, key ? RSA.modulus() : null);
            List<Object> out = new ArrayList<>();
            String error = null;
            for (int s = 0; s < steps.size(); s++) {
                String kind = kinds.get(s);
                byte[] b = steps.get(s);
                switch (kind) {
                    case "inject" -> {
                        ops.add(map("inject", hex(b)));
                        o.inject(b, f -> out.add(hex(f)));
                    }
                    case "discard" -> {
                        ops.add(map("discard", true));
                        o.discardPartial();
                    }
                    default -> {
                        ops.add(map("feed", hex(b)));
                        try {
                            o.feed(b, 0, b.length, f -> out.add(hex(f)));
                        } catch (IllegalArgumentException e) {
                            error = e.getMessage();
                        }
                    }
                }
                if (error != null) {
                    break;
                }
            }
            cases.add(map("framing", framing.name(), "keys", k == null ? null : ints(k), "key", key, "ops", ops, "out", out,
                    "error", error));
        }
        return map("encode", encode, "withKey", withKey, "cases", cases);
    }

    // ---- logins ----

    private static byte[] login235(Random r, int[] k, String password, String username, int version) {
        ByteBuffer plain = ByteBuffer.allocate(61);
        plain.put((byte) 10);
        for (int x : k) {
            plain.putInt(x);
        }
        String p = password.length() > 20 ? password.substring(0, 20) : password + " ".repeat(20 - password.length());
        plain.put(p.getBytes(StandardCharsets.ISO_8859_1));
        plain.put((byte) 0);
        for (int i = 0; i < 5; i++) {
            plain.putInt(r.nextInt());
        }
        plain.put((byte) 1).put((byte) 2).put((byte) 3);
        byte[] block = rsa(plain.array());
        ByteArrayOutputStream x = new ByteArrayOutputStream();
        x.write(0);
        for (int i = 0; i < 6; i++) {
            x.writeBytes(ByteBuffer.allocate(4).putInt(r.nextInt()).array());
        }
        x.writeBytes(username.getBytes(StandardCharsets.UTF_8));
        byte[] xtea = encipher(x.toByteArray(), k);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.writeBytes(new byte[] {(byte) r.nextInt(2), 0, 0, (byte) (version >> 8), (byte) version});
        out.write(block.length >> 8);
        out.write(block.length);
        out.writeBytes(block);
        out.write(xtea.length >> 8);
        out.write(xtea.length);
        out.writeBytes(xtea);
        return out.toByteArray();
    }

    static byte[] encipher(byte[] data, int[] keys) {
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

    private static byte[] login203(Random r, int[] k, String password, String username, int version) {
        ByteArrayOutputStream plain = new ByteArrayOutputStream();
        plain.write(10);
        for (int x : k) {
            plain.writeBytes(ByteBuffer.allocate(4).putInt(x).array());
        }
        plain.writeBytes(ByteBuffer.allocate(4).putInt(r.nextInt()).array());
        plain.writeBytes((username + "\n").getBytes(StandardCharsets.ISO_8859_1));
        plain.writeBytes((password + (r.nextInt(5) == 0 ? "" : "\n")).getBytes(StandardCharsets.ISO_8859_1));
        byte[] block = rsa(plain.toByteArray());
        return cat(new byte[] {(byte) r.nextInt(2), 0, (byte) version, (byte) r.nextInt(), (byte) r.nextInt()}, block);
    }

    private static final int SESSION = 0x12345678;

    private static byte[] login177(Random r, String password, String username, int version, int session) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(0);
        out.write(version);
        if (version > 135) {
            out.writeBytes(new byte[] {(byte) r.nextInt(), (byte) r.nextInt()});
        }
        out.writeBytes(ByteBuffer.allocate(8).putLong(usernameHash(username)).array());
        byte[] pass = Arrays.copyOf(password.getBytes(StandardCharsets.ISO_8859_1), 21);
        for (int i = pass.length - 1; i >= 0 && pass[i] == 0; i--) {
            pass[i] = ' ';
        }
        for (int i = 0; i < 3; i++) {
            ByteBuffer b = ByteBuffer.allocate(15);
            b.put((byte) (1 + r.nextInt(100))).put((byte) r.nextInt()).put((byte) r.nextInt()).put((byte) r.nextInt());
            b.putInt(session);
            b.put(pass, i * 7, 7);
            byte[] block = rsa(b.array());
            out.write(block.length);
            out.writeBytes(block);
        }
        out.writeBytes(ByteBuffer.allocate(4).putInt(r.nextInt()).array());
        return out.toByteArray();
    }

    private static byte[] login69(Random r, String password, String username, int total) {
        ByteBuffer b = ByteBuffer.allocate(total);
        b.putLong(usernameHash(username));
        byte[] p = Arrays.copyOf(password.getBytes(StandardCharsets.ISO_8859_1), 20);
        for (int i = 0; i < 20; i++) {
            if (p[i] == 0) {
                p[i] = ' ';
            }
        }
        b.put(p);
        b.putShort((short) new int[] {1, 2, 3, 4, 5, 6, 61, 69, 74, 92}[r.nextInt(10)]);
        while (b.hasRemaining()) {
            b.put((byte) r.nextInt());
        }
        return b.array();
    }

    private static Object authenticResult(byte[] payload, int length, int sessionId) {
        try {
            var modern = fastrsc.server.protocol.rev235.LoginBlock.parse(payload, length, DECRYPT);
            if (modern != null) {
                return map("kind", "235", "version", (long) modern.version(), "keys", ints(modern.keys()), "password",
                        modern.password(), "username", modern.username());
            }
            var legacy = fastrsc.server.protocol.rev203.LoginBlock.parse(payload, length, DECRYPT);
            if (legacy != null) {
                return map("kind", "203", "version", (long) legacy.version(), "keys", ints(legacy.keys()), "username",
                        legacy.username(), "password", legacy.password());
            }
            var blocks = fastrsc.server.protocol.rev177.LoginBlock.parse(payload, length, DECRYPT, sessionId);
            if (blocks != null) {
                return map("kind", "177", "version", (long) blocks.version(), "username", blocks.username(), "password",
                        blocks.password(), "sessionId", (long) blocks.sessionId(), "errored", blocks.errored());
            }
            var retro = fastrsc.server.protocol.rev69.LoginBlock.parse(payload, length);
            if (retro != null) {
                return map("kind", "69", "version", (long) retro.version(), "username", retro.username(), "password",
                        retro.password());
            }
            return map("kind", "none");
        } catch (RuntimeException e) {
            return map("kind", "throw");
        }
    }

    private static byte[] mutate(Random r, byte[] b) {
        byte[] m = b.clone();
        switch (r.nextInt(6)) {
            case 0 -> m = Arrays.copyOf(m, Math.max(2, r.nextInt(Math.max(1, m.length))));
            case 1 -> {
                for (int i = 0, n = 1 + r.nextInt(3); i < n; i++) {
                    m[r.nextInt(m.length)] ^= (byte) (1 << r.nextInt(8));
                }
            }
            case 2 -> {
                if (m.length > 8) {
                    m[5 + r.nextInt(Math.min(3, m.length - 5))] = (byte) r.nextInt();
                }
            }
            case 3 -> m = cat(m, bytes(r, 1 + r.nextInt(20)));
            case 4 -> {
                if (m.length > 7) {
                    m[5] = 0;
                    m[6] = (byte) r.nextInt(3);
                }
            }
            default -> {
                for (int i = 3 + r.nextInt(Math.max(1, m.length - 3)); i < m.length; i++) {
                    m[i] = (byte) r.nextInt();
                }
            }
        }
        return m;
    }

    private static Object loginsSet() {
        Random r = new Random(4);
        List<Object> authentic = new ArrayList<>();
        java.util.function.BiConsumer<byte[], Integer> add = (payload, sessionId) -> {
            int length = payload.length + 1 < 160 ? payload.length + 1 : payload.length;
            authentic.add(map("opcode", 0L, "payload", hex(payload), "length", (long) length, "sessionId", (long) sessionId,
                    "result", authenticResult(payload, length, sessionId)));
        };
        java.util.function.BiConsumer<byte[], Integer> addExact = (payload, length) -> authentic.add(map("opcode", 0L,
                "payload", hex(payload), "length", (long) length, "sessionId", -1L, "result", authenticResult(payload, length, -1)));
        for (int i = 0; i < 1500; i++) {
            String pass = r.nextInt(4) == 0 ? "short" : token(r);
            String user = name(r);
            int session = r.nextBoolean() ? -1 : SESSION;
            byte[] valid;
            int kind = i % 6;
            switch (kind) {
                case 0, 1 -> valid = login235(r, keys(r), pass, user, new int[] {233, 234, 235, 300, 1000}[r.nextInt(5)]);
                case 2 -> valid = login203(r, keys(r), pass, user, 178 + r.nextInt(27));
                case 3 -> {
                    int version = new int[] {93, 115, 135, 136, 140, 177}[r.nextInt(6)];
                    int sent = r.nextInt(6) == 0 ? SESSION + 1 : SESSION;
                    valid = login177(r, pass, user, version, sent);
                }
                case 4 -> {
                    int total = new int[] {30, 34, 38}[r.nextInt(3)];
                    valid = login69(r, pass, user, total);
                    byte[] p = r.nextInt(3) == 0 ? mutate(r, valid) : valid;
                    addExact.accept(p, r.nextInt(5) == 0 ? p.length + 1 : p.length);
                    continue;
                }
                default -> {
                    byte[] p = bytes(r, 10 + r.nextInt(200));
                    p[0] = (byte) r.nextInt(3);
                    if (r.nextBoolean()) {
                        p[1] = 0;
                    }
                    if (r.nextBoolean()) {
                        p[2] = (byte) r.nextInt(206);
                    }
                    add.accept(p, session);
                    continue;
                }
            }
            add.accept(r.nextInt(3) == 0 ? mutate(r, valid) : valid, session);
        }
        // Retro clients by their protocol version in the first bytes, not their length.
        for (int v = 1; v < 93; v += 7) {
            byte[] p = cat(new byte[] {0, (byte) v}, bytes(r, 30));
            addExact.accept(p, p.length);
        }
        // Empty and short RSA blocks.
        addExact.accept(new byte[] {0, 0, 0, 0, (byte) 235, 0, 0, 0, 0, 0, 0, 0}, 13);
        addExact.accept(cat(new byte[] {0, 0, 0, 0, (byte) 235, 0, 1, 5, 0, 0}, bytes(r, 10)), 21);
        addExact.accept(cat(new byte[] {0, 0, (byte) 203, 1, 2}, rsa(new byte[] {1, 2})), 20);

        List<Object> custom = new ArrayList<>();
        for (int i = 0; i < 400; i++) {
            int version = new int[] {10009, 10010, 10011, 10069, 9999, 10020}[r.nextInt(6)];
            int enc = r.nextInt(5) == 0 ? 2 : r.nextInt(2);
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            b.write(r.nextInt(3));
            b.writeBytes(ByteBuffer.allocate(4).putInt(version).array());
            b.writeBytes(((r.nextInt(5) == 0 ? "  " : "") + name(r) + "\n").getBytes(StandardCharsets.ISO_8859_1));
            String pass = token(r);
            if (version < 10010 || version == 10069) {
                b.writeBytes((pass + "\n").getBytes(StandardCharsets.ISO_8859_1));
            } else {
                b.write(enc);
                if (enc == 0) {
                    b.writeBytes((pass + "\n").getBytes(StandardCharsets.ISO_8859_1));
                } else if (enc == 1) {
                    byte[] block = r.nextInt(10) == 0 ? new byte[0] : rsa(cat(new byte[] {(byte) (1 + r.nextInt(100))},
                            (pass.substring(1) + (r.nextBoolean() ? "" : "   ")).getBytes(StandardCharsets.ISO_8859_1)));
                    b.write(block.length >> 8);
                    b.write(block.length);
                    b.writeBytes(block);
                    int details = r.nextInt(8) == 0 ? 0 : 1 + r.nextInt(70);
                    b.write(details >> 8);
                    b.write(details);
                    b.writeBytes(bytes(r, details));
                }
            }
            b.writeBytes(ByteBuffer.allocate(8).putLong(r.nextLong()).array());
            b.writeBytes(bytes(r, r.nextInt(12)));
            byte[] p = b.toByteArray();
            if (r.nextInt(3) == 0) {
                p = Arrays.copyOf(p, r.nextInt(p.length + 1));
            }
            CustomLogin c = CustomLogin.parse(p, DECRYPT);
            custom.add(map("payload", hex(p), "result", c == null ? null : map("reconnecting", c.reconnecting(), "version",
                    (long) c.version(), "username", c.username(), "password", c.password(), "uid", c.uid(), "limits", hex(c.limits()))));
        }

        List<Object> pre = new ArrayList<>();
        int[] ops = {0, 2, 4, 8, 19, 3, 32, 77};
        for (int i = 0; i < 300; i++) {
            int op = ops[r.nextInt(ops.length)];
            byte[] p = bytes(r, r.nextInt(30));
            if (op == 8) {
                for (int j = 0; j < p.length; j++) {
                    if (r.nextInt(4) == 0) {
                        p[j] = 10;
                    }
                }
            }
            int length = r.nextBoolean() ? p.length : p.length + 1;
            pre.add(map("opcode", (long) op, "payload", hex(p), "length", (long) length, "answer",
                    CustomPreLogin.answer(op, p, length).name()));
        }
        return map("authentic", authentic, "custom", custom, "preLogin", pre);
    }

    // ---- text ----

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

    private static Object textSet() {
        Random r = new Random(5);
        List<byte[]> payloads = new ArrayList<>();
        for (String s : List.of("world 3", "world default", "world", "World", "WORLD 2", "worlds", "world  3 ", "::world 3",
                "/world 2", "::World", "/::world", "say hi", "", "world\nx", "world 1 2", " world")) {
            byte[] b = s.getBytes(StandardCharsets.ISO_8859_1);
            payloads.add(b);
            payloads.add(cat(new byte[] {0}, b, new byte[] {0}));
            payloads.add(cat(new byte[] {0}, b));
            payloads.add(cat(b, new byte[] {10, 'x'}));
        }
        payloads.add(new byte[0]);
        payloads.add(new byte[] {1, 'w'});
        payloads.add(new byte[] {(byte) 0xE9, (byte) 0x80, (byte) 0xFF, 'a'});
        payloads.add(new byte[] {0, (byte) 0xE9, (byte) 0x80, 0});
        payloads.add(new byte[] {':', ':', (byte) 0xC3, (byte) 0xA9});
        List<Object> command = new ArrayList<>();
        for (int v : VERSIONS) {
            for (byte[] p : payloads) {
                for (int op : new int[] {commandOpcode(v), (commandOpcode(v) + 1) & 0xFF}) {
                    command.add(map("version", (long) v, "opcode", (long) op, "payload", hex(p), "line", ClientCommand.command(v, op, p)));
                }
            }
            command.add(map("version", 204L, "opcode", 38L, "payload", "", "line", ClientCommand.command(204, 38, new byte[0])));
        }
        List<Object> serverMessage = new ArrayList<>();
        for (int v : VERSIONS) {
            for (String t : TEXTS) {
                serverMessage.add(map("version", (long) v, "text", t, "frame", hex(ClientCommand.serverMessage(v, t))));
            }
            serverMessage.add(map("version", (long) v, "text", "y".repeat(156), "frame", hex(ClientCommand.serverMessage(v, "y".repeat(156)))));
            serverMessage.add(map("version", (long) v, "text", "y".repeat(158), "frame", hex(ClientCommand.serverMessage(v, "y".repeat(158)))));
        }
        List<Object> isWorld = new ArrayList<>();
        for (String s : List.of("world", "World 3", "WORLD", "worlds", "world default", " world", "world\t3", "wörld", "",
                "world  ", "the world", "w")) {
            isWorld.add(map("line", s, "is", WorldCommand.is(s)));
        }
        List<Object> codes = new ArrayList<>();
        for (int v : new int[] {38, 69, 92, 93, 115, 177, 196, 203, 204, 205, 235, 10009}) {
            for (int resp = -1; resp <= 120; resp++) {
                codes.add(map("version", (long) v, "response", (long) resp, "code", (long) LoginCodes.forVersion(v, resp)));
            }
        }
        List<Object> sanitize = new ArrayList<>();
        List<String> ins = new ArrayList<>(List.of("Wren", "  Wren  ", "Bob_the-Bot", "a,\tb", "a\tb", "a, b", ",\n", "x=y,z",
                "Ünï", "a\u00A0b", "😀name", "\t\n", "", "Mr  Big", "x\u000Bz", "x,\u000Bz", "1@2#3"));
        String alpha = "aZ09 ,=\t\n_-!é😀\r\u000Bx";
        for (int i = 0; i < 80; i++) {
            StringBuilder b = new StringBuilder();
            for (int j = 0, n = r.nextInt(14); j < n; j++) {
                b.appendCodePoint(alpha.codePointAt(alpha.offsetByCodePoints(0, r.nextInt(alpha.codePointCount(0, alpha.length())))));
            }
            ins.add(b.toString());
        }
        for (String s : ins) {
            sanitize.add(map("in", s, "out", Usernames.sanitize(s)));
        }
        List<Object> hash = new ArrayList<>();
        List<Long> hs = new ArrayList<>(List.of(0L, 1L, 26L, 27L, 36L, 37L, -1L, Long.MIN_VALUE, Long.MAX_VALUE,
                usernameHash("wren"), usernameHash("bob the bot"), usernameHash("ab12cd34ef56"), usernameHash(" a b ")));
        for (int i = 0; i < 60; i++) {
            hs.add(i % 2 == 0 ? r.nextLong() : Math.abs(r.nextLong()) % 6582952005840035281L);
        }
        for (long h : hs) {
            hash.add(map("hash", h, "name", Usernames.hashToUsername(h)));
        }
        List<Object> framing = new ArrayList<>();
        List<Integer> vs = new ArrayList<>();
        for (int v = -1; v <= 300; v++) {
            vs.add(v);
        }
        for (int v = 9999; v <= 10100; v++) {
            vs.add(v);
        }
        vs.add(19999);
        vs.add(20000);
        for (int v : vs) {
            FrameReader.Framing f = Families.framing(v);
            framing.add(map("version", (long) v, "framing", f == null ? null : f.name()));
        }
        List<Object> check = new ArrayList<>();
        for (int v : ISAAC_VERSIONS) {
            FrameReader.OpcodeCheck c = Families.check(v);
            byte[] bits = new byte[256 * 32 / 8];
            for (int op = 0; op < 256; op++) {
                for (int len = 0; len < 32; len++) {
                    if (c.possiblyValid(op, len)) {
                        int i = op * 32 + len;
                        bits[i / 8] |= (byte) (1 << (i % 8));
                    }
                }
            }
            check.add(map("version", (long) v, "valid", hex(bits)));
        }
        return map("command", command, "serverMessage", serverMessage, "isWorld", isWorld, "codes", codes, "sanitize",
                sanitize, "hash", hash, "framing", framing, "check", check);
    }

    // ---- files ----

    private Object filesSet() throws Exception {
        Random r = new Random(6);
        List<Object> store = new ArrayList<>();
        List<List<String[]>> entrySets = List.of(
                List.of(new String[] {"site", "https://fastrsc.example"}, new String[] {"token", "Abc-def_123"},
                        new String[] {"label", "Linux launcher (headless) on nas"}),
                List.of(new String[] {"port.kimchi", "43595"}, new String[] {"port.radium", "43594"}),
                List.of(new String[] {"key with spaces", "value with spaces"}, new String[] {"a=b", "c=d"},
                        new String[] {"x:y", "1:2"}, new String[] {"#hash", "#v"}, new String[] {"!bang", "!v"},
                        new String[] {"back\\slash", "C:\\path\\x"}, new String[] {"tab\tkey", "tab\tvalue"},
                        new String[] {"nl\nkey", "line1\nline2\rx\fy"}, new String[] {" lead", "  lead"},
                        new String[] {"empty", ""}, new String[] {"ünï", "çödé ✓ 😀"}, new String[] {"", "emptykey"},
                        new String[] {"trail ", "trail "}, new String[] {"Z", "upper"}, new String[] {"a", "lower"}),
                List.of());
        for (List<String[]> e : entrySets) {
            for (String comment : List.of("fastrsc launcher: the last choices and the realms' ports",
                    "fastrsc launcher: this machine's sign-in. Keep it private.", "a comment\nwith #lines and ünï")) {
                Properties p = new Properties();
                List<Object> pairs = new ArrayList<>();
                for (String[] kv : e) {
                    p.setProperty(kv[0], kv[1]);
                    pairs.add(List.of(kv[0], kv[1]));
                }
                StringWriter w = new StringWriter();
                p.store(w, comment);
                List<String> lines = new ArrayList<>(List.of(w.toString().split("\n", -1)));
                int date = 0;
                while (!lines.get(date).matches("#[A-Z][a-z]{2} [A-Z][a-z]{2} [0-9]{2} .*")) {
                    date++;
                }
                lines.remove(date);
                store.add(map("entries", pairs, "comment", comment, "text", String.join("\n", lines)));
            }
        }
        List<Object> load = new ArrayList<>();
        for (String t : List.of("a=1\nb = 2\nc:3\nd 4\n", "# comment\n! bang\n  key = value  \n\n   \n",
                "esc=\\t\\n\\r\\f\\\\\\=\\:\\#x\\u0041\\u00e9\n", "cont=one \\\n    two \\\n three\n", "k\\ ey=v\\ al\n",
                "crlf=1\r\nx=2\r\n", "cr=1\ry=2\r", "trail=back\\", "only\n", "=novalue\n", ":colon\n", "dup=1\ndup=2\n",
                "tab\tsep\n", "uni=ünï ✓\n", "  \\  lead=x\n", "a=b=c:d\n", "#x=1\n x=2\n", "\\u0062=\\uzz\n".replace("\\uzz", "u")
                , "world=3\nWorld=4\n")) {
            Properties p = new Properties();
            p.load(new StringReader(t));
            TreeMap<String, String> sorted = new TreeMap<>();
            for (String k : p.stringPropertyNames()) {
                sorted.put(k, p.getProperty(k));
            }
            List<Object> pairs = new ArrayList<>();
            sorted.forEach((k, v) -> pairs.add(List.of(k, v)));
            load.add(map("text", t, "entries", pairs));
        }

        List<String> befores = new ArrayList<>(List.of("world=default\n", "world=2\n", "World = 2\n", "# mine\nworld=1\nnote=x\n",
                "world=1\r\nother=2\r\n", "a=1\nworld=2\nworld=3\n", "#world=1\n", "x=1", "", "\n\n", "  world  =  9  \nz\n",
                "world\n", "=world\n", "world:3\n"));
        List<Object> charactersWrite = new ArrayList<>();
        Path folders = dir.resolve("FastRSC");
        Path file = folders.resolve("Kimchi/characters/Wren.properties");
        for (String before : prepend(null, befores)) {
            for (String world : List.of("3", "default")) {
                deleteAll(folders);
                if (before != null) {
                    Files.createDirectories(file.getParent());
                    Files.writeString(file, before);
                }
                new Characters(folders).write("Wren", "kimchi", world);
                charactersWrite.add(map("before", before, "world", world, "after", Files.readString(file)));
            }
        }
        List<Object> charactersRead = new ArrayList<>();
        for (String text : befores) {
            deleteAll(folders);
            Files.createDirectories(file.getParent());
            Files.writeString(file, text);
            charactersRead.add(map("text", text, "value", new Characters(folders).read("Wren", "kimchi")));
        }

        List<Object> lines = new ArrayList<>();
        Path lf = dir.resolve("lines/file");
        record L(String before, String section, String key, String value, ClientConfigs.Lines.Style style) {}
        var P = ClientConfigs.Lines.Style.PROPERTIES;
        var T = ClientConfigs.Lines.Style.TOML;
        var I = ClientConfigs.Lines.Style.INI;
        List<L> ls = List.of(new L(null, null, "password", "tok", P),
                new L("account-name=Wren\naccount-password=old\n", null, "account-password", "tok", P),
                new L("# c\npassword: old\nhost=x\n", null, "password", "tok", P),
                new L("a=1\r\nb=2\r\n", null, "c", "3", P), new L("a=1", null, "b", "2", P),
                new L("! x\n;y=1\nPassword=old\npassword=old2\n", null, "password", "new", P),
                new L(null, "account", "pass", "\"tok\"", T),
                new L("[account]\nuser = \"Wren\"\npass = \"\"\n\n[script]\nname = \"x\"\n", "account", "pass", "\"tok\"", T),
                new L("[account]\nuser = \"Wren\"\n\n\n[script]\nname = \"x\"\n", "account", "enabled", "true", T),
                new L("user = 1\n[other]\nx = 1\n", "server", "address", "\"127.0.0.1:43594\"", T),
                new L("[[x]]\na = 1\n[server]\naddress = \"old\"\n", "server", "address", "\"new\"", T),
                new L("[server] # c\naddress=\"o\"\n", "server", "address", "\"n\"", T),
                new L("pass = \"top\"\n[account]\n", "account", "pass", "\"t\"", T),
                new L("[account]", "account", "pass", "\"t\"", T),
                new L(null, null, "password", "tok", I), new L("username = Wren\npassword = old\r\n", null, "password", "tok", I),
                new L("last_world=3\n", null, "last_world", "0", I), new L("x = 1\n\n", null, "y", "2", I));
        for (L l : ls) {
            Files.deleteIfExists(lf);
            Files.createDirectories(lf.getParent());
            if (l.before() != null) {
                Files.writeString(lf, l.before());
            }
            ClientConfigs.Lines.set(lf, l.section(), l.key(), l.value(), l.style());
            lines.add(map("before", l.before(), "section", l.section(), "key", l.key(), "value", l.value(), "style",
                    l.style().name(), "after", Files.readString(lf)));
        }

        List<Object> values = new ArrayList<>();
        for (int i = 0; i < 3; i++) {
            List<FolderFiles.Realm> realms = new ArrayList<>();
            List<Object> rs = new ArrayList<>();
            if (i > 0) {
                realms.add(new FolderFiles.Realm("Radium", true, 43594, true));
                realms.add(new FolderFiles.Realm("kimchi", false, 43595 + i, i == 1));
            }
            for (FolderFiles.Realm x : realms) {
                rs.add(map("key", x.key(), "authentic", x.authentic(), "port", (long) x.port(), "listening", x.listening()));
            }
            String version = i == 0 ? "source" : "0.3." + i;
            String fo = i == 2 ? "/srv/u/x/../FastRSC" : "/srv/u/FastRSC";
            String tf = i == 2 ? "/tmp/tok en" : "/srv/u/FastRSC/.token";
            values.add(map("version", version, "folders", fo, "tokenFile", tf, "realms", rs, "text",
                    FolderFiles.values(version, Path.of(fo), Path.of(tf), RSA, realms)));
        }

        List<Object> json = new ArrayList<>();
        for (String in : List.of("{}", "[]", "{\"a\":1,\"b\":[true,false,null],\"c\":{\"d\":\"e\"}}", " { \"x\" : -12 } ",
                "\"a\\\"b\\\\c\\/d\\b\\f\\n\\r\\t\\u0041\\u00e9\\u0001\"", "[1,2,[3,[4]]]", "{\"a\":{}}", "[{},[]]", "1.5",
                "-0", "123456789012345", "true", "null", "\"ünï ✓ 😀\"", "{\"a\":1,}", "[1,]", "{a:1}", "\"\\x\"", "\"a\nb\"",
                "", "  ", "1 2", "{\"a\":1}x", "[\"\\u00\"]", "99999999999999999999", "1e3", "\"\u0000\"".replace("\u0000", "\\u0000"),
                "{\"k\":\"\\u001f\"}", "{\"dup\":1,\"dup\":2}", "nul", "-", "[\t1\r\n]")) {
            Object v;
            try {
                v = Json.parse(in);
                json.add(map("in", in, "write", Json.write(v), "pretty", Json.pretty(v)));
            } catch (IllegalArgumentException e) {
                json.add(map("in", in, "write", null, "pretty", null));
            }
        }
        List<Object> realmFolder = new ArrayList<>();
        for (String in : List.of("kimchi", "radium", "con", "CON", "Con.txt", "README.md", "readme.md", "launcher.json",
                "Com1.x", "lpt9", "..a..", " x ", "ünï", "a/b\\c:d", "", "...", "Kimchi", "my realm", "com10")) {
            realmFolder.add(map("in", in, "out", Places.realmFolder(in)));
        }
        List<Object> label = new ArrayList<>();
        List<String> hosts = new ArrayList<>(Arrays.asList(null, "nas", "localhost", "LOCALHOST", "(none)", "nas\nsecond",
                "  spaced   out  host  ", "h".repeat(80), "ctl\u0007host\u200b", "emoji😀host", "😀".repeat(40), "", "   "));
        for (String os : List.of("Linux", "Mac OS X", "Windows 11", "FreeBSD", "", "Some/Weird OS-9", "x".repeat(40))) {
            for (String h : hosts) {
                for (boolean headless : new boolean[] {true, false}) {
                    label.add(map("os", os, "host", h, "headless", headless, "label", MachineLabel.of(os, h, headless)));
                }
            }
        }
        List<Object> clean = new ArrayList<>();
        for (String h : hosts) {
            if (h == null) {
                continue;
            }
            for (int max : new int[] {5, 20, 64}) {
                clean.add(map("in", h, "max", (long) max, "out", MachineLabel.clean(h, max)));
            }
        }
        List<Object> shaped = new ArrayList<>();
        for (String in : List.of("abcdefghij0123456789", "ABCDEFGHIJ0123456789", "abc", "abcdefghij01234567890",
                "abcdefghij012345678_", "", "zzzzzzzzzzzzzzzzzzzz")) {
            shaped.add(map("in", in, "is", MachineToken.shaped(in)));
        }
        List<Object> seen = new ArrayList<>();
        Path sf = dir.resolve("seen/release.seen");
        Files.createDirectories(sf.getParent());
        String sha = "a".repeat(64);
        for (String text : List.of("serial 3\nsha256 " + sha + "\n", "serial 3\r\nsha256 " + sha, "  serial  7 \nsha256  " + sha + "  \n",
                "serial -1\nsha256 " + sha + "\n", "serial x\nsha256 " + sha + "\n", "serial 3\nsha256 ABC\n", "serial 3\n",
                "", "serial 3\nsha256 " + sha + "\nextra\n", "sha256 " + sha + "\nserial 3\n")) {
            Files.writeString(sf, text);
            Object result;
            try {
                Release.Seen s = Release.Seen.read(sf);
                result = map("serial", s.serial(), "sha256", s.sha256());
            } catch (IOException e) {
                result = map("error", e.getMessage().replace(sf.toString(), "<file>"));
            }
            seen.add(map("text", text, "result", result));
        }

        List<Object> versions = new ArrayList<>();
        for (String[] ab : new String[][] {{"1.0.1", "1.0"}, {"1.0", "1.0.0"}, {"0.10", "0.9"}, {"2", "10"}, {"source", "1.0"},
            {"1.0", "source"}, {"1.2.3.4", "1.2.3"}, {"1.2.3.4.5", "1"}, {"01.2", "1.1"}, {"1.x", "0"}, {"", "1"}, {"0", ""},
            {"9999", "1.2.3"}, {"1.0.0", "1.0.1"}}) {
            versions.add(map("a", ab[0], "b", ab[1], "newer", Updater.newer(ab[0], ab[1])));
        }
        return map("propertiesStore", store, "propertiesLoad", load, "charactersWrite", charactersWrite, "charactersRead",
                charactersRead, "lines", lines, "folderValues", values, "json", json, "realmFolder", realmFolder, "label",
                label, "clean", clean, "shaped", shaped, "seen", seen, "release", releaseCases(), "versions", versions);
    }

    private static <T> List<T> prepend(T first, List<T> rest) {
        List<T> out = new ArrayList<>();
        out.add(first);
        out.addAll(rest);
        return out;
    }

    private static void deleteAll(Path p) throws IOException {
        if (!Files.exists(p)) {
            return;
        }
        try (Stream<Path> s = Files.walk(p)) {
            for (Path x : s.sorted(Comparator.reverseOrder()).toList()) {
                Files.delete(x);
            }
        }
    }

    // ---- release ----

    private static final class FixedSeed extends SecureRandom {
        private final byte[] seed;

        FixedSeed(int n) {
            seed = new byte[32];
            new Random(n).nextBytes(seed);
        }

        @Override
        public void nextBytes(byte[] bytes) {
            System.arraycopy(seed, 0, bytes, 0, Math.min(seed.length, bytes.length));
        }
    }

    private static KeyPair key(int n) throws Exception {
        KeyPairGenerator g = KeyPairGenerator.getInstance("Ed25519");
        g.initialize(NamedParameterSpec.ED25519, new FixedSeed(n));
        return g.generateKeyPair();
    }

    private static String sign(KeyPair k, byte[] m) throws Exception {
        Signature s = Signature.getInstance("Ed25519");
        s.initSign(k.getPrivate());
        s.update(m);
        return ReleaseTool.signatureFile(Release.raw(k.getPublic()), s.sign());
    }

    private static String sha(byte[] b) throws Exception {
        return HEX.formatHex(MessageDigest.getInstance("SHA-256").digest(b));
    }

    private static Object releaseCases() throws Exception {
        KeyPair k1 = key(1);
        KeyPair k2 = key(2);
        String b1 = Base64.getEncoder().encodeToString(Release.raw(k1.getPublic()));
        String b2 = Base64.getEncoder().encodeToString(Release.raw(k2.getPublic()));
        String s = "0".repeat(63) + "1";
        String good = "{\"format\":1,\"serial\":3,\"tag\":\"v0.3.1\",\n \"launcher\":{\"version\":\"0.3.1\",\"os\":\"any\",\"arch\":\"any\","
                + "\"asset\":\"fastrsc-launcher.jar\",\"sha256\":\"" + s + "\",\"size\":77538,\"runtime\":\"jdk-27\"},"
                + "\"runtimes\":[{\"id\":\"jdk-27\",\"os\":\"linux\",\"arch\":\"x64\",\"asset\":\"runtime-linux-x64.zip\",\"sha256\":\""
                + s + "\",\"size\":5,\"java\":\"bin/java\"}],"
                + "\"clients\":[{\"id\":\"idlersc\",\"name\":\"IdleRSC\",\"version\":\"v0.3.1\",\"runtime\":\"jdk-27\",\"main\":\"IdleRSC.jar\","
                + "\"realms\":[],\"folder\":\"IdleRSC\",\"accounts\":\"idlersc\",\"artifacts\":[{\"asset\":\"client-idlersc.zip\",\"sha256\":\""
                + s + "\",\"size\":9}]},{\"id\":\"java\",\"name\":\"Java client\",\"version\":\"v0.3.1\",\"runtime\":\"jdk-27\","
                + "\"main\":\"Open_RSC_Client.jar\",\"realms\":[\"kimchi\"],\"artifacts\":[]},{\"id\":\"plutonium\",\"name\":\"Plutonium\","
                + "\"version\":\"v0.3.1\",\"main\":\"plutonium\",\"realms\":[],\"folder\":\"Plutonium\",\"accounts\":\"plutonium\","
                + "\"byHand\":true,\"artifacts\":[]}]}";
        record C(String manifest, KeyPair signer, List<String> trusted, long seenSerial, String seenSha, String mangle) {}
        List<C> cs = new ArrayList<>();
        cs.add(new C(good, k1, List.of(b1), 0, "", null));
        cs.add(new C(good, k1, List.of(b2, b1), 3, sha(good.getBytes(StandardCharsets.UTF_8)), null));
        cs.add(new C(good, k1, List.of(b1), 4, "", null));
        cs.add(new C(good, k1, List.of(b1), 3, "b".repeat(64), null));
        cs.add(new C(good, k2, List.of(b1), 0, "", null));
        cs.add(new C(good, k1, List.of(), 0, "", null));
        cs.add(new C(good, k1, List.of(b1), 0, "", "tamper"));
        cs.add(new C(good, k1, List.of(b1), 0, "", "twolines"));
        cs.add(new C(good, k1, List.of(b1), 0, "", "badbase64"));
        cs.add(new C(good, k1, List.of(b1), 0, "", "head"));
        cs.add(new C(good, k1, List.of(b1), 0, "", "crlf"));
        cs.add(new C("{\"format\":1,", k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replace("\"tag\":\"v0.3.1\"", "\"tag\":\"../x\""), k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replaceFirst(s, "XYZ"), k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replace("client-idlersc.zip", "a/b.zip"), k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replace("\"version\":\"0.3.1\"", "\"version\":\"0.x\""), k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replace("\"format\":1", "\"format\":2"), k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replace("\"serial\":3,", "\"serial\":3,\"extra\":{\"x\":[1,2]},\"natives\":[],"), k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replace("\"java\":\"bin/java\"", "\"java\":\"../java\""), k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replace("\"id\":\"idlersc\"", "\"id\":\"Idle RSC\""), k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replace("\"main\":\"plutonium\",", "\"main\":\"plutonium\",\"workdir\":\"elsewhere\","), k1, List.of(b1), 0, "", null));
        cs.add(new C(good.replace(",\n \"launcher\":{\"version\":\"0.3.1\",\"os\":\"any\",\"arch\":\"any\",\"asset\":\"fastrsc-launcher.jar\",\"sha256\":\""
                + s + "\",\"size\":77538,\"runtime\":\"jdk-27\"}", ",\"launcher\":null"), k1, List.of(b1), 0, "", null));
        cs.add(new C("[1,2]", k1, List.of(b1), 0, "", null));
        List<Object> out = new ArrayList<>();
        for (C c : cs) {
            byte[] m = c.manifest().getBytes(StandardCharsets.UTF_8);
            String sig = sign(c.signer(), m);
            if (c.mangle() != null) {
                String[] l = sig.split("\n");
                switch (c.mangle()) {
                    case "tamper" -> m = c.manifest().replace("77538", "77539").getBytes(StandardCharsets.UTF_8);
                    case "twolines" -> sig = l[0] + "\n" + l[1] + "\n";
                    case "badbase64" -> sig = l[0] + "\n" + l[1] + "\n!!notbase64!!\n";
                    case "head" -> sig = "fastrsc-release 2\n" + l[1] + "\n" + l[2] + "\n";
                    default -> sig = "  " + l[0] + "\r\n" + l[1] + "  \r\n " + l[2] + "\r\n\r\n";
                }
            }
            List<byte[]> trusted = new ArrayList<>();
            for (String t : c.trusted()) {
                trusted.add(Base64.getDecoder().decode(t));
            }
            Object result;
            try {
                Release r = Release.verify(m, sig, trusted, new Release.Seen(c.seenSerial(), c.seenSha()));
                List<Object> clients = new ArrayList<>();
                for (Release.Client cl : r.clients()) {
                    clients.add(map("id", cl.id(), "name", cl.name(), "version", cl.version(), "folder", cl.folder(), "accounts",
                            cl.accounts()));
                }
                Release.Launcher l = r.launcher();
                result = map("format", (long) r.format(), "serial", r.serial(), "tag", r.tag(), "launcher", l == null ? null
                        : map("version", l.version(), "os", l.artifact().os(), "arch", l.artifact().arch(), "asset",
                                l.artifact().asset(), "sha256", l.artifact().sha256(), "size", l.artifact().size(), "runtime", l.runtime()),
                        "clients", clients);
            } catch (Release.Refused e) {
                result = map("refused", e.getMessage());
            }
            out.add(map("manifest", new String(m, StandardCharsets.UTF_8), "sig", sig, "trusted", new ArrayList<Object>(c.trusted()),
                    "seen", map("serial", c.seenSerial(), "sha256", c.seenSha()), "result", result));
        }
        return out;
    }

    // ---- http ----

    private static final String TOKEN = "abcdefghij0123456789";
    private static final String SITE_REALMS = "{\"realms\":[{\"realm\":\"kimchi\",\"label\":\"Kimchi\",\"authenticClients\":false},"
            + "{\"realm\":\"radium\",\"label\":\"Radium\",\"authenticClients\":true}]}";
    private static final String SITE_WORLDS = "[{\"world\":1,\"realm\":\"kimchi\",\"name\":\"1\",\"live\":true,\"players\":12,\"full\":false},"
            + "{\"world\":2,\"realm\":\"kimchi\",\"name\":\"2\",\"live\":true,\"players\":40,\"full\":true},"
            + "{\"world\":3,\"realm\":\"kimchi\",\"name\":\"3\",\"live\":false,\"players\":null,\"full\":false},"
            + "{\"world\":4,\"realm\":\"kimchi\",\"name\":\"4\",\"live\":true,\"players\":5,\"full\":false},"
            + "{\"world\":5,\"realm\":\"kimchi\",\"name\":\"5\",\"live\":true,\"players\":12,\"full\":false},"
            + "{\"world\":11,\"realm\":\"radium\",\"name\":\"11\",\"live\":true,\"players\":3,\"full\":false},"
            + "{\"world\":12,\"realm\":\"radium\",\"name\":\"12\",\"live\":true,\"players\":30,\"full\":true},"
            + "{\"world\":13,\"realm\":\"radium\",\"name\":\"13\",\"live\":false,\"players\":null,\"full\":false}]";
    private static final String SITE_ME = "{\"user\":{\"label\":\"wren\",\"name\":\"Wren\"},\"session\":{\"id\":1,\"kind\":\"launcher\",\"label\":\"pc\"},"
            + "\"characters\":[{\"id\":1,\"account\":\"Wren\",\"realm\":\"kimchi\",\"combatLevel\":3,\"totalLevel\":32,\"online\":1},"
            + "{\"id\":2,\"account\":\"Wren\",\"realm\":\"radium\",\"combatLevel\":3,\"totalLevel\":32,\"online\":null},"
            + "{\"id\":3,\"account\":\"Robin\",\"realm\":\"kimchi\",\"combatLevel\":3,\"totalLevel\":32,\"online\":null},"
            + "{\"id\":4,\"account\":\"Mr Big\",\"realm\":\"kimchi\",\"combatLevel\":9,\"totalLevel\":40,\"online\":null},"
            + "{\"id\":5,\"account\":\"Bob\",\"realm\":\"radium\",\"combatLevel\":3,\"totalLevel\":32,\"online\":12},"
            + "{\"id\":6,\"account\":\"bob\",\"realm\":\"radium\",\"combatLevel\":3,\"totalLevel\":32,\"online\":null}],"
            + "\"worlds\":[{\"world\":1,\"realm\":\"kimchi\",\"players\":12,\"full\":false,\"link\":\"wss://s.example/ws/k\"},"
            + "{\"world\":2,\"realm\":\"kimchi\",\"players\":40,\"full\":true,\"link\":\"wss://s.example/ws/k\"},"
            + "{\"world\":3,\"realm\":\"kimchi\",\"players\":null,\"full\":false,\"link\":\"wss://s.example/ws/k2\"},"
            + "{\"world\":5,\"realm\":\"kimchi\",\"players\":12,\"full\":false,\"link\":\"wss://s.example/ws/k2\"},"
            + "{\"world\":11,\"realm\":\"radium\",\"players\":3,\"full\":false,\"link\":\"wss://s.example/ws/r\"},"
            + "{\"world\":12,\"realm\":\"radium\",\"players\":30,\"full\":true,\"link\":\"wss://s.example/ws/r\"},"
            + "{\"world\":13,\"realm\":\"radium\",\"players\":null,\"full\":false,\"link\":\"wss://s.example/ws/r\"}]}";

    private static Directory directory() throws Exception {
        HttpServer s = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        Map<String, String> routes = Map.of("/api/site", SITE_REALMS, "/api/worlds", SITE_WORLDS, "/api/launcher/me", SITE_ME);
        s.createContext("/", e -> {
            byte[] b = routes.get(e.getRequestURI().getPath()).getBytes(StandardCharsets.UTF_8);
            e.getResponseHeaders().set("Content-Type", "application/json");
            e.sendResponseHeaders(200, b.length);
            e.getResponseBody().write(b);
            e.close();
        });
        s.start();
        try {
            SiteApi api = new SiteApi(URI.create("http://127.0.0.1:" + s.getAddress().getPort()), URI.create("http://127.0.0.1/"));
            return new Directory(api.realms(), api.worlds(), api.me(TOKEN));
        } finally {
            s.stop(0);
        }
    }

    private static Map<String, Object> filesUnder(Path folders) throws IOException {
        Map<String, Object> out = new TreeMap<>();
        if (Files.isDirectory(folders)) {
            try (Stream<Path> s = Files.walk(folders)) {
                for (Path p : s.filter(Files::isRegularFile).toList()) {
                    out.put(folders.relativize(p).toString().replace('\\', '/'), Files.readString(p));
                }
            }
        }
        return new LinkedHashMap<>(out);
    }

    private static void reset(Path folders, Map<String, String> files) throws IOException {
        deleteAll(folders);
        Files.createDirectories(folders);
        for (Map.Entry<String, String> e : files.entrySet()) {
            Path f = folders.resolve(e.getKey());
            Files.createDirectories(f.getParent());
            Files.writeString(f, e.getValue());
        }
    }

    private static String req(String method, String target, String host, String auth, String extra, String body) {
        StringBuilder b = new StringBuilder(method).append(' ').append(target).append(" HTTP/1.1\r\n");
        if (host != null) {
            b.append("Host: ").append(host).append("\r\n");
        }
        if (auth != null) {
            b.append(auth).append("\r\n");
        }
        if (extra != null) {
            b.append(extra);
        }
        if (body != null) {
            b.append("Content-Type: application/json\r\nContent-Length: ").append(body.getBytes(StandardCharsets.UTF_8).length)
                    .append("\r\n\r\n").append(body);
        } else {
            b.append("\r\n");
        }
        return b.toString();
    }

    private Object httpSet() throws Exception {
        Directory d = directory();
        Path folders = dir.resolve("http/FastRSC");
        Characters chars = new Characters(folders);
        HttpApi.Backend backend = new HttpApi.Backend() {
            @Override
            public boolean tokenMatches(String offered) {
                return MachineToken.equal(TOKEN, offered);
            }

            @Override
            public Directory directory() {
                return d;
            }

            @Override
            public Characters characters() {
                return chars;
            }
        };
        Map<String, String> files = new LinkedHashMap<>();
        files.put("Kimchi/characters/Wren.properties", "world=2\n");
        files.put("Kimchi/characters/robin.properties", "# robin\nworld=default\n");
        files.put("Kimchi/characters/Mr Big.properties", "world=nine\n");
        files.put("Radium/characters/Wren.properties", "world=12\n");
        Map<String, String> none = Map.of();
        String h = "127.0.0.1:43595";
        String a = "Authorization: Bearer " + TOKEN;
        String up = "Connection: Upgrade\r\nUpgrade: fastrsc-game\r\n";
        record Q(String realm, int port, Map<String, String> files, String request) {}
        List<Q> qs = new ArrayList<>();
        java.util.function.Consumer<String> k = q -> qs.add(new Q("kimchi", 43595, files, q));
        java.util.function.Consumer<String> rd = q -> qs.add(new Q("radium", 43594, files, q));
        k.accept(req("GET", "/worlds", h, a, null, null));
        rd.accept(req("GET", "/worlds", "127.0.0.1:43594", a, null, null));
        for (String c : List.of("Wren", "wren", "robin", "Mr%20Big", "Mr+Big", "Mr Big", "Bob", "nobody", "", "a&b", "a=b", "%zz", "%E2%9C%93")) {
            k.accept(req("GET", "/worlds?character=" + c, h, a, null, null));
        }
        rd.accept(req("GET", "/worlds?character=bob", "127.0.0.1:43594", a, null, null));
        k.accept(req("GET", "/characters", h, a, null, null));
        rd.accept(req("GET", "/characters", "localhost:43594", a, null, null));
        qs.add(new Q("kimchi", 43595, none, req("GET", "/characters", h, a, null, null)));
        k.accept(req("POST", "/characters", h, a, null, null));
        for (String[] nb : new String[][] {{"Wren", "{\"world\":5}"}, {"wren", "{\"world\":\"default\"}"}, {"Mr%20Big", "{\"world\":1}"},
            {"Mr+Big", "{\"world\":1}"}, {"Robin", "{\"world\":11}"}, {"Robin", "{\"world\":4}"}, {"Robin", "{\"world\":\"DEFAULT\"}"},
            {"Robin", "{\"world\":\"3\"}"}, {"Robin", "{world:3}"}, {"Robin", "[]"}, {"Nobody", "{\"world\":1}"}, {"Bob", "{\"world\":1}"},
            {"a/b", "{\"world\":1}"}, {"", "{\"world\":1}"}, {"Robin", "{\"world\":1.0}"}, {"Robin", "{\"world\":2}"},
            {"%zz", "{\"world\":2}"}}) {
            k.accept(req("POST", "/characters/" + nb[0] + "/world", h, a, null, nb[1]));
        }
        k.accept(req("GET", "/characters/Wren/world", h, a, null, null));
        k.accept(req("POST", "/characters/Wren/world", h, a, null, null));
        rd.accept(req("POST", "/characters/Bob/world", "127.0.0.1:43594", a, null, "{\"world\":13}"));
        for (String body : List.of("{\"world\":1}", "{\"world\":\"default\"}", "{\"world\":2}", "{\"world\":3}", "{\"world\":4}",
                "{\"world\":11}", "{\"world\":\"x\"}", "{}", "nope")) {
            k.accept(req("POST", "/play", h, a, up, body));
        }
        k.accept(req("POST", "/play", h, a, null, "{\"world\":1}"));
        k.accept(req("POST", "/play", h, a, "Connection: keep-alive, Upgrade\r\nUpgrade: FASTRSC-GAME\r\n", "{\"world\":1}"));
        k.accept(req("POST", "/play", h, a, "Connection: Upgrade\r\nUpgrade: websocket\r\n", "{\"world\":1}"));
        k.accept(req("GET", "/play", h, a, up, null));
        k.accept(req("POST", "/play", h, a, up + "Origin: http://evil.example\r\n", "{\"world\":1}"));
        k.accept(req("GET", "/worlds", h, "X-Api-Key: " + TOKEN, null, null));
        k.accept(req("GET", "/worlds", h, "X-Api-Key:   " + TOKEN + "  ", null, null));
        k.accept(req("GET", "/worlds", h, "authorization: bearer " + TOKEN, null, null));
        k.accept(req("GET", "/worlds", h, "Authorization: Bearer wrongwrongwrongwrong", null, null));
        k.accept(req("GET", "/worlds", h, "Authorization: Basic " + TOKEN, null, null));
        k.accept(req("GET", "/worlds", h, null, null, null));
        k.accept(req("GET", "/worlds", h, a, "Origin: null\r\n", null));
        for (String host : List.of("localhost:43595", "LOCALHOST:1", "[::1]:43595", "127.0.0.1", "127.0.0.1:0", "127.0.0.1:123456",
                "127.0.0.1:65535", "evil.example:43595", "127.0.0.2:43595", "[::1]", "localhost:099")) {
            k.accept(req("GET", "/worlds", host, a, null, null));
        }
        k.accept(req("GET", "/worlds", null, a, null, null));
        k.accept(req("OPTIONS", "/worlds", h, a, null, null));
        k.accept(req("OPTIONS", "/worlds", h, null, "Origin: http://x\r\nAccess-Control-Request-Method: POST\r\n", null));
        k.accept(req("DELETE", "/worlds", h, a, null, null));
        k.accept(req("GET", "/nothing", h, a, null, null));
        k.accept(req("GET", "/worlds?x=1", h, a, null, null));
        k.accept(req("GET", "/worlds#frag", h, a, null, null));
        k.accept(req("GET", "/worlds", h, a, "X-Big: " + "x".repeat(17000) + "\r\n", null));
        k.accept(req("POST", "/characters/Wren/world", h, a, "Content-Length: 5000\r\n\r\n", null).replace("\r\n\r\n\r\n", "\r\n\r\n"));
        for (String type : List.of("text/plain", "application/json; charset=utf-8", "Application/JSON;Charset=UTF-8",
                "application/json;charset=latin1", "application/jsonx")) {
            k.accept("POST /characters/Wren/world HTTP/1.1\r\nHost: " + h + "\r\n" + a + "\r\nContent-Type: " + type
                    + "\r\nContent-Length: 11\r\n\r\n{\"world\":5}");
        }
        k.accept("POST /characters/Wren/world HTTP/1.1\r\nHost: " + h + "\r\n" + a + "\r\nContent-Length: 11\r\n\r\n{\"world\":5}");
        k.accept("POST /characters/Wren/world HTTP/1.1\r\nHost: " + h + "\r\n" + a
                + "\r\nTransfer-Encoding: chunked\r\nContent-Type: application/json\r\n\r\n5\r\nhello\r\n0\r\n\r\n");
        k.accept("POST /characters/Wren/world HTTP/1.1\r\nHost: " + h + "\r\n" + a + "\r\nContent-Length: x\r\n\r\n");
        k.accept("POST /characters/Wren/world HTTP/1.1\r\nHost: " + h + "\r\n" + a + "\r\nContent-Length: -1\r\n\r\n");
        k.accept("POST /characters/Wren/world HTTP/1.1\r\nHost: " + h + "\r\n" + a
                + "\r\nContent-Type: application/json\r\nContent-Length: 20\r\n\r\n{\"world\":5}");
        k.accept("GET /worlds HTTP/1.1\r\nHost: " + h + "\r\nHost: " + h + "\r\n" + a + "\r\n\r\n");
        k.accept("GET /worlds HTTP/1.1\r\nhost: " + h + "\r\n" + a + "\r\nX-Api-Key: " + TOKEN + "\r\n\r\n");
        k.accept("GET /worlds HTTP/1.0\r\nHost: " + h + "\r\n" + a + "\r\n\r\n");
        k.accept("GET /worlds HTTP/2\r\nHost: " + h + "\r\n" + a + "\r\n\r\n");
        k.accept("GET  /worlds HTTP/1.1\r\nHost: " + h + "\r\n" + a + "\r\n\r\n");
        k.accept("GET /worlds HTTP/1.1\r\nHost: " + h + "\r\nnocolon\r\n: empty\r\n" + a + "\r\n\r\n");
        k.accept("GET /worlds HTTP/1.1\nHost: " + h + "\n" + a + "\n\n");
        k.accept("GET /worlds HTTP/1.1\r\nHost: " + h + "\r\n" + a + "\r\n");
        k.accept("HELLO");
        k.accept("");
        k.accept("GET /worlds HTTP/1.1\r\n   Host  :   " + h + "   \r\n" + a + "\r\n\r\n");

        List<Object> cases = new ArrayList<>();
        for (Q q : qs) {
            reset(folders, q.files());
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            HttpApi.Response resp = new HttpApi(backend, q.realm(), q.port())
                    .serve(new ByteArrayInputStream(q.request().getBytes(StandardCharsets.ISO_8859_1)), out);
            cases.add(map("realm", q.realm(), "port", (long) q.port(), "files", new LinkedHashMap<String, Object>(q.files()),
                    "request", q.request(), "response", out.toString(StandardCharsets.ISO_8859_1), "world", resp.world(),
                    "after", filesUnder(folders)));
        }

        List<Object> worldCommand = new ArrayList<>();
        record W(String line, String character, String realm, int on, String next) {}
        List<W> ws = new ArrayList<>();
        for (String line : List.of("world", "world 2", "world 5", "world default", "world DEFAULT", "world 9", "world two",
                "world 1 2", "world  3 ", "WORLD 1", "world 11", "world 0001", "world 1234567890")) {
            ws.add(new W(line, "Wren", "kimchi", 1, "default"));
            ws.add(new W(line, "Robin", "kimchi", 2, "4"));
        }
        ws.add(new W("world", "Wren", "radium", 11, "12"));
        ws.add(new W("world", "Bob", "radium", 11, "default"));
        ws.add(new W("world 12", "Bob", "radium", 11, "default"));
        ws.add(new W("world 3", "Bad/Name", "kimchi", 1, "default"));
        for (W w : ws) {
            reset(folders, files);
            Object messages;
            Object written;
            try {
                WorldCommand.Answer ans = WorldCommand.answer(w.line(), w.character(), w.realm(), w.on(), w.next(), d, chars);
                messages = new ArrayList<Object>(ans.messages());
                written = ans.written();
            } catch (IOException | IllegalArgumentException e) {
                messages = List.of(GameSession.NOT_SET);
                written = null;
            }
            worldCommand.add(map("line", w.line(), "character", w.character(), "realm", w.realm(), "on", (long) w.on(), "next",
                    w.next(), "messages", messages, "written", written, "after", filesUnder(folders)));
        }
        Object site = map("realms", Json.parse(SITE_REALMS), "worlds", Json.parse(SITE_WORLDS), "me", Json.parse(SITE_ME));
        assertEquals(TOKEN.length(), 20);
        return map("site", site, "token", TOKEN, "cases", cases, "worldCommand", worldCommand);
    }
}
