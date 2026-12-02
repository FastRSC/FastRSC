package fastrsc.server.combat;

import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.rng.Stream;

/**
 * {@code DragonFireBreath} (event/rsc/impl/combat/scripts/all/DragonFireBreath.java), a fight's start
 * script for any NPC called a dragon: it breathes when it opens on the player, or when the player opens
 * on Elvarg or the King Black Dragon. Its draws are on ({@code combat-script:DragonFireBreath}, the
 * attacker).
 */
final class DragonBreath {

    private static final int DRAGON = 196;
    private static final int RED_DRAGON = 201;
    private static final int BLUE_DRAGON = 202;
    private static final int BABY_BLUE_DRAGON = 203;
    private static final int BLACK_DRAGON = 291;
    private static final int KING_BLACK_DRAGON = 477;
    private static final int ANTI_DRAGON_BREATH_SHIELD = 420;
    private static final int DRAGON_SCALE_MAIL = 1368;
    private static final int DRAGON_SCALE_MAIL_TOP = 1537;
    private static final int DRAGON_PLATE_MAIL_BODY = 1427;
    private static final int DRAGON_PLATE_MAIL_TOP = 1428;
    private static final int DRAGON_KITE_SHIELD = 1426;
    private static final int DEFENSE_CAPE = 1519;

    private DragonBreath() {}

    /**
     * {@code executeScript} (DragonFireBreath.java:18-102). Its tests of a victim that is Elvarg or the King Black Dragon
     * read only an NPC victim's id; a player victim is neither, a deliberate deviation (design §2, U174): upstream reads
     * {@code victim.getID()} (:30, :73-76), a player's database id (Player.java:3610-3612), so the account of id 477,
     * behind the shield, takes a share of its hits by the dragon's id in place of the draw, from any dragon.
     */
    static void breathe(Combat c, Mob attacker, Mob victim, Npc dragon) {
        Player player = attacker instanceof Player a ? a : (Player) victim;
        int victimId = victim instanceof Npc n ? n.id : -1;
        if (!(attacker.isNpc() || victimId == DRAGON || victimId == KING_BLACK_DRAGON)) {
            return;
        }
        quest(player, "The dragon breathes fire at you");
        if (!player.ranging() && !dragonArmour(c, player) && jagexBreath(c, player, dragon.id, attacker.isPlayer())) {
            return;
        }
        int maxHit = 65;
        if (dragon.id == BABY_BLUE_DRAGON) {
            maxHit = (int) Math.floor(player.level[Combat.HITS] * 10 / 100.0);
        } else if (dragon.id == BLUE_DRAGON) {
            maxHit = 50;
        } else if (dragon.id == RED_DRAGON || dragon.id == BLACK_DRAGON) {
            maxHit = 55;
        }
        double reduction = 1.0;
        if (c.gearEquipped(player, ANTI_DRAGON_BREATH_SHIELD)) {
            reduction -= 0.8;
            quest(player, "Your shield prevents some of the damage from the flames");
        }
        if (c.gearEquipped(player, DRAGON_SCALE_MAIL) || c.gearEquipped(player, DRAGON_SCALE_MAIL_TOP)) {
            reduction -= 0.1;
            quest(player, "Your scale mail prevents some of the damage from the flames");
        }
        if (c.gearEquipped(player, DRAGON_PLATE_MAIL_BODY)) {
            reduction -= 0.15;
            quest(player, "Your armour prevents some of the damage from the flames");
        }
        if (c.gearEquipped(player, DRAGON_PLATE_MAIL_TOP)) {
            reduction -= 0.15;
            quest(player, "Your armour prevents some of the damage from the flames");
        }
        if (c.gearEquipped(player, DRAGON_KITE_SHIELD)) {
            reduction -= 0.6;
            quest(player, "Your kite shield prevents some of the damage from the flames");
        }
        if (c.gearEquipped(player, DEFENSE_CAPE)) {
            reduction -= 0.25;
            quest(player, "@blu@Your Defense cape prevents some of the damage from the flames");
        }
        reduction = Math.round(reduction * 100.0) / 100.0;
        maxHit = (int) Math.ceil(maxHit * reduction);
        double critValue = 0.25;
        int fireDamage;
        boolean ranging = player.ranging();
        if (ranging && (dragon.id == DRAGON || dragon.id == KING_BLACK_DRAGON)) {
            fireDamage = baseDependentFireDamage(reduction, dragon.id, player);
        } else if (reduction <= critValue
                && (dragon.id == DRAGON || dragon.id == BLUE_DRAGON || dragon.id == RED_DRAGON || dragon.id == BLACK_DRAGON
                        || victimId == KING_BLACK_DRAGON)) {
            fireDamage = baseDependentFireDamage(reduction, dragon.id, player);
        } else if (dragon.id == BABY_BLUE_DRAGON) {
            // With the shield a baby blue's breath mostly lands as 0, else between 1 and the max (:76-85).
            if (reduction <= critValue) {
                Stream s = c.stream(Combat.COMBAT_SCRIPT + "DragonFireBreath", attacker);
                if (s.nextDouble() < reduction) {
                    maxHit = 1 + s.nextInt(maxHit);
                } else {
                    maxHit = 0;
                }
            }
            fireDamage = maxHit;
        } else {
            Stream s = c.stream(Combat.COMBAT_SCRIPT + "DragonFireBreath", attacker);
            fireDamage = Math.min(player.level[Combat.HITS], s.nextInt(maxHit + 1));
        }
        if (fireDamage >= 25 || (fireDamage >= 20 && player.maxLevel[Combat.HITS] * 2 / 5 < 25)) {
            Combat.message(player, "You are fried");
        }
        c.damage(player, fireDamage);
        if (dragon.id == KING_BLACK_DRAGON && (ranging || attacker.isPlayer())) {
            c.setLevel(player, Combat.RANGED, player.level[Combat.RANGED] - Combat.levelsToReduceAttackKbd(player));
        }
    }

    /**
     * Jagex's breath at a fight's start where the recordings pin it, a deliberate deviation (design §2, U228): a share of
     * the current Hits, and for the blue and black dragons and the King Black Dragon without the shield a share of each of
     * defence, attack and strength, in that order, each rounded down: the King Black Dragon behind the anti-dragon breath
     * shield 15%, whoever attacked, and no ranged levels; the King Black Dragon at a player who opened on it without the
     * shield 20% and 2% of each, and half the ranged level after its prayer drain ({@link #halvesTheRangedLevel}); the King
     * Black Dragon opening on a player without the shield 35% and 10% of each, and no ranged levels; a blue
     * dragon at a player without it 15% and 2% of each; a black one 20% and 5%; a baby blue dragon behind it nothing, with
     * no hit shown. Upstream draws the damage of the blue and black dragons and of the King Black Dragon, U[0, 65] without
     * the shield, or takes 4% when the player attacked it behind the shield (DragonFireBreath.java:70-93), takes its
     * ranged levels by a share of their maximum from a player who attacked it (:100-103, Formulae.java:620-646), lowers no
     * other level, and shows a hit of 0.
     * False leaves the breath to upstream's, the cases no recording pins.
     */
    private static boolean jagexBreath(Combat c, Player player, int dragonId, boolean playerOpened) {
        boolean shield = c.gearEquipped(player, ANTI_DRAGON_BREATH_SHIELD);
        int percentage;
        int melee = 0;
        if (dragonId == KING_BLACK_DRAGON && shield) {
            percentage = 15;
        } else if (dragonId == KING_BLACK_DRAGON && playerOpened) {
            percentage = 20;
            melee = 2;
        } else if (dragonId == KING_BLACK_DRAGON) {
            percentage = 35;
            melee = 10;
        } else if (dragonId == BLUE_DRAGON && !shield) {
            percentage = 15;
            melee = 2;
        } else if (dragonId == BLACK_DRAGON && !shield) {
            percentage = 20;
            melee = 5;
        } else if (dragonId == BABY_BLUE_DRAGON && shield) {
            percentage = -1;
        } else {
            return false;
        }
        if (shield) {
            quest(player, "Your shield prevents some of the damage from the flames");
        }
        if (percentage < 0) {
            return true;
        }
        int fireDamage = player.level[Combat.HITS] * percentage / 100;
        if (fireDamage >= 25 || (fireDamage >= 20 && player.maxLevel[Combat.HITS] * 2 / 5 < 25)) {
            Combat.message(player, "You are fried");
        }
        c.damage(player, fireDamage);
        if (melee > 0) {
            for (int stat : new int[] {Combat.DEFENSE, Combat.ATTACK, Combat.STRENGTH}) {
                lower(c, player, stat, melee);
            }
        }
        return true;
    }

    /**
     * Whether the King Black Dragon's prayer drain is followed by half the ranged level, Jagex's breath at a player who
     * opened on it without the shield (U228): the levels are sent defence, attack, strength, prayer, ranged, as at a
     * shooter or caster (U229), the breath's before the drain's and the ranged level after it.
     */
    static boolean halvesTheRangedLevel(Combat c, Mob attacker, Player player) {
        return attacker == player && !player.ranging() && !dragonArmour(c, player) && !c.gearEquipped(player, ANTI_DRAGON_BREATH_SHIELD);
    }

    /** The level lowered by {@code percentage} of its current value, rounded down. */
    static void lower(Combat c, Player player, int stat, int percentage) {
        c.setLevel(player, stat, player.level[stat] - player.level[stat] * percentage / 100);
    }

    /** The custom pieces that lower a breath (DragonFireBreath.java:47-67), which no recording shows. */
    private static boolean dragonArmour(Combat c, Player player) {
        return c.gearEquipped(player, DRAGON_SCALE_MAIL) || c.gearEquipped(player, DRAGON_SCALE_MAIL_TOP)
            || c.gearEquipped(player, DRAGON_PLATE_MAIL_BODY) || c.gearEquipped(player, DRAGON_PLATE_MAIL_TOP)
            || c.gearEquipped(player, DRAGON_KITE_SHIELD) || c.gearEquipped(player, DEFENSE_CAPE);
    }

    /** {@code baseDependentFireDamage} (DragonFireBreath.java:104-128): a share of the player's hits. */
    private static int baseDependentFireDamage(double reduction, int npcId, Player player) {
        int percentage;
        if (reduction == 1.0) {
            percentage = 20;
        } else if (npcId == DRAGON) {
            percentage = 8 + (int) (10 * reduction);
        } else if (npcId == KING_BLACK_DRAGON) {
            percentage = 3 + (int) (5 * reduction);
        } else if (npcId == BLACK_DRAGON) {
            percentage = 8 + (int) (10 * reduction);
        } else if (npcId == RED_DRAGON) {
            percentage = 2 + (int) (5 * reduction);
        } else if (npcId == BLUE_DRAGON) {
            percentage = 4 + (int) (5 * reduction);
        } else {
            percentage = 0;
        }
        return (int) Math.floor(player.level[Combat.HITS] * percentage / 100.0);
    }

    private static void quest(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, Combat.QUEST, text));
    }
}
