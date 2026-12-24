package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;

/**
 * The world view's menu, and the NPCs' nameplates and their ghosts' respawn countdowns ({@link LabPageBrowserTest}). A
 * class of its own, so that the checks' shards run it beside the others.
 */
class LabPageMenuBrowserTest extends LabPageBrowserTest {

    @Test
    void theWorldViewsMenuEditsTheWorldWhilePausedAndADragLetsGoOfTheBot() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        browser.navigate("http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots");
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null"
                + " && document.querySelector('.bl-tree-row.running') != null");
        browser.eval("if (" + RUN + ".textContent === 'Pause') " + RUN + ".click()");
        await(RUN + ".textContent !== 'Pause' && (window.__mapPresented ?? 0) > 0");

        // No buttons under the world view: the menu has what they did.
        assertEquals(true, browser.eval("document.querySelector('.bl-inject') == null && ![...document.querySelectorAll('button')]"
                + ".some(b => ['Attack now', 'Teleport', 'Die', 'Give coins'].includes(b.textContent.trim()))").asBoolean(),
                "the buttons under the world view, gone");
        // The browser's own menu never opens on the view.
        assertEquals(true, browser.eval("(() => { const c = document.querySelector('.bl-map canvas'), r = c.getBoundingClientRect();"
                + " const e = new MouseEvent('contextmenu', {bubbles: true, cancelable: true, clientX: r.left + 20, clientY: r.top + 20});"
                + " c.dispatchEvent(e); return e.defaultPrevented; })()").asBoolean(), "the browser's menu, prevented");
        browser.send("Input.dispatchKeyEvent", Map.of("type", "keyDown", "key", "Escape", "code", "Escape", "windowsVirtualKeyCode", 27));
        browser.waitFor(MENU + ".length === 0");

        // An NPC killed: gone, its spawn's ghost drawn; Force spawn on the ghost brings it back and the ghost goes.
        JsonNode npc = awaitFigure("t => t.kind === 'npc' && !t.ghost", middle(".bl-map"));
        String key = npc.get("key").asString();
        assertTrue(menuAt(npc).stream().anyMatch(e -> e.startsWith("Kill ")), "Kill on an NPC");
        browser.screenshot(SHOTS.resolve("menu-npc.png"));
        choose("Kill");
        JsonNode ghost = awaitFigure("t => t.ghost && t.key === '" + key + "'", npc);
        awaitNoFigure("t => !t.ghost && t.key === '" + key + "'", npc);
        browser.screenshot(SHOTS.resolve("menu-killed.png"));
        assertTrue(menuAt(ghost).stream().anyMatch(e -> e.startsWith("Force spawn ")), "Force spawn on its ghost");
        choose("Force spawn");
        awaitFigure("t => !t.ghost && t.key === '" + key + "'", ghost);
        awaitNoFigure("t => t.ghost && t.key === '" + key + "'", ghost);
        browser.screenshot(SHOTS.resolve("menu-spawned.png"));

        // Teleport here, paused: the bot on the tile at once; a tile it cannot stand on refused, saying so.
        JsonNode bot = awaitFigure("t => t.key === 'pl:0'", middle(".bl-map"));
        // The bot drawn with its look: its twelve sprites and four colours.
        assertNotNull(figure("t => t.key === 'pl:0' && /^\\d+(,\\d+){11}\\|\\d+(,\\d+){3}$/.test(t.appearance ?? '')"
                + " && t.appearance.split('|')[0].split(',').some(s => s !== '0')", bot), "the bot's appearance");
        String before = browser.eval(TILE).asString();
        boolean moved = false;
        for (int[] off : new int[][] {{60, 40}, {-60, 40}, {60, -40}, {-60, -40}, {100, 0}, {-100, 0}}) {
            List<String> ground = menuAt(bot.get("x").asDouble() + off[0], bot.get("y").asDouble() + off[1]);
            assertTrue(ground.contains("Teleport here"), "the menu on the ground: " + ground);
            choose("Teleport here");
            await("(" + TILE + ") !== '" + before + "' || " + STATUS + ".endsWith(': not walkable')");
            String now = browser.eval(TILE).asString();
            if (!now.equals(before)) {
                moved = true;
                // An NPC on the tile it took is drawn in front of it, and the steps below pick the bot on the view.
                if (drawnWithin("t => t.key === 'pl:0'", 3_000)) {
                    break;
                }
                before = now;
            }
        }
        assertTrue(moved, "Teleport here, from " + before);
        assertEquals("Run", browser.eval(RUN + ".textContent").asString(), "the run, paused");
        browser.screenshot(SHOTS.resolve("menu-teleported.png"));

        // A click elsewhere closes the menu.
        JsonNode view = middle(".bl-map");
        menuAt(view.get("x").asDouble() - 100, view.get("y").asDouble() - 60);
        JsonNode status = middle(".bl-status");
        press("left", status.get("x").asDouble(), status.get("y").asDouble());
        browser.waitFor(MENU + ".length === 0");

        // A drag lets go of the bot: the Recenter in the view's corner, which takes it again.
        JsonNode c = middle(".bl-map");
        double cx = c.get("x").asDouble();
        double cy = c.get("y").asDouble();
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", cx, "y", cy));
        browser.send("Input.dispatchMouseEvent",
                Map.of("type", "mousePressed", "x", cx, "y", cy, "button", "left", "clickCount", 1));
        for (int i = 1; i <= 10; i++) {
            browser.send("Input.dispatchMouseEvent",
                    Map.of("type", "mouseMoved", "x", cx + i * 15, "y", cy + i * 8, "button", "left", "buttons", 1));
        }
        browser.send("Input.dispatchMouseEvent",
                Map.of("type", "mouseReleased", "x", cx + 150, "y", cy + 80, "button", "left", "clickCount", 1));
        browser.waitFor("document.querySelector('.bl-recenter button') != null");
        assertEquals(true, browser.eval("(() => { const m = document.querySelector('.bl-map').getBoundingClientRect(),"
                + " b = document.querySelector('.bl-recenter button').getBoundingClientRect();"
                + " return b.left >= m.left && b.bottom <= m.bottom && b.left - m.left < 40 && m.bottom - b.bottom < 40; })()")
                .asBoolean(),
                "Recenter, in the view's corner");
        browser.screenshot(SHOTS.resolve("menu-dragged.png"));
        String away = browser.eval("JSON.stringify(window.__w3d.target)").asString();
        browser.click("document.querySelector('.bl-recenter button').click()");
        browser.waitFor("document.querySelector('.bl-recenter') == null && JSON.stringify(window.__w3d.target) !== '" + away + "'");

        // Spawn NPC…: the realm's NPCs by name, Kimchi's own not on Radium; the one picked spawned there once, and killed,
        // gone at the next tick with no ghost.
        bot = awaitFigure("t => t.key === 'pl:0'", middle(".bl-map"));
        String picker = "document.querySelector('.bl-picker')";
        String rows = "[...document.querySelectorAll('.bl-picker-row')].map(r => r.textContent)";
        for (int[] off : new int[][] {{0, 50}, {50, 0}, {-50, 0}, {0, -50}, {60, 40}, {-60, 40}}) {
            menuAt(bot.get("x").asDouble() + off[0], bot.get("y").asDouble() + off[1]);
            choose("Spawn NPC");
            await(picker + " != null || " + STATUS + ".endsWith(': not walkable')");
            if (browser.eval(picker + " != null").asBoolean()) {
                break;
            }
        }
        browser.waitFor("document.activeElement === document.querySelector('.bl-picker-input')");
        browser.send("Input.insertText", Map.of("text", "Greatwood"));
        browser.waitFor("document.querySelector('.bl-picker-none') != null");
        browser.eval("document.querySelector('.bl-picker-input').select()");
        browser.send("Input.insertText", Map.of("text", "chicken"));
        browser.waitFor(rows + ".length > 0 && " + rows + ".every(r => r.toLowerCase().includes('chicken'))");
        assertTrue(browser.eval(rows + ".includes('Chicken (level-3)')").asBoolean(), "the chicken, by its name and level");
        browser.screenshot(SHOTS.resolve("menu-picker.png"));
        browser.click("[...document.querySelectorAll('.bl-picker-row')].find(r => r.textContent === 'Chicken (level-3)').click()");
        browser.waitFor(picker + " == null");
        // A spawned NPC is drawn from the engine's mirror of the world, which has it with the next tick: a step.
        browser.click(STEP + ".click()");
        JsonNode chicken = awaitFigure("t => t.kind === 'npc' && t.npcId === 3 && !t.ghost", bot);
        String spawned = chicken.get("key").asString();
        browser.screenshot(SHOTS.resolve("menu-spawned-npc.png"));
        menuAt(chicken);
        choose("Kill");
        // A one-off NPC killed leaves in its next turn, which a step makes.
        browser.click(STEP + ".click()");
        awaitNoFigure("t => t.key === '" + spawned + "'", chicken);
        browser.screenshot(SHOTS.resolve("menu-spawned-killed.png"));

        // The bot's own menu: Attack now spawns its mugger beside it; Kill kills it, as the game's ::kill does.
        List<String> mine = menuAt(awaitFigure("t => t.key === 'pl:0'", middle(".bl-map")));
        assertTrue(mine.stream().anyMatch(e -> e.startsWith("Kill ")) && mine.stream().anyMatch(e -> e.startsWith("Attack now ")),
                "the bot's menu: " + mine);
        browser.screenshot(SHOTS.resolve("menu-bot.png"));
        choose("Attack now");
        browser.click(STEP + ".click()");
        awaitFigure("t => t.kind === 'npc' && t.npcId === 21 && !t.ghost", middle(".bl-map"));
        String alive = browser.eval(TILE).asString();
        menuAt(awaitFigure("t => t.key === 'pl:0'", middle(".bl-map")));
        choose("Kill");
        await("(" + TILE + ") !== '" + alive + "'");
        browser.screenshot(SHOTS.resolve("menu-bot-killed.png"));
    }

    @Test
    void npcsWearTheirNamesAndADeadOnesGhostCountsDownToItsRespawn() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
        // A bot that stands still: the NPCs it sees stay where they are drawn across the steps.
        browser.eval("localStorage.setItem('fastrsc.lab.file:still.ts', `" + STILL + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'still.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null && !" + RUN + ".disabled");
        browser.eval("if (" + RUN + ".textContent !== 'Pause') " + RUN + ".click()");
        await(row("still.ts") + "?.classList.contains('running') && " + RUN + ".textContent === 'Pause'");
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Resume' && (window.__mapPresented ?? 0) > 0");

        // The bot's plate names it, an NPC's names it.
        await(plate("pl:0") + " !== ''");
        String own = browser.eval(plate("pl:0")).asString();
        assertTrue(!own.isBlank() && !own.startsWith("Player"), "the bot's name over it: " + own);
        JsonNode npc = awaitFigure("t => t.kind === 'npc' && !t.ghost", middle(".bl-map"));
        String key = npc.get("key").asString();
        await(plate(key) + " !== ''");
        String name = browser.eval(plate(key)).asString();
        assertTrue(!name.contains("·") && !name.contains("#"), "an NPC's plate, its name alone: " + name);
        String quoted = "'" + name.replace("\\", "\\\\").replace("'", "\\'") + "'";

        // Killed, its ghost's plate counts its respawn down, a tick a step, and holds while paused.
        menuAt(npc);
        choose("Kill");
        awaitFigure("t => t.ghost && t.key === '" + key + "'", npc);
        await(plate(key) + ".startsWith(" + quoted + " + ' · ')");
        int first = respawnTicks(key);
        browser.screenshot(SHOTS.resolve("ghost-countdown.png"));
        Thread.sleep(1500);
        assertEquals(first, respawnTicks(key), "paused, the countdown holds");
        int left = first;
        int steps = 0;
        while (browser.eval(plate(key) + ".includes(' · ')").asBoolean()) {
            assertTrue(steps++ < first + 10, "respawned within its countdown: " + left + " left after " + steps + " steps");
            int was = left;
            browser.click(STEP + ".click()");
            await("!" + plate(key) + ".includes(' · ') || (" + ticksOf(key) + ") < " + was);
            if (browser.eval(plate(key) + ".includes(' · ')").asBoolean()) {
                left = respawnTicks(key);
                assertEquals(was - 1, left, "a step, a tick off the countdown");
            }
        }
        awaitFigure("t => !t.ghost && t.key === '" + key + "'", npc);
        assertEquals(name, browser.eval(plate(key)).asString(), "respawned, its name alone again");
        browser.screenshot(SHOTS.resolve("ghost-respawned.png"));

        // Force spawn clears the countdown at once.
        menuAt(awaitFigure("t => !t.ghost && t.key === '" + key + "'", npc));
        choose("Kill");
        JsonNode ghost = awaitFigure("t => t.ghost && t.key === '" + key + "'", npc);
        await(plate(key) + ".includes(' · ')");
        menuAt(ghost);
        choose("Force spawn");
        await(plate(key) + " === " + quoted);
        browser.screenshot(SHOTS.resolve("ghost-force-spawned.png"));
    }
}
