package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.math.BigInteger;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.SecureRandom;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The pair the tool makes is upstream's shape, fresh each time, read back as a world reads it, and never overwritten. */
class RsaKeyToolTest {

    @Test
    void a_pair_is_upstreams_shape_and_decrypts_what_its_public_half_encrypts(@TempDir Path dir) throws Exception {
        RsaKeyTool.generate(dir, RsaKeyTool.BITS, new SecureRandom());
        RsaKeys keys = RsaKeys.load(dir);
        assertEquals(512, keys.modulus().bitLength());
        assertEquals(BigInteger.valueOf(65537), keys.exponent());
        assertNull(RsaKeys.knownPublic(keys.modulus()));
        assertEquals("rw-------", PosixFilePermissions.toString(Files.getPosixFilePermissions(dir.resolve("server.pem"))));
        for (String f : new String[] {"client.pem", "server.pem"}) {
            for (String line : Files.readAllLines(dir.resolve(f))) {
                assertTrue(line.length() <= 64, f + ": " + line);
            }
        }
        assertTrue(Files.readString(dir.resolve("client.pem")).startsWith("-----BEGIN PUBLIC KEY-----\n"));
        assertTrue(Files.readString(dir.resolve("server.pem")).startsWith("-----BEGIN PRIVATE KEY-----\n"));
        // The custom client's password block: textbook RSA under the public half (Crypto.java:89-92).
        byte[] block = {10, 1, 2, 3, 4, 5, 6, 7, 8};
        byte[] sealed = new BigInteger(block).modPow(keys.exponent(), keys.modulus()).toByteArray();
        assertArrayEquals(block, keys.decrypt(sealed));
    }

    @Test
    void each_pair_is_fresh_and_none_is_overwritten(@TempDir Path dir) throws Exception {
        RsaKeyTool.generate(dir.resolve("a"), RsaKeyTool.BITS, new SecureRandom());
        RsaKeyTool.generate(dir.resolve("b"), RsaKeyTool.BITS, new SecureRandom());
        assertNotEquals(RsaKeys.load(dir.resolve("a")).modulus(), RsaKeys.load(dir.resolve("b")).modulus());
        String before = Files.readString(dir.resolve("a").resolve("server.pem"));
        assertThrows(FileAlreadyExistsException.class, () -> RsaKeyTool.generate(dir.resolve("a"), RsaKeyTool.BITS, new SecureRandom()));
        assertEquals(before, Files.readString(dir.resolve("a").resolve("server.pem")));
        Files.delete(dir.resolve("b").resolve("server.pem"));
        assertThrows(FileAlreadyExistsException.class, () -> RsaKeyTool.generate(dir.resolve("b"), RsaKeyTool.BITS, new SecureRandom()));
    }

    @Test
    void the_references_committed_pair_is_known(@TempDir Path dir) throws Exception {
        for (String f : new String[] {"client.pem", "server.pem"}) {
            try (var in = RsaKeyToolTest.class.getResourceAsStream("dev-keys/" + f)) {
                Files.copy(in, dir.resolve(f));
            }
        }
        assertTrue(RsaKeys.knownPublic(RsaKeys.load(dir).modulus()).contains("dev-keys"));
    }
}
