package fastrsc.tools.authentic;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The item and NPC names, stackability and base prices from upstream's definitions (conf/server/defs). */
public final class Defs {

    public final Map<Integer, String> items = new HashMap<>();
    public final Map<Integer, Boolean> stackable = new HashMap<>();
    public final Map<Integer, Integer> basePrice = new HashMap<>();
    public final Map<Integer, String> npcs = new HashMap<>();
    /** Scenery and boundary names by id: their order in GameObjectDef.xml and DoorDef.xml. */
    public final Map<Integer, String> scenery = new HashMap<>();
    public final Map<Integer, String> boundaries = new HashMap<>();

    private static final Pattern OBJECT = Pattern.compile("\\{[^{}]*\\}");

    private Defs() {}

    /** Reads {@code ItemDefs.json} and {@code NpcDefs.json} under an upstream checkout. */
    public static Defs read(Path upstream) throws IOException {
        Defs d = new Defs();
        Path defs = upstream.resolve("server/conf/server/defs");
        Matcher m = OBJECT.matcher(Files.readString(defs.resolve("ItemDefs.json")));
        while (m.find()) {
            String o = m.group();
            int id = intField(o, "id");
            d.items.put(id, stringField(o, "name"));
            d.stackable.put(id, intField(o, "isStackable") != 0);
            d.basePrice.put(id, intField(o, "basePrice"));
        }
        m = OBJECT.matcher(Files.readString(defs.resolve("NpcDefs.json")));
        while (m.find()) {
            String o = m.group();
            d.npcs.put(intField(o, "id"), stringField(o, "name"));
        }
        names(Files.readString(defs.resolve("GameObjectDef.xml")), "GameObjectDef", d.scenery);
        names(Files.readString(defs.resolve("DoorDef.xml")), "DoorDef", d.boundaries);
        return d;
    }

    private static void names(String xml, String element, Map<Integer, String> out) {
        Matcher m = Pattern.compile("<" + element + ">\\s*<name>([^<]*)</name>").matcher(xml);
        int id = 0;
        while (m.find()) {
            out.put(id++, m.group(1));
        }
    }

    private static int intField(String o, String name) {
        Matcher m = Pattern.compile("\"" + name + "\"\\s*:\\s*(-?\\d+)").matcher(o);
        return m.find() ? Integer.parseInt(m.group(1)) : 0;
    }

    private static String stringField(String o, String name) {
        Matcher m = Pattern.compile("\"" + name + "\"\\s*:\\s*\"((?:[^\"\\\\]|\\\\.)*)\"").matcher(o);
        return m.find() ? m.group(1) : "";
    }

    public boolean isStackable(int id) {
        return stackable.getOrDefault(id, false);
    }
}
