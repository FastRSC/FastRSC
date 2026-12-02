package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import java.math.BigInteger;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateCrtKey;
import java.security.interfaces.RSAPublicKey;
import java.util.Random;
import org.junit.jupiter.api.Test;

/** The decrypt by the key's primes gives {@code c^d mod n}'s bytes for any block, a negative one or one past the modulus. */
class RsaDecryptTest {

    @Test
    void the_primes_give_the_same_bytes_as_the_exponent() throws Exception {
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        RSAPrivateCrtKey k = (RSAPrivateCrtKey) pair.getPrivate();
        RsaKeys keys = new RsaKeys((RSAPublicKey) pair.getPublic(), k);
        Random r = new Random(1);
        for (int i = 0; i < 2_000; i++) {
            byte[] block = new byte[1 + r.nextInt(80)];
            r.nextBytes(block);
            if (i % 7 == 0) {
                block = k.getPrimeP().multiply(BigInteger.valueOf(i + 1)).toByteArray();
            }
            byte[] plain = new BigInteger(block).modPow(k.getPrivateExponent(), k.getModulus()).toByteArray();
            assertArrayEquals(plain, keys.decrypt(block), "block " + i);
        }
    }
}
