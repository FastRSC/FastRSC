package fastrsc.world.defs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.stream.Stream;
import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.jupiter.api.Test;

/** {@link JsonText} reads what {@code new JSONObject(text)} reads: the same classes, values and key order throughout. */
class JsonTextTest {

    /** Where {@code a} and {@code b} first differ, under {@code path}; null where they are the same. */
    private static String difference(String path, Object a, Object b) {
        if (a == null || b == null || a.getClass() != b.getClass()) {
            return path + ": " + (a == null ? "null" : a.getClass().getSimpleName()) + " and "
                    + (b == null ? "null" : b.getClass().getSimpleName());
        }
        if (a instanceof JSONObject x) {
            JSONObject y = (JSONObject) b;
            String[] kx = JSONObject.getNames(x);
            String[] ky = JSONObject.getNames(y);
            if (!Arrays.equals(kx, ky)) {
                return path + ": keys " + Arrays.toString(kx) + " and " + Arrays.toString(ky);
            }
            for (String k : kx == null ? new String[0] : kx) {
                String d = difference(path + "." + k, x.get(k), y.get(k));
                if (d != null) {
                    return d;
                }
            }
            return null;
        }
        if (a instanceof JSONArray x) {
            JSONArray y = (JSONArray) b;
            if (x.length() != y.length()) {
                return path + ": " + x.length() + " and " + y.length() + " elements";
            }
            for (int i = 0; i < x.length(); i++) {
                String d = difference(path + "[" + i + "]", x.get(i), y.get(i));
                if (d != null) {
                    return d;
                }
            }
            return null;
        }
        return a.equals(b) ? null : path + ": " + a + " and " + b;
    }

    private static void same(String name, String text) {
        assertEquals(null, difference(name, new JSONObject(text), JsonText.object(text)));
    }

    @Test
    void every_json_file_of_upstreams_server_reads_the_same() throws Exception {
        Path conf = TestInputs.dir("world.upstreamServer", "conf/server");
        List<Path> files;
        try (Stream<Path> all = Files.walk(conf)) {
            files = all.filter(p -> p.toString().endsWith(".json")).sorted().toList();
        }
        assertTrue(files.size() > 20, "upstream's JSON files: " + files.size());
        for (Path f : files) {
            String text = new String(Files.readAllBytes(f));
            if (text.strip().startsWith("{")) {
                same(conf.relativize(f).toString(), text);
            }
        }
    }

    @Test
    void plain_and_lenient_text_read_the_same() {
        same("numbers", "{\"a\": 1, \"b\": -2, \"c\": 3000000000, \"d\": 1.5, \"e\": 1e3, \"f\": -0, \"g\": 0.0, \"h\": 007}");
        same("words", "{\"t\": true, \"f\": FALSE, \"n\": null, \"s\": \"x\\\"y\\\\z\\/\\u00e9\\n\\t\"}");
        same("nesting", "{\"a\": [1, [2, {\"b\": []}], {}], \"c\": {\"d\": [ ]},}");
        same("trailing commas", "{\"a\": [1, 2,], \"b\": 3,}");
        same("text after", "{\"a\": 1} trailing");
        same("lenient", "{a: b, 'c': 'd', \"e\" : [1,,2], \"f\"; \"g\"}".replace("\"f\"; \"g\"", "\"f\": 1; \"g\": 2"));
        same("unquoted strings", "{\"a\": hello world, \"b\": 1e999, \"c\": -}");
        same("signed escape", "{\"a\": \"\\u-001\"}");
    }
}
