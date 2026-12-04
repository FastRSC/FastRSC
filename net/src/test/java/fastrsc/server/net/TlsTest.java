package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.security.cert.CertificateException;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The WebSocket port's certificate files as {@code ::reloadsslcert} loads them again. A certificate file that does not
 * parse fails as upstream's {@code SslContextBuilder.forServer(cert, key)} fails on it, with an
 * {@code IllegalArgumentException} ("File does not contain valid certificates", Server.java:1376, netty-all 4.1.33's
 * {@code SslContextBuilder.keyManager(File, File, String)}), not a {@code CertificateException}: the command then answers
 * its four generic lines (Moderator.java:1513-1517), not the X.509 one (:1511-1512).
 */
class TlsTest {

    @Test
    void a_certificate_file_that_does_not_parse_is_no_certificate_exception(@TempDir Path dir) throws Exception {
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        String good = resource("cert.pem");
        Files.writeString(cert, good, StandardCharsets.US_ASCII);
        Files.writeString(key, resource("key.pem"), StandardCharsets.US_ASCII);
        Tls tls = Tls.load(cert, key);
        assertNotNull(tls.reloadNow(), "the files as they are load");

        String body = good.substring(good.indexOf('\n') + 1, good.indexOf("-----END"));
        Files.writeString(cert, "-----BEGIN CERTIFICATE-----\n" + body.substring(0, body.length() / 2) + "\n-----END CERTIFICATE-----\n",
                StandardCharsets.US_ASCII);
        GeneralSecurityException truncated = assertThrows(GeneralSecurityException.class, tls::reloadNow);
        assertFalse(truncated instanceof CertificateException, "a truncated certificate: " + truncated);
        Files.writeString(cert, "not a certificate\n", StandardCharsets.US_ASCII);
        GeneralSecurityException none = assertThrows(GeneralSecurityException.class, tls::reloadNow);
        assertFalse(none instanceof CertificateException, "no certificate: " + none);
        assertNotNull(tls.get(), "the context in use stays");
    }

    private static String resource(String name) throws Exception {
        try (InputStream in = TlsTest.class.getResourceAsStream(name)) {
            return new String(in.readAllBytes(), StandardCharsets.US_ASCII);
        }
    }
}
