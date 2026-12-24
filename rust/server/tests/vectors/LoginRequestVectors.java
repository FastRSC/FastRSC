import fastrsc.server.login.AdminOnlyNames;
import fastrsc.server.login.AuthenticRegisterRequest;
import fastrsc.server.login.LoginRequest;
import fastrsc.server.login.Logins;
import fastrsc.server.login.RegisterRequest;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SessionTokens;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.Connection;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.LoginHistory;
import fastrsc.server.player.Look;
import fastrsc.server.player.Xp;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.ItemDef;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.PrintStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.security.KeyFactory;
import java.security.SecureRandom;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.RSAPrivateKeySpec;
import java.security.spec.RSAPublicKeySpec;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import java.util.function.UnaryOperator;

/**
 * Writes the vectors tests/login_requests.rs holds the Rust login package's leaf types to, from the Java server's own
 * classes. Each line is an area, its inputs, {@code =>} and what the Java gave; the Rust reads the inputs back and makes
 * the line again. A text is its UTF-16 units in hex, {@code -} when empty and {@code ~} for null; bytes are hex,
 * {@code -} when empty.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/LoginRequestVectors.java >
 * rust/server/tests/vectors/login_requests.txt}; {@code world <data root>} writes the lines that read a realm's
 * definitions, {@code rust/server/tests/vectors/login_requests-world.txt}.
 */
public final class LoginRequestVectors {
    static PrintStream out;
    static final HexFormat HEX = HexFormat.of();
    static final Random R = new Random(20260112L);
    static BigInteger n;
    static BigInteger e = BigInteger.valueOf(65537);
    static RsaKeys keys;
    static UnaryOperator<byte[]> decrypt;

    static String u(String s) {
        if (s == null) {
            return "~";
        }
        if (s.isEmpty()) {
            return "-";
        }
        StringBuilder b = new StringBuilder();
        for (char c : s.toCharArray()) {
            b.append(String.format("%04x", (int) c));
        }
        return b.toString();
    }

    static String hex(byte[] b) {
        return b.length == 0 ? "-" : HEX.formatHex(b);
    }

    static byte[] encrypt(byte[] plain) {
        return new BigInteger(plain).modPow(e, n).toByteArray();
    }

    static byte[] bytes(int len) {
        byte[] b = new byte[len];
        R.nextBytes(b);
        return b;
    }

    static final String[] NAMES = {"alice", "  Bob Smith ", "a,b c", "", "Zezima 99", "x\ty", "admin=1", "a  b", ", ,a", "shar",
        "abcdefghijklmnopqrstuvwxyz", "MiXeD_cAsE-9", " ", "a, b,  c", "1", "\u000b\fa\r"};

    /** A name of the pool, or bytes of any value but a newline. */
    static byte[] nameBytes() {
        if (R.nextInt(3) > 0) {
            return NAMES[R.nextInt(NAMES.length)].getBytes(StandardCharsets.ISO_8859_1);
        }
        byte[] b = bytes(R.nextInt(14));
        for (int i = 0; i < b.length; i++) {
            if (b[i] == 10 || R.nextInt(3) == 0) {
                b[i] = (byte) (' ' + R.nextInt(95));
            }
        }
        return b;
    }

    static final class Buf {
        final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        final DataOutputStream o = new DataOutputStream(bytes);

        Buf b(int v) throws Exception {
            o.writeByte(v);
            return this;
        }

        Buf s(int v) throws Exception {
            o.writeShort(v);
            return this;
        }

        Buf i(int v) throws Exception {
            o.writeInt(v);
            return this;
        }

        Buf l(long v) throws Exception {
            o.writeLong(v);
            return this;
        }

        Buf raw(byte[] v) throws Exception {
            o.write(v);
            return this;
        }

        Buf line(byte[] v) throws Exception {
            o.write(v);
            o.writeByte(10);
            return this;
        }

        byte[] done() {
            return bytes.toByteArray();
        }
    }

    // ---- LoginRequest

    static Object session(boolean webSocket) throws Exception {
        Connection c = (Connection) Proxy.newProxyInstance(Connection.class.getClassLoader(), new Class<?>[] {Connection.class},
                (proxy, method, args) -> switch (method.getName()) {
                    case "webSocket" -> webSocket;
                    case "ordinal" -> 7;
                    default -> throw new UnsupportedOperationException(method.getName());
                });
        Constructor<?> k = Class.forName("fastrsc.server.login.Session").getDeclaredConstructor(Connection.class);
        k.setAccessible(true);
        return k.newInstance(c);
    }

    static String profile(ClientProfile p) {
        return p == null ? "~"
                : p.family().name() + "/" + p.version() + "/" + p.webSocket() + "/" + p.maxItemId() + "/" + p.maxNpcId() + "/"
                        + p.maxSceneryId() + "/" + p.maxBoundaryId() + "/" + p.maxAnimationId() + "/" + p.maxSkinColor() + "/"
                        + p.androidClient();
    }

    static String ints(int[] a) {
        if (a == null) {
            return "~";
        }
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < a.length; i++) {
            b.append(i > 0 ? "," : "").append(a[i]);
        }
        return a.length == 0 ? "-" : b.toString();
    }

    static String limits(LoginRequest.ClientLimits l) {
        return l == null ? "~"
                : l.maxAnimationId() + "," + l.maxItemId() + "," + l.maxNpcId() + "," + l.maxSceneryId() + "," + l.maxPrayerId() + ","
                        + l.maxSpellId() + "," + l.maxSkillId() + "," + l.maxRoofId() + "," + l.maxTextureId() + "," + l.maxTileId()
                        + "," + l.maxBoundaryId() + "," + l.maxTeleBubbleId() + "," + l.maxProjectileSprite() + ","
                        + l.maxSkinColor() + "," + l.maxHairColor() + "," + l.maxClothingColor() + "," + l.maxQuestId() + ","
                        + l.numberOfSounds() + "," + l.supportsModSprites() + "," + l.maxDialogueOptions() + ","
                        + l.maxBankItems() + "," + u(l.mapHash()) + "," + l.androidClient();
    }

    static LoginRequest on(LoginRequest r, Object session) throws Exception {
        return LoginRequest.class.getDeclaredConstructors()[0].getParameterCount() == 11
                ? (LoginRequest) LoginRequest.class.getDeclaredConstructors()[0].newInstance(session, r.reconnecting(),
                        r.clientVersion(), r.username(), r.password(), r.arrival(), r.limits(), r.rev235(), r.isaacKeys(),
                        r.sessionId(), r.uid())
                : null;
    }

    static String request(LoginRequest r) throws Exception {
        if (r == null) {
            return "~";
        }
        return "rec=" + r.reconnecting() + " ver=" + r.clientVersion() + " user=" + u(r.username()) + " pass=" + u(r.password())
                + " arr=" + r.arrival() + " lim=" + limits(r.limits()) + " r235=" + (r.rev235() == null ? "~" : ints(r.rev235().nonces()))
                + " keys=" + ints(r.isaacKeys()) + " sid=" + r.sessionId() + " uid=" + (r.uid() == null ? "~" : r.uid()) + " key="
                + u(r.orderKey()) + " p0=" + profile(on(r, session(false)).profile()) + " p1=" + profile(on(r, session(true)).profile())
                + " as=" + profile(on(r, session(false)).profileAs(10111)) + " as235=" + profile(on(r, session(true)).profileAs(235));
    }

    static byte[] limitsBytes(int kind) throws Exception {
        Buf b = new Buf();
        if (kind == 0) {
            return b.done();
        }
        boolean small = R.nextBoolean();
        b.s(small ? R.nextInt(2000) : R.nextInt()).i(small ? R.nextInt(3000) : R.nextInt()).i(R.nextInt(2000)).i(R.nextInt())
                .s(R.nextInt()).s(R.nextInt()).b(R.nextInt()).s(R.nextInt()).s(R.nextInt()).s(R.nextInt()).i(R.nextInt(5000))
                .b(R.nextInt()).s(R.nextInt()).i(R.nextInt(40) - 10).i(R.nextInt()).i(R.nextInt()).s(R.nextInt()).i(R.nextInt())
                .b(R.nextInt()).b(R.nextInt()).i(R.nextInt());
        byte[] hash = nameBytes();
        switch (kind) {
            case 1 -> b.line(hash);
            case 2 -> b.line(hash).b(R.nextInt(3));
            case 3 -> b.line(hash).b(R.nextInt(256)).raw(bytes(R.nextInt(5)));
            case 4 -> b.raw(hash);
            default -> b.line(new byte[0]).b(1);
        }
        return b.done();
    }

    /** The password's RSA block as a custom client sends it: 20 characters, space padded, then what the client adds. */
    static byte[] passwordBlock(int kind) {
        byte[] plain = switch (kind) {
            case 0 -> Arrays.copyOf(String.format("%-20s", NAMES[R.nextInt(NAMES.length)].trim()).getBytes(StandardCharsets.ISO_8859_1), 20);
            case 1 -> String.format("%-20s", "pass word").concat("extra!").getBytes(StandardCharsets.ISO_8859_1);
            case 2 -> "short".getBytes(StandardCharsets.ISO_8859_1);
            case 3 -> {
                byte[] b = bytes(26);
                b[0] = 'q';
                yield b;
            }
            default -> "p\u00e9ss\u20ac \ud83d\ude00 w\u00f6rd  ".getBytes(StandardCharsets.UTF_8);
        };
        return encrypt(plain);
    }

    static byte[] loginPayload(int version, int encryption, int block, int details, int limitsKind) throws Exception {
        Buf b = new Buf();
        b.b(R.nextInt(4) == 0 ? R.nextInt(256) : R.nextInt(2)).i(version).line(nameBytes());
        if (version < 10010 || version == 10069) {
            b.line(nameBytes());
        } else {
            b.b(encryption);
            if (encryption == 0) {
                b.line(nameBytes());
            } else if (encryption == 1) {
                byte[] rsa = block == 5 ? new byte[0] : block == 6 ? bytes(1 + R.nextInt(40)) : passwordBlock(block);
                b.s(rsa.length).raw(rsa);
                switch (details) {
                    case 0 -> b.s(0);
                    case 1 -> b.s(9).raw(bytes(9));
                    default -> {
                        byte[] d = bytes(R.nextInt(40) + 1);
                        b.s(d.length).raw(d);
                    }
                }
            }
        }
        b.l(R.nextLong());
        b.raw(limitsBytes(limitsKind));
        return b.done();
    }

    static void loginLine(byte[] payload, long arrival) throws Exception {
        out.println("login " + arrival + " " + hex(payload) + " => " + request(LoginRequest.parse(null, payload, keys, arrival)));
    }

    static void logins() throws Exception {
        int[] versions = {0, -1, 235, 10009, 10010, 10069, 10111, 19999, 20000};
        long arrival = 0;
        List<byte[]> whole = new ArrayList<>();
        for (int version : versions) {
            for (int encryption : new int[] {0, 1, 2, 255}) {
                for (int limits = 0; limits <= 5; limits++) {
                    for (int block = 0; block <= (encryption == 1 ? 6 : 0); block++) {
                        byte[] p = loginPayload(version, encryption, block, block == 4 ? 0 : 1 + R.nextInt(2), limits);
                        whole.add(p);
                        loginLine(p, ++arrival);
                    }
                }
            }
        }
        // Each layout cut at every length: plain, an RSA block with every kind of limits, and a version with none.
        byte[][] cut = {loginPayload(10009, 0, 0, 1, 2), loginPayload(10111, 0, 0, 1, 1), loginPayload(10111, 1, 0, 1, 2),
            loginPayload(10111, 1, 4, 2, 4), loginPayload(10069, 1, 0, 1, 3), loginPayload(10111, 1, 1, 1, 0)};
        for (byte[] p : cut) {
            for (int len = 0; len <= p.length; len++) {
                loginLine(Arrays.copyOf(p, len), ++arrival);
            }
        }
        for (int i = 0; i < 400; i++) {
            byte[] p = whole.get(R.nextInt(whole.size())).clone();
            for (int k = R.nextInt(3) + 1; k > 0 && p.length > 0; k--) {
                p[R.nextInt(p.length)] = (byte) R.nextInt(256);
            }
            loginLine(p, ++arrival);
        }
        for (int i = 0; i < 200; i++) {
            loginLine(bytes(R.nextInt(120)), ++arrival);
        }
    }

    static int[] someInts(int count) {
        int[] a = new int[count];
        for (int i = 0; i < count; i++) {
            a[i] = R.nextInt(4) == 0 ? R.nextInt(3) - 1 : R.nextInt();
        }
        return a;
    }

    static final String[] TEXTS = {"alice", "", " Bob  Smith ", "a,b", "\u00e9l\u00e8ve", "\ud83d\ude00x", "\uffe9", "x\ty=1", "Zezima 99",
        "abc\uffffdef", "shar", "\ue000"};

    static String text() {
        return TEXTS[R.nextInt(TEXTS.length)];
    }

    static void constructors() throws Exception {
        int[] versions = {235, 234, 233, 232, 204, 203, 202, 201, 200, 199, 198, 197, 196, 178, 177, 140, 136, 135, 115, 93, 92, 74, 69, 61,
            40, 39, 38, 26, 14, 0, -5, 10111, 10000, 20000};
        for (int version : versions) {
            boolean relogin = R.nextBoolean();
            long arrival = R.nextInt(1000);
            String user = text();
            String pass = text();
            int[] k = someInts(4);
            int[] nonces = someInts(12);
            out.println("of235 " + relogin + " " + version + " " + u(user) + " " + u(pass) + " " + ints(k) + " " + ints(nonces) + " "
                    + arrival + " => " + request(LoginRequest.of235(null, relogin,
                            new fastrsc.server.protocol.rev235.LoginBlock(version, k, pass, nonces, user), arrival)));
            out.println("ofLegacy " + relogin + " " + version + " " + u(user) + " " + u(pass) + " " + ints(k) + " " + arrival + " => "
                    + request(LoginRequest.ofLegacy(null, relogin, new fastrsc.server.protocol.rev203.LoginBlock(version, k, user, pass),
                            arrival)));
            int sid = R.nextInt();
            boolean errored = R.nextBoolean();
            out.println("of177 " + relogin + " " + version + " " + u(user) + " " + u(pass) + " " + sid + " " + errored + " " + arrival
                    + " => " + request(LoginRequest.of177(null, relogin,
                            new fastrsc.server.protocol.rev177.LoginBlock(version, user, pass, sid, errored), arrival)));
            out.println("ofRetro " + relogin + " " + version + " " + u(user) + " " + u(pass) + " " + arrival + " => "
                    + request(LoginRequest.ofRetro(null, relogin, version, user, pass, arrival)));
        }
    }

    // ---- RegisterRequest

    static void registerLine(byte[] payload, long arrival) {
        RegisterRequest r = RegisterRequest.parse(null, payload, arrival);
        out.println("register " + arrival + " " + hex(payload) + " => " + u(r.username()) + " " + u(r.password()) + " " + u(r.email())
                + " " + r.arrival() + " " + u(r.orderKey()));
    }

    static void registers() throws Exception {
        long arrival = 0;
        byte[] last = null;
        for (int i = 0; i < 300; i++) {
            Buf b = new Buf();
            b.line(nameBytes()).line(nameBytes());
            if (R.nextInt(4) > 0) {
                b.raw(nameBytes());
                if (R.nextBoolean()) {
                    b.b(10).raw(bytes(R.nextInt(6)));
                }
            }
            last = b.done();
            registerLine(last, ++arrival);
        }
        byte[] p = new Buf().line(" A,b  c\u00e9_d ".getBytes(StandardCharsets.ISO_8859_1)).line(" pass word ".getBytes(StandardCharsets.ISO_8859_1))
                .line("me@example.org".getBytes(StandardCharsets.ISO_8859_1)).done();
        for (int len = 0; len <= p.length; len++) {
            registerLine(Arrays.copyOf(p, len), ++arrival);
        }
        for (int i = 0; i < 200; i++) {
            registerLine(bytes(R.nextInt(60)), ++arrival);
        }
    }

    static String rot13(String s) {
        StringBuilder b = new StringBuilder();
        for (char c : s.toCharArray()) {
            b.append(c >= 'a' && c <= 'z' ? (char) ('a' + (c - 'a' + 13) % 26) : c);
        }
        return b.toString();
    }

    static String[] words(String field) throws Exception {
        Field f = RegisterRequest.class.getDeclaredField(field);
        f.setAccessible(true);
        return (String[]) f.get(null);
    }

    static void disallowedLine(String name) {
        for (int flags = 0; flags < 4; flags++) {
            boolean mod = (flags & 1) != 0;
            boolean global = (flags & 2) != 0;
            out.println("disallowed " + u(name) + " " + mod + " " + global + " => " + RegisterRequest.disallowed(name, mod, global));
        }
    }

    static void disallowed() throws Exception {
        List<String> stems = new ArrayList<>(List.of(words("STAFF")));
        String[] bad = words("DISALLOWED");
        for (int i = 0; i < bad.length; i += 9) {
            stems.add(rot13(bad[i]));
        }
        for (String w : stems) {
            String upper = w.toUpperCase();
            String leet = w.replace('i', '1').replace('o', '0');
            for (String name : new String[] {w, upper, leet, "x" + w, w + "x", "a " + w + " b", "a_" + w, w + "-b", "a " + w, w + " ", " " + w,
                "a-" + w + "_b", "a" + w + " b", "a " + w + "b", "\u00e9" + w, "\ud83d\ude00" + w + " b", "\ud83d\ude00 " + w + "\u00e9",
                w + " " + w, "x" + w + " " + w + " y", "_" + leet + "_", w.substring(0, w.length() - 1)}) {
                disallowedLine(name);
            }
        }
        for (String name : new String[] {"global", "Global", "GLOBAL ", "gl0bal", "globa1", "invalid_name", "invalid name", "Invalid_Name",
            "1nval1d name", "", " ", "alice", "Zezima 99", "\u0130nvalid name", "m\u00f6d", "\u212aing", "admin1strat0r", "the owner",
            "owner-of_all", "JAVA_", "_java", "j a v a"}) {
            disallowedLine(name);
        }
    }

    // ---- AuthenticRegisterRequest, AuthenticRecovery

    /** One RSA block of seven characters held to a session id, {@code len} bytes of it. */
    static byte[] block(int sessionId, byte[] seven, int len) throws Exception {
        Buf b = new Buf();
        b.i(R.nextInt() & 0x7fffffff | 0x01000000).i(sessionId).raw(seven);
        byte[] plain = Arrays.copyOf(b.done(), len);
        return encrypt(plain);
    }

    static byte[] seven(String chars) {
        return Arrays.copyOf(String.format("%-7s", chars).getBytes(StandardCharsets.UTF_8), 7);
    }

    static void authRegisterLine(byte[] payload, int length, int sid, long arrival) {
        String result;
        try {
            AuthenticRegisterRequest.Read r = AuthenticRegisterRequest.parse(null, payload, length, decrypt, sid, arrival);
            result = r == null ? "~"
                    : u(r.request().username()) + " " + u(r.request().password()) + " " + r.request().version() + " "
                            + r.request().arrival() + " " + hex(r.before()) + " " + r.blocks() + " " + r.errored() + " "
                            + u(r.request().orderKey());
        } catch (RuntimeException ex) {
            result = "throws";
        }
        out.println("authreg " + length + " " + sid + " " + arrival + " " + hex(payload) + " => " + result);
    }

    static long hash() {
        return switch (R.nextInt(5)) {
            case 0 -> R.nextLong();
            case 1 -> -1;
            case 2 -> 0;
            default -> Logins.usernameToHash(NAMES[R.nextInt(NAMES.length)]);
        };
    }

    static byte[] authRegister(int version, int sid, int fault) throws Exception {
        Buf b = new Buf();
        b.s(version).l(hash());
        if (version <= 177 && version > 135) {
            b.s(R.nextInt());
        }
        String[] parts = {"secret ", "p\u00e4ss w", "ord  "};
        for (int i = 0; i < 3; i++) {
            int id = fault == 1 && i == 1 ? sid + 1 : sid;
            int len = fault == 2 && i == 2 ? 14 : fault == 3 && i == 0 ? 16 : fault == 4 && i == 1 ? 3 : fault == 5 && i == 0 ? 6 : 15;
            byte[] rsa = fault == 6 && i == 2 ? new byte[0] : fault == 7 && i == 1 ? bytes(1 + R.nextInt(33)) : block(id, seven(parts[i]), len);
            b.b(rsa.length).raw(rsa);
        }
        b.i(R.nextInt());
        return b.done();
    }

    static void authRegisters() throws Exception {
        long arrival = 0;
        for (int i = 0; i < 40; i++) {
            Buf b = new Buf();
            byte[] pw = Arrays.copyOf(String.format("%-20s", NAMES[R.nextInt(NAMES.length)]).getBytes(StandardCharsets.ISO_8859_1), 20);
            if (R.nextInt(4) == 0) {
                pw = bytes(20);
            }
            boolean eighty = i % 2 == 0;
            b.l(hash()).raw(pw);
            if (eighty) {
                b.raw(bytes(40)).i(1).i(2);
            }
            b.i(3);
            byte[] p = b.done();
            authRegisterLine(p, p.length, R.nextInt(3) - 1, ++arrival);
            if (i < 2) {
                for (int len = 0; len <= p.length; len++) {
                    authRegisterLine(Arrays.copyOf(p, len), p.length, -1, ++arrival);
                    authRegisterLine(Arrays.copyOf(p, len), len, -1, ++arrival);
                }
            }
        }
        int[] versions = {0, 38, 93, 135, 136, 140, 177, 178, 190, 203, 204, 235, 10111, 65535};
        for (int version : versions) {
            for (int fault = 0; fault <= 7; fault++) {
                int sid = R.nextInt();
                byte[] p = authRegister(version, sid, fault);
                authRegisterLine(p, p.length, sid, ++arrival);
                authRegisterLine(p, p.length, -1, ++arrival);
                authRegisterLine(p, p.length, sid ^ 1, ++arrival);
            }
        }
        for (int version : new int[] {177, 135, 235}) {
            byte[] p = authRegister(version, 99, 0);
            for (int len = 0; len <= p.length; len++) {
                authRegisterLine(Arrays.copyOf(p, len), len, 99, ++arrival);
            }
        }
        for (int i = 0; i < 200; i++) {
            byte[] p = authRegister(versions[R.nextInt(versions.length)], 5, 0);
            for (int k = R.nextInt(3) + 1; k > 0; k--) {
                p[R.nextInt(p.length)] = (byte) R.nextInt(256);
            }
            authRegisterLine(p, R.nextInt(8) == 0 ? 32 : p.length, 5, ++arrival);
        }
    }

    static Method recoveryRead;

    static void recoveryLine(byte[] payload, int sid) throws Exception {
        String result;
        try {
            Object r = recoveryRead.invoke(null, payload, decrypt, sid);
            if (r == null) {
                result = "~";
            } else {
                StringBuilder b = new StringBuilder();
                for (String part : new String[] {"username", "oldPassword", "newPassword"}) {
                    Method m = r.getClass().getDeclaredMethod(part);
                    m.setAccessible(true);
                    b.append(u((String) m.invoke(r))).append(' ');
                }
                Method answers = r.getClass().getDeclaredMethod("answers");
                answers.setAccessible(true);
                for (String a : (String[]) answers.invoke(r)) {
                    b.append(u(a)).append(' ');
                }
                Method errored = r.getClass().getDeclaredMethod("errored");
                errored.setAccessible(true);
                result = b.toString() + errored.invoke(r);
            }
        } catch (InvocationTargetException ex) {
            if (!(ex.getCause() instanceof RuntimeException)) {
                throw ex;
            }
            result = "throws";
        }
        out.println("recovery " + sid + " " + hex(payload) + " => " + result);
    }

    static byte[] recovery(int sid, int fault, String[] answers) throws Exception {
        Buf b = new Buf();
        b.l(hash()).i(R.nextInt());
        byte[] passwords = String.format("%-20s%-22s", "old p\u00e4ssword", "the new password").getBytes(StandardCharsets.UTF_8);
        passwords = Arrays.copyOf(passwords, 42);
        for (int i = 0; i < 6; i++) {
            int id = fault == 1 && i == 3 ? sid + 1 : sid;
            int len = fault == 2 && i == 5 ? 14 : fault == 3 && i == 0 ? 16 : fault == 4 && i == 2 ? 3 : fault == 5 && i == 1 ? 5 : 15;
            byte[] rsa = fault == 6 && i == 4 ? new byte[0] : block(id, Arrays.copyOfRange(passwords, i * 7, i * 7 + 7), len);
            b.b(rsa.length).raw(rsa);
        }
        for (int a = 0; a < answers.length; a++) {
            byte[] text = answers[a].getBytes(StandardCharsets.UTF_8);
            int length = fault == 7 && a == 2 ? 51 : fault == 8 && a == 4 ? 255 : text.length;
            b.b(length);
            int blocks = (int) Math.ceil(text.length / 7.0);
            byte[] padded = Arrays.copyOf(text, blocks * 7);
            Arrays.fill(padded, text.length, padded.length, (byte) ' ');
            for (int j = 0; j < blocks; j++) {
                int id = fault == 9 && a == 1 ? sid - 1 : sid;
                int len = fault == 10 && a == 3 ? 12 : fault == 11 && a == 0 ? 2 : 15;
                byte[] rsa = block(id, Arrays.copyOfRange(padded, j * 7, j * 7 + 7), len);
                b.b(rsa.length).raw(rsa);
            }
        }
        return b.done();
    }

    static void recoveries() throws Exception {
        Class<?> c = Class.forName("fastrsc.server.login.AuthenticRecovery");
        recoveryRead = c.getDeclaredMethod("read", byte[].class, UnaryOperator.class, int.class);
        recoveryRead.setAccessible(true);
        String fifty = "the quick brown fox jumps over the lazy dog, twice";
        String[][] sets = {{"cat", "seven77", "eight888", "", "fourteen chars"}, {"", "", "", "", ""},
            {fifty, "r\u00e9ponse", " padded ", "x", "\ud83d\ude00 smile"}, {"a", "b", "c", "d", "e"}};
        for (String[] answers : sets) {
            for (int fault = 0; fault <= 11; fault++) {
                int sid = R.nextInt();
                byte[] p = recovery(sid, fault, answers);
                recoveryLine(p, sid);
                recoveryLine(p, -1);
                recoveryLine(p, sid + 7);
            }
        }
        byte[] p = recovery(1234, 0, sets[0]);
        for (int len = 0; len <= p.length; len++) {
            recoveryLine(Arrays.copyOf(p, len), 1234);
        }
        for (int i = 0; i < 150; i++) {
            byte[] q = recovery(77, 0, sets[R.nextInt(sets.length)]);
            for (int k = R.nextInt(3) + 1; k > 0; k--) {
                q[R.nextInt(q.length)] = (byte) R.nextInt(256);
            }
            recoveryLine(q, 77);
        }
    }

    // ---- GenericRequest, the batch's order

    static Object generic(String kind, Class<?>[] types, Object... args) throws Exception {
        Constructor<?> k = Class.forName("fastrsc.server.login.GenericRequest$" + kind).getDeclaredConstructor(types);
        k.setAccessible(true);
        return k.newInstance(args);
    }

    static String genericResult(Object r) throws Exception {
        Class<?> c = Class.forName("fastrsc.server.login.GenericRequest");
        Method key = c.getDeclaredMethod("orderKey");
        key.setAccessible(true);
        Method processed = c.getDeclaredMethod("processed");
        Method mark = c.getDeclaredMethod("markProcessed");
        mark.setAccessible(true);
        String before = u((String) key.invoke(r)) + " " + processed.invoke(r);
        mark.invoke(r);
        return before + " " + processed.invoke(r);
    }

    static String list(String[] a) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < a.length; i++) {
            b.append(i > 0 ? "," : "").append(u(a[i]));
        }
        return b.toString();
    }

    static void generics() throws Exception {
        Class<?> session = Class.forName("fastrsc.server.login.Session");
        for (int i = 0; i < 30; i++) {
            String a = text();
            String b = text();
            String c = text();
            String[] five = {text(), text(), text(), text(), text()};
            String[] other = {text(), text(), text(), text(), text()};
            long arrival = R.nextInt(100);
            out.println("generic verify " + u(a) + " " + arrival + " => "
                    + genericResult(generic("BankPinVerify", new Class<?>[] {Player.class, String.class, long.class}, null, a, arrival)));
            String oldPin = i % 3 == 0 ? null : a;
            String newPin = i % 3 == 1 ? null : b;
            out.println("generic change " + u(oldPin) + " " + u(newPin) + " " + arrival + " => " + genericResult(generic("BankPinChange",
                    new Class<?>[] {Player.class, String.class, String.class, long.class}, null, oldPin, newPin, arrival)));
            out.println("generic password " + u(a) + " " + u(b) + " " + arrival + " => " + genericResult(generic("PasswordChange",
                    new Class<?>[] {Player.class, String.class, String.class, long.class}, null, a, b, arrival)));
            out.println("generic questions " + list(five) + " " + list(other) + " " + arrival + " => " + genericResult(generic(
                    "RecoveryChange", new Class<?>[] {Player.class, String[].class, String[].class, long.class}, null, five, other, arrival)));
            out.println("generic attempt " + u(a) + " " + u(b) + " " + u(c) + " " + list(five) + " " + arrival + " => "
                    + genericResult(generic("RecoveryAttempt",
                            new Class<?>[] {session, String.class, String.class, String.class, String[].class, long.class}, null, a, b, c,
                            five, arrival)));
        }
        String[] keys = {"", "a", "A", "ab", "a b", "b", "\u00e9", "\ue000", "\uffff", "\ud83d\ude00", "\ud83d\ude00a", "\ud7ff", "a\ud83d\ude00",
            "a\uffe9", "Zezima", "zezima", "\ud800\udc00", "\udbff\udfff", "~"};
        for (String a : keys) {
            for (String b : keys) {
                for (long[] arrivals : new long[][] {{1, 2}, {2, 1}, {3, 3}, {Long.MIN_VALUE, Long.MAX_VALUE}}) {
                    int c = a.compareTo(b);
                    int order = c != 0 ? Integer.signum(c) : Long.compare(arrivals[0], arrivals[1]);
                    out.println("order " + u(a) + " " + arrivals[0] + " " + u(b) + " " + arrivals[1] + " => " + order);
                }
            }
        }
    }

    // ---- AdminOnlyNames, SessionTokens

    static void names() {
        for (String name : new String[] {"shar", "Shar", "SHAR", " shar ", "sh ar", "shar1", "shara", "sha", "", "s.h.a.r", "_shar_",
            "\u00e9shar", "shar\u00e9", "\ud83d\ude00shar", "shar\ud83d\ude00", "\u017fhar", "shar            x", "  SHaR\t", "\uff53har",
            "sh\u0131r", "S\u0127AR", "zezima", "shar shar"}) {
            out.println("adminonly " + u(name) + " => " + AdminOnlyNames.holds(name));
        }
    }

    static void tokens() {
        String[] passwords = {"ABCDEFGHIJabcdefghij", "01234567890123456789", "ABCDEFGHIJabcdefghi", "ABCDEFGHIJabcdefghijk",
            "ABCDEFGHIJ_bcdefghij", "ABCDEFGHIJ\u00e9bcdefghij", "ABCDEFGHI\ud83d\ude00bcdefghij", "", "password", "zzzzzzzzzzzzzzzzzzzz",
            "ZZZZZZZZZZ9999999999", "ABCDEFGHIJ bcdefghij", "\uff21BCDEFGHIJabcdefghij", "ABCDEFGHIJabcdefghi\ud83d\ude00",
            "\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00"};
        for (String p : passwords) {
            byte[] lookup = SessionTokens.lookup(p);
            out.println("token " + u(p) + " => " + SessionTokens.shaped(p) + " " + (lookup == null ? "~" : hex(lookup)) + " "
                    + hex(SessionTokens.digest(p)));
        }
        for (int i = 0; i < 20; i++) {
            int[] draws = new int[SessionTokens.LENGTH];
            for (int k = 0; k < draws.length; k++) {
                draws[k] = i == 0 ? 0 : i == 1 ? 61 : R.nextInt(62);
            }
            int[] at = {0};
            SecureRandom fixed = new SecureRandom() {
                @Override
                public int nextInt(int bound) {
                    if (bound != 62) {
                        throw new IllegalStateException("bound " + bound);
                    }
                    return draws[at[0]++];
                }
            };
            out.println("mint " + ints(draws) + " => " + u(SessionTokens.mint(fixed)));
        }
    }

    // ---- Xp

    static void xp() {
        long[] values = {0, 1, -1, 2, 100, Integer.MAX_VALUE - 1L, Integer.MAX_VALUE, Integer.MAX_VALUE + 1L, 0xFFFF_FFFEL, 0xFFFF_FFFFL,
            0x1_0000_0000L, 0x1_0000_0001L, Integer.MIN_VALUE, Integer.MIN_VALUE - 1L, Integer.MIN_VALUE + 1L, 5_000_000_000L,
            -5_000_000_000L, Long.MAX_VALUE, Long.MAX_VALUE - 1, Long.MIN_VALUE, Long.MIN_VALUE + 1, 1L << 62, -(1L << 62), 800_000_000L,
            0x7FFF_FFFF_0000_0000L, 0x8000_0000L << 1, 0xFFFF_FFFF_8000_0000L, R.nextLong(), R.nextLong(), R.nextInt(), R.nextInt()};
        for (long v : values) {
            for (boolean uncapped : new boolean[] {false, true}) {
                out.println("xp " + uncapped + " " + v + " => " + Xp.set(uncapped, v) + " " + Xp.fromInt(uncapped, (int) v) + " "
                        + Xp.asInt(v) + " " + Xp.authenticWire(v) + " " + Xp.customWire(v) + " " + Xp.stored(v) + " "
                        + Xp.loaded(uncapped, v));
                for (long d : values) {
                    out.println("xpadd " + uncapped + " " + v + " " + d + " => " + Xp.add(uncapped, v, d));
                }
            }
        }
    }

    // ---- LoginHistory

    static String cutUnits(int length, int pairAt) {
        StringBuilder b = new StringBuilder();
        while (b.length() < length) {
            if (b.length() == pairAt) {
                b.append("\ud83d\ude00");
            } else {
                b.append((char) ('a' + b.length() % 26));
            }
        }
        return b.toString();
    }

    static String nullable(Object o) {
        return o == null ? "~" : o.toString();
    }

    static String client(LoginHistory.Client c) {
        return u(c.ip()) + " " + c.port() + " " + c.webSocket() + " " + nullable(c.tls()) + " " + u(c.userAgent()) + " " + u(c.origin())
                + " " + u(c.forwardedFor()) + " " + u(c.family()) + " " + c.version() + " " + c.android() + " " + nullable(c.uid()) + " "
                + u(c.hash());
    }

    static String snapshot(LoginHistory.Snapshot s) {
        return s == null ? "~"
                : s.x() + "/" + s.y() + "/" + nullable(s.combat()) + "/" + s.total() + "/" + nullable(s.coins()) + "/"
                        + nullable(s.wealth()) + "/" + nullable(s.playedMs());
    }

    static String maybe() {
        return R.nextInt(3) == 0 ? null : text();
    }

    static LoginHistory.Client someClient() {
        return new LoginHistory.Client(maybe(), R.nextInt(65536), R.nextBoolean(), R.nextInt(3) == 0 ? null : R.nextBoolean(), maybe(),
                maybe(), maybe(), maybe(), R.nextInt(20000), R.nextBoolean(), R.nextInt(3) == 0 ? null : R.nextLong(), maybe());
    }

    static void history() throws Exception {
        for (int[] shape : new int[][] {{0, -1}, {1, -1}, {255, -1}, {256, -1}, {257, -1}, {300, -1}, {1000, -1}, {256, 254}, {257, 254},
            {257, 255}, {258, 255}, {258, 256}, {300, 255}, {300, 100}, {256, 0}, {2, 0}}) {
            String s = cutUnits(shape[0], shape[1]);
            out.println("cut " + u(s) + " => " + u(LoginHistory.cut(s)));
        }
        out.println("cut " + u("p\u00e9ss\u20ac") + " => " + u(LoginHistory.cut("p\u00e9ss\u20ac")));
        for (int[] levels : new int[][] {{}, {1}, {99, 99, 99}, {Integer.MAX_VALUE, 1}, {Integer.MIN_VALUE, -1}, someInts(18), someInts(19)}) {
            out.println("total " + ints(levels) + " => " + LoginHistory.total(levels));
        }
        for (LoginHistory.End end : LoginHistory.End.values()) {
            out.println("end " + end.ordinal() + " => " + end.db);
        }
        out.println("constants => " + LoginHistory.CAPACITY + " " + LoginHistory.MAX_TEXT);
        List<LoginHistory.Row> rows = new ArrayList<>();
        List<String> log = new ArrayList<>();
        LoginHistory none = LoginHistory.none();
        try (LoginHistory history = new LoginHistory(batch -> {
            synchronized (rows) {
                rows.addAll(batch);
            }
        }, row -> null, log::add)) {
            out.println("keeps => " + none.keeps() + " " + history.keeps());
            List<String> inputs = new ArrayList<>();
            for (int i = 0; i < 60; i++) {
                long ms = R.nextLong();
                LoginHistory.Session session = history.next(ms);
                LoginHistory.Session unkept = none.next(ms);
                if (!session.equals(unkept)) {
                    throw new IllegalStateException("a history that keeps nothing numbers its sessions otherwise");
                }
                LoginHistory.Client client = someClient();
                boolean reconnect = R.nextBoolean();
                int response = R.nextInt(128);
                switch (i % 3) {
                    case 0 -> {
                        long id = R.nextInt(100000);
                        String name = text();
                        inputs.add("opened " + ms + " " + id + " " + u(name) + " " + client(client) + " " + reconnect + " " + response);
                        history.add(new LoginHistory.Opened(session, id, name, client, reconnect, response, null));
                    }
                    case 1 -> {
                        long logout = R.nextLong();
                        LoginHistory.End end = LoginHistory.End.values()[R.nextInt(LoginHistory.End.values().length)];
                        String detail = maybe();
                        int[] levels = someInts(R.nextInt(20));
                        int x = R.nextInt(1000);
                        int y = R.nextInt(4000);
                        inputs.add("closed " + ms + " " + logout + " " + end.ordinal() + " " + u(detail) + " " + x + " " + y + " " + ints(levels));
                        history.add(new LoginHistory.Closed(session, logout, end, detail, null, x, y, levels));
                    }
                    default -> {
                        long id = R.nextInt(100000);
                        String name = text();
                        inputs.add("refused " + ms + " " + id + " " + u(name) + " " + client(client) + " " + reconnect + " " + response);
                        history.add(new LoginHistory.Refused(ms, name, id, client, reconnect, response));
                    }
                }
                none.add(new LoginHistory.Refused(ms, "x", 0, client, reconnect, response));
            }
            history.flush();
            if (rows.size() != inputs.size() || !log.isEmpty()) {
                throw new IllegalStateException(rows.size() + " rows of " + inputs.size() + " events: " + log);
            }
            for (int i = 0; i < rows.size(); i++) {
                String result = switch (rows.get(i)) {
                    case LoginHistory.OpenRow o -> "open " + o.session().seq() + " " + o.session().loginMs() + " " + o.characterId() + " "
                            + u(o.username()) + " " + client(o.client()) + " " + o.reconnect() + " " + o.response() + " " + snapshot(o.at());
                    case LoginHistory.CloseRow c -> "close " + c.session().seq() + " " + c.session().loginMs() + " " + c.logoutMs() + " "
                            + c.end().db + " " + u(c.detail()) + " " + snapshot(c.at());
                    case LoginHistory.RefusedRow r -> "refused " + r.atMs() + " " + u(r.name()) + " " + r.characterId() + " "
                            + client(r.client()) + " " + r.reconnect() + " " + r.response();
                };
                out.println("history " + inputs.get(i) + " => " + result);
            }
        }
    }

    // ---- Look and the world's limits, over a realm's definitions

    static String slots(List<CharacterRow.Slot> slots, boolean wielded) {
        StringBuilder b = new StringBuilder();
        for (CharacterRow.Slot s : slots) {
            b.append(b.isEmpty() ? "" : ";").append(s.id()).append(wielded ? ":" + s.wielded() : "");
        }
        return slots.isEmpty() ? "-" : b.toString();
    }

    static void lookLine(String conf, Definitions defs, boolean tab, boolean sprites, List<CharacterRow.Slot> inventory,
            List<CharacterRow.Slot> equipment) {
        Look.Rules rules = new Look.Rules(defs, tab, sprites);
        CharacterRow.Appearance a = new CharacterRow.Appearance(R.nextInt(16), R.nextInt(16), R.nextInt(16), R.nextInt(5), 1 + R.nextInt(8),
                2 + R.nextInt(4), R.nextBoolean());
        String result;
        try {
            int[] look = rules.stored(a, inventory, equipment);
            int[] worn = new int[Look.SPRITES];
            Look.base(worn, a.headSprite(), a.bodySprite());
            rules.wear(worn, inventory, equipment);
            result = ints(look) + " " + ints(worn) + " " + Look.token(look, 0, true) + " " + Look.token(look, 0, false);
        } catch (RuntimeException ex) {
            result = "throws " + ex.getClass().getName();
        }
        out.println("look " + conf + " " + tab + " " + sprites + " " + a.hairColour() + "," + a.topColour() + "," + a.trouserColour() + ","
                + a.skinColour() + "," + a.headSprite() + "," + a.bodySprite() + "," + a.male() + " " + slots(inventory, true) + " "
                + slots(equipment, false) + " => " + result);
    }

    static CharacterRow.Slot slot(int at, int id, boolean wielded) {
        return new CharacterRow.Slot(at, id, 1, false, wielded);
    }

    static void world(Path dataRoot) throws Exception {
        for (String conf : new String[] {"uranium.conf", "rsccabbage.conf"}) {
            ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                    .read(dataRoot.resolve(conf)), dataRoot, conf);
            Definitions defs = WorldImage.build(dataRoot, config).definitions();
            out.println("uncapped " + conf + " => " + Xp.uncapped(config));
            for (int skills : new int[] {18, 19, 1, 0, 256, 300}) {
                out.println("limits " + conf + " " + skills + " => " + hex(LoginRequest.worldLimits(defs, skills)));
            }
            List<Integer> wearable = new ArrayList<>();
            List<Integer> rings = new ArrayList<>();
            int count = defs.items().size();
            for (int id = 0; id < count; id++) {
                ItemDef d = defs.item(id);
                if (d.isWearable() || d.wornItemIndex() != 0 && id % 7 == 0) {
                    wearable.add(id);
                }
                if (d.wornItemIndex() >= 12) {
                    rings.add(id);
                }
            }
            for (int flags = 0; flags < 4; flags++) {
                boolean tab = (flags & 1) != 0;
                boolean sprites = (flags & 2) != 0;
                lookLine(conf, defs, tab, sprites, List.of(), List.of());
                for (int id : wearable) {
                    lookLine(conf, defs, tab, sprites, List.of(slot(0, id, true)), List.of(slot(0, id, false)));
                }
                for (int id : new int[] {-1, count, count + 5, Integer.MAX_VALUE, Integer.MIN_VALUE, 0, 1, 10}) {
                    lookLine(conf, defs, tab, sprites, List.of(slot(0, id, true), slot(1, id, false)), List.of());
                    lookLine(conf, defs, tab, sprites, List.of(), List.of(slot(0, id, false)));
                }
                for (int i = 0; i < 400; i++) {
                    List<CharacterRow.Slot> inventory = new ArrayList<>();
                    List<CharacterRow.Slot> equipment = new ArrayList<>();
                    for (int k = R.nextInt(8); k > 0; k--) {
                        int id = R.nextInt(5) == 0 ? R.nextInt(count) : wearable.get(R.nextInt(wearable.size()));
                        inventory.add(slot(inventory.size(), id, R.nextInt(4) > 0));
                    }
                    for (int k = R.nextInt(8); k > 0; k--) {
                        int id = R.nextInt(6) == 0 && !rings.isEmpty() ? rings.get(R.nextInt(rings.size()))
                                : R.nextInt(8) == 0 ? R.nextInt(count) : wearable.get(R.nextInt(wearable.size()));
                        equipment.add(slot(equipment.size(), id, R.nextBoolean()));
                    }
                    lookLine(conf, defs, tab, sprites, inventory, equipment);
                }
            }
        }
        int[] look = new int[40];
        for (int i = 0; i < look.length; i++) {
            look[i] = R.nextInt(4) == 0 ? -R.nextInt(600) : R.nextInt(600);
        }
        for (int at : new int[] {0, 1, 16, 24}) {
            out.println("token " + ints(look) + " " + at + " => " + Look.token(look, at, true) + " " + Look.token(look, at, false));
        }
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        if (args.length > 0 && args[0].equals("world")) {
            world(Path.of(args[1]));
            out.flush();
            return;
        }
        // A fixed pair of 512 bits, the shortest the JDK's key factory takes: its blocks are 64 bytes.
        BigInteger p = BigInteger.probablePrime(256, new Random(1));
        BigInteger q = BigInteger.probablePrime(256, new Random(2));
        n = p.multiply(q);
        BigInteger d = e.modInverse(p.subtract(BigInteger.ONE).multiply(q.subtract(BigInteger.ONE)));
        KeyFactory rsa = KeyFactory.getInstance("RSA");
        keys = new RsaKeys((RSAPublicKey) rsa.generatePublic(new RSAPublicKeySpec(n, e)),
                (RSAPrivateKey) rsa.generatePrivate(new RSAPrivateKeySpec(n, d)));
        decrypt = keys::decrypt;
        out.println("key " + e + " " + n + " " + d);
        logins();
        constructors();
        registers();
        disallowed();
        authRegisters();
        recoveries();
        generics();
        names();
        tokens();
        xp();
        history();
        out.flush();
    }
}
