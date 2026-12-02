package openrsc.map.render;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

class WildernessBlankTest {

    @Test
    void theFeaturesReachingInAreLeftOut() {
        JsonNode fc = JsonMapper.builder().build().readTree("""
            {"type": "FeatureCollection", "floor": 0, "features": [
              {"geometry": {"type": "Point", "coordinates": [200.5, 300.5]}, "properties": {"kind": "npcSpawn"}},
              {"geometry": {"type": "Point", "coordinates": [200.5, 500.5]}, "properties": {"kind": "npcSpawn"}},
              {"geometry": {"type": "LineString", "coordinates": [[100, 432], [101, 432]]},
               "properties": {"kind": "door"}},
              {"geometry": {"type": "Polygon", "coordinates": [[[330, 420], [340, 420], [340, 440], [330, 420]]]},
               "properties": {"kind": "npcSpawn"}}]}
            """);
        JsonNode out = WildernessBlank.features(fc);
        assertEquals(2, out.path("features").size(), "the spawn inside and the box across its edge left out");
        assertEquals(
                200.5,
                out.path("features")
                        .get(0)
                        .path("geometry")
                        .path("coordinates")
                        .get(0)
                        .asDouble());
        assertEquals(4, fc.path("features").size(), "the collection given is left as it was");
    }
}
