package fastrsc.server.combat;

import static fastrsc.server.combat.CombatFormula.ATTACK;
import static fastrsc.server.combat.CombatFormula.DEFENSE;
import static fastrsc.server.combat.CombatFormula.RANGED;
import static fastrsc.server.combat.CombatFormula.STRENGTH;
import static fastrsc.server.combat.CombatFormula.level;
import static fastrsc.server.combat.CombatFormula.prayerBonus;
import static fastrsc.server.combat.CombatFormula.styleBonus;

import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;

/**
 * Upstream's {@code OSRSCombatFormula} (event/rsc/impl/combat/OSRSCombatFormula.java), picked by
 * {@code osrs_combat_melee} (CombatEvent.java:184-188) and {@code osrs_combat_ranged} (RangeUtils.java:233-239), on
 * the RSC formula's streams: the hit on ({@code melee-accuracy} or {@code ranged-accuracy}, attacker), one
 * {@code Math.random()}; the damage U[0, max hit] on ({@code melee-damage} or {@code ranged-damage}, attacker), drawn
 * on a melee miss too and for ranged only on a hit (OSRSCombatFormula.java:20-29).
 */
final class OsrsCombatFormula {

    private final Combat combat;
    private final CombatFormula.Points points;

    OsrsCombatFormula(Combat combat, CombatFormula.Points points) {
        this.combat = combat;
        this.points = points;
    }

    /**
     * {@code Melee.doMeleeDamage} (OSRSCombatFormula.java:145-173): an NPC under 5 strength never rolls; then the
     * hit and the damage, the attack cape re-rolling the hit after each miss it catches, and the strength cape on a
     * damage of half the max hit or more adding a fifth of it. A hit on a player is not tracked against its source
     * and the defense cape never rolls, unlike the RSC formula (CombatFormula.java:158-173).
     */
    int meleeDamage(Mob attacker, Mob defender) {
        if (attacker instanceof Npc && level(attacker, STRENGTH) < 5) {
            return 0;
        }
        double hitChance = meleeHitChance(meleeAttackRoll(attacker), meleeDefenceRoll(defender));
        boolean isHit = rollHit(hitChance, Combat.MELEE_ACCURACY, attacker);
        boolean wasHit = isHit;
        int damage = rollDamage(meleeMaxHit(attacker), Combat.MELEE_DAMAGE, attacker);
        if (attacker instanceof Player p) {
            while (!isHit && combat.cape(p, Combat.ATTACK_CAPE, "cape-attack", 35)) {
                isHit = rollHit(hitChance, Combat.MELEE_ACCURACY, attacker);
            }
            if (!wasHit && isHit) {
                Combat.message(p, "@red@Your Attack cape has prevented a zero hit");
            }
            int maxHit = meleeMaxHit(attacker);
            // strengthCape rolls before it tests the hit (SkillCapes.java:121-127).
            if (damage >= maxHit - (maxHit * 0.5) && combat.cape(p, Combat.STRENGTH_CAPE, "cape-strength", 35) && isHit) {
                damage = (int) (damage + maxHit * 0.2);
                Combat.message(p, "@ora@Your Strength cape has granted you a critical hit");
            }
        }
        return isHit ? damage : 0;
    }

    /**
     * {@code Ranged.doRangedDamage} (OSRSCombatFormula.java:256-259): the hit, then on a hit the damage up to the max
     * hit, doubled with the ranged cape.
     */
    int rangedDamage(Mob attacker, int bowId, int arrowId, Mob defender, boolean skillCape) {
        double hitChance = rangedHitChance(rangedAttackRoll(level(attacker, RANGED), bowId), rangedDefenceRoll(defender));
        if (!rollHit(hitChance, Combat.RANGED_ACCURACY, attacker)) {
            return 0;
        }
        return rollDamage(rangedMaxHit(level(attacker, RANGED), arrowId) * (skillCape ? 2 : 1), Combat.RANGED_DAMAGE, attacker);
    }

    /** {@code rollHit} (OSRSCombatFormula.java:20-22): {@code hitChance >= Math.random()}. */
    private boolean rollHit(double hitChance, String stream, Mob attacker) {
        return hitChance >= combat.stream(stream, attacker).nextDouble();
    }

    /** {@code rollDamage} through {@code DataConversions.random(0, maxHit)} (DataConversions.java:493-495). */
    private int rollDamage(int maxHit, String stream, Mob attacker) {
        return combat.stream(stream, attacker).nextInt(maxHit + 1);
    }

    /** {@code calcEffectiveStrength} and {@code calcMaxHit} (OSRSCombatFormula.java:44-64). */
    private int meleeMaxHit(Mob m) {
        int effective = (int) (level(m, STRENGTH)
                * prayerBonus(m, CombatFormula.BURST_OF_STRENGTH, CombatFormula.SUPERHUMAN_STRENGTH, CombatFormula.ULTIMATE_STRENGTH))
                + styleBonus(m, STRENGTH) + 8;
        return meleeMaxHit(effective, points.power(m));
    }

    static int meleeMaxHit(int effectiveStrength, int power) {
        return (effectiveStrength * (power + 64) + 320) / 640;
    }

    /** {@code calcEffectiveAttackLevel} and {@code calcAttackRoll} (OSRSCombatFormula.java:75-92). */
    private int meleeAttackRoll(Mob m) {
        int effective = (int) (level(m, ATTACK)
                * prayerBonus(m, CombatFormula.CLARITY_OF_THOUGHT, CombatFormula.IMPROVED_REFLEXES, CombatFormula.INCREDIBLE_REFLEXES))
                + styleBonus(m, ATTACK) + 8;
        return effective * (points.aim(m) + 64);
    }

    /**
     * {@code calcDefenseRoll} (OSRSCombatFormula.java:120-126): an NPC's from its defense level alone, a player's
     * from {@code calcEffectiveDefense} (:103-110) and its armour.
     */
    private int meleeDefenceRoll(Mob m) {
        if (m instanceof Npc) {
            return (level(m, DEFENSE) + 9) * 64;
        }
        int effective = (int) (level(m, DEFENSE)
                * prayerBonus(m, CombatFormula.THICK_SKIN, CombatFormula.ROCK_SKIN, CombatFormula.STEEL_SKIN))
                + styleBonus(m, DEFENSE) + 8;
        return effective * (points.armour(m) + 64);
    }

    /** {@code Melee.calcHitChance} (OSRSCombatFormula.java:134-143), its lower branch one minus the usual chance. */
    static double meleeHitChance(int attackRoll, int defenceRoll) {
        if (attackRoll > defenceRoll) {
            return 1 - ((defenceRoll + 2.0) / (2.0 * (attackRoll + 1.0)));
        }
        return 1 - (attackRoll / (2.0 * (defenceRoll + 1.0)));
    }

    /** {@code Ranged.calcMaxHit} (OSRSCombatFormula.java:186-199): rounded to the nearest. */
    static int rangedMaxHit(int rangedLevel, int arrowId) {
        return (int) (0.5 + (((rangedLevel + 8) * (rangedPower(arrowId) + 64.0)) / 640.0));
    }

    /** {@code Ranged.calcAttackRoll} (OSRSCombatFormula.java:207-220). */
    static int rangedAttackRoll(int rangedLevel, int bowId) {
        return (rangedLevel + 8) * (rangedAim(bowId) + 64);
    }

    /** {@code Ranged.calcDefenseRoll} (OSRSCombatFormula.java:227-229): a player's armour and style are not read. */
    private static int rangedDefenceRoll(Mob m) {
        return (level(m, DEFENSE) + 9) * 64;
    }

    /** {@code Ranged.calcHitChance} (OSRSCombatFormula.java:237-246). */
    static double rangedHitChance(int attackRoll, int defenceRoll) {
        if (attackRoll > defenceRoll) {
            return 1.0 - ((defenceRoll + 2.0) / (2.0 * attackRoll + 1.0));
        }
        return attackRoll / (2.0 * defenceRoll + 1.0);
    }

    /** {@code Ranged.rangedPower} (OSRSCombatFormula.java:264-345): by the ammunition, or the thrown item. */
    static int rangedPower(int arrowId) {
        return switch (arrowId) {
            case 1013, 1122 -> 1;
            case 1015, 1123 -> 2;
            case 1076, 1128, 1024, 1124 -> 3;
            case 1075, 1129 -> 4;
            case 11, 574, 1077, 1130 -> 7;
            case 1081, 1132 -> 8;
            case 1068, 1125 -> 9;
            case 190, 592, 827, 1135, 638, 639, 1078, 1131 -> 10;
            case 1079, 1133 -> 14;
            case 1088, 1136, 640, 641 -> 16;
            case 1069, 1126 -> 17;
            case 1089, 1137, 642, 643, 786 -> 22;
            case 1080, 1134 -> 24;
            case 1070, 1127 -> 26;
            case 1090, 1138, 644, 645 -> 31;
            case 1091, 1139, 646, 647 -> 49;
            case 1092, 1140, 1449, 1450 -> 60;
            case 1451, 1452 -> 122;
            default -> 0;
        };
    }

    /** {@code Ranged.rangedAim} (OSRSCombatFormula.java:350-432): by the bow, or the thrown item. */
    static int rangedAim(int bowId) {
        return switch (bowId) {
            case 1013, 1122, 1015, 1123, 1024, 1124, 1068, 1125, 1069, 1126, 1070, 1127 -> 1;
            case 1076, 1128 -> 4;
            case 1075, 1129 -> 5;
            case 60, 59 -> 6;
            case 189, 1077, 1130 -> 8;
            case 188, 1081, 1132 -> 10;
            case 1078, 1131 -> 11;
            case 649 -> 14;
            case 1079, 1133 -> 15;
            case 827, 1135, 648 -> 16;
            case 651 -> 20;
            case 1088, 1136, 650 -> 22;
            case 1080, 1134 -> 25;
            case 653 -> 29;
            case 1089, 1137, 652 -> 31;
            case 655 -> 47;
            case 1090, 1138, 654 -> 49;
            case 657 -> 69;
            case 1091, 1139, 656 -> 71;
            case 1092, 1140 -> 93;
            case 1453 -> 94;
            default -> 0;
        };
    }
}
