package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import fastrsc.web.map.RealmCard3d;
import fastrsc.web.map.card3d.CardAngle;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.net.URI;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Objects;
import java.util.SequencedMap;
import javax.imageio.ImageIO;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The realms' 3D cards over a served website ({@link RealmCard3d}): a realm whose data root, conf and client cache are
 * set (the test data root's Coleslaw realm, the client's own cache) has a frame of now in its shot, each frame of now's
 * neighbours drawn once for every caller and kept for good, any other refused, and its link preview the frame of now; a
 * realm without them has no card and no preview.
 */
class RealmCard3dTest {

    @TempDir
    Path dir;

    private @Nullable WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    @Test
    void everyRealmsFramesBeginTogether() {
        assertEquals(0, RealmCard3d.frame(0));
        assertEquals(0, RealmCard3d.frame(RealmCard3d.FRAME_MS - 1));
        assertEquals(1, RealmCard3d.frame(RealmCard3d.FRAME_MS));
        assertEquals(-1, RealmCard3d.frame(-1));
    }

    @Test
    void aRealmWithItsInputsServesItsFramesAndItsPreview() throws Exception {
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("kimchi", List.of(1001));
        realms.put("radium", List.of(1));
        f = new WebFixture(dir, realms,
                "map.realm.kimchi.data_root = " + TestInputs.dataRoot(),
                "map.realm.kimchi.conf = rsccoleslaw.conf",
                "map.realm.kimchi.client_cache = "
                        + Objects.requireNonNull(System.getProperty("fastrsc.web.clientCache"), "fastrsc.web.clientCache"));
        f.start();

        JsonNode shots = WebFixture.MAPPER.readTree(f.get("/api/realms/players").body());
        assertTrue(shots.path("radium").path("frame").isNull(), "radium has no inputs: " + shots);
        long frame = shots.path("kimchi").path("frame").asLong(-1);
        assertTrue(frame > 0, "kimchi's frame of now: " + shots);
        assertTrue(shots.path("radium").path("view").isNull(), "no frame, no view: " + shots);
        // No world is live: the view is of the realm's first world, the frame's angle, a tile of the map at the card's zoom.
        JsonNode view = shots.path("kimchi").path("view");
        assertEquals(1001, view.path("world").asInt(), "the realm's first world: " + view);
        CardAngle angle = CardAngle.ALL.get(Math.floorMod(frame, CardAngle.ALL.size()));
        assertEquals(angle.yaw(), view.path("yaw").asDouble(), "the frame's yaw: " + view);
        assertEquals(angle.pitch(), view.path("pitch").asDouble(), "the frame's pitch: " + view);
        double x = view.path("x").asDouble(-1);
        double z = view.path("z").asDouble(-1);
        int floor = view.path("floor").asInt(-1);
        assertTrue(x >= 0 && x < 1008 && z >= 0 && z < 944 && floor >= 0 && floor <= 3, "a tile of the map: " + view);
        double zoom = view.path("zoom").asDouble();
        assertTrue(zoom >= Math.floor(RealmCard3d.HEIGHT / 40.0) && zoom <= Math.ceil(RealmCard3d.HEIGHT / 14.0),
                "the card's tiles top to bottom: " + view);
        assertEquals(x * 10, Math.rint(x * 10), 1e-9, "to a tenth: " + view);

        HttpResponse<byte[]> first = bytes("/api/realms/kimchi/card3d/" + frame + ".jpg");
        assertEquals(200, first.statusCode());
        assertEquals("image/jpeg", first.headers().firstValue("Content-Type").orElse(""));
        String keep = first.headers().firstValue("Cache-Control").orElse("");
        assertTrue(keep.contains("max-age=31536000") && keep.contains("public") && keep.contains("immutable"), keep);
        BufferedImage img = ImageIO.read(new ByteArrayInputStream(first.body()));
        assertEquals(RealmCard3d.WIDTH + "x" + RealmCard3d.HEIGHT, img.getWidth() + "x" + img.getHeight());
        assertArrayEquals(first.body(), bytes("/api/realms/kimchi/card3d/" + frame + ".jpg").body(), "drawn once");

        assertEquals(404, bytes("/api/realms/kimchi/card3d/" + (frame + 5) + ".jpg").statusCode());
        assertEquals(404, bytes("/api/realms/kimchi/card3d/" + (frame - 5) + ".jpg").statusCode());
        assertEquals(404, bytes("/api/realms/radium/card3d/" + frame + ".jpg").statusCode());

        HttpResponse<byte[]> preview = bytes("/api/realms/kimchi/card.jpg?v=" + frame);
        assertEquals(200, preview.statusCode());
        assertArrayEquals(first.body(), preview.body(), "a preview's v its frame");
        String kept = preview.headers().firstValue("Cache-Control").orElse("");
        assertTrue(kept.contains("max-age=31536000") && kept.contains("immutable"), kept);
        for (String other : List.of("", "?v=" + (frame - 50))) {
            HttpResponse<byte[]> card = bytes("/api/realms/kimchi/card.jpg" + other);
            assertEquals(200, card.statusCode(), other);
            assertEquals("image/jpeg", card.headers().firstValue("Content-Type").orElse(""));
            String brief = card.headers().firstValue("Cache-Control").orElse("");
            assertTrue(brief.contains("max-age=5") && !brief.contains("immutable"), other + ": " + brief);
        }
        assertEquals(404, bytes("/api/realms/radium/card.jpg").statusCode(), "radium has no card");
        assertEquals(404, bytes("/api/realms/nowhere/card.jpg").statusCode(), "nor a key of no realm's");

        // No world is up, so the busiest realm is the first, kimchi: every page's preview is its card.
        long at = RealmCard3d.frame(System.currentTimeMillis());
        for (String path : List.of("/", "/worlds/radium")) {
            String page = f.get(path).body();
            assertTrue(page.contains("/api/realms/kimchi/card.jpg?v=" + at) || page.contains("/api/realms/kimchi/card.jpg?v=" + (at - 1)),
                    path + ": kimchi's 3D card's frame of now: " + page);
            assertTrue(page.contains("content=\"image/jpeg\""), path + ": of its type");
        }
    }

    private HttpResponse<byte[]> bytes(String path) throws Exception {
        WebFixture w = Objects.requireNonNull(f);
        HttpRequest r = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + Objects.requireNonNull(w.web).port() + path)).build();
        return w.http.send(r, HttpResponse.BodyHandlers.ofByteArray());
    }
}
