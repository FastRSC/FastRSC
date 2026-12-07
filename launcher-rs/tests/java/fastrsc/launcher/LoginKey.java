package fastrsc.launcher;

import java.io.IOException;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.X509EncodedKeySpec;
import java.util.Base64;

/** The public half of the launcher's login key (docs/launcher-tunnel.md §4), as fastrsc-cli builds it in. */
record LoginKey(BigInteger exponent, BigInteger modulus) {

    static final LoginKey LAUNCHER = read(Path.of("resources/login-rsa.pub.pem"));

    static LoginKey read(Path file) {
        try {
            String pem = Files.readString(file, StandardCharsets.US_ASCII).replaceAll("-----[A-Z ]+-----", "").strip();
            RSAPublicKey k = (RSAPublicKey) KeyFactory.getInstance("RSA")
                    .generatePublic(new X509EncodedKeySpec(Base64.getMimeDecoder().decode(pem)));
            return new LoginKey(k.getPublicExponent(), k.getModulus());
        } catch (GeneralSecurityException | IOException e) {
            throw new IllegalStateException("the launcher's login key cannot be read", e);
        }
    }
}
