package fastrsc.sandbox;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * A character a sandbox's store holds before its world boots, as a save would have left it: its login, group and tile,
 * its levels (the experience each needs, the others a new character's), and what it carries, wields and banks. A host
 * sets up the characters it plays so, through the test capability's store ({@link MemoryStore}).
 *
 * @param levels by skill index, a level and the experience its curve gives it
 */
public record Character(String username, String password, int group, int x, int y, Map<Integer, Integer> levels,
        List<Item> inventory, List<Item> bank) {

    /** An item held: its catalog id, its amount, and whether it is wielded (in the inventory). */
    public record Item(int id, int amount, boolean wielded) {}

    /**
     * A character as text, one {@code key=value} a line: {@code username}, {@code password}, {@code group}, {@code x},
     * {@code y}; {@code level} as {@code <skill index>:<level>} pairs, {@code inventory} and {@code bank} as
     * {@code <id>:<amount>} items, an inventory item {@code <id>:<amount>:w} wielded, each list comma-separated.
     */
    public static Character parse(String text) {
        Map<String, String> v = new TreeMap<>();
        for (String line : text.split("\n")) {
            int eq = line.indexOf('=');
            if (eq > 0) {
                v.put(line.substring(0, eq).trim(), line.substring(eq + 1).trim());
            }
        }
        Map<Integer, Integer> levels = new TreeMap<>();
        for (String[] p : pairs(v.get("level"))) {
            levels.put(Integer.parseInt(p[0]), Integer.parseInt(p[1]));
        }
        return new Character(required(v, "username"), required(v, "password"), Integer.parseInt(v.getOrDefault("group", "10")),
                Integer.parseInt(required(v, "x")), Integer.parseInt(required(v, "y")), levels, items(v.get("inventory")),
                items(v.get("bank")));
    }

    private static String required(Map<String, String> v, String key) {
        String s = v.get(key);
        if (s == null || s.isEmpty()) {
            throw new IllegalArgumentException("a character with no " + key);
        }
        return s;
    }

    private static List<String[]> pairs(String list) {
        List<String[]> out = new ArrayList<>();
        if (list == null || list.isBlank()) {
            return out;
        }
        for (String item : list.split(",")) {
            String[] p = item.trim().split(":");
            if (p.length < 2) {
                throw new IllegalArgumentException("not a pair: " + item);
            }
            out.add(p);
        }
        return out;
    }

    private static List<Item> items(String list) {
        List<Item> out = new ArrayList<>();
        for (String[] p : pairs(list)) {
            out.add(new Item(Integer.parseInt(p[0]), Integer.parseInt(p[1]), p.length > 2 && p[2].equals("w")));
        }
        return out;
    }
}
