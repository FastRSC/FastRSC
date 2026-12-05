package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.server.view.ViewUpdater;
import fastrsc.testing.TestInputs;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * OpenPK's points: fastrsc's handler refuses a reduce whose experience would not fit
 * (deliberate deviations (design §2, U4)).
 */
class PointsTest {

    private static final int DEFENSE = 1;
    private static final int RATIO = 3;

    private static Player player(GameWorld world) {
        Player p = new Player("pointer", 4242, world.skills.count(), 0);
        p.x = 122;
        p.y = 647;
        p.loggedIn = true;
        System.arraycopy(world.skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        System.arraycopy(world.skills.minLevels(), 0, p.level, 0, p.level.length);
        p.xp[DEFENSE] = SkillTable.experienceForLevel(40);
        p.level[DEFENSE] = 40;
        p.maxLevel[DEFENSE] = 40;
        p.xp[SkillTable.HITS] = SkillTable.experienceForLevel(40);
        p.level[SkillTable.HITS] = 40;
        p.maxLevel[SkillTable.HITS] = 40;
        return p;
    }

    private static String sent(Player p) {
        return new String(p.out.take(), StandardCharsets.ISO_8859_1);
    }

    private static GameWorld world() throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)).override(Map.of("want_openpk_points", "true", "openpk_points_to_gp_ratio",
                        Integer.toString(RATIO))), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 1_794_618_000_000L,
                config.game().gameTick());
        world.checkEquipment = p -> {};
        return world;
    }

    private static Points points(GameWorld world) {
        return new Points(world, new Items(world, new WorldEntry(world, new ViewUpdater(world))));
    }

    @Test
    void fastrsc_refuses_that_amount_as_upstream_refuses_a_negative_one() throws Exception {
        GameWorld world = world();
        Points points = points(world);
        Player p = player(world);

        for (int option : new int[] {Points.REDUCE_DEFENSE, Points.INCREASE_DEFENSE, Points.REDUCE_MAGIC}) {
            points.handle(p, option, 1 << 29);
            assertTrue(sent(p).contains("Please enter a positive number."), "option " + option);
            points.handle(p, option, Integer.MAX_VALUE);
            assertTrue(sent(p).contains("Please enter a positive number."), "option " + option);
        }
        points.handle(p, Points.REDUCE_DEFENSE, -1);
        assertTrue(sent(p).contains("Please enter a positive number."));
        assertEquals(SkillTable.experienceForLevel(40), p.xp[DEFENSE]);
        assertEquals(SkillTable.experienceForLevel(40), p.xp[SkillTable.HITS]);
        assertEquals(0, p.openPkPoints);

        points.handle(p, Points.REDUCE_DEFENSE, (1 << 29) - 1);
        assertTrue(sent(p).contains("You do not have that much exp in that stat"), "below the wrap, upstream's checks apply");

        points.handle(p, Points.REDUCE_DEFENSE, 100);
        sent(p);
        assertEquals(SkillTable.experienceForLevel(40) - 400, p.xp[DEFENSE], "four experience a point");
        assertEquals(SkillTable.experienceForLevel(40) - 133, p.xp[SkillTable.HITS], "the hits a third as much");
        assertEquals(100, p.openPkPoints);

        points.handle(p, Points.POINTS_TO_GP, 1 << 29);
        String told = sent(p);
        assertFalse(told.contains("Please enter a positive number."), "coins are counted in a long: not refused");
        assertTrue(told.contains("You do not have enough points!"));
        points.handle(p, Points.POINTS_TO_GP, 1 << 30);
        told = sent(p);
        assertTrue(told.contains("You can't convert that many points at once!"));
        assertTrue(told.contains("Your converted points has been adjusted to " + Integer.MAX_VALUE / RATIO));
        assertTrue(told.contains("You do not have enough points!"));
        assertEquals(100, p.openPkPoints);
    }

    /**
     * A reduce that takes the Hits maximum below 10 lifts the level and the maximum to 10 together, a
     * deliberate deviation (design §2, U100): upstream's {@code setSkill(HITS, 10, 4616)} (InterfaceOptionHandler.java:754-756) sets the current
     * level and the experience and leaves the maximum below 10 (Skills.java:100-104).
     */
    @Test
    void the_hits_floor_lifts_the_maximum_too() throws Exception {
        GameWorld world = world();
        Points points = points(world);
        Player p = player(world);
        p.xp[SkillTable.HITS] = SkillTable.experienceForLevel(10);
        p.level[SkillTable.HITS] = 10;
        p.maxLevel[SkillTable.HITS] = 10;

        points.handle(p, Points.REDUCE_DEFENSE, 100);
        sent(p);
        assertEquals(SkillTable.experienceForLevel(40) - 400, p.xp[DEFENSE]);
        assertEquals(4616, p.xp[SkillTable.HITS], "level 10's experience");
        assertEquals(10, p.level[SkillTable.HITS], "the current level");
        assertEquals(10, p.maxLevel[SkillTable.HITS], "the maximum");
        assertEquals(100, p.openPkPoints);
    }
}
