package fastrsc.tools.deviations;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The deviation markers in the repository's sources: the Java modules' ({@code src/main/java}, {@code src/test/java})
 * and the Rust port's ({@code rust/**}{@code /*.rs}, its vendored crates left out). A marker sits in the comment at the
 * code that deviates, on one line: "a deliberate deviation (design §2, U11)", or for several at one site "deliberate
 * deviations (design §2, U55, U86)"; each id is a row of {@code docs/deviations.tsv}. Any other line that says
 * "deliberate deviation", or breaks the phrase over two lines, is malformed.
 *
 * <p>A Java marker is a test's under {@code src/test/java}; a Rust one is a test's in a crate's {@code tests},
 * {@code benches} or {@code fuzz} folder. A Rust marker in a source file's {@code #[cfg(test)]} module is a site's,
 * as every other marker of {@code src}.
 */
public final class Markers {

    private static final String ONE = "(?:U\\d+|D-[a-z0-9]+(?:-[a-z0-9]+)*)";
    public static final Pattern MARKER = Pattern.compile("[Dd]eliberate deviations? \\(design §2, (" + ONE + "(?:, " + ONE + ")*)\\)");
    private static final Pattern PHRASE = Pattern.compile("deliberate\\s+deviation", Pattern.CASE_INSENSITIVE);
    /** A line that ends at "deliberate", or opens with "deviation (design" after a Java or Rust comment's opening. */
    private static final Pattern BROKEN = Pattern.compile("deliberate\\s*$|^\\s*(?://[/!]?|/?\\*+)?\\s*deviations? \\(design",
        Pattern.CASE_INSENSITIVE);

    /** The folders the walk leaves out: worktrees, version control, and build output. */
    private static final Set<String> OUTSIDE = Set.of(".worktrees", ".git", "build", "target", "node_modules");

    /** The Rust port, and its vendored crates, which are not fastrsc's. */
    private static final String RUST = "rust/";
    private static final String VENDOR = "rust/vendor";

    /** The folders of a Rust crate whose sources are its tests. */
    private static final Set<String> RUST_TESTS = Set.of("tests", "benches", "fuzz");

    /** The checkers themselves, which spell the marker out. */
    private static final Set<String> SKIPPED = Set.of("tools/deviations/", "content/src/test/java/fastrsc/content/HandEditsTest.java");

    /**
     * One marker.
     *
     * @param file the source file, relative to the repository
     * @param test whether it is a test's: under a {@code src/test/java}, or a Rust crate's {@code tests}, {@code benches}
     *     or {@code fuzz}
     */
    public record Marker(String file, int line, String id, boolean test) {}

    /** A line that says "deliberate deviation" but is no marker. */
    public record Malformed(String file, int line, String text) {}

    public record Scan(List<Marker> markers, List<Malformed> malformed) {}

    private Markers() {}

    public static Scan scan(Path repo) throws IOException {
        List<Marker> markers = new ArrayList<>();
        List<Malformed> malformed = new ArrayList<>();
        List<Path> files = new ArrayList<>();
        Files.walkFileTree(repo, new SimpleFileVisitor<>() {
            @Override
            public FileVisitResult preVisitDirectory(Path dir, BasicFileAttributes attrs) {
                // Build output, which other tasks write as this one walks, holds no sources.
                return !dir.equals(repo) && (OUTSIDE.contains(dir.getFileName().toString()) || rel(repo, dir).equals(VENDOR))
                    ? FileVisitResult.SKIP_SUBTREE : FileVisitResult.CONTINUE;
            }

            @Override
            public FileVisitResult visitFile(Path p, BasicFileAttributes attrs) {
                String r = rel(repo, p);
                boolean java = r.endsWith(".java") && (r.contains("/src/main/java/") || r.contains("/src/test/java/"));
                boolean rust = r.startsWith(RUST) && r.endsWith(".rs");
                if ((java || rust) && SKIPPED.stream().noneMatch(r::startsWith)) {
                    files.add(p);
                }
                return FileVisitResult.CONTINUE;
            }
        });
        files.sort(null);
        for (Path f : files) {
            String file = rel(repo, f);
            boolean test = test(file);
            List<String> lines = Files.readAllLines(f, StandardCharsets.UTF_8);
            for (int n = 0; n < lines.size(); n++) {
                String line = lines.get(n);
                Matcher m = MARKER.matcher(line);
                String rest = line;
                while (m.find()) {
                    for (String id : m.group(1).split(", ")) {
                        markers.add(new Marker(file, n + 1, id, test));
                    }
                    rest = rest.replace(m.group(), "");
                }
                if (PHRASE.matcher(rest).find() || BROKEN.matcher(line).find() && line.toLowerCase(Locale.ROOT).contains("deviation")
                    && !MARKER.matcher(line).find()) {
                    malformed.add(new Malformed(file, n + 1, line.strip()));
                }
            }
        }
        return new Scan(markers, malformed);
    }

    /** Whether {@code file}, relative to the repository, is a test's source. */
    static boolean test(String file) {
        if (file.startsWith(RUST)) {
            String[] folders = file.split("/");
            for (int i = 0; i < folders.length - 1; i++) {
                if (RUST_TESTS.contains(folders[i])) {
                    return true;
                }
            }
            return false;
        }
        return file.contains("/src/test/java/");
    }

    private static String rel(Path repo, Path p) {
        return repo.relativize(p).toString().replace('\\', '/');
    }
}
