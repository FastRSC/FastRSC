package fastrsc.server.net;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.cert.Certificate;
import java.security.cert.CertificateFactory;
import java.security.spec.PKCS8EncodedKeySpec;
import java.util.Base64;
import java.util.function.Supplier;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;

/**
 * The WebSocket port's TLS context: {@code SslContextBuilder.forServer(cert, key)} over a PEM X.509 chain and a PKCS#8
 * key, its first certificate within its validity (Server.java:1375-1391). Checked hourly, here as a connection arrives,
 * and loaded again when the later of the two files' modification times has moved (Server.java:477-490, :1342-1352); a
 * load that fails keeps the context in use (:1354-1372).
 */
public final class Tls implements Supplier<SSLContext> {

    private static final long CHECK_MS = 60 * 60 * 1000;

    private final Path cert;
    private final Path key;
    private volatile SSLContext context;
    private volatile long modified;
    private volatile long checked;

    private Tls(Path cert, Path key) {
        this.cert = cert;
        this.key = key;
    }

    /** The context of the two files; throws when they do not read as a chain and its key. */
    public static Tls load(Path cert, Path key) throws IOException, GeneralSecurityException {
        Tls t = new Tls(cert, key);
        t.reload();
        return t;
    }

    /**
     * {@code refreshWebsocketSSLContext} for a player (Server.java:1342-1398): the files loaded again whether or not they
     * changed, the context in use replaced; the first certificate's end of validity. A load that fails throws and keeps
     * the context in use.
     */
    public synchronized java.util.Date reloadNow() throws IOException, GeneralSecurityException {
        reload();
        Certificate first = CertificateFactory.getInstance("X.509").generateCertificates(new ByteArrayInputStream(Files.readAllBytes(cert)))
                .iterator().next();
        return ((java.security.cert.X509Certificate) first).getNotAfter();
    }

    private synchronized void reload() throws IOException, GeneralSecurityException {
        long m = lastModified();
        context = context(Files.readAllBytes(cert), Files.readAllBytes(key));
        modified = m;
        checked = System.currentTimeMillis();
    }

    private long lastModified() throws IOException {
        return Math.max(Files.getLastModifiedTime(cert).toMillis(), Files.getLastModifiedTime(key).toMillis());
    }

    @Override
    public SSLContext get() {
        long now = System.currentTimeMillis();
        if (now - checked >= CHECK_MS) {
            synchronized (this) {
                if (now - checked >= CHECK_MS) {
                    checked = now;
                    try {
                        if (lastModified() != modified) {
                            reload();
                        }
                    } catch (IOException | GeneralSecurityException e) {
                        // the context in use stays
                    }
                }
            }
        }
        return context;
    }

    /**
     * A chain that does not parse fails as {@code SslContextBuilder.keyManager(File, File, String)} fails on it, wrapped
     * (netty-all 4.1.33, called at Server.java:1376): no {@code CertificateException} reaches {@code ::reloadsslcert},
     * which then answers its generic lines (Moderator.java:1513-1517). Validity is tested after the parse, as upstream
     * tests it (Server.java:1384), and throws as it does.
     */
    static SSLContext context(byte[] certPem, byte[] keyPem) throws IOException, GeneralSecurityException {
        Certificate[] chain;
        try {
            chain = CertificateFactory.getInstance("X.509").generateCertificates(new ByteArrayInputStream(certPem))
                    .toArray(new Certificate[0]);
        } catch (java.security.cert.CertificateException e) {
            throw new GeneralSecurityException("the chain file does not contain valid certificates", e);
        }
        if (chain.length == 0) {
            throw new GeneralSecurityException("no certificate in the chain file");
        }
        ((java.security.cert.X509Certificate) chain[0]).checkValidity();
        PrivateKey pk = privateKey(der(keyPem, "PRIVATE KEY"), chain[0].getPublicKey().getAlgorithm());
        KeyStore ks = KeyStore.getInstance("PKCS12");
        ks.load(null, null);
        char[] pass = new char[0];
        ks.setKeyEntry("server", pk, pass, chain);
        KeyManagerFactory kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
        kmf.init(ks, pass);
        SSLContext c = SSLContext.getInstance("TLS");
        c.init(kmf.getKeyManagers(), null, null);
        return c;
    }

    private static PrivateKey privateKey(byte[] der, String algorithm) throws GeneralSecurityException {
        return KeyFactory.getInstance(algorithm).generatePrivate(new PKCS8EncodedKeySpec(der));
    }

    /** The base64 body of a PEM block of {@code label}. */
    private static byte[] der(byte[] pem, String label) throws GeneralSecurityException {
        String s = new String(pem, StandardCharsets.US_ASCII);
        String begin = "-----BEGIN " + label + "-----";
        String end = "-----END " + label + "-----";
        int from = s.indexOf(begin);
        int to = s.indexOf(end);
        if (from < 0 || to < from) {
            throw new GeneralSecurityException("no " + label + " block in the key file");
        }
        return Base64.getMimeDecoder().decode(s.substring(from + begin.length(), to));
    }
}
