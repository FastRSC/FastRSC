package fastrsc.tools.deviations;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * The grant of the hosted link's trusted extension (docs/self-hosted-bots.md §3.4, §3.8): in main code, of either
 * server, only the internal socket's acceptor and the hosts of an engine in the server's process or in memory make
 * one ({@code HostedWire.Trusted.grant()}, {@code wire::Trusted::grant()}), so that no launcher link's acceptor can
 * take the extension. Tests make their own.
 */
class TrustedGrantTest {

    /** The grant's makers in main code, by their path in the tree. */
    private static final Set<String> MAKERS = Set.of(
            "server/src/main/java/fastrsc/server/net/EngineSocket.java",
            "server/src/main/java/fastrsc/server/GameServer.java",
            "rust/server/src/net/engine_socket.rs",
            "rust/server/src/net/engine_inproc.rs");
    /** Where the grant is defined. */
    private static final Set<String> DEFINED = Set.of(
            "server/src/main/java/fastrsc/server/net/HostedWire.java",
            "rust/engine-link/src/wire.rs");
    /** A grant made, or the type renamed on its import, which would hide one. */
    private static final Pattern GRANT = Pattern.compile("Trusted\\s*(::|\\.)\\s*grant\\s*\\(|Trusted\\s+as\\s");
    /** A Rust file's own test module. */
    private static final Pattern TESTS = Pattern.compile("#\\[cfg\\(test\\)\\]\\s*mod\\s+\\w+\\s*\\{");
    private static final Set<String> SKIPPED = Set.of("build", "target", "node_modules", ".worktrees", "vendor", ".git");

    @Test
    void onlyTheInternalAcceptorAndTheEnginesHostsGrantTheExtension() throws IOException {
        Path repo = Path.of(System.getProperty("repo.root"));
        List<Path> sources = new ArrayList<>();
        try (Stream<Path> walk = Files.walk(repo)) {
            walk.filter(p -> {
                String n = p.getFileName().toString();
                return (n.endsWith(".java") || n.endsWith(".rs")) && repo.relativize(p).toString().indexOf('/') > 0;
            }).filter(p -> {
                for (Path part : repo.relativize(p)) {
                    if (SKIPPED.contains(part.toString())) {
                        return false;
                    }
                }
                return true;
            }).forEach(sources::add);
        }
        TreeSet<String> made = new TreeSet<>();
        TreeSet<String> elsewhere = new TreeSet<>();
        for (Path p : sources) {
            String rel = repo.relativize(p).toString();
            if (DEFINED.contains(rel) || test(repo, p)) {
                continue;
            }
            String text = Files.readString(p, StandardCharsets.UTF_8);
            if (rel.endsWith(".rs")) {
                // A test module in the file, which ends it.
                java.util.regex.Matcher tests = TESTS.matcher(text);
                if (tests.find()) {
                    text = text.substring(0, tests.start());
                }
            }
            if (!text.contains("Trusted") || !GRANT.matcher(text).find()) {
                continue;
            }
            (MAKERS.contains(rel) ? made : elsewhere).add(rel);
        }
        assertEquals(new TreeSet<String>(), elsewhere, "main code granting the trusted extension");
        assertEquals(new TreeSet<>(MAKERS), made, "the internal socket's acceptors and the engine's hosts, each granting it");
    }

    /**
     * Whether {@code p} is test code: Java under a {@code src/test} or {@code src/testFixtures} tree; Rust under a
     * {@code tests}, {@code benches}, {@code examples} or {@code fuzz} folder, a {@code tests.rs}, or a module its parent
     * declares under {@code cfg(test)}.
     */
    private static boolean test(Path repo, Path p) throws IOException {
        String rel = repo.relativize(p).toString();
        if (rel.endsWith(".java")) {
            return rel.contains("/src/test/") || rel.contains("/src/testFixtures/");
        }
        for (Path part : repo.relativize(p)) {
            if (Set.of("tests", "benches", "examples", "fuzz").contains(part.toString())) {
                return true;
            }
        }
        String name = p.getFileName().toString().replaceFirst("\\.rs$", "");
        if (name.equals("tests")) {
            return true;
        }
        Path dir = p.getParent();
        List<Path> parents = new ArrayList<>(List.of(dir.resolve("mod.rs"), dir.resolve("lib.rs"), dir.resolve("main.rs")));
        parents.add(dir.resolveSibling(dir.getFileName() + ".rs"));
        Pattern declared = Pattern.compile("#\\[cfg\\([^\\]]*\\btest\\b[^\\]]*\\)\\]\\s*(pub(\\([^)]*\\))?\\s+)?mod\\s+" + name + "\\s*;");
        for (Path parent : parents) {
            if (!parent.equals(p) && Files.isRegularFile(parent)
                    && declared.matcher(Files.readString(parent, StandardCharsets.UTF_8)).find()) {
                return true;
            }
        }
        return false;
    }
}
