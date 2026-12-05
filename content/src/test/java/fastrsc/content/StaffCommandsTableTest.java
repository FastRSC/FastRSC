package fastrsc.content;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.staff.StaffCommands;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;

/**
 * The staff command switches' table ({@link StaffCommands}, a deliberate deviation (design §2, D-staff-commands)) against
 * the six staff plugins' sources: every name a branch of a plugin's {@code onCommand} chain takes is the table's under that
 * plugin, with its branch's key, and every name of the table is one a branch takes, so every key switches a real command.
 */
class StaffCommandsTableTest {

    private static final List<String> PLUGINS = List.of("PlayerModerator", "Moderator", "SuperModerator", "Admins", "Event",
            "Development");
    private static final Pattern CONDITION = Pattern.compile("(?:else\\s+)?if\\s*\\(([^{}]*?)\\)\\s*\\{", Pattern.DOTALL);
    private static final Pattern NAME = Pattern.compile("command(?:\\.toLowerCase\\(\\))?\\.(equalsIgnoreCase|startsWith|equals)\\(\"([^\"]+)\"\\)");
    /** This server's test command, gated on the test capability, which no deployment's conf switches. */
    private static final Set<String> TEST_COMMANDS = Set.of("follow");
    /** The one branch the table splits in two (Event.java:185). */
    private static final Map<String, String> SPLIT = Map.of("possessnpc", "possessnpc", "pnpc", "possessnpc", "posnpc", "possessnpc");

    /** Each plugin's branches in its chain's order: per branch its names, a prefix marked {@code ^}. */
    private static Map<String, List<List<String>>> branches() throws IOException {
        Path root = Path.of(System.getProperty("content.plugins")).resolve("authentic/commands");
        Map<String, List<List<String>>> out = new LinkedHashMap<>();
        for (String plugin : PLUGINS) {
            String src = Files.readString(root.resolve(plugin + ".java"));
            src = src.replaceAll("(?s)/\\*.*?\\*/", "").replaceAll("//[^\n]*", "");
            int start = src.indexOf("public void onCommand(");
            int open = src.indexOf('{', start);
            int depth = 0;
            int end = open;
            for (; end < src.length(); end++) {
                char c = src.charAt(end);
                depth += c == '{' ? 1 : c == '}' ? -1 : 0;
                if (depth == 0) {
                    break;
                }
            }
            List<List<String>> list = new ArrayList<>();
            Matcher m = CONDITION.matcher(src.substring(open, end));
            while (m.find()) {
                List<String> names = new ArrayList<>();
                Matcher n = NAME.matcher(m.group(1));
                while (n.find()) {
                    String name = n.group(2).toLowerCase(Locale.ROOT);
                    names.add(n.group(1).equals("startsWith") ? "^" + name : name);
                }
                if (!names.isEmpty() && !TEST_COMMANDS.contains(names.getFirst())) {
                    list.add(names);
                }
            }
            out.put(plugin, list);
        }
        return out;
    }

    @Test
    void everyNameABranchTakesIsTheTablesWithItsBranchsKey() throws IOException {
        Map<String, String> expected = new TreeMap<>();
        Map<String, String> actual = new TreeMap<>();
        int count = 0;
        for (Map.Entry<String, List<List<String>>> p : branches().entrySet()) {
            String plugin = StaffCommands.PLUGINS + p.getKey();
            for (List<String> branch : p.getValue()) {
                count++;
                String first = branch.getFirst().replace("^", "");
                String key = StaffCommands.keyOf(plugin, first);
                assertTrue(key != null, p.getKey() + "'s branch " + branch + " has no key");
                for (String name : branch) {
                    String n = name.replace("^", "");
                    // A name an earlier branch of the plugin takes stays that branch's (Event.java:197, :201).
                    expected.putIfAbsent(p.getKey() + " " + n, SPLIT.getOrDefault(p.getKey().equals("Event") ? n : "", key));
                    actual.put(p.getKey() + " " + n, StaffCommands.keyOf(plugin, n));
                    if (name.startsWith("^")) {
                        assertEquals(key, StaffCommands.keyOf(plugin, n + "x"), name + " takes every name it starts");
                    }
                }
            }
        }
        assertEquals(209, count, "the six plugins' branches (commands.md)");
        assertEquals(expected, actual);
        for (StaffCommands.Branch b : StaffCommands.BRANCHES) {
            for (String n : b.names()) {
                assertTrue(actual.containsKey(b.plugin() + " " + n), b.plugin() + " has no branch for ::" + n);
            }
        }
        for (String key : StaffCommands.KEYS) {
            assertTrue(StaffCommands.BRANCHES.stream().anyMatch(b -> b.key().equals(key) && actual.containsKey(b.plugin() + " " + key)
                    || b.key().equals(key) && b.names().contains(key)), key);
        }
    }
}
