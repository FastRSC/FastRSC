package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.admin.AdminApi;
import fastrsc.backbone.importer.ImportCli;
import fastrsc.web.map.MapSettings;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code deploy/web.properties}, the website's example (docs/deploy.md, The website): its map part reads as a hosted
 * map's settings of both realms; its deployment part is {@code deploy/import.properties}' (the operator's tools' view)
 * but for the admin API's own keys, which it leaves off; and it reads as the deployment.
 */
class DeployWebExampleTest {

    private static final Path DEPLOY = Path.of("..", "deploy");

    @TempDir
    Path dir;

    @Test
    void theMapPartIsBothRealmsMap() throws Exception {
        Path token = dir.resolve("token");
        Files.writeString(token, "t".repeat(40) + "\n");
        Path client = dir.resolve("client");
        Files.createDirectories(client.resolve("teavm"));
        Files.writeString(client.resolve("teavm/classes.js"), "");
        Properties map = new Properties();
        for (Map.Entry<String, String> e : read("web.properties").entrySet()) {
            if (e.getKey().startsWith(WebSettings.MAP)) {
                map.setProperty(e.getKey().substring(WebSettings.MAP.length()),
                        e.getValue().replace("/etc/fastrsc/world-feed-token", token.toString())
                                .replace("/opt/fastrsc-map/client", client.toString()));
            }
        }
        MapSettings s = MapSettings.of(map, dir);
        assertEquals(List.of("radium", "kimchi"), s.realms().stream().map(MapSettings.Realm::key).toList());
        assertEquals(10, s.worlds().size());
        assertEquals(Path.of("/var/lib/fastrsc-web/public-ids.json"), s.publicIdsFile());
        assertTrue(s.clientAddress().publicOnly(), "the website signs up only a public client, as the worlds log one in");
        assertEquals(new MapSettings.Play(client), s.play());
        assertEquals(java.net.URI.create("wss://fastrsc.example.org"), s.linkOrigin());
    }

    @Test
    void theDeploymentPartIsTheToolsButTheAdminApisKeys() throws Exception {
        Map<String, String> web = read("web.properties");
        Map<String, String> tools = read("import.properties");
        web.keySet().removeIf(k -> k.startsWith(WebSettings.MAP) || k.startsWith(SiteSettings.PREFIX));
        for (String own : List.of("admin.secret_file", "admin.bind", "admin.port")) {
            assertFalse(web.containsKey(own), own + " is off by default: no admin API over HTTP");
            tools.remove(own);
        }
        web.remove("database.pool");
        tools.remove("database.pool");
        assertEquals(tools, web);

        Path password = dir.resolve("database-password");
        Files.writeString(password, "secret\n");
        Path copy = dir.resolve("web.properties");
        Files.writeString(copy, Files.readString(DEPLOY.resolve("web.properties"))
                .replace("/etc/fastrsc/database-password", password.toString()));
        DeploymentConfig c = DeploymentConfig.read(copy);
        assertEquals(List.of("radium", "kimchi"), c.realms());
        assertTrue(AdminApi.Settings.mapPolicy(ImportCli.properties(copy)).players(), "every account logs in by default");
    }

    private static Map<String, String> read(String name) throws Exception {
        Properties p = ImportCli.properties(DEPLOY.resolve(name));
        Map<String, String> out = new TreeMap<>();
        for (String k : p.stringPropertyNames()) {
            out.put(k, p.getProperty(k).trim());
        }
        return out;
    }
}
