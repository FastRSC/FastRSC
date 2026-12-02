package fastrsc.content.api.model;

import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;

/**
 * Upstream's {@code Skills} (model/Skills.java) for a mob, over the engine's levels: a player's current
 * levels, maxima and experience, or an NPC's levels and {@code maxStatsMob} over every skill the world has.
 */
public final class Skills {

    private final Mob mob;
    private final Player player;
    private final fastrsc.server.model.Npc npc;
    private final int[] levels;
    private final int[] maxStats;
    private final long[] exps;

    public Skills(Player player) {
        this.mob = player;
        this.player = player;
        this.npc = null;
        this.levels = player.engine().level;
        this.maxStats = player.engine().maxLevel;
        this.exps = player.engine().xp;
    }

    /** An NPC's: its maxima are upstream's {@code maxStatsMob} (Skills.java:330-340), it has no experience. */
    public Skills(Npc npc) {
        this.mob = npc;
        this.player = null;
        this.npc = npc.engine();
        this.levels = this.npc.level;
        this.maxStats = this.npc.maxLevel;
        this.exps = null;
    }

    public int getLevel(int skill) {
        return levels[skill];
    }

    /** Skills.java:330-340. */
    public int getMaxStat(int skill) {
        return maxStats[skill];
    }

    /** Skills.java:88-94: the maxima summed over every skill the world has. */
    public int getTotalLevel() {
        int total = 0;
        for (int i = 0; i < levels.length; i++) {
            total += getMaxStat(i);
        }
        return total;
    }

    /** Upstream's int: the world's held value, or with {@code uncapped_experience} that held at the int's top ({@code Xp.asInt}). */
    public int getExperience(int skill) {
        if (exps == null) {
            throw new fastrsc.server.Unreachable("content reads the experience of players only (Skills.java:44-50)");
        }
        return fastrsc.server.player.Xp.asInt(exps[skill]);
    }

    public void setLevel(int skill, int level, boolean sendUpdate) {
        setLevel(skill, level, sendUpdate, false);
    }

    public void setLevel(int skill, int level) {
        setLevel(skill, level, true);
    }

    /**
     * Skills.java:106-122: floored at 0; a change to any skill but hits and prayer resyncs the mob's stat
     * restoration ({@code Mob.tryResyncStatEvent}, Mob.java:1063-1065, the engine's). Upstream's prayer sets the
     * player's prayer points (:118-121); the engine's drain count is kept, a deliberate deviation (design §2, U200).
     */
    public void setLevel(int skill, int level, boolean sendUpdate, boolean fromRestoreEvent) {
        levels[skill] = level;
        if (levels[skill] <= 0) {
            levels[skill] = 0;
        }
        if (sendUpdate) {
            sendUpdate(skill);
        }
        if (skill != Skill.PRAYER.id() && skill != Skill.HITS.id() && !fromRestoreEvent) {
            tryResyncStatEvent();
        }
    }

    private void tryResyncStatEvent() {
        if (player != null) {
            player.engine().statRestore.tryResyncStat();
        } else {
            mob.getWorld().engine().npcStatSet.accept(npc);
        }
    }

    /** Skills.java:317-320. */
    public void sendUpdateAll() {
        if (player != null) {
            ActionSender.sendStats(player);
        }
    }

    /** Skills.java:299-308: a player's only. */
    private void sendUpdate(int skill) {
        if (player == null) {
            return;
        }
        if (player.getClientLimitations().supportsSkillUpdate) {
            ActionSender.sendStat(player, skill);
        } else {
            ActionSender.sendStats(player);
        }
    }

    public int count() {
        return levels.length;
    }

    /**
     * Skills.java:132-151: the level and the maximum move by the levels the experience gains or loses, under
     * {@code PLAYER_LEVEL_LIMIT}; a player's new maximum is written to the store at once
     * ({@code savePlayerMaxSkill}, the engine's {@code GameWorld.saveMaxSkill}). With {@code uncapped_experience} the int is
     * read unsigned, as upstream compares it with the limit (Skills.java:214), and a long is set whole:
     * a deliberate deviation (design §2, D-uncapped-experience).
     */
    public void setExperience(int skill, int exp) {
        setExperience(skill, fastrsc.server.player.Xp.fromInt(mob.getWorld().engine().uncappedExperience, exp));
    }

    /** {@link #setExperience(int, int)} of a count past an int's, held as the world holds experience ({@code Xp.set}). */
    public void setExperience(int skill, long exp) {
        if (exps == null) {
            throw new fastrsc.server.Unreachable("content sets the experience of players only (Skills.java:40)");
        }
        int oldLvl = getMaxStat(skill);
        exps[skill] = fastrsc.server.player.Xp.set(mob.getWorld().engine().uncappedExperience, exp);
        int newLvl = fastrsc.server.login.SkillTable.levelForExperience(exps[skill], mob.getConfig().PLAYER_LEVEL_LIMIT);
        int levelDiff = newLvl - oldLvl;
        if (oldLvl != newLvl) {
            levels[skill] += levelDiff;
            maxStats[skill] += levelDiff;
            mob.getUpdateFlags().setAppearanceChanged(true);
            if (player != null) {
                mob.getWorld().engine().saveMaxSkill.write(player.engine(), skill, maxStats[skill]);
            }
        }
        sendUpdate(skill);
    }

    /** Skills.java:187-189. */
    public void subtractLevel(int skill, int amount) {
        subtractLevel(skill, amount, true);
    }

    /** Skills.java:191-199: floored at 0, with no resync. */
    public void subtractLevel(int skill, int amount, boolean update) {
        levels[skill] = levels[skill] - amount;
        if (levels[skill] <= 0) {
            levels[skill] = 0;
        }
        if (update) {
            sendUpdate(skill);
        }
    }

    /**
     * Skills.java:343-355: back to the maximum, with no resync. Upstream's prayer sets the player's prayer points
     * (:351-353); the engine's drain count is kept, a deliberate deviation (design §2, U200).
     */
    public void normalize(int skill) {
        levels[skill] = getMaxStat(skill);
        sendUpdate(skill);
    }

    /**
     * Skills.java:368-381: a player's experience to the level's and its maximum written to the store at once
     * ({@code savePlayerMaxSkill}, the engine's {@code GameWorld.saveMaxSkill}); an NPC's {@code maxStatsMob}.
     * No update is sent.
     */
    public void setLevelTo(int skill, int level) {
        if (player != null) {
            exps[skill] = fastrsc.server.player.Xp.fromInt(mob.getWorld().engine().uncappedExperience,
                    fastrsc.server.login.SkillTable.experienceForLevel(level));
            maxStats[skill] = level;
            mob.getWorld().engine().saveMaxSkill.write(player.engine(), skill, level);
        } else {
            maxStats[skill] = level;
        }
        levels[skill] = level;
    }

    /** Skills.java:322-328: a copy. */
    public int[] getMaxStats() {
        int[] out = new int[maxStats.length];
        for (int skill = 0; skill < out.length; skill++) {
            out[skill] = getMaxStat(skill);
        }
        return out;
    }

    /** Skills.java:168-174: floored at 0, with no resync. */
    public void decrementLevel(int skill) {
        levels[skill]--;
        if (levels[skill] <= 0) {
            levels[skill] = 0;
        }
        sendUpdate(skill);
    }

    /** Skills.java:440-443. */
    public Skill[] getMagicSkills() {
        return mob.getConfig().DIVIDED_GOOD_EVIL ? new Skill[] {Skill.GOODMAGIC, Skill.EVILMAGIC} : new Skill[] {Skill.MAGIC};
    }

    /** Skills.java:445-448. */
    public Skill[] getPrayerSkills() {
        return mob.getConfig().DIVIDED_GOOD_EVIL ? new Skill[] {Skill.PRAYGOOD, Skill.PRAYEVIL} : new Skill[] {Skill.PRAYER};
    }
}
