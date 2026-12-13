package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import openrsc.gamedata.ServerConf;
import org.junit.jupiter.api.Test;

/**
 * client-render's copy of the client's definitions ({@code EntityHandler}) against the client's own source beside its
 * cache: each {@code loadX()} the copy keeps holds the same statements, compared token by token with comments and
 * layout left out. The copy reads its config from a field rather than the static {@code Config}, assigns an object's
 * id before the call that uses it rather than inside it, and leaves out the loaders and statements the renderer has no
 * use for.
 */
class ClientDefinitionsTest {

    private static final String ENTITY_HANDLER = "com/openrsc/client/entityhandling/EntityHandler.java";
    private static final Path COPY = Path.of("../client-render/src/main/java").resolve(ENTITY_HANDLER);

    /** The client's loaders of what the renderer never draws: spells, prayers, crowns, its GUI and projectiles. */
    private static final Set<String> NOT_COPIED =
            Set.of("loadSpellDefinitions", "loadPrayerDefinitions", "loadCrowns", "loadGUIParts", "loadProjectiles");

    /** Statements the copy leaves out: the bank note and certificate templates, which it makes from each item. */
    private static final List<String> STATEMENTS_NOT_COPIED = List.of("noteDef=", "certificateDef=");

    private static final Pattern LOADER = Pattern.compile("void(load\\w+)\\(\\)\\{");
    private static final Pattern LOAD = Pattern.compile("staticvoidload\\(booleanloadMembers\\)\\{");
    private static final Pattern CONSTRUCTOR =
            Pattern.compile("publicEntityHandler\\(Configconfig,booleanloadMembers\\)\\{");
    private static final Pattern LOADER_CALL = Pattern.compile("(load\\w+)\\(\\);");
    private static final Pattern ID_IN_CALL = Pattern.compile("(.*,)i=(\\d+)(\\)+)");

    /** Where the client's source is: the {@code src} beside the cache {@link ServerConf#clientCache} finds. */
    static Path clientSource() {
        return ServerConf.clientCache().resolveSibling("src").resolve(ENTITY_HANDLER);
    }

    @Test
    void theCopyKeepsTheClientsDefinitionsAsTheClientHasThem() throws Exception {
        String clientSource = normalize(Files.readString(clientSource()));
        String copySource = normalize(Files.readString(COPY));
        Map<String, List<String>> client = loaders(clientSource);
        Map<String, List<String>> copy = loaders(copySource);

        List<String> clientOrder = new ArrayList<>(calls(clientSource, LOAD));
        clientOrder.removeAll(NOT_COPIED);
        assertEquals(clientOrder, calls(copySource, CONSTRUCTOR), "the loaders in the order they run");

        Set<String> missing = new TreeSet<>(client.keySet());
        missing.removeAll(copy.keySet());
        assertEquals(new TreeSet<>(NOT_COPIED), missing, "the client's loaders the copy has not");
        Set<String> extra = new TreeSet<>(copy.keySet());
        extra.removeAll(client.keySet());
        assertEquals(Set.of(), extra, "loaders the copy has and the client has not");

        List<String> drift = new ArrayList<>();
        for (Map.Entry<String, List<String>> e : copy.entrySet()) {
            List<String> theirs = new ArrayList<>();
            for (String s : client.get(e.getKey())) {
                if (STATEMENTS_NOT_COPIED.stream().noneMatch(s::startsWith)) {
                    theirs.addAll(idBeforeTheCall(s));
                }
            }
            List<String> ours = e.getValue();
            int n = 0;
            while (n < theirs.size() && n < ours.size() && theirs.get(n).equals(ours.get(n))) {
                n++;
            }
            if (n < theirs.size() || n < ours.size()) {
                drift.add(e.getKey() + ", statement " + n + ":\n  client: " + at(theirs, n) + "\n  copy:   "
                        + at(ours, n));
            }
        }
        assertEquals(List.of(), drift, "statements the copy has otherwise than the client");
    }

    /** The loaders the method {@code start} opens calls, in order. */
    private static List<String> calls(String normalized, Pattern start) {
        Matcher m = start.matcher(normalized);
        if (!m.find()) {
            throw new IllegalStateException("no " + start.pattern());
        }
        int end = m.end();
        for (int depth = 1; depth > 0; end++) {
            char c = normalized.charAt(end);
            depth += c == '{' ? 1 : c == '}' ? -1 : 0;
        }
        List<String> out = new ArrayList<>();
        Matcher call = LOADER_CALL.matcher(normalized).region(m.end(), end);
        while (call.find()) {
            out.add(call.group(1));
        }
        return out;
    }

    private static String at(List<String> statements, int n) {
        return n < statements.size() ? statements.get(n) : "(none)";
    }

    /** {@code f(…, i = 1236)} as the copy writes it: {@code i = 1236; f(…, i)}. */
    private static List<String> idBeforeTheCall(String statement) {
        Matcher m = ID_IN_CALL.matcher(statement);
        return m.matches() ? List.of("i=" + m.group(2), m.group(1) + "i" + m.group(3)) : List.of(statement);
    }

    /**
     * The source without comments and without whitespace outside string and character literals, the static
     * {@code Config} read as the copy's {@code config}.
     */
    static String normalize(String java) {
        StringBuilder out = new StringBuilder(java.length());
        for (int i = 0; i < java.length(); i++) {
            char c = java.charAt(i);
            if (c == '"' || c == '\'') {
                int end = i + 1;
                while (java.charAt(end) != c) {
                    end += java.charAt(end) == '\\' ? 2 : 1;
                }
                out.append(java, i, end + 1);
                i = end;
            } else if (java.startsWith("//", i)) {
                int end = java.indexOf('\n', i);
                i = end < 0 ? java.length() : end;
            } else if (java.startsWith("/*", i)) {
                int end = java.indexOf("*/", i + 2);
                if (end < 0) {
                    throw new IllegalArgumentException("a comment without its end");
                }
                i = end + 1;
            } else if (!Character.isWhitespace(c)) {
                if (java.startsWith("Config.", i) && (i == 0 || !Character.isJavaIdentifierPart(java.charAt(i - 1)))) {
                    out.append('c');
                } else {
                    out.append(c);
                }
            }
        }
        return out.toString();
    }

    /** Each no-argument {@code loadX()}'s statements, split at {@code ;}, <code>{</code> and <code>}</code>. */
    static Map<String, List<String>> loaders(String normalized) {
        Map<String, List<String>> out = new LinkedHashMap<>();
        Matcher m = LOADER.matcher(normalized);
        while (m.find()) {
            List<String> statements = new ArrayList<>();
            StringBuilder s = new StringBuilder();
            int depth = 1;
            int i = m.end();
            for (; depth > 0; i++) {
                char c = normalized.charAt(i);
                if (c == '"' || c == '\'') {
                    int end = i + 1;
                    while (normalized.charAt(end) != c) {
                        end += normalized.charAt(end) == '\\' ? 2 : 1;
                    }
                    s.append(normalized, i, end + 1);
                    i = end;
                    continue;
                }
                depth += c == '{' ? 1 : c == '}' ? -1 : 0;
                if (c == ';' || c == '{' || c == '}') {
                    if (c != ';') {
                        s.append(c);
                    }
                    if (!s.isEmpty()) {
                        statements.add(s.toString());
                    }
                    s.setLength(0);
                } else {
                    s.append(c);
                }
            }
            statements.removeLast();
            out.put(m.group(1), statements);
            m.region(i, normalized.length());
        }
        return out;
    }
}
