package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.jar.Attributes;
import java.util.jar.JarEntry;
import java.util.jar.JarOutputStream;
import java.util.jar.Manifest;
import javax.tools.ToolProvider;

/**
 * A server contract that runs no world, compiled into a jar of its own for a replay to load: the
 * calls a replay needs as no-ops, {@code init} keeping the data root in {@code root}, and whatever
 * else {@code members} declares (at least {@code digest()}).
 */
final class StubContract {

    private StubContract() {}

    static Path jar(Path dir, String name, String members) throws IOException {
        Path src = Files.createDirectories(dir.resolve("src-" + name + "/stub")).resolve("Contract.java");
        Files.writeString(src, """
                package stub;

                import java.nio.file.Files;
                import java.nio.file.Path;
                import java.util.Map;

                public class Contract {
                    private static Path root;

                    public static void init(String dataRoot, String logDir) {
                        root = Path.of(dataRoot);
                    }

                    public static Contract start(String conf, Map<String, String> overrides) {
                        return new Contract();
                    }

                    public int port() { return 0; }
                    public void hostExclusive(boolean on) {}
                    public int awaitAccepted(int clientPort, long timeoutMs) { return -1; }
                    public void wroteOn(int clientPort, long totalBytes) {}
                    public void closedOn(int clientPort) {}
                    public void initDigest() {}
                    public String dump() { return "{}"; }
                    public void seed(long seed) {}
                    public void stop() {}
                """ + members + "}\n");
        Path classes = Files.createDirectories(dir.resolve("classes-" + name));
        int rc = ToolProvider.getSystemJavaCompiler().run(null, null, null, "-d", classes.toString(), src.toString());
        assertEquals(0, rc, "javac");
        Manifest m = new Manifest();
        m.getMainAttributes().put(Attributes.Name.MANIFEST_VERSION, "1.0");
        m.getMainAttributes().putValue(TargetServer.CONTRACT_ATTRIBUTE, "stub.Contract");
        Path jar = dir.resolve(name + ".jar");
        try (JarOutputStream out = new JarOutputStream(Files.newOutputStream(jar), m)) {
            out.putNextEntry(new JarEntry("stub/Contract.class"));
            out.write(Files.readAllBytes(classes.resolve("stub/Contract.class")));
            out.closeEntry();
        }
        return jar;
    }
}
