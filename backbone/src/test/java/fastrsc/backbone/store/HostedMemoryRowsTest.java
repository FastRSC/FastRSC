package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore.ToSave;
import fastrsc.server.persist.HostedMemory;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A hosted bot's memory's rows ({@code V36__hosted_memory}) as a world's store writes them in its characters' saves:
 * each store a save carries written over what was kept, the user's only over an earlier version, and read back with the
 * character; a character's or user's deletion takes its rows. A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedMemoryRowsTest {

    /** A store of {@code base} and {@code log}, what it takes made up from them so each store's differs. */
    private static HostedMemory.Kept kept(String base, String log) {
        return new HostedMemory.Kept(base.getBytes(StandardCharsets.UTF_8), log.getBytes(StandardCharsets.UTF_8),
                10L * base.length() + log.length());
    }

    private static String text(HostedMemory.Kept k) {
        return new String(k.base(), StandardCharsets.UTF_8) + "|" + new String(k.log(), StandardCharsets.UTF_8) + "|" + k.kept();
    }

    @Test
    void the_saves_write_each_store_they_carry_and_the_login_reads_them_back() {
        String url = Pg.fresh();
        try (Deployment deployment = Fixtures.pg(url, "hosted memory rows test", Endpoint.Mode.STEPPED)) {
            WorldNode three = deployment.register(3, "Three", Fixtures.RADIUM, false);
            PgCharacterStore store = new PgCharacterStore(three, Fixtures.defaults(), 2);
            try {
                CharacterRow alice = store.claim(store.create(Fixtures.registration("Alice", "pw")).join()).join().orElseThrow();
                HostedMemory.Loaded none = store.hostedMemory(alice.id(), 3).join();
                assertEquals(HostedMemory.Kept.EMPTY, none.bot());
                assertEquals(HostedMemory.Kept.EMPTY, none.world());
                assertEquals(HostedMemory.User.NONE, none.user());
                long user = none.userId();

                save(store, alice, new HostedMemory.Saved(user, 3, kept("bot", "+1"), kept("world", ""), new HostedMemory.User(5,
                        new byte[] {1, 2}, 12)));
                // A later save that changed its bot's memory alone, and a user's memory older than the one kept.
                save(store, Fixtures.played(alice, 2), new HostedMemory.Saved(user, 3, kept("bot", "+1+2"), null,
                        new HostedMemory.User(4, new byte[] {9}, 9)));
                HostedMemory.Loaded got = store.hostedMemory(alice.id(), 3).join();
                assertEquals(user, got.userId());
                assertEquals("bot|+1+2|34", text(got.bot()), "with what it takes");
                assertEquals("world||50", text(got.world()));
                assertEquals(5, got.user().version(), "the user's memory only over an earlier version");
                assertArrayEquals(new byte[] {1, 2}, got.user().bytes());
                assertEquals(12, got.user().kept());
                assertEquals(HostedMemory.Kept.EMPTY, store.hostedMemory(alice.id(), 4).join().world(), "a world's memory is its own");

                save(store, Fixtures.played(alice, 3), new HostedMemory.Saved(user, 3, null, null, new HostedMemory.User(6, new byte[] {7}, 7)));
                assertEquals(6, store.hostedMemory(alice.id(), 3).join().user().version());
                assertEquals(7, store.hostedMemory(alice.id(), 3).join().user().kept());

                Pg.exec(url, "DELETE FROM characters WHERE id = " + alice.id());
                assertEquals(0L, Pg.one(url, "SELECT count(*) FROM hosted_memory"), "the character's memory goes with it");
                Pg.exec(url, "DELETE FROM accounts WHERE user_id = " + user + "; DELETE FROM users WHERE id = " + user);
                assertEquals(0L, Pg.one(url, "SELECT (SELECT count(*) FROM hosted_world_memory) + (SELECT count(*) FROM hosted_user_memory)"),
                        "the user's memories go with it");
            } finally {
                store.close();
                three.close();
            }
        }
    }

    @Test
    void an_edit_reads_the_users_rows_and_writes_one_only_where_it_holds_what_was_read() {
        String url = Pg.fresh();
        try (Deployment deployment = Fixtures.pg(url, "hosted memory edit rows test", Endpoint.Mode.STEPPED)) {
            WorldNode three = deployment.register(3, "Three", Fixtures.RADIUM, false);
            PgCharacterStore store = new PgCharacterStore(three, Fixtures.defaults(), 2);
            try {
                CharacterRow alice = store.claim(store.create(Fixtures.registration("Alice", "pw")).join()).join().orElseThrow();
                long user = store.hostedMemory(alice.id(), 3).join().userId();
                HostedMemory.Loaded none = store.hostedMemoryRows(user, alice.id(), "Alice", 3).join();
                assertEquals(HostedMemory.Kept.EMPTY, none.bot());
                assertEquals(HostedMemory.User.NONE, none.user());

                assertTrue(store.hostedMemoryReplace(user, alice.id(), "Alice", 0, none, kept("edited", ""), HostedMemory.User.NONE).join(),
                        "a row none had is inserted");
                assertFalse(store.hostedMemoryReplace(user, alice.id(), "Alice", 0, none, kept("again", ""), HostedMemory.User.NONE).join(),
                        "one that came since is not written over");
                HostedMemory.Loaded read = store.hostedMemoryRows(user, alice.id(), "Alice", 3).join();
                assertEquals("edited||60", text(read.bot()));

                save(store, alice, new HostedMemory.Saved(user, 3, kept("bot", "+1"), kept("world", "+w"), null));
                assertFalse(store.hostedMemoryReplace(user, alice.id(), "Alice", 0, read, kept("late", ""), HostedMemory.User.NONE).join(),
                        "a save between the read and the write wins");
                read = store.hostedMemoryRows(user, 0, "", 3).join();
                assertEquals(HostedMemory.Kept.EMPTY, read.bot(), "no character asked for");
                assertEquals("world|+w|52", text(read.world()));
                assertTrue(store.hostedMemoryReplace(user, 0, "", 3, read, kept("world2", ""), HostedMemory.User.NONE).join());
                assertEquals("world2||60", text(store.hostedMemory(alice.id(), 3).join().world()));
                assertEquals("bot|+1|32", text(store.hostedMemory(alice.id(), 3).join().bot()), "the one row alone");

                assertTrue(store.hostedMemoryReplace(user, 0, "", 0, read, HostedMemory.Kept.EMPTY, new HostedMemory.User(1, new byte[] {4}, 4))
                        .join());
                HostedMemory.Loaded v1 = store.hostedMemoryRows(user, 0, "", 0).join();
                assertEquals(1, v1.user().version());
                assertEquals(4, v1.user().kept());
                save(store, Fixtures.played(alice, 2), new HostedMemory.Saved(user, 3, null, null, new HostedMemory.User(2, new byte[] {5}, 5)));
                assertFalse(store.hostedMemoryReplace(user, 0, "", 0, v1, HostedMemory.Kept.EMPTY, new HostedMemory.User(2, new byte[] {6}, 6))
                        .join(), "the user's memory over the version read alone");
                assertArrayEquals(new byte[] {5}, store.hostedMemoryRows(user, 0, "", 0).join().user().bytes());
                assertEquals(HostedMemory.Kept.EMPTY, store.hostedMemoryRows(user + 1, alice.id(), "Alice", 0).join().bot(),
                        "another user's character has none of theirs");
            } finally {
                store.close();
                three.close();
            }
        }
    }

    private static void save(PgCharacterStore store, CharacterRow row, HostedMemory.Saved hosted) {
        store.saveAll(List.of(new ToSave(row, false, false, 0, List.of(), 0, List.of(), hosted))).saves().getFirst().join();
    }
}
