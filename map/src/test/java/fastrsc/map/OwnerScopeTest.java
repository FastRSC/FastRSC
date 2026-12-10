package fastrsc.map;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.live.WorldWire;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A viewer owning characters through the hub: the public map's frames whole, the lines that reached its characters in
 * frames of their own, its characters in the world as the event {@code own}, and what its own characters hold; another
 * viewer, owning none of them, the public map alone.
 */
class OwnerScopeTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String COLUMNS = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";

    private final FeedWorld world = new FeedWorld(1);
    private final MapHub hub = new MapHub(List.of(world), ViewScope.PUBLIC, MAPPER);
    private final List<Set<Long>> asked = new CopyOnWriteArrayList<>();
    private long tick = 100;

    private void publish(String body) {
        tick++;
        hub.publish(
                world, world.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":" + tick + "," + body + "}}"), 1_000));
    }

    private static String player(int key, int x, int z, String name, int flags) {
        return "[" + key + ",0," + x + "," + z + ",\"" + name + "\",2,null,10,10,3,\"" + LOOK
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + ",10]";
    }

    /** A feed's chat line: {@code to} its recipient's name, {@code heard} the keys of the players it was sent to. */
    private static String line(String kind, String from, int index, String to, String text, String heard) {
        return "{\"k\":\"" + kind + "\",\"f\":\"" + from + "\",\"i\":" + index + ",\"t\":\"" + to + "\",\"m\":\""
                + text + "\",\"h\":[" + heard + "]}";
    }

    /** Owner in Lumbridge, Wildling in the wilderness at 218,380, Townie beside Owner, Shy opted out of the public map. */
    private void start() {
        world.askWith(asked::add);
        hub.publish(
                world,
                world.apply(
                        MAPPER.readTree("{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\","
                                + "\"interval\":1,\"columns\":" + COLUMNS + "}}"),
                        1_000));
        publish("\"full\":true,\"players\":{\"u\":["
                + String.join(
                        ",",
                        player(0, 130, 652, "Owner", 0),
                        player(1, 133, 652, "Townie", 0),
                        player(2, 218, 380, "Wildling", 1),
                        player(6, 220, 380, "Shy", 1 | 2))
                + "]}");
    }

    /** Everything a viewer was sent within {@code ms} of the last, as {@code {"e", "d"}}. */
    private static List<JsonNode> drain(FrameViewer v, long ms) throws InterruptedException {
        List<JsonNode> out = new ArrayList<>();
        for (String f; (f = v.sent.poll(ms, TimeUnit.MILLISECONDS)) != null; ) {
            out.add(MAPPER.readTree(f));
        }
        return out;
    }

    private static List<JsonNode> events(List<JsonNode> sent, String event) {
        return sent.stream().filter(n -> n.get("e").asString().equals(event)).map(n -> n.get("d")).toList();
    }

    @Test
    void anOwnerSharesThePublicFramesAndIsSentItsCharactersAndTheirLines() throws Exception {
        start();
        FrameViewer anon = new FrameViewer();
        hub.joinAnonymous(anon, MapHub.FIRST);
        FrameViewer own = new FrameViewer();
        hub.joinOwner(own, Set.of("Owner", "wildling"), MapHub.FIRST);
        FrameViewer other = new FrameViewer();
        hub.joinOwner(other, Set.of("Someone"), MapHub.FIRST);
        List<JsonNode> seeded = drain(own, 300);
        assertEquals(
                List.of(MAPPER.readTree("{\"world\":1,\"characters\":[{\"name\":\"Owner\",\"x\":130,\"z\":652},"
                        + "{\"name\":\"Wildling\",\"x\":218,\"z\":380}]}")),
                events(seeded, "own"),
                "its characters in the world, the one in the wilderness too");
        assertEquals(
                List.of(MAPPER.readTree("{\"world\":1,\"characters\":[]}")),
                events(drain(other, 300), "own"),
                "none of its characters is in the world");
        drain(anon, 300);
        anon.binary.clear();
        own.binary.clear();
        other.binary.clear();

        publish("\"players\":{\"p\":[[1,2,134]]},\"chat\":["
                + line("private", "Townie", 1, "Wildling", "psst", "2") + ","
                + line("private", "Townie", 1, "Shy", "hi", "6") + "]");
        byte[] open = anon.binary.take();
        assertArrayEquals(open, own.binary.take(), "the public frame, whole");
        assertArrayEquals(open, other.binary.take());
        List<JsonNode> ownSent = drain(own, 300);
        assertEquals(
                List.of("psst"),
                texts(events(ownSent, "chat")),
                "the line that reached Wildling, in a frame of its own");
        assertNotNull(own.binary.poll(), "the line's frame");
        assertNull(own.binary.poll(), "no other frame");
        assertTrue(events(drain(other, 300), "chat").isEmpty(), "another viewer hears none of them");
        assertTrue(events(ownSent, "own").isEmpty(), "Townie's step moves none of its characters");

        publish("\"players\":{\"p\":[[0,2,131]]}");
        assertTrue(events(drain(own, 300), "own").isEmpty(), "a step within its cell");
        publish("\"players\":{\"p\":[[0,2,136]]}");
        assertEquals(
                List.of(MAPPER.readTree("{\"world\":1,\"characters\":[{\"name\":\"Owner\",\"x\":136,\"z\":652},"
                        + "{\"name\":\"Wildling\",\"x\":218,\"z\":380}]}")),
                events(drain(own, 300), "own"),
                "into another cell");
        publish("\"players\":{\"r\":[2]}");
        assertEquals(
                List.of(MAPPER.readTree("{\"world\":1,\"characters\":[{\"name\":\"Owner\",\"x\":136,\"z\":652}]}")),
                events(drain(own, 300), "own"),
                "Wildling logged out");
    }

    @Test
    void anOwnerIsSentWhatItsOwnCharactersHoldAndNobodyElses() throws Exception {
        start();
        FrameViewer ownSink = new FrameViewer();
        MapHub.Watcher own = hub.joinOwner(ownSink, Set.of("Owner", "Wildling"), MapHub.FIRST);
        FrameViewer otherSink = new FrameViewer();
        MapHub.Watcher other = hub.joinOwner(otherSink, Set.of("Someone"), MapHub.FIRST);
        drain(ownSink, 300);
        drain(otherSink, 300);
        asked.clear();

        hub.inspectNamed(other, "Owner");
        assertEquals(
                List.of(MAPPER.readTree("{\"world\":1,\"key\":-1,\"name\":\"Owner\",\"none\":true}")),
                events(drain(otherSink, 300), "details"),
                "another's character: none will come");
        assertTrue(asked.isEmpty() || asked.getLast().isEmpty(), "nobody's asked for: " + asked);
        hub.inspectNamed(own, "wildling");
        assertEquals(Set.of(2L), asked.getLast(), "the feed's key of the owner's own character, out of the public's sight");
        hub.publish(
                world,
                world.apply(
                        new WorldWire.Details(
                                tick,
                                List.of(
                                        new WorldWire.PlayerDetails(
                                                2, "Wildling", List.of(new WorldWire.Held(10, 5, 0)), List.of()),
                                        new WorldWire.PlayerDetails(
                                                0, "Owner", List.of(new WorldWire.Held(10, 9, 0)), List.of()))),
                        1_000));
        assertEquals(
                List.of(MAPPER.readTree(
                        "{\"world\":1,\"key\":-1,\"name\":\"wildling\",\"inv\":[[10,5,0]],\"bank\":[]}")),
                events(drain(ownSink, 300), "details"),
                "by the name it asked with");
        assertTrue(events(drain(otherSink, 300), "details").isEmpty(), "another viewer is never sent them");

        hub.inspectNamed(own, "Owner");
        assertEquals(Set.of(0L), asked.getLast());
        hub.leave(own);
        assertEquals(Set.of(), asked.getLast(), "its leaving asks for nobody");
    }

    /** The lines' texts of {@code chat} events, in order. */
    private static List<String> texts(List<JsonNode> chat) {
        List<String> out = new ArrayList<>();
        for (JsonNode d : chat) {
            for (JsonNode l : d.get("lines")) {
                out.add(l.get("text").asString());
            }
        }
        return out;
    }
}
