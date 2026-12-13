package openrsc.nav.walkfile;

import java.util.List;
import openrsc.gamedata.geometry.Point;

/**
 * The tiles a plugin puts a player down on that no transport of the planner leads to: a quest's cutscene, a minigame,
 * a fall or a trap. Each is where the server teleports the player, so the area around it is one a character can be in.
 */
final class Placements {

    private static final String PLUGINS =
            "https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/";
    private static final String SRC =
            "https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/";

    /** A tile and the line of the upstream server that puts a player there. */
    record Placement(Point tile, String source) {}

    static final List<Placement> ALL = List.of(
            at(414, 11, PLUGINS + "quests/members/TheHolyGrail.java#L387"),
            at(609, 715, PLUGINS + "quests/members/FightArena.java#L116"),
            at(408, 753, PLUGINS + "quests/members/grandtree/GrandTree.java#L825"),
            at(272, 742, SRC + "content/minigame/fishingtrawler/FishingTrawler.java#L72"),
            at(251, 729, SRC + "content/minigame/fishingtrawler/FishingTrawler.java#L75"),
            at(320, 742, SRC + "content/minigame/fishingtrawler/FishingTrawler.java#L80"),
            at(299, 729, SRC + "content/minigame/fishingtrawler/FishingTrawler.java#L83"),
            at(254, 759, SRC + "content/minigame/fishingtrawler/FishingTrawler.java#L34"),
            at(302, 759, SRC + "content/minigame/fishingtrawler/FishingTrawler.java#L35"),
            at(456, 3352, PLUGINS + "quests/members/MerlinsCrystal.java#L86"),
            at(259, 3472, PLUGINS + "quests/free/DragonSlayer.java#L349"),
            at(259, 3493, PLUGINS + "quests/free/DragonSlayer.java#L351"),
            at(281, 3472, PLUGINS + "quests/free/DragonSlayer.java#L353"),
            at(281, 3493, PLUGINS + "quests/free/DragonSlayer.java#L355"),
            at(600, 3409, PLUGINS + "misc/SewerValve.java#L77"),
            at(622, 3410, PLUGINS + "misc/SewerValve.java#L83"),
            at(622, 3422, PLUGINS + "misc/SewerValve.java#L89"),
            at(622, 3434, PLUGINS + "misc/SewerValve.java#L95"),
            at(621, 3465, PLUGINS + "misc/SewerValve.java#L101"),
            at(629, 3558, PLUGINS + "quests/members/watchtower/WatchTowerObstacles.java#L228"),
            at(647, 3644, PLUGINS + "quests/members/watchtower/WatchTowerMechanism.java#L319"),
            at(74, 3626, PLUGINS + "quests/members/touristtrap/TouristTrap.java#L1086"),
            at(544, 3330, PLUGINS + "defaults/DoorAction.java#L446"),
            at(391, 852, PLUGINS + "defaults/DoorAction.java#L1295"),
            at(352, 3650, PLUGINS + "quests/members/shilovillage/ShiloVillageUtils.java#L50"),
            at(743, 3475, PLUGINS + "quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L404"),
            at(748, 3482, PLUGINS + "quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L406"),
            at(738, 3483, PLUGINS + "quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L408"),
            at(736, 3475, PLUGINS + "quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L410"),
            at(730, 3478, PLUGINS + "quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L412"),
            at(734, 3483, PLUGINS + "quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java#L176"));

    private Placements() {}

    private static Placement at(int x, int y, String source) {
        return new Placement(Point.of(x, y), source);
    }
}
