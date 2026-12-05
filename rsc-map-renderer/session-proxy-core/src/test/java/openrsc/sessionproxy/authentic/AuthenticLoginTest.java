package openrsc.sessionproxy.authentic;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.IOException;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Arrays;
import openrsc.sessionproxy.ProxyKey;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class AuthenticLoginTest {

    private static final int[] KEYS = {0x01020304, 0x05060708, 0x090a0b0c, 0x0d0e0f10};

    /** The block a client of version 205 or later seals, to its last nonce byte. */
    private static final int CLIENT_BLOCK = 61;

    @Test
    void a_login_sealed_with_the_proxys_key_is_read() throws IOException {
        ProxyKey key = ProxyKey.load(dir);
        AuthenticLogin login = AuthenticLogin.parse(body(key, block(10, CLIENT_BLOCK)), key);
        assertEquals("authkey1", login.username());
        assertEquals("testpass1", login.password());
        assertEquals(235, login.version());
    }

    @Test
    void a_block_that_opens_on_the_checksum_is_read_on_whatever_follows() throws IOException {
        // What one block in 256 sealed with another key decrypts to: the checksum byte, then noise. The server reads
        // every block on as a login, its checksum test left out:
        // https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/LoginPacketHandler.java#L151-L154
        ProxyKey key = ProxyKey.load(dir);
        AuthenticLogin login = AuthenticLogin.parse(body(key, block(10, CLIENT_BLOCK + 2)), key);
        assertEquals("authkey1", login.username());
    }

    @Test
    void a_block_that_opens_on_anything_else_is_another_keys() throws IOException {
        ProxyKey key = ProxyKey.load(dir);
        assertThrows(
                AuthenticLogin.WrongKeyException.class,
                () -> AuthenticLogin.parse(body(key, block(11, CLIENT_BLOCK)), key));
    }

    @TempDir
    Path dir;

    /** A 205+ client's RSA block opening on {@code first}, padded with nonce bytes to {@code length}. */
    private static byte[] block(int first, int length) {
        ByteBuffer block = ByteBuffer.allocate(length);
        block.put((byte) first);
        for (int k : KEYS) {
            block.putInt(k);
        }
        block.put(String.format("%-20s", "testpass1").getBytes(StandardCharsets.US_ASCII));
        byte[] nonces = new byte[length - block.position()];
        Arrays.fill(nonces, (byte) 0x5a);
        block.put(nonces);
        return block.array();
    }

    private static byte[] body(ProxyKey key, byte[] block) {
        byte[] rsa =
                new BigInteger(1, block).modPow(key.exponent(), key.modulus()).toByteArray();
        byte[] name = "authkey1\n".getBytes(StandardCharsets.US_ASCII);
        ByteBuffer tail = ByteBuffer.allocate(25 + name.length);
        tail.put((byte) 30);
        tail.put(new byte[24]);
        tail.put(name);
        byte[] xtea = Xtea.encrypt(tail.array(), KEYS);
        ByteBuffer body = ByteBuffer.allocate(1 + 1 + 4 + 2 + rsa.length + 2 + xtea.length);
        body.put((byte) AuthenticLogin.OPCODE);
        body.put((byte) 0); // not a reconnect
        body.putInt(235); // a zero byte, then the version
        body.putShort((short) rsa.length);
        body.put(rsa);
        body.putShort((short) xtea.length);
        body.put(xtea);
        return body.array();
    }
}
