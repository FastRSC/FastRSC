package fastrsc.backbone.importer;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.util.Date;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;
import org.bouncycastle.bcpg.CompressionAlgorithmTags;
import org.bouncycastle.bcpg.HashAlgorithmTags;
import org.bouncycastle.bcpg.PublicKeyAlgorithmTags;
import org.bouncycastle.crypto.generators.RSAKeyPairGenerator;
import org.bouncycastle.crypto.params.RSAKeyGenerationParameters;
import org.bouncycastle.openpgp.PGPCompressedDataGenerator;
import org.bouncycastle.openpgp.PGPKeyPair;
import org.bouncycastle.openpgp.PGPLiteralData;
import org.bouncycastle.openpgp.PGPLiteralDataGenerator;
import org.bouncycastle.openpgp.PGPSignature;
import org.bouncycastle.openpgp.PGPSignatureGenerator;
import org.bouncycastle.openpgp.operator.bc.BcPGPContentSignerBuilder;
import org.bouncycastle.openpgp.operator.bc.BcPGPKeyPair;

/** Website exports for the tests outside this package: signed as the website signs them, one player each. */
public final class Exports {

    private Exports() {}

    /** A signing key of the tests' own. */
    public static PGPKeyPair key() throws Exception {
        RSAKeyPairGenerator g = new RSAKeyPairGenerator();
        g.init(new RSAKeyGenerationParameters(BigInteger.valueOf(0x10001), new SecureRandom(), 2048, 80));
        return new BcPGPKeyPair(org.bouncycastle.bcpg.PublicKeyPacket.VERSION_4, PublicKeyAlgorithmTags.RSA_GENERAL, g.generateKeyPair(),
                new Date());
    }

    /** The importer tests' realms ({@link ImporterTest#realms}). */
    public static Map<String, Importer.Realm> realms() {
        return ImporterTest.realms();
    }

    /** An upstream account seeded into an export's database, as the importer tests seed theirs. */
    @FunctionalInterface
    public interface Seed {
        void into(UpstreamDb db) throws Exception;
    }

    /** Zezima ({@link ImporterTest#zezima}) under upstream id {@code id}. */
    public static Seed zezima(int id) {
        return db -> ImporterTest.zezima(db, id);
    }

    /** One account named {@code username} with upstream id {@code id} and {@code extra} columns, as UpstreamFixture makes. */
    public static Seed account(int id, String username, String extraColumns, String extraValues, String... rows) {
        return db -> UpstreamFixture.account(db, id, username, extraColumns, extraValues, rows);
    }

    /** An export's outer zip: the seeded player's database, metadata.txt naming {@code server}, all signed by {@code key}. */
    public static byte[] export(Path dir, PGPKeyPair key, String server, Seed seed) throws Exception {
        Path db = Files.createTempFile(dir, "playerdata", ".db");
        Files.delete(db);
        seed.into(UpstreamFixture.create(db, true));
        String metadata = "Server: " + server + "\nTimestamp: 1731500000000\nMuted: 0\nBanned: 0\nOffences: 0\n";
        Map<String, byte[]> inner = new LinkedHashMap<>();
        inner.put("playerdata.db", Files.readAllBytes(db));
        inner.put("playerdata.sql", "INSERT INTO players ...".getBytes(StandardCharsets.UTF_8));
        inner.put("metadata.txt", metadata.getBytes(StandardCharsets.UTF_8));
        Files.delete(db);
        Map<String, byte[]> outer = new LinkedHashMap<>(inner);
        outer.put("data.zip.gpg", sign(key, zip(inner)));
        return zip(outer);
    }

    /** {@code data} as {@code gpg --sign} writes it: compressed, a one-pass signature, the literal data, the signature. */
    static byte[] sign(PGPKeyPair key, byte[] data) throws Exception {
        PGPSignatureGenerator sg = new PGPSignatureGenerator(new BcPGPContentSignerBuilder(PublicKeyAlgorithmTags.RSA_GENERAL,
                HashAlgorithmTags.SHA256), key.getPublicKey());
        sg.init(PGPSignature.BINARY_DOCUMENT, key.getPrivateKey());
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        PGPCompressedDataGenerator compressed = new PGPCompressedDataGenerator(CompressionAlgorithmTags.ZLIB);
        try (OutputStream c = compressed.open(out)) {
            sg.generateOnePassVersion(false).encode(c);
            PGPLiteralDataGenerator literal = new PGPLiteralDataGenerator();
            try (OutputStream l = literal.open(c, PGPLiteralData.BINARY, "data.zip", data.length, new Date())) {
                l.write(data);
            }
            sg.update(data);
            sg.generate().encode(c);
        }
        return out.toByteArray();
    }

    static byte[] zip(Map<String, byte[]> entries) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        try (ZipOutputStream z = new ZipOutputStream(b)) {
            for (Map.Entry<String, byte[]> e : entries.entrySet()) {
                z.putNextEntry(new ZipEntry(e.getKey()));
                z.write(e.getValue());
                z.closeEntry();
            }
        }
        return b.toByteArray();
    }
}
