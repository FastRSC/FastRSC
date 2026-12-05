package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class JsonTest {

    @Test
    void keys_iterate_as_a_hash_map_filled_in_document_order() {
        Map<String, Object> o = Json.object("{\"thieving\":1,\"attack\":2,\"hits\":3,\"defense\":4,\"magic\":5}");
        Map<String, Object> expected = new HashMap<>();
        for (String k : List.of("thieving", "attack", "hits", "defense", "magic")) {
            expected.put(k, 0);
        }
        assertEquals(List.copyOf(expected.keySet()), List.copyOf(o.keySet()));
    }

    @Test
    void numbers_strings_and_nesting() {
        Map<String, Object> o = Json.object("{\"tp\":[122,648],\"ack\":\"a1\",\"c\":{\"long\":5000000000},\"reset\":false}");
        assertEquals(List.of(122, 648), o.get("tp"));
        assertEquals("a1", o.get("ack"));
        assertEquals(5_000_000_000L, Json.getObject(o.get("c")).get("long"));
        assertEquals(false, o.get("reset"));
    }

    @Test
    void a_duplicate_key_is_refused() {
        assertThrows(Json.JsonException.class, () -> Json.object("{\"a\":1,\"a\":2}"));
    }
}
