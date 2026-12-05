package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import java.nio.file.Files;
import java.nio.file.Path;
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
 * The home page's 3D cards in a headless Chromium, both realms' drawn from the test data root: they change together, each
 * new frame fading in on the same animation frame as the other realm's, and never cut: a frame goes only into an image
 * no one sees, and is faded in only once loaded. The login page shows the first realm's 3D card. Run by {@code
 * :web:browserTest}; each step's capture is in {@code web/build/browser/cards/}.
 */
@Tag("browser")
class RealmCardsBrowserTest {

    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("cards");
    private static final List<String> REALMS = List.of("radium", "kimchi");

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
        browser.screenshot(Files.createDirectories(SHOTS).resolve("home.png"));
        // Every frame the page paints counted; each image's new address noted with how much of it showed, and each fade
        // in with the paint it began on and whether its image had loaded.
        browser.eval("""
                (() => {
                  const c = window.__cards = {paint: 0, events: []};
                  const count = () => { c.paint++; requestAnimationFrame(count); };
                  requestAnimationFrame(count);
                  for (const card of document.querySelectorAll('.hm-realm')) {
                    const realm = card.dataset.realm;
                    new MutationObserver((ms) => {
                      for (const m of ms) {
                        const t = m.target;
                        if (m.attributeName === 'src') {
                          c.events.push({realm, kind: 'src', paint: c.paint,
                              seen: Number(getComputedStyle(t.parentElement).opacity)});
                        } else if (t.classList.contains('on') && !(m.oldValue || '').includes('on')) {
                          const img = t.querySelector('img');
                          c.events.push({realm, kind: 'on', paint: c.paint,
                              loaded: img.complete && img.naturalWidth > 0});
                        }
                      }
                    }).observe(card.querySelector('.rv'),
                        {subtree: true, attributes: true, attributeFilter: ['src', 'class'], attributeOldValue: true});
                  }
                })()""");
        browser.waitFor("['radium', 'kimchi'].every((r) => window.__cards.events"
                + ".filter((e) => e.realm === r && e.kind === 'on').length >= 2)");

        JsonNode events = browser.eval("window.__cards.events");
        List<Long> radium = new ArrayList<>();
        List<Long> kimchi = new ArrayList<>();
        for (JsonNode e : events) {
            if (e.path("kind").asString().equals("src")) {
                assertEquals(0.0, e.path("seen").asDouble(), "a new frame only into an image no one sees: " + e);
            } else {
                assertTrue(e.path("loaded").asBoolean(), "faded in only once loaded: " + e);
                (e.path("realm").asString().equals("radium") ? radium : kimchi).add(e.path("paint").asLong());
            }
        }
        assertEquals(radium, kimchi, "both cards' fades begin on the same paint: " + events);

        browser.navigate(site + "/login");
        browser.waitFor("document.querySelector('.lg-window .rv[data-frame]') != null");
        assertTrue(browser.eval("document.querySelector('.lg-window .rv').dataset.frame.startsWith('/api/realms/radium/card3d/')")
                .asBoolean(), "the login page's card the first realm's 3D one");
        browser.screenshot(SHOTS.resolve("login.png"));
    }
}
