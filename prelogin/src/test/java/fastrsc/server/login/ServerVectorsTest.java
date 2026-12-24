package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.rev235.LoginBlock;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.Random;
import java.util.function.UnaryOperator;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The parity vectors of what a world alone reads of {@code :prelogin}, which the Rust crate {@code rust/prelogin} is held
 * to beside the launcher's: a 235 login's nonces, the password blocks of a registration, a custom login's line, the login
 * pair loaded from a data root and the pairs no live world may serve. Made here from fixed seeds, a line a case, its
 * fields tab-separated, bytes and text (UTF-8) in hex, and held to {@code rust/prelogin/tests/vectors/server.txt}; what
 * this makes is always written to {@code build/vectors-made/server.txt}, to copy over the file when it is meant to change.
 */
class ServerVectorsTest {

    private static final Path FROZEN = Path.of("../rust/prelogin/tests/vectors/server.txt");
    private static final Path KEYS = Path.of("../launcher-rs/resources");
    private static final HexFormat HEX = HexFormat.of();
    private static final int SESSION = 0x12345678;

    @TempDir
    Path dir;

    @Test
    void the_vectors_are_what_this_code_makes() throws Exception {
        Files.copy(KEYS.resolve("login-rsa.pub.pem"), dir.resolve("client.pem"));
        Files.copy(KEYS.resolve("login-rsa.pem"), dir.resolve("server.pem"));
        RsaKeys keys = RsaKeys.load(dir);
        UnaryOperator<byte[]> decrypt = keys::decrypt;
        StringBuilder out = new StringBuilder();
        Random r = new Random(11);

        line(out, "keys", keys.exponent().toString(), keys.modulus().toString(),
                RsaKeys.loadPublic(dir).getModulus().toString());
        for (BigInteger m : new BigInteger[] {keys.modulus(), BigInteger.TEN,
            new BigInteger("6894757675796196761125870832410526399746506818022581736410098621443603647622087021708033746370346527270891"
                    + "442784487359673772598845164118972387417695194437"),
            new BigInteger("7112866275597968156550007489163685737528267584779959617759901583041864787078477876689003422509099353805015"
                    + "177703670715380710894892460637136582066351659813")}) {
            String known = RsaKeys.knownPublic(m);
            line(out, "known", m.toString(), known == null ? "-" : text(known));
        }
        for (int i = 0; i < 60; i++) {
            byte[] block = i == 0 ? new byte[0] : bytes(r, 1 + r.nextInt(70));
            String got;
            try {
                got = HEX.formatHex(keys.decrypt(block));
            } catch (RuntimeException e) {
                got = "throw";
            }
            line(out, "decrypt", HEX.formatHex(block), got);
        }

        for (int i = 0; i < 300; i++) {
            int[] k = {r.nextInt(), r.nextInt(), r.nextInt(), r.nextInt()};
            byte[] p = login235(r, keys, k, "pass" + i, "Name " + i, new int[] {233, 234, 235, 300, 1000}[r.nextInt(5)]);
            if (i % 4 == 3) {
                p = mutate(r, p);
            }
            int length = p.length + 1 < 160 ? p.length + 1 : p.length;
            String got;
            try {
                LoginBlock b = LoginBlock.parse(p, length, decrypt);
                if (b == null) {
                    got = "null";
                } else {
                    StringBuilder n = new StringBuilder();
                    for (int x : b.nonces()) {
                        n.append(n.isEmpty() ? "" : ",").append(x);
                    }
                    got = n + "\t" + b.nonceString();
                }
            } catch (RuntimeException e) {
                got = "throw";
            }
            line(out, "nonces", HEX.formatHex(p), String.valueOf(length), got);
        }

        for (int i = 0; i < 300; i++) {
            int sent = r.nextInt(6) == 0 ? SESSION + 1 : SESSION;
            byte[] p = cat(password(r, keys, "secret" + i, sent), bytes(r, r.nextInt(6)));
            if (i % 3 == 2) {
                p = mutate(r, p);
            }
            int server = r.nextBoolean() ? -1 : SESSION;
            ByteBuffer in = ByteBuffer.wrap(p);
            String got;
            try {
                fastrsc.server.protocol.rev177.LoginBlock.Password pw =
                        fastrsc.server.protocol.rev177.LoginBlock.password(in, decrypt, server);
                got = text(pw.text()) + "\t" + pw.sessionId() + "\t" + pw.errored() + "\t" + in.position();
            } catch (RuntimeException e) {
                got = "throw";
            }
            line(out, "password", HEX.formatHex(p), String.valueOf(server), got);
        }

        for (int i = 0; i < 200; i++) {
            byte[] p = bytes(r, r.nextInt(24));
            for (int j = 0; j < p.length; j++) {
                if (r.nextInt(8) == 0) {
                    p[j] = 10;
                }
            }
            DataInputStream in = new DataInputStream(new ByteArrayInputStream(p));
            String first = CustomLogin.line(in);
            String second = CustomLogin.line(in);
            line(out, "line", HEX.formatHex(p), text(first), text(second), String.valueOf(in.available()));
        }

        byte[] made = out.toString().getBytes(StandardCharsets.UTF_8);
        Path now = Files.createDirectories(Path.of("build/vectors-made")).resolve("server.txt");
        Files.write(now, made);
        assertTrue(Files.isRegularFile(FROZEN), FROZEN + " is missing: " + now + " is what this code makes");
        assertTrue(Arrays.equals(made, Files.readAllBytes(FROZEN)), FROZEN + " is not what this code makes now, " + now);
    }

    private static void line(StringBuilder out, String... fields) {
        out.append(String.join("\t", fields)).append('\n');
    }

    /** A text as a field: its UTF-8 in hex, {@code ""} for an empty one. */
    private static String text(String s) {
        return s.isEmpty() ? "\"\"" : HEX.formatHex(s.getBytes(StandardCharsets.UTF_8));
    }

    private static byte[] bytes(Random r, int n) {
        byte[] b = new byte[n];
        r.nextBytes(b);
        return b;
    }

    private static byte[] cat(byte[]... parts) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        for (byte[] p : parts) {
            b.writeBytes(p);
        }
        return b.toByteArray();
    }

    private static byte[] rsa(RsaKeys keys, byte[] plain) {
        return new BigInteger(plain).modPow(keys.exponent(), keys.modulus()).toByteArray();
    }

    /** A 235 client's login (LoginPacketHandler.java:143-192): the RSA block, then the XTEA block. */
    private static byte[] login235(Random r, RsaKeys keys, int[] k, String password, String username, int version) {
        ByteBuffer plain = ByteBuffer.allocate(61);
        plain.put((byte) 10);
        for (int x : k) {
            plain.putInt(x);
        }
        String p = password.length() > 20 ? password.substring(0, 20) : password + " ".repeat(20 - password.length());
        plain.put(p.getBytes(StandardCharsets.ISO_8859_1));
        plain.put((byte) 0);
        for (int i = 0; i < 5; i++) {
            plain.putInt(r.nextInt(4) == 0 ? r.nextInt(300) : r.nextInt());
        }
        plain.put((byte) r.nextInt()).put((byte) r.nextInt()).put((byte) r.nextInt());
        byte[] block = rsa(keys, plain.array());
        ByteArrayOutputStream x = new ByteArrayOutputStream();
        x.write(0);
        for (int i = 0; i < 6; i++) {
            x.writeBytes(ByteBuffer.allocate(4).putInt(r.nextInt(4) == 0 ? r.nextInt(300) : r.nextInt()).array());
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

    /** The three password blocks of a 93 to 177 client (LoginPacketHandler.java:323-356). */
    private static byte[] password(Random r, RsaKeys keys, String password, int session) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] pass = Arrays.copyOf(password.getBytes(StandardCharsets.ISO_8859_1), 21);
        for (int i = pass.length - 1; i >= 0 && pass[i] == 0; i--) {
            pass[i] = ' ';
        }
        for (int i = 0; i < 3; i++) {
            ByteBuffer b = ByteBuffer.allocate(15);
            b.put((byte) (1 + r.nextInt(100))).put((byte) r.nextInt()).put((byte) r.nextInt()).put((byte) r.nextInt());
            b.putInt(session);
            b.put(pass, i * 7, 7);
            byte[] block = rsa(keys, b.array());
            out.write(block.length);
            out.writeBytes(block);
        }
        return out.toByteArray();
    }

    private static byte[] mutate(Random r, byte[] b) {
        byte[] m = b.clone();
        switch (r.nextInt(4)) {
            case 0 -> m = Arrays.copyOf(m, Math.max(2, r.nextInt(Math.max(1, m.length))));
            case 1 -> {
                for (int i = 0, n = 1 + r.nextInt(3); i < n; i++) {
                    m[r.nextInt(m.length)] ^= (byte) (1 << r.nextInt(8));
                }
            }
            case 2 -> m = cat(m, bytes(r, 1 + r.nextInt(20)));
            default -> {
                for (int i = 3 + r.nextInt(Math.max(1, m.length - 3)); i < m.length; i++) {
                    m[i] = (byte) r.nextInt();
                }
            }
        }
        return m;
    }
}
