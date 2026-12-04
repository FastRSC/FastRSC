package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Rows;
import fastrsc.backbone.TcpProxy;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.SessionHeld;
import fastrsc.server.persist.SessionLost;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** One session per identity across the deployment: two worlds in one JVM against one Postgres (design §8). */
class SessionsTest {

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private WorldNode two;
    private PgCharacterStore a;
    private PgCharacterStore b;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "sessions test", Endpoint.Mode.STEPPED);
        one = deployment.register(1, "One", Fixtures.RADIUM, false);
        two = deployment.register(2, "Two", Fixtures.RADIUM, false);
        a = new PgCharacterStore(one, Fixtures.defaults(), 2);
        b = new PgCharacterStore(two, Fixtures.defaults(), 2);
        a.create(Fixtures.registration("Alice", "pw")).join();
    }

    @AfterEach
    void down() {
        a.close();
        b.close();
        one.close();
        two.close();
        deployment.close();
    }

    private static <T> Throwable failure(java.util.concurrent.CompletableFuture<T> f) {
        return assertThrows(CompletionException.class, f::join).getCause();
    }

    private void stale(int world) {
        Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = " + world);
    }

    /**
     * "Already logged in" across worlds, until the old world's final save and release commit; the new world then goes
     * on with what that save wrote, not with what it loaded before.
     */
    @Test
    void a_hop_waits_for_the_final_save_and_reads_it() {
        CharacterRow onOne = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        CharacterRow loadedOnTwo = b.load("alice").join().orElseThrow();
        assertTrue(b.claim(loadedOnTwo).join().isEmpty());
        CharacterRow last = Fixtures.played(onOne, 6);
        a.saveAndRelease(last).join();
        CharacterRow onTwo = b.claim(loadedOnTwo).join().orElseThrow();
        assertEquals(Rows.describe(last), Rows.describe(onTwo));
        assertEquals(2, Pg.one(url, "SELECT world FROM game_sessions"));
        assertTrue(a.claim(onOne).join().isEmpty());
    }

    /**
     * A login's read and its claim (the claim does not read the character again when the session has not moved since):
     * a world that read the character while the session was free, and claims after another world claimed, saved and
     * released it in between, goes on with that save, not with its read.
     */
    @Test
    void a_claim_reads_again_when_the_session_moved_since_the_login_read_it() {
        CharacterRow readOnTwo = b.loadForLogin("Alice").join().orElseThrow().row();
        CharacterRow onOne = a.claim(a.loadForLogin("Alice").join().orElseThrow().row()).join().orElseThrow();
        CharacterRow last = Fixtures.played(onOne, 4);
        a.saveAndRelease(last).join();
        CharacterRow onTwo = b.claim(readOnTwo).join().orElseThrow();
        assertEquals(Rows.describe(last), Rows.describe(onTwo));
        assertEquals(2, Pg.one(url, "SELECT epoch FROM game_sessions"));
        CharacterRow fresh = b.loadForLogin("Alice").join().orElseThrow().row();
        b.saveAndRelease(Fixtures.played(onTwo, 5)).join();
        CharacterRow again = b.loadForLogin("Alice").join().orElseThrow().row();
        assertEquals(125, again.x());
        assertEquals(Rows.describe(again), Rows.describe(b.claim(again).join().orElseThrow()));
        assertEquals(3, Pg.one(url, "SELECT epoch FROM game_sessions"));
        assertTrue(b.claim(fresh).join().isEmpty());
    }

    /**
     * A held session is refused to a second claim on its own world too (a deliberate deviation (design §2, U1)), writing
     * nothing; the holder's saves go on, and another world is refused until the holder's final save.
     */
    @Test
    void a_held_session_is_refused_on_its_own_world_too() {
        CharacterRow loaded = a.load("Alice").join().orElseThrow();
        CharacterRow first = a.claim(loaded).join().orElseThrow();
        long epoch = Pg.one(url, "SELECT epoch FROM game_sessions");
        assertTrue(a.claim(loaded).join().isEmpty());
        assertEquals(epoch, Pg.one(url, "SELECT epoch FROM game_sessions"));
        a.save(Fixtures.played(first, 1)).join();
        assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isEmpty());
        a.saveAndRelease(Fixtures.played(first, 2)).join();
        assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isPresent());
    }

    /**
     * A rename of the player its world is logging out, the session still held, keeps the epoch, so that world's final save goes through; a rename
     * of a free session moves the epoch on, as an operator's change does. A login read under the old name finds no
     * identity at its claim, as a claim finds the identity by the read's name; one under the new name goes on with the
     * character as last saved.
     */
    @Test
    void a_rename_moves_a_free_sessions_epoch_and_keeps_a_held_ones() {
        CharacterRow onOne = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        long held = Pg.one(url, "SELECT epoch FROM game_sessions");
        long alice = fastrsc.server.login.Logins.usernameToHash("Alice");
        a.rename(new fastrsc.server.persist.CharacterStore.Rename(onOne.id(), "Alice", "Alicia", "Alice", alice, 1, 0, "staff", ""),
                fastrsc.server.persist.CharacterStore.Renaming.atLogout(a.epochOf(alice)), null).join();
        assertEquals(held, Pg.one(url, "SELECT epoch FROM game_sessions"));
        a.saveAndRelease(Fixtures.played(onOne, 1)).join();
        CharacterRow read = b.loadForLogin("Alicia").join().orElseThrow().row();
        a.rename(new fastrsc.server.persist.CharacterStore.Rename(read.id(), "Alicia", "Alyx", "Alicia",
                fastrsc.server.login.Logins.usernameToHash("Alicia"), 1, 0, "staff", ""), fastrsc.server.persist.CharacterStore.Renaming.offline(),
                null).join();
        assertEquals(held + 1, Pg.one(url, "SELECT epoch FROM game_sessions"));
        assertInstanceOf(IllegalStateException.class, failure(b.claim(read)));
        CharacterRow claimed = b.claim(b.loadForLogin("Alyx").join().orElseThrow().row()).join().orElseThrow();
        assertEquals("Alyx", claimed.username());
        assertEquals(Fixtures.played(onOne, 1).x(), claimed.x());
    }

    /** One identity is never online in two realms either. */
    @Test
    void one_session_across_realms() {
        WorldNode kimchi = deployment.register(3, "Three", Fixtures.KIMCHI, false);
        try (PgCharacterStore c = new PgCharacterStore(kimchi, Fixtures.defaults(), 2)) {
            a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
            assertTrue(c.claim(c.load("Alice").join().orElseThrow()).join().isEmpty());
        } finally {
            kimchi.close();
        }
    }

    /** A world that took a claim with a later epoch wins: the earlier holder's every write is refused. */
    @Test
    void every_save_checks_the_epoch() {
        CharacterRow onOne = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        a.save(Fixtures.played(onOne, 1)).join();
        stale(1);
        CharacterRow onTwo = b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow();
        assertEquals(121, onTwo.x());
        assertEquals(2, Pg.one(url, "SELECT epoch FROM game_sessions"));
        b.save(Fixtures.played(onTwo, 2)).join();
        assertInstanceOf(SessionLost.class, failure(a.save(Fixtures.played(onOne, 3))));
        assertInstanceOf(SessionLost.class, failure(a.saveMaxSkill(onOne.id(), 0, 99)));
        assertInstanceOf(SessionLost.class, failure(a.saveAndRelease(Fixtures.played(onOne, 4))));
        assertEquals(122, b.load("Alice").join().orElseThrow().x());
        assertEquals(0, a.epochOf(fastrsc.server.login.Logins.usernameToHash("Alice")));
    }

    /**
     * A world that crashes stops its heartbeat; once stale, another world's heartbeat reaps it, its sessions are free
     * and its characters are as they were last saved. The crashed instance, should it come back, is fenced.
     */
    @Test
    void a_crashed_worlds_sessions_expire_and_roll_back_to_the_last_save() {
        CharacterRow onOne = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        CharacterRow saved = Fixtures.played(onOne, 1);
        a.save(saved).join();
        CharacterRow unsaved = Fixtures.played(onOne, 2);
        assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isEmpty());
        assertEquals(List.of(), two.heartbeat());
        stale(1);
        assertEquals(List.of(1), two.heartbeat());
        assertFalse(Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL") > 0);
        CharacterRow onTwo = b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow();
        assertEquals(Rows.describe(saved), Rows.describe(onTwo));
        assertEquals(List.of(), one.heartbeat());
        assertTrue(one.fenced());
        assertInstanceOf(SessionLost.class, failure(a.save(unsaved)));
        a.create(Fixtures.registration("Bob", "pw")).join();
        assertInstanceOf(PgCharacterStore.Fenced.class, failure(a.claim(a.load("Bob").join().orElseThrow())));
    }

    /** A world number boots once at a time; a take-over reaps the instance it replaces, which is then fenced. */
    @Test
    void a_world_number_is_one_boot_at_a_time() {
        CharacterRow onOne = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        assertThrows(Deployment.WorldRunning.class, () -> deployment.register(1, "One", Fixtures.RADIUM, false));
        WorldNode again = deployment.register(1, "One", Fixtures.RADIUM, true);
        try (PgCharacterStore fresh = new PgCharacterStore(again, Fixtures.defaults(), 2)) {
            assertEquals(List.of(), one.heartbeat());
            assertTrue(one.fenced());
            assertInstanceOf(SessionLost.class, failure(a.save(Fixtures.played(onOne, 1))));
            CharacterRow back = fresh.claim(fresh.load("Alice").join().orElseThrow()).join().orElseThrow();
            assertEquals(216, back.x());
        } finally {
            again.close();
        }
    }

    /** A claim whose login never joined is released without a save. */
    @Test
    void a_release_frees_a_claim_that_never_joined() {
        CharacterRow onOne = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        a.release(onOne.id()).join();
        assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isPresent());
    }

    /** A clean stop marks the instance down: its sessions are free at once. */
    @Test
    void a_clean_stop_frees_its_sessions() {
        a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        one.close();
        assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isPresent());
    }

    /**
     * A claim whose commit landed while its answer was lost leaves the session this instance's with nothing loaded for
     * it, the login answered 0. The login asked again on the same world takes it back, the epoch moved on, and goes on
     * with the character as stored (a deliberate deviation (design §2, U1)): upstream's online test sees only the world
     * list (LoginRequest.java:244), which holds no such player, so it admits the retry too.
     */
    @Test
    void a_claim_whose_answer_was_lost_is_taken_back_on_its_own_world() throws Exception {
        try (Proxied far = new Proxied()) {
            CharacterRow loaded = far.store.loadForLogin("Alice").join().orElseThrow().row();
            lostClaim(far, loaded);
            long epoch = Pg.one(url, "SELECT epoch FROM game_sessions");
            CharacterRow back = far.store.claim(far.store.loadForLogin("Alice").join().orElseThrow().row()).join().orElseThrow();
            assertEquals(epoch + 1, Pg.one(url, "SELECT epoch FROM game_sessions"));
            assertEquals(epoch + 1, Pg.one(url, "SELECT holder FROM characters"));
            assertEquals(Rows.describe(loaded), Rows.describe(back));
            CharacterRow last = Fixtures.played(back, 3);
            far.store.saveAndRelease(last).join();
            assertEquals(Rows.describe(last), Rows.describe(b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow()));
        }
    }

    /**
     * A session this instance holds with nothing loaded for it is still refused to every other world while this
     * instance is up with a fresh heartbeat (a deliberate deviation (design §2, U1)), its epoch kept; taken back here, it
     * is refused to them until its release.
     */
    @Test
    void a_session_held_here_with_its_answer_lost_is_refused_to_other_worlds() throws Exception {
        try (Proxied far = new Proxied()) {
            lostClaim(far, far.store.load("Alice").join().orElseThrow());
            long epoch = Pg.one(url, "SELECT epoch FROM game_sessions");
            assertTrue(a.claim(a.load("Alice").join().orElseThrow()).join().isEmpty());
            assertTrue(b.claim(b.loadForLogin("Alice").join().orElseThrow().row()).join().isEmpty());
            assertEquals(epoch, Pg.one(url, "SELECT epoch FROM game_sessions"));
            assertEquals(3, Pg.one(url, "SELECT world FROM game_sessions"));
            CharacterRow back = far.store.claim(far.store.load("Alice").join().orElseThrow()).join().orElseThrow();
            assertTrue(a.claim(a.load("Alice").join().orElseThrow()).join().isEmpty());
            far.store.saveAndRelease(Fixtures.played(back, 2)).join();
            assertEquals(Fixtures.played(back, 2).x(), a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow().x());
        }
    }

    /**
     * A logout whose saves are still being written keeps the session from a claim on its own world, which never reads
     * the character before the final save lands: the store still holds the character, its release queued behind a save
     * whose commit stalls, so the claim is refused (a deliberate deviation (design §2, U1)), and the release commits.
     */
    @Test
    void a_logout_still_being_written_keeps_its_session_from_a_claim_here() throws Exception {
        CharacterRow loaded = a.load("Alice").join().orElseThrow();
        CharacterRow first = a.claim(loaded).join().orElseThrow();
        stallOnce("characters");
        CompletableFuture<Void> saved = a.save(Fixtures.played(first, 1));
        stalled();
        CharacterRow last = Fixtures.played(first, 2);
        CompletableFuture<Void> released = a.saveAndRelease(last);
        assertTrue(a.claim(loaded).join().isEmpty());
        saved.join();
        released.join();
        assertEquals(1, Pg.one(url, "SELECT epoch FROM game_sessions"));
        assertEquals(Rows.describe(last), Rows.describe(a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow()));
    }

    /**
     * A release of a claim that never joined whose transaction ended before its commit leaves the session this
     * instance's: the store holds the character no more, and the next login here takes the session back.
     */
    @Test
    void a_release_that_failed_leaves_the_session_to_be_taken_back() throws Exception {
        CharacterRow onOne = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        stallOnce("game_sessions");
        CompletableFuture<Void> release = a.release(onOne.id());
        stalled();
        Pg.exec(url, "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE wait_event = 'PgSleep'");
        assertThrows(CompletionException.class, release::join);
        assertEquals(1, Pg.one(url, "SELECT world FROM game_sessions"));
        assertTrue(a.claim(a.load("Alice").join().orElseThrow()).join().isPresent());
        assertEquals(2, Pg.one(url, "SELECT epoch FROM game_sessions"));
    }

    /**
     * A session a claim whose answer was lost left this instance's is released at the next beat that reaches the
     * database, its holder cleared and its epoch kept, one line logged: another world's claim is then admitted while
     * the world that held it lives on (a deliberate deviation (design §2, U1)).
     */
    @Test
    void a_session_whose_claims_answer_was_lost_is_released_at_the_next_beat() throws Exception {
        try (Proxied far = new Proxied()) {
            List<String> lines = new CopyOnWriteArrayList<>();
            far.node.log(lines::add);
            lostClaim(far, far.store.loadForLogin("Alice").join().orElseThrow().row());
            long epoch = Pg.one(url, "SELECT epoch FROM game_sessions");
            assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isEmpty());
            beat(far.node, far.store);
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"));
            assertEquals(0, Pg.one(url, "SELECT holder FROM characters"));
            assertEquals(epoch, Pg.one(url, "SELECT epoch FROM game_sessions"));
            assertEquals(1, lines.stream().filter(l -> l.startsWith("released the session of Alice at epoch " + epoch)).count(),
                    lines.toString());
            CharacterRow onTwo = b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow();
            assertFalse(far.node.fenced());
            beat(far.node, far.store);
            assertEquals(2, Pg.one(url, "SELECT world FROM game_sessions"));
            b.saveAndRelease(Fixtures.played(onTwo, 1)).join();
        }
    }

    /**
     * A release of a claim that never joined whose transaction ended before its commit is released again at the next
     * beat that reaches the database, and another world's claim admitted (a deliberate deviation (design §2, U1)).
     */
    @Test
    void a_session_whose_release_failed_is_released_at_the_next_beat() throws Exception {
        CharacterRow onOne = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        stallOnce("game_sessions");
        CompletableFuture<Void> release = a.release(onOne.id());
        stalled();
        Pg.exec(url, "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE wait_event = 'PgSleep'");
        assertThrows(CompletionException.class, release::join);
        assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isEmpty());
        beat(one, a);
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"));
        assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isPresent());
    }

    /**
     * A doubtful session claimed here again before the beat is the player's: the beat leaves it held, the player's saves
     * go on, and its final save frees it (a deliberate deviation (design §2, U1)).
     */
    @Test
    void a_doubtful_session_claimed_here_again_first_is_left_held() throws Exception {
        try (Proxied far = new Proxied()) {
            lostClaim(far, far.store.loadForLogin("Alice").join().orElseThrow().row());
            CharacterRow back = far.store.claim(far.store.loadForLogin("Alice").join().orElseThrow().row()).join().orElseThrow();
            long epoch = Pg.one(url, "SELECT epoch FROM game_sessions");
            beat(far.node, far.store);
            assertEquals(3, Pg.one(url, "SELECT world FROM game_sessions"));
            assertEquals(epoch, Pg.one(url, "SELECT holder FROM characters"));
            far.store.save(Fixtures.played(back, 1)).join();
            assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isEmpty());
            far.store.saveAndRelease(Fixtures.played(back, 2)).join();
            beat(far.node, far.store);
            assertEquals(Fixtures.played(back, 2).x(), b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow().x());
        }
    }

    /**
     * Once a doubtful session is released, a staff edit of the stored items and an operator's rename go through without
     * a login, where the edit was refused while the session was held with no player.
     */
    @Test
    void a_released_doubtful_session_takes_staff_edits_and_a_rename_without_a_login(@TempDir Path dir) throws Exception {
        CharacterRow first = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
        a.saveAndRelease(Fixtures.played(first, 1)).join();
        Accounts accounts = new Accounts(deployment, Map.of(Fixtures.RADIUM, Accounts.RealmRules.DEFAULT, Fixtures.KIMCHI,
                Accounts.RealmRules.DEFAULT), () -> null, id -> null, dir, System::currentTimeMillis);
        try (Proxied far = new Proxied()) {
            lostClaim(far, far.store.loadForLogin("Alice").join().orElseThrow().row());
            List<CharacterRow.Slot> before = b.load("Alice").join().orElseThrow().inventory();
            CharacterRow.Slot carried = before.getFirst();
            assertInstanceOf(SessionHeld.class, failure(b.removeItem("Alice", first.id(), 0, carried)));
            beat(far.node, far.store);
            b.removeItem("Alice", first.id(), 0, carried).join();
            assertEquals(before.size() - 1, b.load("Alice").join().orElseThrow().inventory().size());
            assertEquals(new Accounts.Rename("Alice", "Alicia", 0, "Alice", false),
                    accounts.rename("Alice", "Alicia", false, "", "operator"));
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Alicia'"));
        }
    }

    /**
     * A final save whose commit landed while its answer was lost is asked again, as a save that met the database out of
     * reach is (a deliberate deviation (design §2, D-postgres-wait)), with what changed since. It finds the character as
     * that commit left it, its holder cleared, and the session still this world's at its epoch: the save is written
     * against what is stored and answers as committed, and the session is then released, its epoch kept.
     */
    @Test
    void a_final_save_whose_answer_was_lost_is_written_when_asked_again() throws Exception {
        try (Proxied far = new Proxied()) {
            CharacterRow held = far.store.claim(far.store.load("Alice").join().orElseThrow()).join().orElseThrow();
            CharacterRow last = Fixtures.played(held, 3);
            lostFinalSave(far, last);
            long epoch = Pg.one(url, "SELECT epoch FROM game_sessions");
            CharacterRow later = Fixtures.played(held, 4);
            far.store.saveAndRelease(later).join();
            assertEquals(epoch, Pg.one(url, "SELECT epoch FROM game_sessions"));
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"));
            assertEquals(0, Pg.one(url, "SELECT holder FROM characters"));
            assertEquals(Rows.describe(later), Rows.describe(b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow()));
        }
    }

    /**
     * A final save whose commit landed while its answer was lost leaves the session this world's: no other world's claim
     * takes it while this world, which still holds the player and may change it, has not written it again, so no other
     * world plays the character as the landed commit left it meanwhile. Asked again, the save writes what changed since,
     * the session is released, and the other world's claim reads that.
     */
    @Test
    void a_final_save_whose_answer_was_lost_keeps_its_session_until_it_is_written() throws Exception {
        try (Proxied far = new Proxied()) {
            CharacterRow held = far.store.claim(far.store.load("Alice").join().orElseThrow()).join().orElseThrow();
            lostFinalSave(far, Fixtures.played(held, 3));
            assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isEmpty(), "another world's claim, the answer lost");
            assertEquals(3, Pg.one(url, "SELECT world FROM game_sessions"));
            CharacterRow later = Fixtures.played(held, 4);
            far.store.saveAndRelease(later).join();
            assertEquals(Rows.describe(later), Rows.describe(b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow()));
        }
    }

    /**
     * A final save whose commit landed while its answer was lost, asked again after its world was reaped, writes nothing:
     * what the world held since is no longer its to write. The character stays as the landed commit left it.
     */
    @Test
    void a_final_save_asked_again_after_its_world_was_reaped_writes_nothing() throws Exception {
        try (Proxied far = new Proxied()) {
            CharacterRow held = far.store.claim(far.store.load("Alice").join().orElseThrow()).join().orElseThrow();
            CharacterRow last = Fixtures.played(held, 3);
            lostFinalSave(far, last);
            stale(3);
            assertEquals(List.of(3), one.heartbeat());
            assertInstanceOf(SessionLost.class, failure(far.store.saveAndRelease(Fixtures.played(held, 4))));
            assertEquals(Rows.describe(last), Rows.describe(b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow()));
        }
    }

    /**
     * A final save whose commit landed unanswered, asked again in a transaction ended before its commit, so unanswered
     * too and not landed, is written when asked a third time: the commit it finds is the first's.
     */
    @Test
    void a_final_save_is_written_after_a_retry_that_ended_unanswered_before_its_commit() throws Exception {
        try (Proxied far = new Proxied()) {
            CharacterRow held = far.store.claim(far.store.load("Alice").join().orElseThrow()).join().orElseThrow();
            // The first two transactions that write the character sleep once each at their commit.
            Pg.exec(url, "CREATE SEQUENCE stalls");
            Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " IF coalesce(current_setting('stall.slept', true), '') = '' THEN PERFORM set_config('stall.slept', '1', true);"
                    + " IF nextval('stalls') <= 2 THEN PERFORM pg_sleep(3); END IF; END IF; RETURN NULL; END $$");
            Pg.exec(url, "CREATE CONSTRAINT TRIGGER stall AFTER UPDATE ON characters DEFERRABLE INITIALLY DEFERRED"
                    + " FOR EACH ROW EXECUTE FUNCTION stall()");
            CompletableFuture<Void> first = far.store.saveAndRelease(Fixtures.played(held, 3));
            stalled();
            far.proxy.partition();
            assertTrue(Database.connectionLost(assertThrows(CompletionException.class, first::join)));
            landed();
            far.proxy.heal();
            long seq = Pg.one(url, "SELECT save_seq FROM characters");
            CompletableFuture<Void> second = far.store.saveAndRelease(Fixtures.played(held, 4));
            stalled();
            Pg.exec(url, "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE wait_event = 'PgSleep'");
            assertTrue(fastrsc.backbone.Outage.outOfReach(assertThrows(CompletionException.class, second::join)), "an outage, its outcome unknown");
            assertEquals(seq, Pg.one(url, "SELECT save_seq FROM characters"), "the second did not land");
            CharacterRow last = Fixtures.played(held, 5);
            far.store.saveAndRelease(last).join();
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"));
            assertEquals(Rows.describe(last), Rows.describe(b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow()));
        }
    }

    /** {@code last}, the final save of world 3's player, with its commit stalled at its end and the connection cut meanwhile. */
    private void lostFinalSave(Proxied far, CharacterRow last) throws InterruptedException {
        stallOnce("characters");
        CompletableFuture<Void> released = far.store.saveAndRelease(last);
        stalled();
        far.proxy.partition();
        assertTrue(Database.connectionLost(assertThrows(CompletionException.class, released::join)));
        landed();
        far.proxy.heal();
    }

    /** Until the stalled commit has ended and the character's holder is cleared: a final save's commit landed. */
    private void landed() throws InterruptedException {
        until(() -> Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'") == 0
                && Pg.one(url, "SELECT holder FROM characters") == 0, "the final save lands");
    }

    /** One beat of {@code node}'s, then a call on {@code store}'s login lane, which runs after the settling the beat queued. */
    private static void beat(WorldNode node, PgCharacterStore store) {
        node.heartbeat();
        store.load("nobody").join();
    }

    /** World 3, whose connections to the database pass through a proxy the test cuts. */
    private final class Proxied implements AutoCloseable {
        final TcpProxy proxy;
        final Deployment deployment;
        final WorldNode node;
        final PgCharacterStore store;

        Proxied() throws java.io.IOException {
            proxy = new TcpProxy(Pg.server().getPort());
            deployment = Fixtures.pg(Pg.url(proxy.port(), url.substring(url.lastIndexOf('/') + 1)), "far", Endpoint.Mode.STEPPED);
            node = deployment.register(3, "Three", Fixtures.RADIUM, false);
            store = new PgCharacterStore(node, Fixtures.defaults(), 2);
        }

        @Override
        public void close() throws java.io.IOException {
            store.close();
            node.close();
            deployment.close();
            proxy.close();
        }
    }

    /**
     * {@code loaded}'s claim on world 3 with its commit stalled at its end and the connection cut meanwhile: the claim
     * fails as the connection lost while its commit lands.
     */
    private void lostClaim(Proxied far, CharacterRow loaded) throws InterruptedException {
        stallOnce("game_sessions");
        CompletableFuture<Optional<CharacterRow>> claim = far.store.claim(loaded);
        stalled();
        far.proxy.partition();
        assertTrue(Database.connectionLost(assertThrows(CompletionException.class, claim::join)));
        until(() -> Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world = 3") == 1, "the claim lands");
        far.proxy.heal();
    }

    /** The next commit that updates {@code table} stalls at its end, past its statements, for 3 s; a sequence counts it. */
    private void stallOnce(String table) {
        Pg.exec(url, "CREATE SEQUENCE stalls");
        Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                + " IF nextval('stalls') = 1 THEN PERFORM pg_sleep(3); END IF; RETURN NULL; END $$");
        Pg.exec(url, "CREATE CONSTRAINT TRIGGER stall AFTER UPDATE ON " + table + " DEFERRABLE INITIALLY DEFERRED"
                + " FOR EACH ROW EXECUTE FUNCTION stall()");
    }

    private void stalled() throws InterruptedException {
        until(() -> Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'") > 0, "the commit stalls");
    }

    private static void until(java.util.function.BooleanSupplier done, String what) throws InterruptedException {
        long deadline = System.nanoTime() + 10_000_000_000L;
        while (!done.getAsBoolean()) {
            assertTrue(System.nanoTime() < deadline, what);
            Thread.sleep(20);
        }
    }
}
