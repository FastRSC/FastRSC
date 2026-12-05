package fastrsc.server.npc;

/**
 * Jagex's ticks a killed NPC stays away, by type, for the types the recordings give them,
 * a deliberate deviation (design §2, U242). Each base is Jagex's 2001 respawn value over 5 where the recordings fit it (the config of build 110), else the
 * base the recordings fit, and is cut by the world's players: base × (N − players) / N rounded down, N the world's
 * {@code respawn_population}. Upstream keeps each type's NpcDefs.json seconds (Npc.java:840). A row holds the type,
 * the upstream seconds it replaces, and the base; a world whose own data gives the type other seconds keeps them.
 */
public final class JagexRespawns {

    private JagexRespawns() {}

    private static final int[][] ROWS = {
        {3, 63, 100}, // Chicken, the recordings' (2001's 140)
        {4, 84, 140}, // Goblin, 2001's
        {6, 101, 180}, // cow, 2001's
        {8, 124, 200}, // Bear, 2001's
        {11, 61, 100}, // Man, 2001's
        {19, 71, 120}, // Rat, 2001's
        {22, 75, 120}, // Lesser Demon, 2001's
        {23, 75, 120}, // Giant Spider, 2001's
        {40, 84, 140}, // skeleton, 2001's
        {41, 84, 140}, // zombie, 2001's
        {43, 87, 140}, // Giant bat, 2001's
        {45, 87, 140}, // skeleton, 2001's
        {46, 84, 140}, // skeleton, 2001's
        {53, 97, 160}, // Ghost, 2001's
        {57, 76, 120}, // Darkwizard, 2001's
        {61, 73, 120}, // Giant, 2001's
        {62, 88, 140}, // Goblin, 2001's
        {65, 60, 100}, // Guard, 2001's
        {67, 84, 140}, // Hobgoblin, 2001's
        {68, 88, 140}, // zombie, 2001's
        {70, 61, 100}, // Scorpion, 2001's
        {74, 73, 120}, // Giant Spider, 2001's
        {76, 71, 100}, // Barbarian, 2001's
        {86, 61, 100}, // Warrior, 2001's
        {94, 61, 100}, // Dwarf, 2001's
        {99, 110, 120}, // Deadly Red spider, 2001's
        {135, 75, 120}, // Ice Giant, 2001's
        {137, 61, 100}, // Pirate, 2001's
        {153, 74, 140}, // Goblin, 2001's
        {154, 74, 140}, // Goblin, 2001's
        {184, 75, 120}, // Greater Demon, 2001's
        {189, 61, 100}, // Black Knight, 2001's
        {199, 74, 100}, // Dark Warrior, 2001's
        {203, 73, 120}, // Baby Blue Dragon, 2001's
        {251, 81, 130}, // Thug, the recordings'
        {262, 61, 100}, // Guard Dog, the recordings'
        {263, 75, 120}, // Ice spider, the recordings'
        {264, 74, 100}, // Pirate, the recordings'
        {265, 61, 100}, // Jailer, the recordings'
        {270, 88, 100}, // Chaos Druid, the recordings'
        {271, 61, 100}, // Poison Scorpion, the recordings'
        {290, 73, 120}, // Black Demon, the recordings'
        {292, 73, 120}, // Poison Spider, the recordings'
        {312, 74, 120}, // Ogre, the recordings'
        {319, 60, 100}, // farmer, the recordings'
        {320, 60, 100}, // Warrior, the recordings'
        {342, 71, 100}, // Rogue, the recordings'
        {343, 105, 120}, // Shadow spider, the recordings'
        {344, 73, 120}, // Fire Giant, the recordings'
        {407, 74, 400}, // Khazard troop, the recordings'
        {409, 74, 120}, // gnome troop, the recordings'
        {477, 75, 120}, // King Black Dragon, the recordings'
        {521, 75, 120}, // Jungle Spider, the recordings'
        {542, 74, 100}, // UndeadOne, the recordings'
        {646, 75, 120}, // Doomion, the recordings'
        {706, 74, 120}, // Ogre, the recordings'
        {722, 30, 100}, // Workman, the recordings'
        {786, 59, 100}, // Pit Scorpion, the recordings'
    };

    private static final java.util.Map<Integer, int[]> BY_ID = new java.util.HashMap<>();

    static {
        for (int[] r : ROWS) {
            BY_ID.put(r[0], r);
        }
    }

    /** Jagex's base ticks for the type whose definition gives {@code seconds}; -1 for a type or a time the recordings do not give. */
    public static int base(int npcId, int seconds) {
        int[] r = BY_ID.get(npcId);
        return r != null && r[1] == seconds ? r[2] : -1;
    }

    /**
     * {@code base} cut by the population N, the world's respawn_population, as a rock's (U235): base × (N − players) / N
     * rounded down, the players counted up to N / 2; N 0 cuts nothing.
     */
    public static int byPopulation(int base, int players, int population) {
        if (population == 0) {
            return base;
        }
        return (int) ((long) base * (population - Math.min(players, population / 2)) / population);
    }

    /** The types with Jagex's ticks, for tests. */
    static int[][] rows() {
        return ROWS.clone();
    }
}
