package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.PublicScope;
import java.awt.image.BufferedImage;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.SplittableRandom;
import javax.imageio.ImageIO;
import openrsc.gamedata.world.CollisionMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A realm card's shot ({@link RealmShot}), the world it shows ({@link WorldsEndpoint#busiest}) and the players inside
 * its box ({@link WorldsEndpoint#inBox}).
 */
class RealmShotTest {

    /** {@code n} players about {@code x, z}, a few tiles apart. */
    private static List<Long> crowd(long x, long z, int n) {
        List<Long> out = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            out.add(x + i % 5);
            out.add(z + i % 3);
        }
        return out;
    }

    private static long[] tiles(List<List<Long>> crowds) {
        return crowds.stream().flatMap(List::stream).mapToLong(Long::longValue).toArray();
    }

    private static List<RealmShot.Hotspot> hotspots(long[] at, int max) {
        return RealmShot.hotspots(at, 944, RealmShot.REACH, max, RealmShot.APART);
    }

    @Test
    void theBusiestPlacesEachPlayerScoredByThoseTheCameraShowsRoundItTheBestFirstNoneCloseToAnother() {
        long[] at = tiles(List.of(crowd(120, 640, 30), crowd(300, 500, 10), crowd(125, 650, 8), crowd(600, 200, 2)));
        List<RealmShot.Hotspot> spots = hotspots(at, 3);
        assertEquals(3, spots.size());
        assertEquals(38, spots.getFirst().players(), "the two crowds by Lumbridge one place");
        assertTrue(Math.abs(spots.getFirst().x() - 122) <= 2 && Math.abs(spots.getFirst().z() - 643) <= 3,
                spots.getFirst().toString());
        assertEquals(List.of(10, 2), spots.subList(1, 3).stream().map(RealmShot.Hotspot::players).toList());
        assertEquals(640, hotspots(new long[] {120, 640 + 944}, 4).getFirst().z(), "an upper floor folded onto the ground");
        assertTrue(hotspots(new long[0], 4).isEmpty());
    }

    @Test
    void twoGroupsApartThePlaceIsTheBusierOneNotTheGroundBetween() {
        long[] at = tiles(List.of(crowd(200, 600, 20), crowd(236, 600, 15)));
        RealmShot.Hotspot first = hotspots(at, 4).getFirst();
        assertEquals(20, first.players(), "the busier group alone: " + first);
        assertTrue(Math.abs(first.x() - 202) <= 1 && Math.abs(first.z() - 601) <= 1, "on it: " + first);
    }

    @Test
    void aCrowdAtTheWildernessLineIsAPlaceOutsideIt() {
        RealmShot.Hotspot edge = hotspots(tiles(List.of(crowd(215, 431, 30))), 4).getFirst();
        assertTrue(edge.z() >= 431 && !PublicScope.hiddenTile(edge.x(), edge.z()), "south of the line: " + edge);
        // Either side of the hidden area's corner, their middle inside it: the place is a player's own tile.
        RealmShot.Hotspot corner = hotspots(tiles(List.of(crowd(338, 424, 12), crowd(330, 432, 12))), 4).getFirst();
        assertFalse(PublicScope.hiddenTile(corner.x(), corner.z()), corner.toString());
        assertEquals(24, corner.players(), "both groups in view");
    }

    @Test
    void aBoxCoversWhatTheCameraShowsAtItsFarthestCentredOnItsPlace() {
        long[] box = RealmShot.around(400, 500);
        assertEquals(800, box[0] + box[2]);
        assertEquals(1000, box[1] + box[3]);
        assertEquals(2 * RealmShot.HALF, box[2] - box[0]);
        assertTrue(RealmShot.HALF >= fastrsc.web.map.card3d.CardCamera.CROWD_REACH, "all the camera gathers its crowd from");
        assertTrue(RealmShot.REACH < RealmShot.HALF);
    }

    @Test
    void whileNoOneIsAboutTheRealmsOwnView() {
        RealmShot shot = new RealmShot("kimchi");
        long[] box = shot.box(100, new long[0]);
        assertArrayEquals(RealmShot.fallback("kimchi"), box);
        // Shares of the floor across Leaflet's lng, which runs against x.
        assertEquals(Math.round(CollisionMap.WIDTH * 0.28 - 0.5), (box[0] + box[2]) / 2);
        assertEquals(Math.round(CollisionMap.FLOOR_HEIGHT * 0.58 - 0.5), (box[1] + box[3]) / 2);
        assertNotEquals((RealmShot.fallback("radium")[0]), box[0], "each realm its own");
    }

    @Test
    void whileNoOneIsAboutASpotOfLandAtRandomEachShot() {
        boolean[] land = new boolean[CollisionMap.WIDTH * CollisionMap.FLOOR_HEIGHT];
        // One island, 500 by 400 tiles, the rest sea.
        for (int z = 300; z < 700; z++) {
            for (int x = 250; x < 750; x++) {
                land[z * CollisionMap.WIDTH + x] = true;
            }
        }
        RealmShot shot = new RealmShot("kimchi", new RealmShot.Land(land), new SplittableRandom(7));
        Set<List<Long>> seen = new HashSet<>();
        for (long n = 0; n < 6; n++) {
            long[] box = shot.box(n, new long[0]);
            long x = (box[0] + box[2]) / 2;
            long z = (box[1] + box[3]) / 2;
            assertTrue(x >= 250 && x < 750 && z >= 300 && z < 700, "on the island: " + x + ", " + z);
            assertArrayEquals(box, shot.box(n, new long[0]), "held through its shot");
            seen.add(List.of(x, z));
        }
        assertTrue(seen.size() > 1, "another spot each shot: " + seen);
        RealmShot none = new RealmShot("kimchi", new RealmShot.Land(new boolean[land.length]), new SplittableRandom(7));
        assertArrayEquals(RealmShot.fallback("kimchi"), none.box(0, new long[0]), "no land: the realm's own view");
    }

    @Test
    void theLandIsWhatIsNotTheImagesCommonestColour(@TempDir Path dir) throws Exception {
        // As the bake draws it: three pixels a tile, x from the right, z from the top; the corner land, most of it sea.
        int px = 3;
        BufferedImage im = new BufferedImage(CollisionMap.WIDTH * px, CollisionMap.FLOOR_HEIGHT * px, BufferedImage.TYPE_INT_RGB);
        java.awt.Graphics2D g = im.createGraphics();
        g.setColor(new java.awt.Color(80, 145, 255));
        g.fillRect(0, 0, im.getWidth(), im.getHeight());
        g.setColor(new java.awt.Color(18, 144, 0));
        g.fillRect(0, 0, 10 * px, 10 * px);
        g.dispose();
        Path png = dir.resolve("0.public.png");
        ImageIO.write(im, "png", png.toFile());
        RealmShot.Land land = RealmShot.Land.of(png);
        assertTrue(land != null);
        assertTrue(land.at(CollisionMap.WIDTH - 1, 0), "the image's top left corner");
        assertFalse(land.at(CollisionMap.WIDTH - 1, CollisionMap.FLOOR_HEIGHT - 1), "not its foot");
        assertFalse(land.at(500, 500), "the sea");
    }

    @Test
    void aCrowdUndergroundIsAPlaceOnTheUndergroundsFloor() {
        long[] at = new long[40];
        for (int i = 0; i < at.length; i += 2) {
            at[i] = 400;
            at[i + 1] = 3 * 944 + 300;
        }
        List<RealmShot.Hotspot> spots = hotspots(at, 4);
        assertEquals(1, spots.size());
        assertEquals(3 * 944 + 300, spots.getFirst().z(), "its z the underground's, not folded onto the ground");
        long[] box = RealmShot.around(400, 3 * 944 + 300);
        assertTrue(box[1] >= 3 * 944 && box[3] < 4 * 944, "its box on that floor: " + java.util.Arrays.toString(box));
    }

    @Test
    void aBoxNearTheWorldsEdgeIsMovedInsideIt() {
        long[] corner = RealmShot.around(0, 0);
        assertEquals(0, corner[0]);
        assertEquals(0, corner[1]);
        long[] far = RealmShot.around(CollisionMap.WIDTH - 1, CollisionMap.FLOOR_HEIGHT - 1);
        assertEquals(CollisionMap.WIDTH - 1, far[2]);
        assertEquals(CollisionMap.FLOOR_HEIGHT - 1, far[3]);
        assertEquals(2 * RealmShot.HALF, far[2] - far[0], "the same size");
    }

    @Test
    void theShotsTakeThePlacesInTurnEachHeldThroughItsShot() {
        long[] at = tiles(List.of(crowd(120, 640, 30), crowd(300, 500, 10), crowd(600, 200, 5)));
        RealmShot shot = new RealmShot("kimchi");
        Set<List<Long>> seen = new HashSet<>();
        for (long n = 0; n < 3; n++) {
            long[] box = shot.box(n, at);
            seen.add(List.of((box[0] + box[2]) / 2, (box[1] + box[3]) / 2));
            assertArrayEquals(box, shot.box(n, new long[] {10, 10}), "the same shot, the same place, whoever moved");
        }
        assertEquals(3, seen.size(), "each place in three shots: " + seen);
    }

    @Test
    void eachShotOpensWhereThePlayersAreThen() {
        RealmShot shot = new RealmShot("kimchi");
        long[] crowds = tiles(List.of(crowd(120, 640, 30), crowd(300, 500, 10)));
        shot.box(0, crowds);
        assertArrayEquals(RealmShot.around(302, 501), shot.box(1, tiles(List.of(crowd(300, 500, 4)))),
                "the crowd by Lumbridge gone: the place still about, not its empty box");
        assertArrayEquals(RealmShot.fallback("kimchi"), shot.box(2, new long[0]), "no one about: the realm's own view");
        assertArrayEquals(RealmShot.around(122, 641), shot.box(3, tiles(List.of(crowd(120, 640, 4)))),
                "and the next shot, as soon as someone is about");
    }

    @Test
    void theNextPlaceIsNeverTheOneJustShown() {
        long[] at = tiles(List.of(crowd(120, 640, 30), crowd(300, 500, 10), crowd(600, 200, 5)));
        List<RealmShot.Hotspot> spots = hotspots(at, 4);
        RealmShot.Hotspot a = spots.get(0);
        RealmShot.Hotspot b = spots.get(1);
        RealmShot.Hotspot c = spots.get(2);
        RealmShot shot = new RealmShot("kimchi");
        shot.take(0, new RealmShot.Choice(a, RealmShot.around(a.x(), a.z())));
        assertEquals(b, shot.choices(1, at).getFirst().spot(), "its turn");
        shot.take(0, new RealmShot.Choice(new RealmShot.Hotspot(b.x() + 10, b.z() + 5, 12), RealmShot.around(0, 0)));
        List<RealmShot.Choice> after = shot.choices(1, at);
        assertEquals(c, after.getFirst().spot(), "the place just shown, a few tiles on: the one after it");
        assertEquals(b, after.get(2).spot(), "and it last");
        shot.take(0, new RealmShot.Choice(a, RealmShot.around(a.x(), a.z())));
        assertEquals(a, shot.choices(1, tiles(List.of(crowd(120, 640, 30)))).getFirst().spot(), "the only place, again");
        assertNull(shot.choices(1, new long[0]).getFirst().spot(), "no one: the fallback");
    }

    @Test
    void theShownWorldIsKeptUntilAnotherIsClearlyBusierOrItEmpties() {
        List<Integer> worlds = List.of(1001, 1002, 1003);
        assertEquals(1002, WorldsEndpoint.busiest(worlds, List.of(1990, 2000, 2000), null), "the busiest, the first on a tie");
        assertEquals(1001, WorldsEndpoint.busiest(worlds, List.of(1990, 2000, 2010), 1001), "kept within the margin");
        assertEquals(1003, WorldsEndpoint.busiest(worlds, List.of(1800, 1900, 2000), 1001), "a tenth more takes it");
        assertEquals(1002, WorldsEndpoint.busiest(worlds, List.of(0, 1, 0), 1001), "an empty world keeps nothing");
        assertEquals(1002, WorldsEndpoint.busiest(List.of(1002, 1003), List.of(5, 5), 1001), "nor one no longer live");
        assertNull(WorldsEndpoint.busiest(List.of(), List.of(), 1001));
    }

    @Test
    void onlyThePositionsInsideTheBoxBothCornersIn() {
        long[] at = {100, 600, 120, 630, 140, 660, 141, 630, 120, 599, 3000, 3000};
        assertEquals(List.of(100L, 600L, 120L, 630L, 140L, 660L), WorldsEndpoint.inBox(at, new long[] {100, 600, 140, 660}));
    }
}
