package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.web.map.RealmCard3d;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.net.URI;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Objects;
import java.util.SequencedMap;
import java.util.stream.Stream;
import javax.imageio.ImageIO;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * The realms' 3D cards over a served website ({@link RealmCard3d}): a realm with a card bake of its map bake (the
 * compositor's golden fixture, its bake and sprites) has a frame of now in its shot, each frame of now's neighbours drawn
 * once for every caller and kept for good, any other refused, and its link preview the frame of now; a realm without one
 * keeps its 2D card.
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
    void eachRealmsFramesBeginAShareOfAFrameAfterTheOneBefore() {
        assertEquals(0, RealmCard3d.frame(0, 0, 2));
        assertEquals(0, RealmCard3d.frame(RealmCard3d.FRAME_MS - 1, 0, 2));
        assertEquals(1, RealmCard3d.frame(RealmCard3d.FRAME_MS, 0, 2));
        assertEquals(0, RealmCard3d.frame(RealmCard3d.FRAME_MS / 2 - 1, 1, 2));
        assertEquals(1, RealmCard3d.frame(RealmCard3d.FRAME_MS / 2, 1, 2));
        assertEquals(-1, RealmCard3d.frame(-1, 0, 2));
    }

    @Test
    void aRealmWithACardBakeServesItsFramesAndItsPreview() throws Exception {
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("radium", List.of(1));
        realms.put("kimchi", List.of(1001));
        f = new WebFixture(dir, realms);
        Path fixture = Path.of(Objects.requireNonNull(
                getClass().getResource("/fastrsc/web/map/card3d/fixture/scene.json")).toURI()).getParent();
        // The stand-in bake with the fixture's sprites, hashed again: a bake's hash is its files'.
        Path bake = dir.resolve("bake-kimchi");
        ObjectNode info = (ObjectNode) WebFixture.MAPPER.readTree(bake.resolve(BakedTree.INFO).toFile());
        Path tree = bake.resolve(info.path("hash").asString());
        copy(fixture.resolve("world3d"), tree.resolve("api/world3d"));
        String hash = BakedTree.hash(tree);
        Files.move(tree, bake.resolve(hash));
        info.put("hash", hash);
        WebFixture.MAPPER.writeValue(bake.resolve(BakedTree.INFO).toFile(), info);
        Path cards = bake.resolve("card3d/fx");
        copy(fixture.resolve("bake"), cards);
        ObjectNode meta = (ObjectNode) WebFixture.MAPPER.readTree(cards.resolve("card3d.json").toFile());
        meta.put("mapHash", hash);
        WebFixture.MAPPER.writeValue(cards.resolve("card3d.json").toFile(), meta);
        Files.writeString(bake.resolve("card3d/current"), "fx\n");
        f.start();

        JsonNode shots = WebFixture.MAPPER.readTree(f.get("/api/realms/players").body());
        assertTrue(shots.path("radium").path("frame").isNull(), "radium has no card bake: " + shots);
        long frame = shots.path("kimchi").path("frame").asLong(-1);
        assertTrue(frame > 0, "kimchi's frame of now: " + shots);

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

        HttpResponse<byte[]> card = bytes("/api/realms/kimchi/card.jpg");
        assertEquals(200, card.statusCode());
        assertEquals("image/jpeg", card.headers().firstValue("Content-Type").orElse(""));
        assertTrue(card.headers().firstValue("Cache-Control").orElse("").contains("max-age=60"));
        HttpResponse<byte[]> flat = bytes("/api/realms/radium/card.jpg");
        assertEquals(200, flat.statusCode());
        assertEquals("image/png", flat.headers().firstValue("Content-Type").orElse(""), "radium's 2D card");

        String page = f.get("/worlds/kimchi").body();
        assertTrue(page.contains("/api/realms/kimchi/card.jpg?v="), "kimchi's preview is its 3D card");
        assertTrue(page.contains("content=\"image/jpeg\""), "of its type");
        assertTrue(f.get("/worlds/radium").body().contains("/api/realms/radium/card.png?v="), "radium's stays flat");
    }

    private HttpResponse<byte[]> bytes(String path) throws Exception {
        WebFixture w = Objects.requireNonNull(f);
        HttpRequest r = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + Objects.requireNonNull(w.web).port() + path)).build();
        return w.http.send(r, HttpResponse.BodyHandlers.ofByteArray());
    }

    private static void copy(Path from, Path to) throws Exception {
        try (Stream<Path> all = Files.walk(from)) {
            for (Path p : all.toList()) {
                Path q = to.resolve(from.relativize(p).toString());
                if (Files.isDirectory(p)) {
                    Files.createDirectories(q);
                } else {
                    Files.copy(p, q);
                }
            }
        }
    }
}
