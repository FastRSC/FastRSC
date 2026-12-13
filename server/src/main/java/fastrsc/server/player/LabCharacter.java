package fastrsc.server.player;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.staff.StaffEdit;
import java.util.Map;

/**
 * A character as the bot lab's character panel reads and edits it, under the test capability: what the staff character
 * page shows of one online (the map's {@code CharacterLive}), read from the player itself, and a staff edit's JSON
 * object ({@link StaffEdit#json}) read back into its edit.
 */
public final class LabCharacter {

    private LabCharacter() {}

    /** The edit {@code text}, a staff edit's JSON object, names; an {@link IllegalArgumentException} for anything else. */
    public static StaffEdit edit(String text) {
        try {
            return StaffEdit.of(Json.object(text));
        } catch (Json.JsonException e) {
            throw new IllegalArgumentException(e.getMessage(), e);
        }
    }

    /**
     * {@code p} as JSON: {@code {"x", "y", "fatigue", "hp", "maxHp", "combat", "questPoints", "inventory", "bank",
     * "equipment", "skills", "quests", "cache"}}, {@code y} with its floor's 944s, each stack {@code {"item", "amount",
     * "noted", "worn"}}, each item worn in the equipment tab {@code {"slot", "item", "amount", "noted"}}, each skill
     * {@code {"current", "max", "experience"}}, its experience whole, each quest {@code {"id", "stage"}}, each cache entry
     * {@code {"key", "type", "value"}} by key, its value as text, as the stored character's.
     */
    public static String state(GameWorld world, Player p) {
        StringBuilder o = new StringBuilder("{");
        o.append("\"x\":").append(p.x).append(",\"y\":").append(p.y).append(",\"fatigue\":").append(p.fatigue);
        o.append(",\"hp\":").append(p.level[3]).append(",\"maxHp\":").append(p.maxLevel[3]);
        o.append(",\"combat\":").append(fastrsc.server.view.ViewUpdater.combatLevel(world, p));
        o.append(",\"questPoints\":").append(p.questPoints);
        o.append(",\"inventory\":");
        stacks(o, p.inventory);
        o.append(",\"bank\":");
        stacks(o, p.bank);
        o.append(",\"equipment\":[");
        boolean first = true;
        for (int slot = 0; slot < p.equipment.length; slot++) {
            Item i = p.equipment[slot];
            if (i == null) {
                continue;
            }
            o.append(first ? "" : ",").append("{\"slot\":").append(slot).append(",\"item\":").append(i.id).append(",\"amount\":")
                    .append(i.amount).append(",\"noted\":").append(i.noted).append('}');
            first = false;
        }
        o.append("],\"skills\":[");
        for (int k = 0; k < p.level.length; k++) {
            o.append(k == 0 ? "" : ",").append("{\"current\":").append(p.level[k]).append(",\"max\":").append(p.maxLevel[k])
                    .append(",\"experience\":").append(p.xp[k] / 4).append('}');
        }
        o.append("],\"quests\":[");
        first = true;
        for (Map.Entry<Integer, Integer> q : p.quests.entrySet()) {
            o.append(first ? "" : ",").append("{\"id\":").append(q.getKey()).append(",\"stage\":").append(q.getValue()).append('}');
            first = false;
        }
        o.append("],\"cache\":[");
        first = true;
        for (Map.Entry<String, Object> e : p.cache.entrySet()) {
            Object v = e.getValue();
            if (v == null || e.getKey().equals(fastrsc.server.model.player.PlayerCache.RESUMABLE_CROSSING)) {
                continue;
            }
            String type = switch (v) {
                case Integer _ -> "int";
                case Boolean _ -> "boolean";
                case Long _ -> "long";
                default -> "string";
            };
            o.append(first ? "" : ",").append("{\"key\":");
            quote(o, e.getKey());
            o.append(",\"type\":\"").append(type).append("\",\"value\":");
            quote(o, String.valueOf(v));
            o.append('}');
            first = false;
        }
        return o.append("]}").toString();
    }

    /** The quests a character's stages are of, as JSON: {@code [{"quest", "name", "members", "questPoints"}]}. */
    public static String quests() {
        StringBuilder o = new StringBuilder("[");
        for (fastrsc.world.quests.Quest q : fastrsc.world.quests.QuestList.plugins()) {
            o.append(o.length() == 1 ? "" : ",").append("{\"quest\":").append(q.id()).append(",\"name\":");
            quote(o, q.name());
            o.append(",\"members\":").append(q.members()).append(",\"questPoints\":").append(q.questPoints()).append('}');
        }
        return o.append(']').toString();
    }

    private static void stacks(StringBuilder o, Iterable<Item> items) {
        o.append('[');
        boolean first = true;
        for (Item i : items) {
            o.append(first ? "" : ",").append("{\"item\":").append(i.id).append(",\"amount\":").append(i.amount).append(",\"noted\":")
                    .append(i.noted).append(",\"worn\":").append(i.wielded).append('}');
            first = false;
        }
        o.append(']');
    }

    private static void quote(StringBuilder o, String s) {
        o.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"' -> o.append("\\\"");
                case '\\' -> o.append("\\\\");
                default -> {
                    if (c < 0x20) {
                        o.append(String.format("\\u%04x", (int) c));
                    } else {
                        o.append(c);
                    }
                }
            }
        }
        o.append('"');
    }
}
