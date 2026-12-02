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
        Files.writeString(dir.resolve("token"), "t".repeat(40) + "\n");
        Properties p = new Properties();
        p.setProperty("data_root", "root");
        p.setProperty("realm_conf", "authentic.conf");
        p.setProperty("client_cache", "cache");
        p.setProperty("bake_dir", "bake");
        p.setProperty("feed_token_file", "token");
        p.setProperty("worlds", "1=127.0.0.1:44001, 2 = 127.0.0.1:44002");
        return p;
    }

    @Test
    void theDefaultsAndThePathsResolved() throws Exception {
        MapSettings s = MapSettings.of(minimal(), dir);
        assertEquals("127.0.0.1", s.listen().getAddress().getHostAddress());
        assertEquals(43620, s.listen().getPort());
        assertEquals(1, s.realms().size(), "one realm without realms");
        MapSettings.Realm r = s.realms().getFirst();
        assertEquals("authentic", r.key(), "keyed by its conf");
        assertEquals("authentic", r.name());
        assertEquals(
                new MapSettings.BakeInputs(
                        dir.resolve("root"), dir.resolve("root/authentic.conf"), dir.resolve("cache")),
                r.bake(),
                "what the bake is made from: the conf relative to the data root");
        assertEquals(dir.resolve("bake"), r.bakeDir());
        assertEquals("t".repeat(40), r.feedToken());
        assertEquals(r.worlds(), s.worlds());
        assertEquals(
                List.of(1, 2),
                s.worlds().stream().map(MapSettings.FeedAddress::world).toList());
        assertEquals(44002, s.worlds().get(1).address().getPort());
        assertEquals(MapSettings.CookieSecure.AUTO, s.secureCookie(), "Secure for a request over https");
        assertNull(s.play(), "no game client unless one is named");
    }

    private Properties withPlay(String webTxt) throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "");
        Files.writeString(dir.resolve("web.txt"), webTxt);
        Properties p = minimal();
        p.setProperty("play_client", "client");
        p.setProperty("play_addresses", "web.txt");
        return p;
    }

    @Test
    void theGameClientPlaysTheRealmsWorldsThatWebTxtGivesASocket() throws Exception {
        MapSettings s = MapSettings.of(withPlay("""
            # The web client (the custom client compiled to JavaScript): a world's server.
            # 1: no WebSocket listener
              2   wss://game.example.org:43492/
            3 ws://127.0.0.1:43493/
            1001 wss://game.example.org:43501/

            """), dir);
        assertNotNull(s.play());
        assertEquals(dir.resolve("client"), s.play().client());
        assertEquals(
                Map.of(2, URI.create("wss://game.example.org:43492/")),
                s.play().servers(),
                "world 3 is not the realm's");
    }

    @Test
    void aWorldBehindTheWebsitesProxyIsAPathOnThePagesOrigin() throws Exception {
        MapSettings s = MapSettings.of(withPlay("1 /ws/1\n2 /ws/2\n"), dir);
        assertEquals(Map.of(1, URI.create("/ws/1"), 2, URI.create("/ws/2")), s.play().servers());
    }

    @Test
    void aWrongPlaySettingIsNamed() throws Exception {
        Properties alone = minimal();
        alone.setProperty("play_client", "client");
        assertEquals(
                "play_client and play_addresses are set together or not at all",
                assertThrows(IllegalArgumentException.class, () -> MapSettings.of(alone, dir))
                        .getMessage());
        Properties addressesAlone = minimal();
        addressesAlone.setProperty("play_addresses", "web.txt");
        assertThrows(IllegalArgumentException.class, () -> MapSettings.of(addressesAlone, dir));
        Properties unreadable = withPlay("1 wss://h:1/\n");
        unreadable.setProperty("play_addresses", "missing.txt");
        assertTrue(assertThrows(IllegalArgumentException.class, () -> MapSettings.of(unreadable, dir))
                .getMessage()
                .endsWith("cannot be read"));
        Properties noClient = withPlay("1 wss://h:1/\n");
        noClient.setProperty("play_client", "nowhere");
        assertTrue(assertThrows(IllegalArgumentException.class, () -> MapSettings.of(noClient, dir))
                .getMessage()
                .endsWith("holds no teavm/classes.js"));
        for (String bad : List.of("1 https://h:1/\n", "1\n", "one wss://h:1/\n", "1 wss://h:1/\n1 wss://h:2/\n",
                "1 ws/1\n", "1 //evil.example/ws\n", "1 /ws/1?x=1\n", "1 /ws/1#x\n")) {
            assertTrue(
                    assertThrows(IllegalArgumentException.class, () -> MapSettings.of(withPlay(bad), dir))
                            .getMessage()
                            .contains("web.txt line "),
                    bad);
        }
        assertTrue(
                assertThrows(IllegalArgumentException.class, () -> MapSettings.of(withPlay("1001 wss://h:1/\n"), dir))
                        .getMessage()
                        .endsWith("lists none of the worlds"));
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
        for (String key : List.of("bake_dir", "feed_token_file", "worlds")) {
            Properties p = minimal();
            p.remove(key);
            assertEquals(
                    key + " is required",
                    assertThrows(IllegalArgumentException.class, () -> MapSettings.of(p, dir))
                            .getMessage());
        }
        Properties p = minimal();
        Files.writeString(dir.resolve("short"), "too short\n");
        p.setProperty("feed_token_file", "short");
        assertTrue(assertThrows(IllegalArgumentException.class, () -> MapSettings.of(p, dir))
                .getMessage()
                .contains("under 32"));
        Properties twice = minimal();
        twice.setProperty("worlds", "1=127.0.0.1:44001,1=127.0.0.1:44002");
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
                "{\"format\": \"x\", \"hash\": \"0\", \"key\": \"cabbage\","
                        + " \"world\": \"rsccabbage\", \"inputs\": \"0\", \"has3d\": true, \"baked\": \"now\"}");
        MapSettings.Realm r = MapSettings.of(p, dir).realms().getFirst();
        assertEquals("cabbage", r.key(), "the bake's key");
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
        Files.writeString(dir.resolve("coleslaw-token"), "c".repeat(40) + "\n");
        p.setProperty("realms", "uranium, coleslaw");
        p.setProperty("realm.uranium.name", "Uranium");
        p.setProperty("realm.uranium.conf", "authentic.conf");
        p.setProperty("realm.uranium.bake_dir", "bake-uranium");
        p.setProperty("realm.uranium.worlds", "1=127.0.0.1:44001, 2=127.0.0.1:44002");
        p.setProperty("realm.coleslaw.name", "Coleslaw");
        p.setProperty("realm.coleslaw.conf", "coleslaw.conf");
        p.setProperty("realm.coleslaw.bake_dir", "bake-coleslaw");
        p.setProperty("realm.coleslaw.worlds", "1001=127.0.0.1:44011");
        p.setProperty("realm.coleslaw.data_root", "coleslaw-root");
        p.setProperty("realm.coleslaw.feed_token_file", "coleslaw-token");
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
        assertEquals(dir.resolve("root/authentic.conf"), uranium.bake().realmConf(), "the shared data root");
        assertEquals(dir.resolve("coleslaw-root/coleslaw.conf"), coleslaw.bake().realmConf(), "a data root of its own");
        assertEquals(dir.resolve("cache"), coleslaw.bake().clientCache(), "the shared client cache");
        assertEquals(dir.resolve("bake-coleslaw"), coleslaw.bakeDir());
        assertEquals("t".repeat(40), uranium.feedToken());
        assertEquals("c".repeat(40), coleslaw.feedToken(), "a token of its own");
        assertEquals(
                List.of(1, 2, 1001),
                s.worlds().stream().map(MapSettings.FeedAddress::world).toList(),
                "realm by realm");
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
        shared.setProperty("worlds", "3=127.0.0.1:44003");
        assertTrue(assertThrows(IllegalArgumentException.class, () -> MapSettings.of(shared, dir))
                .getMessage()
                .startsWith("worlds is set per realm"));
        Properties sameWorld = twoRealms();
        sameWorld.setProperty("realm.coleslaw.worlds", "2=127.0.0.1:44012");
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

    @Test
    void theGameClientPlaysTheWorldsOfEveryRealm() throws Exception {
        Properties p = twoRealms();
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "");
        Files.writeString(dir.resolve("web.txt"), "2 wss://h:2/\n1001 wss://h:1001/\n");
        p.setProperty("play_client", "client");
        p.setProperty("play_addresses", "web.txt");
        MapSettings s = MapSettings.of(p, dir);
        assertNotNull(s.play());
        assertEquals(List.of(2, 1001), List.copyOf(s.play().servers().keySet()));
    }
}
