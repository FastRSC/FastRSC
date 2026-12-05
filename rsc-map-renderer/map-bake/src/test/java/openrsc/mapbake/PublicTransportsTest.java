package openrsc.mapbake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.world.CollisionMap;
import openrsc.nav.RealDefs;
import openrsc.nav.Transport;
import openrsc.nav.transports.AllTransports;
import openrsc.nav.transports.Climbs;
import openrsc.nav.transports.NpcRoutes;
import openrsc.nav.transports.Portals;
import openrsc.nav.transports.SpecialDoor;
import org.junit.jupiter.api.Test;

class PublicTransportsTest {

    // A registry constant, a player-cache key, a routing switch, a note, a planner weight.
    private static final Pattern INTERNAL = Pattern.compile(
            "[A-Z0-9]+_[A-Z0-9_]+|\\bcache\\b|allowed|\\u2265|\\u2264| \\u2014 |\\bhits\\b|price|planner|\\bbot\\b");

    record Route(String action, int x, int z, String fare, String needs) {}

    record Place(String kind, String title, int x, int z, List<Route> routes) {}

    @Test
    void namesWhatIsTakenWhereItLandsItsFareAndNeedsInGameTerms() {
        List<Place> places = decode(PublicTransports.of(RealDefs.serverData()));
        Place tobias = only(places, "Captain Tobias");
        assertEquals("boat", tobias.kind());
        assertEquals(
                new Route("Talk to Captain Tobias", 324, 713, "30 Coins", null),
                tobias.routes().getFirst());
        Place guild = places.stream()
                .filter(p -> p.x() == 599 && p.z() == 757)
                .findFirst()
                .orElseThrow();
        assertEquals("door", guild.kind());
        assertEquals("Magic 66", guild.routes().getFirst().needs(), "the Wizards' Guild door");
        assertTrue(places.stream().anyMatch(p -> p.kind().equals("glider")), "the gnome gliders");
    }

    @Test
    void carriesNothingOfTheRoutingAndKeepsToTheMap() {
        for (Place p : decode(PublicTransports.of(RealDefs.serverData()))) {
            List<String> texts = new ArrayList<>(List.of(p.title()));
            for (Route r : p.routes()) {
                for (String s : new String[] {r.action(), r.fare(), r.needs()}) {
                    if (s != null) {
                        texts.add(s);
                    }
                }
                assertTrue(inWorld(r.x(), r.z()), p + " lands off the map");
            }
            for (String s : texts) {
                assertFalse(INTERNAL.matcher(s).find(), "routing's words in " + p.title() + ": " + s);
            }
            assertTrue(inWorld(p.x(), p.z()), p + " off the map");
            assertFalse(p.routes().isEmpty());
        }
    }

    @Test
    @SuppressWarnings("unchecked")
    void everyRouteIsDrawnFromWhereItsTransportStandsThePlayer() {
        for (ServerData data : List.of(RealDefs.serverData(), RealDefs.serverData(RealDefs.COLESLAW))) {
            Set<List<Integer>> taken = new HashSet<>();
            for (Transport t : AllTransports.defaultRegistry(data)) {
                for (Point e : t.entries()) {
                    Point l = t.destinationFrom(e);
                    taken.add(List.of(e.x(), e.y(), l.x(), l.y()));
                }
            }
            for (List<Object> p : PublicTransports.of(data).places()) {
                for (List<Object> r : (List<List<Object>>) p.get(7)) {
                    List<Integer> route = List.of((int) r.get(5), (int) r.get(6), (int) r.get(1), (int) r.get(2));
                    assertTrue(taken.contains(route), "a route from where none is taken: " + route + " of " + p);
                }
            }
        }
        // The Al Kharid toll gate: each way is taken from the side it leaves.
        PublicTransports.File file = PublicTransports.of(RealDefs.serverData());
        List<Object> gate = file.places().stream()
                .filter(p -> (int) p.get(2) == 92 && (int) p.get(3) == 649)
                .findFirst()
                .orElseThrow();
        for (List<Object> r : (List<List<Object>>) gate.get(7)) {
            assertNotEquals(r.get(5), r.get(1), "a crossing of the gate starts on the side it leaves: " + r);
            // Al Kharid, east of the gate, has the lower x.
            String heading = (int) r.get(1) < (int) r.get(5) ? "heading east" : "heading west";
            assertTrue(file.text().get((int) r.get(0)).endsWith(heading), "named as it goes: " + r);
        }
    }

    @Test
    void anAlternativeTheFareMeetsLeavesNothingToNeed() {
        // Either the beam's unlock or a rope; the rope is the fare.
        Place rope = only(
                decode(PublicTransports.of(RealDefs.serverData(RealDefs.COLESLAW))),
                "Search the beam and go down the rope");
        Route tied = rope.routes().stream()
                .filter(r -> "Rope".equals(r.fare()))
                .findFirst()
                .orElseThrow();
        assertEquals("Legends Quest complete", tied.needs());
    }

    @Test
    void eachRealmHasItsOwnTransports() {
        Place authentic = cookingGuild(decode(PublicTransports.of(RealDefs.serverData())));
        Place coleslaw = cookingGuild(decode(PublicTransports.of(RealDefs.serverData(RealDefs.COLESLAW))));
        assertEquals(
                "Cooking 32 and a chef's hat", authentic.routes().getFirst().needs());
        assertEquals(
                "Cooking 32 and (a chef's hat or cooking cape)",
                coleslaw.routes().getFirst().needs());
    }

    @Test
    void drawsATransportByItsRegistryAndHowFarItGoes() {
        Point here = Point.of(100, 500);
        assertEquals(
                PublicTransports.Kind.STAIRS,
                PublicTransports.kindOf(Climbs.class, "CLIMB", "Ladder", here, Point.of(100, 1444)));
        assertEquals(
                PublicTransports.Kind.BOAT,
                PublicTransports.kindOf(NpcRoutes.class, "SHIP_PORT_SARIM_TO_KARAMJA", null, here, Point.of(160, 560)));
        assertEquals(
                PublicTransports.Kind.GLIDER,
                PublicTransports.kindOf(NpcRoutes.class, "GLIDER_TO_VARROCK", null, here, Point.of(400, 300)));
        assertEquals(
                PublicTransports.Kind.TELEPORT,
                PublicTransports.kindOf(Portals.class, "PORTAL_AIR_ALTAR", "Portal", here, Point.of(101, 500)));
        assertEquals(
                PublicTransports.Kind.DOOR,
                PublicTransports.kindOf(SpecialDoor.class, "DOOR_WIZARDS_GUILD", "Door", here, Point.of(101, 500)));
        assertEquals(
                PublicTransports.Kind.BOAT,
                PublicTransports.kindOf(null, "LADY_OF_THE_WAVES", "Ship", here, Point.of(170, 650)),
                "a ship by its name");
        assertEquals(
                PublicTransports.Kind.TELEPORT,
                PublicTransports.kindOf(null, "FISHING_TRAWLER_EXIT_BARREL", "Barrel", here, Point.of(400, 500)),
                "a jump across the map");
        assertEquals(
                PublicTransports.Kind.STAIRS,
                PublicTransports.kindOf(null, "LADY_LUMBRIDGE_LEAVE_SHIP_LADDER", "Ladder", here, Point.of(100, 1444)),
                "a ship's ladder climbs");
    }

    private static Place cookingGuild(List<Place> places) {
        return places.stream()
                .filter(p -> p.x() == 179 && p.z() == 488)
                .findFirst()
                .orElseThrow();
    }

    private static Place only(List<Place> places, String title) {
        List<Place> found = places.stream().filter(p -> p.title().equals(title)).toList();
        assertEquals(1, found.size(), title);
        return found.getFirst();
    }

    private static boolean inWorld(int x, int z) {
        return x >= 0 && x < CollisionMap.WIDTH && z >= 0 && z < CollisionMap.FLOOR_COUNT * CollisionMap.FLOOR_HEIGHT;
    }

    @SuppressWarnings("unchecked")
    private static List<Place> decode(PublicTransports.File file) {
        List<String> text = file.text();
        List<Place> out = new ArrayList<>();
        for (List<Object> p : file.places()) {
            List<Route> routes = new ArrayList<>();
            for (List<Object> r : (List<List<Object>>) p.get(7)) {
                routes.add(new Route(
                        textAt(text, (int) r.get(0)),
                        (int) r.get(1),
                        (int) r.get(2),
                        textAt(text, (int) r.get(3)),
                        textAt(text, (int) r.get(4))));
            }
            out.add(new Place(
                    file.kinds().get((int) p.get(0)),
                    text.get((int) p.get(1)),
                    (int) p.get(2),
                    (int) p.get(3),
                    routes));
        }
        return out;
    }

    private static String textAt(List<String> text, int i) {
        return i < 0 || text.get(i).isEmpty() ? null : text.get(i);
    }
}
