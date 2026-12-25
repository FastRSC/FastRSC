import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.DoorDef;
import com.openrsc.client.entityhandling.defs.ElevationDef;
import com.openrsc.client.entityhandling.defs.GameObjectDef;
import com.openrsc.client.entityhandling.defs.ItemDef;
import com.openrsc.client.entityhandling.defs.NPCDef;
import com.openrsc.client.entityhandling.defs.TileDef;
import com.openrsc.client.entityhandling.defs.extras.AnimationDef;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import orsc.Config;

/**
 * Writes rust/client-render/data/entity-tables.txt, the client's definition tables ({@code EntityHandler}, the tables
 * written as code) as fastrsc-client-render reads them: each table as {@code new EntityHandler(config, loadMembers)}
 * leaves it, for every world's flags.
 *
 * <p>The tables of three bases are written whole: custom sprites on, and custom sprites off with and without the
 * members' items. For each other {@code S_} flag of {@link Config}, the fields it changes from each base, one line a
 * field ({@code flag}); then for each pair of flags that together change a field otherwise than each alone, the fields
 * the pair sets ({@code pair}). A world's tables are its base's with the patches of each flag it has applied, in the
 * file's order, then those of each pair it has both of. This checks that no flag changes a table's size, and that the
 * patches compose, against the constructor itself over random sets of flags.
 *
 * <pre>
 * java -cp rsc-map-renderer/client-render/target/classes rust/client-render/tools/EntityTables.java \
 *     rust/client-render/data/entity-tables.txt
 * </pre>
 *
 * (after {@code ./gradlew :client-render:classes} in rsc-map-renderer, or with its jar on the class path).
 */
public final class EntityTables {

    private static final String[] TABLES = {"npc", "item", "texture", "anim", "tile", "door", "elevation", "object",
        "model"};

    public static void main(String[] args) throws Exception {
        List<Field> flags = new ArrayList<>();
        for (Field f : Config.class.getFields()) {
            if (f.getType() == boolean.class && !Modifier.isStatic(f.getModifiers()) && f.getName().startsWith("S_")
                    && !f.getName().equals("S_WANT_CUSTOM_SPRITES")) {
                flags.add(f);
            }
        }
        flags.sort((a, b) -> a.getName().compareTo(b.getName()));
        StringBuilder out = new StringBuilder();
        out.append("# The client's definition tables, written by rust/client-render/tools/EntityTables.java: do not edit.\n");
        int[][] bases = {{1, 0}, {0, 0}, {0, 1}};
        if (!same(dump(new EntityHandler(config(true, List.of(), flags), false)),
                dump(new EntityHandler(config(true, List.of(), flags), true)))) {
            throw new IllegalStateException("with custom sprites, loadMembers changes the tables");
        }
        Random random = new Random(1);
        for (int[] base : bases) {
            boolean custom = base[0] == 1;
            boolean members = base[1] == 1;
            Map<String, List<String[]>> tables = dump(new EntityHandler(config(custom, List.of(), flags), members));
            out.append("base ").append(base[0]).append(' ').append(base[1]).append('\n');
            for (String t : TABLES) {
                for (String[] row : tables.get(t)) {
                    out.append(t);
                    for (String v : row) {
                        out.append('\t').append(v);
                    }
                    out.append('\n');
                }
            }
            Map<String, List<String>> patches = new LinkedHashMap<>();
            for (Field flag : flags) {
                List<String> lines = diff(tables, dump(new EntityHandler(config(custom, List.of(flag), flags), members)),
                        flag.getName());
                patches.put(flag.getName(), lines);
                if (!lines.isEmpty()) {
                    out.append("flag ").append(flag.getName()).append('\n');
                    for (String l : lines) {
                        out.append("set\t").append(l).append('\n');
                    }
                }
            }
            // Where two flags together change a field otherwise than each does alone.
            Map<String, List<String>> pairs = new LinkedHashMap<>();
            for (int a = 0; a < flags.size(); a++) {
                for (int b = a + 1; b < flags.size(); b++) {
                    List<Field> both = List.of(flags.get(a), flags.get(b));
                    Map<String, List<String[]>> singles = apply(tables, patches, Map.of(), both);
                    List<String> lines = diff(singles, dump(new EntityHandler(config(custom, both, flags), members)),
                            both.toString());
                    if (!lines.isEmpty()) {
                        String key = flags.get(a).getName() + " " + flags.get(b).getName();
                        pairs.put(key, lines);
                        out.append("pair ").append(key).append('\n');
                        for (String l : lines) {
                            out.append("set\t").append(l).append('\n');
                        }
                    }
                }
            }
            for (int trial = 0; trial < 64; trial++) {
                List<Field> on = new ArrayList<>();
                for (Field flag : flags) {
                    if (random.nextBoolean()) {
                        on.add(flag);
                    }
                }
                Map<String, List<String[]>> want = dump(new EntityHandler(config(custom, on, flags), members));
                Map<String, List<String[]>> got = apply(tables, patches, pairs, on);
                if (!same(want, got)) {
                    for (String t : TABLES) {
                        for (int i = 0; i < want.get(t).size(); i++) {
                            if (!Arrays.equals(want.get(t).get(i), got.get(t).get(i))) {
                                System.err.println(t + " " + i + " want " + Arrays.toString(want.get(t).get(i))
                                        + " got " + Arrays.toString(got.get(t).get(i)));
                            }
                        }
                    }
                    throw new IllegalStateException("the flags' patches do not compose for " + on);
                }
            }
        }
        out.append("end\n");
        Files.writeString(Path.of(args[0]), out, StandardCharsets.UTF_8);
    }

    /** Each field {@code b} holds otherwise than {@code a}, as a patch's lines. */
    private static List<String> diff(Map<String, List<String[]>> a, Map<String, List<String[]>> b, String what) {
        List<String> lines = new ArrayList<>();
        for (String t : TABLES) {
            if (a.get(t).size() != b.get(t).size()) {
                throw new IllegalStateException(what + " changes the size of " + t);
            }
            for (int i = 0; i < a.get(t).size(); i++) {
                for (int k = 0; k < a.get(t).get(i).length; k++) {
                    if (!a.get(t).get(i)[k].equals(b.get(t).get(i)[k])) {
                        lines.add(t + "\t" + i + "\t" + k + "\t" + b.get(t).get(i)[k]);
                    }
                }
            }
        }
        return lines;
    }

    /** {@code base} with the patches of the flags {@code on}, then those of each pair of them, as the reader applies them. */
    private static Map<String, List<String[]>> apply(
            Map<String, List<String[]>> base, Map<String, List<String>> patches, Map<String, List<String>> pairs,
            List<Field> on) {
        Map<String, List<String[]>> got = copy(base);
        List<String> lines = new ArrayList<>();
        for (Map.Entry<String, List<String>> e : patches.entrySet()) {
            if (on.stream().anyMatch(f -> f.getName().equals(e.getKey()))) {
                lines.addAll(e.getValue());
            }
        }
        for (Map.Entry<String, List<String>> e : pairs.entrySet()) {
            String[] two = e.getKey().split(" ");
            if (on.stream().anyMatch(f -> f.getName().equals(two[0]))
                    && on.stream().anyMatch(f -> f.getName().equals(two[1]))) {
                lines.addAll(e.getValue());
            }
        }
        for (String l : lines) {
            String[] p = l.split("\t", 4);
            got.get(p[0]).get(Integer.parseInt(p[1]))[Integer.parseInt(p[2])] = p[3];
        }
        return got;
    }

    private static Config config(boolean custom, List<Field> on, List<Field> flags) throws IllegalAccessException {
        Config c = new Config("");
        c.S_WANT_CUSTOM_SPRITES = custom;
        for (Field f : flags) {
            f.setBoolean(c, on.contains(f));
        }
        return c;
    }

    private static Map<String, List<String[]>> copy(Map<String, List<String[]>> t) {
        Map<String, List<String[]>> out = new LinkedHashMap<>();
        t.forEach((k, v) -> {
            List<String[]> rows = new ArrayList<>();
            for (String[] r : v) {
                rows.add(r.clone());
            }
            out.put(k, rows);
        });
        return out;
    }

    private static boolean same(Map<String, List<String[]>> a, Map<String, List<String[]>> b) {
        for (String t : TABLES) {
            if (a.get(t).size() != b.get(t).size()) {
                return false;
            }
            for (int i = 0; i < a.get(t).size(); i++) {
                if (!Arrays.equals(a.get(t).get(i), b.get(t).get(i))) {
                    return false;
                }
            }
        }
        return true;
    }

    @SuppressWarnings("unchecked")
    private static <T> List<T> list(EntityHandler h, String name) throws ReflectiveOperationException {
        Field f = EntityHandler.class.getDeclaredField(name);
        f.setAccessible(true);
        return (List<T>) f.get(h);
    }

    private static Object get(Object o, String name) throws ReflectiveOperationException {
        Class<?> c = o.getClass();
        while (c != null) {
            try {
                Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                return f.get(o);
            } catch (NoSuchFieldException e) {
                c = c.getSuperclass();
            }
        }
        throw new NoSuchFieldException(name);
    }

    private static String[] row(Object o, String... fields) throws ReflectiveOperationException {
        String[] out = new String[fields.length];
        for (int i = 0; i < fields.length; i++) {
            out[i] = text(get(o, fields[i]));
        }
        return out;
    }

    private static String text(Object v) {
        if (v == null) {
            return "\\N";
        }
        if (v instanceof int[] a) {
            StringBuilder s = new StringBuilder();
            for (int i = 0; i < a.length; i++) {
                s.append(i == 0 ? "" : ",").append(a[i]);
            }
            return s.toString();
        }
        if (v instanceof String[] a) {
            StringBuilder s = new StringBuilder();
            for (int i = 0; i < a.length; i++) {
                s.append(i == 0 ? "" : "\u0001").append(escape(a[i]));
            }
            return s.toString();
        }
        if (v instanceof Boolean b) {
            return b ? "1" : "0";
        }
        if (v instanceof String s) {
            return escape(s);
        }
        return v.toString();
    }

    private static String escape(String s) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '\\' -> out.append("\\\\");
                case '\t' -> out.append("\\t");
                case '\n' -> out.append("\\n");
                case '\r' -> out.append("\\r");
                case '\u0001' -> throw new IllegalStateException("a string holding U+0001: " + s);
                default -> out.append(c);
            }
        }
        return out.toString();
    }

    private static Map<String, List<String[]>> dump(EntityHandler h) throws ReflectiveOperationException {
        Map<String, List<String[]>> t = new LinkedHashMap<>();
        List<String[]> rows = new ArrayList<>();
        for (NPCDef d : EntityTables.<NPCDef>list(h, "npcs")) {
            rows.add(row(d, "name", "command1", "command2", "sprites", "hairColour", "topColour", "bottomColour",
                    "skinColour", "camera1", "camera2", "walkModel", "combatModel", "combatSprite", "hits", "attack",
                    "defense", "strength", "attackable", "id"));
        }
        t.put("npc", rows);
        rows = new ArrayList<>();
        for (ItemDef d : EntityTables.<ItemDef>list(h, "items")) {
            rows.add(row(d, "name", "command", "basePrice", "spriteID", "spriteLocation", "stackable", "pictureMask",
                    "blueMask", "untradeable", "membersItem", "noteable", "hasNoteType", "id"));
        }
        t.put("item", rows);
        rows = new ArrayList<>();
        for (Object ignored : EntityTables.list(h, "textures")) {
            rows.add(new String[0]);
        }
        t.put("texture", rows);
        rows = new ArrayList<>();
        for (AnimationDef d : EntityTables.<AnimationDef>list(h, "animations")) {
            rows.add(row(d, "name", "category", "charColour", "blueMask", "hasA", "hasF"));
        }
        t.put("anim", rows);
        rows = new ArrayList<>();
        for (TileDef d : EntityTables.<TileDef>list(h, "tiles")) {
            rows.add(row(d, "colour", "tileValue", "objectType"));
        }
        t.put("tile", rows);
        rows = new ArrayList<>();
        for (DoorDef d : EntityTables.<DoorDef>list(h, "doors")) {
            rows.add(row(d, "name", "command1", "command2", "doorType", "unknown", "wallObjectHeight", "modelVar2",
                    "modelVar3", "id"));
        }
        t.put("door", rows);
        rows = new ArrayList<>();
        for (ElevationDef d : EntityTables.<ElevationDef>list(h, "elevation")) {
            rows.add(row(d, "unknown1", "unknown2"));
        }
        t.put("elevation", rows);
        rows = new ArrayList<>();
        for (GameObjectDef d : EntityTables.<GameObjectDef>list(h, "objects")) {
            rows.add(row(d, "name", "command1", "command2", "type", "width", "height", "groundItemVar", "objectModel",
                    "modelID", "id"));
        }
        t.put("object", rows);
        rows = new ArrayList<>();
        for (String m : EntityTables.<String>list(h, "models")) {
            rows.add(new String[] {escape(m)});
        }
        t.put("model", rows);
        return t;
    }
}
