package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.lang.ref.WeakReference;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.jar.Attributes;
import java.util.jar.JarEntry;
import java.util.jar.JarOutputStream;
import java.util.jar.Manifest;
import javax.tools.ToolProvider;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class TargetServerTest {

    @TempDir
    Path dir;

    /** A jar of one class, {@code tiny.Contract}, with C1 init only; {@code contract} null leaves the attribute out. */
    private Path tinyJar(String name, String contract) throws IOException {
        return jar(name, contract, """
                package tiny;

                public class Contract {
                    public static void init(String dataRoot, String logDir) {}
                }
                """);
    }

    /** A jar of {@code tiny.Contract} compiled from {@code source}; {@code contract} null leaves the attribute out. */
    private Path jar(String name, String contract, String source) throws IOException {
        Path src = Files.createDirectories(dir.resolve("src/tiny")).resolve("Contract.java");
        Files.writeString(src, source);
        Path classes = Files.createDirectories(dir.resolve("classes-" + name));
        int rc = ToolProvider.getSystemJavaCompiler().run(null, null, null, "-d", classes.toString(), src.toString());
        assertEquals(0, rc, "javac");
        Manifest m = new Manifest();
        m.getMainAttributes().put(Attributes.Name.MANIFEST_VERSION, "1.0");
        if (contract != null) {
            m.getMainAttributes().putValue(TargetServer.CONTRACT_ATTRIBUTE, contract);
        }
        Path jar = dir.resolve(name);
        try (JarOutputStream out = new JarOutputStream(Files.newOutputStream(jar), m)) {
            try (var files = Files.walk(classes)) {
                for (Path f : files.filter(Files::isRegularFile).toList()) {
                    out.putNextEntry(new JarEntry(classes.relativize(f).toString().replace('\\', '/')));
                    out.write(Files.readAllBytes(f));
                    out.closeEntry();
                }
            }
        }
        return jar;
    }

    @Test
    void theManifestNamesTheContractClass() throws IOException {
        Path jar = tinyJar("declared.jar", "tiny.Contract");
        assertEquals("tiny.Contract", TargetServer.contractClass(jar));
        try (TargetServer t = TargetServer.load(jar, dir, dir, "rrec-tiny", false)) {
            List<String> expected = new ArrayList<>();
            for (TargetServer.Call c : TargetServer.CONTRACT) {
                if (!c.name().equals("init")) {
                    expected.add(c.id() + " " + c.name() + "/" + c.params());
                }
            }
            expected.add("C8 stop/0");
            assertEquals(expected, t.missing(), "only C1 init binds, on the class the manifest names");
        }
    }

    @Test
    void withoutTheAttributeTheReferenceContractIsLookedFor() throws IOException {
        Path jar = tinyJar("plain.jar", null);
        assertEquals(TargetServer.REFERENCE_CONTRACT, TargetServer.contractClass(jar));
        IllegalStateException e = assertThrows(IllegalStateException.class,
                () -> TargetServer.load(jar, dir, dir, "rrec-plain", false));
        assertTrue(e.getMessage().contains(TargetServer.REFERENCE_CONTRACT), e.getMessage());
    }

    /** A contract whose {@code start} throws what {@code body} throws, as {@code throws Exception}. */
    private Path throwingJar(String name, String body) throws IOException {
        return jar(name, "tiny.Contract", """
                package tiny;

                import java.util.Map;

                public class Contract {
                    public static void init(String dataRoot, String logDir) {}

                    public static Contract start(String conf, Map<String, String> overrides) throws Exception {
                        %s
                    }

                    public void stop() {}
                }
                """.formatted(body));
    }

    @Test
    void aStartFailureCarriesItsCauseChain() throws IOException {
        Path jar = throwingJar("chain.jar", "throw new java.io.IOException(\"no world\", new IllegalArgumentException(\"no conf \" + conf));");
        try (TargetServer t = TargetServer.load(jar, dir, dir, "rrec-chain", false)) {
            TargetServer.TargetException e = assertThrows(TargetServer.TargetException.class, () -> t.start("x.conf", Map.of()));
            assertEquals("start failed in the target: java.io.IOException: no world; caused by java.lang.IllegalArgumentException: no conf x.conf",
                    e.getMessage());
        }
    }

    @Test
    void aStartThatRunsOutSaysWhatRanOut() throws IOException {
        Path jar = throwingJar("oom.jar", "throw new OutOfMemoryError(\"Metaspace\");");
        try (TargetServer t = TargetServer.load(jar, dir, dir, "rrec-oom", false)) {
            TargetServer.TargetException e = assertThrows(TargetServer.TargetException.class, () -> t.start("x.conf", Map.of()));
            String d = Failures.describe(e);
            assertTrue(d.startsWith(TargetServer.TargetException.class.getName()
                    + ": start failed in the target: java.lang.OutOfMemoryError: Metaspace; ran out of metaspace (heap "), d);
            assertTrue(d.contains("target loaders: "), d);
        }
    }

    @Test
    void closeEndsAThreadTheJarLeftParkedAndTheLoaderGoes() throws IOException, InterruptedException {
        Path jar = jar("parked.jar", "tiny.Contract", """
                package tiny;

                import java.util.Map;
                import java.util.concurrent.LinkedBlockingQueue;

                public class Contract {
                    public static void init(String dataRoot, String logDir) {}

                    public static Contract start(String conf, Map<String, String> overrides) {
                        LinkedBlockingQueue<byte[]> out = new LinkedBlockingQueue<>();
                        Thread writer = Thread.ofVirtual().name("write-0").start(() -> {
                            try {
                                out.take();
                            } catch (InterruptedException e) {
                                // the host ends it
                            }
                        });
                        while (writer.getState() != Thread.State.WAITING) {
                            Thread.onSpinWait();
                        }
                        return new Contract();
                    }

                    public void stop() {}
                }
                """);
        TargetServer t = TargetServer.load(jar, dir, dir, "rrec-parked", false);
        t.start("x.conf", Map.of());
        t.stop();
        WeakReference<ClassLoader> loader = new WeakReference<>(t.loader());
        t.close();
        List<TargetServer.Leftover> left = t.leftovers();
        assertEquals(1, left.size(), left.toString());
        TargetServer.Leftover l = left.getFirst();
        assertEquals("write-0", l.thread());
        assertTrue(l.virtual());
        assertTrue(l.frame().startsWith("tiny.Contract.lambda$start$"), l.frame());
        assertTrue(l.ended(), "the interrupt ends the writer");
        t = null;
        for (int i = 0; i < 100 && loader.get() != null; i++) {
            System.gc();
            Thread.sleep(10);
        }
        assertNull(loader.get(), "nothing holds the closed loader: the parked thread kept it before close ended it");
    }
}
