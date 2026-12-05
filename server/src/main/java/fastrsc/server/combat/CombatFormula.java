package fastrsc.server.combat;

import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Stream;

/**
 * Upstream's {@code CombatFormula} (event/rsc/impl/combat/CombatFormula.java) on the keyed streams. Melee:
 * the accuracy roll on ({@code melee-accuracy}, attacker), two draws for its {@code Math.random()}; the
 * damage roll on ({@code melee-damage}, attacker), drawn on a miss too and not at all for a max roll of 0
 * or less. Ranged: accuracy on ({@code ranged-accuracy}, attacker), damage on ({@code ranged-damage},
 * attacker) only on a hit.
 */
public final class CombatFormula {

    static final int ATTACK = 0;
    static final int DEFENSE = 1;
    static final int STRENGTH = 2;
    /** A player's ranged skill; an NPC's ranged level is never read here, as an NPC never ranges through it. */
    static final int RANGED = 4;

    /** {@code Prayers}: the three of each kind, weakest first. */
    static final int THICK_SKIN = 0;
    static final int BURST_OF_STRENGTH = 1;
    static final int CLARITY_OF_THOUGHT = 2;
    static final int ROCK_SKIN = 3;
    static final int SUPERHUMAN_STRENGTH = 4;
    static final int IMPROVED_REFLEXES = 5;
    static final int STEEL_SKIN = 9;
    static final int ULTIMATE_STRENGTH = 10;
    static final int INCREDIBLE_REFLEXES = 11;

    /** A mob's equipment points: aim, power, armour; an NPC's are all 0 (Npc.java:278-288). */
    interface Points {
        int aim(Mob m);

        int power(Mob m);

        int armour(Mob m);
    }

    private final Combat combat;
    private final Points points;

    CombatFormula(Combat combat, Points points) {
        this.combat = combat;
        this.points = points;
    }

    /**
     * {@code doMeleeDamage} (CombatFormula.java:154-191): the accuracy and damage rolls; a hit on a player
     * tracked against its source, the defense cape's roll halving it; then the hitter's attack cape
     * rolling the accuracy again after each miss it catches, and the strength cape's roll on a damage
     * of half the maximum or more, adding a fifth of the maximum to a hit. Each cape rolls only when worn
     * (SkillCapes.java:27-59, :77-135).
     */
    int doMeleeDamage(Mob source, Mob victim) {
        boolean isHit = meleeAccuracy(source, victim);
        boolean wasHit = isHit;
        int damage = meleeDamage(source);
        if (victim instanceof Player v && isHit) {
            int damageToPlayer = damage;
            int blocked = 0;
            if (combat.cape(v, Combat.DEFENSE_CAPE, "cape-defense", 35) && damageToPlayer > 0) {
                damage /= 2;
                blocked = damage;
            }
            v.trackDamage(source, damageToPlayer, blocked);
        }
        if (source instanceof Player p) {
            while (!isHit && combat.cape(p, Combat.ATTACK_CAPE, "cape-attack", 35)) {
                isHit = meleeAccuracy(source, victim);
            }
            if (!wasHit && isHit) {
                Combat.message(p, "@red@Your Attack cape has prevented a zero hit");
            }
            double maximum = (double) (maxRoll(source) + 320) / 640;
            // strengthCape rolls before it tests the hit (SkillCapes.java:121-127).
            if (damage >= maximum * 0.5 && combat.cape(p, Combat.STRENGTH_CAPE, "cape-strength", 35) && isHit) {
                damage = (int) (damage + maximum * 0.2);
                Combat.message(p, "@ora@Your Strength cape has granted you a critical hit");
            }
        }
        return isHit ? damage : 0;
    }

    /**
     * {@code doRangedDamage} (CombatFormula.java:202-215), its accuracy {@code getRangedAccuracy} (:270-273): the accuracy roll on ({@code ranged-accuracy},
     * attacker), then on a hit only the damage on ({@code ranged-damage}, attacker); with the ranged cape
     * U[0, 2 × max hit − 1].
     */
    int doRangedDamage(Mob source, int bowId, int arrowId, Mob victim, boolean skillCape) {
        double accuracy = (level(source, RANGED) + (source.isPlayer() ? 8 : 0)) * (rangedAim(bowId) + 1 + 64);
        boolean isHit = hit(accuracy, defence(victim), combat.stream(Combat.RANGED_ACCURACY, source));
        if (!isHit) {
            return 0;
        }
        if (skillCape) {
            int maxHit = (rangedMaxRoll(source, bowId, arrowId) + 320) / 640;
            return combat.stream(Combat.RANGED_DAMAGE, source).nextInt(maxHit * 2);
        }
        return (combat.stream(Combat.RANGED_DAMAGE, source).nextInt(rangedMaxRoll(source, bowId, arrowId)) + 320) / 640;
    }

    /** {@code getRangedDamage} (CombatFormula.java:239-244). */
    private int rangedMaxRoll(Mob source, int bowId, int arrowId) {
        int bonus = source.isPlayer() ? 8 : 0;
        int power = world().config.retro().retroRangedDamage() ? rangedPowerRetro(bowId) : rangedPower(arrowId);
        double maxRoll = (level(source, RANGED) + bonus) * (power + 1 + 64);
        return (int) maxRoll;
    }

    private fastrsc.server.model.GameWorld world() {
        return combat.world;
    }

    /** {@code rangedPowerRetro} (CombatFormula.java:338-350). */
    private static int rangedPowerRetro(int bowId) {
        return switch (bowId) {
            case 189 -> 14;
            case 188 -> 20;
            case 60, 59 -> 22;
            default -> 0;
        };
    }

    /** {@code rangedPower} (CombatFormula.java:355-443): by the ammunition, or the thrown item. */
    private static int rangedPower(int arrowId) {
        return switch (arrowId) {
            case 1013, 1122, 11, 574 -> 15;
            case 1015, 1123 -> 17;
            case 638, 639, 190, 592 -> 20;
            case 1024, 1124 -> 22;
            case 640, 641, 1068, 1125, 1076, 1128 -> 25;
            case 1069, 1126 -> 27;
            case 1070, 1127, 642, 643, 786, 1075, 1129 -> 30;
            case 644, 645, 1077, 1130, 1081, 1132 -> 35;
            case 646, 647, 1078, 1131 -> 40;
            case 1079, 1133 -> 45;
            case 1080, 1134, 1449, 1450, 1451, 1452 -> 50;
            case 827, 1135 -> 29;
            case 1088, 1136 -> 37;
            case 1089, 1137 -> 46;
            case 1090, 1138 -> 53;
            case 1091, 1139 -> 61;
            case 1092, 1140 -> 69;
            default -> 0;
        };
    }

    /** {@code rangedAim} (CombatFormula.java:448-538): by the bow, or the thrown item. */
    private static int rangedAim(int bowId) {
        return switch (bowId) {
            case 189 -> 10;
            case 60, 59 -> 12;
            case 188, 649 -> 15;
            case 651, 648 -> 20;
            case 1013, 1122, 653, 650 -> 25;
            case 1015, 1123, 1076, 1128, 655, 652 -> 30;
            case 1024, 1124, 1075, 1129, 657, 654 -> 35;
            case 1068, 1125, 1081, 1132, 1077, 1130, 656, 1453 -> 40;
            case 1069, 1126, 1078, 1131 -> 45;
            case 1070, 1127, 1079, 1133 -> 50;
            case 1080, 1134 -> 55;
            case 827, 1135 -> 25;
            case 1088, 1136 -> 33;
            case 1089, 1137 -> 41;
            case 1090, 1138 -> 49;
            case 1091, 1139 -> 57;
            case 1092, 1140 -> 65;
            default -> 0;
        };
    }

    /** {@code calculateAccuracy} (CombatFormula.java:109-123): a hit on {@code r <= hitChance}, two draws. */
    private static boolean hit(double accuracy, double defence, Stream s) {
        double hitChance;
        if (accuracy > defence) {
            hitChance = 1 - ((defence + 2) / (2 * (accuracy + 1)));
        } else {
            hitChance = accuracy / (2 * (defence + 1));
        }
        return s.nextDouble() <= hitChance;
    }

    /** {@code calculateMeleeDamage} (CombatFormula.java:32-36). */
    private int meleeDamage(Mob source) {
        int maxRoll = maxRoll(source);
        if (maxRoll <= 0) {
            return 0;
        }
        return (combat.stream(Combat.MELEE_DAMAGE, source).nextInt(maxRoll) + 320) / 640;
    }

    /** {@code calculateMeleeAccuracy} and {@code calculateAccuracy} (CombatFormula.java:109-136): a hit on {@code r <= hitChance}. */
    private boolean meleeAccuracy(Mob source, Mob victim) {
        return hit(accuracy(source), defence(victim), combat.stream(Combat.MELEE_ACCURACY, source));
    }

    /** {@code getMeleeDamage} (CombatFormula.java:222-231). */
    int maxRoll(Mob source) {
        int style = styleBonus(source, STRENGTH);
        double prayer = prayerBonus(source, BURST_OF_STRENGTH, SUPERHUMAN_STRENGTH, ULTIMATE_STRENGTH);
        int bonus = source.isPlayer() ? 8 : 0;
        double maxRoll = (Math.floor(level(source, STRENGTH) * prayer) + bonus + style) * (points.power(source) + 64);
        return (int) maxRoll;
    }

    /** {@code getMeleeDefence} (CombatFormula.java:252-260). */
    private double defence(Mob m) {
        int style = styleBonus(m, DEFENSE);
        double prayer = prayerBonus(m, THICK_SKIN, ROCK_SKIN, STEEL_SKIN);
        int bonus = m.isPlayer() ? 8 : 0;
        return (Math.floor(level(m, DEFENSE) * prayer) + bonus + style) * (points.armour(m) + 64);
    }

    /** {@code getMeleeAccuracy} (CombatFormula.java:281-290). */
    private double accuracy(Mob m) {
        int style = styleBonus(m, ATTACK);
        double prayer = prayerBonus(m, CLARITY_OF_THOUGHT, IMPROVED_REFLEXES, INCREDIBLE_REFLEXES);
        int bonus = m.isPlayer() ? 8 : 0;
        return (Math.floor(level(m, ATTACK) * prayer) + bonus + style) * (points.aim(m) + 64);
    }

    /** {@code styleBonus} (CombatFormula.java:299-309): controlled 1 to each, the style's own skill 3. */
    static int styleBonus(Mob m, int skill) {
        if (!(m instanceof Player p)) {
            return 0;
        }
        int style = p.combatStyle;
        if (style == 0) {
            return 1;
        }
        return (skill == ATTACK && style == 2) || (skill == DEFENSE && style == 3) || (skill == STRENGTH && style == 1) ? 3 : 0;
    }

    /** {@code addPrayers} (CombatFormula.java:317-331): the strongest active of the three. */
    static double prayerBonus(Mob m, int p1, int p2, int p3) {
        if (m instanceof Player p) {
            if (prayer(p, p3)) {
                return 1.15D;
            }
            if (prayer(p, p2)) {
                return 1.1D;
            }
            if (prayer(p, p1)) {
                return 1.05D;
            }
        }
        return 1.0D;
    }

    private static boolean prayer(Player p, int id) {
        return id < p.prayers.length && p.prayers[id];
    }

    static int level(Mob m, int skill) {
        return m instanceof Player p ? p.level[skill] : ((Npc) m).level[skill];
    }
}
