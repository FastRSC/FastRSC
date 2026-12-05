package openrsc.map.render;

import openrsc.gamedata.geometry.HiddenArea;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * The {@link HiddenArea#DRAWN} rectangle as the public 2D map leaves it out: of a floor's {@link MapGeoJsonExporter}
 * features, those reaching in, so nothing that moves in it is drawn. The page draws the rectangle itself, over the
 * terrain.
 */
public final class WildernessBlank {

    private static final int X0 = HiddenArea.DRAWN.x0();
    private static final int X1 = HiddenArea.DRAWN.x1();
    private static final int Z0 = HiddenArea.DRAWN.z0();
    private static final int Z1 = HiddenArea.DRAWN.z1();

    private WildernessBlank() {}

    /**
     * A floor's {@code FeatureCollection} without the features that reach into the blank: each with a point within its
     * tiles' bounds (a tile spans {@code [x, x + 1]} by {@code [z, z + 1]}).
     */
    public static JsonNode features(JsonNode fc) {
        ObjectNode out = ((ObjectNode) fc).deepCopy();
        ArrayNode kept = out.arrayNode();
        for (JsonNode f : fc.path("features")) {
            if (!reaches(f.path("geometry").path("coordinates"))) {
                kept.add(f);
            }
        }
        out.set("features", kept);
        return out;
    }

    private static boolean reaches(JsonNode coords) {
        if (coords.isArray() && coords.size() >= 2 && coords.get(0).isNumber()) {
            double x = coords.get(0).asDouble();
            double z = coords.get(1).asDouble();
            return x >= X0 && x <= X1 + 1 && z >= Z0 && z <= Z1 + 1;
        }
        for (JsonNode c : coords) {
            if (reaches(c)) {
                return true;
            }
        }
        return false;
    }
}
