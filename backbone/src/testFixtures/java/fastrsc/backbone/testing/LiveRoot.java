package fastrsc.backbone.testing;

import fastrsc.server.DataRootManifest;
import fastrsc.server.login.RsaKeyTool;
import fastrsc.testing.TestInputs;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.stream.Stream;

/**
 * A data root a live boot takes: every entry of a test's data root linked, but its login RSA pair, which may be the
 * reference's committed one and which {@code LiveCheck} refuses, replaced by a fresh pair, and its manifest
 * ({@code DataRootTool}'s) written again with that pair's lines. One per data root per JVM, so its worlds share one world
 * image; the links, the pair and the manifest go at the JVM's exit. The world files are left out, and deleted after each
 * test ({@link TestInputs#clearedAfterEachTest}), so each test's worlds start them empty.
 */
public final class LiveRoot {

    private static final List<String> NOT_LINKED = Stream.concat(Stream.of("client.pem", "server.pem", DataRootManifest.FILE, "logs"),
            TestInputs.WORLD_FILES.stream()).toList();
    private static final Map<Path, Path> ROOTS = new ConcurrentHashMap<>();

    private LiveRoot() {}

    public static Path of(Path dataRoot) {
        return ROOTS.computeIfAbsent(dataRoot.toAbsolutePath().normalize(), LiveRoot::make);
    }

    private static Path make(Path source) {
        try {
            Path into = Files.createTempDirectory("fastrsc-live-root");
            List<Path> made = new ArrayList<>();
            try (var entries = Files.list(source)) {
                for (Path e : entries.toList()) {
                    if (!NOT_LINKED.contains(e.getFileName().toString())) {
                        made.add(Files.createSymbolicLink(into.resolve(e.getFileName().toString()), e));
                    }
                }
            }
            RsaKeyTool.generate(into, RsaKeyTool.BITS, new SecureRandom());
            DataRootManifest manifest = DataRootManifest.read(source);
            if (manifest != null) {
                TreeMap<String, String> files = new TreeMap<>(manifest.files());
                for (String f : List.of("client.pem", "server.pem")) {
                    files.put(f, DataRootManifest.sha256(into.resolve(f)));
                }
                new DataRootManifest(manifest.source(), manifest.jar(), files).write(into);
            }
            Runtime.getRuntime().addShutdownHook(new Thread(() -> {
                try (var left = Files.list(into)) {
                    for (Path p : left.toList()) {
                        if (made.contains(p) || !Files.isDirectory(p, LinkOption.NOFOLLOW_LINKS)) {
                            Files.delete(p);
                        }
                    }
                    Files.delete(into);
                } catch (IOException ignored) {
                    // a world still writing there as the JVM goes; the temporary directory is the system's to clear
                }
            }));
            return TestInputs.clearedAfterEachTest(into);
        } catch (IOException | java.security.GeneralSecurityException e) {
            throw new UncheckedIOException(new IOException("could not make a live data root from " + source, e));
        }
    }
}
