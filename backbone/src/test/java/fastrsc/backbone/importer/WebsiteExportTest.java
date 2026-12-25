package fastrsc.backbone.importer;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.testing.TestInputs;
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
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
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
import org.bouncycastle.openpgp.PGPPublicKeyRingCollection;
import org.bouncycastle.openpgp.PGPSignature;
import org.bouncycastle.openpgp.PGPSignatureGenerator;
import org.bouncycastle.openpgp.operator.bc.BcPGPContentSignerBuilder;
import org.bouncycastle.openpgp.operator.bc.BcPGPKeyPair;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The website's export (design §9): only a signed inner zip is read, and its player imports with its metadata. */
class WebsiteExportTest {

    @TempDir
    Path dir;

    private static PGPKeyPair key() throws Exception {
        RSAKeyPairGenerator g = new RSAKeyPairGenerator();
        g.init(new RSAKeyGenerationParameters(BigInteger.valueOf(0x10001), new SecureRandom(), 2048, 80));
        return new BcPGPKeyPair(org.bouncycastle.bcpg.PublicKeyPacket.VERSION_4, PublicKeyAlgorithmTags.RSA_GENERAL, g.generateKeyPair(),
                new Date());
    }

    /** {@code data} as {@code gpg --sign} writes it: compressed, a one-pass signature, the literal data, the signature. */
    private static byte[] sign(PGPKeyPair key, byte[] data) throws Exception {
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

    private static byte[] zip(Map<String, byte[]> entries) throws IOException {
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

    /** An export as PlayerExportService writes one: the player's row with its sanctions reset, metadata beside it. */
    private Map<String, byte[]> inner(String muted) throws Exception {
        Path db = dir.resolve("playerdata.db");
        Files.deleteIfExists(db);
        ImporterTest.zezima(UpstreamFixture.create(db, true), 77);
        String metadata = "Server: cabbage\nTimestamp: 1731500000000\nMuted: " + muted + "\nBanned: 0\nOffences: 2\n"
                + "GPG Link: https://rsc.vet/openrsc-gpg-public-key-2023-02-16.key\n";
        Map<String, byte[]> files = new LinkedHashMap<>();
        files.put("playerdata.db", Files.readAllBytes(db));
        files.put("playerdata.sql", "INSERT INTO players ...".getBytes(StandardCharsets.UTF_8));
        files.put("metadata.txt", metadata.getBytes(StandardCharsets.UTF_8));
        return files;
    }

    private Path export(Map<String, byte[]> inner, byte[] gpg, Map<String, byte[]> outerOverrides) throws Exception {
        Map<String, byte[]> outer = new LinkedHashMap<>(inner);
        outer.putAll(outerOverrides);
        outer.put("data.zip.gpg", gpg);
        Path p = dir.resolve("cabbage-zezima-2024-11-13_12-00-00.zip");
        Files.write(p, zip(outer));
        return p;
    }

    @Test
    void reads_only_the_signed_inner_zip() throws Exception {
        PGPKeyPair key = key();
        Map<String, byte[]> inner = inner("0");
        Path p = export(inner, sign(key, zip(inner)),
                Map.of("metadata.txt", "Server: preservation\nTimestamp: 1\n".getBytes(StandardCharsets.UTF_8)));
        WebsiteExport.Contents c = WebsiteExport.read(p, id -> id == key.getKeyID() ? key.getPublicKey() : null);
        assertEquals("cabbage", c.server());
        assertEquals(1_731_500_000_000L, c.timestamp());
        assertEquals(new ImportPolicy.Sanctions("0", "0", 2), c.sanctions());
        assertArrayEquals(inner.get("playerdata.db"), c.playerdataDb());
        assertEquals(key.getKeyID(), c.signer());
    }

    @Test
    void a_tampered_or_untrusted_export_is_refused() throws Exception {
        PGPKeyPair key = key();
        Map<String, byte[]> inner = inner("0");
        byte[] signed = sign(key, zip(inner));
        java.util.function.LongFunction<org.bouncycastle.openpgp.PGPPublicKey> trusted =
                id -> id == key.getKeyID() ? key.getPublicKey() : null;
        Path untrusted = export(inner, signed, Map.of());
        WebsiteExport.Refused e = assertThrows(WebsiteExport.Refused.class, () -> WebsiteExport.read(untrusted, id -> null));
        assertTrue(e.getMessage().contains("not trusted"), e.getMessage());
        // The same message rewritten uncompressed still checks; with one bit of its data flipped it does not.
        assertEquals("cabbage", WebsiteExport.read(export(inner, rewrite(signed, false), Map.of()), trusted).server());
        Path tampered = export(inner, rewrite(signed, true), Map.of());
        e = assertThrows(WebsiteExport.Refused.class, () -> WebsiteExport.read(tampered, trusted));
        assertTrue(e.getMessage().contains("does not check"), e.getMessage());
    }

    /**
     * An export's zips hold at most 32 entries, and their entries together at most a hundred times the zip's bytes past
     * 1 MiB, and 64 MiB at most: a zip past either is refused before its signature is read.
     * A deliberate deviation (design §2, D-export-bounds).
     */
    @Test
    void a_zip_of_too_many_entries_or_inflating_too_far_is_refused() throws Exception {
        Map<String, byte[]> many = new LinkedHashMap<>();
        for (int i = 0; i < 33; i++) {
            many.put("e" + i, new byte[0]);
        }
        WebsiteExport.Refused e = assertThrows(WebsiteExport.Refused.class, () -> WebsiteExport.fromBytes(zip(many), id -> null));
        assertEquals("the zip holds more than 32 entries", e.getMessage());
        many.remove("e32");
        e = assertThrows(WebsiteExport.Refused.class, () -> WebsiteExport.fromBytes(zip(many), id -> null));
        assertEquals("no data.zip.gpg in the export", e.getMessage());

        byte[] bomb = zip(Map.of("zeros", new byte[8 << 20]));
        e = assertThrows(WebsiteExport.Refused.class, () -> WebsiteExport.fromBytes(bomb, id -> null));
        assertEquals("the zip's entries hold more than 1048576 bytes in all", e.getMessage());
        byte[] spread = zip(Map.of("a", new byte[600 << 10], "b", new byte[600 << 10]));
        e = assertThrows(WebsiteExport.Refused.class, () -> WebsiteExport.fromBytes(spread, id -> null));
        assertEquals("the zip's entries hold more than 1048576 bytes in all", e.getMessage());
        byte[] fits = zip(Map.of("a", new byte[1 << 20]));
        e = assertThrows(WebsiteExport.Refused.class, () -> WebsiteExport.fromBytes(fits, id -> null));
        assertEquals("no data.zip.gpg in the export", e.getMessage());

        assertEquals(1 << 20, WebsiteExport.inAll(10_000));
        assertEquals(100L * 400_000, WebsiteExport.inAll(400_000));
        assertEquals(64 << 20, WebsiteExport.inAll(16 << 20));
    }

    /** The signed message uncompressed: its one-pass signature, its data (one bit flipped if {@code flip}), its signature. */
    private static byte[] rewrite(byte[] signed, boolean flip) throws Exception {
        var f = new org.bouncycastle.openpgp.bc.BcPGPObjectFactory(signed);
        var cd = (org.bouncycastle.openpgp.PGPCompressedData) f.nextObject();
        var g = new org.bouncycastle.openpgp.bc.BcPGPObjectFactory(cd.getDataStream());
        var ops = (org.bouncycastle.openpgp.PGPOnePassSignatureList) g.nextObject();
        byte[] data = ((PGPLiteralData) g.nextObject()).getInputStream().readAllBytes();
        var sigs = (org.bouncycastle.openpgp.PGPSignatureList) g.nextObject();
        if (flip) {
            data[data.length / 2] ^= 1;
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ops.get(0).encode(out);
        try (OutputStream l = new PGPLiteralDataGenerator().open(out, PGPLiteralData.BINARY, "data.zip", data.length, new Date())) {
            l.write(data);
        }
        sigs.get(0).encode(out);
        return out.toByteArray();
    }

    /** The key the website signs with parses from the copy shipped beside the importer. */
    @Test
    void the_websites_key_is_shipped() throws Exception {
        PGPPublicKeyRingCollection keys = WebsiteExport.websiteKeys();
        assertNotNull(keys.getPublicKey(0x2E3225A88AD92DF1L));
        assertNotNull(WebsiteExport.trusting(keys).apply(0x2E3225A88AD92DF1L));
    }

    /** An export signed by gpg itself, as the website's gpg.php does: verified and imported, its metadata recorded. */
    @Test
    void a_gpg_signed_export_imports() throws Exception {
        TestInputs.require("gpg", Files.isExecutable(Path.of("/usr/bin/gpg")) || Files.isExecutable(Path.of("/bin/gpg")),
                "no /usr/bin/gpg or /bin/gpg: install GnuPG");
        Path home = Files.createDirectories(dir.resolve("gnupg"));
        Files.setPosixFilePermissions(home, java.nio.file.attribute.PosixFilePermissions.fromString("rwx------"));
        try {
            gpg(home, "--batch", "--passphrase", "", "--quick-gen-key", "Export Test <export@test.invalid>", "rsa2048", "sign", "never");
            Map<String, byte[]> inner = inner("-1");
            Path data = dir.resolve("data.zip");
            Files.write(data, zip(inner));
            gpg(home, "--batch", "--pinentry-mode", "loopback", "--passphrase", "", "--output", dir.resolve("data.zip.gpg").toString(),
                    "--sign", data.toString());
            Path pub = dir.resolve("pub.gpg");
            gpg(home, "--batch", "--output", pub.toString(), "--export");
            PGPPublicKeyRingCollection keys;
            try (var in = Files.newInputStream(pub)) {
                keys = WebsiteExport.keys(in);
            }
            Path p = export(inner, Files.readAllBytes(dir.resolve("data.zip.gpg")), Map.of());
            WebsiteExport.Contents c = WebsiteExport.read(p, WebsiteExport.trusting(keys));
            assertEquals(new ImportPolicy.Sanctions("0", "-1", 2), c.sanctions());

            String url = Pg.fresh();
            try (Deployment d = Fixtures.pg(url, "export import", Endpoint.Mode.STEPPED)) {
                ImportPolicy policy = ImportPolicy.builder().realms(Map.of("cabbage", Fixtures.KIMCHI)).build();
                Importer importer = new Importer(d, policy, ImporterTest.realms());
                ImportReport r = WebsiteExport.importInto(importer, c, dir, (cand, refused) -> refused == null ? "Zezima Two" : null);
                assertEquals(1, r.imported().size(), r.toString());
                assertEquals(List.of("website-export cabbage 77 Zezima 1731500000000 true kimchi 0 -1 2"), rows(d,
                        "SELECT i.source_kind, i.source_server, i.source_account, i.source_username, i.exported_ms, i.signed, r.name,"
                                + " i.source_banned, i.source_muted, i.source_offences FROM imports i JOIN realms r ON r.id = i.realm"));
                // The export's mute and offences are recorded and ignored, its name the one chosen.
                assertEquals(List.of("0"), rows(d, ImporterTest.SANCTIONED));
                assertEquals(List.of("Zezima Two Zezima"), rows(d, "SELECT username, former_name FROM accounts"));
                ImportReport again = WebsiteExport.importInto(importer, c, dir, NameChooser.OLD_NAME);
                assertEquals("repeat", again.entries().getFirst().hook(), again.toString());
                // Skill 19, the realm's twentieth.
                assertEquals(List.of("9 9 1200"), rows(d, "SELECT skill_cur[20], skill_max[20], skill_xp[20] FROM characters"));
            }
        } finally {
            new ProcessBuilder("gpgconf", "--homedir", home.toString(), "--kill", "all").start().waitFor(10, TimeUnit.SECONDS);
        }
    }

    /**
     * An export shaped as the website's are: every item with the durability upstream makes it with, a listing its seller
     * cancelled, and in the metadata a ban that ran out before the export. Only a durability upstream never makes is kept
     * aside; the cancelled listing has nothing left to sell, so it is kept aside, not carried, as the report says; the ban
     * is recorded and makes no sanction.
     */
    @Test
    void an_export_shaped_as_the_websites_imports_what_it_holds() throws Exception {
        PGPKeyPair key = key();
        Path db = dir.resolve("playerdata.db");
        UpstreamFixture.account(UpstreamFixture.create(db, true), 42, "Trader", ", email, login_date", ", 'trader@example.invalid', 1731400000",
                "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded, durability) VALUES (1, 10, 5000, 0, 0, 100),"
                        + " (2, 546, 3, 0, 0, 100), (3, 20, 1, 0, 0, 37)",
                "INSERT INTO invitems (playerID, itemID, slot) VALUES (42, 1, 0)",
                "INSERT INTO bank (playerID, itemID, slot) VALUES (42, 2, 0), (42, 3, 1)",
                "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, time, was_cancel)"
                        + " VALUES (546, 10, 10, 500, 42, 'Trader', '', 1, '1731400000', 1)",
                "INSERT INTO capped_experience (playerID, attack, mining) VALUES (42, 1731000000, 1731000001)",
                "INSERT INTO bankpresets (playerID, slot, inventory, equipment) VALUES (42, 1, X'" + PRESET[0] + "', X'" + PRESET[1] + "')");
        String metadata = "Server: coleslaw\nTimestamp: 1731500000000\nMuted: 0\nBanned: 1731400000000\nOffences: 0\n"
                + "GPG Link: https://rsc.vet/openrsc-gpg-public-key-2023-02-16.key\nGPG Archive Link: https://rsc.vet/export.gpg\n";
        Map<String, byte[]> inner = new LinkedHashMap<>();
        inner.put("playerdata.db", Files.readAllBytes(db));
        inner.put("playerdata.sql", "INSERT INTO players ...".getBytes(StandardCharsets.UTF_8));
        inner.put("metadata.txt", metadata.getBytes(StandardCharsets.UTF_8));
        WebsiteExport.Contents c = WebsiteExport.read(export(inner, sign(key, zip(inner)), Map.of()),
                id -> id == key.getKeyID() ? key.getPublicKey() : null);

        try (Deployment d = Fixtures.pg(Pg.fresh(), "export shape", Endpoint.Mode.STEPPED)) {
            ImportPolicy policy = ImportPolicy.builder().realms(Map.of("coleslaw", Fixtures.KIMCHI))
                    .market(new ImportPolicy.MarketDecision.Carry()).build();
            Importer importer = new Importer(d, policy, ImporterTest.realms());
            ImportReport r = WebsiteExport.importInto(importer, c, dir, NameChooser.OLD_NAME);
            ImportReport.Entry e = r.imported().getFirst();
            assertEquals(List.of("auction house: nothing on sale or uncollected; the source's 1 listings and 0 claims kept aside",
                    "kept aside: [capped_experience, itemstatuses.durability, auctions]"), e.warnings());
            assertEquals(List.of("itemstatuses.durability 20 37"), rows(d, "SELECT source_table, row_data->>'catalogID',"
                    + " row_data->>'durability' FROM import_leftovers WHERE source_table LIKE 'item%'"));
            assertEquals(List.of("0 10 5000", "2 546 3", "2 20 1"), rows(d, "SELECT container, item_id, amount FROM " + ImporterTest.ITEMS
                    + " t ORDER BY container, slot"));
            assertEquals(List.of("1 0 0 10 99 false", "1 1 4 62 1 false"), rows(d, "SELECT preset, container, slot, item_id, amount, noted"
                    + " FROM " + ImporterTest.PRESETS + " p ORDER BY preset, container, slot"));
            assertEquals(List.of(), rows(d, "SELECT a.realm, a.id FROM auctions a"));
            assertEquals(List.of("546 1 1"), rows(d, "SELECT row_data->>'itemid', row_data->>'sold-out', row_data->>'was_cancel'"
                    + " FROM import_leftovers WHERE source_table = 'auctions'"));
            assertEquals(List.of("1731400000000 0 0"), rows(d, "SELECT source_banned, source_muted, source_offences FROM imports"));
            assertEquals(List.of("0"), rows(d, ImporterTest.SANCTIONED));
            assertEquals("repeat", WebsiteExport.importInto(importer, c, dir, NameChooser.OLD_NAME).entries().getFirst().hook());
        }
    }

    /** A preset's bytes as upstream writes them: 99 coins to load, a dagger to wear. */
    private static final String[] PRESET = ImporterTest.presetHex(List.<int[]>of(new int[] {0, 10, 99, 0}), List.<int[]>of(new int[] {4, 62, 1, 0}))
            .split("/");

    /**
     * An export whose metadata holds a ban still in force at the export, a mute for good and offences: the player imports
     * as any other, no sanction made and no ban at the login, the report naming what was ignored.
     */
    @Test
    void an_export_banned_at_the_export_imports_with_no_sanction() throws Exception {
        PGPKeyPair key = key();
        Path db = dir.resolve("playerdata.db");
        UpstreamFixture.account(UpstreamFixture.create(db, true), 43, "Still Banned", "", "");
        String metadata = "Server: coleslaw\nTimestamp: 1731500000000\nMuted: -1\nBanned: 1731600000000\nOffences: 1\n";
        Map<String, byte[]> inner = new LinkedHashMap<>();
        inner.put("playerdata.db", Files.readAllBytes(db));
        inner.put("metadata.txt", metadata.getBytes(StandardCharsets.UTF_8));
        WebsiteExport.Contents c = WebsiteExport.read(export(inner, sign(key, zip(inner)), Map.of()),
                id -> id == key.getKeyID() ? key.getPublicKey() : null);
        try (Deployment d = Fixtures.pg(Pg.fresh(), "banned export", Endpoint.Mode.STEPPED)) {
            Importer importer = new Importer(d, ImportPolicy.builder().realms(Map.of("coleslaw", Fixtures.KIMCHI)).build(),
                    ImporterTest.realms());
            ImportReport r = WebsiteExport.importInto(importer, c, dir, NameChooser.OLD_NAME);
            assertEquals(ImportReport.Outcome.IMPORTED, r.entries().getFirst().outcome(), r.toString());
            assertEquals(List.of("ignored: banned 1731600000000, muted -1, offences 1"), r.entries().getFirst().warnings());
            assertEquals(List.of("0"), rows(d, ImporterTest.SANCTIONED));
            assertEquals(List.of("1731600000000 -1 1"), rows(d, "SELECT source_banned, source_muted, source_offences FROM imports"));
            fastrsc.backbone.WorldNode node = d.register(6, "Six", Fixtures.KIMCHI, false);
            try (fastrsc.backbone.store.PgCharacterStore store = new fastrsc.backbone.store.PgCharacterStore(node, Fixtures.defaults(), 1)) {
                assertEquals(0, store.loginData("still banned").join().orElseThrow().banned());
            } finally {
                node.close();
            }
        }
    }

    private static List<String> rows(Deployment d, String sql) throws Exception {
        List<String> out = new java.util.ArrayList<>();
        try (var c = d.db().connection(); var s = c.createStatement(); var rs = s.executeQuery(sql)) {
            int n = rs.getMetaData().getColumnCount();
            while (rs.next()) {
                List<String> row = new java.util.ArrayList<>();
                for (int i = 1; i <= n; i++) {
                    row.add(String.valueOf(rs.getObject(i)));
                }
                out.add(String.join(" ", row));
            }
            c.commit();
        }
        return out;
    }

    private static void gpg(Path home, String... args) throws Exception {
        List<String> cmd = new java.util.ArrayList<>(List.of("gpg", "--homedir", home.toString(), "--quiet"));
        cmd.addAll(List.of(args));
        Process p = new ProcessBuilder(cmd).redirectErrorStream(true).start();
        String out = new String(p.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
        if (!p.waitFor(120, TimeUnit.SECONDS) || p.exitValue() != 0) {
            throw new IllegalStateException("gpg " + String.join(" ", args) + " failed: " + out);
        }
    }
}
