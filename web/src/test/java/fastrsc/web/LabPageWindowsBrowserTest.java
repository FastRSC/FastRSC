package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.file.Files;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/**
 * The bot's game windows in the world view and a tick's column of the CPU strip ({@link LabPageBrowserTest}). A class
 * of its own, so that the checks' shards run it beside the others.
 */
class LabPageWindowsBrowserTest extends LabPageBrowserTest {

    @Test
    void theWorldViewShowsTheBotsGameWindowsAsItOpensAndClosesThem() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:windows.ts', `" + WINDOWS + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'windows.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("windows.ts") + " != null && !" + RUN + ".disabled");
        pick("windows.ts");
        browser.click(RUN + ".click()");
        await(row("windows.ts") + ".classList.contains('running')");

        // The banker's options, then the bank with its stacks and the pack beside it, gone once closed.
        await("[...document.querySelectorAll('.option-menu-list li')].some(o => o.textContent.toLowerCase().includes('bank'))");
        browser.screenshot(SHOTS.resolve("windows-menu.png"));
        String bank = String.format(SLOTS, ".bank-window .bank-grid-bank");
        await(bank + ".some(t => t.toLowerCase().startsWith('bronze axe (1 banked')) && " + bank + ".some(t => t.startsWith('Coins (250 banked'))");
        assertEquals(0, browser.eval("document.querySelectorAll('.bank-window button, .bank-window [role=menu]').length").asInt(),
                "the bank, only shown");
        browser.screenshot(SHOTS.resolve("windows-bank.png"));
        await("document.querySelector('.bank-window') == null");

        // Obli's shop: its stock with the game's prices, gone once closed.
        String shop = String.format(SLOTS, ".shop-window");
        await(shop + ".some(t => / buy for \\d+ gp, sell for \\d+ gp/.test(t))");
        browser.screenshot(SHOTS.resolve("windows-shop.png"));
        await("document.querySelector('.shop-window') == null");
    }

    @Test
    void aTicksColumnHoveredSaysWhatItTookAndClickedShowsTheScriptAsItWasThen() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.open', 'examples/woodcutter.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null && !" + RUN + ".disabled");
        browser.eval("[...document.querySelectorAll('.bl-speed button')].find(b => b.textContent === '4×').click()");
        browser.eval("if (" + RUN + ".textContent !== 'Pause') " + RUN + ".click()");
        await(COLUMNS + ".length >= 30");
        assertEquals(true, browser.eval("/^\\d{1,3}(,\\d{3})*CPUof 1,000,000$/"
                + ".test(document.querySelector('.bl-bucket .bl-quota-nums').textContent)"
                + " && document.querySelectorAll('.bl-bucket-bar i').length === 7").asBoolean(),
                "the bucket's number of its 1,000,000 CPU, and a notch at each tick's earnings");

        // Paused, a column hovered: its tick and what it took; clicked, the script as that tick left it.
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Resume'");
        int tick = browser.eval(COLUMNS + "[10].dataset.tick").asInt();
        String vars = browser.eval("document.querySelector('.bl-vars').textContent").asString();
        pointAt(10, "mouseMoved");
        await("document.querySelector('.bl-quota-tip')?.textContent.startsWith('Tick " + tick + "')");
        browser.screenshot(SHOTS.resolve("inspect-hover.png"));
        pointAt(10, "mousePressed");
        pointAt(10, "mouseReleased");
        await(LOOKED + " === 'Tick " + tick + "' && document.querySelector('.bl-quota-strip .pin-mark') != null"
                + " && !document.querySelector('.bl-evaltext').textContent.startsWith('…')");
        assertEquals("Map: live", browser.eval("document.querySelector('.bl-look-map').textContent").asString());
        browser.screenshot(SHOTS.resolve("inspect-pinned.png"));

        // Clicked again, live; Esc goes back to live too.
        pointAt(10, "mousePressed");
        pointAt(10, "mouseReleased");
        await(LOOKED + " == null && document.querySelector('.bl-quota-strip .pin-mark') == null");
        assertEquals(vars, browser.eval("document.querySelector('.bl-vars').textContent").asString());
        pointAt(10, "mousePressed");
        pointAt(10, "mouseReleased");
        await(LOOKED + " === 'Tick " + tick + "'");
        for (String type : List.of("keyDown", "keyUp")) {
            browser.send("Input.dispatchKeyEvent", Map.of("type", type, "key", "Escape", "code", "Escape",
                    "windowsVirtualKeyCode", 27));
        }
        await(LOOKED + " == null");

        // Running, the tick looked at stays as the strip moves on, past it, until Live.
        pointAt(10, "mousePressed");
        pointAt(10, "mouseReleased");
        await(LOOKED + " === 'Tick " + tick + "'");
        String banner = browser.eval("document.querySelector('.bl-evaltext').textContent").asString();
        String looked = browser.eval("document.querySelector('.bl-vars').textContent").asString();
        browser.click(RUN + ".click()");
        await("Number(" + COLUMNS + "[0].dataset.tick) > " + tick);
        assertEquals("Tick " + tick, browser.eval(LOOKED).asString());
        assertEquals(looked, browser.eval("document.querySelector('.bl-vars').textContent").asString());
        assertEquals(banner.replaceAll(" · \\d+ of \\d+$", ""), browser.eval(
                "document.querySelector('.bl-evaltext').textContent").asString().replaceAll(" · \\d+ of \\d+$", ""));
        browser.screenshot(SHOTS.resolve("inspect-running.png"));
        browser.click("[...document.querySelectorAll('.bl-look button')].find(b => b.textContent === 'Live').click()");
        await(LOOKED + " == null && " + RUN + ".textContent === 'Pause'");
    }
}
