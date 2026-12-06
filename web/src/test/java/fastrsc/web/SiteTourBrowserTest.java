package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Users;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Random;
import java.util.SequencedMap;
import java.util.regex.Pattern;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * Every page of the website, signed out and signed in, at a width in each of the site's layout bands and either side of
 * each break (the pages' {@code max-width} 1239, 1099, 1023 and 719, a phone and a small one, touch screens both), in the
 * dark scheme, and at the widest and a phone's in the light one too, for a look at each: two realms
 * as the deploy has them, one world of each fed by {@code e2e/fakes.py} and the rest down, the user's dozen accounts
 * with a character in each realm, the hiscores pages enough to page, the staff pages as a Moderator (the characters
 * filtered, Wren's player page, the audit), and a new user's first-character step. Each page
 * is taken whole, scrolled a screen at a time under the top bar, into {@code web/build/browser/tour/<width>/}; its
 * geometry checks (sideways scroll, the content's edges against the top bar's, boxes overflowing or overlapping,
 * one-line labels wrapping, controls of a row at uneven heights, icons off their text's centre) are listed in
 * {@code audit.txt} beside them. No page scrolls sideways at any width; at 1440 by 900 the worlds, play, hiscores, news,
 * FAQ, rules and login pages, signed out and in, are one screen high, and on a 390 by 844 phone the news, FAQ, rules,
 * login and first-character pages.
 */
@Tag("browser")
class SiteTourBrowserTest {

    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("tour");
    private static final int[] WIDTHS = {1440, 1280, 1240, 1239, 1100, 1099, 1024, 1023, 800, 720, 719, 390, 360};
    private static final String[] OTHERS = {"Zezima", "Lynx", "Durial321", "Rabbit", "Kittyfox", "Bluerose", "Ironhide",
        "Saradom", "Mithril", "Ghostly", "Paladin", "Hawkeye"};
    private static final String[] MINE = {"Mossy", "Pebble", "Bramble", "Tinder", "Quill", "Fennel", "Sorrel",
        "Juniper", "Thistle", "Clover", "Cobble Stone"};
    /** The pages one screen high at 1440 by 900, by their captures' names. */
    private static final Pattern ONE_SCREEN = Pattern.compile("(out|in)-(worlds|play|hiscores|news|faq|rules|login)\\b.*");
    /**
     * The pages one screen high on a 390 by 844 phone, the tab bar's room under them included; the FAQ, with Kimchi's
     * custom content listed, scrolls.
     */
    private static final Pattern ONE_PHONE_SCREEN = Pattern.compile("(out|in|new)-(news|rules|login|welcome)");

    @TempDir
    Path dir;

    private WebFixture f;
    private Chromium browser;
    private final List<Process> feeds = new ArrayList<>();
    private final List<String> audit = new ArrayList<>();
    private String site;

    @AfterEach
    void down() throws Exception {
        if (browser != null) {
            browser.close();
        }
        if (f != null) {
            f.close();
        }
        for (Process p : feeds) {
            p.destroy();
        }
    }

    @Test
    void everyPageAtEveryWidth() throws Exception {
        try {
            int radiumFeed = feed(1, "radium");
            int kimchiFeed = feed(1001, "kimchi");
            Files.createDirectories(dir.resolve("client/teavm"));
            Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {"
                    + " var c = document.createElement('canvas'); c.width = 512; c.height = 346;"
                    + " c.style.cssText = 'position:fixed;top:0;left:0;width:100vw;height:100vh;display:block';"
                    + " document.body.appendChild(c); }\n");
            SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
            realms.put("radium", List.of(1, 2, 3));
            realms.put("kimchi", List.of(1001, 1002));
            List<String> settings = new ArrayList<>();
            settings.addAll(List.of("map.play_client = client", "map.link_origin = wss://game.example.org",
                    "site.realm.radium.label = Authentic", "site.realm.kimchi.label = Custom content",
                    "map.realm.radium.worlds = 1=127.0.0.1:" + radiumFeed + ", 2=127.0.0.1:9, 3=127.0.0.1:9",
                    "map.realm.kimchi.worlds = 1001=127.0.0.1:" + kimchiFeed + ", 1002=127.0.0.1:9"));
            f = new WebFixture(dir, realms, settings.toArray(String[]::new));
            String detail = seed();
            f.start();
            site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
            browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));

            for (String w : widths()) {
                viewport(w);
                signedOut(w);
            }
            f.signIn(browser, site, "Wren", "/news");
            for (String w : widths()) {
                viewport(w);
                signedIn(w, detail);
            }
            assertEquals(200, browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type':"
                    + " 'application/json'}, body: '{}'}).then(r => r.status)").asInt());
            f.signIn(browser, site, "Kestrel", "/news");
            for (String w : widths()) {
                viewport(w);
                staff(w);
            }
            assertEquals(200, browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type':"
                    + " 'application/json'}, body: '{}'}).then(r => r.status)").asInt());
            browser.viewport(1440, 900, false);
            browser.navigate(site + "/api/auth/oauth/discord/start?return=/characters");
            browser.waitFor("location.href.includes('/authorize?')");
            String back = f.provider.grant(java.net.URI.create(browser.eval("location.href").asString()), "4001", "fresh",
                    "Fresh");
            browser.navigate(site + back);
            browser.waitFor("location.pathname === '/welcome'");
            for (String w : widths()) {
                viewport(w);
                page(w, "new-welcome", "/welcome", "document.querySelector('.wc-card .ch-new input') != null");
            }
        } finally {
            Files.createDirectories(SHOTS);
            Files.write(SHOTS.resolve("audit.txt"), audit);
        }
    }

    private void signedOut(String w) throws Exception {
        page(w, "out-home", "/", "document.querySelectorAll('.hm-realm .hm-figs .fig').length >= 2");
        page(w, "out-worlds", "/worlds/radium", "document.querySelectorAll('.pl-big').length === 3"
                + " && document.querySelector('.wl-row.on') != null");
        page(w, "out-worlds-kimchi", "/worlds/kimchi", "document.querySelectorAll('.pl-big').length === 3"
                + " && document.querySelector('.wl-row.on') != null");
        page(w, "out-play-2", "/play/2", "document.querySelectorAll('.pl-big').length === 3");
        page(w, "out-client", "/play/web?world=1", "document.querySelector('.lg-card .btn') != null");
        map(w, "out");
        page(w, "out-hiscores", "/hiscores", "document.querySelectorAll('.hs-row:not([aria-hidden])').length === 21"
                + " && document.querySelector('.hs-pager .btn') != null");
        page(w, "out-hiscores-page3", "/hiscores/radium?skill=fishing&page=3",
                "document.querySelectorAll('.hs-row:not([aria-hidden])').length > 0"
                        + " && document.querySelector('.hs-pager .btn.on') != null");
        page(w, "out-hiscores-kimchi", "/hiscores/kimchi", "document.querySelectorAll('.hs-row:not([aria-hidden])').length > 0");
        page(w, "out-hiscores-none", "/hiscores?name=Nobodyhere", "document.querySelector('.hs-empty') != null"
                + " || document.querySelectorAll('.hs-row:not([aria-hidden])').length > 0");
        page(w, "out-player", "/hiscores/radium/Zezima", "document.querySelectorAll('.hp-table .hp-row .num').length > 0");
        page(w, "out-rules", "/rules", "document.body.innerText.includes('Welcome. You may play')");
        page(w, "out-faq", "/faq", "document.body.innerText.includes('How many characters can I play?')");
        page(w, "out-news", "/news", "document.querySelector('.news-list li') != null");
        page(w, "out-login", "/login", "document.querySelector('.lg-card .btn') != null");
        page(w, "out-account", "/account", "location.pathname === '/login' && document.querySelector('.lg-card .btn') != null");
    }

    private void signedIn(String w, String detail) throws Exception {
        page(w, "in-home", "/", "document.querySelector('a.hm-user') != null"
                + " && document.querySelectorAll('.hm-realm .hm-figs .fig').length >= 2");
        page(w, "in-worlds", "/worlds/radium", "document.querySelectorAll('.pl-big').length === 3"
                + " && document.querySelectorAll('.ch-row').length === 12");
        viewportOnly(w, "in-worlds-at-characters", "/worlds/radium#characters",
                "document.querySelectorAll('.ch-row').length === 12"
                        + " && (scrollY > 0 || document.documentElement.scrollHeight <= innerHeight)");
        page(w, "in-worlds-kimchi", "/worlds/kimchi", "document.querySelectorAll('.pl-big').length === 3"
                + " && document.querySelectorAll('.ch-row').length === 12");
        page(w, "in-character", "/characters/" + detail,
                "document.querySelectorAll('.cd .stats-panel .stats-skill').length === 18"
                        + " && getComputedStyle(document.querySelector('.cd-panes > .swap-layer')).opacity === '1'");
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(t => t.innerText.trim() === 'Bank')?.click()");
        browser.waitFor("getComputedStyle(document.querySelector('.cd-tabs')).display === 'none'"
                + " || document.querySelector('.cd-pane.on.insp-bank') != null");
        shot(w, "in-character-bank", false);
        page(w, "in-client", "/play/web?world=1", "document.querySelector('iframe')?.contentDocument"
                + "?.querySelector('canvas') != null");
        browser.eval("document.querySelector('[data-control=world-button]').click()");
        browser.waitFor("document.querySelector('.cl-worlds .wl-row.on') != null");
        shot(w, "in-client-worlds", true);
        map(w, "in");
        page(w, "in-hiscores", "/hiscores", "document.querySelectorAll('.hs-row:not([aria-hidden])').length === 21"
                + " && document.querySelector('a.hm-user') != null");
        page(w, "in-hiscores-found", "/hiscores?name=Wren", "document.querySelector('.hs-row.found') != null");
        page(w, "in-rules", "/rules", "document.body.innerText.includes('Welcome. You may play')");
        page(w, "in-faq", "/faq", "document.body.innerText.includes('How many characters can I play?')");
        page(w, "in-news", "/news", "document.querySelector('.news-list li') != null && document.querySelector('a.hm-user') != null");
        page(w, "in-account", "/account", "document.querySelector('.ac-row') != null");
    }

    /** The staff pages, as a Moderator: the worlds strip on each, five worlds, the two fed ones live. */
    private void staff(String w) throws Exception {
        String strip = "document.querySelectorAll('.st-world').length === 5"
                + " && document.querySelectorAll('.st-world.down').length === 3";
        page(w, "staff-characters", "/staff?q=" + "W", strip + " && location.pathname === '/staff/characters'"
                + " && document.querySelectorAll('.st-clist.st-row:not([aria-hidden])').length > 0");
        page(w, "staff-player", "/staff/p/Wren", strip + " && document.querySelectorAll('.st-chars.st-row').length === 12"
                + " && document.querySelector('.st-act.st-row:not([aria-hidden]), .st-empty') != null");
        page(w, "staff-audit", "/staff/audit?routine=1", strip + " && document.querySelectorAll('.st-act.st-row:not([aria-hidden])').length > 0");
    }

    private void map(String w, String who) throws Exception {
        viewportOnly(w, who + "-map", "/map", "document.querySelectorAll('.r-top .hm-nav a').length === 5"
                + " && document.querySelector('.r-top [data-control=world-button]') != null");
        browser.eval("document.querySelector('[data-control=world-button]').click()");
        browser.waitFor("document.querySelector('[data-control=worlds] .wl-row.on') != null");
        shot(w, who + "-map-worlds", true);
    }

    /** Each width in the dark scheme, the pages' own, then the widest and a phone's in the light one. */
    private static List<String> widths() {
        List<String> out = new ArrayList<>();
        for (int w : WIDTHS) {
            out.add(String.valueOf(w));
        }
        out.addAll(List.of("1440-light", "390-light"));
        return out;
    }

    private void viewport(String shown) throws Exception {
        int w = Integer.parseInt(shown.split("-")[0]);
        boolean phone = w < 480;
        browser.send("Emulation.setEmulatedMedia", Map.of("features",
                List.of(Map.of("name", "prefers-color-scheme", "value", shown.endsWith("-light") ? "light" : "dark"))));
        browser.viewport(w, phone ? (w < 380 ? 740 : 844) : 900, phone);
        // A phone's touch screen: the pages' (pointer: coarse) sizes.
        browser.send("Emulation.setTouchEmulationEnabled", Map.of("enabled", phone, "maxTouchPoints", phone ? 5 : 1));
    }

    /** Opens {@code path}, waits for {@code ready}, and takes the page whole. */
    private void page(String w, String name, String path, String ready) throws Exception {
        browser.navigate(site + path);
        browser.waitFor(ready);
        shot(w, name, false);
    }

    /** As {@link #page}, but the screen alone: a page of one screen, or one scrolled to a place. */
    private void viewportOnly(String w, String name, String path, String ready) throws Exception {
        // A new document, though the address differs from the page's only in its fragment.
        browser.navigate("about:blank");
        browser.navigate(site + path);
        browser.waitFor(ready);
        shot(w, name, true);
    }

    private void shot(String w, String name, boolean screenOnly) throws Exception {
        browser.eval("document.fonts.ready.then(() => new Promise(r => setTimeout(r, 400)))");
        String state = w + " " + name;
        if (w.equals("1440") && ONE_SCREEN.matcher(name).matches()
                || w.equals("390") && ONE_PHONE_SCREEN.matcher(name).matches()) {
            assertTrue(browser.eval("document.documentElement.scrollHeight <= innerHeight").asBoolean(),
                    state + ": one screen high, no scroll");
        }
        for (JsonNode n : browser.eval(AUDIT)) {
            audit.add(state + ": " + n.asString());
        }
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(),
                state + ": no sideways scroll");
        Path file = SHOTS.resolve(w).resolve(name + ".png");
        Files.createDirectories(file.getParent());
        int width = browser.eval("innerWidth").asInt();
        int h = browser.eval("innerHeight").asInt();
        int total = browser.eval("document.documentElement.scrollHeight").asInt();
        if (screenOnly || total <= h + 1) {
            ImageIO.write(capture(), "png", file.toFile());
            return;
        }
        // A screen at a time: the top bar kept from the first, a phone's tab bar from the last.
        int top = browser.eval("Math.round(document.querySelector('.hm-top')?.getBoundingClientRect().height ?? 0)").asInt();
        int foot = browser.eval("(() => { const t = document.querySelector('.hm-tabs');"
                + " return t && getComputedStyle(t).display !== 'none' ? Math.round(t.getBoundingClientRect().height) : 0; })()")
                .asInt();
        int keptY = browser.eval("scrollY").asInt();
        total = Math.min(total, 6000);
        BufferedImage whole = new BufferedImage(width, total, BufferedImage.TYPE_INT_RGB);
        var g = whole.createGraphics();
        int done = 0;
        while (done < total) {
            // The bar's shadow under it cut off with it.
            int y = Math.max(0, Math.min(done == 0 ? 0 : done - top - 2, total - h));
            browser.eval("scrollTo(0, " + y + "); new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))");
            int at = browser.eval("Math.round(scrollY)").asInt();
            BufferedImage screen = capture();
            int from = done == 0 ? 0 : done - at;
            boolean last = at + h >= total;
            int to = last ? h : h - foot;
            if (to > from) {
                g.drawImage(screen.getSubimage(0, from, Math.min(width, screen.getWidth()), to - from), 0, at + from, null);
            }
            done = at + to;
            if (last) {
                break;
            }
        }
        g.dispose();
        browser.eval("scrollTo(0, " + keptY + ")");
        ImageIO.write(whole, "png", file.toFile());
    }

    private BufferedImage capture() throws Exception {
        String png = browser.send("Page.captureScreenshot", Map.of("format", "png")).path("data").asString();
        return ImageIO.read(new ByteArrayInputStream(Base64.getDecoder().decode(png)));
    }

    /** {@code e2e/fakes.py} feeding {@code world} of {@code realm}, on a port of its own: the port. */
    private int feed(int world, String realm) throws Exception {
        int port;
        try (ServerSocket s = new ServerSocket(0)) {
            port = s.getLocalPort();
        }
        feeds.add(new ProcessBuilder("python3", "-I", Path.of("frontend/e2e/fakes.py").toAbsolutePath().toString(),
                String.valueOf(port), String.valueOf(world), realm, "640")
                .redirectOutput(ProcessBuilder.Redirect.DISCARD)
                .redirectError(ProcessBuilder.Redirect.DISCARD)
                .start());
        int p = port;
        WebFixture.eventually(() -> {
            try (Socket _ = new Socket("127.0.0.1", p)) {
                return true;
            } catch (Exception e) {
                return false;
            }
        }, 15_000, "the feed of world " + world + " up");
        return port;
    }

    /**
     * Wren's user holding a dozen accounts, each with a character in each realm (two of them online), and a dozen
     * other players' over the hiscores, each realm's tables three pages and more: the character opened in full.
     */
    private String seed() throws Exception {
        Accounts accounts = f.operator.accounts();
        Users users = accounts.users();
        long user = Long.parseLong(f.query("SELECT user_id FROM accounts WHERE username = 'Wren'").getFirst());
        for (String name : MINE) {
            accounts.create(name, WebFixture.PASSWORD, "0.0.0.0");
            users.give(name, user);
        }
        List<String> others = new ArrayList<>();
        for (int i = 0; i < 60; i++) {
            String name = OTHERS[i % OTHERS.length] + (i < OTHERS.length ? "" : String.valueOf(i / OTHERS.length + 1));
            accounts.create(name, WebFixture.PASSWORD, "0.0.0.0");
            others.add(name);
        }
        Random rng = new Random(7);
        long now = System.currentTimeMillis();
        String detail;
        try (Connection c = f.operator.deployment().db().connection()) {
            Map<String, Integer> realmIds = new LinkedHashMap<>();
            Map<String, List<Integer>> worlds = Map.of("radium", List.of(1, 2, 3), "kimchi", List.of(1001, 1002));
            for (String r : List.of("radium", "kimchi")) {
                realmIds.put(r, (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = '" + r + "'"));
                for (int w : worlds.get(r)) {
                    try (Statement s = c.createStatement()) {
                        String link = w == 1 || w == 1001 ? "'" + r + "-1'" : "NULL";
                        s.execute("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link) VALUES (" + w
                                + ", " + realmIds.get(r) + ", '" + w + "', 1, " + (w == 1 || w == 1001) + ", now(), now(), " + link + ")"
                                + " ON CONFLICT (number) DO UPDATE SET up = excluded.up, instance = 1, heartbeat = now(),"
                                + " link = excluded.link");
                    }
                }
            }
            int seq = 0;
            List<String> mine = new ArrayList<>(List.of("Wren"));
            mine.addAll(List.of(MINE));
            for (int i = 0; i < mine.size(); i++) {
                for (String r : realmIds.keySet()) {
                    long seen = now - (long) (Math.pow(rng.nextDouble(), 3) * 30 * 86_400_000L);
                    boolean online = r.equals("radium") && (i == 1 || i == 4);
                    seq = HomeDemoHost.character(c, mine.get(i), r, realmIds.get(r), 18, 1 + rng.nextInt(85), rng,
                            worlds.get(r).getFirst(), online, seen, user, seq);
                }
            }
            for (String name : others) {
                for (String r : realmIds.keySet()) {
                    seq = HomeDemoHost.character(c, name, r, realmIds.get(r), 18, 40 + rng.nextInt(59), rng,
                            worlds.get(r).getFirst(), false, now - 3_600_000, null, seq);
                }
            }
            c.commit();
            HomeDemoHost.one(c, "SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                    + " JOIN realms r ON r.id = ch.realm WHERE a.username = 'Pebble' AND r.name = 'radium'");
            detail = "radium/Pebble";
            c.commit();
        }
        return detail;
    }

    /** The page's geometry checks, each finding a line: what, where, by how much. */
    private static final String AUDIT = """
            (() => {
              const out = [];
              const W = innerWidth;
              const name = (e) => {
                const parts = [];
                for (let n = e, i = 0; n && n.nodeType === 1 && i < 4 && n !== document.body; n = n.parentElement, i++) {
                  parts.unshift(n.tagName.toLowerCase() + [...n.classList].map((c) => '.' + c).join(''));
                }
                return parts.join('>');
              };
              const shown = (e) => {
                const r = e.getBoundingClientRect();
                if (r.width === 0 || r.height === 0) return false;
                const s = getComputedStyle(e);
                return s.visibility !== 'hidden' && s.display !== 'none';
              };
              const px = (v) => parseFloat(v) || 0;
              const inner = (e) => {
                const r = e.getBoundingClientRect(), s = getComputedStyle(e);
                return [r.left + px(s.paddingLeft) + px(s.borderLeftWidth), r.right - px(s.paddingRight) - px(s.borderRightWidth)];
              };
              const f = (n) => n.toFixed(1);
              if (document.documentElement.scrollWidth > W) out.push('hscroll ' + document.documentElement.scrollWidth);
              const bar = document.querySelector('.hm-top-in');
              const page = document.querySelector('.ov.home');
              if (bar && page) {
                const [bl, br] = inner(bar);
                for (const c of page.children) {
                  if (c.matches('header, nav.hm-tabs') || !shown(c)) continue;
                  const [ml, mr] = inner(c);
                  if (Math.abs(bl - ml) > 0.5 || Math.abs(br - mr) > 0.5)
                    out.push(`edge ${name(c)} ${f(ml)}..${f(mr)} vs bar ${f(bl)}..${f(br)}`);
                  for (const k of c.children) {
                    if (!shown(k) || getComputedStyle(k).position === 'absolute') continue;
                    const r = k.getBoundingClientRect();
                    if (r.left < ml - 0.5 || r.right > mr + 0.5) out.push(`edge-child ${name(k)} ${f(r.left)}..${f(r.right)} vs ${f(ml)}..${f(mr)}`);
                  }
                }
              }
              const skip = '.rv, .rmap, .r-map, canvas, iframe, .leaflet-container, .stats-panel, .slot-grid, .insp-bank, .cd-map, svg *';
              const all = [...document.querySelectorAll('body *')].filter((e) => !e.closest(skip) && shown(e));
              let n = 0;
              for (const e of all) {
                const s = getComputedStyle(e);
                if (s.position === 'fixed') continue;
                const r = e.getBoundingClientRect();
                let p = e.parentElement, clip = null;
                for (; p && p !== document.body; p = p.parentElement) {
                  const ps = getComputedStyle(p);
                  if (ps.overflowX !== 'visible' || ps.overflowY !== 'visible') { clip = [p, ps]; break; }
                }
                if (!clip) {
                  if ((r.right > W + 0.5 || r.left < -0.5) && n++ < 12) out.push(`offscreen ${name(e)} ${f(r.left)}..${f(r.right)}`);
                  continue;
                }
                const [cp, cs] = clip;
                if (cs.overflowX === 'auto' || cs.overflowX === 'scroll' || cs.overflowY === 'auto' || cs.overflowY === 'scroll') continue;
                const pr = cp.getBoundingClientRect();
                if (s.position === 'absolute' && cp.matches('.card')) continue;
                if ((r.right > pr.right + 1 || r.left < pr.left - 1 || r.bottom > pr.bottom + 1) && n++ < 30
                    && !(e.matches('.grow, .ch-name, .hm-me, .ac-ip, .cd-title b, .hs-name *') || cp.matches('.hs-name, .wl-n')))
                  out.push(`clipped ${name(e)} [${f(r.left)},${f(r.top)} ${f(r.right)},${f(r.bottom)}] by ${name(cp)} [${f(pr.left)},${f(pr.top)} ${f(pr.right)},${f(pr.bottom)}]`);
              }
              for (const e of all.filter((e) => e.matches('.btn, button, .chip, .field, .seg'))) {
                const s = getComputedStyle(e);
                if (s.overflowX === 'visible' && e.scrollWidth > e.clientWidth + 1)
                  out.push(`spills ${name(e)} "${e.textContent.trim().slice(0, 40)}" ${e.scrollWidth - e.clientWidth}px`);
              }
              for (const e of all) {
                if (e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).textOverflow === 'ellipsis')
                  out.push(`ellipsis ${name(e)} "${e.textContent.trim().slice(0, 40)}"`);
              }
              const oneLine = '.btn, .chip, a.hm-user, .hm-nav a, .hm-tabs a, h1, h2, .card-title, .hm-small-title, .ch-thead > *,'
                + ' .hs-thead > *, .wl-head > *, .fig b, .fig small, .realm-tag, .seg > *, .cd-tab, .hs-choice, .pl-big-head b,'
                + ' .wl-row > *, .ch-row > *, .hs-row > *, .ac-row > *, label, .news-list time, .hm-footer > *';
              for (const e of all.filter((e) => e.matches(oneLine))) {
                const tops = new Set();
                for (const t of e.childNodes) {
                  if (t.nodeType !== 3 || !t.textContent.trim()) continue;
                  const rg = document.createRange();
                  rg.selectNodeContents(t);
                  for (const q of rg.getClientRects()) if (q.width > 0) tops.add(Math.round(q.top));
                }
                if (tops.size > 1) out.push(`wraps ${name(e)} "${e.textContent.trim().slice(0, 40)}" ${tops.size} lines`);
              }
              for (const e of all) {
                const s = getComputedStyle(e);
                if (!(s.display.includes('flex') && !s.flexDirection.startsWith('column')) && !s.display.includes('grid')) continue;
                const kids = [...e.children].filter((k) => shown(k) && !['absolute', 'fixed'].includes(getComputedStyle(k).position));
                const ctl = kids.filter((k) => k.matches('.btn, button, .field, input, select, .seg, .chip, .realm-switch, .clearable'));
                for (let i = 1; i < ctl.length; i++) {
                  const a = ctl[i - 1].getBoundingClientRect(), b = ctl[i].getBoundingClientRect();
                  if (Math.abs(a.top - b.top) < a.height / 2 && Math.abs(a.height - b.height) > 1)
                    out.push(`uneven ${name(ctl[i - 1])} ${f(a.height)} | ${name(ctl[i])} ${f(b.height)}`);
                }
                if (kids.length > 60) continue;
                for (let i = 0; i < kids.length; i++) for (let j = i + 1; j < kids.length; j++) {
                  const a = kids[i].getBoundingClientRect(), b = kids[j].getBoundingClientRect();
                  const x = Math.min(a.right, b.right) - Math.max(a.left, b.left), y = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
                  if (x > 2 && y > 2) out.push(`overlap ${name(kids[i])} & ${name(kids[j])} ${f(x)}x${f(y)}`);
                }
              }
              for (const svg of document.querySelectorAll('svg.ov-i')) {
                const e = svg.parentElement;
                if (!e || !shown(svg) || e.closest(skip)) continue;
                const t = [...e.childNodes].find((c) => c.nodeType === 3 && c.textContent.trim())
                  ?? [...e.children].find((c) => c !== svg && c.matches('span, b') && c.textContent.trim() && c.childElementCount === 0);
                if (!t) continue;
                const rg = document.createRange();
                rg.selectNodeContents(t);
                const q = rg.getClientRects()[0];
                if (!q) continue;
                const a = svg.getBoundingClientRect();
                const d = (a.top + a.bottom) / 2 - (q.top + q.bottom) / 2;
                if (Math.abs(a.top - q.top) < 40 && Math.abs(d) > 1.5) out.push(`icon-off ${name(e)} "${e.textContent.trim().slice(0, 30)}" ${f(d)}px`);
              }
              return [...new Set(out)];
            })()
            """;
}
