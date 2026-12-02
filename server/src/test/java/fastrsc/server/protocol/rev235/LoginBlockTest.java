package fastrsc.server.protocol.rev235;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.login.RsaKeys;
import java.io.ByteArrayOutputStream;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import org.junit.jupiter.api.Test;

class LoginBlockTest {

    private static final int[] KEYS = {0x11223344, -2, 0x7fffffff, 9};
    private static final int[] NONCES = {1, 2, 3, 4, 5, 0x00abcdef, 7, 8, 9, 10, 11, -12};

    /** XTEA's encipher, the inverse of the login block's decipher: 32 rounds over each whole eight bytes. */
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

    /** A 235 client's login: the reconnect flag, version 235, the RSA block, the XTEA block. */
    private static byte[] login(RsaKeys rsa, boolean reconnect, String password, String username) {
        ByteBuffer plain = ByteBuffer.allocate(61);
        plain.put((byte) 10);
        for (int k : KEYS) {
            plain.putInt(k);
        }
        String padded = password + " ".repeat(20 - password.length());
        plain.put(padded.getBytes(StandardCharsets.UTF_8));
        plain.put((byte) 0);
        for (int i = 0; i < 5; i++) {
            plain.putInt(NONCES[i]);
        }
        plain.put((byte) (NONCES[5] >> 16)).put((byte) (NONCES[5] >> 8)).put((byte) NONCES[5]);
        byte[] block = new BigInteger(plain.array()).modPow(rsa.exponent(), rsa.modulus()).toByteArray();
        ByteArrayOutputStream x = new ByteArrayOutputStream();
        x.write(0);
        for (int i = 6; i < 12; i++) {
            x.writeBytes(ByteBuffer.allocate(4).putInt(NONCES[i]).array());
        }
        x.writeBytes(username.getBytes(StandardCharsets.UTF_8));
        byte[] xtea = encipher(x.toByteArray(), KEYS);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.writeBytes(new byte[] {(byte) (reconnect ? 1 : 0), 0, 0, 0, (byte) 235});
        out.write(block.length >> 8);
        out.write(block.length);
        out.writeBytes(block);
        out.write(xtea.length >> 8);
        out.write(xtea.length);
        out.writeBytes(xtea);
        return out.toByteArray();
    }

    @Test
    void a_235_login_gives_its_keys_password_nonces_and_username() throws Exception {
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        RsaKeys rsa = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
        byte[] payload = login(rsa, false, "hunter2", "Zezima\n");
        LoginBlock b = LoginBlock.parse(payload, payload.length, rsa::decrypt);
        assertEquals(235, b.version());
        assertArrayEquals(KEYS, b.keys());
        assertEquals("hunter2", b.password());
        assertArrayEquals(NONCES, b.nonces());
        assertEquals("Zezima\n", b.username());
        assertEquals("12345abcdef789abfffffff4", b.nonceString());
    }

    @Test
    void the_oldest_clients_layouts_are_not_read() {
        assertNull(LoginBlock.parse(new byte[30], 30, b -> b));
        assertNull(LoginBlock.parse(new byte[] {0, 0, (byte) 204, 0, 0}, 5, b -> b));
    }
}
