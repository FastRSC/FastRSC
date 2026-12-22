package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/**
 * A run's walks, its pause, resume and reset, and a script for one realm ({@link LabPageBrowserTest}). A class of its
 * own, so that the checks' shards run it beside the others.
 */
class LabPageRunBrowserTest extends LabPageBrowserTest {

    @Test
    void walkToTakesTheBotThroughLumbridgeCastlesDoorsAndUpItsStairs() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:upstairs.ts', `" + UPSTAIRS + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'upstairs.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("upstairs.ts") + " != null && !" + RUN + ".disabled");
        browser.click("[...document.querySelectorAll('.bl-speed button')].find(b => b.textContent === '64×').click()");
        pick("upstairs.ts");
        browser.click(RUN + ".click()");
        await(STATUS + " === 'Stopped: Upstairs'");
        browser.screenshot(SHOTS.resolve("upstairs.png"));
        assertEquals("true", browser.eval(variable("opened")).asString(), "the bot opened the castle's doors");
    }

    @Test
    void walkToWalksOnFromWhereAKilledBotComesBackSayingNothing() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:killed.ts', `" + KILLED + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'killed.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("killed.ts") + " != null && !" + RUN + ".disabled");
        pick("killed.ts");
        browser.click(RUN + ".click()");
        await(variable("walking") + " === 'true'");
        // Paused, so the bot stands still under the menu; killed, then run on.
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Run'");
        botMenuWith("Kill ");
        choose("Kill");
        browser.click(RUN + ".click()");
        await(STATUS + " === 'Stopped: Walked on'");
        browser.screenshot(SHOTS.resolve("killed.png"));
        int walkedOn = Integer.parseInt(browser.eval(variable("walkedOn")).asString());
        assertTrue(walkedOn >= 0 && walkedOn <= 1, "ticks from the respawn to the route's first walk: " + walkedOn);
        assertEquals(List.of(), warnings(), "the log's warnings");
    }

    @Test
    void aStoppedScriptIsPausedARunResumesItAndAResetRunsAtOnce() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:stopper.ts', `" + STOPPER + "`);"
                + " localStorage.setItem('fastrsc.lab.file:lib/count.ts', 'export function limit(): number { return 3; }');"
                + " localStorage.setItem('fastrsc.lab.open', 'stopper.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null && !" + RUN + ".disabled");
        browser.eval("if (" + RUN + ".textContent === 'Run') " + RUN + ".click()");

        // Stopped: paused, saying why; Run and Step on.
        await(STATUS + " === 'Stopped: Counted' && " + RUN + ".textContent === 'Run'");
        assertEquals("3", browser.eval(variable("ticks")).asString());
        assertEquals(false, browser.eval(RUN + ".disabled || " + STEP + ".disabled").asBoolean(), "Run and Step, on");
        browser.screenshot(SHOTS.resolve("resume-stopped.png"));

        // A step runs it again, from its count: the same cause, the same stop.
        browser.click(STEP + ".click()");
        await(variable("ticks") + " === '4' && " + STATUS + " === 'Stopped: Counted'");

        // Its cause gone, Run resumes it from where it was: the count goes on, the stop no longer said.
        typeLibrary("export function limit(): number { return 1000000; }");
        browser.click(tab("stopper.ts") + ".querySelector('.bl-tab-name').click()");
        await(SHOWN + " === 'stopper.ts' && !" + RUN + ".disabled");
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Pause' && Number(" + variable("ticks") + ") > 6"
                + " && !" + STATUS + ".startsWith('Stopped')");
        browser.screenshot(SHOTS.resolve("resume-running.png"));

        // Reset: a fresh run, running at once.
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Run'");
        int counted = Integer.parseInt(browser.eval(variable("ticks")).asString());
        browser.click("[...document.querySelectorAll('.bl-bar button')].find(b => b.textContent === 'Reset').click()");
        await(RUN + ".textContent === 'Pause' && Number(" + variable("ticks") + ") < " + counted
                + " && Number(" + variable("ticks") + ") > 0");
        browser.screenshot(SHOTS.resolve("resume-reset.png"));
    }

    @Test
    void aScriptForOneRealmRunsOnlyInIt() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:kimchi.ts', `" + KIMCHI_ONLY + "`)");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("kimchi.ts") + " != null && !" + RUN + ".disabled");

        // On Radium: shown in the tree, tagged in Run's list, and Run off, saying why.
        pick("kimchi.ts");
        await(RUN + ".disabled && " + STATUS + " === 'Kimchi only'");
        assertEquals("kimchi.ts · Kimchi", browser.eval(CONFIG + ".selectedOptions[0].textContent").asString());
        browser.screenshot(SHOTS.resolve("realm-only.png"));

        // On Kimchi: Run on, and it runs.
        browser.eval("(() => { const s = document.querySelector('select[aria-label=Realm]');"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, 'kimchi');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
        await("document.querySelector('select[aria-label=Realm]').value === 'kimchi' && " + TABS + ".length > 0 && !"
                + RUN + ".disabled");
        browser.click(RUN + ".click()");
        await(row("kimchi.ts") + ".classList.contains('running') && " + RUN + ".textContent === 'Pause'");
        browser.screenshot(SHOTS.resolve("realm-only-runs.png"));
    }
}
