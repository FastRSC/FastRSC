package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.TcpProxy;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.social.Wire;
import fastrsc.server.GameServer;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.social.StaffOrder;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.BooleanSupplier;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A session a world holds with no player behind it, on a running world over real sockets: an operator's rename parked
 * with that world is asked again by it at most once a pause while nothing there holds the session, not at every bus
 * delivery, and made once, without a login, when the session is free; one a claim's lost answer left is released by
 * the world once its database answers again. Needs {@code -Dfastrsc.dataRoot}.
 */
class OrphanedSessionTest {

    private static void await(BooleanSupplier done, Duration within, String what) throws InterruptedException {
        long deadline = System.nanoTime() + within.toNanos();
        while (!done.getAsBoolean()) {
            if (System.nanoTime() > deadline) {
                throw new AssertionError("not within " + within + ": " + what);
            }
            Thread.sleep(50);
        }
    }

    private static Accounts accounts(Deployment tools, Path dir) {
        return new Accounts(tools, Map.of(Fixtures.RADIUM, Accounts.RealmRules.DEFAULT, Fixtures.KIMCHI, Accounts.RealmRules.DEFAULT),
                () -> null, id -> null, dir, System::currentTimeMillis);
    }

    /** The renames parked on the bus so far, each with the world and epoch it was parked at. */
    private static List<String> parked(Deployment d) throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = d.db().connection(); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT body FROM bus_messages WHERE kind = " + Wire.STAFF + " ORDER BY id")) {
            while (rs.next()) {
                if (Wire.staff(rs.getBytes(1)).order() instanceof StaffOrder.RenameParked p) {
                    out.add(p.rename().newName() + " at " + p.heldWorld() + "@" + p.heldEpoch());
                }
            }
            c.commit();
        }
        return out;
    }

    /**
     * A claim whose commit landed while the world's connections were cut, its login answered 0: the rename parked with
     * world 1 meanwhile is made once the world, its database back, releases the session, without a login.
     */
    @Test
    void a_rename_parked_against_a_lost_claims_session_is_made_once_it_is_released(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Deployed.accounts(url, root, "alice");
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Worlds worlds = Worlds.boot(Deployed.config(Pg.url(proxy.port(), database), root, dir, 1));
                Deployment tools = Fixtures.pg(url, "tools", Endpoint.Mode.STEPPED)) {
            Accounts accounts = accounts(tools, dir);
            int port = worlds.worlds().getFirst().server().port();

            // The claim's commit stalls past its statement while the world's connections are cut: the login is answered 0,
            // its claim lands.
            Pg.exec(url, "CREATE SEQUENCE stalls");
            Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " IF nextval('stalls') = 1 THEN PERFORM pg_sleep(3); END IF; RETURN NULL; END $$");
            Pg.exec(url, "CREATE CONSTRAINT TRIGGER stall AFTER UPDATE ON game_sessions DEFERRABLE INITIALLY DEFERRED"
                    + " FOR EACH ROW EXECUTE FUNCTION stall()");
            try (Client alice = Client.connect(port, "alice")) {
                alice.sendLogin(Deployed.PASSWORD, keys);
                await(() -> Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'") > 0, Duration.ofSeconds(10),
                        "the claim's commit stalls");
                proxy.partition();
                assertEquals(0, alice.answer(), "the login answered as a database failure");
            }
            await(() -> Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world = 1") == 1, Duration.ofSeconds(10), "the claim lands");
            long epoch = Pg.one(url, "SELECT epoch FROM game_sessions");

            assertTrue(accounts.rename("alice", "Alicia", false, "", "operator").atLogout(), "parked with world 1, which holds the session");
            proxy.heal();

            List<Integer> counts = new ArrayList<>();
            long deadline = System.nanoTime() + Duration.ofSeconds(20).toNanos();
            while (Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Alicia'") == 0 && System.nanoTime() < deadline) {
                counts.add(parked(tools).size());
                Thread.sleep(500);
            }
            System.out.println("renames parked on the bus, every 500 ms after the heal: " + counts + "; at the end " + parked(tools));
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Alicia'"), "renamed without a login");
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM account_former_names"), "renamed once");
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"), "the session released");
            // The release keeps the epoch, and the rename of the free session moves it on.
            assertEquals(epoch + 1, Pg.one(url, "SELECT epoch FROM game_sessions"));
            assertEquals(new Accounts.Rename("Alicia", "Alyx", 0, "Alicia", false), accounts.rename("Alicia", "Alyx", false, "", "operator"));
        }
    }

    /**
     * A session world 1 holds with nothing behind it and no doubt of its store's to settle, as a lost claim leaves one
     * until then: the store parks the rename straight back with world 1, which asks again once a pause rather than at
     * every delivery; once the session is free, the next ask makes it, once.
     */
    @Test
    void a_rename_parked_straight_back_is_asked_again_once_a_pause(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, "alice");
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1));
                Deployment tools = Fixtures.pg(url, "tools", Endpoint.Mode.STEPPED)) {
            Accounts accounts = accounts(tools, dir);
            Pg.exec(url, "INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters");
            Pg.exec(url, "UPDATE game_sessions SET epoch = epoch + 1, world = 1, instance = (SELECT instance FROM worlds WHERE number = 1)");
            Pg.exec(url, "UPDATE characters SET holder = (SELECT epoch FROM game_sessions)");
            assertTrue(accounts.rename("alice", "Alicia", false, "", "operator").atLogout(), "parked with world 1, which holds the session");
            // The pause is the world's game time (GameServer.RENAME_BOUNCE_PAUSE_MS), which is what bounds its asks.
            GameServer one = worlds.worlds().getFirst().server();
            long from = one.call(() -> fastrsc.server.WorldAccess.world(one).gameTime(), 60_000);
            List<Integer> counts = new ArrayList<>();
            long to = from;
            while (to - from < 7_000) {
                Thread.sleep(500);
                counts.add(parked(tools).size());
                to = one.call(() -> fastrsc.server.WorldAccess.world(one).gameTime(), 60_000);
            }
            System.out.println("renames parked on the bus, every 500 ms: " + counts + " over " + (to - from) + " ms of game time");
            // The tools' park, the world's first ask parked straight back, and one ask a pause after that.
            long pauses = (to - from) / 5_000;
            assertTrue(counts.getLast() <= 2 + pauses, "asked again once a pause: " + counts + " in " + pauses + " pauses");
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Alicia'"));

            Pg.exec(url, "UPDATE game_sessions SET world = NULL, instance = NULL");
            Pg.exec(url, "UPDATE characters SET holder = 0");
            await(() -> Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Alicia'") == 1, Duration.ofSeconds(15),
                    "made once the session is free");
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM account_former_names"), "renamed once");
        }
    }
}
