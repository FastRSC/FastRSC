package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A change of an online player's account state in play (its group, a mute) is written to the account at the next tick
 * boundary, before and apart from the player's save, where upstream's store has it only at that save:
 * a deliberate deviation (design §2, D-account-state-at-once).
 */
@SuppressWarnings("try")
class AccountChangeLiveTest {

    private static String account(String name) {
        return "(SELECT id FROM accounts WHERE lower(username) = '" + name + "')";
    }

    /** The user owning the account {@code name}, as a subquery. */
    private static String user(String name) {
        return "(SELECT user_id FROM accounts WHERE lower(username) = '" + name + "')";
    }

    /**
     * The transaction that last wrote the character's row, once the login's stamp of it has landed: a live world writes
     * the stamp off the game thread as the player joins (Logins.stampLogin), so the player can be online before it.
     */
    private static long writer(LiveWorld world, String name) throws Exception {
        long stamp = world.of(name, q -> q.loginStamp);
        LiveWorld.waitFor(() -> world.one("SELECT last_login_ws FROM characters WHERE account_id = " + account(name)) == stamp,
                name + "'s login stamped");
        return world.one("SELECT xmin::text::bigint FROM characters WHERE account_id = " + account(name));
    }

    /**
     * The login's stamp landing after the player is online: held back in the database until the test lets it go, the
     * row's last writer read as soon as the player is online is not the login's last write, and the one {@link #writer}
     * reads is.
     */
    @Test
    void the_rows_last_writer_is_read_once_the_logins_stamp_has_landed(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("late", 10, 120, 648))) {
            world.exec("CREATE TABLE stamp_gate (open boolean)");
            world.exec("CREATE FUNCTION stamp_waits() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " IF NEW.last_login_ws IS DISTINCT FROM OLD.last_login_ws THEN"
                    + " WHILE NOT EXISTS (SELECT 1 FROM stamp_gate) LOOP PERFORM pg_sleep(0.02); END LOOP; END IF;"
                    + " RETURN NEW; END $$");
            world.exec("CREATE TRIGGER stamp_waits BEFORE UPDATE ON characters FOR EACH ROW EXECUTE FUNCTION stamp_waits()");
            try (LiveWorld.Client c = world.logIn("late")) {
                long online = world.one("SELECT xmin::text::bigint FROM characters WHERE account_id = " + account("late"));
                Thread opener = Thread.ofVirtual().start(() -> {
                    try {
                        Thread.sleep(500);
                        world.exec("INSERT INTO stamp_gate VALUES (true)");
                    } catch (Exception e) {
                        throw new IllegalStateException(e);
                    }
                });
                long stamped = writer(world, "late");
                opener.join();
                assertTrue(online != stamped, "the stamp wrote the row after the player was online");
                assertEquals(stamped, writer(world, "late"));
            }
        }
    }

    @Test
    void a_change_in_play_is_the_accounts_at_once_and_the_save_leaves_it(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("muted", 10, 120, 648));
                LiveWorld.Client c = world.logIn("muted")) {
            Player p = world.online("muted");
            long saved = writer(world, "muted");
            world.call(() -> {
                p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.GLOBAL_MUTE, -1L);
                p.groupId = 4;
                return null;
            });
            LiveWorld.waitFor(() -> world.one("SELECT rank FROM users WHERE id = " + user("muted")) == 4
                    && world.one("SELECT count(*) FROM users WHERE id = " + user("muted") + " AND global_mute_until_ms = -1") == 1,
                    "the account holds the change");
            assertEquals(saved, writer(world, "muted"), "no save wrote it");
            assertEquals(1, world.one("SELECT version FROM accounts WHERE id = " + account("muted")));
            assertEquals(1, world.one("SELECT count(*) FROM staff_actions WHERE action = 'in play' AND account_id = " + account("muted")));
        }
    }

    /** The stored end of the user's regular mute; null for none. */
    private static Long stored(LiveWorld world, String name) throws Exception {
        try (java.sql.Connection c = world.sql(); java.sql.Statement s = c.createStatement();
                java.sql.ResultSet rs = s.executeQuery("SELECT mute_until_ms FROM users WHERE id = " + user(name))) {
            return rs.next() ? rs.getObject(1, Long.class) : null;
        }
    }

    /**
     * A mute's end is game time, which on a live world is the wall clock: a 30-minute mute set in play is stored as it is,
     * 30 minutes from now by the wall clock, and one the tools stored by the wall clock is played as it is.
     */
    @Test
    void a_mutes_end_is_stored_on_the_wall_clock_and_played_on_the_game_clock(@TempDir Path dir) throws Exception {
        long thirty = 30 * 60_000L;
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("muted", 10, 120, 648),
                new LiveWorld.Character("other", 10, 121, 648))) {
            try (LiveWorld.Client c = world.logIn("muted")) {
                Player p = world.online("muted");
                long set = world.call(() -> {
                    long e = world.server.world().wallTime() + thirty;
                    p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, e);
                    return e;
                });
                LiveWorld.waitFor(() -> stored(world, "muted") != null, "the mute stored");
                assertEquals(set, stored(world, "muted"), "stored as played");
                long off = stored(world, "muted") - (System.currentTimeMillis() + thirty);
                assertTrue(Math.abs(off) < 60_000, "thirty minutes from now by the wall clock, off by " + off);
            }
            long end = System.currentTimeMillis() + thirty;
            world.exec("UPDATE users SET mute_until_ms = " + end + " WHERE id = " + user("other"));
            try (LiveWorld.Client c = world.logIn("other")) {
                assertEquals(end, (long) world.of("other", q -> q.flags.muteExpires()), "played as stored");
                long left = world.of("other", q -> q.flags.muteExpires() - world.server.world().wallTime());
                assertTrue(Math.abs(left - thirty) < 60_000, "thirty minutes from the world's now, off by " + (left - thirty));
            }
        }
    }
}
