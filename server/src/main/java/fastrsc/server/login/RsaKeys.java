package fastrsc.server.login;

import java.io.IOException;
import java.math.BigInteger;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.Base64;

/**
 * The login RSA pair from the data root: {@code client.pem} (public, X.509) and {@code server.pem}
 * (private, PKCS#8), as upstream reads them (Crypto.java:121-150). The custom client's password block
 * is textbook RSA under this pair (Crypto.java:89-92), and the config frame carries its exponent and
 * modulus. Upstream makes a 512-bit pair in its working directory when either file is missing
 * (Crypto.java:94-119); fastrsc refuses to boot instead, as a data root names the pair its clients
 * were built for.
 */
public record RsaKeys(RSAPublicKey publicKey, RSAPrivateKey privateKey) {

    /**
     * Pairs whose moduli are public, which no live world may serve: one whose private half is published decrypts every
     * player's password, and one that is another server's lets its clients log in here as there.
     */
    private static final java.util.Map<BigInteger, String> KNOWN = java.util.Map.of(
            new BigInteger("6894757675796196761125870832410526399746506818022581736410098621443603647622087021708033746370346527270891"
                    + "442784487359673772598845164118972387417695194437"),
            "the reference's committed dev-keys pair (fastrsc-reference server/dev-keys), whose private half is public",
            new BigInteger("7112866275597968156550007489163685737528267584779959617759901583041864787078477876689003422509099353805015"
                    + "177703670715380710894892460637136582066351659813"),
            "OpenRSC's own live key, committed in upstream's launcher (ConfigCreator.java:35, ClientLauncher.java:244)");

    /** What a known public pair is, or null for a modulus this list does not hold. */
    public static String knownPublic(BigInteger modulus) {
        return KNOWN.get(modulus);
    }

    public static RsaKeys load(Path dataRoot) throws IOException {
        for (String f : new String[] {"client.pem", "server.pem"}) {
            if (!Files.isRegularFile(dataRoot.resolve(f))) {
                throw new IOException("the data root " + dataRoot + " has no " + f + ": a world needs the login RSA pair,"
                        + " client.pem (public, X.509) and server.pem (private, PKCS#8)");
            }
        }
        try {
            KeyFactory rsa = KeyFactory.getInstance("RSA");
            RSAPublicKey pub = (RSAPublicKey) rsa.generatePublic(new X509EncodedKeySpec(pem(dataRoot.resolve("client.pem"))));
            RSAPrivateKey priv = (RSAPrivateKey) rsa.generatePrivate(new PKCS8EncodedKeySpec(pem(dataRoot.resolve("server.pem"))));
            return new RsaKeys(pub, priv);
        } catch (GeneralSecurityException e) {
            throw new IOException("unreadable RSA key pair in " + dataRoot, e);
        }
    }

    /** {@code client.pem} alone: the public half every client but the custom one is built with. */
    public static RSAPublicKey loadPublic(Path dataRoot) throws IOException {
        Path client = dataRoot.resolve("client.pem");
        if (!Files.isRegularFile(client)) {
            throw new IOException("the data root " + dataRoot + " has no client.pem, the login pair's public half (X.509)");
        }
        try {
            return (RSAPublicKey) KeyFactory.getInstance("RSA").generatePublic(new X509EncodedKeySpec(pem(client)));
        } catch (GeneralSecurityException e) {
            throw new IOException("unreadable RSA public key " + client, e);
        }
    }

    private static byte[] pem(Path file) throws IOException {
        String text = Files.readString(file)
                .replace("-----BEGIN PRIVATE KEY-----", "")
                .replace("-----END PRIVATE KEY-----", "")
                .replace("-----BEGIN PUBLIC KEY-----", "")
                .replace("-----END PUBLIC KEY-----", "");
        return Base64.getMimeDecoder().decode(text.strip());
    }

    public BigInteger exponent() {
        return publicKey.getPublicExponent();
    }

    public BigInteger modulus() {
        return publicKey.getModulus();
    }

    /**
     * {@code Crypto.decryptRSA}: textbook RSA, {@code c^d mod n}, as unsigned big-endian bytes. A key that carries its
     * primes is worked by the Chinese remainder theorem, the same value at about a quarter of the work.
     */
    public byte[] decrypt(byte[] block) {
        BigInteger c = new BigInteger(block);
        if (privateKey instanceof java.security.interfaces.RSAPrivateCrtKey k && crt(k)) {
            BigInteger p = k.getPrimeP();
            BigInteger q = k.getPrimeQ();
            BigInteger mp = c.mod(p).modPow(k.getPrimeExponentP(), p);
            BigInteger mq = c.mod(q).modPow(k.getPrimeExponentQ(), q);
            BigInteger h = k.getCrtCoefficient().multiply(mp.subtract(mq)).mod(p);
            return mq.add(h.multiply(q)).toByteArray();
        }
        return c.modPow(privateKey.getPrivateExponent(), privateKey.getModulus()).toByteArray();
    }

    /** Whether the key's primes are there and make its modulus. */
    private static boolean crt(java.security.interfaces.RSAPrivateCrtKey k) {
        BigInteger p = k.getPrimeP();
        BigInteger q = k.getPrimeQ();
        return p != null && q != null && p.signum() > 0 && q.signum() > 0 && k.getPrimeExponentP() != null
                && k.getPrimeExponentQ() != null && k.getCrtCoefficient() != null && p.multiply(q).equals(k.getModulus());
    }
}
