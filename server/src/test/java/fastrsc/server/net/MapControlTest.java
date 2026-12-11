package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.MapToken;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Inbound;
import java.net.URI;
import java.net.http.HttpClient;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A map link's CONTROL, COMMAND and CONTROLLED frames (docs/2026-11-24-world-map.md §7.8) on a JVM endpoint, over a real
 * socket: a name the token's {@code ctl} does not hold is refused as a wrong password, and a link without the right never
 * controls; a world the JVM has not, a second CONTROL of an id and a seventeenth id are protocol errors; a COMMAND for an
 * id not granted reaches nothing, and COMMANDs are not held to the link's bucket of control frames. The commands' framing
 * and the ops a session's own family sends. A deliberate deviation (design §2, D-map-control).
 */
class MapControlTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final byte[] KEY = "k".repeat(32).getBytes(StandardCharsets.US_ASCII);

    private MapEndpoint endpoint;
    private final List<TestMapLink> open = new ArrayList<>();
    private final HttpClient http = HttpClient.newHttpClient();

    @BeforeEach
    void up() throws Exception {
        endpoint = new MapEndpoint("radium", "radium-1", id -> id == 7 ? KEY : null, line -> {});
    }

    @AfterEach
    void down() {
        open.forEach(TestMapLink::close);
        endpoint.close();
    }

    private static long now() {
        return System.currentTimeMillis() / 1000;
    }

    private static String token(List<String> control) {
        return MapToken.sign(new MapToken("radium", MapToken.Audience.OWNER, "wren", List.of("Alpha", "Bravo"), -1, false, false,
                false, List.of(), control, "s-one", System.currentTimeMillis(), now() + 60), 7, KEY, MAPPER);
    }

    private TestMapLink page(String token) throws Exception {
        TestMapLink p = new TestMapLink(http, URI.create("ws://127.0.0.1:" + endpoint.port() + "/ws/radium-1"));
        open.add(p);
        p.hello(token);
        assertEquals(BotWire.WELCOME, p.next().type());
        return p;
    }

    @Test
    void a_name_the_token_does_not_hold_is_refused_and_a_link_without_the_right_never_controls() throws Exception {
        TestMapLink p = page(token(List.of("Alpha")));
        p.controlOf(1, 0, "Charlie");
        assertEquals(new TestMapLink.Controlled(1, MapControl.REFUSED, MapControl.INVALID_CREDENTIALS), p.controlled(),
                "a name ctl does not hold, refused as a wrong password");
        p.controlOf(1, 0, "Bravo");
        assertEquals(new TestMapLink.Controlled(1, MapControl.REFUSED, MapControl.INVALID_CREDENTIALS), p.controlled(),
                "a character the token shows but does not let the link play; the id free again after a refusal");

        TestMapLink observer = page(MapToken.sign(new MapToken("radium", MapToken.Audience.PUBLIC, null, List.of(), -1, false, false,
                false, List.of(), null, 0, now() + 60), 7, KEY, MAPPER));
        observer.controlOf(0, 0, "Alpha");
        assertEquals(new TestMapLink.Controlled(0, MapControl.REFUSED, MapControl.INVALID_CREDENTIALS), observer.controlled(),
                "a public token controls nothing");
        observer.command(0, CustomPackets.of().walk(120, 650).bytes());
        observer.controlOf(1, 0, "Alpha");
        assertEquals(new TestMapLink.Controlled(1, MapControl.REFUSED, MapControl.INVALID_CREDENTIALS), observer.controlled(),
                "its COMMAND reached nothing, and the link stays an observer");
    }

    @Test
    void a_command_for_an_id_not_granted_reaches_nothing_and_commands_are_not_control_frames() throws Exception {
        TestMapLink p = page(token(List.of("Alpha")));
        // Alpha's session is being started (the endpoint's world answers no login): its control not yet granted.
        p.controlOf(0, 0, "Alpha");
        for (int i = 0; i < 100; i++) {
            p.command(0, CustomPackets.of().heartbeat().bytes());
            p.command(9, CustomPackets.of().heartbeat().bytes());
        }
        p.controlOf(1, 0, "Nobody");
        assertEquals(new TestMapLink.Controlled(1, MapControl.REFUSED, MapControl.INVALID_CREDENTIALS), p.controlled(),
                "a hundred COMMANDs past the bucket of 32, and the link answers on: nothing of them came back");
    }

    @Test
    void an_unknown_world_a_held_id_and_a_seventeenth_id_are_protocol_errors() throws Exception {
        TestMapLink world = page(token(List.of("Alpha")));
        world.controlOf(0, 5, "Alpha");
        assertEquals(BotWire.PROTOCOL_ERROR, world.error(), "a world the JVM has not");

        TestMapLink twice = page(token(List.of("Alpha")));
        twice.controlOf(0, 0, "Alpha");
        twice.controlOf(0, 0, "Alpha");
        assertEquals(BotWire.PROTOCOL_ERROR, twice.error(), "an id the link holds");

        List<String> names = new ArrayList<>();
        for (int i = 0; i < 17; i++) {
            names.add("Name" + i);
        }
        TestMapLink many = page(token(names));
        for (int i = 0; i < 16; i++) {
            many.controlOf(i, 0, names.get(i));
        }
        many.controlOf(16, 0, names.get(16));
        assertEquals(BotWire.PROTOCOL_ERROR, many.error(), "at most 16 ids a link");
    }

    @Test
    void commands_are_whole_custom_packets() {
        byte[] two = CustomPackets.of().walk(120, 650).heartbeat().bytes();
        List<Frame> frames = MapControl.frames(two);
        assertEquals(2, frames.size());
        assertEquals(CustomPackets.WALK, frames.get(0).opcode());
        assertEquals(4, frames.get(0).payload().length);
        assertTrue(frames.get(0).map() && frames.get(0).joined(), "a map control's, read as a joined player's");
        assertEquals(CustomPackets.HEARTBEAT, frames.get(1).opcode());
        assertNull(MapControl.frames(java.util.Arrays.copyOf(two, two.length - 1)), "a packet cut short");
        assertNull(MapControl.frames(new byte[] {0, 0, 67}), "a length of nothing");
        assertNull(MapControl.frames(new byte[0]), "no packet");
    }

    @Test
    void a_command_is_handled_only_where_the_sessions_own_family_sends_its_op() {
        assertTrue(Codecs.sends(ClientProfile.Family.CUSTOM, Inbound.Op.WALK_TO_POINT));
        assertTrue(Codecs.sends(ClientProfile.Family.R235, Inbound.Op.WALK_TO_POINT));
        assertTrue(Codecs.sends(ClientProfile.Family.R69, Inbound.Op.WALK_TO_POINT));
        assertTrue(Codecs.sends(ClientProfile.Family.CUSTOM, Inbound.Op.BANK_SAVE_PRESET));
        assertFalse(Codecs.sends(ClientProfile.Family.R203, Inbound.Op.BANK_SAVE_PRESET), "a custom op no authentic client sends");
        assertFalse(Codecs.sends(ClientProfile.Family.R69, Inbound.Op.INTERFACE_OPTIONS));
    }
}
