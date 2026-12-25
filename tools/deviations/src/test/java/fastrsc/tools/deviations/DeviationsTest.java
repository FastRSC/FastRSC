package fastrsc.tools.deviations;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

/**
 * The deviation register ({@code docs/deviations.tsv}) against the code, the Java modules' and the Rust port's
 * ({@link Markers}): every marker names a row, every row's code carries its marker, every marked test is among its
 * row's tests and every test a row names exists, no line says "deliberate deviation" outside the marker's form,
 * {@code docs/deviations.md} is the register rendered, and the plugin sites of {@code docs/content-port.md} §5.6 are
 * the register's.
 */
class DeviationsTest {

    private static final String PLUGINS = "content/src/main/java/fastrsc/content/plugins/";
    /** A recording cited by its archive path: a repository's name before a backticked path, or rscplus's folder date. */
    private static final Pattern PATH = Pattern.compile("rscplus-(?:supplemental-)?replays `|\\d\\d-\\d\\d-2018 \\d\\d\\.\\d\\d");
    private static final Pattern SUMMARY_ROW = Pattern.compile("^\\| (U\\d+) \\|");
    private static final Pattern RECORDING = Pattern.compile("R-[0-9a-f]+");

    private static Path repo;
    private static List<Register.Row> rows;
    private static Markers.Scan scan;

    @BeforeAll
    static void read() throws IOException {
        repo = Path.of(System.getProperty("repo.root"));
        scan = Markers.scan(repo);
    }

    /** {@code name} of the design notes, the input {@code fastrsc.docs}: a test that reads one needs it. */
    private static Path doc(String name) {
        return TestInputs.file("fastrsc.docs", name);
    }

    /** The register's rows, {@code deviations.tsv} of the design notes. */
    private static synchronized List<Register.Row> rows() throws IOException {
        if (rows == null) {
            rows = Register.read(doc("deviations.tsv"));
        }
        return rows;
    }

    @Test
    void everyRowIsWellFormed() throws IOException {
        Set<String> ids = new HashSet<>();
        for (Register.Row r : rows()) {
            assertTrue(Register.ID.matcher(r.id()).matches(), "an id: " + r.id());
            assertTrue(ids.add(r.id()), "a second row " + r.id());
            assertTrue(Register.REASONS.containsKey(r.reason()), r.id() + ": a reason of " + Register.REASONS.keySet() + ", not " + r.reason());
            assertTrue(Register.VERDICTS.contains(r.verdict()), r.id() + ": a verdict of " + Register.VERDICTS + ", not " + r.verdict());
            assertTrue(Register.BOT.contains(r.botTag()), r.id() + ": a bot tag of " + Register.BOT + ", not " + r.botTag());
            assertTrue(r.bot().startsWith(r.botTag() + ": ") && !r.botNote().isBlank(),
                r.id() + ": the bot cell is its tag, \": \" and what the bot would notice: " + r.bot());
            for (String cell : List.of(r.title(), r.upstream(), r.fastrsc(), r.decided(), r.evidence(), r.corpus())) {
                assertTrue(!cell.isBlank(), r.id() + ": an empty cell");
                assertTrue(!cell.contains("TODO"), r.id() + ": a cell still to do: " + cell);
            }
            assertTrue(!PATH.matcher(r.evidence() + r.corpus() + r.fastrsc() + r.upstream()).find(),
                r.id() + ": a recording is cited by its ID, never by its path");
            Matcher m = RECORDING.matcher(r.evidence());
            while (m.find()) {
                assertTrue(m.group().length() == 10, r.id() + ": a recording ID is R- and eight hex digits: " + m.group());
            }
            boolean cites = RECORDING.matcher(r.evidence()).find();
            boolean none = r.evidence().startsWith("none: ");
            assertTrue(cites || none, r.id() + ": evidence cites recordings or says \"none: <why>\"");
            if (r.verdict().equals("supports") || r.verdict().equals("contradicts")) {
                assertTrue(cites, r.id() + ": a " + r.verdict() + " verdict cites the recordings");
            }
        }
    }

    @Test
    void noLineSaysDeliberateDeviationOutsideTheMarkersForm() {
        assertEquals(List.of(), scan.malformed(), "lines that say \"deliberate deviation\" without \"(design §2, <id>)\" on one line");
    }

    @Test
    void theCodesMarkersAreTheRowsSites() throws IOException {
        Set<String> ids = new HashSet<>(rows().stream().map(Register.Row::id).toList());
        Set<String> marked = new TreeSet<>();
        for (Markers.Marker m : scan.markers()) {
            assertTrue(ids.contains(m.id()), m.file() + ":" + m.line() + " marks " + m.id() + ", which has no row");
            if (!m.test()) {
                marked.add(m.id() + " " + m.file());
            }
        }
        Set<String> listed = new TreeSet<>();
        for (Register.Row r : rows()) {
            for (String site : r.siteList()) {
                assertTrue(Files.isRegularFile(repo.resolve(site)), r.id() + ": no file " + site);
                listed.add(r.id() + " " + site);
            }
        }
        assertEquals(listed, marked, "each row's code (expected) against the markers in the main sources (actual), by id and file");
    }

    /**
     * A row's test is a Java test, its class's simple name or its name after a package suffix with an optional
     * {@code #method}, or a Rust test, its file's path under {@code rust/} with an optional {@code #fn}: the file holds
     * that {@code fn}.
     */
    @Test
    void everyMarkedTestIsItsRowsAndEveryTestExists() throws IOException {
        List<String> tests;
        try (Stream<Path> s = Files.walk(repo)) {
            tests = s.map(p -> repo.relativize(p).toString().replace('\\', '/'))
                .filter(p -> p.contains("/src/test/java/") && p.endsWith(".java") && !p.startsWith(".worktrees/") && !p.contains("/build/"))
                .toList();
        }
        Map<String, Register.Row> byId = new TreeMap<>();
        rows().forEach(r -> byId.put(r.id(), r));
        for (Register.Row r : rows()) {
            for (String t : r.testList()) {
                if (Register.Row.rust(t)) {
                    String file = Register.Row.testFile(t);
                    assertTrue(file.endsWith(".rs") && Files.isRegularFile(repo.resolve(file)) && Markers.test(file),
                        r.id() + ": test " + t + " names no Rust test file");
                    if (t.contains("#")) {
                        String fn = t.substring(t.indexOf('#') + 1);
                        String source = Files.readString(repo.resolve(file), StandardCharsets.UTF_8);
                        assertTrue(Pattern.compile("\\bfn " + Pattern.quote(fn) + "\\b").matcher(source).find(),
                            r.id() + ": no fn " + fn + " in " + file);
                    }
                    continue;
                }
                String cls = Register.Row.testFile(t);
                String suffix = "/" + cls.replace('.', '/') + ".java";
                List<String> found = tests.stream().filter(p -> p.endsWith(suffix)).toList();
                assertEquals(1, found.size(), r.id() + ": test " + t + " names " + found.size() + " test files: " + found);
                if (t.contains("#")) {
                    String method = t.substring(t.indexOf('#') + 1);
                    String source = Files.readString(repo.resolve(found.getFirst()), StandardCharsets.UTF_8);
                    assertTrue(Pattern.compile("\\b" + Pattern.quote(method) + "\\s*\\(").matcher(source).find(),
                        r.id() + ": no method " + method + " in " + found.getFirst());
                }
            }
        }
        List<String> unlisted = new ArrayList<>();
        for (Markers.Marker m : scan.markers()) {
            if (!m.test()) {
                continue;
            }
            Register.Row r = byId.get(m.id());
            boolean listed = r != null && r.testList().stream()
                .anyMatch(t -> Register.Row.rust(t)
                    ? m.file().equals(Register.Row.testFile(t))
                    : m.file().endsWith("/" + Register.Row.testFile(t).replace('.', '/') + ".java"));
            if (!listed) {
                unlisted.add(m.file() + ":" + m.line() + " " + m.id());
            }
        }
        assertEquals(List.of(), unlisted, "marked tests their rows do not name");
    }

    @Test
    void theMarkdownIsTheRegisterRendered() throws IOException {
        String template = Files.readString(repo.resolve("tools/deviations/deviations.md.in"), StandardCharsets.UTF_8);
        String committed = Files.readString(doc("deviations.md"), StandardCharsets.UTF_8);
        assertEquals(Render.render(rows(), template), committed, "docs/deviations.md is stale: run ./gradlew :deviations:render");
    }

    /**
     * {@code docs/content-port.md} §5.6 lists every hand edit of the plugins, codemod output, one row per site: its
     * file under {@value #PLUGINS} and its U-number. Each is a site of that number's row here, and each plugin site here
     * is in §5.6.
     */
    @Test
    void contentPortsHandEditsAreTheRegistersPluginSites() throws IOException {
        Path port = doc("content-port.md");
        Set<String> listed = new TreeSet<>();
        boolean in = false;
        boolean found = false;
        for (String line : Files.readAllLines(port, StandardCharsets.UTF_8)) {
            if (line.startsWith("#")) {
                in = line.startsWith("### 5.6 ");
                found |= in;
                continue;
            }
            if (in && line.startsWith("| `")) {
                String[] cells = line.substring(2, line.length() - 2).split(" \\| ");
                listed.add(cells[2].strip() + " " + PLUGINS + cells[0].replace("`", ""));
            }
        }
        Set<String> plugins = new TreeSet<>();
        for (Register.Row r : rows()) {
            for (String site : r.siteList()) {
                if (site.startsWith(PLUGINS)) {
                    plugins.add(r.id() + " " + site);
                }
            }
        }
        if (!found) {
            assertEquals(Set.of(), Set.of(), "no §5.6 yet");
            return;
        }
        assertEquals(listed, plugins, "content-port.md §5.6 (expected) against the register's plugin sites (actual), by id and file");
    }

    /**
     * The summary of docs/upstream-bugs.md says of each bug what fastrsc does: a bug the register holds is not one it
     * keeps, and one it says fastrsc fixes or refuses is a row of the register.
     */
    @Test
    void upstreamBugsSummaryAgreesWithTheRegister() throws IOException {
        Set<String> ids = new HashSet<>();
        for (Register.Row r : rows()) {
            ids.add(r.id());
        }
        List<String> wrong = new ArrayList<>();
        boolean in = false;
        int seen = 0;
        for (String line : Files.readAllLines(doc("upstream-bugs.md"), StandardCharsets.UTF_8)) {
            if (line.startsWith("## ")) {
                in = line.equals("## Summary");
                continue;
            }
            Matcher m = SUMMARY_ROW.matcher(line);
            if (!in || !m.find()) {
                continue;
            }
            seen++;
            String id = m.group(1);
            String cell = line.substring(line.lastIndexOf(" | ") + 3, line.length() - 1).strip();
            boolean kept = cell.equals("keeps") || cell.startsWith("keeps (") || cell.startsWith("keeps the behaviour")
                    || cell.startsWith("n/a") || cell.equals("not modelled");
            boolean fixed = cell.startsWith("fixes") || cell.startsWith("refuses");
            if (ids.contains(id) && kept) {
                wrong.add(id + " is a register row, and the summary says: " + cell);
            }
            if (!ids.contains(id) && fixed) {
                wrong.add(id + " is no register row, and the summary says: " + cell);
            }
        }
        assertTrue(seen > 100, "the summary's rows were read: " + seen);
        assertEquals(List.of(), wrong, "docs/upstream-bugs.md's summary against docs/deviations.tsv");
    }
}
