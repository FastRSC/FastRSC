package fastrsc.content;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * Every behaviour change in the plugins is tracked: its comment carries the marker "a deliberate deviation (design §2,
 * Unn)", or its {@code D-} register row's name for a deviation that is no upstream bug, and {@code docs/content-port.md}
 * §5.6 has a row for it. The markers in the plugin sources, counted by file and
 * number, are the table's rows, both ways: a marked edit with no row fails, and so does a row with no marked edit.
 */
class HandEditsTest {

    private static final Pattern MARKER = Pattern.compile("deliberate deviation \\(design §2, (U\\d+|D-[a-z0-9-]+)\\)");
    private static final String SECTION = "### 5.6 ";

    @Test
    void theMarkedEditsAreTheTablesRows() throws IOException {
        Map<String, Integer> marked = marked(Path.of(System.getProperty("content.plugins")));
        Map<String, Integer> listed = listed(TestInputs.file("fastrsc.docs", "content-port.md"));
        assertFalse(marked.isEmpty(), "no marker found");
        assertEquals(listed, marked, "§5.6's rows (expected) against the markers in the sources (actual), by file and number");
    }

    /** Each marker in the sources under {@code root}, counted by the file's path below it and the marker's number. */
    private static Map<String, Integer> marked(Path root) throws IOException {
        Map<String, Integer> out = new TreeMap<>();
        List<Path> files;
        try (Stream<Path> s = Files.walk(root)) {
            files = s.filter(p -> p.toString().endsWith(".java")).toList();
        }
        for (Path f : files) {
            String file = root.relativize(f).toString().replace('\\', '/');
            for (String line : Files.readAllLines(f)) {
                Matcher m = MARKER.matcher(line);
                while (m.find()) {
                    out.merge(file + " " + m.group(1), 1, Integer::sum);
                }
            }
        }
        return out;
    }

    /** Each row of §5.6's table, counted by its file and number. */
    private static Map<String, Integer> listed(Path doc) throws IOException {
        Map<String, Integer> out = new TreeMap<>();
        boolean in = false;
        boolean found = false;
        for (String line : Files.readAllLines(doc)) {
            if (line.startsWith("#")) {
                in = line.startsWith(SECTION);
                found |= in;
                continue;
            }
            if (!in || !line.startsWith("| `")) {
                continue;
            }
            String[] cells = line.substring(2, line.length() - 2).split(" \\| ");
            String file = cells[0].replace("`", "");
            String number = cells[2].strip();
            assertTrue(number.matches("U\\d+|D-[a-z0-9-]+"), "a row's number: " + line);
            out.merge(file + " " + number, 1, Integer::sum);
        }
        assertTrue(found, "no section " + SECTION + "in " + doc);
        return out;
    }
}
