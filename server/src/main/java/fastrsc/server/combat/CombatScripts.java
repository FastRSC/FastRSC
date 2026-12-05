package fastrsc.server.combat;

import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;

/**
 * The combat scripts upstream loads from {@code event/rsc/impl/combat/scripts/all} (CombatScriptLoader.java),
 * each drawing on ({@code combat-script:<name>}, attacker). The ones that only test and draw are
 * here. Each casts its victim to a player (CombatScriptLoader.java:65-106); nothing sets an NPC on an NPC, so
 * the guards on that cast are never reached.
 */
final class CombatScripts {

    private static final int BANDIT_AGGRESSIVE = 232;
    private static final int DRAGON = 196;
    private static final int KING_BLACK_DRAGON = 477;
    private static final int MONK_OF_ZAMORAK_AGGRESSIVE = 293;
    private static final int ROWDY_GUARD = 716;
    private static final int ROWDY_SLAVE = 718;
    private static final int SALARIN_THE_TWISTED = 567;
    private static final int SHADOW_SPIDER = 343;
    private static final int SKELETON_MAGE = 498;
    private static final int BLACK_KNIGHT = 66;
    private static final int RAT_TUTORIAL = 473;
    private static final int POISON_SPIDER = 292;
    private static final int DUNGEON_SPIDER = 656;
    private static final int TRIBESMAN = 421;
    private static final int JUNGLE_SAVAGE = 776;
    private static final int SILVERLIGHT = 52;
    private static final int PRAYER = 5;
    private static final int ANTI_DRAGON_BREATH_SHIELD = 420;
    private static final int[] DEMONS = {35, 645, 646, 647, 769};
    /** {@code CombatEvent.poisonedWeapons} (CombatEvent.java:30). */
    private static final int[] POISONED_WEAPONS = {560, 559, 561, 565, 562, 564, 563, 1448};

    private CombatScripts() {}

    private static boolean npc(Mob m, int... ids) {
        if (m instanceof Npc n) {
            for (int id : ids) {
                if (n.id == id) {
                    return true;
                }
            }
        }
        return false;
    }

    /** {@code SilverlightEffect.shouldExecute} (SilverlightEffect.java:12-29): a demon, and the player wields Silverlight. */
    private static boolean silverlight(Combat c, Mob player, Mob npc) {
        return player instanceof Player p && npc instanceof Npc n
                && (n.def.name().toLowerCase().contains("demon") || contains(DEMONS, n.id)) && c.gearEquipped(p, SILVERLIGHT);
    }

    /**
     * {@code SilverlightEffect.executeScript} (SilverlightEffect.java:31-41): the demon's attack, defense and
     * strength to their maximum less 15%, each through {@code Skills.setLevel}'s resync (Skills.java:106-122).
     */
    private static void silverlightEffect(Combat c, Mob attacker, Mob defender) {
        Player p = attacker instanceof Player ap ? ap : (Player) defender;
        Npc n = defender instanceof Npc dn ? dn : (Npc) attacker;
        for (int i = 0; i < 3; i++) {
            int maxStat = n.maxLevel[i];
            n.level[i] = Math.max(0, maxStat - (int) (maxStat * 0.15));
            c.world.npcStatSet.accept(n);
        }
        Combat.message(p, "As you strike the demon with silverlight he appears to weaken a lot");
    }

    private static boolean aggroPending(Mob attacker, int... ids) {
        return npc(attacker, ids) && !((Npc) attacker).executedAggroScript;
    }

    /**
     * The {@code OnCombatStartScript}s (CombatScriptLoader.java:66-79), in the iteration order of the
     * {@code HashMap} keyed by their class names, each on its own stream of the attacker: Silverlight,
     * Salarin, DragonFireBreath, SkeletonMage, the shadow spider's drain, Bandit, Elvarg's drain, Rowdy,
     * the KBD's drain, MonkZamorak. Whatever one throws is logged and ends the loop, and the fight starts without the
     * scripts after it (CombatScriptLoader.java:65-75): the breath's draw of a max hit of 0 or less, for one. A guard
     * fastrsc reaches all the same goes where every refusal goes.
     */
    static void onStart(Combat c, Mob attacker, Mob defender) {
        try {
            startScripts(c, attacker, defender);
        } catch (UnsupportedOperationException e) {
            throw e;
        } catch (Throwable t) {
            c.world.metrics.engineException();
            c.world.log("the combat start scripts of " + attacker + " on " + defender + " threw: " + t);
        }
    }

    private static void startScripts(Combat c, Mob attacker, Mob defender) {
        if (silverlight(c, attacker, defender) || silverlight(c, defender, attacker)) {
            silverlightEffect(c, attacker, defender);
        }
        if (aggroPending(attacker, SALARIN_THE_TWISTED)) {
            salarin(c, (Npc) attacker, defender);
        }
        Npc dragon = attacker instanceof Npc n && defender.isPlayer() ? n : defender instanceof Npc n && attacker.isPlayer() ? n : null;
        if (dragon != null && (dragon.def.name().toLowerCase().contains("dragon") || dragon.id == DRAGON)) {
            DragonBreath.breathe(c, attacker, defender, dragon);
        }
        if (aggroPending(attacker, SKELETON_MAGE)) {
            curse(c, (Npc) attacker, defender, "i infect your body with rot", "SkeletonMage");
        }
        if (npc(attacker, SHADOW_SPIDER) || npc(defender, SHADOW_SPIDER)) {
            shadowSpiderDrain(c, attacker, defender);
        }
        if (aggroPending(attacker, BANDIT_AGGRESSIVE)) {
            banditYell(c, (Npc) attacker, defender);
        }
        if (attacker.isNpc() ? npc(attacker, DRAGON) : npc(defender, DRAGON)) {
            prayerDrain(c, attacker, defender, true);
        }
        if (aggroPending(attacker, ROWDY_GUARD, ROWDY_SLAVE)) {
            rowdy(c, (Npc) attacker, defender);
        }
        if (attacker.isNpc() ? npc(attacker, KING_BLACK_DRAGON) : npc(defender, KING_BLACK_DRAGON)) {
            prayerDrain(c, attacker, defender, false);
        }
        if (aggroPending(attacker, MONK_OF_ZAMORAK_AGGRESSIVE)) {
            curse(c, (Npc) attacker, defender, "A curse be upon you", "MonkZamorak");
        }
    }

    /**
     * {@code ElvargPrayerDrain} and {@code KingBlackDragonPrayerDrain} (scripts/all/ElvargPrayerDrain.java:29-45,
     * KingBlackDragonPrayerDrain.java:25-35): the player's prayer, whichever side it is on.
     */
    private static void prayerDrain(Combat c, Mob attacker, Mob defender, boolean elvarg) {
        Player p = attacker instanceof Player a ? a : defender instanceof Player d ? d : null;
        if (p == null) {
            return;
        }
        int prayer = p.level[PRAYER];
        // a deliberate deviation (design §2, U228): Jagex's drains, as the recordings show: Elvarg's at a player behind
        // the anti-dragon breath shield takes 80% of the prayer, rounded down, at any level, and the King Black Dragon's
        // 96%, each sent even when nothing is taken; upstream leaves Elvarg's 2 below 30 and sends
        // neither at 1 or less (ElvargPrayerDrain.java:25-40, KingBlackDragonPrayerDrain.java:25-31).
        if (elvarg && c.gearEquipped(p, ANTI_DRAGON_BREATH_SHIELD)) {
            DragonBreath.lower(c, p, PRAYER, 80);
        } else if (!elvarg) {
            DragonBreath.lower(c, p, PRAYER, 96);
            // a deliberate deviation (design §2, U228): at a player who opened on it without the shield, the breath's half
            // of the ranged level, sent after the prayer as Jagex's were; upstream's breath takes the ranged levels by a
            // share of their maximum, before the drain (DragonFireBreath.java:100-103).
            if (DragonBreath.halvesTheRangedLevel(c, attacker, p)) {
                DragonBreath.lower(c, p, Combat.RANGED, 50);
            }
        } else {
            if (prayer >= 30) {
                c.setLevel(p, PRAYER, (int) Math.ceil((double) prayer * 0.2));
            } else if (prayer > 2) {
                c.setLevel(p, PRAYER, 2);
            } else if (prayer == 2) {
                c.setLevel(p, PRAYER, 1);
            }
        }
    }

    /** {@code ShadowSpiderPrayerDrain} (scripts/all/ShadowSpiderPrayerDrain.java:20-32): halved, even for the one who opened. */
    private static void shadowSpiderDrain(Combat c, Mob attacker, Mob defender) {
        Player p = attacker.isNpc() && defender instanceof Player d ? d : attacker instanceof Player a ? a : null;
        if (p == null) {
            return;
        }
        c.setLevel(p, PRAYER, (int) Math.round((double) p.level[PRAYER] / 2));
        p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, Combat.QUEST, "The spider drains your prayer"));
    }

    /**
     * {@code CombatAggroScript}s: Bandit, BlackKnight, MonkZamorak, Rowdy, Salarin, SkeletonMage. Each tests
     * its own NPC, so their order does not matter.
     */
    static void onAggro(Combat c, Npc npc, Mob victim) {
        if (aggroPending(npc, BANDIT_AGGRESSIVE)) {
            banditYell(c, npc, victim);
        }
        if (aggroPending(npc, ROWDY_GUARD, ROWDY_SLAVE)) {
            rowdy(c, npc, victim);
        }
        if (aggroPending(npc, BLACK_KNIGHT)) {
            blackKnightYell(c, npc, victim);
        }
        if (aggroPending(npc, MONK_OF_ZAMORAK_AGGRESSIVE)) {
            curse(c, npc, victim, "A curse be upon you", "MonkZamorak");
        }
        if (aggroPending(npc, SALARIN_THE_TWISTED)) {
            salarin(c, npc, victim);
        }
        if (aggroPending(npc, SKELETON_MAGE)) {
            curse(c, npc, victim, "i infect your body with rot", "SkeletonMage");
        }
    }

    /**
     * {@code MonkZamorak} and {@code SkeletonMage} (scripts/all/MonkZamorak.java:14-34, SkeletonMage.java:14-34), as the
     * aggro and the start script: the NPC's line straight onto its update flags, then attack, defense and strength each
     * lowered by a twentieth of its maximum plus 20, rounded up, never below 0. A client without single stat updates is
     * sent every stat once, after the three.
     */
    private static void curse(Combat c, Npc npc, Mob victim, String line, String script) {
        if (!(victim instanceof Player p)) {
            // (Player) victim throws, and either loader's catch ends the rest of its loop (CombatScriptLoader.java:65-75, :96-106).
            throw new fastrsc.server.Unreachable("nothing sets an NPC on an NPC, so " + script + "'s script has a player for its victim");
        }
        npc.chat = Mob.ChatLine.said(line, p);
        Combat.message(p, "You feel slightly weakened");
        boolean sendUpdate = p.profile.skillUpdatePacket();
        for (int stat : new int[] {ATTACK, DEFENSE, STRENGTH}) {
            int lowerBy = (int) Math.ceil((p.maxLevel[stat] + 20) * 0.05);
            fastrsc.server.player.Experience.setLevel(c.world, p, stat, Math.max(0, p.level[stat] - lowerBy), sendUpdate);
        }
        if (!sendUpdate) {
            fastrsc.server.player.Experience.sendStats(c.world, p);
        }
    }

    /**
     * {@code SalarinTheTwistedDrain} (scripts/all/SalarinTheTwistedDrain.java:20-38), as the aggro and the start script:
     * his line, then attack and strength each lowered by half the current level plus 20, rounded down; to a client
     * without single stat updates every stat once, after the two (:36-47).
     */
    private static void salarin(Combat c, Npc npc, Mob victim) {
        if (!(victim instanceof Player p)) {
            throw new fastrsc.server.Unreachable("nothing sets an NPC on an NPC, so SalarinTheTwistedDrain's script has a player for its victim");
        }
        npc.chat = Mob.ChatLine.said("Amshalaraz Nithcosh dimarilo", p);
        Combat.message(p, "You suddenly feel much weaker");
        boolean sendUpdate = p.profile.skillUpdatePacket();
        for (int stat : new int[] {ATTACK, STRENGTH}) {
            int lowerBy = (int) Math.floor((p.level[stat] + 20) * 0.5);
            fastrsc.server.player.Experience.setLevel(c.world, p, stat, Math.max(0, p.level[stat] - lowerBy), sendUpdate);
        }
        if (!sendUpdate) {
            fastrsc.server.player.Experience.sendStats(c.world, p);
        }
    }

    /** {@code Skill.ATTACK}, {@code DEFENSE} and {@code STRENGTH}. */
    private static final int ATTACK = 0;
    private static final int DEFENSE = 1;
    private static final int STRENGTH = 2;

    /**
     * {@code Bandit.executeScript} (scripts/all/Bandit.java:15-21): {@code npcYell}, which sets the line on an
     * event of its own, run in the next event pass (Functions.java:1858-1864). It fires both as the aggro
     * script and as the start script: the aggro search starts the fight before it runs the aggro scripts
     * (NpcBehavior.java:126-128), so a bandit that reaches its target at once yells twice, the second line
     * replacing the first.
     */
    private static void banditYell(Combat c, Npc npc, Mob victim) {
        if (!(victim instanceof Player p)) {
            // (Player) victim throws, and either loader's catch ends the rest of its loop (CombatScriptLoader.java:65-75, :96-106).
            throw new fastrsc.server.Unreachable("nothing sets an NPC on an NPC, so a bandit's script has a player for its victim");
        }
        c.world.events.add(new fastrsc.server.event.WorldEvent("NPC Yell", 0,
                () -> npc.chat = Mob.ChatLine.said("You shall not pass", p)));
    }

    /** {@code BlackKnight.executeScript} (scripts/all/BlackKnight.java:13-20): {@code npcYell}, on an event of its own. */
    private static void blackKnightYell(Combat c, Npc npc, Mob victim) {
        if (!(victim instanceof Player p)) {
            // (Player) victim throws, and the loader's catch ends the rest of its loop (CombatScriptLoader.java:96-106).
            throw new fastrsc.server.Unreachable("nothing sets an NPC on an NPC, so BlackKnight's script has a player for its victim");
        }
        c.world.events.add(new fastrsc.server.event.WorldEvent("NPC Yell", 0, () -> npc.chat = Mob.ChatLine.said("Die intruder!!", p)));
    }

    /** A Rowdy Guard's line (Rowdy.java:21). */
    static void rowdySpotted(Player p) {
        Combat.message(p, "A nearby guard spots you and decides to give you some trouble.");
    }

    /**
     * {@code Rowdy.executeScript} (scripts/all/Rowdy.java:14-28), as the aggro and the start script: the
     * player told, then the NPC's yell, which {@code npcYell} sets on an event of its own (Functions.java:1858-1864).
     */
    private static void rowdy(Combat c, Npc npc, Mob victim) {
        if (!(victim instanceof Player p)) {
            // (Player) victim throws, and either loader's catch ends the rest of its loop (CombatScriptLoader.java:65-75, :96-106).
            throw new fastrsc.server.Unreachable("nothing sets an NPC on an NPC, so Rowdy's script has a player for its victim");
        }
        String yell;
        if (npc.id == ROWDY_GUARD) {
            rowdySpotted(p);
            yell = "Hey you, are you looking for trouble?";
        } else {
            Combat.message(p, "A boisterous looking slave looks like he wants to give you some trouble.");
            yell = "Oi You! Are you looking at me?";
        }
        c.world.events.add(new fastrsc.server.event.WorldEvent("NPC Yell", 0, () -> npc.chat = Mob.ChatLine.said(yell, p)));
    }

    /**
     * The {@code CombatSideEffectScript}s, on every hit on a player: {@code PlayerPoisonScript} draws
     * first in its chain (PlayerPoisonScript.java:25-26), {@code NpcPoisonPlayerScript} last
     * (NpcPoisonPlayerScript.java:20-27).
     */
    static void sideEffects(Combat c, Mob hitter, Mob target) {
        if (hitter instanceof Player hp && target instanceof Player tp) {
            int roll = 1 + c.stream(Combat.COMBAT_SCRIPT + "PlayerPoisonScript", hitter).nextInt(4);
            if (roll == 1 && !hp.duel.active && wearsPoisoned(c, hp) && !tp.antidoteProtected(c.world)) {
                tp.poisonDamage = 48;
                c.poison.start(tp);
            }
        }
        if (hitter instanceof Npc n && target instanceof Player tp && !tp.antidoteProtected(c.world)) {
            boolean poisoner = n.def.name().toLowerCase().contains("poison") || n.id == DUNGEON_SPIDER || n.id == TRIBESMAN || n.id == JUNGLE_SAVAGE;
            if (poisoner && c.stream(Combat.COMBAT_SCRIPT + "NpcPoisonPlayerScript", hitter).nextInt(100) >= 90) {
                // Poison.npcData, 38 for any NPC it leaves out (constants/Poison.java:13-19).
                tp.poisonDamage = switch (n.id) {
                    case POISON_SPIDER, TRIBESMAN, JUNGLE_SAVAGE -> 68;
                    default -> 38;
                };
                c.poison.start(tp);
            }
        }
    }

    /**
     * The {@code CombatScript}s: only {@code TutorialIslandRat}, whose rat, once its victim is at 3 hits or
     * fewer, deals itself all its hits (TutorialIslandRat.java:10-27, {@code Mob.damage}).
     */
    static void onHit(Combat c, Mob attacker, Mob victim) {
        if (npc(attacker, RAT_TUTORIAL) && Combat.hits(victim) <= 3) {
            Npc rat = (Npc) attacker;
            c.damage(rat, rat.level[Npc.HITS]);
        }
    }

    /** {@code PlayerPoisonScript.shouldExecute} past its roll (PlayerPoisonScript.java:30-52): anything worn named poisoned. */
    private static boolean wearsPoisoned(Combat c, Player p) {
        if (c.world.config.custom().wantEquipmentTab()) {
            for (fastrsc.server.model.player.Item i : p.equipment) {
                if (i != null && c.world.image.definitions().item(i.id).name().toLowerCase().contains("poisoned")) {
                    return true;
                }
            }
            return false;
        }
        for (fastrsc.server.model.player.Item i : p.inventory) {
            if (c.world.image.definitions().item(i.id).name().toLowerCase().contains("poisoned") && i.wielded) {
                return true;
            }
        }
        return false;
    }

    static boolean poisonedWeapon(Combat c, Player p) {
        for (int id : POISONED_WEAPONS) {
            if (c.gearEquipped(p, id)) {
                return true;
            }
        }
        return false;
    }

    private static boolean contains(int[] a, int v) {
        for (int x : a) {
            if (x == v) {
                return true;
            }
        }
        return false;
    }
}
