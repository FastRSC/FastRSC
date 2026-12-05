package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.bus.Endpoint;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * {@code V21__public_handles}: every user made before it gets a handle of its own, 8 characters of the base32 alphabet
 * without i, l, o and u, and every login token one of 32 hex characters; a user or token made after it takes one from
 * the column's default.
 */
class PublicHandlesMigrationTest {

    private static final String USER_HANDLE = "[0-9a-hjkmnp-tv-z]{8}";

    @Test
    @SuppressWarnings("try")
    void every_user_and_token_gets_a_handle() throws Exception {
        String url = Pg.fresh();
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        for (String m : Database.MIGRATIONS) {
            if (m.equals("V21__public_handles")) {
                break;
            }
            String sql = script(m);
            Pg.exec(url, sql);
            Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('" + m + "', '" + Database.checksum(sql) + "')");
        }
        Pg.exec(url, "INSERT INTO users (label, created_ms) SELECT 'user ' || i, 0 FROM generate_series(1, 500) i");
        Pg.exec(url, "INSERT INTO login_tokens (token_hash, kind, user_id, created_ms, expires_ms, idle_ms, label)"
                + " SELECT decode(lpad(to_hex(id), 8, '0'), 'hex'), CASE WHEN id % 2 = 0 THEN 'launcher' ELSE 'runner' END, id, 0, 1, 1, 'box'"
                + " FROM users WHERE id <= 20");
        try (Deployment d = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            assertEquals("500 500 0", Pg.text(url, "SELECT count(*) || ' ' || count(DISTINCT handle) || ' '"
                    + " || count(*) FILTER (WHERE handle !~ '^" + USER_HANDLE + "$') FROM users"), "one of its own each");
            assertEquals("20 20 0", Pg.text(url, "SELECT count(*) || ' ' || count(DISTINCT handle) || ' '"
                    + " || count(*) FILTER (WHERE handle !~ '^[0-9a-f]{32}$') FROM session_tokens"));
            Pg.exec(url, "INSERT INTO users (label, created_ms) VALUES ('later', 0)");
            assertTrue(Pg.text(url, "SELECT handle FROM users WHERE label = 'later'").matches(USER_HANDLE), "the default's");
            Pg.exec(url, "INSERT INTO session_tokens (token_hash, kind, user_id, created_ms, expires_ms, idle_ms)"
                    + " SELECT '\\xff'::bytea, 'launcher', id, 0, 1, 1 FROM users WHERE label = 'later'");
            assertTrue(Pg.text(url, "SELECT handle FROM session_tokens WHERE token_hash = '\\xff'::bytea").matches("[0-9a-f]{32}"));
        }
    }

    private static String script(String name) {
        try (InputStream in = Database.class.getResourceAsStream("db/" + name + ".sql")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }
}
