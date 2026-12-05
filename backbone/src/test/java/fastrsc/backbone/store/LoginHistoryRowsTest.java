package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Partitions;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.LoginHistory;
import java.time.YearMonth;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;
import java.util.List;
import java.util.OptionalInt;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The login history's rows (V6__login_history.sql) as a world's store writes them: a session opened and closed in one
 * batch or two, refusals with the account of their name, addresses parsed for {@code net}; the sessions an instance left
 * open closed as it goes down, and those written after it went down closed by the partitions' upkeep.
 */
class LoginHistoryRowsTest {

    private static final LoginHistory.Client CLIENT = new LoginHistory.Client("::ffff:10.1.2.3", 50_123, true, true, "Mozilla/5.0",
            "https://example.org", "203.0.113.9", "custom", 10010, true, 42L, "maphash");

    private String url;
    private Deployment deployment;
    private WorldNode three;
    private PgCharacterStore store;
    private CharacterRow alice;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "login history rows test", Endpoint.Mode.STEPPED);
        three = deployment.register(3, "Three", Fixtures.RADIUM, false);
        store = new PgCharacterStore(three, Fixtures.defaults(), 2);
        alice = store.create(Fixtures.registration("Alice", "pw")).join();
    }

    @AfterEach
    void down() {
        store.close();
        three.close();
        deployment.close();
    }

    private static LoginHistory.Snapshot at(int x) {
        return new LoginHistory.Snapshot(x, 648, 3, 27, 100L, 5_000L, 90_000L);
    }

    private String text(String sql) {
        return Pg.text(url, sql);
    }

    @Test
    void sessions_and_refusals_are_written_and_closed() throws Exception {
        LoginHistory.Sink sink = store.loginHistory();
        LoginHistory.Session one = new LoginHistory.Session(1, 1_000_000);
        LoginHistory.Session two = new LoginHistory.Session(2, 2_000_000);
        sink.write(List.of(new LoginHistory.OpenRow(one, alice.id(), "Alice", CLIENT, false, 64, at(120)),
                new LoginHistory.CloseRow(one, 1_060_000, LoginHistory.End.LOGOUT, null, at(121)),
                new LoginHistory.OpenRow(two, alice.id(), "Alice", CLIENT, true, 64, at(121)),
                new LoginHistory.RefusedRow(1_500_000, "ALICE", alice.id(), CLIENT, false, 3),
                new LoginHistory.RefusedRow(1_600_000, "nobody\0", 0, new LoginHistory.Client("not an address", 1, false, null, null, null,
                        null, null, 177, false, null, null), false, 7)));
        assertEquals(2L, Pg.one(url, "SELECT count(*) FROM game_session_log"));
        String account = "(SELECT account_id FROM characters WHERE id = " + alice.id() + ")";
        assertEquals("1000000|1060000|logout|f|120|121|3|27|100|5000|90000|" + three.instance() + "|1|3|" + three.realmId() + "|Alice|10.1.2.3|50123|t|t|Mozilla/5.0"
                + "|https://example.org|203.0.113.9|custom|10010|t|42|maphash|f|64",
                text("SELECT concat_ws('|', login_ms, logout_ms, logout_reason, logout_estimated, login_x, logout_x, logout_combat, logout_total,"
                        + " logout_coins, logout_wealth, logout_played_ms, instance, seq, world, realm, username, net, port, websocket, tls,"
                        + " user_agent, origin, forwarded_for, client_family, client_version, android, client_uid, client_hash, reconnect,"
                        + " response) FROM game_session_log WHERE seq = 1 AND account_id = " + account));
        assertEquals("::ffff:10.1.2.3", text("SELECT ip FROM game_session_log WHERE seq = 1"), "the address as the socket gave it");
        assertNull(text("SELECT logout_ms::text FROM game_session_log WHERE seq = 2"), "still open");

        // Asked again after its commit's answer was lost: the session written already stands.
        sink.write(List.of(new LoginHistory.OpenRow(one, alice.id(), "Alice", CLIENT, false, 64, at(120))));
        assertEquals(2L, Pg.one(url, "SELECT count(*) FROM game_session_log"));
        assertEquals("logout", text("SELECT logout_reason::text FROM game_session_log WHERE seq = 1"));

        sink.write(List.of(new LoginHistory.CloseRow(two, 1_999_000, LoginHistory.End.CONNECTION_LOST, "detail", null)));
        assertEquals("2000000|connection_lost|detail|f|t|t", text("SELECT concat_ws('|', logout_ms, logout_reason, logout_detail,"
                + " logout_estimated, logout_x IS NULL AND logout_total IS NULL, reconnect) FROM game_session_log WHERE seq = 2"),
                "a close in a later batch updates the row, never before its login");

        assertEquals("ALICE|" + text("SELECT " + account + "::text") + "|" + alice.id() + "|invalid_credentials|3|10.1.2.3",
                text("SELECT concat_ws('|', name, account_id, character_id, refusal, response, host(net)) FROM login_refusals"
                        + " WHERE at_ms = 1500000"));
        assertEquals("nobody�|attempts_exceeded|not an address|t", text("SELECT concat_ws('|', name, refusal, ip,"
                + " account_id IS NULL AND character_id IS NULL AND net IS NULL) FROM login_refusals WHERE at_ms = 1600000"));
    }

    @Test
    void the_instance_going_down_closes_what_it_left_open_and_the_upkeep_closes_the_orphans() throws Exception {
        long now = System.currentTimeMillis();
        // The migration made this month's partitions, so no row lands in the default one, which would keep its month's
        // from being made.
        String month = YearMonth.now(ZoneOffset.UTC).format(DateTimeFormatter.ofPattern("yyyyMM"));
        for (String table : List.of("game_session_log", "login_refusals")) {
            assertEquals(1L, Pg.one(url, "SELECT count(*) FROM pg_class WHERE relname = '" + table + "_" + month + "'"));
        }
        store.loginHistory().write(List.of(new LoginHistory.OpenRow(new LoginHistory.Session(1, now - 60_000), alice.id(), "Alice", CLIENT,
                false, 64, at(120))));
        long beat = Pg.one(url, "SELECT (extract(epoch FROM heartbeat) * 1000)::bigint FROM worlds WHERE number = 3");
        WorldNode again = deployment.register(3, "Three", Fixtures.RADIUM, true);
        try {
            assertEquals(beat + "|server_stop|t", text("SELECT concat_ws('|', logout_ms, logout_reason, logout_estimated) FROM"
                    + " game_session_log WHERE instance = " + three.instance()), "closed at the old instance's last heartbeat");

            // Written by the old instance's writer after it went down: no going down is left to close it.
            store.loginHistory().write(List.of(new LoginHistory.OpenRow(new LoginHistory.Session(2, now - 30_000), alice.id(), "Alice",
                    CLIENT, false, 64, at(120))));
            try (PgCharacterStore live = new PgCharacterStore(again, Fixtures.defaults(), 1)) {
                live.loginHistory().write(List.of(new LoginHistory.OpenRow(new LoginHistory.Session(1, now - 10_000), alice.id(), "Alice",
                        CLIENT, false, 64, at(120))));
            }
            Partitions.Pass p = Partitions.upkeep(deployment.db(), now / 1000, OptionalInt.empty(), line -> {});
            assertEquals(1, p.closed(), "the orphan alone: the up instance's session stays open");
            assertEquals("server_stop|t", text("SELECT concat_ws('|', logout_reason, logout_estimated) FROM game_session_log WHERE seq = 2"));
            assertEquals(1L, Pg.one(url, "SELECT count(*) FROM game_session_log WHERE logout_ms IS NULL AND instance = " + again.instance()));
            assertEquals("game_session_log_" + month, Pg.text(url, "SELECT DISTINCT tableoid::regclass::text FROM game_session_log"));
            store.loginHistory().write(List.of(new LoginHistory.RefusedRow(now, "x", 0, CLIENT, false, 4)));
            assertEquals("login_refusals_" + month, text("SELECT tableoid::regclass::text FROM login_refusals"));
        } finally {
            again.close();
        }
    }

    @Test
    void an_address_is_parsed_as_a_literal_alone() {
        assertEquals("10.1.2.3", LoginHistoryRows.net("::ffff:10.1.2.3"));
        assertEquals("2001:db8:0:0:0:0:0:1", LoginHistoryRows.net("2001:db8::1"));
        assertEquals("fe80:0:0:0:0:0:0:1", LoginHistoryRows.net("fe80::1%eth0"));
        assertEquals("2001:db8:0:0:0:0:0:1", LoginHistoryRows.net("[2001:db8::1]"));
        assertNull(LoginHistoryRows.net("localhost"));
        assertNull(LoginHistoryRows.net(""));
        assertTrue(LoginHistoryRows.refusedRow(new RuntimeException(new java.sql.SQLException("duplicate", "23505"))));
        assertTrue(LoginHistoryRows.refusedRow(new java.sql.SQLException("out of range", "22003")));
        assertTrue(!LoginHistoryRows.refusedRow(new RuntimeException(new java.sql.SQLException("connection lost", "08006"))));
        assertEquals("other", LoginHistoryRows.refusal(99));
        assertEquals("not_accepting", LoginHistoryRows.refusal(24));
    }
}
