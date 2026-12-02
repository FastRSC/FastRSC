package fastrsc.tools.deviations;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * The deviation markers in the repository's Java sources. A marker sits in the comment at the code that deviates, on
 * one line: "a deliberate deviation (design §2, U11)", or for several at one site "deliberate deviations (design §2,
 * U55, U86)"; each id is a row of {@code docs/deviations.tsv}. Any other line that says "deliberate deviation", or
 * breaks the phrase over two lines, is malformed.
 */
public final class Markers {

    private static final String ONE = "(?:U\\d+|D-[a-z0-9]+(?:-[a-z0-9]+)*)";
    public static final Pattern MARKER = Pattern.compile("[Dd]eliberate deviations? \\(design §2, (" + ONE + "(?:, " + ONE + ")*)\\)");
    private static final Pattern PHRASE = Pattern.compile("deliberate\\s+deviation", Pattern.CASE_INSENSITIVE);
    private static final Pattern BROKEN = Pattern.compile("deliberate\\s*$|^\\s*(?://|\\*)?\\s*deviations? \\(design", Pattern.CASE_INSENSITIVE);

    /** The checkers themselves, which spell the marker out. */
    private static final Set<String> SKIPPED = Set.of("tools/deviations/", "content/src/test/java/fastrsc/content/HandEditsTest.java");

    /**
     * One marker.
     *
     * @param file the source file, relative to the repository
     * @param test whether it is under a {@code src/test/java}
     */
    public record Marker(String file, int line, String id, boolean test) {}

    /** A line that says "deliberate deviation" but is no marker. */
    public record Malformed(String file, int line, String text) {}

    public record Scan(List<Marker> markers, List<Malformed> malformed) {}

    private Markers() {}

    public static Scan scan(Path repo) throws IOException {
        List<Marker> markers = new ArrayList<>();
        List<Malformed> malformed = new ArrayList<>();
        List<Path> files;
        try (Stream<Path> s = Files.walk(repo)) {
            files = s.filter(p -> p.toString().endsWith(".java"))
                .filter(p -> {
                    String r = rel(repo, p);
                    return (r.contains("/src/main/java/") || r.contains("/src/test/java/")) && !r.startsWith(".worktrees/")
                        && !r.contains("/build/") && SKIPPED.stream().noneMatch(r::startsWith);
                })
                .sorted().toList();
        }
        for (Path f : files) {
            String file = rel(repo, f);
            boolean test = file.contains("/src/test/java/");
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

    private static String rel(Path repo, Path p) {
        return repo.relativize(p).toString().replace('\\', '/');
    }
}
