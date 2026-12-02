package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/** The launcher's JSON: what the website and the release send, read and written back. */
class JsonTest {

    @Test
    void reads_and_writes_the_values_the_website_sends() {
        Map<String, Object> o = Json.object("{\"a\": [1, -2, 3.5, true, false, null], \"b\": {\"c\": \"x\\\"y\\u00e9\\n\"}, \"e\": []}");
        assertEquals(List.of(1L, -2L, 3.5, true, false), ((List<?>) o.get("a")).subList(0, 5));
        assertEquals("x\"yé\n", Json.string(Json.map(o, "b"), "c"));
        Map<String, Object> back = new LinkedHashMap<>(o);
        assertEquals(o, Json.object(Json.write(back)), "what is written reads back the same");
    }

    @Test
    void refuses_what_is_not_one_value() {
        for (String bad : List.of("", "{", "{\"a\" 1}", "[1,]", "{} x", "\"\u0001\"", "tru", "{'a': 1}")) {
            assertThrows(IllegalArgumentException.class, () -> Json.parse(bad), bad);
        }
    }
}
