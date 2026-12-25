package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.FeedWorld;
import fastrsc.server.feed.TapWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.Shop;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.MenuHandler;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Items;
import fastrsc.server.player.Shops;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Outbound;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The map's stock game GUI (docs/2026-12-09-map-client.md §13) in a headless Chromium against the website over a real
 * database ({@link WebFixture}), a Moderator signed in watching their own character, who plays in an in-process world
 * ({@link TapWorld}) behind the JVM endpoint's owner taps, its row in the world feed under its index: the canvas shows
 * for the character picked; hovering the inventory's, the stats' and the magic's icons opens each panel, drawn, and
 * leaving its box closes it; {@code B} opens the bank's memory, {@code /} and typing filter it, Escape closes it; the
 * bank, a shop, a trade's offer and confirm screens, a duel's and the option menu open and close as the character's own
 * stream delivers their packets. At a phone's size with touch, a tap on the inventory's icon opens it and a tap over the
 * map, off the panel, closes it. Run by {@code :web:browserTest}, which needs a Chromium ({@link Chromium}); each step's capture is in
 * {@code web/build/browser/stock-gui/}.
 */
@Tag("browser")
class StockGuiBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("stock-gui");
    /** Kestrel's own character, which the page's own stream is asked for by name. */
    static final String NAME = "Kestrel";
    /** The character's index in the world, and so its key in the feed: staff are sent the feed's keys. */
    static final int INDEX = 5;
    private static final int X = 122;
    private static final int Y = 648;
    private static final int CUSTOM = 10010;
    private static final int TICK_MS = 400;
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
    private static final int COINS = 10;
    private static final int ARROWS = 11;
    private static final int IRON_AXE = 12;
    private static final int LOGS = 14;
    private static final int LOBSTER = 373;

    private static final String GUI = "document.querySelector('.r-stock canvas[data-control=stock-gui]')";
    /** In the page: a hash of every pixel of the GUI's canvas. */
    private static final String PIXELS = "(c => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;"
            + " let s = 0; for (let i = 0; i < d.length; i++) s = (s * 31 + d[i]) | 0; return s; })(" + GUI + ")";

    @TempDir
    Path dir;

    private WebFixture f;
    private Chromium browser;
    private @Nullable FakeWorlds worlds;
    private Game game;

    @AfterEach
    void down() {
        if (browser != null) {
            browser.close();
        }
        if (game != null) {
            game.close();
        }
        if (worlds != null) {
            worlds.close();
        }
        if (f != null) {
            f.close();
        }
    }

    @Test
    void theBarFollowsThePointerAndTheScreensTheCharactersPackets() throws Exception {
        worlds = new FakeWorlds(() -> f);
        game = new Game(worlds, "radium-1", "radium");
        f = WebFixture.gameData(dir, "map.link_origin = " + worlds.origin());
        f.query("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link) SELECT 1, id, '1', 1, true,"
                + " now() + interval '1 hour', now(), 'radium-1' FROM realms WHERE name = 'radium' ON CONFLICT (number) DO UPDATE"
                + " SET up = true, instance = 1, heartbeat = excluded.heartbeat, link = excluded.link RETURNING number");
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        f.signIn(browser, site, NAME, "/news");
        String map = site + "/map?world=1&pl=" + INDEX + "&follow=1";

        // The character picked: the canvas, its client pixels each data-scale device pixels.
        browser.navigate(map);
        until(GUI + "?.dataset.scale != null");
        assertTrue(browser.eval("(c => Math.abs(c.getBoundingClientRect().width / c.width"
                + " - Number(c.dataset.scale) / devicePixelRatio) < 1e-6)(" + GUI + ")").asBoolean(), "data-scale");
        assertEquals("", tab());
        assertEquals("", screen());
        shot("bar");

        // Hovering an icon opens its panel, drawn; leaving the panel's box closes it.
        hover("w - 19", "19");
        until(opens("inventory"));
        assertTrue(inked("w - 248", "40", "w - 3", "240") > 0.5, "the inventory drawn");
        shot("inventory");
        hover("20", "Math.floor(h / 2)");
        until(opens(""));
        assertEquals(0.0, inked("w - 248", "40", "w - 3", "240"), "nothing drawn where the inventory was");
        hover("w - 85", "19");
        until(opens("stats"));
        assertTrue(inked("w - 199", "40", "w - 3", "300") > 0.5, "the stats drawn");
        shot("stats");
        hover("20", "Math.floor(h / 2)");
        until(opens(""));
        hover("w - 118", "19");
        until(opens("magic"));
        assertTrue(inked("w - 199", "40", "w - 3", "230") > 0.5, "the magic drawn");
        shot("magic");
        hover("20", "Math.floor(h / 2)");
        until(opens(""));

        // B: the bank's memory, once the character's holdings came; / and typing dim what does not match.
        browser.eval("document.activeElement?.blur?.()");
        long end = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
        while (!screen().equals("bank-memory")) {
            assertTrue(System.nanoTime() < end, "B never opened the bank's memory");
            key("b");
            for (int i = 0; i < 10 && !screen().equals("bank-memory"); i++) {
                browser.eval("new Promise(r => setTimeout(r, 100))");
            }
        }
        assertTrue(inked("w / 2 - 50", "h / 2 - 25", "w / 2 + 50", "h / 2 + 25") > 0.3, "the bank drawn");
        shot("bank-memory");
        browser.eval("window.__pixels = " + PIXELS);
        key("/");
        for (String c : List.of("l", "o", "b")) {
            key(c);
        }
        until(PIXELS + " !== window.__pixels");
        assertEquals("bank-memory", screen(), "typing kept the bank open");
        shot("bank-memory-search");
        key("Escape");
        key("Escape");
        until(shows(""));
        key("b");
        until(shows("bank-memory"));
        key("b");
        until(shows(""));

        // The screens, opened and closed by the packets of the character's own stream.
        Game g = game;
        Player o = g.self;
        g.act(() -> {
            o.accessingBank = true;
            o.send(Items.bankOpen(g.w.world, o, o.bank));
        });
        screen("bank", true);
        g.act(() -> {
            o.accessingBank = false;
            o.send(new Outbound.Built(203, new byte[0]));
        });
        until(shows(""));
        g.act(() -> {
            o.shop = g.shop;
            o.send(Shops.shopOpen(g.w.world, o, g.shop));
        });
        screen("shop", true);
        g.act(() -> {
            o.shop = null;
            o.send(new Outbound.Built(137, new byte[0]));
        });
        until(shows(""));
        g.act(() -> {
            g.tradeBetween();
            o.send(new Outbound.TradeWindow(g.pal.index));
            g.pal.trade.offer.add(new Item(LOGS, 1, false, false));
            o.trade.offer.add(new Item(COINS, 100, false, false));
            o.send(new Outbound.TradeItems(g.offered(g.pal.trade.offer), shown(o.trade.offer), g.notes()));
        });
        screen("trade-offer", true);
        g.act(() -> {
            g.pal.trade.accepted = true;
            o.trade.accepted = true;
            o.send(new Outbound.TradeAccept(true, true));
            o.send(new Outbound.TradeAccept(false, true));
            o.send(new Outbound.TradeConfirm(g.pal.username, shown(g.pal.trade.offer), g.notes(), shown(o.trade.offer), g.notes()));
        });
        screen("trade-confirm", true);
        g.act(o.trade::resetAll);
        until(shows(""));
        g.act(() -> {
            g.duelBetween();
            o.send(new Outbound.DuelWindow(g.pal.index));
            g.pal.duel.offer.add(new Item(LOBSTER, 2, true, false));
            o.send(new Outbound.DuelOpponentItems(g.offered(g.pal.duel.offer), g.notes()));
            o.duel.options[0] = true;
            o.send(new Outbound.DuelSettings(o.duel.options.clone()));
        });
        screen("duel-offer", true);
        g.act(() -> {
            o.duel.offer.add(new Item(COINS, 25, false, false));
            g.pal.duel.accepted = true;
            o.duel.accepted = true;
            o.send(new Outbound.DuelAccept(true, true));
            o.send(new Outbound.DuelAccept(false, true));
            o.send(new Outbound.DuelConfirm(g.pal.username, shown(g.pal.duel.offer), shown(o.duel.offer), g.notes(),
                    o.duel.options.clone()));
        });
        screen("duel-confirm", true);
        g.act(o.duel::resetAll);
        until(shows(""));
        g.act(() -> {
            o.menuHandler = menu("Talk", "Trade", "Leave");
            o.send(new Outbound.Menu(List.of(o.menuHandler.getOptions())));
        });
        screen("menu", false);
        assertTrue(inked("0", "0", "80", "50") > 0, "the option menu's lines drawn");
        g.act(() -> {
            o.menuHandler = null;
            o.send(new Outbound.Built(252, new byte[0]));
        });
        until(shows(""));

        // A phone with touch: a tap on the inventory's icon opens it and it stays open as the finger lifts; a tap over
        // the map, off the panel, closes it.
        browser.viewport(390, 844, true);
        browser.send("Emulation.setTouchEmulationEnabled", Map.of("enabled", true, "maxTouchPoints", 5));
        browser.navigate(map);
        until(GUI + "?.dataset.scale != null");
        // Each a tap, lifted at once: a press held 250 ms is the right button, whose lift off the menu puts it down.
        tap(point("w - 19", "19"));
        until(opens("inventory"));
        browser.eval("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))");
        assertEquals("inventory", tab(), "the panel open after the lift");
        assertTrue(inked("w - 248", "40", "w - 3", "240") > 0.5, "the inventory drawn");
        shot("phone-inventory");
        tap(point("10", "Math.floor(h / 2)"));
        until(opens(""));
        shot("phone-closed");
        game.checked();
    }

    /** Waits for {@code expression} in the page, with the world's failure, if it failed, beside a timeout. */
    private void until(String expression) throws Exception {
        try {
            browser.waitFor(expression);
        } catch (AssertionError e) {
            Throwable t = game.failed.get();
            if (t != null) {
                e.addSuppressed(t);
            }
            throw e;
        }
    }

    private static String opens(String tab) {
        return GUI + "?.dataset.tab === '" + tab + "'";
    }

    private static String shows(String screen) {
        return GUI + "?.dataset.screen === '" + screen + "'";
    }

    private String tab() throws Exception {
        return browser.eval(GUI + ".dataset.tab").asString();
    }

    private String screen() throws Exception {
        return browser.eval(GUI + ".dataset.screen ?? ''").asString();
    }

    /** Waits for {@code screen} alone to show, then captures it; {@code centred}, its middle drawn. */
    private void screen(String screen, boolean centred) throws Exception {
        until(shows(screen));
        if (centred) {
            assertTrue(inked("w / 2 - 50", "h / 2 - 25", "w / 2 + 50", "h / 2 + 25") > 0.3, screen + " drawn");
        }
        shot(screen);
    }

    /** The page's point of the GUI's client pixel at ({@code x}, {@code y}), each in terms of its width {@code w} and height {@code h}. */
    private double[] point(String x, String y) throws Exception {
        JsonNode p = browser.eval("(c => { const w = c.width, h = c.height, r = c.getBoundingClientRect(),"
                + " k = r.width / w; return [r.left + ((" + x + ") + 0.5) * k, r.top + ((" + y + ") + 0.5) * k]; })(" + GUI + ")");
        return new double[] {p.get(0).asDouble(), p.get(1).asDouble()};
    }

    /** The mouse moved onto the GUI's client pixel at ({@code x}, {@code y}). */
    private void hover(String x, String y) throws Exception {
        double[] p = point(x, y);
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", p[0], "y", p[1]));
    }

    /** A finger on the page's point {@code at}, lifted at once. */
    private void tap(double[] at) throws Exception {
        browser.send("Input.dispatchTouchEvent", Map.of("type", "touchStart", "touchPoints", List.of(Map.of("x", at[0], "y", at[1]))));
        browser.send("Input.dispatchTouchEvent", Map.of("type", "touchEnd", "touchPoints", List.of()));
    }

    /** {@code key} pressed and let go, as a keyboard does. */
    private void key(String key) throws Exception {
        Map<String, Object> down = new LinkedHashMap<>(Map.of("type", "keyDown", "key", key));
        if (key.length() == 1) {
            down.put("text", key);
        } else if (key.equals("Escape")) {
            down.put("code", "Escape");
            down.put("windowsVirtualKeyCode", 27);
        }
        browser.send("Input.dispatchKeyEvent", down);
        Map<String, Object> up = new LinkedHashMap<>(down);
        up.put("type", "keyUp");
        up.remove("text");
        browser.send("Input.dispatchKeyEvent", up);
    }

    /** The share of the GUI's client pixels in the box from ({@code x0}, {@code y0}) to ({@code x1}, {@code y1}) drawn. */
    private double inked(String x0, String y0, String x1, String y1) throws Exception {
        return browser.eval("(c => { const w = c.width, h = c.height;"
                + " const x0 = Math.max(0, Math.floor(" + x0 + ")), y0 = Math.max(0, Math.floor(" + y0 + "));"
                + " const x1 = Math.min(w, Math.floor(" + x1 + ")), y1 = Math.min(h, Math.floor(" + y1 + "));"
                + " const d = c.getContext('2d').getImageData(x0, y0, x1 - x0, y1 - y0).data; let n = 0;"
                + " for (let i = 3; i < d.length; i += 4) if (d[i] > 0) n++; return n / (d.length / 4); })(" + GUI + ")")
                .asDouble();
    }

    private void shot(String name) throws Exception {
        browser.screenshot(SHOTS.resolve(name + ".png"));
    }

    private static List<Outbound.Offered> shown(List<Item> offer) {
        List<Outbound.Offered> out = new ArrayList<>();
        for (Item i : offer) {
            out.add(new Outbound.Offered(i.id, i.amount, i.noted));
        }
        return out;
    }

    private static MenuHandler menu(String... options) {
        return new MenuHandler() {
            @Override
            public String[] getOptions() {
                return options.clone();
            }

            @Override
            public String getOption(int index) {
                return options[index];
            }

            @Override
            public void handleReply(int option, String reply) {}
        };
    }

    /**
     * The world the character plays in, ticked every {@link #TICK_MS} on a thread of its own as the game thread ticks
     * one, its owner taps the endpoint's; and world 1's feed on the endpoint, the character's row in it on the tile it
     * stands on, its holdings sent when the map watches it. A test's change of the world is made on that thread between
     * ticks ({@link #act}).
     */
    static final class Game implements AutoCloseable {

        final TapWorld w;
        final Player self;
        /** Who the character trades and duels with. */
        final Player pal;
        final Shop shop = new Shop(true, 3000, 130, 40, 2, new Shop.Stock(LOGS, 10), new Shop.Stock(IRON_AXE, 2),
                new Shop.Stock(ARROWS, 300));
        final AtomicReference<@Nullable Throwable> failed = new AtomicReference<>();
        private final FakeWorlds worlds;
        private final String link;
        private final String realm;
        private final AtomicReference<Set<Long>> asked = new AtomicReference<>(Set.of());
        private Set<Long> answered = Set.of();
        private long tick = System.currentTimeMillis() / TICK_MS;
        private final ScheduledExecutorService thread = Executors.newSingleThreadScheduledExecutor(
                r -> Thread.ofPlatform().daemon().name("stock gui world").unstarted(r));

        /** The world on {@code worlds}' endpoint {@code link} of {@code realm}. */
        Game(FakeWorlds worlds, String link, String realm) throws Exception {
            this.worlds = worlds;
            this.link = link;
            this.realm = realm;
            w = new TapWorld("uranium.conf");
            self = w.join(NAME, INDEX, X, Y, CUSTOM);
            // The limits a custom client's login sends, past which an item is shown as a placeholder.
            self.profile = ClientProfile.of(CUSTOM, new ClientProfile.LoginLimits(5000, 5000, 5000, 5000, 5000, 100, false), false);
            pal = w.join("Pal", INDEX + 1, X + 2, Y, CUSTOM);
            self.inventory.add(new Item(COINS, 1_000, false, false));
            self.inventory.add(new Item(IRON_AXE, 1, false, false));
            self.inventory.add(new Item(LOBSTER, 1, false, false));
            self.bank.add(new Item(COINS, 5_000, false, false));
            self.bank.add(new Item(LOGS, 20, false, false));
            self.bank.add(new Item(ARROWS, 40_000, false, false));
            self.bank.add(new Item(LOBSTER, 85, false, false));
            worlds.tap(link, realm, w.taps);
            worlds.world(link, realm, 1);
            worlds.askWith(link, realm, 1, asked::set);
            publish(frame("hello", Map.of("world", 1, "realm", "radium", "name", "1", "interval", 1,
                    "tickMs", TICK_MS, "columns", FeedWorld.COLUMNS)));
            Map<String, Object> full = new LinkedHashMap<>();
            full.put("tick", tick);
            full.put("full", true);
            for (String cls : FeedWorld.CLASSES) {
                full.put(cls, Map.of("u", cls.equals("players") ? List.of(row()) : List.of()));
            }
            publish(frame("tick", full));
            thread.scheduleAtFixedRate(this::tick, TICK_MS, TICK_MS, TimeUnit.MILLISECONDS);
        }

        /** {@code frame} applied to world 1 and sent to its viewers. */
        private void publish(JsonNode frame) {
            try {
                worlds.publish(link, realm, 1, frame);
            } catch (Exception e) {
                throw new IllegalStateException("world 1's frame", e);
            }
        }

        /** The character's feed row, by the feed's columns. */
        private static List<@Nullable Object> row() {
            Map<String, Object> v = new LinkedHashMap<>();
            v.put("key", INDEX);
            v.put("id", 0);
            v.put("x", X);
            v.put("z", Y);
            v.put("name", NAME);
            v.put("dir", 4);
            v.put("hp", 10);
            v.put("maxHp", 10);
            v.put("combatLvl", 3);
            v.put("appearance", LOOK);
            v.put("group|amount", 10);
            List<@Nullable Object> out = new ArrayList<>();
            for (String c : FeedWorld.COLUMNS) {
                out.add(v.get(c));
            }
            return out;
        }

        private static JsonNode frame(String event, Map<String, ?> d) {
            return WebFixture.MAPPER.valueToTree(Map.of("e", event, "d", d));
        }

        /** The world's tick, then the feed's, with the character's holdings when the map watches it anew. */
        private void tick() {
            try {
                w.tick();
                tick++;
                publish(frame("tick", Map.of("tick", tick)));
                Set<Long> want = asked.get();
                if (!want.equals(answered)) {
                    answered = want;
                    if (want.contains((long) INDEX)) {
                        Map<String, Object> d = Map.of("key", INDEX, "name", NAME,
                                "inv", List.of(List.of(COINS, 1_000, 0), List.of(IRON_AXE, 1, 0), List.of(LOBSTER, 1, 0)),
                                "bank", List.of(List.of(COINS, 250_000, 0), List.of(LOBSTER, 85, 0), List.of(LOGS, 20, 0),
                                        List.of(ARROWS, 40_000, 0), List.of(IRON_AXE, 2, 0)));
                        publish(frame("details", Map.of("tick", tick, "players", List.of(d))));
                    }
                }
            } catch (Throwable t) {
                failed.compareAndSet(null, t);
                throw t;
            }
        }

        /** {@code change} made on the world's thread, between ticks: the next tick's flush sends what it sent. */
        void act(Runnable change) throws Exception {
            checked();
            thread.submit(change).get(10, TimeUnit.SECONDS);
        }

        /** Throws the world's failure, if its tick failed. */
        void checked() {
            Throwable t = failed.get();
            if (t != null) {
                throw new AssertionError("the world's tick failed", t);
            }
        }

        boolean notes() {
            return w.world.config.bank().wantBankNotes();
        }

        void tradeBetween() {
            self.trade.recipient = pal;
            self.trade.active = true;
            pal.trade.recipient = self;
            pal.trade.active = true;
        }

        void duelBetween() {
            self.duel.recipient = pal;
            self.duel.active = true;
            pal.duel.recipient = self;
            pal.duel.active = true;
        }

        /** The other side's offer as the character is shown it. */
        List<Outbound.Offered> offered(List<Item> offer) {
            List<Outbound.Offered> out = new ArrayList<>();
            for (Item i : offer) {
                out.add(new Outbound.Offered(WorldEntry.safeItemId(w.world, self, i.id, i.noted), i.amount, i.noted));
            }
            return out;
        }

        @Override
        public void close() {
            thread.shutdownNow();
            try {
                thread.awaitTermination(5, TimeUnit.SECONDS);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
            w.taps.close();
        }
    }
}
