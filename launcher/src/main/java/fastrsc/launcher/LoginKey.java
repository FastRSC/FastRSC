package fastrsc.launcher;

import java.io.IOException;
import java.io.InputStream;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.X509EncodedKeySpec;
import java.util.Base64;

/**
 * The public half of the launcher's login key (docs/launcher-tunnel.md §4), published: the key a client encrypts its
 * login to the launcher's port with, which the launcher writes into the configs of the clients that take one.
 */
record LoginKey(BigInteger exponent, BigInteger modulus) {

    static final LoginKey LAUNCHER = read("login-rsa.pub.pem");

    static LoginKey read(String resource) {
        try (InputStream in = LoginKey.class.getResourceAsStream(resource)) {
            if (in == null) {
                throw new IOException(resource + " is not in the launcher");
            }
            String pem = new String(in.readAllBytes(), StandardCharsets.US_ASCII).replaceAll("-----[A-Z ]+-----", "").strip();
            RSAPublicKey k = (RSAPublicKey) KeyFactory.getInstance("RSA")
                    .generatePublic(new X509EncodedKeySpec(Base64.getMimeDecoder().decode(pem)));
            return new LoginKey(k.getPublicExponent(), k.getModulus());
        } catch (GeneralSecurityException | IOException e) {
            throw new IllegalStateException("the launcher's login key cannot be read", e);
        }
    }
}
