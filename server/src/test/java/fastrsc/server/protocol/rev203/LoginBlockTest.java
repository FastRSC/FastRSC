package fastrsc.server.protocol.rev203;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.server.login.RsaKeys;
import java.io.ByteArrayOutputStream;
import java.math.BigInteger;
import java.nio.BufferUnderflowException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

/** The login of 178 to 204 as LoginPacketHandler.java:117-141 and :234-273 at 273e630b6 read it. */
class LoginBlockTest {

    private static final int[] KEYS = {0x11223344, -2, 0x7fffffff, 9};

    private static RsaKeys rsa;

    @BeforeAll
    static void keys() throws Exception {
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        rsa = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
    }

    /** The reconnect flag, a 0 and the version, the skipped short, then the RSA block of the plain {@code text}. */
    private static byte[] login(int flag, int version, byte[] text) {
        ByteBuffer plain = ByteBuffer.allocate(1 + 16 + 4 + text.length);
        plain.put((byte) 10);
        for (int k : KEYS) {
            plain.putInt(k);
        }
        plain.putInt(0x5eed);
        plain.put(text);
        byte[] block = new BigInteger(plain.array()).modPow(rsa.exponent(), rsa.modulus()).toByteArray();
        ByteArrayOutputStream p = new ByteArrayOutputStream();
        p.write(flag);
        p.write(0);
        p.write(version);
        p.write(0x12);
        p.write(0x34);
        p.writeBytes(block);
        return p.toByteArray();
    }

    private static LoginBlock parse(byte[] p) {
        return LoginBlock.parse(p, p.length + 1, rsa::decrypt);
    }

    @Test
    void theBlockGivesTheKeysTheNamesAndTheVersion() {
        for (int version : new int[] {178, 196, 197, 198, 199, 200, 201, 202, 203, 204}) {
            for (int flag : new int[] {0, 1}) {
                LoginBlock b = parse(login(flag, version, " Zezima \nhunter2\n".getBytes(StandardCharsets.ISO_8859_1)));
                assertEquals(version, b.version());
                assertArrayEquals(KEYS, b.keys());
                assertEquals("Zezima", b.username(), "trimmed");
                assertEquals("hunter2", b.password());
            }
        }
    }

    /** Each byte one character, as the handler casts it (:257-269). */
    @Test
    void bytesPast127AreLatin1Characters() {
        LoginBlock b = parse(login(0, 203, new byte[] {'a', (byte) 0xE9, 10, (byte) 0xFF, 'p', 10}));
        assertEquals("aé", b.username());
        assertEquals("ÿp", b.password());
    }

    /** The password ends at the block's end when no newline does: the handler's catch keeps what it read (:265-273). */
    @Test
    void aPasswordWithoutItsNewlineIsWhatWasRead() {
        assertEquals("pass", parse(login(0, 203, "user\npass".getBytes(StandardCharsets.ISO_8859_1))).password());
        assertEquals("", parse(login(0, 203, "user\n".getBytes(StandardCharsets.ISO_8859_1))).password());
    }

    /** A username without its newline reads past the block, which the handler does not catch (:257-259). */
    @Test
    void aUsernameWithoutItsNewlineThrows() {
        assertThrows(BufferUnderflowException.class, () -> parse(login(0, 203, "user".getBytes(StandardCharsets.ISO_8859_1))));
    }

    /** Past 204, at 177 and below, or a retro length, the layout is another one (:117-141). */
    @Test
    void otherVersionsAreNotThisLayout() {
        byte[] text = "a\nb\n".getBytes(StandardCharsets.ISO_8859_1);
        assertNull(parse(login(0, 177, text)), "177 sends a version short");
        assertNull(parse(login(2, 0, text)), "a first byte not a reconnect flag: a short version");
        byte[] p235 = {0, 0, 0, 0, (byte) 235, 0, 0};
        assertNull(LoginBlock.parse(p235, p235.length + 1, rsa::decrypt), "an int version past 204");
        byte[] retro = new byte[29];
        assertNull(LoginBlock.parse(retro, 30, rsa::decrypt), "a length of 30");
    }
}
