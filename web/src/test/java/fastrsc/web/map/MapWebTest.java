package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.SpringBootConfiguration;
import org.springframework.boot.autoconfigure.EnableAutoConfiguration;
import org.springframework.boot.web.server.context.WebServerApplicationContext;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.annotation.Import;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/** The build header, the game client's page and the worlds' links, served over HTTP as the service serves them. */
class MapWebTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    @TempDir
    Path dir;

    private final HttpClient http = HttpClient.newHttpClient();
    private @Nullable ConfigurableApplicationContext context;
    private @Nullable SiteWorlds worlds;
    /** The pages' versions the build is of. */
    private Map<String, String> builds = Map.of();

    @AfterEach
    void stop() {
        if (context != null) {
            context.close();
        }
        if (worlds != null) {
            worlds.close();
        }
    }

    private Properties settings() throws Exception {
        Properties p = new Properties();
        p.setProperty("data_root", "root");
        p.setProperty("realm_conf", "radium.conf");
        p.setProperty("client_cache", "cache");
        p.setProperty("bake_dir", "bake");
        p.setProperty("worlds", "1, 2");
        p.setProperty("link_origin", "wss://game.example.org");
        return p;
    }

    private Properties withPlay() throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {}\n");
        Files.writeString(dir.resolve("client/index.html"), "<script>server = location.search</script>\n");
        Files.createDirectories(dir.resolve("client/pack"));
        Files.writeString(dir.resolve("client/pack/a.orsc"), "pack\n");
        Properties p = settings();
        p.setProperty("play_client", "client");
        return p;
    }

    /** The JVM endpoint each world published, by number: world 1 none. */
    private Map<Integer, String> published = Map.of(2, "radium-1", 1001, "kimchi-1");

    /** Serves worlds 1 and 2 as the service does, none of them reachable; the port it listens on. */
    private int start(Properties p) throws Exception {
        MapSettings settings = MapSettings.of(p, dir);
        MapService.Links links = TestLinks.of(settings.linkOrigin(), () -> published);
        worlds = new SiteWorlds(Map.of(1, "radium", 2, "radium"), w -> null, links.tokens()::site);
        PageBuild build = PageBuild.of(builds, 1234);
        System.setProperty("org.springframework.boot.logging.LoggingSystem", "none");
        SpringApplication app = new SpringApplication(App.class);
        app.setRegisterShutdownHook(false);
        app.addInitializers(ctx -> {
            var beans = ctx.getBeanFactory();
            beans.registerSingleton("mapSettings", settings);
            beans.registerSingleton("siteWorlds", worlds);
            beans.registerSingleton("pageBuild", build);
            beans.registerSingleton("worldLinks", links.links());
        });
        context = app.run(
                "--server.address=127.0.0.1",
                "--server.port=0",
                "--spring.main.banner-mode=off",
                "--spring.main.log-startup-info=false");
        return ((WebServerApplicationContext) context).getWebServer().getPort();
    }

    @SpringBootConfiguration
    @EnableAutoConfiguration
    @Import({MapWeb.class, WorldsEndpoint.class})
    static class App {}

    private HttpResponse<String> get(int port, String path) throws Exception {
        return http.send(
                HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + path))
                        .build(),
                HttpResponse.BodyHandlers.ofString());
    }

    /**
     * Every answer under {@code /api/} names the build served, of the pages' versions and when the service started; the
     * pages and files outside it do not, nor does a service whose pages have no build.
     */
    @Test
    void theApisAnswersNameTheBuildServed() throws Exception {
        builds = Map.of("home", "h1", "world", "w1");
        int port = start(withPlay());
        String build = get(port, "/api/worlds").headers().firstValue(PageBuild.HEADER).orElse("");
        assertTrue(build.matches("[0-9a-f]{16} 1234"), build);
        assertTrue(get(port, "/play/web/client/pack/a.orsc").headers().firstValue(PageBuild.HEADER).isEmpty());
        assertEquals(PageBuild.of(Map.of("home", "h1", "world", "w1"), 1234).value(), build);
        assertFalse(build.equals(PageBuild.of(Map.of("home", "h2", "world", "w1"), 1234).value()), "another page's build");
        java.util.Objects.requireNonNull(context).close();
        context = null;
        java.util.Objects.requireNonNull(worlds).close();
        builds = Map.of();
        int dev = start(settings());
        assertTrue(get(dev, "/api/worlds").headers().firstValue(PageBuild.HEADER).isEmpty(), "a dev build names none");
    }

    @Test
    void thePlayPageListsTheRealmsWorldsWithAGameSocketAndServesTheClient() throws Exception {
        Properties p = withPlay();
        String realm = MapSettings.of(p, dir).realms().getFirst().name();
        int port = start(p);
        HttpResponse<String> worlds = get(port, "/api/play");
        assertEquals(200, worlds.statusCode());
        assertEquals(
                MAPPER.readTree("[{\"world\": 2, \"name\": \"2\", \"realm\": \"" + realm
                        + "\", \"link\": \"wss://game.example.org/ws/radium-1\"}]"),
                MAPPER.readTree(worlds.body()),
                "world 1 has no JVM endpoint, and 1001 is another realm's");
        for (String old : List.of("/play?world=2", "/play/?world=2")) {
            HttpResponse<String> bare = get(port, old);
            assertEquals(302, bare.statusCode(), old);
            assertEquals("/play/web?world=2", bare.headers().firstValue("Location").orElse(""), old);
        }
        HttpResponse<String> frame = get(port, "/play/web/frame?world=2");
        assertEquals(200, frame.statusCode());
        assertTrue(frame.body().contains("/play/web/client/teavm/classes.js"), frame.body());
        assertEquals("SAMEORIGIN", frame.headers().firstValue("X-Frame-Options").orElse(""));
        assertEquals(
                "function main() {}\n",
                get(port, "/play/web/client/teavm/classes.js").body());
        assertEquals("pack\n", get(port, "/play/web/client/pack/a.orsc").body());
        for (String outside : List.of(
                "/play/web/client/../token", "/play/web/client/%2e%2e/token", "/play/web/client/..%2Ftoken",
                "/play/web/client/../../token", "/play/web/client/index.html", "/play/web/client/teavm/../index.html",
                "/play/web/client/teavm/..%2Findex.html")) {
            HttpResponse<String> r = get(port, outside);
            assertTrue(r.statusCode() >= 400, outside + ": " + r.statusCode());
            assertFalse(r.body().contains("location.search"), outside);
        }
    }

    /**
     * Two worlds one JVM serves share its endpoint's URL, so the clients keep one link for both; {@code /api/worlds} gives
     * each its link too, and a world with none is no browser world.
     */
    @Test
    void worldsOfOneJvmShareItsLink() throws Exception {
        Properties p = withPlay();
        published = Map.of(1, "radium-1", 2, "radium-1");
        int port = start(p);
        var listed = MAPPER.readTree(get(port, "/api/play").body());
        assertEquals(2, listed.size());
        assertEquals("wss://game.example.org/ws/radium-1", listed.get(0).get("link").asString());
        assertEquals("wss://game.example.org/ws/radium-1", listed.get(1).get("link").asString());
        var all = MAPPER.readTree(get(port, "/api/worlds").body());
        assertEquals("wss://game.example.org/ws/radium-1", all.get(0).get("link").asString(), all.toString());
        assertTrue(all.get(0).get("browser").asBoolean());
    }

    @Test
    void aWorldWithNoEndpointIsNoBrowserWorld() throws Exception {
        Properties p = withPlay();
        published = Map.of();
        int port = start(p);
        assertEquals(0, MAPPER.readTree(get(port, "/api/play").body()).size());
        var all = MAPPER.readTree(get(port, "/api/worlds").body());
        assertTrue(all.get(0).get("link").isNull(), all.toString());
        assertFalse(all.get(0).get("browser").asBoolean());
    }

    @Test
    void withoutAClientThereIsNoPlayPage() throws Exception {
        int port = start(settings());
        for (String path : List.of(
                "/play", "/play/", "/play/web", "/play/web/frame", "/api/play", "/play/web/client/teavm/classes.js")) {
            assertEquals(404, get(port, path).statusCode(), path);
        }
    }
}
