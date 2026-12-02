package fastrsc.world.config;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ConfigParserTest {

    @TempDir
    Path dir;

    private static Map<String, String> lines(String... lines) {
        Map<String, String> m = new HashMap<>();
        for (String l : lines) {
            ConfSettings.readLine(m, l);
        }
        return m;
    }

    @Test
    void yamlLinesFollowYmlReader() {
        Map<String, String> m = lines(
                "world:",
                "\tgame_tick: 640 # ms per tick",
                "\tgame_tick: 430",
                "\t# walking_tick: 1",
                "\tidle_timer: 5 #",
                "\tdb_host: localhost:3306",
                "\tdiscord_url: https://example.invalid:443/hook",
                "\tdb_table_prefix: # leave blank",
                "\trestart_hour: 7 # at 7:00AM",
                "\tserver_name: null",
                "\tserver_name: Second",
                "\twelcome_text: First",
                "\twelcome_text: NULL");
        assertEquals("640", m.get("game_tick"), "the first value of a key stays");
        assertFalse(m.containsKey("walking_tick"), "a comment before the colon hides the line");
        assertFalse(m.containsKey("idle_timer"), "a trailing # with nothing after it hides the whole line");
        assertEquals("localhost:3306", m.get("db_host"));
        assertFalse(m.containsKey("discord_url"), "four parts set nothing");
        assertEquals("", m.get("db_table_prefix"));
        assertEquals("7", m.get("restart_hour"));
        assertEquals("null", m.get("server_name"), "a non-null value never replaces");
        assertEquals("NULL", m.get("welcome_text"), "a null value always replaces");
        assertFalse(m.containsKey("world"));
    }

    private ServerConfig parse(String... confLines) {
        Map<String, String> m = new HashMap<>();
        for (String l : confLines) {
            ConfSettings.readLine(m, l);
        }
        return ConfigParser.parse(new ConfSettings(m), dir, "test.conf");
    }

    @Test
    void defaultsAreUpstreams() {
        ServerConfig c = parse();
        assertEquals(DatabaseType.SQLITE, c.database().dbType());
        assertEquals(640, c.game().gameTick());
        assertEquals(640 * 3 - 20, c.game().millisecondsBetweenCasts());
        assertEquals(100, c.game().basedMapData(), "the key's default, not the field initialiser's 64");
        assertEquals(2000, c.game().maxPlayers());
        assertEquals(List.of("Half of a key", "Half Dragon Square Shield"), c.kills().valuableDrops());
        assertEquals(30000, c.custom().timedEventInterval());
        assertTrue(c.game().wantFeatureWebsockets());
    }

    @Test
    void misnamedKeysAreNeverRead() {
        ServerConfig c = parse("game_tick: 430", "milliseconds_between_spells: 1", "timed_events_interval: 5");
        assertEquals(430 * 3 - 20, c.game().millisecondsBetweenCasts());
        assertEquals(30000, c.custom().timedEventInterval());
    }

    @Test
    void derivedSettings() {
        ServerConfig c = parse("server_port: 5000", "ws_server_port: 5000", "want_feature_websockets: true",
                "want_bank_pins: true", "tolerate_bank_pins: true",
                "want_discord_auction_updates: true", "discord_auction_webhook_url: null",
                "want_discord_bot: true", "cross_chat_channel: 0",
                "valuable_drop_items: a,,b,,");
        assertFalse(c.game().wantFeatureWebsockets());
        assertTrue(c.bank().wantBankPins());
        assertFalse(c.bank().tolerateBankPins());
        assertFalse(c.discord().wantDiscordAuctionUpdates());
        assertFalse(c.discord().wantDiscordBot());
        assertEquals(List.of("a", "", "b"), c.kills().valuableDrops(), "String.split drops trailing empties");
    }

    @Test
    void malformedValuesStopTheServer() {
        assertEquals("Error reading value for key \"game_tick\" For input string: \"640.0\". Should be an integer. Terminating server.",
                assertThrows(ConfigException.class, () -> parse("game_tick: 640.0")).getMessage());
        assertThrows(ConfigException.class, () -> parse("idle_timer: 0x10"));
        assertThrows(ConfigException.class, () -> parse("idle_timer:  "));
        assertThrows(ConfigException.class, () -> parse("member_world: yes"));
        assertThrows(ConfigException.class, () -> parse("cross_chat_channel: 3000000000"), "a long field read as an int");
        assertEquals(5, parse("idle_timer: +5").game().idleTimer());
        assertTrue(parse("member_world: TRUE").game().memberWorld());
        assertEquals(1000.0, parse("combat_exp_rate: 1e3").game().combatExpRate());
        assertEquals(2.0, parse("combat_exp_rate: 2f").game().combatExpRate());
    }

    @Test
    void theFirstMalformedKeyInUpstreamOrderIsReported() {
        ConfigException e = assertThrows(ConfigException.class, () -> parse("view_distance: x", "game_tick: y"));
        assertTrue(e.getMessage().contains("\"game_tick\""), e.getMessage());
    }

    @Test
    void databaseTypes() {
        assertEquals(DatabaseType.MYSQL, DatabaseType.resolve("mysql"));
        assertEquals(DatabaseType.SQLITE, DatabaseType.resolve("SQLite"));
        assertEquals(DatabaseType.SQLITE, DatabaseType.resolve("1"));
        assertEquals(DatabaseType.MYSQL, DatabaseType.resolve("0"));
        assertEquals(DatabaseType.MYSQL, DatabaseType.resolve("7"), "an unknown number is MySQL");
        assertEquals(DatabaseType.SQLITE, DatabaseType.resolve("postgres"));
        assertEquals(DatabaseType.SQLITE, DatabaseType.resolve(null));
    }

    @Test
    void globalRulesAreReadOnlyWhenWanted() throws IOException {
        assertEquals(List.of(), parse().custom().globalRules());
        assertFalse(parse("want_global_rules_agreement: true").custom().wantGlobalRulesAgreement(), "no file turns it off");
        Files.writeString(dir.resolve("globalrules.txt"), "one\r\ntwo\n");
        ServerConfig c = parse("want_global_rules_agreement: true");
        assertTrue(c.custom().wantGlobalRulesAgreement());
        assertEquals(List.of("one", "two"), c.custom().globalRules());
    }

    @Test
    void localConfWinsOverTheWorldsConf() throws IOException {
        Files.writeString(dir.resolve("connections.conf"), "db_name: fromConnections\ngame_tick: 1\n");
        Files.writeString(dir.resolve("world.conf"), "game_tick: 2\nworld_number: 3\n");
        ConfSettings.Loaded l = ConfSettings.forServer(dir, "world.conf");
        assertEquals("world.conf", l.configFile());
        assertEquals("1", l.settings().get("game_tick").orElseThrow(), "connections.conf is read first");
        assertEquals("3", l.settings().get("world_number").orElseThrow());
        Files.writeString(dir.resolve("local.conf"), "world_number: 9\n");
        l = ConfSettings.forServer(dir, "world.conf");
        assertEquals("local.conf", l.configFile());
        assertEquals("9", l.settings().get("world_number").orElseThrow());
        Files.delete(dir.resolve("local.conf"));
        assertEquals("Default values", ConfSettings.forServer(dir, "missing.conf").configFile());
        Files.delete(dir.resolve("connections.conf"));
        assertThrows(ConfigException.class, () -> ConfSettings.forServer(dir, "world.conf"));
    }
}
