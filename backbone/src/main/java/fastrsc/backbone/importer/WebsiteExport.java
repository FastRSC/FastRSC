package fastrsc.backbone.importer;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.LongFunction;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import org.bouncycastle.openpgp.PGPCompressedData;
import org.bouncycastle.openpgp.PGPException;
import org.bouncycastle.openpgp.PGPLiteralData;
import org.bouncycastle.openpgp.PGPMarker;
import org.bouncycastle.openpgp.PGPOnePassSignature;
import org.bouncycastle.openpgp.PGPOnePassSignatureList;
import org.bouncycastle.openpgp.PGPPublicKey;
import org.bouncycastle.openpgp.PGPPublicKeyRingCollection;
import org.bouncycastle.openpgp.PGPSignature;
import org.bouncycastle.openpgp.PGPSignatureList;
import org.bouncycastle.openpgp.PGPUtil;
import org.bouncycastle.openpgp.bc.BcPGPObjectFactory;
import org.bouncycastle.openpgp.bc.BcPGPPublicKeyRingCollection;
import org.bouncycastle.openpgp.operator.bc.BcPGPContentVerifierBuilderProvider;

/**
 * The OpenRSC website's character export (Website-Portal PlayerExportService.php:57-163): an outer zip of
 * {@code playerdata.db} (upstream-schema SQLite holding one player), {@code playerdata.sql}, {@code metadata.txt} and
 * {@code data.zip.gpg}, the last an attached binary OpenPGP signature ({@code gpg --sign}, PlayerExportService.php:135)
 * over an inner zip of the first three. Only the inner zip is trusted, once its signature checks against a trusted key;
 * the outer copies are unsigned and never read.
 */
public final class WebsiteExport {

    /**
     * What a zip entry or the signed data may hold before it is refused: about ninety times the largest export entry
     * seen (360 KiB). A deliberate deviation (design §2, D-export-bounds).
     */
    private static final int LIMIT = 32 << 20;
    /** The entries a zip may hold, directories counted: an export's outer zip holds four, its inner zip three. */
    private static final int MAX_ENTRIES = 32;
    /** What a zip's entries may hold in all. */
    private static final long MAX_IN_ALL = 64 << 20;
    /** What a zip's entries may hold in all for each byte of the zip, past {@link #RATIO_FLOOR}; an export's are about 11. */
    private static final long RATIO = 100;
    private static final long RATIO_FLOOR = 1 << 20;
    /** The website's signing key as it publishes it (rsc.vet/openrsc-gpg-public-key-2023-02-16.key). */
    private static final String WEBSITE_KEY = "export-signing-key-2023-02-16.gpg";

    private WebsiteExport() {}

    /** An export whose signature does not check, or that is not shaped as the website makes them. */
    public static final class Refused extends Exception {
        Refused(String why) {
            super(why);
        }

        Refused(String why, Throwable cause) {
            super(why, cause);
        }
    }

    /**
     * The signed inner zip's contents.
     *
     * @param metadata metadata.txt's lines by key: Server, Timestamp, Muted, Banned, Offences
     * @param signer the key id that signed it
     */
    public record Contents(byte[] playerdataDb, String playerdataSql, Map<String, String> metadata, long signer) {

        public String server() {
            return metadata.getOrDefault("Server", "");
        }

        /** Epoch milliseconds, when the export was made. */
        public long timestamp() {
            return Long.parseLong(metadata.getOrDefault("Timestamp", "0").trim());
        }

        /** The bans, mutes and offences the export's players row has reset to 0 (PlayerExportService.php:188). */
        public ImportPolicy.Sanctions sanctions() {
            return new ImportPolicy.Sanctions(metadata.getOrDefault("Banned", "0").trim(), metadata.getOrDefault("Muted", "0").trim(),
                    Integer.parseInt(metadata.getOrDefault("Offences", "0").trim()));
        }

        /** What the importer records as this export's source. */
        public Importer.Source source() {
            return Importer.Source.websiteExport(server(), timestamp(), sanctions());
        }
    }

    /** The keys the website signs with, as shipped beside this class. */
    public static PGPPublicKeyRingCollection websiteKeys() throws IOException {
        try (InputStream in = WebsiteExport.class.getResourceAsStream(WEBSITE_KEY)) {
            if (in == null) {
                throw new IOException(WEBSITE_KEY + " is not on the class path");
            }
            return keys(in);
        }
    }

    /** A key ring collection, binary or armoured. */
    public static PGPPublicKeyRingCollection keys(InputStream in) throws IOException {
        try {
            return new BcPGPPublicKeyRingCollection(PGPUtil.getDecoderStream(in));
        } catch (PGPException e) {
            throw new IOException("not an OpenPGP public key ring", e);
        }
    }

    /** {@code keys}' signing keys, by key id. */
    public static LongFunction<PGPPublicKey> trusting(PGPPublicKeyRingCollection keys) {
        return keys::getPublicKey;
    }

    /** Reads the export at {@code outerZip}: its signed inner zip, once the signature checks against {@code trusted}. */
    public static Contents read(Path outerZip, LongFunction<PGPPublicKey> trusted) throws IOException, Refused {
        return fromBytes(Files.readAllBytes(outerZip), trusted);
    }

    /** {@link #read} of an export handed over whole, as the admin API takes one. */
    public static Contents fromBytes(byte[] outerZip, LongFunction<PGPPublicKey> trusted) throws IOException, Refused {
        byte[] signed;
        try {
            signed = entries(outerZip).get("data.zip.gpg");
        } catch (java.util.zip.ZipException e) {
            throw new Refused("the export is not a zip", e);
        }
        if (signed == null) {
            throw new Refused("no data.zip.gpg in the export");
        }
        Verified v = verify(signed, trusted);
        Map<String, byte[]> inner = entries(v.data);
        for (String name : new String[] {"playerdata.db", "metadata.txt"}) {
            if (!inner.containsKey(name)) {
                throw new Refused("the signed zip has no " + name);
            }
        }
        Map<String, String> metadata = new LinkedHashMap<>();
        for (String line : new String(inner.get("metadata.txt"), StandardCharsets.UTF_8).split("\n")) {
            int colon = line.indexOf(':');
            if (colon > 0) {
                metadata.put(line.substring(0, colon).trim(), line.substring(colon + 1).trim());
            }
        }
        byte[] sql = inner.getOrDefault("playerdata.sql", new byte[0]);
        return new Contents(inner.get("playerdata.db"), new String(sql, StandardCharsets.UTF_8), metadata, v.signer);
    }

    private record Verified(byte[] data, long signer) {}

    /** An attached signature: one-pass signature, literal data, signature, optionally compressed, as gpg writes it. */
    static Verified verify(byte[] message, LongFunction<PGPPublicKey> trusted) throws IOException, Refused {
        try {
            BcPGPObjectFactory f = new BcPGPObjectFactory(PGPUtil.getDecoderStream(new ByteArrayInputStream(message)));
            Object o = f.nextObject();
            while (o instanceof PGPMarker) {
                o = f.nextObject();
            }
            if (o instanceof PGPCompressedData cd) {
                f = new BcPGPObjectFactory(cd.getDataStream());
                o = f.nextObject();
            }
            if (!(o instanceof PGPOnePassSignatureList ops) || ops.isEmpty()) {
                throw new Refused("data.zip.gpg is not an attached signature");
            }
            PGPOnePassSignature one = ops.get(0);
            PGPPublicKey key = trusted.apply(one.getKeyID());
            if (key == null) {
                throw new Refused("data.zip.gpg is signed by key " + Long.toHexString(one.getKeyID()).toUpperCase() + ", which is not trusted");
            }
            one.init(new BcPGPContentVerifierBuilderProvider(), key);
            if (!(f.nextObject() instanceof PGPLiteralData literal)) {
                throw new Refused("data.zip.gpg holds no signed data");
            }
            ByteArrayOutputStream data = new ByteArrayOutputStream();
            try (InputStream in = literal.getInputStream()) {
                byte[] buf = new byte[64 * 1024];
                for (int n; (n = in.read(buf)) >= 0; ) {
                    if (data.size() + n > LIMIT) {
                        throw new Refused("the signed data is larger than " + LIMIT + " bytes");
                    }
                    one.update(buf, 0, n);
                    data.write(buf, 0, n);
                }
            }
            if (!(f.nextObject() instanceof PGPSignatureList sigs) || sigs.isEmpty()) {
                throw new Refused("data.zip.gpg has no signature after its data");
            }
            PGPSignature sig = sigs.get(0);
            if (sig.getKeyID() != one.getKeyID() || !one.verify(sig)) {
                throw new Refused("the signature of data.zip.gpg does not check");
            }
            return new Verified(data.toByteArray(), one.getKeyID());
        } catch (PGPException e) {
            throw new Refused("data.zip.gpg could not be read as OpenPGP", e);
        }
    }

    /**
     * A zip's entries but its directories by name, each read whole up to the limit, at most {@link #MAX_ENTRIES} of
     * them, and all of them, directories included, together at most {@link #inAll} bytes.
     * A deliberate deviation (design §2, D-export-bounds).
     */
    private static Map<String, byte[]> entries(byte[] zip) throws IOException, Refused {
        long inAll = inAll(zip.length);
        Map<String, byte[]> out = new LinkedHashMap<>();
        int count = 0;
        long held = 0;
        try (ZipInputStream in = new ZipInputStream(new ByteArrayInputStream(zip))) {
            for (ZipEntry e; (e = in.getNextEntry()) != null; ) {
                if (++count > MAX_ENTRIES) {
                    throw new Refused("the zip holds more than " + MAX_ENTRIES + " entries");
                }
                // The entry, a directory's bytes too, is refused by the lower of its two bounds, wherever the reads fall.
                boolean ownBound = LIMIT <= inAll - held;
                long bound = ownBound ? LIMIT : inAll - held;
                ByteArrayOutputStream b = new ByteArrayOutputStream();
                byte[] buf = new byte[64 * 1024];
                for (int n; (n = in.read(buf)) >= 0; ) {
                    if (b.size() + n > bound) {
                        throw new Refused(ownBound ? e.getName() + " is larger than " + LIMIT + " bytes"
                                : "the zip's entries hold more than " + inAll + " bytes in all");
                    }
                    b.write(buf, 0, n);
                }
                held += b.size();
                if (!e.isDirectory()) {
                    out.put(e.getName(), b.toByteArray());
                }
            }
        }
        return out;
    }

    /** What the entries of a zip of {@code length} bytes may hold in all. */
    static long inAll(long length) {
        return Math.min(MAX_IN_ALL, Math.max(RATIO_FLOOR, RATIO * length));
    }

    /**
     * Imports the export's player through {@code importer}, under the importer's rules as a database's accounts are (one
     * import per source character, the export's bans, mutes and offences ignored, the name {@code names} chooses): the
     * signed SQLite database written to a file of its own under {@code scratch}, read, and removed.
     */
    public static ImportReport importInto(Importer importer, Contents export, Path scratch, NameChooser names)
            throws IOException, java.sql.SQLException {
        Path dir = Files.createTempDirectory(scratch, "export");
        Path db = dir.resolve("playerdata.db");
        try {
            Files.write(db, export.playerdataDb());
            try (UpstreamSchema src = UpstreamSchema.sqlite(db)) {
                return importer.importAll(src, export.source(), names);
            }
        } finally {
            Files.deleteIfExists(db);
            Files.deleteIfExists(dir);
        }
    }
}
