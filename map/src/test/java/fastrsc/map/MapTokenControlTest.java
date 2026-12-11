package fastrsc.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.util.List;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A map token's {@code ctl} (docs/2026-11-24-world-map.md §7.8): the characters its link may play, signed with the rest
 * and read back, matched as the game folds a name, and only on a token of a session.
 * A deliberate deviation (design §2, D-map-control).
 */
class MapTokenControlTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final byte[] KEY = "a key of thirty-two bytes at most".getBytes(StandardCharsets.UTF_8);

    private static MapToken owner(List<String> control, @Nullable String session) {
        long now = System.currentTimeMillis();
        return new MapToken("radium", MapToken.Audience.OWNER, "wren", List.of("Alpha", "Bravo_Two"), -1, false, false, false,
                List.of(), control, session, now, now / 1000 + 60);
    }

    private static MapToken read(String signed) {
        return MapToken.verify(signed, "radium", System.currentTimeMillis() / 1000, id -> KEY, MAPPER);
    }

    @Test
    void ctl_is_signed_and_read_back() {
        MapToken t = read(MapToken.sign(owner(List.of("Alpha", "Bravo_Two"), "s1"), 1, KEY, MAPPER));
        assertEquals(List.of("Alpha", "Bravo_Two"), t.control());
        assertTrue(t.mayControl("alpha"), "a name as the game folds it");
        assertTrue(t.mayControl("Bravo Two"), "an underscore folds to a space");
        assertFalse(t.mayControl("Charlie"), "a name ctl does not hold");
    }

    @Test
    void a_token_without_ctl_controls_nothing() {
        String signed = MapToken.sign(owner(List.of(), "s1"), 1, KEY, MAPPER);
        assertFalse(new String(java.util.Base64.getUrlDecoder().decode(signed.split("\\.")[2]), StandardCharsets.UTF_8).contains("ctl"));
        MapToken t = read(signed);
        assertEquals(List.of(), t.control());
        assertFalse(t.mayControl("Alpha"), "its characters seen, none played");
    }

    @Test
    void ctl_needs_a_session() {
        assertThrows(MapToken.Refused.class, () -> read(MapToken.sign(owner(List.of("Alpha"), null), 1, KEY, MAPPER)));
    }
}
