package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.protocol.Reference;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Collections;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The data root tool assembles the corpora's reference files, the login pair and the operator's word files and sleep words
 * into an empty directory, with the manifest a live boot checks; it refuses a target that is not empty and any other jar.
 * The assembly itself needs the corpora's embedded jar ({@code -Pserver.referenceJar=<fastrsc-corpus/jars/b62470c93.jar>}).
 */
class DataRootToolTest {

    @TempDir
    Path dir;

    private final ByteArrayOutputStream out = new ByteArrayOutputStream();
    private final ByteArrayOutputStream err = new ByteArrayOutputStream();

    private int run(String... args) throws Exception {
        return DataRootTool.run(args, new PrintStream(out, true, StandardCharsets.UTF_8), new PrintStream(err, true, StandardCharsets.UTF_8));
    }

    private Path pair() throws Exception {
        Path pair = dir.resolve("pair");
        fastrsc.server.login.RsaKeyTool.generate(pair, fastrsc.server.login.RsaKeyTool.BITS, new java.security.SecureRandom());
        return pair;
    }

    @Test
    void a_target_that_is_not_empty_is_refused() throws Exception {
        Path target = Files.createDirectories(dir.resolve("root"));
        Files.writeString(target.resolve("connections.conf"), "db_type: sqlite\n");
        assertEquals(1, run("assemble", target.toString(), "--reference", dir.resolve("none.jar").toString(), "--rsa", pair().toString()));
        assertEquals(target + " is not empty: a data root is assembled into an empty directory\n", err.toString(StandardCharsets.UTF_8));
    }

    @Test
    void a_jar_other_than_the_corporas_is_refused_before_anything_is_written() throws Exception {
        Path jar = dir.resolve("other.jar");
        try (ZipOutputStream z = new ZipOutputStream(Files.newOutputStream(jar))) {
            z.putNextEntry(new ZipEntry("openrsc-reference.properties"));
            z.write(("git=" + DataRootManifest.SOURCE + "\n").getBytes(StandardCharsets.UTF_8));
            z.putNextEntry(new ZipEntry("data/connections.conf"));
            z.write("db_type: sqlite\n".getBytes(StandardCharsets.UTF_8));
        }
        Path target = dir.resolve("root");
        assertEquals(1, run("assemble", target.toString(), "--reference", jar.toString(), "--rsa", pair().toString()));
        assertTrue(err.toString(StandardCharsets.UTF_8).startsWith(jar + " has SHA-256 "), err.toString(StandardCharsets.UTF_8));
        assertFalse(Files.exists(target));
    }

    @Test
    void a_usage_error_exits_2() throws Exception {
        assertEquals(2, run());
        assertEquals(2, run("assemble", dir.resolve("root").toString(), "--reference", "x.jar"));
        assertEquals(2, run("assemble", dir.resolve("root").toString(), "--reference", "x.jar", "--rsa", "pair", "--words"));
        assertEquals(2, run("assemble", dir.resolve("root").toString(), "--reference", "x.jar", "--rsa", "pair", "--conf", "a.conf"));
        assertEquals(2, run("check", dir.resolve("root").toString()));
    }

    @Test
    void the_reference_files_the_pair_and_the_operators_files_are_assembled_and_listed() throws Exception {
        assumeTrue(Reference.jar() != null, "needs -Pserver.referenceJar=<fastrsc-corpus/jars/b62470c93.jar>");
        String reference = Reference.jar().toString();
        Path pair = pair();
        Path words = Files.createDirectories(dir.resolve("words"));
        Files.writeString(words.resolve("badwords.txt"), "darn\n");
        Files.writeString(words.resolve("goodwords.txt"), "darning\n");
        Path pictures = Files.createDirectories(dir.resolve("sleepwords"));
        Files.write(pictures.resolve("sleep_alpha_1.png"), new byte[] {1, 2});
        Files.write(pictures.resolve("sleep_beta_2.png"), new byte[] {3});
        Path target = dir.resolve("root");

        assertEquals(0, run("assemble", target.toString(), "--reference", reference, "--rsa", pair.toString(), "--words", words.toString(),
                "--sleepwords", pictures.toString()), err.toString(StandardCharsets.UTF_8));

        DataRootManifest m = DataRootManifest.read(target);
        assertEquals(DataRootManifest.SOURCE, m.source());
        assertEquals(DataRootManifest.JAR, m.jar());
        try (ZipFile z = new ZipFile(reference)) {
            List<? extends ZipEntry> conf = Collections.list(z.entries()).stream()
                    .filter(e -> !e.isDirectory() && e.getName().startsWith("data/conf/server/")).toList();
            assertEquals(126, conf.size());
            for (ZipEntry e : conf) {
                String path = e.getName().substring("data/".length());
                try (var in = z.getInputStream(e)) {
                    assertArrayEquals(in.readAllBytes(), Files.readAllBytes(target.resolve(path)), path);
                }
                assertEquals(DataRootManifest.sha256(target.resolve(path)), m.files().get(path), path);
            }
            for (String f : List.of("connections.conf", "globalrules.txt", "plugins.jar")) {
                try (var in = z.getInputStream(z.getEntry("data/" + f))) {
                    assertArrayEquals(in.readAllBytes(), Files.readAllBytes(target.resolve(f)), f);
                }
            }
            assertEquals(126 + 3 + 2 + 2, m.files().size(), m.files().keySet().toString());
        }
        for (String f : List.of("client.pem", "server.pem")) {
            assertArrayEquals(Files.readAllBytes(pair.resolve(f)), Files.readAllBytes(target.resolve(f)), f);
            assertTrue(m.files().containsKey(f), f);
        }
        assertEquals("rw-------", PosixFilePermissions.toString(Files.getPosixFilePermissions(target.resolve("server.pem"))));
        assertTrue(m.files().containsKey("conf/server/data/sleepwords/sleep_alpha_1.png"));
        assertTrue(m.files().containsKey("conf/server/data/sleepwords/sleep_beta_2.png"));
        assertEquals("darn\n", Files.readString(target.resolve("badwords.txt")));
        assertFalse(m.files().containsKey("badwords.txt"));
        assertFalse(Files.exists(target.resolve("alertwords.txt")));
        for (String f : List.of("default.conf", "uranium.conf", "database", "ipbans.txt", "ipmutes.txt")) {
            assertFalse(Files.exists(target.resolve(f)), f);
        }
        assertEquals("assembled " + target + " from the reference at " + DataRootManifest.SOURCE + ": 133 files listed in "
                + DataRootManifest.FILE + " (2 sleep words), the word files beside them\n", out.toString(StandardCharsets.UTF_8));
        LiveCheck.dataRoot(target);
    }
}
