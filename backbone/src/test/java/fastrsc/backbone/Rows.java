package fastrsc.backbone;

import fastrsc.server.persist.CharacterRow;
import java.util.Arrays;

/** A character row as text, every field in a fixed order and every map in its own order: what two stores must agree on. */
public final class Rows {

    private Rows() {}

    public static String describe(CharacterRow r) {
        return String.join("\n",
                "username=" + r.username() + " password=" + r.password() + " group=" + r.groupId(),
                "tile=" + r.x() + "," + r.y() + " created=" + r.createdAt() + " lastLogin=" + r.lastLogin() + " lastIp=" + r.lastIp(),
                "fatigue=" + r.fatigue() + " style=" + r.combatStyle() + " qp=" + r.questPoints(),
                "level=" + Arrays.toString(r.level()),
                "max=" + Arrays.toString(r.maxLevel()),
                "xp=" + Arrays.toString(r.xp()),
                "inventory=" + r.inventory(),
                "equipment=" + r.equipment(),
                "bank=" + r.bank(),
                "cache=" + typed(r.cache()),
                "quests=" + r.quests(),
                "kills=" + r.kills(),
                "appearance=" + r.appearance(),
                "counts=" + r.counts(),
                "settings=" + r.settings(),
                "ironMan=" + r.ironMan(),
                "friends=" + r.friends(),
                "ignores=" + r.ignores(),
                "presets=" + r.presets());
    }

    private static String typed(java.util.Map<String, Object> cache) {
        StringBuilder b = new StringBuilder("{");
        cache.forEach((k, v) -> b.append(k).append('=').append(v).append(':').append(v.getClass().getSimpleName()).append(' '));
        return b.append('}').toString();
    }
}
