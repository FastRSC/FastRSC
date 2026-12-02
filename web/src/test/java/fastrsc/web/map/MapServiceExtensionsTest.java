package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Properties;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/**
 * A host application's additions to the map's server: its routes and beans beside the map's, its page under a path of
 * its own, and the map's own answers unchanged by them.
 */
class MapServiceExtensionsTest {

    @TempDir
    Path dir;

    private final HttpClient http = HttpClient.newHttpClient();
    private @Nullable MapService service;

    @AfterEach
    void stop() {
        if (service != null) {
            service.close();
        }
    }

    /** A host's bean. */
    record Greeting(String text) {}

    /** A host's route, given a host bean and the map's own. */
    @RestController
    static class Hello {

        private final Greeting greeting;
        private final StaffAuth auth;
        private final WorldHub hub;

        Hello(Greeting greeting, StaffAuth auth, WorldHub hub) {
            this.greeting = greeting;
            this.auth = auth;
            this.hub = hub;
        }

        @GetMapping("/api/hello")
        Map<String, Object> hello() {
            return Map.of("text", greeting.text(), "sessions", auth.sessions().size(), "hub", hub != null);
        }
    }

    private MapService start(MapService.Extensions extensions) throws Exception {
        if (!Files.exists(dir.resolve("bake"))) {
            Files.writeString(dir.resolve("token"), "t".repeat(40) + "\n");
            MapRealmsTest.bake(dir.resolve("bake"), "authentic", false);
        }
        Properties p = new Properties();
        p.setProperty("listen", "127.0.0.1:0");
        p.setProperty("feed_token_file", "token");
        p.setProperty("bake_dir", "bake");
        p.setProperty("worlds", "1=127.0.0.1:9");
        MapSettings settings = MapSettings.of(p, dir);
        MapSettings.Realm r = settings.realms().getFirst();
        service = MapService.start(
                settings,
                List.of(new MapService.RealmData(r, BakedTree.open(r.bakeDir()))),
                new FakeSessions(),
                ViewScope.PUBLIC,
                extensions);
        return service;
    }

    private HttpResponse<String> get(String path) throws Exception {
        return http.send(
                HttpRequest.newBuilder(URI.create("http://127.0.0.1:"
                                + Objects.requireNonNull(service).port() + path))
                        .build(),
                HttpResponse.BodyHandlers.ofString());
    }

    private static String cache(HttpResponse<?> r) {
        return r.headers().firstValue("Cache-Control").orElse("(none)");
    }

    @Test
    void aHostsRouteIsServedOnTheMapsPortWithItsBeansAndTheMaps() throws Exception {
        Greeting greeting = new Greeting("hi");
        MapService s = start(new MapService.Extensions(
                List.of(Hello.class), beans -> beans.registerSingleton("greeting", greeting), List.of()));
        HttpResponse<String> r = get("/api/hello");
        assertEquals(200, r.statusCode(), r.body());
        assertTrue(r.body().contains("\"text\":\"hi\""), r.body());
        assertTrue(r.body().contains("\"hub\":true"), r.body());
        assertEquals("no-store", cache(r), "an answer under /api is never kept");
        assertSame(greeting, s.context().getBean(Greeting.class));
        assertSame(s.hub(), s.context().getBean(WorldHub.class));
        assertSame(s.auth(), s.context().getBean(StaffAuth.class));
        assertEquals(200, get("/api/realms").statusCode(), "the map's own routes beside it");
        assertEquals(200, get("/api/auth/status").statusCode());
    }

    @Test
    void aHostsPageIsItsIndexAtEachRouteOfItsAndItsFilesBesideIt() throws Exception {
        Path page = Files.createDirectories(dir.resolve("staff-page"));
        Files.writeString(page.resolve("index.html"), "<!doctype html><title>staff</title>");
        Files.createDirectories(page.resolve("assets"));
        Files.writeString(page.resolve("assets/main-0a1b2c.js"), "console.log(1)");
        Files.writeString(page.resolve("icon.svg"), "<svg/>");
        start(new MapService.Extensions(
                List.of(),
                b -> {},
                List.of(new MapService.HostPage("/staff", page.toUri().toString()))));

        for (String route : List.of("/staff", "/staff/", "/staff/p/Kestrel", "/staff/logs")) {
            HttpResponse<String> r = get(route);
            assertEquals(200, r.statusCode(), route);
            assertTrue(r.body().contains("<title>staff</title>"), route + ": " + r.body());
            assertEquals("no-store", cache(r), route + ": a staff page is never kept");
        }
        HttpResponse<String> js = get("/staff/assets/main-0a1b2c.js");
        assertEquals(200, js.statusCode());
        assertEquals("console.log(1)", js.body());
        assertEquals(CachePolicy.FOREVER, cache(js), "named by its content: kept for good");
        HttpResponse<String> icon = get("/staff/icon.svg");
        assertEquals(200, icon.statusCode());
        assertEquals("no-store", cache(icon));
        assertEquals(404, get("/staff/assets/gone-0a1b2c.js").statusCode(), "a file it lacks is not its index");
        assertEquals(404, get("/staff/assets/chunk").statusCode(), "nor anything under assets/, kept for good");
        HttpResponse<String> encoded = get("/st%61ff/p/Kestrel");
        assertEquals("no-store", cache(encoded), "a route however it is spelled: " + encoded.statusCode());
        assertTrue(get("/staff/..%2Findex.html").statusCode() >= 400, "nothing outside the page");
    }

    @Test
    void aHostPageNeitherShadowsTheMapNorNamesAFolder() {
        for (String path : List.of(
                "/api", "/api/staff", "/c", "/play", "/staff/", "staff", "/..", "/a/.", "/a/../b")) {
            assertThrows(IllegalArgumentException.class, () -> new MapService.HostPage(path, "file:/x/"), path);
        }
        assertEquals("file:/x/", new MapService.HostPage("/staff", "file:/x").location());
    }

    @Test
    void onlyTheRootPageNamesRoutesAndNoneIsTheMaps() {
        assertEquals(List.of("/play/{world}"), new MapService.HostPage("/", "file:/x/", List.of("/play/{world}")).routes());
        assertThrows(IllegalArgumentException.class, () -> new MapService.HostPage("/staff", "file:/x/", List.of("/a")));
        for (String route : List.of("/api/me", "/api", "/c/x", "/play", "/play/", "/play/web", "/play/web/frame",
                "/play/web/client/x", "/assets/x", "/index.html", "/", "nowhere")) {
            assertThrows(IllegalArgumentException.class, () -> new MapService.HostPage("/", "file:/x/", List.of(route)), route);
        }
    }
}
