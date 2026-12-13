package fastrsc.web;

import static org.junit.jupiter.api.Assertions.fail;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The bot lab's editor ({@code /lab/bots}) in a headless Chromium, over both realms' real bakes ({@link
 * WebFixture#labBakes}): the woodcutter template's {@code ItemId.DRAGON_WOODCUTTING_AXE}, a Kimchi-only name, is struck
 * through on Radium, not once the realm is switched to Kimchi, and struck through again back on Radium. Run by {@code
 * :web:browserTest}; each step's capture is in {@code web/build/browser/lab/}.
 */
@Tag("browser")
class LabEditorBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("lab");
    /** How long the page and TypeScript's first check of the script may take. */
    private static final long LOAD_MS = 180_000;
    /** The script's lines naming the axe, and how many of them are struck through. */
    private static final String AXE = """
            (() => {
              const lines = [...document.querySelectorAll('.bl-monaco .view-line')]
                  .filter(l => l.textContent.includes('DRAGON_WOODCUTTING_AXE'));
              const struck = lines.filter(l => [...l.querySelectorAll('.squiggly-inline-deprecated')]
                  .some(s => s.textContent.includes('DRAGON_WOODCUTTING_AXE')));
              return lines.length + ' ' + struck.length;
            })()""";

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
    void aKimchiOnlyNameIsStruckThroughOnlyOnRadium() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1920, 1080, false);
        browser.navigate("http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots");
        await("document.querySelector('select[aria-label=Realm]')?.value === 'radium'"
                + " && (" + AXE + ").split(' ')[1] !== '0'", LOAD_MS);
        browser.screenshot(SHOTS.resolve("editor-radium.png"));
        realm("kimchi");
        String none = "/^[1-9]\\d* 0$/.test(" + AXE + ")";
        await(none, 30_000);
        // TypeScript's check of the script has come back by then: what it marks stays.
        Thread.sleep(2_000);
        await(none, 0);
        browser.screenshot(SHOTS.resolve("editor-kimchi.png"));
        realm("radium");
        await("(" + AXE + ").split(' ')[1] !== '0'", 30_000);
        browser.screenshot(SHOTS.resolve("editor-radium-again.png"));
    }

    private void realm(String realm) throws Exception {
        browser.eval("(() => { const s = document.querySelector('select[aria-label=Realm]');"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '" + realm + "');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
    }

    /** Waits until {@code expression} is true in the page, for up to {@code ms}; with 0, it is true now. */
    private void await(String expression, long ms) throws Exception {
        long end = System.nanoTime() + ms * 1_000_000;
        do {
            try {
                if (browser.eval(expression).asBoolean(false)) {
                    return;
                }
            } catch (IllegalStateException e) {
                // The page not there yet.
            }
            Thread.sleep(200);
        } while (System.nanoTime() < end);
        fail("never true: " + expression + "\nthe axe's lines, and how many are struck through: " + browser.eval(AXE).asString());
    }
}
