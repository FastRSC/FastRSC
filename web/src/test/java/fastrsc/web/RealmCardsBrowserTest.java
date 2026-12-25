package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import fastrsc.web.map.RealmCard3d;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Objects;
import java.util.SequencedMap;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The home page's 3D cards in a headless Chromium, both realms' drawn from the test data root, watched for two minutes of
 * frame steps ({@code cards-watch.js}): they change together, each new frame fading in on the same animation frame as
 * the other realm's, within its frame's first seconds, and never cut: a frame goes only into a slot no one sees, is
 * faded in only once loaded, over the one before, which stays whole under it, so the background never shows through.
 * The login page shows the first realm's 3D card. Run by {@code :web:browserTest}; each step's capture is in {@code
 * web/build/browser/cards/}.
 */
@Tag("browser")
class RealmCardsBrowserTest {

    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("cards");
    private static final List<String> REALMS = List.of("radium", "kimchi");
    /** The frame steps watched: two minutes of them. */
    private static final int FLIPS = 24;

    private static final Duration WATCH = Duration.ofMillis(FLIPS * RealmCard3d.FRAME_MS);

    @TempDir
    Path dir;

    private WebFixture f;
    private Chromium browser;

    @AfterEach
    void down() {
        if (browser != null) {
            browser.close();
        }
        if (f != null) {
            f.close();
        }
    }

    @Test
    void bothCardsFadeTogetherAndNeverCut() throws Exception {
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("radium", List.of(1));
        realms.put("kimchi", List.of(1001));
        String cache = Objects.requireNonNull(System.getProperty("fastrsc.web.clientCache"), "fastrsc.web.clientCache");
        f = new WebFixture(dir, realms,
                "map.data_root = " + TestInputs.dataRoot(),
                "map.client_cache = " + cache,
                "map.realm.radium.conf = uranium.conf",
                "map.realm.kimchi.conf = rsccoleslaw.conf");
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);

        browser.navigate(site + "/");
        browser.waitFor(REALMS.stream()
                .map(r -> "document.querySelector('.hm-realm[data-realm=" + r + "] .rv[data-frame]') != null")
                .reduce((a, b) -> a + " && " + b)
                .orElseThrow());
        // The first frame faded in over the placeholder; watched from the second on.
        browser.eval("new Promise((done) => setTimeout(done, 2000))");
        browser.screenshot(Files.createDirectories(SHOTS).resolve("home.png"));
        browser.eval(new String(
                Objects.requireNonNull(getClass().getResourceAsStream("cards-watch.js")).readAllBytes(),
                StandardCharsets.UTF_8));
        long end = System.nanoTime() + WATCH.plusMinutes(1).toNanos();
        String flipsOf = "['radium', 'kimchi'].map((r) => window.__cards.flips.filter((f) => f.realm === r).length)";
        while (!browser.eval(flipsOf + ".every((n) => n >= " + FLIPS + ")").asBoolean(false) && System.nanoTime() < end) {
            assertEquals("[]", browser.eval("JSON.stringify(window.__cards.faults)").asString(), "faults so far");
            Thread.sleep(2000);
        }
        JsonNode flips = browser.eval("window.__cards.flips");
        assertEquals("[]", browser.eval("JSON.stringify(window.__cards.faults)").asString(), "no cut, dip or late image");
        List<Long> radium = new ArrayList<>();
        List<Long> kimchi = new ArrayList<>();
        for (JsonNode e : flips) {
            assertTrue(e.path("loaded").asBoolean(), "faded in only once loaded: " + e);
            (e.path("realm").asString().equals("radium") ? radium : kimchi).add(e.path("paint").asLong());
            // A frame begins at its number's five seconds; the page hears of it at its next poll, a second at most,
            // and has loaded it while the frame before showed.
            long late = e.path("at").asLong() - e.path("frame").asLong() * RealmCard3d.FRAME_MS;
            assertTrue(late >= 0 && late < 2_500, "faded in " + late + " ms into its frame: " + e);
        }
        assertTrue(radium.size() >= FLIPS, "every frame step watched: " + flips);
        assertEquals(radium, kimchi, "both cards' fades begin on the same paint: " + flips);

        browser.navigate(site + "/login");
        browser.waitFor("document.querySelector('.lg-window .rv[data-frame]') != null");
        // The frame's URL is the game process's where the website reads one apart from it (map.game_origin).
        assertTrue(browser.eval("new URL(document.querySelector('.lg-window .rv').dataset.frame, location.href).pathname"
                + ".startsWith('/api/realms/radium/card3d/')").asBoolean(), "the login page's card the first realm's 3D one");
        browser.screenshot(SHOTS.resolve("login.png"));
    }
}
