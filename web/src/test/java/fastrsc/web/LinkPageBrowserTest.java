package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The launcher's {@code /link} page in a headless Chromium (docs/launcher.md §4.4): the first of eight boxes focused;
 * typing moves on, Backspace goes back; a code pasted into any box, dash and lower case and all, fills all eight;
 * Continue only once they are full; a wrong code shakes the boxes and says so once, alike for every cause; the right one
 * turns the same card into the confirmation, and Approve signs the launcher in. Run by {@code :web:browserTest}, which
 * needs a Chromium ({@link Chromium}); each step's capture is in {@code web/build/browser/}.
 */
@Tag("browser")
class LinkPageBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser"));
    private static final String BOXES = "[...document.querySelectorAll('.lk-box')]";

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

    private String code() throws Exception {
        return browser.eval(BOXES + ".map(b => b.value).join('')").asString();
    }

    private void key(String key, int code) throws Exception {
        String text = code == 13 ? "\r" : "";
        for (String type : List.of("keyDown", "keyUp")) {
            browser.send("Input.dispatchKeyEvent", Map.of("type", type, "key", key, "code", key, "windowsVirtualKeyCode", code,
                    "text", type.equals("keyDown") ? text : ""));
        }
    }

    private void paste(int box, String text) throws Exception {
        browser.eval("(() => { const d = new DataTransfer(); d.setData('text/plain', '" + text + "'); " + BOXES + "[" + box
                + "].dispatchEvent(new ClipboardEvent('paste', {clipboardData: d, bubbles: true, cancelable: true})); })()");
    }

    @Test
    void aCodeIsTypedPastedAndApproved() throws Exception {
        Files.writeString(dir.resolve("launcher.txt"), "1 wss://fastrsc.example/ws/1\n");
        f = new WebFixture(dir, "site.launcher = true", "site.launcher_addresses = launcher.txt", "site.public_url = https://fastrsc.example");
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.navigate(site + "/news");
        assertEquals(200, browser.eval("fetch('/api/auth/login', {method: 'POST', headers: {'Content-Type': 'application/json'},"
                + " body: JSON.stringify({username: 'Wren', password: '" + WebFixture.PASSWORD + "'})}).then(r => r.status)").asInt());
        String device = browser.eval("fetch('/api/launcher/device', {method: 'POST', headers: {'Content-Type': 'application/json'},"
                + " body: JSON.stringify({kind: 'launcher', label: 'box'})}).then(r => r.json()).then(j => j.deviceCode + ' ' + j.userCode)")
                .asString();
        String deviceCode = device.split(" ")[0];
        String userCode = device.split(" ")[1];

        browser.navigate(site + "/link?code=" + userCode);
        browser.waitFor(BOXES + ".length === 8 && document.activeElement === " + BOXES + "[0]");
        assertEquals("", code(), "no address fills the code");
        assertTrue(browser.eval("document.querySelector('.lk-continue').disabled").asBoolean(), "Continue waits for eight");
        assertEquals("Code", browser.eval("document.querySelector('.lk-code').getAttribute('aria-label')").asString());

        browser.send("Input.insertText", Map.of("text", "w"));
        browser.send("Input.insertText", Map.of("text", "x"));
        browser.waitFor("document.activeElement === " + BOXES + "[2]");
        assertEquals("WX", code(), "in capitals, the focus moving on");
        key("Backspace", 8);
        browser.waitFor("document.activeElement === " + BOXES + "[1]");
        assertEquals("W", code(), "Backspace in an empty box takes the one before");
        key("Backspace", 8);
        key("Backspace", 8);
        browser.waitFor("document.activeElement === " + BOXES + "[0] && " + BOXES + ".every(b => b.value === '')");

        paste(5, "zzzz zzzz");
        browser.waitFor(BOXES + ".every(b => b.value === 'Z')");
        assertFalse(browser.eval("document.querySelector('.lk-continue').disabled").asBoolean());
        key("Enter", 13);
        browser.waitFor("document.querySelector('.lk-error').textContent === \"That code didn't work.\"");
        assertEquals("alert", browser.eval("document.querySelector('.lk-error').getAttribute('role')").asString(), "announced");
        assertEquals("true", browser.eval(BOXES + "[0].getAttribute('aria-invalid')").asString());
        browser.screenshot(SHOTS.resolve("link-wrong.png"));

        paste(3, userCode.toLowerCase());
        browser.waitFor(BOXES + ".map(b => b.value).join('') === '" + userCode.replace("-", "") + "'");
        assertEquals("", browser.eval("document.querySelector('.lk-error').textContent").asString(), "an edit clears the error");
        browser.eval("document.querySelector('.lk-continue').click()");
        browser.waitFor("document.querySelector('.lk-card .card-title')?.textContent === 'Sign in to FastRSC?'");
        String card = browser.eval("document.querySelector('.lk-card').innerText").asString();
        assertTrue(card.contains("127.0.0.1 requested access just now"), card);
        browser.screenshot(SHOTS.resolve("link-confirm.png"));
        browser.eval("[...document.querySelectorAll('.lk-card button')].find(b => b.textContent === 'Approve').click()");
        browser.waitFor("document.querySelector('.lk-card').innerText === 'Signed in. You can close this tab.'");
        f.query("UPDATE launcher_grants SET polled_ms = 0 RETURNING 1");
        assertTrue(browser.eval("fetch('/api/launcher/token', {method: 'POST', headers: {'Content-Type': 'application/json'},"
                + " body: JSON.stringify({deviceCode: '" + deviceCode + "'})}).then(r => r.json()).then(j => j.token)")
                .asString().length() == 20, "the launcher signed in");

        browser.viewport(390, 844, true);
        browser.navigate(site + "/link");
        browser.waitFor(BOXES + ".length === 8");
        paste(0, "TKPP-ZRTS");
        browser.waitFor(BOXES + ".every(b => b.value !== '')");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll on a phone");
        browser.screenshot(SHOTS.resolve("link-phone.png"));
    }
}
