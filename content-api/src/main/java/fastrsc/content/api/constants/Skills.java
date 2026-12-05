package fastrsc.content.api.constants;

import java.util.List;

/**
 * Upstream's {@code Skills} (constants/Skills.java), the world's skill table: each skill's long and short
 * name, in id order.
 */
public class Skills {

    private final List<String> longNames;
    private final List<String> shortNames;

    /**
     * Skills.java:210-256: the engine's table, whose short names differ from the long ones only on the
     * authentic table (Woodcutting to Woodcut, Skills.java:239; the retro one keeps the long name, :222).
     */
    public Skills(fastrsc.server.login.SkillTable table) {
        this.longNames = table.names();
        this.shortNames = table.shortNames();
    }

    public static final int CONTROLLED_MODE = 0;
    public static final int AGGRESSIVE_MODE = 1;

    /** Skills.java:266-268: the short name. */
    public String getSkillName(int skillIndex) {
        return shortNames.get(skillIndex);
    }

    /** Skills.java:270-272. */
    public int getSkillsCount() {
        return longNames.size();
    }

    /** Skills.java:274-283: the first whose short or long name matches, ignoring case; -1 for none. */
    public int getSkillIndex(String skillName) {
        for (int i = 0; i < longNames.size(); i++) {
            if (shortNames.get(i).equalsIgnoreCase(skillName) || longNames.get(i).equalsIgnoreCase(skillName)) {
                return i;
            }
        }
        return -1;
    }

    public static final String NONE = "NONE";
    public static final String CRAFTING = "CRAFTING";
}
