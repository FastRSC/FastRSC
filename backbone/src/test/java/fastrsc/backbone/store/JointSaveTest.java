package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Outage;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Rows;
import fastrsc.backbone.TcpProxy;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.SessionHeld;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * Saves of one group commit in one transaction whatever lanes their characters are on, and a character that cannot be
 * written does not keep the rest from being:
 * deliberate deviations (design §2, D-joint-saves, D-failed-save-retried).
 * A stored image the database may not hold is read again before the next write: with
 * a deliberate deviation (design §2, D-lazy-autosaves).
 * A stored item or tile is not changed outside a save while a world holds the character:
 * a deliberate deviation (design §2, D-stored-writes-held).
 */
class JointSaveTest {

    private static final String[] NAMES = {"Alice", "Bob", "Carol", "Dave", "Erin", "Frank"};

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private PgCharacterStore store;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "joint test", Endpoint.Mode.STEPPED);
        one = deployment.register(1, "One", Fixtures.RADIUM, false);
        store = new PgCharacterStore(one, Fixtures.defaults(), 8);
    }

    @AfterEach
    void down() {
        store.close();
        one.close();
        deployment.close();
    }

    private static CharacterRow held(PgCharacterStore s, String name) {
        return s.claim(s.create(Fixtures.registration(name, "pw")).join()).join().orElseThrow();
    }

    private List<CharacterRow> everyone() {
        List<CharacterRow> out = new ArrayList<>();
        for (String name : NAMES) {
            out.add(held(store, name));
        }
        return out;
    }

    /** The realm whose characters {@link #writer} reads: the far store's, once a test has one. */
    private String realm = Fixtures.RADIUM;

    /** The transaction that last wrote the character's head row in {@link #realm}. */
    private long writer(String name) {
        return Pg.one(url, "SELECT c.xmin::text::bigint FROM characters c JOIN accounts i ON i.id = c.account_id"
                + " JOIN realms r ON r.id = c.realm WHERE lower(i.username) = lower('" + name + "') AND r.name = '" + realm + "'");
    }

    private Set<Long> writers() {
        Set<Long> out = new HashSet<>();
        for (String name : NAMES) {
            out.add(writer(name));
        }
        return out;
    }

    private static List<CharacterStore.ToSave> saves(List<CharacterRow> rows, int seed, int group) {
        return rows.stream().map(r -> new CharacterStore.ToSave(Fixtures.played(r, seed), false, false, group, List.of(), 0)).toList();
    }

    @Test
    void a_groups_saves_commit_in_one_transaction_across_lanes() {
        List<CharacterRow> rows = everyone();
        store.saveAll(saves(rows, 1, 0)).saves().forEach(CompletableFuture::join);
        assertTrue(writers().size() > 1, "the six are on more than one lane, so apart they commit in more than one transaction");

        CharacterStore.Asked asked = store.saveAll(saves(rows, 2, 7));
        asked.saves().forEach(CompletableFuture::join);
        Set<Long> together = writers();
        assertEquals(1, together.size(), "one transaction wrote all six");
        for (CharacterRow r : rows) {
            assertEquals(Rows.describe(Fixtures.played(r, 2)), Rows.describe(store.load(r.username()).join().orElseThrow()));
        }

        // Each character's writes still run in the order made: a save of its own queued behind the group's lands after it.
        CharacterStore.Asked again = store.saveAll(saves(rows, 3, 9));
        CompletableFuture<Void> after = store.save(Fixtures.played(rows.get(5), 4));
        again.saves().forEach(CompletableFuture::join);
        after.join();
        assertEquals(Rows.describe(Fixtures.played(rows.get(5), 4)), Rows.describe(store.load(NAMES[5]).join().orElseThrow()));
    }

    @Test
    void a_group_with_a_characters_save_and_its_logouts_commits() {
        List<CharacterRow> rows = everyone();
        store.saveAll(saves(rows, 1, 0)).saves().forEach(CompletableFuture::join);
        // A trade and a logout in one tick: the pass holds the player's save and its logout's, both in the trade's group.
        CompletableFuture<Void> earlier = store.saveAll(saves(rows.subList(0, 2), 2, 5)).saves().getLast();
        List<CharacterStore.ToSave> pass = List.of(new CharacterStore.ToSave(Fixtures.played(rows.get(0), 3), false, false, 6, List.of(), 0),
                new CharacterStore.ToSave(Fixtures.played(rows.get(1), 3), false, false, 6, List.of(), 0),
                new CharacterStore.ToSave(Fixtures.played(rows.get(0), 3), true, false, 6, List.of(), 0));
        List<CompletableFuture<Void>> done = store.saveAll(pass).saves();
        CompletableFuture.allOf(done.toArray(CompletableFuture[]::new)).orTimeout(30, java.util.concurrent.TimeUnit.SECONDS).join();
        earlier.join();
        assertEquals(writer(NAMES[0]), writer(NAMES[1]), "one transaction wrote both");
        assertEquals(Rows.describe(Fixtures.played(rows.get(1), 3)), Rows.describe(store.load(NAMES[1]).join().orElseThrow()));
    }

    @Test
    void a_character_that_cannot_be_written_fails_alone_and_the_rest_of_its_group_is_written() {
        List<CharacterRow> rows = everyone();
        Pg.exec(url, "ALTER TABLE characters ADD CONSTRAINT unwritable CHECK (id <> " + rows.get(1).id() + ") NOT VALID");
        CharacterStore.Asked asked = store.saveAll(saves(rows, 2, 3));
        for (int i = 0; i < rows.size(); i++) {
            CompletableFuture<Void> f = asked.saves().get(i);
            if (i == 1) {
                Throwable e = assertThrows(CompletionException.class, f::join).getCause();
                assertFalse(fastrsc.backbone.Outage.outOfReach(e), e.toString());
            } else {
                f.join();
                assertEquals(Rows.describe(Fixtures.played(rows.get(i), 2)),
                        Rows.describe(store.load(rows.get(i).username()).join().orElseThrow()));
            }
        }
        assertEquals(Rows.describe(rows.get(1)), Rows.describe(store.load("Bob").join().orElseThrow()), "Bob is at his last save");

        // Once it can be written, the save asked again goes through.
        Pg.exec(url, "ALTER TABLE characters DROP CONSTRAINT unwritable");
        store.save(Fixtures.played(rows.get(1), 2)).join();
        assertEquals(Rows.describe(Fixtures.played(rows.get(1), 2)), Rows.describe(store.load("Bob").join().orElseThrow()));
    }

    @Test
    void a_group_the_database_is_out_of_reach_for_writes_nothing_and_is_written_whole_when_asked_again() throws Exception {
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), database), "far", Endpoint.Mode.STEPPED)) {
            WorldNode two = far.register(2, "Two", Fixtures.KIMCHI, false);
            realm = Fixtures.KIMCHI;
            try (PgCharacterStore cut = new PgCharacterStore(two, Fixtures.defaults(), 8)) {
                List<CharacterRow> rows = new ArrayList<>();
                for (String name : NAMES) {
                    rows.add(held(cut, name));
                }
                cut.saveAll(saves(rows, 1, 0)).saves().forEach(CompletableFuture::join);
                Set<Long> before = writers();
                proxy.partition();
                CharacterStore.Asked asked = cut.saveAll(saves(rows, 2, 5));
                for (CompletableFuture<Void> f : asked.saves()) {
                    assertTrue(Database.connectionLost(assertThrows(CompletionException.class, f::join)));
                }
                assertEquals(before, writers(), "nothing written");
                proxy.heal();
                CharacterStore.Asked again = cut.saveAll(saves(rows, 2, 6));
                again.saves().forEach(CompletableFuture::join);
                assertEquals(1, writers().size(), "one transaction wrote all six");
            } finally {
                two.close();
            }
        }
    }

    /** The saves of {@code rows}, in group {@code group}, each of cluster {@code joint}, from {@code seed}'s play. */
    private static List<CharacterStore.ToSave> cluster(List<CharacterRow> rows, int seed, int group, long joint) {
        return rows.stream().map(r -> new CharacterStore.ToSave(Fixtures.played(r, seed), false, false, group, List.of(), joint)).toList();
    }

    /** The store's characters, the database cut while {@code saves} are asked for: each fails as out of reach. */
    private static void outage(TcpProxy proxy, PgCharacterStore cut, List<CharacterStore.ToSave> saves) {
        proxy.partition();
        for (CompletableFuture<Void> f : cut.saveAll(saves).saves()) {
            assertTrue(Database.connectionLost(assertThrows(CompletionException.class, f::join)));
        }
        proxy.heal();
    }

    private static void refused(CompletableFuture<Void> f, String what) {
        CompletionException e = assertThrows(CompletionException.class, f::join, what);
        assertTrue(Outage.outOfReach(e.getCause()), what + ": refused as out of reach, " + e);
    }

    /** A test against a store that reaches the database through a proxy the test cuts. */
    private interface Cut {
        void run(TcpProxy proxy, PgCharacterStore cut) throws Exception;
    }

    private void cut(Cut test) throws Exception {
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), database), "far", Endpoint.Mode.STEPPED)) {
            WorldNode two = far.register(2, "Two", Fixtures.KIMCHI, false);
            realm = Fixtures.KIMCHI;
            try (PgCharacterStore store = new PgCharacterStore(two, Fixtures.defaults(), 8)) {
                test.run(proxy, store);
            } finally {
                two.close();
            }
        }
    }

    /**
     * A cluster whose transaction met the database out of reach may have landed or not: until it is asked again whole,
     * none of its characters is written alone. A save of one fails as out of reach and writes nothing, which the world
     * asks again; the cluster asked again whole commits; then each is written alone again (docs/item-integrity.md §14.4).
     */
    @Test
    void a_member_of_a_cluster_that_met_an_outage_is_written_only_with_it_until_it_commits() throws Exception {
        cut((proxy, store) -> {
            List<CharacterRow> rows = List.of(held(store, "Alice"), held(store, "Bob"));
            store.saveAll(saves(rows, 1, 0)).saves().forEach(CompletableFuture::join);
            outage(proxy, store, cluster(rows, 2, 5, 1));
            long alice = writer("Alice");
            refused(store.save(Fixtures.played(rows.get(0), 3)), "Alice alone");
            assertEquals(alice, writer("Alice"), "and not written");
            store.saveAll(cluster(rows, 4, 6, 1)).saves().forEach(CompletableFuture::join);
            assertEquals(writer("Alice"), writer("Bob"), "the cluster asked again whole: one transaction");
            store.save(Fixtures.played(rows.get(0), 5)).join();
            assertTrue(writer("Alice") != writer("Bob"), "then alone again");
        });
    }

    /**
     * R2: a pass's group holds every cluster of the pass; one that meets an outage leaves each cluster to be written
     * together, not the whole group, so each cluster asked again on its own commits.
     */
    @Test
    void each_cluster_of_a_group_that_met_an_outage_is_asked_again_on_its_own() throws Exception {
        cut((proxy, store) -> {
            List<CharacterRow> first = List.of(held(store, "Alice"), held(store, "Bob"));
            List<CharacterRow> second = List.of(held(store, "Carol"), held(store, "Dave"));
            List<CharacterStore.ToSave> pass = new ArrayList<>(cluster(first, 2, 5, 1));
            pass.addAll(cluster(second, 2, 5, 2));
            outage(proxy, store, pass);
            store.saveAll(cluster(first, 3, 6, 1)).saves().forEach(CompletableFuture::join);
            assertEquals(writer("Alice"), writer("Bob"), "the first cluster alone");
            store.saveAll(cluster(second, 3, 7, 1)).saves().forEach(CompletableFuture::join);
            assertEquals(writer("Carol"), writer("Dave"), "the second alone");
            assertTrue(writer("Alice") != writer("Carol"), "each in a transaction of its own");
        });
    }

    /**
     * R1's store half: a character joined to a member of a cluster that met an outage (a trade after it) is written only
     * with the whole of that cluster, so the member's refusal never leaves the newcomer's gain written alone.
     */
    @Test
    void a_character_clustered_with_a_marked_one_is_written_only_with_its_whole_cluster() throws Exception {
        cut((proxy, store) -> {
            List<CharacterRow> rows = List.of(held(store, "Alice"), held(store, "Bob"));
            CharacterRow erin = held(store, "Erin");
            store.saveAll(saves(List.of(rows.get(0), rows.get(1), erin), 1, 0)).saves().forEach(CompletableFuture::join);
            outage(proxy, store, cluster(rows, 2, 5, 1));
            long written = writer("Erin");
            for (CompletableFuture<Void> f : store.saveAll(cluster(List.of(rows.get(0), erin), 3, 6, 1)).saves()) {
                refused(f, "Alice with Erin, without Bob");
            }
            assertEquals(written, writer("Erin"), "Erin not written without Bob");
            store.saveAll(cluster(List.of(rows.get(0), rows.get(1), erin), 4, 7, 1)).saves().forEach(CompletableFuture::join);
            assertEquals(writer("Alice"), writer("Erin"), "all three in one transaction");
            assertEquals(writer("Alice"), writer("Bob"));
        });
    }

    /** A member whose session the store no longer holds is written by it no more: the rest of its cluster go on without it. */
    @Test
    void a_member_whose_session_is_dropped_leaves_the_others_marks() throws Exception {
        cut((proxy, store) -> {
            List<CharacterRow> rows = List.of(held(store, "Alice"), held(store, "Bob"));
            store.saveAll(saves(rows, 1, 0)).saves().forEach(CompletableFuture::join);
            outage(proxy, store, cluster(rows, 2, 5, 1));
            store.release(rows.get(1).id()).join();
            store.save(Fixtures.played(rows.get(0), 3)).join();
        });
    }

    /**
     * A lazy autosave is answered before the log holds it: it is durable once a later save that waited for the log
     * commits on its lane's connection, or once the log's flush passes the position read on that connection at a beat
     * after it, and never once that connection is given up, since a crash of the database that ended it may have lost the
     * commit.
     */
    @Test
    void a_lazy_autosave_is_durable_once_the_log_holds_it() throws Exception {
        try (PgCharacterStore single = new PgCharacterStore(one, Fixtures.defaults(), 1)) {
            CharacterRow alice = held(single, "Alice");
            CharacterRow bob = held(single, "Bob");
            CharacterStore.Asked lazy = single.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(alice, 1), false, true, 0, List.of(), 0)));
            lazy.saves().getFirst().join();
            assertFalse(lazy.durable().getFirst().isDone(), "answered before the log holds it");
            single.save(Fixtures.played(bob, 1)).join();
            lazy.durable().getFirst().get(10, java.util.concurrent.TimeUnit.SECONDS);

            CharacterStore.Asked beaten = single.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(alice, 2), false, true, 0, List.of(), 0)));
            beaten.saves().getFirst().join();
            one.heartbeat();
            Thread.sleep(1_000);
            assertFalse(beaten.durable().getFirst().isDone(), "a beat marks the log's position after it");
            one.heartbeat();
            beaten.durable().getFirst().get(10, java.util.concurrent.TimeUnit.SECONDS);

            CharacterStore.Asked cut = single.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(alice, 3), false, true, 0, List.of(), 0)));
            cut.saves().getFirst().join();
            assertEquals(1, Pg.one(url, "SELECT count(pg_terminate_backend(pid)) FROM pg_stat_activity WHERE application_name = 'joint test store 1 lane 0'"));
            try {
                single.save(Fixtures.played(bob, 2)).join();
            } catch (CompletionException e) {
                assertTrue(Outage.outOfReach(e.getCause()), e.toString());
                single.save(Fixtures.played(bob, 2)).join();
            }
            assertThrows(java.util.concurrent.ExecutionException.class,
                    () -> cut.durable().getFirst().get(10, java.util.concurrent.TimeUnit.SECONDS), "never known durable");
        }
    }

    /**
     * An autosave carrying a staff edit's mark waits for the log as any other save does: durable once answered, so the world
     * takes the edit off its player only when a crash of the database can no longer lose it (docs/staff-edits.md §4).
     */
    @Test
    void an_autosave_carrying_staff_edits_is_durable_once_answered() throws Exception {
        try (PgCharacterStore single = new PgCharacterStore(one, Fixtures.defaults(), 1)) {
            CharacterRow alice = held(single, "Alice");
            CharacterStore.Asked lazy = single.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(alice, 1), false, true, 0, List.of(), 0)));
            lazy.saves().getFirst().join();
            assertFalse(lazy.durable().getFirst().isDone(), "a plain autosave is answered before the log holds it");
            CharacterStore.Asked carrying = single.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(alice, 2), false, true, 0, List.of(), 0,
                    List.of(new fastrsc.server.persist.StaffEditDone(java.util.UUID.randomUUID().toString(), 1, "{}", "{}", "made")))));
            carrying.saves().getFirst().join();
            assertTrue(carrying.durable().getFirst().isDone() && !carrying.durable().getFirst().isCompletedExceptionally(),
                    "one carrying a staff edit is durable once answered");
        }
    }

    /**
     * A database that crashes loses the commits that did not wait for its log's flush, and ends every connection. Stood in
     * for here by putting the character's row back as it was before a lazy autosave, its save sequence with it, and ending
     * the store's connections: the next save finds a save sequence its image does not have, reads what is stored and
     * writes the difference, so the item the lost save had removed is removed again. Without the read the item would
     * stay for good, the store taking it as already gone.
     */
    @Test
    void after_a_lazy_commit_and_a_lost_connection_the_stored_character_is_read_again() {
        CharacterRow alice = held(store, "Alice");
        CharacterRow full = Fixtures.played(alice, 1);
        store.save(full).join();
        String inventory = "SELECT cardinality(inv_item) FROM characters WHERE id = " + alice.id();
        long items = Pg.one(url, inventory);
        assertTrue(items > 1);
        CharacterRow dropped = withoutLastInventorySlot(full);
        Pg.exec(url, "CREATE TABLE kept AS SELECT * FROM characters WHERE id = " + alice.id());
        store.saveAll(List.of(new CharacterStore.ToSave(dropped, false, true, 0, List.of(), 0))).saves().getFirst().join();
        assertEquals(items - 1, Pg.one(url, inventory));

        Pg.exec(url, "UPDATE characters c SET inv_item = k.inv_item, inv_amount = k.inv_amount, inv_noted = k.inv_noted,"
                + " inv_worn = k.inv_worn, save_seq = k.save_seq, saved_at = k.saved_at FROM kept k WHERE c.id = k.id");
        Pg.exec(url, "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = current_database() AND pid <> pg_backend_pid()");

        // The save that meets the ended connection fails as an outage does, or is run again on a new one; the engine
        // asks again after an outage (Logins.unreached).
        try {
            store.save(dropped).join();
        } catch (CompletionException e) {
            assertTrue(fastrsc.backbone.Outage.outOfReach(e.getCause()), e.toString());
            store.save(dropped).join();
        }
        assertEquals(items - 1, Pg.one(url, inventory), "the slot the lost save emptied is emptied again");
        CharacterRow stored;
        try {
            stored = store.load("Alice").join().orElseThrow();
        } catch (CompletionException e) {
            // the logins' connection was ended too
            stored = store.load("Alice").join().orElseThrow();
        }
        assertEquals(Rows.describe(dropped), Rows.describe(stored));
    }

    private static CharacterRow withoutLastInventorySlot(CharacterRow r) {
        List<CharacterRow.Slot> inv = new ArrayList<>(r.inventory());
        inv.removeLast();
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), inv, r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                r.presets());
    }

    @Test
    void a_stored_item_is_changed_outside_a_save_only_while_no_world_holds_the_character() {
        CharacterRow alice = held(store, "Alice");
        CharacterRow full = Fixtures.played(alice, 1);
        store.save(full).join();
        // A place an item left is -1 (CharacterRows.EMPTY).
        String count = "SELECT cardinality(array_remove(c.inv_item, -1)) + cardinality(c.eq_item) + cardinality(array_remove(b.item, -1))"
                + " FROM characters c JOIN character_banks b ON b.character_id = c.id WHERE c.id = " + alice.id();
        long items = Pg.one(url, count);
        CharacterRow.Slot carried = full.inventory().getFirst();
        CharacterRow.Slot banked = full.bank().getFirst();
        assertInstanceOf(SessionHeld.class, assertThrows(CompletionException.class,
                () -> store.removeItem("Alice", alice.id(), 0, carried).join()).getCause());
        assertInstanceOf(SessionHeld.class, assertThrows(CompletionException.class,
                () -> store.setItemAmount("Alice", alice.id(), 2, banked, 1).join()).getCause());
        assertInstanceOf(SessionHeld.class, assertThrows(CompletionException.class,
                () -> store.moveCharacter("Alice", alice.id(), 300, 400).join()).getCause());
        assertEquals(items, Pg.one(url, count));
        assertEquals(full.x(), Pg.one(url, "SELECT x FROM characters WHERE id = " + alice.id()));
        store.saveAndRelease(full).join();
        store.removeItem("Alice", alice.id(), 0, carried).join();
        store.setItemAmount("Alice", alice.id(), 2, banked, 1).join();
        long epoch = Pg.one(url, "SELECT s.epoch FROM game_sessions s JOIN characters c ON c.account_id = s.account_id WHERE c.id = " + alice.id());
        store.moveCharacter("Alice", alice.id(), 300, 400).join();
        assertEquals(items - 1, Pg.one(url, count));
        assertEquals(1, Pg.one(url, "SELECT amount[1] FROM character_banks WHERE character_id = " + alice.id()));
        assertEquals(300, Pg.one(url, "SELECT x FROM characters WHERE id = " + alice.id()));
        assertEquals(epoch + 1, Pg.one(url, "SELECT s.epoch FROM game_sessions s JOIN characters c ON c.account_id = s.account_id WHERE c.id = "
                + alice.id()), "a login that read the character before reads it again");
    }

    /**
     * A group's saves wait for the log's flush though every one of them is an autosave, which alone would not: a lazy
     * commit a crash of the database lost would leave the members to be written again one at a time.
     */
    @Test
    void a_groups_autosaves_wait_for_the_flush() {
        List<CharacterRow> rows = everyone();
        Pg.exec(url, "CREATE TABLE seen (id bigint, setting text)");
        Pg.exec(url, "CREATE FUNCTION seen() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                + " INSERT INTO seen VALUES (NEW.id, current_setting('synchronous_commit')); RETURN NEW; END $$");
        Pg.exec(url, "CREATE TRIGGER seen BEFORE UPDATE ON characters FOR EACH ROW EXECUTE FUNCTION seen()");
        List<CharacterStore.ToSave> grouped = new ArrayList<>();
        for (int i = 0; i < 2; i++) {
            grouped.add(new CharacterStore.ToSave(Fixtures.played(rows.get(i), 1), false, true, 3, List.of(), 0));
        }
        store.saveAll(grouped).saves().forEach(CompletableFuture::join);
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM seen WHERE setting <> 'on'"), "the group's commit waited");
        Pg.exec(url, "DELETE FROM seen");
        store.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(rows.get(2), 1), false, true, 0, List.of(), 0))).saves().getFirst().join();
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM seen WHERE setting = 'off'"), "an autosave alone does not");
    }

    /**
     * A save whose commit landed while its connection was cut, so that the store took it for an outage, is asked again
     * with the same hand-overs: the next commit finds the save sequence the landed one left and writes each hand-over
     * once.
     */
    @Test
    void the_hand_overs_of_a_commit_that_landed_unanswered_are_written_once() throws Exception {
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), database), "far", Endpoint.Mode.STEPPED)) {
            WorldNode two = far.register(2, "Two", Fixtures.KIMCHI, false);
            try (PgCharacterStore cut = new PgCharacterStore(two, Fixtures.defaults(), 1)) {
                CharacterRow taker = held(cut, "Alice");
                CharacterRow giver = held(cut, "Bob");
                fastrsc.server.persist.Handover h = new fastrsc.server.persist.Handover(7, 11, giver.id(), taker.id(), 10, false, 5, "trade",
                        1_800_000_000_000L);
                // The commit stalls at its end, past the statements, long enough for the test to cut the connection.
                Pg.exec(url, "CREATE TABLE stalled (once boolean)");
                Pg.exec(url, "INSERT INTO stalled VALUES (true)");
                Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                        + " IF (SELECT once FROM stalled) THEN UPDATE stalled SET once = false; PERFORM pg_sleep(3); END IF; RETURN NULL; END $$");
                Pg.exec(url, "CREATE CONSTRAINT TRIGGER stall AFTER INSERT ON handovers DEFERRABLE INITIALLY DEFERRED"
                        + " FOR EACH ROW EXECUTE FUNCTION stall()");
                CompletableFuture<Void> first = cut.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(taker, 1), false, false, 0,
                        List.of(h), 0))).saves().getFirst();
                long deadline = System.nanoTime() + 10_000_000_000L;
                while (Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'") == 0) {
                    assertTrue(System.nanoTime() < deadline, "the commit stalls");
                    Thread.sleep(20);
                }
                proxy.partition();
                assertTrue(Database.connectionLost(assertThrows(CompletionException.class, first::join)));
                deadline = System.nanoTime() + 10_000_000_000L;
                while (Pg.one(url, "SELECT count(*) FROM handovers") == 0) {
                    assertTrue(System.nanoTime() < deadline, "the commit lands");
                    Thread.sleep(50);
                }
                proxy.heal();
                cut.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(taker, 2), false, false, 0, List.of(h), 0))).saves().getFirst().join();
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM handovers"), "written once");
                assertEquals(Fixtures.played(taker, 2).x(), Pg.one(url, "SELECT x FROM characters WHERE id = " + taker.id()));
            } finally {
                two.close();
            }
        }
    }

    /**
     * Two commits in a row whose answers were lost, both landed: the first with a hand-over, the second, asked again with
     * it and a new one, writing the new one alone. The third, asked again with both, writes neither again.
     */
    @Test
    void the_hand_overs_of_two_unanswered_commits_in_a_row_that_landed_are_written_once() throws Exception {
        unansweredTwice(true);
    }

    /**
     * Two commits in a row whose answers were lost, the first landed and the second not, its transaction ended before its
     * commit: the third, asked again with both hand-overs, writes the second's new one, which nothing stored.
     */
    @Test
    void the_hand_over_of_an_unanswered_commit_that_did_not_land_after_one_that_did_is_written_once() throws Exception {
        unansweredTwice(false);
    }

    /**
     * A taker's saves with hand-overs whose commits stall at their end, after their statements, the first two of them: the
     * first's answer lost while it lands, the second's lost while it lands or while its session is ended before it does,
     * and a third asked again with every hand-over.
     */
    private void unansweredTwice(boolean secondLands) throws Exception {
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), database), "far", Endpoint.Mode.STEPPED)) {
            WorldNode two = far.register(2, "Two", Fixtures.KIMCHI, false);
            try (PgCharacterStore cut = new PgCharacterStore(two, Fixtures.defaults(), 1)) {
                CharacterRow taker = held(cut, "Alice");
                CharacterRow giver = held(cut, "Bob");
                fastrsc.server.persist.Handover h = new fastrsc.server.persist.Handover(7, 11, giver.id(), taker.id(), 10, false, 5, "trade",
                        1_800_000_000_000L);
                fastrsc.server.persist.Handover later = new fastrsc.server.persist.Handover(8, 12, giver.id(), taker.id(), 11, false, 3, "trade",
                        1_800_000_001_000L);
                // A sequence, which no rollback takes back, counts the stalls.
                Pg.exec(url, "CREATE SEQUENCE stalls");
                Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                        + " IF nextval('stalls') <= 2 THEN PERFORM pg_sleep(3); END IF; RETURN NULL; END $$");
                Pg.exec(url, "CREATE CONSTRAINT TRIGGER stall AFTER INSERT ON handovers DEFERRABLE INITIALLY DEFERRED"
                        + " FOR EACH ROW EXECUTE FUNCTION stall()");

                CompletableFuture<Void> first = cut.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(taker, 1), false, false, 0,
                        List.of(h), 0))).saves().getFirst();
                stalled();
                proxy.partition();
                assertTrue(Database.connectionLost(assertThrows(CompletionException.class, first::join)));
                until(() -> Pg.one(url, "SELECT count(*) FROM handovers") == 1, "the first commit lands");
                proxy.heal();

                CompletableFuture<Void> second = cut.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(taker, 2), false, false, 0,
                        List.of(h, later), 0))).saves().getFirst();
                stalled();
                if (secondLands) {
                    proxy.partition();
                    assertTrue(Database.connectionLost(assertThrows(CompletionException.class, second::join)));
                    until(() -> Pg.one(url, "SELECT count(*) FROM handovers") == 2, "the second commit lands");
                    proxy.heal();
                } else {
                    Pg.exec(url, "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE wait_event = 'PgSleep'");
                    assertTrue(Outage.outOfReach(assertThrows(CompletionException.class, second::join)), "an outage, its outcome unknown");
                    assertEquals(1, Pg.one(url, "SELECT count(*) FROM handovers"), "the second did not land");
                }

                cut.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(taker, 3), false, false, 0, List.of(h, later), 0))).saves().getFirst().join();
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM handovers WHERE item_id = 10"), "the first's written once");
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM handovers WHERE item_id = 11"), "the second's written once");
                assertEquals(Fixtures.played(taker, 3).x(), Pg.one(url, "SELECT x FROM characters WHERE id = " + taker.id()));
            } finally {
                two.close();
            }
        }
    }

    /** Until a commit sleeps in its stall. */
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
