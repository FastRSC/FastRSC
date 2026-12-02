package fastrsc.server.protocol.rev177;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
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

/** The login of 93 to 177 as LoginPacketHandler.java:117-141 and :316-402 at 273e630b6 read it. */
class LoginBlockTest {

    private static final int SESSION = 0x1357_9bdf;

    private static RsaKeys rsa;

    @BeforeAll
    static void keys() throws Exception {
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        rsa = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
    }

    /** One block: four bytes, the session id, seven of the password; {@code first} the plaintext's first byte. */
    private static byte[] block(int first, int session, byte[] seven) {
        ByteBuffer plain = ByteBuffer.allocate(8 + seven.length);
        plain.put((byte) first).put((byte) 2).put((byte) 3).put((byte) 4).putInt(session).put(seven);
        return new BigInteger(plain.array()).modPow(rsa.exponent(), rsa.modulus()).toByteArray();
    }

    /** The version, a refer id past 135, the hash, three blocks of the password, the random.dat hash. */
    private static byte[] login(int version, String user, String password, int[] sessions) {
        ByteArrayOutputStream p = new ByteArrayOutputStream();
        p.write(version >> 8);
        p.write(version);
        if (version > 135) {
            p.write(0);
            p.write(7);
        }
        p.writeBytes(ByteBuffer.allocate(8).putLong(Logins.usernameToHash(user)).array());
        byte[] text = String.format("%-21s", password).getBytes(StandardCharsets.UTF_8);
        for (int i = 0; i < 3; i++) {
            byte[] seven = new byte[7];
            System.arraycopy(text, i * 7, seven, 0, 7);
            byte[] b = block(1, sessions[i], seven);
            p.write(b.length);
            p.writeBytes(b);
        }
        p.writeBytes(new byte[] {9, 8, 7, 6});
        return p.toByteArray();
    }

    private static LoginBlock parse(byte[] p, int session) {
        return LoginBlock.parse(p, p.length, rsa::decrypt, session);
    }

    @Test
    void theBlocksGiveTheNameThePasswordAndTheSession() {
        for (int version : new int[] {115, 140, 177}) {
            LoginBlock b = parse(login(version, "Zezima", "hunter2", new int[] {SESSION, SESSION, SESSION}), SESSION);
            assertEquals(version, b.version());
            assertEquals("Zezima", b.username());
            assertEquals("hunter2", b.password());
            assertEquals(SESSION, b.sessionId());
            assertFalse(b.errored());
        }
    }

    /** Without a session id yet, the first block's is taken and the others held to it (:328, :338-342). */
    @Test
    void withoutASessionIdTheFirstBlocksIsTaken() {
        LoginBlock b = parse(login(177, "a", "pass", new int[] {77, 77, 77}), -1);
        assertEquals(77, b.sessionId());
        assertFalse(b.errored());
        assertTrue(parse(login(177, "a", "pass", new int[] {77, 78, 77}), -1).errored());
    }

    /** A block not of the server's session id fails the login, and nothing of the password is kept past it (:338-347). */
    @Test
    void aBlockOfAnotherSessionFails() {
        for (int bad = 0; bad < 3; bad++) {
            int[] sessions = {SESSION, SESSION, SESSION};
            sessions[bad] = SESSION + 1;
            assertTrue(parse(login(140, "a", "password", sessions), SESSION).errored(), "block " + bad);
        }
    }

    /** A plaintext whose first byte is 0 comes back shorter than 15 and fails (Crypto.java:91). */
    @Test
    void aBlockNotOfFifteenBytesFails() {
        ByteArrayOutputStream p = new ByteArrayOutputStream();
        p.write(0);
        p.write(115);
        p.writeBytes(new byte[8]);
        for (int i = 0; i < 3; i++) {
            byte[] b = block(i == 1 ? 0 : 1, SESSION, "abcdefg".getBytes(StandardCharsets.UTF_8));
            p.write(b.length);
            p.writeBytes(b);
        }
        p.writeBytes(new byte[4]);
        assertTrue(parse(p.toByteArray(), SESSION).errored());
    }

    /** The random.dat hash read past the end throws, which closes the connection before the {@code 00} (:358-361). */
    @Test
    void aPacketCutShortThrows() {
        byte[] p = login(177, "a", "b", new int[] {SESSION, SESSION, SESSION});
        byte[] cut = java.util.Arrays.copyOf(p, p.length - 2);
        assertThrows(BufferUnderflowException.class, () -> parse(cut, SESSION));
    }

    /** From 178, or a retro length, the layout is another one (:117-141). */
    @Test
    void otherVersionsAreNotThisLayout() {
        byte[] p178 = {0, 0, (byte) 178, 0, 0, 1, 2, 3, 4, 5, 6};
        assertNull(LoginBlock.parse(p178, p178.length, rsa::decrypt, SESSION));
        byte[] high = {0, (byte) 178, 0, 0};
        assertNull(LoginBlock.parse(high, high.length, rsa::decrypt, SESSION), "a short version of 178");
        byte[] retro = new byte[30];
        assertNull(LoginBlock.parse(retro, 30, rsa::decrypt, SESSION), "a length of 30");
    }
}
