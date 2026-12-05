package fastrsc.web.map.card3d;

import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

/**
 * A crowd to draw cards of, as a file: its floor, the players, NPCs and ground items ({@code z} absolute), the camera
 * (else one fitted to the players), and the cards to draw of it, each an angle of the bake, a size and a zoom (else the
 * camera's, scaled to the card's height):
 *
 * <pre>
 * {"floor": 0, "camera": {"x": 0, "z": 0, "y": 0, "zoom": 0},
 *  "mobs": [{"kind": "PLAYER", "id": 0, "x": 0, "z": 0, "dir": 0, "look": "1,2,…|2,8,14,0", "inCombat": false}, …],
 *  "cards": [{"angle": "y0p45", "w": 480, "h": 252, "zoom": 9.5}, …]}
 * </pre>
 */
public record CardScene(int floor, @Nullable CardCamera camera, List<CardComposer.Mob> mobs, List<Card> cards) {

    public record Card(String angle, int w, int h, double zoom) {}

    public static CardScene read(Path file) throws IOException {
        JsonNode s;
        try (InputStream in = Files.newInputStream(file)) {
            s = JsonMapper.builder().build().readTree(in);
        }
        int floor = s.path("floor").asInt(0);
        JsonNode c = s.path("camera");
        CardCamera camera = c.isObject()
                ? new CardCamera(c.get("x").asDouble(), c.get("z").asDouble(), floor, c.path("y").asDouble(0),
                        c.get("zoom").asDouble())
                : null;
        List<CardComposer.Mob> mobs = new ArrayList<>();
        for (JsonNode m : s.path("mobs")) {
            mobs.add(new CardComposer.Mob(CardComposer.Kind.valueOf(m.get("kind").asString()), m.path("id").asInt(0),
                    m.get("x").asInt(), m.get("z").asInt(), m.path("dir").asInt(-1),
                    m.path("look").isString() ? m.get("look").asString() : null, m.path("inCombat").asBoolean(false)));
        }
        List<Card> cards = new ArrayList<>();
        for (JsonNode k : s.path("cards")) {
            cards.add(new Card(k.get("angle").asString(), k.get("w").asInt(), k.get("h").asInt(), k.path("zoom").asDouble(0)));
        }
        return new CardScene(floor, camera, List.copyOf(mobs), List.copyOf(cards));
    }

    /** The players' tiles, {@code x, z} pairs floor-local. */
    long[] players(int floorHeight) {
        List<Long> out = new ArrayList<>();
        for (CardComposer.Mob m : mobs) {
            if (m.kind() == CardComposer.Kind.PLAYER && m.z() / floorHeight == floor) {
                out.add((long) m.x());
                out.add((long) (m.z() % floorHeight));
            }
        }
        return out.stream().mapToLong(Long::longValue).toArray();
    }

    /** The scene's camera, or one fitted to its players at {@code angles} for a card {@code w} by {@code h}. */
    CardCamera camera(CardBake bake, List<CardAngle> angles, int w, int h) {
        if (camera != null) {
            return camera;
        }
        long[] at = players(bake.floorHeight);
        double sx = 0;
        double sz = 0;
        for (int i = 0; i + 1 < at.length; i += 2) {
            sx += at[i];
            sz += at[i + 1];
        }
        int n = Math.max(1, at.length / 2);
        return CardCamera.ofCrowd(at, floor, sx / n, sz / n, angles, w, h, (x, z) -> {
            try {
                return bake.standAt(floor, x, z);
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
        });
    }
}
