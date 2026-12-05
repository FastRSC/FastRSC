package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotSame;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;

import com.sun.net.httpserver.HttpServer;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The worlds' links as the website gives them: each world's the URL of its JVM's endpoint, and one link a URL, shared by
 * every world of that JVM.
 */
class WorldLinksTest {

    @TempDir
    Path dir;

    @Test
    void worlds_sharing_a_jvms_link_share_one_pool_and_a_world_without_one_is_not_offered() throws Exception {
        HttpServer site = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        answer(site, "/api/worlds", """
                [{"world":1001,"realm":"kimchi","name":"1001","live":true,"players":3,"full":false,"link":"wss://site.example/ws/kimchi-1"},
                 {"world":1002,"realm":"kimchi","name":"1002","live":true,"players":5,"full":false,"link":"wss://site.example/ws/kimchi-1"},
                 {"world":1003,"realm":"kimchi","name":"1003","live":true,"players":1,"full":false,"link":"wss://site.example/ws/kimchi-2"},
                 {"world":1004,"realm":"kimchi","name":"1004","live":true,"players":9,"full":false,"link":null}]""");
        answer(site, "/api/launcher/me", """
                {"user":{"label":"wren","name":"Wren"},"session":{"id":1,"kind":"launcher","label":"pc"},"characters":[],
                 "worlds":[{"world":1001,"realm":"kimchi","players":3,"full":false,"link":"wss://site.example/ws/kimchi-1"},
                           {"world":1002,"realm":"kimchi","players":5,"full":false,"link":"wss://site.example/ws/kimchi-1"},
                           {"world":1003,"realm":"kimchi","players":1,"full":false,"link":"wss://site.example/ws/kimchi-2"}]}""");
        answer(site, "/api/site", """
                {"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false}]}""");
        site.start();
        try {
            URI at = URI.create("http://127.0.0.1:" + site.getAddress().getPort());
            Tunnel t = new Tunnel(new SiteApi(at, at), () -> "session-token", MachineToken.load(dir.resolve(".token")),
                    new Characters(dir.resolve("characters")), line -> {});
            t.refresh();
            Directory d = t.directory();
            assertEquals(List.of(1002, 1001, 1003), d.worlds("kimchi").stream().map(Directory.World::world).toList(),
                    "the worlds with a link, the busiest first");
            assertNull(d.world("kimchi", 1004), "a world no JVM endpoint serves is not offered");
            assertEquals("wss://site.example/ws/kimchi-1", d.world("kimchi", 1001).link());
            assertSame(t.pool(d.world("kimchi", 1001).link()), t.pool(d.world("kimchi", 1002).link()),
                    "one link for the worlds of one JVM");
            assertNotSame(t.pool(d.world("kimchi", 1001).link()), t.pool(d.world("kimchi", 1003).link()),
                    "another JVM's worlds have a link of their own");
            t.close();
        } finally {
            site.stop(0);
        }
    }

    private static void answer(HttpServer site, String path, String json) {
        site.createContext(path, e -> {
            byte[] b = json.getBytes(StandardCharsets.UTF_8);
            e.getResponseHeaders().set("Content-Type", "application/json");
            e.sendResponseHeaders(200, b.length);
            e.getResponseBody().write(b);
            e.close();
        });
    }
}
