package fastrsc.server.login;

import fastrsc.world.config.ServerConfig;
import java.util.ArrayList;
import java.util.List;

/**
 * The skills a world has, in id order, with their starting levels ({@code Skills}, Skills.java:186-256):
 * the authentic eighteen, then runecraft and harvesting where configured, or the retro influence set.
 */
public record SkillTable(List<String> names, List<String> shortNames, int[] minLevels) {

    public static final int HITS = 3;
    /**
     * {@code Skills.originalCurveExperienceArray} (constants/Skills.java:39-183): the stored experience
     * (four per point) a level from 2 up needs; the last entries wrap past {@code Integer.MAX_VALUE} as
     * upstream's casts do.
     */
    static final int[] EXPERIENCE = {
        332, 696, 1104, 1552, 2048, 2600, 3204, 3876, 4616, 5432, 6336, 7332, 8428, 9644, 10984, 12460,
        14092, 15892, 17880, 20072, 22496, 25164, 28112, 31368, 34960, 38920, 43296, 48124, 53452, 59332,
        65824, 72988, 80896, 89624, 99260, 109892, 121632, 134592, 148896, 164684, 182116, 201356, 222596,
        246048, 271932, 300508, 332056, 366884, 405332, 447780, 494640, 546376, 603488, 666544, 736160,
        813016, 897864, 991544, 1094968, 1209152, 1335216, 1474396, 1628060, 1797712, 1985016, 2191812,
        2420128, 2672204, 2950508, 3257780, 3597028, 3971580, 4385112, 4841684, 5345772, 5902324, 6516800,
        7195232, 7944272, 8771272, 9684348, 10692456, 11805492, 13034376, 14391168, 15889176, 17543104,
        19369180, 21385328, 23611324, 26069012, 28782516, 31778456, 35086232, 38738308, 42770516, 47222424,
        52137724, 57564640, 63556436, 70171904, 77475968, 85540292, 94444024, 104274528, 115128276,
        127111772, 140342616, 154950644, 171079204, 188886564, 208547476, 230254872, 254221772, 280683360,
        309899312, 342156328, 377770948, 417092668, 460507296, 508441024, 561364096, 619795904, 684309760,
        755538944, 834182272, 921011520, 1016878848, 1122724864, 1239588352, 1368616064, 1511074304,
        1668360832, 1842019200, 2033753728, -2049521664, -1815794944, -1557739776, -1272823552, -958250496,
        -610934016, -227465216
    };
    /** A new character's hits experience: a literal, not the curve's value for level 10 (GameDatabase.java:388-390). */
    public static final int NEW_HITS_XP = 4000;

    public static SkillTable of(ServerConfig config) {
        List<String> names = new ArrayList<>();
        if (config.retro().influenceInsteadQp()) {
            names.addAll(List.of("Attack", "Defense", "Strength", "Hits", "Ranged", "Thieving", "Influence", "PrayGood",
                    "PrayEvil", "GoodMagic", "EvilMagic", "Cooking", "Tailoring", "Woodcutting", "Firemaking", "Crafting",
                    "Smithing", "Mining", "Herblaw"));
        } else {
            names.addAll(List.of("Attack", "Defense", "Strength", "Hits", "Ranged", "Prayer", "Magic", "Cooking",
                    "Woodcutting", "Fletching", "Fishing", "Firemaking", "Crafting", "Smithing", "Mining", "Herblaw",
                    "Agility", "Thieving"));
            if (config.custom().wantRunecraft()) {
                names.add("Runecraft");
            }
            if (config.custom().wantHarvesting()) {
                names.add("Harvesting");
            }
        }
        int[] min = new int[names.size()];
        for (int i = 0; i < min.length; i++) {
            min[i] = i == HITS ? 10 : 1;
        }
        // Only the authentic table shortens woodcutting (constants/Skills.java:210-238): the retro one keeps the long name.
        List<String> shorts = new ArrayList<>(names);
        if (!config.retro().influenceInsteadQp()) {
            shorts.set(shorts.indexOf("Woodcutting"), "Woodcut");
        }
        return new SkillTable(List.copyOf(names), List.copyOf(shorts), min);
    }

    public int count() {
        return names.size();
    }

    /** {@code Skills.originalCurveExperienceArray[index]} (constants/Skills.java:39): the experience a level past index + 1 needs. */
    public static int curve(int index) {
        return EXPERIENCE[index];
    }

    /** {@code Skills.experienceForLevel} (model/Skills.java:74-81): 0 for level 1 and off the table. */
    public static int experienceForLevel(int level) {
        int i = level - 2;
        if (i == -1) {
            return 0;
        }
        // Upstream bounds the index by the table's length, not its last index, so one past the end throws.
        if (i < 0 || i > EXPERIENCE.length) {
            return 0;
        }
        return EXPERIENCE[i];
    }

    /**
     * {@code Skills.getLevelForExperience(exp, 1, limit)} (model/Skills.java:63-72): the first level whose
     * next step is not reached, a negative experience past every non-negative step.
     */
    public static int levelForExperience(int exp, int limit) {
        return levelForExperience(exp, 1, limit);
    }

    /** {@code Skills.getLevelForExperience(exp, start, limit)}: the search from level {@code start} up. */
    public static int levelForExperience(int exp, int start, int limit) {
        for (int level = start - 1; level < limit - 1; level++) {
            int step = EXPERIENCE[level];
            if (exp < 0 && step >= 0) {
                continue;
            }
            if (exp >= step) {
                continue;
            }
            return level + 1;
        }
        return limit;
    }

    /**
     * {@link #levelForExperience(int, int, int)} of a world's held experience ({@code Xp}): a value of an int's range, or
     * one an unsigned int holds read as upstream reads that int, negative past 2^31; one past every step the curve
     * has, the limit.
     */
    public static int levelForExperience(long exp, int start, int limit) {
        return exp > fastrsc.server.player.Xp.UNSIGNED_INT_MAX ? limit : levelForExperience((int) exp, start, limit);
    }

    /** {@link #levelForExperience(long, int, int)} from level 1. */
    public static int levelForExperience(long exp, int limit) {
        return levelForExperience(exp, 1, limit);
    }

    /** {@code Skills.getSkillIndex} (constants/Skills.java:274-283): by short or long name, ignoring case; -1 for none. */
    public int index(String name) {
        for (int i = 0; i < names.size(); i++) {
            if (shortNames.get(i).equalsIgnoreCase(name) || names.get(i).equalsIgnoreCase(name)) {
                return i;
            }
        }
        return -1;
    }

    /** A new character's experience per skill: 0 at level 1, the hits literal for hits. */
    public int[] newXp() {
        int[] xp = new int[count()];
        xp[HITS] = NEW_HITS_XP;
        return xp;
    }
}
