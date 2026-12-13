package fastrsc.server.model;

import fastrsc.server.rng.Stream;
import fastrsc.world.defs.NpcDef;
import fastrsc.world.spawn.NpcLoc;

/**
 * One NPC, at its server index. The fields are upstream's {@code Npc}, {@code Mob} and
 * {@code NpcBehavior} state that the engine reads so far; timers are game-time epoch ms, as upstream
 * keeps them, so every comparison is upstream's arithmetic.
 */
public final class Npc extends Mob {

    /** Waypoints a path holds at most, its start included ({@code Path.java:11}, {@code :193}). */
    public static final int MAX_PATH = 50;

    public static final int ATTACK = 0;
    public static final int DEFENSE = 1;
    public static final int STRENGTH = 2;
    public static final int HITS = 3;
    public static final int RANGED = 4;
    /** The skills an NPC's stat restoration walks ({@code StatRestorationEvent.java:32}). */
    public static final int RESTORED_SKILLS = 4;

    /** {@code Entity.index}: its slot in the world's list; 0 before it is registered, -1 once unregistered. */
    public int index;
    public final int id;
    public final NpcLoc loc;
    public final NpcDef def;
    /**
     * A world spawn on the tile of a 2001 spawn of its type: its box is Jagex's square, and its idle walk's target is drawn
     * over the whole of it (U241).
     */
    public boolean wander2001;

    /** Every skill the world has, as upstream's {@code Skills} keeps an NPC's: {@code levels} and {@code maxStatsMob}. */
    public final int[] level;
    public final int[] maxLevel;
    /**
     * {@code Skills.exps}: what a level of each skill's minimum takes, 0 at level 1 (Skills.java:45-51). Nothing in the
     * engine moves it; content's {@code Skills.setExperience} on an NPC does.
     */
    public final int[] xp;

    public boolean respawning;
    public boolean unregistering;
    /** {@code Npc.shouldRespawn}: false for an NPC a command or fixture spawned. */
    public boolean shouldRespawn = true;
    /**
     * {@code Npc.deathListeners} (Npc.java:47): an NPC loot event's prize NPC has its event here, told of a kill by a
     * player once the drops are down (Npc.java:371-373); every death clears them.
     */
    public final java.util.List<java.util.function.BiConsumer<fastrsc.server.model.player.Player, Npc>> deathListeners =
            new java.util.ArrayList<>(1);

    /** {@code NpcBehavior.lastMovement}: the last tick of a chase; the roam waits five ticks after it (U193). */
    public long lastMovement;
    /** {@code NpcBehavior.lastTackleAttempt}: a gnome baller's last tackle, game ms (NpcBehavior.java:29). */
    public long lastTackleAttempt;

    /** The walking queue's steps, packed tiles, from {@link #pathHead}; none when {@link #pathLen} is 0. */
    public final int[] path = new int[MAX_PATH];
    public int pathHead;
    public int pathLen;
    /** Whether a step of this walk that a mob blocks waits for the tile (U230): an idle walk's or a retreat's. */
    public boolean walkHolds;
    /** Whether the last step waited on a mob, its walk kept (U230). */
    public boolean held;
    /**
     * An UndeadOne's or a Rowdy Guard's players within its hunt range at this turn and at its turn before, the hunt's
     * entry test (U231); null for any other NPC.
     */
    public java.util.ArrayList<fastrsc.server.model.player.Player> huntNear;
    public java.util.ArrayList<fastrsc.server.model.player.Player> huntNearBefore;
    /** The player an UndeadOne's or a Rowdy Guard's own scan set it on, while that chase lasts (U231). */
    public Mob huntTarget;
    /** Whether a Rowdy Guard's hunt has passed its catch test once and sent its line, the fight to start at the next (U231). */
    public boolean huntCaught;


    /** {@code NpcInteraction}: what a player is doing with an NPC. */
    public enum Interaction {
        NPC_ATTACK, NPC_TALK_TO, NPC_OP, NPC_USE_ITEM, NPC_KILL, NPC_CAST_SPELL, NPC_GNOMEBALL_OP
    }

    /** {@code Mob.interactingPlayer}, {@code Mob.npcInteraction}. */
    public fastrsc.server.model.player.Player interactingPlayer;
    public Interaction npcInteraction;
    /** {@code Npc.multiTimeout}: game ms a menu opened with this NPC, -1 for none. */
    public long multiTimeout = -1;
    /** {@code Npc.playerWantsNpc}. */
    public boolean playerWantsNpc;

    /** {@code Npc.executedAggroScript}. */
    public boolean executedAggroScript;
    /**
     * {@code Npc.combatDamagers} (Npc.java:73-81): melee damage by player, keyed as upstream keys it,
     * {@code new UUID(0, usernameHash)} (Player.java:452), so it iterates in upstream's order.
     */
    public final java.util.HashMap<java.util.UUID, long[]> combatDamagers = new java.util.HashMap<>();
    /** {@code Npc.rangeDamagers} and {@code Npc.mageDamagers}, keyed as {@link #combatDamagers}. */
    public final java.util.HashMap<java.util.UUID, long[]> rangeDamagers = new java.util.HashMap<>();
    public final java.util.HashMap<java.util.UUID, long[]> mageDamagers = new java.util.HashMap<>();
    /** {@code NpcBehavior}'s state and target. */
    public fastrsc.server.npc.NpcAi.State state = fastrsc.server.npc.NpcAi.State.ROAM;
    public Mob target;
    /** NpcAi's: whether the type is a gnome baller, 0 until asked, then 1 for no and 2 for yes. */
    public byte gnomeBaller;

    /** {@code Npc.addCombatDamage} (Npc.java:149-155): the running total and the damager's username hash. */
    public void addCombatDamage(long usernameHash, int damage) {
        java.util.UUID key = new java.util.UUID(0, usernameHash);
        long[] v = combatDamagers.get(key);
        if (v != null) {
            combatDamagers.put(key, new long[] {v[0] + damage, usernameHash});
        } else {
            combatDamagers.put(key, new long[] {damage, usernameHash});
        }
    }

    /** {@code Npc.addRangeDamage} (Npc.java:174-180). */
    public void addRangeDamage(long usernameHash, int damage) {
        add(rangeDamagers, usernameHash, damage);
    }

    /** {@code Npc.addMageDamage} (Npc.java:160-166). */
    public void addMageDamage(long usernameHash, int damage) {
        add(mageDamagers, usernameHash, damage);
    }

    private static void add(java.util.HashMap<java.util.UUID, long[]> damagers, long usernameHash, int damage) {
        java.util.UUID key = new java.util.UUID(0, usernameHash);
        long[] v = damagers.get(key);
        damagers.put(key, new long[] {(v == null ? 0 : v[0]) + damage, usernameHash});
    }

    /** {@code Mob.rangeEventNpc} (Mob.java:50): the NPC's ranging event, null for none; a stopped one stays until replaced. */
    public fastrsc.server.event.GameEvent rangeEventNpc;

    /** {@code Mob.resetRange} (Mob.java:878-883). */
    @Override
    public void resetRange() {
        if (rangeEventNpc != null) {
            rangeEventNpc.stop();
            rangeEventNpc = null;
        }
    }

    /** This NPC's {@code npc-roam} stream, while the world's key stands. */
    public Stream roamStream;
    /** This NPC's {@code npc-roam-start} stream, while the world's key stands. */
    public Stream roamStartStream;

    int region = -1;
    Npc regionPrev;
    Npc regionNext;
    /** The tile within its region this NPC is counted on ({@code Regions}), -1 for none. */
    int countedTile = -1;

    /**
     * {@code minLevels}: the world's skills' minimum levels, where {@code Skills} starts every level; an NPC's
     * maximum starts at 0 (Skills.java:35-53, :330-341).
     */
    public Npc(int index, NpcLoc loc, NpcDef def, int[] minLevels) {
        this.level = minLevels.clone();
        this.maxLevel = new int[minLevels.length];
        this.xp = new int[minLevels.length];
        for (int i = 0; i < minLevels.length; i++) {
            xp[i] = minLevels[i] == 1 ? 0 : fastrsc.server.login.SkillTable.experienceForLevel(minLevels[i]);
        }
        this.index = index;
        this.id = loc.id();
        this.loc = loc;
        this.def = def;
        this.x = loc.startX();
        this.y = loc.startY();
        // Placed as a teleport (Npc.java:129), so a view first sends it as new until the tick's cleanup.
        this.teleporting = true;
        // Npc.java:131-135: attack, defense, ranged, strength, hits from the definition (setLevelTo, Skills.java:368-381).
        level[ATTACK] = maxLevel[ATTACK] = def.attack();
        level[DEFENSE] = maxLevel[DEFENSE] = def.defense();
        level[RANGED] = maxLevel[RANGED] = def.ranged();
        level[STRENGTH] = maxLevel[STRENGTH] = def.strength();
        level[HITS] = maxLevel[HITS] = def.hits();
    }

    public boolean finishedPath() {
        return pathLen == 0;
    }

    public void resetPath() {
        pathLen = 0;
        pathHead = 0;
        held = false;
    }

    @Override
    public boolean isPlayer() {
        return false;
    }

    @Override
    public int index() {
        return index;
    }

    public int region() {
        return region;
    }

    @Override
    public String toString() {
        return "[NPC:" + index + ":" + id + " @ (" + x + ", " + y + ")]";
    }
}
