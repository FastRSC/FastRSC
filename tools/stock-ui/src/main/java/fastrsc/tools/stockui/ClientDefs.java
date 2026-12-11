package fastrsc.tools.stockui;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/**
 * {@code entities.json}: the NPCs, scenery and boundaries as the OpenRSC client's own {@code EntityHandler} defines them,
 * which the map's world menus are built from when the page plays (docs/2026-11-24-world-map.md §7.8): each one's name,
 * description and commands, an NPC's combat stats and whether it is attackable, a scenery's size. Loaded with every flag
 * below off, then once with each on alone: {@code flags} holds what each changes, field by field, and the bake checks
 * that all of them laid over the base give what the client defines with all of them on.
 *
 * <pre>
 * {"npcs": [[name, description, command1, command2 or null, attackable, attack, strength, defense, hits], ...],
 *  "objects": [[name, description, command1, command2, width, height], ...],
 *  "doors": [[name, description, command1, command2], ...],
 *  "flags": {"rightClickBank": {"npcs": {"95": {"2": "Bank"}}, ...}, ...}}
 * </pre>
 */
final class ClientDefs {

    /** The page's flag names (web/frontend's stock/model.ts ClientFlags) to the client's Config fields. */
    private static final Map<String, String> FLAGS = new LinkedHashMap<>();

    static {
        FLAGS.put("rightClickBank", "S_RIGHT_CLICK_BANK");
        FLAGS.put("rightClickTrade", "S_RIGHT_CLICK_TRADE");
        FLAGS.put("spawnAuctionNpcs", "S_SPAWN_AUCTION_NPCS");
        FLAGS.put("openpkPoints", "S_WANT_OPENPK_POINTS");
        FLAGS.put("improvedItemObjectNames", "S_IMPROVED_ITEM_OBJECT_NAMES");
        FLAGS.put("leftclickWebs", "S_WANT_LEFTCLICK_WEBS");
        FLAGS.put("batchProgression", "S_BATCH_PROGRESSION");
    }

    private static final List<String> KINDS = List.of("npcs", "objects", "doors");

    private ClientDefs() {}

    static void bake(List<URL> client, Path out) throws Exception {
        Map<String, List<List<Object>>> base = load(client, List.of());
        StringBuilder json = new StringBuilder("{");
        for (String kind : KINDS) {
            json.append(json.length() > 1 ? "," : "").append(quote(kind)).append(":[");
            List<List<Object>> rows = base.get(kind);
            for (int i = 0; i < rows.size(); i++) {
                json.append(i > 0 ? "," : "").append('[');
                List<Object> row = rows.get(i);
                for (int f = 0; f < row.size(); f++) {
                    json.append(f > 0 ? "," : "").append(value(row.get(f)));
                }
                json.append(']');
            }
            json.append(']');
        }
        Map<String, List<List<Object>>> all = copy(base);
        json.append(",\"flags\":{");
        int flag = 0;
        for (String name : FLAGS.keySet()) {
            Map<String, List<List<Object>>> on = load(client, List.of(FLAGS.get(name)));
            json.append(flag++ > 0 ? "," : "").append(quote(name)).append(":{");
            int kinds = 0;
            for (String kind : KINDS) {
                List<List<Object>> b = base.get(kind);
                List<List<Object>> o = on.get(kind);
                if (b.size() != o.size()) {
                    throw new IllegalStateException(name + " changes how many " + kind + " the client defines");
                }
                StringBuilder rows = new StringBuilder();
                for (int i = 0; i < b.size(); i++) {
                    StringBuilder fields = new StringBuilder();
                    for (int f = 0; f < b.get(i).size(); f++) {
                        Object v = o.get(i).get(f);
                        if (Objects.equals(b.get(i).get(f), v)) {
                            continue;
                        }
                        fields.append(fields.isEmpty() ? "" : ",").append(quote(String.valueOf(f))).append(':')
                                .append(value(v));
                        all.get(kind).get(i).set(f, v);
                    }
                    if (!fields.isEmpty()) {
                        rows.append(rows.isEmpty() ? "" : ",").append(quote(String.valueOf(i))).append(":{")
                                .append(fields).append('}');
                    }
                }
                if (!rows.isEmpty()) {
                    json.append(kinds++ > 0 ? "," : "").append(quote(kind)).append(":{").append(rows).append('}');
                }
            }
            json.append('}');
        }
        json.append("}}\n");
        if (!all.equals(load(client, List.copyOf(FLAGS.values())))) {
            throw new IllegalStateException("the flags' changes do not compose: one flag's change depends on another's");
        }
        Files.writeString(out.resolve("entities.json"), json.toString());
    }

    /** The definitions with the Config fields {@code on} set and every other of {@link #FLAGS} off. */
    private static Map<String, List<List<Object>>> load(List<URL> client, List<String> on) throws Exception {
        try (URLClassLoader loader = new URLClassLoader(client.toArray(URL[]::new), ClassLoader.getPlatformClassLoader())) {
            Class<?> config = loader.loadClass("orsc.Config");
            for (String field : FLAGS.values()) {
                config.getField(field).setBoolean(null, on.contains(field));
            }
            Class<?> handler = loader.loadClass("com.openrsc.client.entityhandling.EntityHandler");
            for (String m : List.of("loadNpcDefinitions1", "loadNpcDefinitions2", "loadNPCDefinitions3",
                    "loadNpcDefinitions4", "loadDoorDefinitions", "loadGameObjectDefinitionsA",
                    "loadGameObjectDefinitionsB")) {
                invoke(handler, m);
            }
            Map<String, List<List<Object>>> defs = new LinkedHashMap<>();
            List<List<Object>> npcs = new ArrayList<>();
            for (Object n : (List<?>) field(handler, "npcs")) {
                npcs.add(new ArrayList<>(List.of(call(n, "getName"), call(n, "getDescription"), call(n, "getCommand1"),
                        call(n, "getCommand2"), call(n, "isAttackable"),
                        call(n, "getAtt"), call(n, "getStr"), call(n, "getDef"), call(n, "getHits"))));
            }
            defs.put("npcs", npcs);
            List<List<Object>> objects = new ArrayList<>();
            for (Object o : (List<?>) field(handler, "objects")) {
                objects.add(new ArrayList<>(List.of(call(o, "getName"), call(o, "getDescription"),
                        call(o, "getCommand1"), call(o, "getCommand2"), call(o, "getWidth"), call(o, "getHeight"))));
            }
            defs.put("objects", objects);
            List<List<Object>> doors = new ArrayList<>();
            for (Object d : (List<?>) field(handler, "doors")) {
                doors.add(new ArrayList<>(List.of(call(d, "getName"), call(d, "getDescription"), call(d, "getCommand1"),
                        call(d, "getCommand2"))));
            }
            defs.put("doors", doors);
            return defs;
        }
    }

    /** A definition's null (an NPC's command2 of none): JSON's null. */
    private static final Object NULL = new Object() {
        @Override
        public String toString() {
            return "null";
        }
    };

    private static Map<String, List<List<Object>>> copy(Map<String, List<List<Object>>> defs) {
        Map<String, List<List<Object>>> out = new LinkedHashMap<>();
        defs.forEach((k, rows) -> {
            List<List<Object>> c = new ArrayList<>();
            for (List<Object> r : rows) {
                c.add(new ArrayList<>(r));
            }
            out.put(k, c);
        });
        return out;
    }

    private static String value(Object v) {
        if (v == NULL) {
            return "null";
        }
        if (v instanceof String s) {
            return quote(s);
        }
        return String.valueOf(v);
    }

    private static void invoke(Class<?> c, String name) throws Exception {
        Method m = c.getDeclaredMethod(name);
        m.setAccessible(true);
        m.invoke(null);
    }

    private static Object field(Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(null);
    }

    private static Object call(Object o, String name) throws Exception {
        Method m = o.getClass().getMethod(name);
        m.setAccessible(true);
        Object v = m.invoke(o);
        return v == null ? NULL : v;
    }

    private static String quote(String s) {
        return StockUiBake.quote(s);
    }
}
