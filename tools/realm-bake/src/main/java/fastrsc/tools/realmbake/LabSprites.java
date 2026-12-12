package fastrsc.tools.realmbake;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Set;
import java.util.TreeSet;
import openrsc.maprender.bake.SpriteSet;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;

/**
 * The bot lab's sprite sheet, {@code lab}: what the lab draws of the game's art, from the lab's
 * {@code lab-sprites.json} ({@code items}, {@code npcs}, {@code objects} and {@code anims}, each a list of ids), baked
 * with the realm into its bake's {@code lab/api/world3d}.
 */
final class LabSprites {

    static final String NAME = "lab";

    private static final Set<String> KINDS = Set.of("items", "npcs", "objects", "anims");

    private LabSprites() {}

    /**
     * The sheet {@code file} lists.
     *
     * @throws IllegalArgumentException when the file lists another kind, or a kind or an id is missing or malformed
     */
    static SpriteSet read(Path file) throws IOException {
        JsonNode root = new ObjectMapper().readTree(Files.readAllBytes(file));
        for (String kind : root.propertyNames()) {
            if (!KINDS.contains(kind)) {
                throw new IllegalArgumentException(file + ": unknown kind " + kind);
            }
        }
        return new SpriteSet(
                NAME,
                ids(file, root, "items"),
                ids(file, root, "npcs"),
                ids(file, root, "objects"),
                ids(file, root, "anims"));
    }

    private static Set<Integer> ids(Path file, JsonNode root, String kind) {
        JsonNode list = root.path(kind);
        if (!list.isArray()) {
            throw new IllegalArgumentException(file + ": no list of " + kind);
        }
        Set<Integer> ids = new TreeSet<>();
        for (JsonNode id : list) {
            if (!id.isInt() || id.asInt() < 0) {
                throw new IllegalArgumentException(file + ": " + kind + " has " + id + ", not an id");
            }
            ids.add(id.asInt());
        }
        return Set.copyOf(ids);
    }
}
