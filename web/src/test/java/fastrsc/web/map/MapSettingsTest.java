package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class MapSettingsTest {

    @TempDir
    Path dir;

    private Properties minimal() throws Exception {
        Properties p = new Properties();
        p.setProperty("data_root", "root");
        p.setProperty("realm_conf", "radium.conf");
        p.setProperty("client_cache", "cache");
        p.setProperty("bake_dir", "bake");
        p.setProperty("worlds", "1, 2 ");
        p.setProperty("link_origin", "wss://game.example.org");
        return p;
    }

    @Test
    void theDefaultsAndThePathsResolved() throws Exception {
        MapSettings s = MapSettings.of(minimal(), dir);
        assertEquals("127.0.0.1", s.listen().getAddress().getHostAddress());
        assertEquals(43620, s.listen().getPort());
        assertEquals(1, s.realms().size(), "one realm without realms");
        MapSettings.Realm r = s.realms().getFirst();
        assertEquals("radium", r.key(), "keyed by its conf");
        assertEquals("radium", r.name());
        assertEquals(
                new MapSettings.BakeInputs(
                        dir.resolve("root"), dir.resolve("root/radium.conf"), dir.resolve("cache")),
                r.bake(),
                "what the bake is made from: the conf relative to the data root");
        assertEquals(dir.resolve("bake"), r.bakeDir());
        assertEquals(r.worlds(), s.worlds());
        assertEquals(List.of(1, 2), s.worlds());
        assertEquals(MapSettings.CookieSecure.AUTO, s.secureCookie(), "Secure for a request over https");
        assertNull(s.play(), "no game client unless one is named");
    }

    private Properties withPlay() throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "");
        Properties p = minimal();
        p.setProperty("play_client", "client");
        return p;
    }

    @Test
    void theGameClientsLinksAreReachedAtTheLinkOrigin() throws Exception {
        MapSettings s = MapSettings.of(withPlay(), dir);
        assertNotNull(s.play());
        assertEquals(dir.resolve("client"), s.play().client());
        assertEquals(URI.create("wss://game.example.org"), s.linkOrigin());
        for (String origin : List.of("ws://127.0.0.1:43490", "wss://game.example.org/")) {
            Properties p = withPlay();
            p.setProperty("link_origin", origin);
            assertEquals(URI.create(origin.replaceAll("/$", "")), MapSettings.of(p, dir).linkOrigin(), origin);
        }
        for (String bad : List.of("https://game.example.org", "wss://game.example.org/ws/radium-1", "game.example.org",
                "wss://game.example.org?x=1", "wss://u@game.example.org")) {
            Properties p = withPlay();
            p.setProperty("link_origin", bad);
            assertTrue(assertThrows(IllegalArgumentException.class, () -> MapSettings.of(p, dir)).getMessage()
                    .startsWith("link_origin is"), bad);
        }
        Properties none = minimal();
        none.remove("link_origin");
        assertEquals("link_origin is required",
                assertThrows(IllegalArgumentException.class, () -> MapSettings.of(none, dir)).getMessage(),
                "the worlds are read over their links alone");
    }

    /** The worlds' feed addresses and their token are gone: a settings file naming them refuses to start. */
    @Test
    void theFeedsKeysAreRefusedNamingWhatTookTheirPlace() throws Exception {
        for (String key : List.of("feed_token_file", "realm.coleslaw.feed_token_file", "public_ids_file")) {
            Properties p = key.startsWith("realm.") ? twoRealms() : minimal();
            p.setProperty(key, "x");
            String e = assertThrows(IllegalArgumentException.class, () -> MapSettings.of(p, dir)).getMessage();
            assertTrue(e.contains("is gone") && e.contains("link_origin"), key + ": " + e);
        }
        Properties addresses = minimal();
        addresses.setProperty("worlds", "1=127.0.0.1:44001");
        assertEquals("worlds lists world numbers, not 1=127.0.0.1:44001",
                assertThrows(IllegalArgumentException.class, () -> MapSettings.of(addresses, dir)).getMessage());
    }

    /** The file of each world's address the clients took is gone: a settings file naming it refuses to start. */
    @Test
    void playAddressesIsRefusedNamingWhatTookItsPlace() throws Exception {
        Properties p = withPlay();
        p.setProperty("play_addresses", "web.txt");
        String e = assertThrows(IllegalArgumentException.class, () -> MapSettings.of(p, dir)).getMessage();
        assertTrue(e.startsWith("play_addresses is gone") && e.contains("link_origin"), e);
    }

    @Test
    void aWrongPlaySettingIsNamed() throws Exception {
        Properties noClient = withPlay();
        noClient.setProperty("play_client", "nowhere");
        assertTrue(assertThrows(IllegalArgumentException.class, () -> MapSettings.of(noClient, dir))
                .getMessage()
                .endsWith("holds no teavm/classes.js"));
    }

    @Test
    void publicClientsOnlyIsOffUnlessSetAndReadStrictly() throws Exception {
        // The website's public_clients_only: a deliberate deviation (design §2, D-public-clients).
        assertFalse(MapSettings.of(minimal(), dir).clientAddress().publicOnly());
        Properties on = minimal();
        on.setProperty("public_clients_only", "TRUE");
        assertTrue(MapSettings.of(on, dir).clientAddress().publicOnly());
        Properties wrong = minimal();
        wrong.setProperty("public_clients_only", "yes");
        assertEquals("public_clients_only is true or false, not yes",
                assertThrows(IllegalArgumentException.class, () -> MapSettings.of(wrong, dir)).getMessage());
    }

    @Test
    void aSettingMissingOrWrongIsNamed() throws Exception {
        for (String key : List.of("bake_dir", "worlds", "link_origin")) {
            Properties p = minimal();
            p.remove(key);
            assertEquals(
                    key + " is required",
                    assertThrows(IllegalArgumentException.class, () -> MapSettings.of(p, dir))
                            .getMessage());
        }
        Properties twice = minimal();
        twice.setProperty("worlds", "1,1");
        assertEquals(
                "worlds lists world 1 twice",
                assertThrows(IllegalArgumentException.class, () -> MapSettings.of(twice, dir))
                        .getMessage());
        Properties secure = minimal();
        secure.setProperty("cookie_secure", "yes");
        assertThrows(IllegalArgumentException.class, () -> MapSettings.of(secure, dir));
        secure.setProperty("cookie_secure", "TRUE");
        assertEquals(
                MapSettings.CookieSecure.ALWAYS, MapSettings.of(secure, dir).secureCookie());
        secure.setProperty("cookie_secure", "false");
        assertEquals(MapSettings.CookieSecure.NEVER, MapSettings.of(secure, dir).secureCookie());
    }

    @Test
    void aRealmNeedsNothingOfWhatItsBakeIsMadeFromKeyedByTheBake() throws Exception {
        Properties p = minimal();
        for (String key : List.of("data_root", "realm_conf", "client_cache")) {
            p.remove(key);
        }
        Files.createDirectories(dir.resolve("bake"));
        Files.writeString(
                dir.resolve("bake/bake.json"),
                "{\"format\": \"x\", \"hash\": \"0\", \"key\": \"kimchi\","
                        + " \"world\": \"rsccabbage\", \"inputs\": \"0\", \"has3d\": true, \"baked\": \"now\"}");
        MapSettings.Realm r = MapSettings.of(p, dir).realms().getFirst();
        assertEquals("kimchi", r.key(), "the bake's key");
        assertEquals(new MapSettings.BakeInputs(null, null, null), r.bake());
        assertTrue(r.bake().command(r.bakeDir()).contains("--out " + dir.resolve("bake") + " --data-root <"));
        Files.delete(dir.resolve("bake/bake.json"));
        assertEquals("realm", MapSettings.of(p, dir).realms().getFirst().key(), "no bake yet");
    }

    private Properties twoRealms() throws Exception {
        Properties p = minimal();
        for (String own : List.of("realm_conf", "bake_dir", "worlds")) {
            p.remove(own);
        }
        p.setProperty("realms", "uranium, coleslaw");
        p.setProperty("realm.uranium.name", "Uranium");
        p.setProperty("realm.uranium.conf", "radium.conf");
        p.setProperty("realm.uranium.bake_dir", "bake-uranium");
        p.setProperty("realm.uranium.worlds", "1, 2");
        p.setProperty("realm.coleslaw.name", "Coleslaw");
        p.setProperty("realm.coleslaw.conf", "coleslaw.conf");
        p.setProperty("realm.coleslaw.bake_dir", "bake-coleslaw");
        p.setProperty("realm.coleslaw.worlds", "1001");
        p.setProperty("realm.coleslaw.data_root", "coleslaw-root");
        return p;
    }

    @Test
    void severalRealmsEachWithTheirOwnAndTheSharedSettings() throws Exception {
        MapSettings s = MapSettings.of(twoRealms(), dir);
        assertEquals(
                List.of("uranium", "coleslaw"),
                s.realms().stream().map(MapSettings.Realm::key).toList());
        MapSettings.Realm uranium = s.realms().get(0);
        MapSettings.Realm coleslaw = s.realms().get(1);
        assertEquals("Uranium", uranium.name());
        assertEquals("Coleslaw", coleslaw.name());
        assertEquals(dir.resolve("root/radium.conf"), uranium.bake().realmConf(), "the shared data root");
        assertEquals(dir.resolve("coleslaw-root/coleslaw.conf"), coleslaw.bake().realmConf(), "a data root of its own");
        assertEquals(dir.resolve("cache"), coleslaw.bake().clientCache(), "the shared client cache");
        assertEquals(dir.resolve("bake-coleslaw"), coleslaw.bakeDir());
        assertEquals(List.of(1, 2, 1001), s.worlds(), "realm by realm");
    }

    @Test
    void aRealmsSettingMissingOrClashingIsNamed() throws Exception {
        Properties missing = twoRealms();
        missing.remove("realm.coleslaw.bake_dir");
        assertEquals(
                "realm.coleslaw.bake_dir is required",
                assertThrows(IllegalArgumentException.class, () -> MapSettings.of(missing, dir))
                        .getMessage());
        Properties shared = twoRealms();
        shared.setProperty("worlds", "3");
        assertTrue(assertThrows(IllegalArgumentException.class, () -> MapSettings.of(shared, dir))
                .getMessage()
                .startsWith("worlds is set per realm"));
        Properties sameWorld = twoRealms();
        sameWorld.setProperty("realm.coleslaw.worlds", "2");
        assertEquals(
                "world 2 is uranium's and coleslaw's",
                assertThrows(IllegalArgumentException.class, () -> MapSettings.of(sameWorld, dir))
                        .getMessage());
        Properties sameBake = twoRealms();
        sameBake.setProperty("realm.coleslaw.bake_dir", "bake-uranium");
        assertTrue(assertThrows(IllegalArgumentException.class, () -> MapSettings.of(sameBake, dir))
                .getMessage()
                .endsWith("are baked into the same bake_dir"));
        for (String bad : List.of("uranium, uranium", "Uranium", "a/b", "uranium,")) {
            Properties p = twoRealms();
            p.setProperty("realms", bad);
            assertThrows(IllegalArgumentException.class, () -> MapSettings.of(p, dir), bad);
        }
    }
}
