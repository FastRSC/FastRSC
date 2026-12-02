package fastrsc.content.api.constants;

import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Upstream's {@code Skill} (constants/Skill.java): a named skill whose index comes from the world's skill
 * table, looked up by name on every {@code id()} (Skill.java:59-65). The table is one per JVM, as
 * upstream's {@code nameMap} is, so a JVM may only host worlds whose tables agree: a second, different
 * table is refused (upstream refuses any second one, Skill.java:85-91).
 */
public final class Skill {

    private static final Map<String, Integer> NAME_MAP = new HashMap<>();
    private static List<String> table;

    public static final Skill NONE = new Skill("NONE");
    public static final Skill ATTACK = new Skill("ATTACK");
    public static final Skill DEFENSE = new Skill("DEFENSE");
    public static final Skill STRENGTH = new Skill("STRENGTH");
    public static final Skill HITS = new Skill("HITS");
    public static final Skill RANGED = new Skill("RANGED");
    public static final Skill PRAYER = new Skill("PRAYER");
    public static final Skill MAGIC = new Skill("MAGIC");
    public static final Skill COOKING = new Skill("COOKING");
    public static final Skill WOODCUTTING = new Skill("WOODCUTTING");
    public static final Skill FLETCHING = new Skill("FLETCHING");
    public static final Skill FISHING = new Skill("FISHING");
    public static final Skill FIREMAKING = new Skill("FIREMAKING");
    public static final Skill CRAFTING = new Skill("CRAFTING");
    public static final Skill SMITHING = new Skill("SMITHING");
    public static final Skill MINING = new Skill("MINING");
    public static final Skill HERBLAW = new Skill("HERBLAW");
    public static final Skill AGILITY = new Skill("AGILITY");
    public static final Skill THIEVING = new Skill("THIEVING");
    public static final Skill RUNECRAFT = new Skill("RUNECRAFT");
    public static final Skill HARVESTING = new Skill("HARVESTING");
    public static final Skill PRAYGOOD = new Skill("PRAYGOOD");
    public static final Skill PRAYEVIL = new Skill("PRAYEVIL");
    public static final Skill GOODMAGIC = new Skill("GOODMAGIC");
    public static final Skill EVILMAGIC = new Skill("EVILMAGIC");
    public static final Skill INFLUENCE = new Skill("INFLUENCE");

    private final String name;

    private Skill(String name) {
        this.name = name;
    }

    /** The skill's index in the table, or -1 where the world has no such skill (Skill.java:59-65, 82-84). */
    public Integer id() {
        return NAME_MAP.getOrDefault(name, -1);
    }

    public String name() {
        return name;
    }

    /** The world's skill names, in index order, as the engine's {@code SkillTable} lists them. */
    public static synchronized void init(List<String> names) {
        List<String> upper = names.stream().map(n -> n.toUpperCase(Locale.ROOT)).toList();
        if (table != null) {
            if (!table.equals(upper)) {
                throw new IllegalStateException("a second skill table in one JVM: " + upper + " after " + table);
            }
            return;
        }
        table = upper;
        for (int i = 0; i < upper.size(); i++) {
            NAME_MAP.put(upper.get(i), i);
        }
    }
}
