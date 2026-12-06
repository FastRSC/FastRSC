package fastrsc.web.map.card3d;

import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import openrsc.bot.render.Overhead;
import openrsc.maprender.bake.RealmScene;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

/**
 * A crowd to draw cards of, as a file: its floor, the players, NPCs and ground items ({@code z} absolute), the places
 * whose scenery or boundary is not the locs' ({@link RealmScene.Change}: {@code id} -1 for the locs' one gone), the camera
 * (else one fitted to the players; its {@code y} else the ground's under it), the client's frame counter, and the cards
 * to draw of it, each a {@link CardAngle}, a size and a zoom (else the camera's). A player or NPC may stand between
 * tiles ({@code at}, world units, else its tile's centre), in the walk-cycle frame of its step frame ({@code step}),
 * with a line over its head ({@code msg}), an action bubble's item ({@code bubble}), a hits bar's green steps of 30
 * ({@code bar}), a hit splat's damage ({@code hit}) and a player's skull ({@code skull}); the projectiles in flight
 * ({@link CardRender.Shot}: from and to in world units, the caster's NPC id or 0, the sprite and the frames left) and
 * the teleport bubbles ({@link CardRender.Bubble}: the tile, the kind and the frames shown):
 *
 * <pre>
 * {"floor": 0, "camera": {"x": 0, "z": 0, "y": 0, "zoom": 0}, "frame": 0,
 *  "mobs": [{"kind": "PLAYER", "id": 0, "x": 0, "z": 0, "dir": 0, "look": "1,2,…|2,8,14,0",
 *            "at": [0, 0], "step": 0, "msg": "Hello", "bubble": 0, "bar": 30, "hit": 0, "skull": 1}, …],
 *  "projectiles": [{"from": [0, 0], "to": [0, 0], "npc": 0, "sprite": 2, "range": 20}, …],
 *  "bubbles": [{"x": 0, "z": 0, "kind": 0, "time": 10}, …],
 *  "scenery": [{"boundary": true, "id": 2, "x": 0, "z": 0, "dir": 0}, …],
 *  "cards": [{"angle": "y0p45", "w": 480, "h": 252, "zoom": 9.5}, …]}
 * </pre>
 */
public record CardScene(
        int floor,
        @Nullable Camera camera,
        List<CardRender.Mob> mobs,
        List<RealmScene.Change> scenery,
        List<Card> cards,
        int frameCounter,
        List<CardRender.Shot> shots,
        List<CardRender.Bubble> bubbles) {

    /** A crowd with no projectile and no teleport bubble. */
    public CardScene(
            int floor,
            @Nullable Camera camera,
            List<CardRender.Mob> mobs,
            List<RealmScene.Change> scenery,
            List<Card> cards,
            int frameCounter) {
        this(floor, camera, mobs, scenery, cards, frameCounter, List.of(), List.of());
    }

    /** These cards of the crowd. */
    public CardScene withCards(List<Card> some) {
        return new CardScene(floor, camera, mobs, scenery, some, frameCounter, shots, bubbles);
    }

    /** The file's camera: {@code y} null for the ground's under it. */
    public record Camera(double x, double z, @Nullable Double y, double zoom) {}

    public record Card(String angle, int w, int h, double zoom) {}

    public static CardScene read(Path file) throws IOException {
        JsonNode s;
        try (InputStream in = Files.newInputStream(file)) {
            s = JsonMapper.builder().build().readTree(in);
        }
        int floor = s.path("floor").asInt(0);
        JsonNode c = s.path("camera");
        Camera camera = c.isObject()
                ? new Camera(c.get("x").asDouble(), c.get("z").asDouble(),
                        c.path("y").isNumber() ? c.get("y").asDouble() : null, c.get("zoom").asDouble())
                : null;
        List<CardRender.Mob> mobs = new ArrayList<>();
        for (JsonNode m : s.path("mobs")) {
            int x = m.get("x").asInt();
            int z = m.get("z").asInt();
            JsonNode at = m.path("at");
            Overhead over = new Overhead(m.path("msg").isString() ? m.get("msg").asString() : null,
                    m.path("bubble").asInt(-1), m.path("bar").asInt(-1), m.path("hit").asInt(-1), m.path("skull").asInt(0));
            mobs.add(new CardRender.Mob(CardRender.Kind.valueOf(m.get("kind").asString()), m.path("id").asInt(0), x, z,
                    m.path("dir").asInt(-1), m.path("look").isString() ? m.get("look").asString() : null,
                    at.isArray() ? at.get(0).asInt() : x * CardRender.TILE + CardRender.TILE / 2,
                    at.isArray() ? at.get(1).asInt() : z * CardRender.TILE + CardRender.TILE / 2,
                    m.path("step").asInt(0), over));
        }
        List<RealmScene.Change> scenery = new ArrayList<>();
        for (JsonNode o : s.path("scenery")) {
            scenery.add(new RealmScene.Change(o.path("boundary").asBoolean(false), o.get("id").asInt(), o.get("x").asInt(),
                    o.get("z").asInt(), o.path("dir").asInt(0)));
        }
        List<CardRender.Shot> shots = new ArrayList<>();
        for (JsonNode p : s.path("projectiles")) {
            shots.add(new CardRender.Shot(p.get("from").get(0).asInt(), p.get("from").get(1).asInt(),
                    p.get("to").get(0).asInt(), p.get("to").get(1).asInt(), p.path("npc").asInt(0), p.get("sprite").asInt(),
                    p.get("range").asInt()));
        }
        List<CardRender.Bubble> bubbles = new ArrayList<>();
        for (JsonNode b : s.path("bubbles")) {
            bubbles.add(new CardRender.Bubble(b.get("x").asInt(), b.get("z").asInt(), b.path("kind").asInt(0),
                    b.get("time").asInt()));
        }
        List<Card> cards = new ArrayList<>();
        for (JsonNode k : s.path("cards")) {
            cards.add(new Card(k.get("angle").asString(), k.get("w").asInt(), k.get("h").asInt(), k.path("zoom").asDouble(0)));
        }
        return new CardScene(floor, camera, List.copyOf(mobs), List.copyOf(scenery), List.copyOf(cards),
                s.path("frame").asInt(0), List.copyOf(shots), List.copyOf(bubbles));
    }

    /** The players' tiles, {@code x, z} pairs floor-local. */
    long[] players() {
        List<Long> out = new ArrayList<>();
        for (CardRender.Mob m : mobs) {
            if (m.kind() == CardRender.Kind.PLAYER && m.z() / CardCamera.FLOOR_HEIGHT == floor) {
                out.add((long) m.x());
                out.add((long) (m.z() % CardCamera.FLOOR_HEIGHT));
            }
        }
        return out.stream().mapToLong(Long::longValue).toArray();
    }

    /**
     * The scene's camera, its zoom {@code zoom} where that is above 0, standing where {@code render} has the ground; or
     * one fitted to its players at {@code angles} for {@code render}'s cards.
     */
    public CardCamera camera(CardRender render, List<CardAngle> angles, double zoom) {
        CardCamera.StandHeight stand = (x, z) -> render.standAt(floor, x, z);
        if (camera != null) {
            double y = camera.y() != null
                    ? camera.y()
                    : stand.at((int) Math.floor(camera.x()), (int) Math.floor(camera.z()));
            return new CardCamera(camera.x(), camera.z(), floor, y, zoom > 0 ? zoom : camera.zoom());
        }
        long[] at = players();
        double sx = 0;
        double sz = 0;
        for (int i = 0; i + 1 < at.length; i += 2) {
            sx += at[i];
            sz += at[i + 1];
        }
        int n = Math.max(1, at.length / 2);
        CardCamera fitted =
                CardCamera.ofCrowd(at, floor, sx / n, sz / n, angles, render.width(), render.height(), stand);
        return zoom > 0 ? new CardCamera(fitted.x(), fitted.z(), floor, fitted.y(), zoom) : fitted;
    }
}
