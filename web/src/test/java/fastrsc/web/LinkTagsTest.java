package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.web.map.MapSettings;
import fastrsc.web.map.RealmCard;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.SequencedMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.imageio.ImageIO;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A page's link-preview tags ({@link LinkTags}, sent by {@link SiteBoot}): each route's title, counts and realm card,
 * the busiest world's realm for a page of no realm, and, over a served website ({@link WebFixture}), the tags in the page
 * with absolute, escaped URLs and the card image ({@code RealmCard}) they name.
 */
class LinkTagsTest {

    @TempDir
    Path dir;

    private @Nullable WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private static MapSettings.Realm realm(String key, String name, int... worlds) {
        List<MapSettings.FeedAddress> feeds = new java.util.ArrayList<>();
        for (int w : worlds) {
            feeds.add(new MapSettings.FeedAddress(w, new InetSocketAddress("127.0.0.1", 9)));
        }
        return new MapSettings.Realm(key, name, Path.of("bake-" + key), new MapSettings.BakeInputs(null, null, null), "t", feeds);
    }

    private static Map<String, Object> world(int number, String realm, @Nullable Integer players) {
        Map<String, Object> w = new HashMap<>();
        w.put("world", number);
        w.put("realm", realm);
        w.put("players", players);
        return w;
    }

    private static final List<MapSettings.Realm> REALMS = List.of(realm("radium", "Radium", 1, 2), realm("kimchi", "Kimchi", 1001));

    @Test
    void eachPagesTitleCountsAndRealm() {
        List<Map<String, Object>> listing = List.of(world(1, "radium", 3), world(2, "radium", null), world(1001, "kimchi", 12));
        assertEquals(new LinkTags.Card("FastRSC · RSC botting server", "Radium: 3 online · Kimchi: 12 online", "kimchi"),
                LinkTags.card("/", null, REALMS, listing));
        assertEquals(new LinkTags.Card("Radium · FastRSC", "3 online", "radium"), LinkTags.card("/worlds/radium", null, REALMS, listing));
        assertEquals(new LinkTags.Card("Radium · World 1 · FastRSC", "3 online", "radium"), LinkTags.card("/play/1", null, REALMS, listing));
        assertEquals(new LinkTags.Card("Radium · World 2 · FastRSC", "Offline", "radium"), LinkTags.card("/play/2", null, REALMS, listing));
        assertEquals(new LinkTags.Card("Radium · Map · FastRSC", "3 online", "radium"), LinkTags.card("/map", "2", REALMS, listing));
        assertEquals(new LinkTags.Card("Kimchi · Play · FastRSC", "12 online", "kimchi"), LinkTags.card("/play/web", "1001", REALMS, listing));
        assertEquals(new LinkTags.Card("Radium · Hiscores · FastRSC", "3 online", "radium"),
                LinkTags.card("/hiscores/radium", null, REALMS, listing));
        assertEquals("Map · FastRSC", LinkTags.card("/map/", null, REALMS, listing).title());
        assertEquals("kimchi", LinkTags.card("/map", "77", REALMS, listing).realm(), "a world of no realm's: the busiest");
        assertEquals("Play · FastRSC", LinkTags.card("/play/77", null, REALMS, listing).title());
        assertEquals("Play · FastRSC", LinkTags.card("/worlds/nowhere", null, REALMS, listing).title());
        assertEquals("FAQ · FastRSC", LinkTags.card("/faq", null, REALMS, listing).title());
        assertEquals("Characters · FastRSC", LinkTags.card("/characters/12", null, REALMS, listing).title());
        assertNull(LinkTags.card("/", null, REALMS, List.of(world(1, "radium", null))).description(), "no count known");
    }

    @Test
    void aPageOfNoRealmShowsTheRealmOfTheBusiestWorld() {
        assertEquals("kimchi", LinkTags.busiest(REALMS,
                List.of(world(1, "radium", 5), world(2, "radium", 5), world(1001, "kimchi", 9))),
                "the busiest world's, not the busiest realm's: 9 over 5 and 5");
        assertEquals("radium", LinkTags.busiest(REALMS, List.of(world(1, "radium", 9), world(1001, "kimchi", 9))), "the first among equals");
        assertEquals("radium", LinkTags.busiest(REALMS, List.of(world(1, "radium", null), world(1001, "kimchi", null))),
                "the first realm while no count is known");
        assertEquals("kimchi", LinkTags.busiest(REALMS, List.of(world(1, "radium", null), world(1001, "kimchi", 0))));
        assertNull(LinkTags.busiest(List.of(), List.of()));
    }

    /** The content of the page's {@code <meta property|name="key">}; null for none. */
    private static @Nullable String meta(String page, String key) {
        Matcher m = Pattern.compile("<meta (?:property|name)=\"" + Pattern.quote(key) + "\" content=\"([^\"]*)\" />").matcher(page);
        return m.find() ? m.group(1) : null;
    }

    @Test
    void aServedPageCarriesItsTagsAndTheCardTheyName() throws Exception {
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("authentic", List.of(1));
        realms.put("kimchi", List.of(1001));
        f = new WebFixture(dir, realms, "site.public_url = https://cards.example/a&b");
        f.start();
        String base = "https://cards.example/a&amp;b";
        Map<String, String> images = new LinkedHashMap<>();
        images.put("/", "authentic");
        images.put("/worlds/kimchi", "kimchi");
        images.put("/play/1001", "kimchi");
        images.put("/hiscores/kimchi", "kimchi");
        images.put("/map?world=1001&x=1", "kimchi");
        images.put("/map", "authentic");
        images.put("/faq", "authentic");
        for (Map.Entry<String, String> e : images.entrySet()) {
            String page = f.get(e.getKey()).body();
            String image = meta(page, "og:image");
            assertTrue(image != null && image.matches(Pattern.quote(base + "/api/realms/" + e.getValue() + "/card.png?v=") + "[0-9]+"),
                    e.getKey() + ": " + image);
            assertEquals(base + e.getKey().replace("&", "&amp;"), meta(page, "og:url"), e.getKey());
            assertEquals("summary_large_image", meta(page, "twitter:card"));
            assertEquals("1200", meta(page, "og:image:width"));
            assertEquals("630", meta(page, "og:image:height"));
            assertEquals("FastRSC", meta(page, "og:site_name"));
            assertEquals("#e9b949", meta(page, "theme-color"));
            assertTrue(page.indexOf("og:image") < page.indexOf("</head>"), "in the head");
        }
        String home = f.get("/").body();
        assertEquals("FastRSC · RSC botting server", meta(home, "og:title"));
        assertNull(meta(home, "og:description"), "no world is up: no count");
        assertEquals("Kimchi · World 1001 · FastRSC", meta(f.get("/play/1001").body(), "og:title"));
        assertEquals("Offline", meta(f.get("/play/1001").body(), "og:description"));
        assertFalse(home.contains("a&b"), "every attribute escaped");

        HttpResponse<byte[]> card = f.http.send(HttpRequest.newBuilder(URI.create(
                        "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/api/realms/kimchi/card.png?v=1"))
                .build(), HttpResponse.BodyHandlers.ofByteArray());
        assertEquals(200, card.statusCode());
        assertEquals("image/png", card.headers().firstValue("Content-Type").orElse(""));
        assertEquals("max-age=60, public", card.headers().firstValue("Cache-Control").orElse(""), "one image for all, a minute");
        BufferedImage im = ImageIO.read(new ByteArrayInputStream(card.body()));
        assertEquals(RealmCard.WIDTH, im.getWidth());
        assertEquals(RealmCard.HEIGHT, im.getHeight());
        assertEquals(0x0d1420, im.getRGB(600, 315) & 0xffffff, "a stand-in bake has no floor image: the backdrop alone");
        assertEquals(404, f.get("/api/realms/nowhere/card.png").statusCode());
    }
}
