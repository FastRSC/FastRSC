package fastrsc.server.protocol.custom;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import fastrsc.server.net.FrameReader;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Inbound.Op;
import fastrsc.server.protocol.ParseContext;
import java.io.IOException;
import java.lang.reflect.Array;
import java.lang.reflect.RecordComponent;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The map page's commands (docs/2026-11-24-world-map.md §7.8) against the custom parser: each case of the page's golden
 * fixture (web/frontend/src/world/play/commands.golden.json, which the page's encode.test.ts encodes to the same bytes)
 * read as a bot channel reads its DATA, the custom client's u16 frames in the clear, and parsed under the case's flags
 * into the records the fixture names.
 */
class MapCommandsGoldenTest {

    static final Path GOLDEN = Path.of("..", "web", "frontend", "src", "world", "play", "commands.golden.json");

    private record Context(boolean wantBankNotes, boolean wantDropX, boolean wantEquipmentTab) implements ParseContext {
        @Override
        public boolean loggedIn() {
            return true;
        }

        @Override
        public boolean duelDeclinable() {
            return true;
        }

        @Override
        public byte[] decryptRsa(byte[] block) {
            throw new UnsupportedOperationException();
        }
    }

    private record Packet(int opcode, byte[] payload, int length) {}

    @Test
    @SuppressWarnings("unchecked")
    void everyCommandParsesToTheRecordsTheFixtureNames() throws IOException {
        Map<String, Object> golden = (Map<String, Object>) new Json(Files.readString(GOLDEN)).value();
        Map<String, Object> flags = (Map<String, Object>) golden.get("flags");
        int checked = 0;
        for (Object o : (List<Object>) golden.get("cases")) {
            Map<String, Object> c = (Map<String, Object>) o;
            String name = (String) c.get("name");
            List<Object> inbound = (List<Object>) c.get("inbound");
            if (c.get("hex") == null) {
                assertEquals(0, inbound.size(), name);
                continue;
            }
            Map<String, Object> f = new LinkedHashMap<>(flags);
            if (c.get("flags") != null) {
                f.putAll((Map<String, Object>) c.get("flags"));
            }
            Context context = new Context(on(f, "bankNotes"), on(f, "dropX"), on(f, "equipmentTab"));
            byte[] bytes = HexFormat.of().parseHex((String) c.get("hex"));
            List<Packet> packets = new ArrayList<>();
            int[] wire = {0};
            FrameReader reader = new FrameReader();
            reader.markCustom();
            reader.feed(bytes, bytes.length, (opcode, payload, length, wireBytes, head) -> {
                packets.add(new Packet(opcode, payload, length));
                wire[0] += wireBytes;
            });
            assertEquals(bytes.length, wire[0], name + ": every byte a whole frame's");
            assertEquals(inbound.size(), packets.size(), name + ": the packets");
            for (int i = 0; i < packets.size(); i++) {
                Packet p = packets.get(i);
                Inbound record = Parser.parse(p.opcode(), p.payload(), p.length(), context);
                assertNotNull(record, name + ": packet " + i + " parses");
                check(name + "[" + i + "]", (Map<String, Object>) inbound.get(i), record);
                checked++;
            }
        }
        assertTrue(checked > 100, "the fixture's packets: " + checked);
    }

    private static boolean on(Map<String, Object> flags, String key) {
        return Boolean.TRUE.equals(flags.get(key));
    }

    private static void check(String where, Map<String, Object> want, Inbound record) {
        Map<String, RecordComponent> components = new LinkedHashMap<>();
        for (RecordComponent rc : record.getClass().getRecordComponents()) {
            components.put(rc.getName(), rc);
        }
        for (Map.Entry<String, Object> e : want.entrySet()) {
            RecordComponent rc = components.get(e.getKey());
            if (rc == null) {
                fail(where + ": " + record.getClass().getSimpleName() + " has no " + e.getKey());
            }
            Object actual;
            try {
                actual = rc.getAccessor().invoke(record);
            } catch (ReflectiveOperationException ex) {
                throw new AssertionError(ex);
            }
            Object expected = e.getKey().equals("op") ? Op.valueOf((String) e.getValue()) : e.getValue();
            same(where + "." + e.getKey(), expected, actual);
        }
    }

    @SuppressWarnings("unchecked")
    private static void same(String where, Object expected, Object actual) {
        if (expected == null) {
            assertNull(actual, where);
        } else if (expected instanceof Double d) {
            assertEquals(d.intValue(), actual, where);
        } else if (expected instanceof Map<?, ?> m) {
            Inbound.Point point = (Inbound.Point) actual;
            assertNotNull(point, where);
            same(where + ".x", m.get("x"), point.x());
            same(where + ".y", m.get("y"), point.y());
        } else if (expected instanceof List<?> list) {
            assertNotNull(actual, where);
            List<Object> items = new ArrayList<>();
            if (actual instanceof List<?> l) {
                items.addAll(l);
            } else {
                for (int i = 0; i < Array.getLength(actual); i++) {
                    items.add(Array.get(actual, i));
                }
            }
            assertEquals(list.size(), items.size(), where + ": the length");
            for (int i = 0; i < list.size(); i++) {
                same(where + "[" + i + "]", ((List<Object>) list).get(i), items.get(i));
            }
        } else {
            assertEquals(expected, actual, where);
        }
    }

    /** JSON as the fixture writes it: objects, arrays, strings, numbers (as doubles), booleans and null. */
    private static final class Json {
        private final String s;
        private int at;

        Json(String s) {
            this.s = s;
        }

        Object value() {
            space();
            char c = s.charAt(at);
            switch (c) {
                case '{' -> {
                    at++;
                    Map<String, Object> m = new LinkedHashMap<>();
                    space();
                    if (s.charAt(at) == '}') {
                        at++;
                        return m;
                    }
                    for (;;) {
                        space();
                        String key = string();
                        space();
                        expect(':');
                        m.put(key, value());
                        space();
                        if (s.charAt(at++) == '}') {
                            return m;
                        }
                    }
                }
                case '[' -> {
                    at++;
                    List<Object> l = new ArrayList<>();
                    space();
                    if (s.charAt(at) == ']') {
                        at++;
                        return l;
                    }
                    for (;;) {
                        l.add(value());
                        space();
                        if (s.charAt(at++) == ']') {
                            return l;
                        }
                    }
                }
                case '"' -> {
                    return string();
                }
                default -> {
                    for (String word : new String[] {"true", "false", "null"}) {
                        if (s.startsWith(word, at)) {
                            at += word.length();
                            return word.equals("null") ? null : Boolean.valueOf(word);
                        }
                    }
                    int from = at;
                    while (at < s.length() && "+-0123456789.eE".indexOf(s.charAt(at)) >= 0) {
                        at++;
                    }
                    return Double.valueOf(s.substring(from, at));
                }
            }
        }

        private String string() {
            expect('"');
            StringBuilder b = new StringBuilder();
            for (;;) {
                char c = s.charAt(at++);
                if (c == '"') {
                    return b.toString();
                }
                if (c != '\\') {
                    b.append(c);
                    continue;
                }
                char e = s.charAt(at++);
                switch (e) {
                    case 'n' -> b.append('\n');
                    case 't' -> b.append('\t');
                    case 'r' -> b.append('\r');
                    case 'b' -> b.append('\b');
                    case 'f' -> b.append('\f');
                    case 'u' -> {
                        b.append((char) Integer.parseInt(s.substring(at, at + 4), 16));
                        at += 4;
                    }
                    default -> b.append(e);
                }
            }
        }

        private void expect(char c) {
            if (s.charAt(at++) != c) {
                throw new IllegalStateException("expected " + c + " at " + (at - 1));
            }
        }

        private void space() {
            while (at < s.length() && Character.isWhitespace(s.charAt(at))) {
                at++;
            }
        }
    }
}
