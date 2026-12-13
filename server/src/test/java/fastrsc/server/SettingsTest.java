package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.util.Map;
import java.util.Optional;
import org.junit.jupiter.api.Test;

/**
 * Which database a world may run on: a scratch one only under the test capability, one it names otherwise; what a
 * "not built" refusal does; which game logs are kept.
 */
class SettingsTest {

    private static final String HOST = "localhost:5432";

    private static Settings read(Map<String, String> keys) {
        return Settings.read(ConfSettings.empty().override(keys), 640, false);
    }

    @Test
    void a_scratch_store_needs_the_test_capability() {
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_scratch", "true")));
        assertEquals(new Settings.Store(HOST, "postgres", true, "postgres", Optional.empty()),
                read(Map.of("store_host", HOST, "store_scratch", "true", "test_capability", "true")).store().orElseThrow());
    }

    @Test
    void a_live_world_names_its_database() {
        assertThrows(ConfigException.class, () -> read(Map.of()));
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST)));
        Settings.Store s = read(Map.of("store_host", HOST, "store_database", "fastrsc")).store().orElseThrow();
        assertEquals(new Settings.Store(HOST, "fastrsc", false, "postgres", Optional.empty()), s);
        assertEquals("jdbc:postgresql://localhost:5432/fastrsc", s.url());
        assertEquals(new Settings.Store(HOST, "fastrsc", false, "game", Optional.of("pw")), read(Map.of("store_host", HOST, "store_database",
                "fastrsc", "store_user", "game", "store_password_file", "pw")).store().orElseThrow());
    }

    @Test
    void a_live_world_contains_a_not_built_refusal_and_a_test_one_stops() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals(NotBuilt.Mode.CONTAIN, read(live).notBuilt());
        assertEquals(NotBuilt.Mode.STOP, read(Map.of("store_host", HOST, "store_scratch", "true", "test_capability", "true")).notBuilt());
        assertEquals(NotBuilt.Mode.STOP, read(Map.of("store_host", HOST, "store_database", "fastrsc", "not_built", "stop")).notBuilt());
        assertEquals(NotBuilt.Mode.CONTAIN, read(Map.of("store_host", HOST, "store_scratch", "true", "test_capability", "true",
                "not_built", "contain")).notBuilt());
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "not_built", "skip")));
    }

    @Test
    void a_world_on_its_deployments_store_names_none() {
        assertThrows(ConfigException.class, () -> Settings.read(ConfSettings.empty().override(Map.of("store_host", HOST)), 640, true));
        assertEquals(Optional.empty(), Settings.read(ConfSettings.empty().override(Map.of()), 640, true).store());
    }

    @Test
    void a_rock_stays_empty_its_whole_time_unless_rock_respawn_percent_says_otherwise() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals(100, read(live).rockRespawnPercent());
        assertEquals(25, read(Map.of("store_host", HOST, "store_database", "fastrsc", "rock_respawn_percent", "25")).rockRespawnPercent());
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "rock_respawn_percent", "0")));
    }

    /**
     * The key that once turned uncapped experience on is refused at boot where it disagrees with
     * {@code want_experience_cap}, which a deliberate deviation (design §2, D-uncapped-experience) follows, so a conf is
     * never booted other than its operator meant; where it agrees it is taken.
     */
    @Test
    void the_retired_uncapped_experience_key_is_refused() {
        for (String[] c : new String[][] {{"true", "true"}, {"false", "false"}, {"false", null}}) {
            Map<String, String> m = new java.util.HashMap<>(Map.of("store_host", HOST, "store_database", "fastrsc", "uncapped_experience", c[0]));
            if (c[1] != null) {
                m.put("want_experience_cap", c[1]);
            }
            ConfigException e = assertThrows(ConfigException.class, () -> read(m), java.util.Arrays.toString(c));
            assertTrue(e.getMessage().contains("want_experience_cap"), e.getMessage());
        }
        read(Map.of("store_host", HOST, "store_database", "fastrsc", "uncapped_experience", "true", "want_experience_cap", "false"));
        read(Map.of("store_host", HOST, "store_database", "fastrsc", "uncapped_experience", "true"));
        read(Map.of("store_host", HOST, "store_database", "fastrsc", "uncapped_experience", "false", "want_experience_cap", "true"));
    }

    /** A deliberate deviation (design §2, D-password-logins): on unless set, and a value other than true or false refused. */
    @Test
    void a_game_password_logs_in_unless_password_logins_is_off() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals(true, read(live).passwordLogins());
        assertEquals(false, read(Map.of("store_host", HOST, "store_database", "fastrsc", "password_logins", "false")).passwordLogins());
        assertEquals(true, read(Map.of("store_host", HOST, "store_database", "fastrsc", "password_logins", "true")).passwordLogins());
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "password_logins", "no")));
    }

    /** A deliberate deviation (design §2, D-password-changes): on unless set, and a value other than true or false refused. */
    @Test
    void a_password_changes_in_game_unless_password_changes_is_off() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals(true, read(live).passwordChanges());
        assertEquals(false, read(Map.of("store_host", HOST, "store_database", "fastrsc", "password_changes", "false")).passwordChanges());
        assertEquals(true, read(Map.of("store_host", HOST, "store_database", "fastrsc", "password_changes", "true")).passwordChanges());
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "password_changes", "no")));
    }

    /**
     * On unless set, and a value other than true or false refused; off, recovery questions and contact details are not
     * kept and no password is recovered, a deliberate deviation (design §2, D-security-details-unkept, D-no-recovery).
     */
    @Test
    void recovery_questions_and_contact_details_are_kept_unless_account_recovery_is_off() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals(true, read(live).accountRecovery());
        assertEquals(false, read(Map.of("store_host", HOST, "store_database", "fastrsc", "account_recovery", "false")).accountRecovery());
        assertEquals(true, read(Map.of("store_host", HOST, "store_database", "fastrsc", "account_recovery", "true")).accountRecovery());
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "account_recovery", "no")));
    }

    @Test
    void a_taken_spawn_stays_gone_its_whole_time_unless_item_respawn_percent_says_otherwise() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals(100, read(live).itemRespawnPercent());
        assertEquals(40, read(Map.of("store_host", HOST, "store_database", "fastrsc", "item_respawn_percent", "40")).itemRespawnPercent());
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "item_respawn_percent", "0")));
    }

    @Test
    void the_population_that_cuts_a_rocks_an_items_and_an_npcs_ticks_is_jagexs_unless_set() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals(Settings.JAGEX_RESPAWN_POPULATION, read(live).respawnPopulation());
        assertEquals(0, read(Map.of("store_host", HOST, "store_database", "fastrsc", "respawn_population", "0")).respawnPopulation());
        assertEquals(1000, read(Map.of("store_host", HOST, "store_database", "fastrsc", "respawn_population", "1000")).respawnPopulation());
        assertEquals(500, read(Map.of("store_host", HOST, "store_database", "fastrsc", "respawn_population", "500")).respawnPopulation());
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "respawn_population", "1")));
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "respawn_population", "-5")));
    }

    @Test
    void every_game_log_is_kept_unless_game_logs_names_them() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals(java.util.EnumSet.allOf(fastrsc.server.persist.GameLogRow.Table.class), read(live).gameLogs());
        assertEquals(java.util.EnumSet.of(fastrsc.server.persist.GameLogRow.Table.CHAT_LOGS, fastrsc.server.persist.GameLogRow.Table.GAME_REPORTS),
                read(Map.of("store_host", HOST, "store_database", "fastrsc", "game_logs", "Chat, reports")).gameLogs());
        assertEquals(java.util.Set.of(), read(Map.of("store_host", HOST, "store_database", "fastrsc", "game_logs", "none")).gameLogs());
        assertThrows(ConfigException.class, () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "game_logs", "deaths")));
    }

    /**
     * The reference's harness keys, which upstream has none of, need the test capability: {@code duration_tick} as
     * {@code lockstep}, {@code boot_seed} and {@code clock_origin} do, since it rescales the timers upstream gives in fixed
     * milliseconds.
     */
    @Test
    void the_harness_keys_need_the_test_capability() {
        for (String key : new String[] {"lockstep", "boot_seed", "clock_origin", "duration_tick"}) {
            String value = key.equals("lockstep") ? "true" : "640";
            ConfigException e = assertThrows(ConfigException.class,
                    () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", key, value)), key);
            assertEquals("lockstep, boot_seed, clock_origin and duration_tick need test_capability", e.getMessage());
        }
        assertEquals(430, Settings.read(ConfSettings.empty().override(Map.of("store_host", HOST, "store_database", "fastrsc")), 430, false)
                .durationTick(), "unset, the game tick");
        assertEquals(640, Settings.read(ConfSettings.empty().override(Map.of("store_host", HOST, "store_scratch", "true", "test_capability",
                "true", "duration_tick", "640")), 430, false).durationTick());
    }

    /** {@code digest}: kept under the test capability unless set false, and never without it. */
    @Test
    void the_digest_is_kept_under_the_test_capability_unless_set_false() {
        Map<String, String> test = Map.of("store_host", HOST, "store_scratch", "true", "test_capability", "true");
        assertTrue(read(test).digest());
        java.util.HashMap<String, String> off = new java.util.HashMap<>(test);
        off.put("digest", "false");
        assertFalse(read(off).digest());
        assertFalse(read(Map.of("store_host", HOST, "store_database", "fastrsc")).digest(), "no test capability, no digest");
        ConfigException e = assertThrows(ConfigException.class,
                () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "digest", "false")));
        assertEquals("digest needs test_capability", e.getMessage());
    }

    /** {@code npc_sleep}: off unless set, and never without the test capability. */
    @Test
    void npcs_sleep_only_when_set_under_the_test_capability() {
        Map<String, String> test = Map.of("store_host", HOST, "store_scratch", "true", "test_capability", "true");
        assertFalse(read(test).npcSleep());
        java.util.HashMap<String, String> on = new java.util.HashMap<>(test);
        on.put("npc_sleep", "true");
        assertTrue(read(on).npcSleep());
        ConfigException e = assertThrows(ConfigException.class,
                () -> read(Map.of("store_host", HOST, "store_database", "fastrsc", "npc_sleep", "true")));
        assertEquals("npc_sleep needs test_capability", e.getMessage());
    }

    /** {@code ws_server_path}: upstream's {@code /} unless set. A deliberate deviation (design §2, D-ws-server-path). */
    @Test
    void the_websocket_path_is_upstreams_unless_set() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals("/", read(live).wsServerPath());
        java.util.Map<String, String> set = new java.util.HashMap<>(live);
        set.put("ws_server_path", "/ws/1001");
        assertEquals("/ws/1001", read(set).wsServerPath());
        for (String bad : new String[] {"ws/1001", "/ws 1001", "/ws/1001?x=1", "/ws/\\1001", "//evil", "/ws/%31", "/ws/1/", ""}) {
            if (bad.isEmpty()) {
                continue;
            }
            set.put("ws_server_path", bad);
            assertThrows(ConfigException.class, () -> read(set), bad);
        }
    }

    /** {@code ws_origins}: any origin unless set. A deliberate deviation (design §2, D-ws-origins). */
    @Test
    void the_websocket_origins_are_any_unless_set() {
        Map<String, String> live = Map.of("store_host", HOST, "store_database", "fastrsc");
        assertEquals(java.util.List.of(), read(live).wsOrigins());
        java.util.Map<String, String> set = new java.util.HashMap<>(live);
        set.put("ws_origins", "https://fastrsc.example.org http://127.0.0.1:43620");
        assertEquals(java.util.List.of("https://fastrsc.example.org", "http://127.0.0.1:43620"), read(set).wsOrigins());
        for (String bad : new String[] {"fastrsc.example.org", "https://fastrsc.example.org/", "https://*.example.org"}) {
            set.put("ws_origins", bad);
            assertThrows(ConfigException.class, () -> read(set), bad);
        }
    }
}
