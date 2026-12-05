package fastrsc.world.drops;

import fastrsc.world.config.ServerConfig;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Upstream's {@code NpcDrops} after {@code load()} (constants/NpcDrops.java:46-68): the drop table of each
 * NPC id, the bone classes, the shared tables and bad-luck mitigation. Upstream builds them in code; here
 * they come from a table extracted from the reference ({@link NpcDropsFormat}). What it holds depends on
 * {@code want_openpk_points} and {@code want_custom_quests} alone, both in the image key.
 *
 * @param tables {@code npcDrops}, by NPC id; an NPC without one drops nothing but its bones
 * @param kbdCustom {@code kbdTableCustom}, null without {@code want_custom_quests}
 * @param badLuck {@code badLuckMitigation}, null without {@code want_custom_quests}
 */
public record NpcDrops(
        Map<Integer, DropTable> tables,
        Set<Integer> boneless,
        Set<Integer> batBoned,
        Set<Integer> bigBoned,
        Set<Integer> dragons,
        Set<Integer> ashes,
        DropTable herb,
        DropTable megaRare,
        DropTable rare,
        DropTable ultraRare,
        DropTable rune,
        DropTable dragon,
        DropTable arrowsRunes,
        DropTable kbdCustom,
        BadLuck badLuck) {

    /**
     * {@code BadLuckMitigation}'s table (content/BadLuckMitigation.java:11): per {@code <dropTableId>_<item>},
     * the roll modifiers as kill-count bound and modifier, in the iteration order of the {@code HashMap}
     * upstream fills, which is what {@code getRollModifier}'s first-match loop walks (:35-39).
     */
    public record BadLuck(Map<String, List<int[]>> modifiers) {

        /** {@code shouldMitigateBadLuck}. */
        public boolean mitigates(String dropTableId, int itemId) {
            return modifiers.containsKey(dropTableId + "_" + itemId);
        }

        /** {@code getRollModifier} for a kill count already read: the first bound the count is at or under. */
        public int modifier(String dropTableId, int itemId, int kills) {
            List<int[]> entries = modifiers.get(dropTableId + "_" + itemId);
            if (entries == null) {
                return 0;
            }
            for (int[] e : entries) {
                if (kills <= e[0]) {
                    return e[1];
                }
            }
            return 0;
        }
    }

    /** {@code NpcDrops.getDropTable}: null for an NPC with no table. */
    public DropTable table(int npcId) {
        return tables.get(npcId);
    }

    /** The tables a world of {@code config} loads. */
    public static NpcDrops forConfig(ServerConfig config) {
        return NpcDropsFormat.variant(config.custom().wantOpenpkPoints(), config.custom().wantCustomQuests());
    }
}
