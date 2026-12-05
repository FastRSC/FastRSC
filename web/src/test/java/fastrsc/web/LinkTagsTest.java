package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.web.map.MapSettings;
import java.net.InetSocketAddress;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.SequencedMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A page's link-preview tags ({@link LinkTags}, sent by {@link SiteBoot}): each route's title, counts and realm card,
 * the busiest world's realm for a page of no realm, and, over a served website ({@link WebFixture}), the tags in the page
 * with absolute, escaped URLs, no image named for a realm without a 3D card (its image, {@code RealmCard3dTest}).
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
        assertEquals("Characters · FastRSC", LinkTags.card("/characters/radium/Wren", null, REALMS, listing).title());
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
    void aServedPageCarriesItsTags() throws Exception {
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("radium", List.of(1));
        realms.put("kimchi", List.of(1001));
        f = new WebFixture(dir, realms, "site.public_url = https://cards.example/a&b");
        f.start();
        String base = "https://cards.example/a&amp;b";
        for (String path : List.of("/", "/worlds/kimchi", "/play/1001", "/hiscores/kimchi", "/map?world=1001&x=1", "/map", "/faq")) {
            String page = f.get(path).body();
            assertEquals(base + path.replace("&", "&amp;"), meta(page, "og:url"), path);
            assertNull(meta(page, "og:image"), path + ": a stand-in bake has no 3D card");
            assertNull(meta(page, "twitter:card"), path);
            assertEquals("FastRSC", meta(page, "og:site_name"));
            assertEquals("#e9b949", meta(page, "theme-color"));
            assertTrue(page.indexOf("og:url") < page.indexOf("</head>"), "in the head");
        }
        String home = f.get("/").body();
        assertEquals("FastRSC · RSC botting server", meta(home, "og:title"));
        assertNull(meta(home, "og:description"), "no world is up: no count");
        assertEquals("Kimchi · World 1001 · FastRSC", meta(f.get("/play/1001").body(), "og:title"));
        assertEquals("Offline", meta(f.get("/play/1001").body(), "og:description"));
        assertFalse(home.contains("a&b"), "every attribute escaped");
    }
}
