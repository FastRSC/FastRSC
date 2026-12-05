package fastrsc.load;

import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.CharacterRow;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import java.util.TreeMap;

/**
 * What each bench account holds for its activity, as a long-played account would: levels to do it (and the rest of its
 * skills spread out), its tools, worn gear and food, coins, a bank of 40 to 160 stacks, a dozen quests done, twenty
 * cache keys and kill counts. Made from a seed, so the stores upstream and fastrsc are seeded with hold the same rows.
 */
final class Kit {

    static final int COINS = 10;
    static final int BONES = 20;
    static final int BIG_BONES = 413;
    static final int LOBSTER = 373;
    static final int SWORDFISH = 370;
    static final int SHARK = 546;
    static final int CAKE = 330;
    static final int BREAD = 138;
    static final int RUNE_PICKAXE = 1262;
    static final int BRONZE_PICKAXE = 156;
    static final int RUNE_AXE = 405;
    static final int BRONZE_AXE = 87;
    static final int NET = 376;
    static final int LOBSTER_POT = 375;
    static final int HARPOON = 379;
    static final int FLY_FISHING_ROD = 378;
    static final int FISHING_ROD = 377;
    static final int FISHING_BAIT = 380;
    static final int FEATHER = 381;
    static final int BIG_NET = 548;
    static final int SLEEPING_BAG = 1263;

    /** Worn by a fighter, by its defence: helmet, body, legs, shield; by its attack: the scimitar. */
    private static final int[][] ARMOUR = {{110, 119, 122, 130}, {111, 120, 123, 131}, {112, 120, 123, 404}};
    private static final int[] SCIMITARS = {85, 86, 398};

    static final java.util.Set<Integer> FOOD = java.util.Set.of(LOBSTER, SWORDFISH, SHARK, CAKE, BREAD, 332, 333, 335, 336, 350, 352,
            355, 357, 359, 362, 364, 367, 132);

    /** What a gatherer keeps at the bank: its tools and bait. */
    static final java.util.Set<Integer> TOOLS = java.util.Set.of(RUNE_PICKAXE, BRONZE_PICKAXE, RUNE_AXE, BRONZE_AXE, NET, LOBSTER_POT,
            HARPOON, FLY_FISHING_ROD, FISHING_ROD, FISHING_BAIT, FEATHER, BIG_NET, SLEEPING_BAG, COINS);

    private final Definitions defs;
    private final SkillTable skills;
    private final boolean equipmentTab;
    private final boolean fatigue;
    private final List<Integer> bankable = new ArrayList<>();

    Kit(Definitions defs, SkillTable skills, boolean equipmentTab, boolean fatigue) {
        this.defs = defs;
        this.skills = skills;
        this.equipmentTab = equipmentTab;
        this.fatigue = fatigue;
        for (int i = 0; i < Math.min(1290, defs.items().size()); i++) {
            ItemDef d = defs.items().get(i);
            if (d != null && !d.isUntradable() && d.name() != null && !d.name().isBlank() && !d.name().toLowerCase().contains("quest")) {
                bankable.add(i);
            }
        }
    }

    /** The skill's level an activity is done at, which the plan reads to pick what it can work. */
    int level(CharacterRow row, String skill) {
        int i = skills.index(skill);
        return i < 0 ? 1 : row.maxLevel()[i];
    }

    CharacterRow row(String name, String hash, Mix.Plan plan, long seed) {
        SplittableRandom r = new SplittableRandom(seed);
        int n = skills.count();
        int[] level = new int[n];
        for (int i = 0; i < n; i++) {
            level[i] = Math.max(skills.minLevels()[i], r.nextInt(1, 45));
        }
        set(level, "Hits", 30 + r.nextInt(40));
        switch (plan.kind()) {
            case MINE -> set(level, "Mining", 30 + r.nextInt(70));
            case CHOP -> set(level, "Woodcutting", 30 + r.nextInt(70));
            case FISH -> set(level, "Fishing", 40 + r.nextInt(60));
            case STALL, PICKPOCKET -> set(level, "Thieving", 40 + r.nextInt(60));
            case FIGHT -> {
                int c = 35 + r.nextInt(50);
                set(level, "Attack", c);
                set(level, "Defense", c + r.nextInt(-5, 6));
                set(level, "Strength", c + r.nextInt(-5, 6));
                set(level, "Hits", c + r.nextInt(0, 10));
            }
            default -> {}
        }
        long[] xp = new long[n];
        for (int i = 0; i < n; i++) {
            xp[i] = SkillTable.experienceForLevel(level[i]) + r.nextInt(0, 400);
        }
        List<CharacterRow.Slot> inv = new ArrayList<>();
        List<CharacterRow.Slot> worn = new ArrayList<>();
        switch (plan.kind()) {
            case MINE -> add(inv, level(level, "Mining") >= 41 ? RUNE_PICKAXE : BRONZE_PICKAXE, 1);
            case CHOP -> add(inv, level(level, "Woodcutting") >= 41 ? RUNE_AXE : BRONZE_AXE, 1);
            case FISH -> {
                add(inv, NET, 1);
                add(inv, LOBSTER_POT, 1);
                add(inv, HARPOON, 1);
                add(inv, BIG_NET, 1);
                add(inv, FLY_FISHING_ROD, 1);
                add(inv, FISHING_ROD, 1);
                add(inv, FEATHER, 2000);
                add(inv, FISHING_BAIT, 2000);
            }
            case FIGHT -> {
                int tier = Math.min(2, (level(level, "Defense") - 20) / 20);
                for (int id : ARMOUR[Math.max(0, tier)]) {
                    wear(inv, worn, id);
                }
                wear(inv, worn, SCIMITARS[Math.max(0, Math.min(2, (level(level, "Attack") - 20) / 20))]);
                int food = tier >= 2 ? SHARK : tier == 1 ? SWORDFISH : LOBSTER;
                for (int i = 0; i < 14; i++) {
                    add(inv, food, 1);
                }
            }
            case STALL, PICKPOCKET -> {
                for (int i = 0; i < 6; i++) {
                    add(inv, LOBSTER, 1);
                }
            }
            default -> {
                for (int i = 0; i < 4; i++) {
                    add(inv, LOBSTER, 1);
                }
                for (int i = 0, k = r.nextInt(3, 8); i < k; i++) {
                    add(inv, bankable.get(r.nextInt(bankable.size())), 1);
                }
            }
        }
        // A check of the banking (-Dload.prefill): gatherers start nearly full.
        if (Boolean.getBoolean("load.prefill") && (plan.kind() == Atlas.Kind.MINE || plan.kind() == Atlas.Kind.CHOP
                || plan.kind() == Atlas.Kind.FISH)) {
            while (inv.size() < 27) {
                add(inv, 150, 1);
            }
        }
        if (fatigue && plan.kind() != Atlas.Kind.FIGHT) {
            add(inv, SLEEPING_BAG, 1);
        }
        add(inv, COINS, 5000 + r.nextInt(100_000));
        List<CharacterRow.Slot> bank = new ArrayList<>();
        java.util.Set<Integer> banked = new java.util.HashSet<>();
        for (int i = 0, k = r.nextInt(40, 161); i < k; i++) {
            int id = bankable.get(r.nextInt(bankable.size()));
            if (banked.add(id)) {
                bank.add(new CharacterRow.Slot(bank.size(), id, 1 + r.nextInt(r.nextBoolean() ? 5 : 2000), false, false));
            }
        }
        Map<String, Object> cache = new TreeMap<>();
        for (int i = 0; i < 20; i++) {
            cache.put("bench_note_" + i, r.nextInt(1000));
        }
        Map<Integer, Integer> quests = new LinkedHashMap<>();
        for (int i = 0, k = r.nextInt(6, 18); i < k; i++) {
            quests.put(r.nextInt(0, 50), r.nextInt(4) == 0 ? r.nextInt(1, 5) : -1);
        }
        int qp = 0;
        for (int v : quests.values()) {
            qp += v == -1 ? 2 : 0;
        }
        Map<Integer, Integer> kills = new TreeMap<>();
        for (int i = 0, k = r.nextInt(3, 12); i < k; i++) {
            kills.put(r.nextInt(0, 300), r.nextInt(1, 500));
        }
        int x = Grid.x(plan.site().start());
        int y = Grid.y(plan.site().start());
        return new CharacterRow(0, name, hash, 10, x, y, 0, 1, "127.0.0.1", 0, r.nextInt(4), qp, level, level.clone(), xp,
                reslot(inv), reslot(worn), bank, cache, quests, kills,
                new CharacterRow.Appearance(r.nextInt(10), r.nextInt(15), r.nextInt(15), r.nextInt(5), 1, 2, true),
                new CharacterRow.Counts(0, 0, r.nextInt(5000)), CharacterRow.Settings.DEFAULT, null, List.of(), List.of(), null);
    }

    private int level(int[] level, String skill) {
        int i = skills.index(skill);
        return i < 0 ? 1 : level[i];
    }

    private void set(int[] level, String skill, int v) {
        int i = skills.index(skill);
        if (i >= 0) {
            level[i] = Math.max(1, Math.min(99, v));
        }
    }

    private void add(List<CharacterRow.Slot> inv, int id, int amount) {
        if (inv.size() < 30) {
            inv.add(new CharacterRow.Slot(inv.size(), id, amount, false, false));
        }
    }

    /** A worn item: in the inventory marked wielded, or on the equipment tab where the world has one. */
    private void wear(List<CharacterRow.Slot> inv, List<CharacterRow.Slot> worn, int id) {
        if (equipmentTab) {
            worn.add(new CharacterRow.Slot(worn.size(), id, 1, false, true));
        } else if (inv.size() < 30) {
            inv.add(new CharacterRow.Slot(inv.size(), id, 1, false, true));
        }
    }

    private static List<CharacterRow.Slot> reslot(List<CharacterRow.Slot> in) {
        List<CharacterRow.Slot> out = new ArrayList<>();
        for (CharacterRow.Slot s : in) {
            out.add(new CharacterRow.Slot(out.size(), s.id(), s.amount(), s.noted(), s.wielded()));
        }
        return out;
    }

    boolean[] stackable() {
        boolean[] out = new boolean[defs.items().size()];
        for (int i = 0; i < out.length; i++) {
            ItemDef d = defs.items().get(i);
            out[i] = d != null && d.isStackable();
        }
        return out;
    }
}
