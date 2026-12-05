package fastrsc.server.player;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;

/**
 * OpenPK's points options, interface option 13 on a world with {@code want_openpk_points} ({@code handlePoints},
 * InterfaceOptionHandler.java:738-1026): a stat's experience traded for points at four experience a point, or points for
 * experience, and points for coins at the conf's ratio. The presets have no case and do nothing.
 */
final class Points {

    /** {@code PointsOptions} (constants/custom/PointsOptions.java). */
    static final int REDUCE_DEFENSE = 0;
    static final int INCREASE_DEFENSE = 1;
    static final int INCREASE_ATTACK = 2;
    static final int INCREASE_STRENGTH = 3;
    static final int INCREASE_RANGED = 4;
    static final int INCREASE_PRAYER = 5;
    static final int INCREASE_MAGIC = 6;
    static final int REDUCE_ATTACK = 7;
    static final int REDUCE_STRENGTH = 8;
    static final int REDUCE_RANGED = 9;
    static final int REDUCE_PRAYER = 10;
    static final int REDUCE_MAGIC = 11;
    static final int POINTS_TO_GP = 12;

    /**
     * The least amount whose experience, four times it, wraps an {@code int}. Upstream tests the amount only for being
     * negative (InterfaceOptionHandler.java:740), so a reduce of this much or more passes every check on the wrapped
     * experience (:748-760, :965-991) and grants the amount as points: a coin mint. fastrsc refuses it as a negative
     * amount is refused, a deliberate deviation (design §2, U4).
     */
    static final int WRAPPING_AMOUNT = 1 << 29;

    private static final int COINS = 10;

    private final GameWorld world;
    private final Items items;
    private final Experience experience;
    private final int attack;
    private final int defense;
    private final int strength;
    private final int ranged;
    private final int prayer;
    private final int magic;

    Points(GameWorld world, Items items) {
        this.world = world;
        this.items = items;
        this.experience = new Experience(world);
        this.attack = world.skills.index("Attack");
        this.defense = world.skills.index("Defense");
        this.strength = world.skills.index("Strength");
        this.ranged = world.skills.index("Ranged");
        this.prayer = world.skills.index("Prayer");
        this.magic = world.skills.index("Magic");
    }

    /** Whether the amount is refused before the option is looked at: a negative one, or one whose experience wraps. */
    static boolean refused(int option, int amount) {
        return amount < 0 || option <= REDUCE_MAGIC && amount >= WRAPPING_AMOUNT;
    }

    /** {@code handlePoints} (InterfaceOptionHandler.java:738-963); a preset (13 to 18) has no case. */
    void handle(Player p, int option, int amount) {
        if (refused(option, amount)) {
            Items.message(p, "Please enter a positive number.");
            return;
        }
        switch (option) {
            case REDUCE_DEFENSE -> reduceMelee(p, defense, amount);
            case INCREASE_DEFENSE -> increaseMelee(p, defense, amount);
            case INCREASE_ATTACK -> increaseMelee(p, attack, amount);
            case INCREASE_STRENGTH -> increaseMelee(p, strength, amount);
            case INCREASE_RANGED -> increase(p, ranged, amount);
            case INCREASE_PRAYER -> {
                int points = amount * 4;
                if (!increaseAllowed(p, points, prayer)) {
                    return;
                }
                experience.addExperience(p, prayer, points);
                clampPrayer(p);
                subtractPoints(p, amount);
            }
            case INCREASE_MAGIC -> increase(p, magic, amount);
            case REDUCE_ATTACK -> reduceMelee(p, attack, amount);
            case REDUCE_STRENGTH -> reduceMelee(p, strength, amount);
            case REDUCE_RANGED -> reduce(p, ranged, amount);
            case REDUCE_PRAYER -> {
                int points = amount * 4;
                if (!reduceAllowed(p, points, prayer)) {
                    return;
                }
                experience.setExperience(p, prayer, p.xp[prayer] - points);
                clampPrayer(p);
                addPoints(p, amount);
                world.checkEquipment.accept(p);
            }
            case REDUCE_MAGIC -> reduce(p, magic, amount);
            case POINTS_TO_GP -> pointsToGp(p, amount);
            default -> {}
        }
    }

    /** A melee stat's reduce (InterfaceOptionHandler.java:746-763, :845-863, :864-882): the hits a third as much, kept at 10 and 1,154. */
    private void reduceMelee(Player p, int stat, int amount) {
        int points = amount * 4;
        if (!reduceAllowed(p, points, stat)) {
            return;
        }
        experience.setExperience(p, stat, p.xp[stat] - points);
        experience.setExperience(p, SkillTable.HITS, p.xp[SkillTable.HITS] - points / 3);
        // A deliberate deviation (design §2, U100): upstream's setSkill(HITS, 10, 4616) sets the current level and the
        // experience, the maximum left below 10 (InterfaceOptionHandler.java:754-756, Skills.java:100-104).
        if (p.maxLevel[SkillTable.HITS] < 10) {
            experience.setExperience(p, SkillTable.HITS, 4616);
        }
        if (p.xp[SkillTable.HITS] < 1154) {
            experience.setExperience(p, SkillTable.HITS, 1154);
        }
        addPoints(p, amount);
        world.checkEquipment.accept(p);
    }

    /** Ranged's or magic's reduce (InterfaceOptionHandler.java:883-893, :918-928). */
    private void reduce(Player p, int stat, int amount) {
        int points = amount * 4;
        if (!reduceAllowed(p, points, stat)) {
            return;
        }
        experience.setExperience(p, stat, p.xp[stat] - points);
        addPoints(p, amount);
        world.checkEquipment.accept(p);
    }

    /** A melee stat's increase (InterfaceOptionHandler.java:765-800): the hits a third as much. */
    private void increaseMelee(Player p, int stat, int amount) {
        int points = amount * 4;
        if (!increaseAllowed(p, points, stat)) {
            return;
        }
        experience.addExperience(p, stat, points);
        experience.addExperience(p, SkillTable.HITS, points / 3);
        subtractPoints(p, amount);
    }

    /** Ranged's or magic's increase (InterfaceOptionHandler.java:801-811, :834-844). */
    private void increase(Player p, int stat, int amount) {
        int points = amount * 4;
        if (!increaseAllowed(p, points, stat)) {
            return;
        }
        experience.addExperience(p, stat, points);
        subtractPoints(p, amount);
    }

    /** The prayer kept to its maximum, which is kept at 1 at least (InterfaceOptionHandler.java:819-829, :902-912). */
    private void clampPrayer(Player p) {
        int max = p.maxLevel[prayer];
        int current = p.level[prayer];
        if (max < 1) {
            setSkill(p, prayer, 1, 0);
            max = 1;
        }
        if (current > max) {
            Experience.setLevel(world, p, prayer, max);
        } else if (current < 0) {
            Experience.setLevel(world, p, prayer, 0);
        }
    }

    /** {@code Skills.setSkill} (Skills.java:100-104): the current level and the experience, the maximum left alone. */
    private void setSkill(Player p, int skill, int level, int exp) {
        p.level[skill] = level;
        p.xp[skill] = exp;
        Experience.sendStat(world, p, skill);
    }

    /** {@code addOpenPkPoints}, then {@code sendPoints}: the count goes out twice (Player.java:3084-3087, ActionSender.java:481-485). */
    private static void addPoints(Player p, long amount) {
        Experience.addOpenPkPoints(p, amount);
        p.send(new Outbound.OpenPkPoints(p.openPkPoints));
    }

    /** {@code subtractOpenPkPoints}, then {@code sendPoints} (Player.java:3089-3092). */
    private static void subtractPoints(Player p, long amount) {
        p.openPkPoints -= amount;
        p.send(new Outbound.OpenPkPoints(p.openPkPoints));
        p.send(new Outbound.OpenPkPoints(p.openPkPoints));
    }

    /** {@code checkReduceLevelReqs} (InterfaceOptionHandler.java:965-991), on the game clock as the reference reads it. */
    private boolean reduceAllowed(Player p, int points, int stat) {
        if (!common(p)) {
            return false;
        }
        if (p.xp[stat] < points) {
            Items.message(p, "You do not have that much exp in that stat");
            return false;
        }
        if (points > cap()) {
            Items.message(p, "You cannot decrease your exp that much");
            return false;
        }
        return true;
    }

    /** {@code checkIncreaseLevelReqs} (InterfaceOptionHandler.java:992-1025); the warning past the cap is only logged. */
    private boolean increaseAllowed(Player p, int points, int stat) {
        if (!common(p)) {
            return false;
        }
        if (p.openPkPoints < points / 4) {
            Items.message(p, "You do not have enough points");
            return false;
        }
        if (points > cap() || Xp.add(world.uncappedExperience, p.xp[stat], points) > cap()) {
            Items.message(p, "You cannot increase your exp that much");
            return false;
        }
        if (p.xp[stat] >= cap()) {
            if (p.xp[stat] > cap()) {
                world.log("Player " + p.username + " has exp higher than the exp cap for stat " + stat + " , this shouldn't be possible...");
            }
            Items.message(p, "You have reached the maximum exp for that stat");
            return false;
        }
        return true;
    }

    /** The checks both share (InterfaceOptionHandler.java:966-981, :993-1008). */
    private boolean common(Player p) {
        if (fastrsc.server.npc.NpcAi.inWilderness(p.x, p.y)) {
            Items.message(p, "You cannot do that in the wilderness");
            return false;
        }
        if (p.duel.active) {
            Items.message(p, "You cannot do that while dueling");
            return false;
        }
        if (p.inCombat()) {
            Items.message(p, "You cannot do that whilst fighting");
            return false;
        }
        if (world.gameTime() - p.combatTimer < 10000) {
            Items.message(p, "You must be out of combat for 10 seconds before changing stats");
            return false;
        }
        return true;
    }

    /** {@code Skills.originalCurveExperienceArray[PLAYER_LEVEL_LIMIT - 2]}: the experience of the top level. */
    private int cap() {
        return SkillTable.curve(world.config.game().playerLevelLimit() - 2);
    }

    /**
     * POINTS_TO_GP (InterfaceOptionHandler.java:930-961): at most what fits an {@code int} of coins at the ratio, into the
     * inventory, or onto the ground for 145 ticks, the player's; the points taken at the ratio.
     */
    private void pointsToGp(Player p, int amount) {
        if (p.duel.active) {
            Items.message(p, "You cannot do that while dueling");
            return;
        }
        if (p.inCombat()) {
            Items.message(p, "You cannot do that whilst fighting");
            return;
        }
        int ratio = world.config.custom().openpkPointsToGpRatio();
        int coins = amount;
        if ((long) coins * ratio > Integer.MAX_VALUE) {
            coins = Integer.MAX_VALUE / ratio;
            Items.message(p, "You can't convert that many points at once!");
            Items.message(p, "Your converted points has been adjusted to " + coins);
        }
        if (p.openPkPoints < (long) coins * ratio) {
            Items.message(p, "You do not have enough points!");
            return;
        }
        if (Player.INVENTORY_SIZE - p.inventory.size() >= items.requiredInventorySlots(p, COINS, coins, false)) {
            var _ = items.inventoryAdd(p, COINS, coins, false, false);
            items.entry().sendInventory(p);
        } else {
            world.left(world.dropItem(COINS, coins, false, p, p.x, p.y, false, 145), p, fastrsc.server.audit.AuditLog.OVERFLOW);
            Items.message(p, "You don't have room to hold the gp. It falls to the ground!");
        }
        subtractPoints(p, (long) coins * ratio);
    }
}
