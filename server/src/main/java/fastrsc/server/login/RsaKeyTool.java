package fastrsc.server.login;

import java.io.IOException;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.GeneralSecurityException;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.SecureRandom;
import java.security.interfaces.RSAPublicKey;
import java.util.Base64;

/**
 * Makes a world's login RSA pair, as upstream makes one when its working directory has none (Crypto.java:94-119): 512
 * bits, {@code client.pem} the public half (X.509, {@code -----BEGIN PUBLIC KEY-----}) and {@code server.pem} the private
 * (PKCS#8, {@code -----BEGIN PRIVATE KEY-----}), base64 in lines of 64 (Crypto.java:155-165). The pair is fresh, from
 * {@link SecureRandom}; a file already there is never overwritten, and {@code server.pem} is made readable by its owner
 * only.
 *
 * <pre>
 * java -cp fastrsc-deployment.jar fastrsc.server.login.RsaKeyTool generate &lt;data root&gt; [bits]
 * java -cp fastrsc-deployment.jar fastrsc.server.login.RsaKeyTool show &lt;data root&gt;
 * </pre>
 *
 * Both print the public exponent and modulus, which the clients other than the custom one are built with (an rscplus
 * world file, a launcher's config, the 38 to 235 clients' parameters). The custom client is sent them in the server
 * configs. OpenSSL 3 refuses to read keys of 512 bits back, so {@code show} is how an operator reads them.
 */
public final class RsaKeyTool {

    /** Upstream's size (Crypto.java:105), which every legacy client takes. */
    public static final int BITS = 512;

    private RsaKeyTool() {}

    public static void main(String[] args) throws Exception {
        if (args.length >= 2 && args[0].equals("generate") && args.length <= 3) {
            Path dir = Path.of(args[1]);
            int bits = args.length == 3 ? Integer.parseInt(args[2]) : BITS;
            try {
                generate(dir, bits, new SecureRandom());
            } catch (FileAlreadyExistsException e) {
                System.err.println(e.getFile() + " exists already; a pair is never overwritten. Move it away to make another.");
                System.exit(1);
            }
            System.out.println("wrote " + dir.resolve("client.pem") + " and " + dir.resolve("server.pem") + " (" + bits + " bits)");
            show(dir);
            return;
        }
        if (args.length == 2 && args[0].equals("show")) {
            show(Path.of(args[1]));
            return;
        }
        System.err.println("usage: RsaKeyTool generate <data root> [bits] | show <data root>");
        System.exit(2);
    }

    /** A fresh pair of {@code bits} into {@code dir}'s {@code client.pem} and {@code server.pem}, neither of which may exist. */
    public static void generate(Path dir, int bits, SecureRandom random) throws IOException, GeneralSecurityException {
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(bits, random);
        KeyPair pair = g.generateKeyPair();
        Files.createDirectories(dir);
        Path server = dir.resolve("server.pem");
        Path client = dir.resolve("client.pem");
        if (Files.exists(client)) {
            throw new FileAlreadyExistsException(client.toString());
        }
        try {
            Files.createFile(server, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")));
        } catch (UnsupportedOperationException e) {
            Files.createFile(server);
        }
        Files.writeString(server, pem(pair.getPrivate().getEncoded(), "PRIVATE"), StandardCharsets.US_ASCII,
                StandardOpenOption.TRUNCATE_EXISTING);
        Files.writeString(client, pem(pair.getPublic().getEncoded(), "PUBLIC"), StandardCharsets.US_ASCII,
                StandardOpenOption.CREATE_NEW);
    }

    /** {@code Crypto.certToString}: the key's DER in base64, 64 characters a line. */
    static String pem(byte[] der, String type) {
        String b64 = Base64.getEncoder().encodeToString(der);
        StringBuilder out = new StringBuilder("-----BEGIN ").append(type).append(" KEY-----\n");
        for (int i = 0; i < b64.length(); i += 64) {
            out.append(b64, i, Math.min(b64.length(), i + 64)).append('\n');
        }
        return out.append("-----END ").append(type).append(" KEY-----\n").toString();
    }

    private static void show(Path dir) throws IOException {
        RsaKeys keys = RsaKeys.load(dir);
        RSAPublicKey pub = keys.publicKey();
        BigInteger modulus = pub.getModulus();
        System.out.println("bits     " + modulus.bitLength());
        System.out.println("exponent " + pub.getPublicExponent());
        System.out.println("modulus  " + modulus);
        System.out.println("modulus (hex) " + modulus.toString(16));
        if (RsaKeys.knownPublic(modulus) != null) {
            System.out.println("this pair is " + RsaKeys.knownPublic(modulus) + ": a live world refuses it");
        }
    }
}
