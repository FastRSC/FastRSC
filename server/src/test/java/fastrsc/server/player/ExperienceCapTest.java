package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import org.junit.jupiter.api.Test;

/**
 * The experience limit (Skills.java:213-228): a world that caps holds a skill at it; any world stamps the first time a
 * skill reaches it or wraps past zero. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class ExperienceCapTest {

    private static final int MINING = 14;

    @Test
    void aCappingWorldHoldsTheSkillAtItsLimitAndStampsTheFirstTime() throws Exception {
        GameWorld world = TestWorld.of("rsccabbage.conf");
        int limit = world.config.game().experienceLimit();
        assertEquals(4_000_000_000L, Integer.toUnsignedLong(limit), "the conf's limit");
        Player p = capped(world, limit - 10);
        Experience experience = new Experience(world);
        world.skipTicks(10_000);
        long first = world.wallTime() / 1000;

        experience.addExperience(p, MINING, 100);
        assertEquals(limit, p.xp[MINING], "held at the limit");
        assertEquals(first, p.expCaps[MINING], "the first time");

        world.skipTicks(10_000);
        experience.addExperience(p, MINING, 100);
        assertEquals(limit, p.xp[MINING], "still the limit");
        assertEquals(first, p.expCaps[MINING], "stamped once");
        assertEquals(0, p.expCaps[MINING + 1], "the other skills unstamped");
    }

    @Test
    void aWorldWithoutTheCapLetsTheExperienceWrapAndStampsIt() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = capped(world, -5);
        Experience experience = new Experience(world);
        world.skipTicks(10_000);

        experience.addExperience(p, MINING, 10);
        assertEquals(5, p.xp[MINING], "wrapped past zero, unclamped");
        assertEquals(world.wallTime() / 1000, p.expCaps[MINING], "the wrap's time");
    }

    /** Without the switch, upstream's int: negative past 2^31 at level 99 still, and sent as those bits. */
    @Test
    void anUncappedConfWithoutTheSwitchGoesNegativePastTwoToThe31() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = capped(world, Integer.MAX_VALUE - 5);
        Experience experience = new Experience(world);

        experience.addExperience(p, MINING, 10);
        assertEquals(Integer.MIN_VALUE + 4, p.xp[MINING], "upstream's int, wrapped negative");
        assertEquals(99, p.maxLevel[MINING]);
        assertEquals(0, p.expCaps[MINING], "not the limit, which is -1 unsigned");
        assertEquals(Integer.MIN_VALUE + 4, Xp.authenticWire(p.xp[MINING]), "sent as the int's bits");
        assertEquals(Integer.MIN_VALUE + 4, Xp.customWire(p.xp[MINING]), "sent as the int's bits");
        assertEquals(1L << 31 | 4, Xp.stored(p.xp[MINING]), "stored unsigned");
    }

    /**
     * With the switch a cap world holds nothing at its limit and nothing wraps, the first time past the limit still
     * stamped: a deliberate deviation (design §2, D-uncapped-experience).
     */
    @Test
    void theSwitchCountsOnPastTheLimitAndBothPowersOfTwo() throws Exception {
        GameWorld world = TestWorld.of("rsccabbage.conf");
        world.uncappedExperience = true;
        long limit = Integer.toUnsignedLong(world.config.game().experienceLimit());
        Player p = capped(world, 0);
        p.xp[MINING] = (1L << 31) - 10;
        Experience experience = new Experience(world);
        world.skipTicks(10_000);

        experience.addExperience(p, MINING, 100);
        assertEquals((1L << 31) + 90, p.xp[MINING], "past 2^31, positive");
        assertEquals(0, p.expCaps[MINING]);
        p.xp[MINING] = limit - 10;
        experience.addExperience(p, MINING, 100);
        assertEquals(limit + 90, p.xp[MINING], "past the limit, not held");
        long first = world.wallTime() / 1000;
        assertEquals(first, p.expCaps[MINING], "the first time past the limit");
        p.xp[MINING] = (1L << 32) - 10;
        world.skipTicks(10_000);
        experience.addExperience(p, MINING, 100);
        assertEquals((1L << 32) + 90, p.xp[MINING], "past 2^32, no wrap");
        assertEquals(first, p.expCaps[MINING], "stamped once");
        assertEquals(99, p.maxLevel[MINING]);
        p.xp[MINING] = Long.MAX_VALUE - 50;
        experience.addExperience(p, MINING, 100);
        assertEquals(Long.MAX_VALUE, p.xp[MINING], "held at the top");
        assertEquals(Integer.MAX_VALUE, Xp.authenticWire(p.xp[MINING]));
        assertEquals(-1, Xp.customWire(p.xp[MINING]));
    }

    /** With the switch a level still comes from the curve, a huge count at the level limit. */
    @Test
    void theSwitchSetsAHugeCountsLevelFromTheCurve() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.uncappedExperience = true;
        Player p = TestWorld.player(world, "setter", 1, 120, 648);
        Experience experience = new Experience(world);

        experience.setExperience(p, MINING, 1L << 40);
        assertEquals(1L << 40, p.xp[MINING]);
        assertEquals(99, p.maxLevel[MINING]);
        assertEquals(99, p.level[MINING]);
        experience.setExperience(p, MINING, -5);
        assertEquals(0, p.xp[MINING], "floored at 0");
        assertEquals(1, p.maxLevel[MINING]);
    }

    private static Player capped(GameWorld world, int xp) {
        Player p = TestWorld.player(world, "miner", 1, 120, 648);
        p.level[MINING] = 99;
        p.maxLevel[MINING] = 99;
        p.xp[MINING] = xp;
        return p;
    }
}
