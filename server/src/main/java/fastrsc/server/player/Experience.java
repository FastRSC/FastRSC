package fastrsc.server.player;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;

/**
 * Experience earned: {@code Player.incExp} (Player.java:1732-1918) and {@code Skills.addExperience}
 * (model/Skills.java:209-291), the party's share included, on a custom client that takes single stat updates.
 */
public final class Experience {

    /** {@code Player.MAX_FATIGUE}. */
    private static final int MAX_FATIGUE = Player.MAX_FATIGUE;
    /** The skills upstream counts as combat for the experience rate (Player.java:1706-1710), by name. */
    private static final String[] COMBAT_SKILLS = {
        "Attack", "Defense", "Strength", "Hits", "Ranged", "PrayGood", "PrayEvil", "Prayer", "GoodMagic", "EvilMagic", "Magic"
    };
    /** {@code Skill.PRAYER} on a world with one prayer skill. */
    private static final int PRAYER = 5;
    private static final int CROWN_OF_THE_ARTISAN = Crowns.CROWN_OF_THE_ARTISAN;
    /** The skills the crown of the artisan doubles (Player.java:1786-1787). */
    private static final String[] ARTISAN_SKILLS = {"Herblaw", "Crafting", "Fletching", "Smithing", "Runecraft", "Cooking"};

    private final GameWorld world;
    private final SkillTable skills;
    private final boolean[] combatSkill;
    private final boolean[] artisanSkill;
    private final int fishing;

    public Experience(GameWorld world) {
        this.world = world;
        this.skills = SkillTable.of(world.config);
        this.combatSkill = flags(COMBAT_SKILLS);
        this.artisanSkill = flags(ARTISAN_SKILLS);
        this.fishing = skills.index("Fishing");
    }

    private boolean[] flags(String[] names) {
        boolean[] out = new boolean[skills.count()];
        for (String n : names) {
            int i = skills.index(n);
            if (i >= 0) {
                out[i] = true;
            }
        }
        return out;
    }

    /** {@code incExp(int[] skillDist, int skillXP, boolean useFatigue)} (Player.java:1732-1747). */
    public void award(Player p, int[] dist, int xp, boolean useFatigue) {
        if (world.config.game().wantFatigue() && useFatigue && p.fatigue >= MAX_FATIGUE) {
            // Authentic: four lines for a melee kill at full fatigue, whatever the style.
            for (int i = 0; i < 4; i++) {
                message(p, "@gre@You are too tired to gain experience, get some rest!");
            }
            return;
        }
        for (int i = 0; i < dist.length; i++) {
            int x = xp * dist[i];
            if (x == 0) {
                continue;
            }
            award(p, i, x, useFatigue, false);
        }
    }

    /** {@code incExp(skill, origSkillXP, useFatigue, fromQuest)} (Player.java:1753-1918). */
    public void award(Player p, int skill, int origXp, boolean useFatigue, boolean fromQuest) {
        if (p.cacheBool("freezexp", false)) {
            if (world.config.game().wantFatigue()) {
                message(p, "You can not gain experience right now!");
            } else if (!p.warnedXpOff) {
                message(p, "You have disabled experience gain.Use a sleeping bag or bed to re-enable,");
                p.warnedXpOff = true;
            }
            return;
        }
        int skillXp = origXp;
        // The crown's roll comes before the fatigue test, so a wearer too tired still rolls (Player.java:1774-1780).
        boolean doubledXp = false;
        if (useFatigue && !fromQuest && artisanSkill[skill] && world.config.custom().wantCustomSprites() && wearsCrownOfTheArtisan(p)
                && world.crowns.artisan(p)) {
            skillXp *= 2;
            doubledXp = true;
        }
        if (world.config.game().wantFatigue() && useFatigue) {
            if (p.fatigue >= MAX_FATIGUE) {
                message(p, "@gre@You are too tired to gain experience, get some rest!");
                return;
            }
            // Melee skills, ids 0 to 3, tire at 5 a point; every other skill at 8 (Player.java:1805-1817).
            p.fatigue += skill <= 3 ? skillXp * 5 : skillXp * 8;
            if (p.fatigue > MAX_FATIGUE) {
                p.fatigue = MAX_FATIGUE;
            }
        }
        if (doubledXp) {
            // Player.java:1812-1815.
            Items.questMessage(p, "Your crown shines and you become more experienced");
            world.crowns.useArtisanCharge(p);
        }
        // Tutorial island caps fishing at 200 experience, the catch counted as its multiplier makes it. Upstream adds the
        // catch's experience on top of the cap and tests the catch before the multiplier (Player.java:1818-1824,
        // :1924), so at a skilling rate of 2 catches run 0, 80, 160, 240; a deliberate deviation (design §2, U70) holds
        // 200 at any rate.
        if (p.inBounds(190, 720, 240, 770) && Xp.add(world.uncappedExperience, p.xp[skill], (int) (skillXp * multiplier(p, skill))) > 200
                && skill == fishing) {
            setExperience(p, skill, 200);
            skillXp = 0;
        }
        int thisXp = skillXp;
        if (world.config.party().wantPartyXpShare() && p.party != null
                && (world.config.party().partyIronManCanShare() || !isIronMan(p))) {
            thisXp = shareWithParty(p, skill, skillXp);
        }
        // Upstream's compound assignment, int *= double, truncates the product (Player.java:1923-1924).
        thisXp = (int) (Math.min(thisXp, skillXp) * multiplier(p, skill));
        if (world.config.custom().wantOpenpkPoints()) {
            addOpenPkPoints(p, thisXp);
        } else {
            addExperience(p, skill, thisXp);
        }
        if (world.config.game().wantFatigue() && useFatigue) {
            p.send(new Outbound.Fatigue(p.fatigue));
        }
    }

    /** {@code Player.isIronMan}: iron man, ultimate or hardcore, not transfer (Player.java:522-526). */
    private static boolean isIronMan(Player p) {
        return p.ironMan >= 1 && p.ironMan <= 3;
    }

    /**
     * The party's experience share (Player.java:1830-1914): the members in range, on another IP and not iron men
     * share the experience, raised by the party size and lowered by each one's distance; what the skiller keeps is
     * returned. Each compound assignment of a double to an int truncates, as upstream's do.
     */
    private int shareWithParty(Player p, int skill, int skillXp) {
        var cfg = world.config.party();
        java.util.List<Player> sharers = new java.util.ArrayList<>();
        int xpLeftToReward = skillXp;
        for (fastrsc.server.model.player.Party.Member m : p.party.members) {
            Player other = m.player;
            boolean inRange = cfg.partyShareInfiniteRange() || (p.y / 944 == other.y / 944
                    && Math.abs(p.x - other.x) <= cfg.partyShareMaxX()
                    && Math.abs(normalizeFloor(p.y) - normalizeFloor(other.y)) <= cfg.partyShareMaxY());
            boolean notSameIp = cfg.partyShareWithSameIp() || !p.loginIp.equals(other.loginIp);
            boolean notIronMan = cfg.partyIronManCanShare() || !isIronMan(other);
            if (inRange && notSameIp && notIronMan && other != p) {
                sharers.add(other);
            }
        }
        int shareCount = sharers.size();
        if (shareCount == 0) {
            return xpLeftToReward;
        }
        shareCount++;
        int sized = Math.min(shareCount, cfg.partyMaxSizeForAdditionalXp());
        switch (cfg.partyShareSizeAlgorithm()) {
            case "linear" -> xpLeftToReward = (int) (xpLeftToReward * (1.0 + cfg.partyAdditionalXpPercentPerPlayer() * sized));
            case "exponential" -> xpLeftToReward = (int) (xpLeftToReward * Math.pow(1.0 + cfg.partyAdditionalXpPercentPerPlayer(), sized));
            default -> world.log("Unrecognized PARTY_SHARE_SIZE_ALGORITHM provided in config");
        }
        int totalXpToReward = xpLeftToReward;
        int maxXpPerSharedPlayer = (int) (((1.0 / shareCount) * (1.0 - cfg.partySaveXpForSkillerPercent())) * totalXpToReward);
        for (Player other : sharers) {
            double dropoff = 1.0;
            int distance = Math.abs(p.x - other.x) + Math.abs(normalizeFloor(p.y) - normalizeFloor(other.y));
            switch (cfg.partyShareDistanceAlgorithm()) {
                case "linear" -> dropoff *= 1.0 - cfg.partyDistancePercentDecrease() * distance;
                case "exponential" -> dropoff *= Math.pow(1.0 - cfg.partyDistancePercentDecrease(), distance);
                default -> world.log("Unrecognized PARTY_SHARE_DISTANCE_ALGORITHM provided in config");
            }
            int playerXp = (int) (maxXpPerSharedPlayer * dropoff);
            xpLeftToReward -= playerXp;
            playerXp = (int) (playerXp * multiplier(other, skill));
            if (world.config.custom().wantOpenpkPoints()) {
                addOpenPkPoints(other, playerXp);
            } else {
                addExperience(other, skill, playerXp);
            }
        }
        return xpLeftToReward;
    }

    /** {@code Player.addOpenPkPoints} (Player.java:3084-3087): the points, and the count sent (148). */
    public static void addOpenPkPoints(Player p, long points) {
        p.openPkPoints += points;
        p.send(new Outbound.OpenPkPoints(p.openPkPoints));
    }

    /** {@code Entity.normalizeFloor}: the y within its floor, floors 944 apart (Entity.java:157-161). */
    private static int normalizeFloor(int y) {
        return y - 944 * (y / 944);
    }

    /**
     * {@code Skills.setExperience} (Skills.java:132-151): the level moves with the experience, current and max alike, and a
     * new maximum goes to the store at once. {@code exp} is held as the world holds experience ({@link Xp#set}).
     */
    public void setExperience(Player p, int skill, long exp) {
        int oldLevel = p.maxLevel[skill];
        p.xp[skill] = Xp.set(world.uncappedExperience, exp);
        int newLevel = SkillTable.levelForExperience(p.xp[skill], world.config.game().playerLevelLimit());
        if (oldLevel != newLevel) {
            p.level[skill] += newLevel - oldLevel;
            p.maxLevel[skill] += newLevel - oldLevel;
            p.appearanceChanged = true;
            world.saveMaxSkill.write(p, skill, p.maxLevel[skill]);
        }
        sendStat(world, p, skill);
    }

    /**
     * {@code Player.incQuestExp} (Player.java:1674-1684): a frozen player is told a quarter of the experience it would
     * have had with the world's rates, which a one-experience player does not take; the award itself is the bare amount.
     */
    public void awardQuest(Player p, int skill, int amount, boolean useFatigue) {
        int applied = amount;
        if (!p.cacheBool("onexp_mode", false)) {
            applied = (int) Math.round(multiplier(p, skill) * amount);
        }
        if (p.cacheBool("freezexp", false)) {
            message(p, "You passed on " + applied / 4 + " " + world.skills.names().get(skill) + " experience because your exp is frozen.");
            return;
        }
        award(p, skill, amount, useFatigue, true);
    }

    /** {@code getExperienceMultiplier} (Player.java:1692-1730). */
    private double multiplier(Player p, int skill) {
        double m = 1.0;
        if (world.config.game().isDoubleExp()) {
            m *= 2.0;
        }
        if (p.cacheBool("onexp_mode", false)) {
            return m;
        }
        m = combatSkill[skill] ? world.config.game().combatExpRate() : world.config.game().skillingExpRate();
        // The mage bank's entrance does not count as the wilderness here.
        if (fastrsc.server.npc.NpcAi.inWilderness(p.x, p.y) && !p.inBounds(220, 108, 225, 111)) {
            m += world.config.game().wildernessBoost();
            if (p.skulled()) {
                m += world.config.game().skullBoost();
            }
        }
        return m;
    }

    /**
     * {@code Skills.addExperience} (model/Skills.java:209-291). With {@code uncapped_experience} the sum is the true one,
     * held at {@link Long#MAX_VALUE}: no wrap, no limit held to, the first time past the limit still stamped;
     * a deliberate deviation (design §2, D-uncapped-experience).
     */
    public void addExperience(Player p, int skill, int exp) {
        boolean uncapped = world.uncappedExperience;
        int oldLevel = p.maxLevel[skill];
        long oldExp = p.xp[skill];
        p.xp[skill] = Xp.add(uncapped, oldExp, exp);
        int limitXp = world.config.game().experienceLimit();
        boolean completedCycle = !uncapped && oldExp < 0 && p.xp[skill] >= 0;
        boolean achievedMax = uncapped ? p.xp[skill] >= Integer.toUnsignedLong(limitXp)
                : Integer.compareUnsigned((int) p.xp[skill], limitXp) >= 0;
        if (completedCycle || achievedMax) {
            // Skills.java:217-228: held at the limit on a world that caps; the first time is stamped on any world.
            if (world.config.game().wantExperienceCap() && !uncapped) {
                p.xp[skill] = world.config.game().experienceLimit();
            }
            if (p.expCaps[skill] == 0) {
                // Upstream writes the stamp at once, apart from any save (Skills.java:221-227, PlayerService.java:465);
                // here the player's next save stores it with the experience that earned it, in one transaction:
                // a deliberate deviation (design §2, D-cap-stamp-saved).
                p.expCaps[skill] = world.wallTime() / 1000;
            }
        }
        int limit = world.config.game().playerLevelLimit();
        int newLevel = oldLevel;
        if (oldLevel < limit) {
            newLevel = SkillTable.levelForExperience(p.xp[skill], oldLevel, limit);
        }
        int levelDiff = newLevel - oldLevel;
        p.send(new Outbound.ExperienceChange(skill, p.level[skill], p.maxLevel[skill], p.xp[skill]));
        if (levelDiff > 0) {
            p.level[skill] += levelDiff;
            p.maxLevel[skill] += levelDiff;
            world.saveMaxSkill.write(p, skill, p.maxLevel[skill]);
            String name = skill == 1 ? "defence" : skill == SkillTable.HITS ? "hitpoints" : skills.names().get(skill).toLowerCase();
            // An OpenPK world neither tells nor sounds a level gained (Skills.java:265).
            if (world.config.custom().wantOpenpkPoints()) {
                sendStat(world, p, skill);
                p.appearanceChanged = true;
                return;
            }
            // Skills.java:265-273: the live feed's row for the last levels before the limit, and another for the limit.
            int top = world.config.game().skillingExpRate() > 1.0 && !p.cacheBool("onexp_mode", false) ? 9 : 19;
            if (newLevel >= limit - top && newLevel <= limit - 1) {
                world.gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, p, null, p.username, "has achieved level-" + newLevel + " in " + name + "!");
            } else if (newLevel == limit) {
                world.gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, p, null, p.username, "has achieved level-" + newLevel + " in " + name
                        + ", the maximum possible! Congratulations!");
            }
            if (world.config.game().memberWorld()) {
                p.send(new Outbound.PlaySound("advance"));
            }
            message(p, "@gre@You just advanced " + levelDiff + " " + name + " level!");
            int req = world.config.game().globalMessageReadingTotalLevelReq();
            if ((world.config.custom().wantGlobalChat() || world.config.custom().wantGlobalFriend()) && p.totalLevel() >= req
                    && p.totalLevel() - levelDiff < req) {
                world.globalChatEligible.accept(p);
            }
            sendStat(world, p, skill);
            p.appearanceChanged = true;
        }
    }

    /**
     * {@code Skills.setLevel(skill, level)} (Skills.java:106-122): never below 0, then SEND_STAT; a stat
     * other than prayer and hits resyncs the stat restoration. Upstream's prayer sets the prayer points to the level's
     * (:118-121); the drain's count is kept here, a deliberate deviation (design §2, U200).
     */
    public static void setLevel(GameWorld world, Player p, int skill, int level) {
        setLevel(world, p, skill, level, true);
    }

    /** {@code Skills.setLevel(skill, level, sendUpdate)} (Skills.java:106-122): no packet unless {@code sendUpdate}. */
    public static void setLevel(GameWorld world, Player p, int skill, int level, boolean sendUpdate) {
        p.level[skill] = Math.max(level, 0);
        if (sendUpdate) {
            sendStat(world, p, skill);
        }
        if (skill != PRAYER && skill != SkillTable.HITS) {
            p.statRestore.tryResyncStat();
        }
    }

    /**
     * {@code Skills.sendUpdate} (Skills.java:299-308): the one stat, or every stat to a client with no single stat update,
     * {@code sendStats}' under the world's settings ({@code WorldEntry.stats}).
     */
    static void sendStat(GameWorld world, Player p, int skill) {
        if (!p.profile.skillUpdatePacket()) {
            sendStats(world, p);
            return;
        }
        p.send(new Outbound.Stat(skill, p.level[skill], p.maxLevel[skill], p.xp[skill]));
    }

    /** {@code Skills.sendUpdateAll} (Skills.java:317-320): every stat, {@code ActionSender.sendStats}. */
    public static void sendStats(GameWorld world, Player p) {
        p.send(fastrsc.server.login.WorldEntry.stats(world.config, p));
    }

    private static boolean wearsCrownOfTheArtisan(Player p) {
        for (fastrsc.server.model.player.Item i : p.equipment) {
            if (i != null && i.id == CROWN_OF_THE_ARTISAN) {
                return true;
            }
        }
        for (fastrsc.server.model.player.Item i : p.inventory) {
            if (i.wielded && i.id == CROWN_OF_THE_ARTISAN) {
                return true;
            }
        }
        return false;
    }

    static void message(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, 0, text));
    }
}
