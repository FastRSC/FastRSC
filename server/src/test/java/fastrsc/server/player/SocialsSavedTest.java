package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Handoff;
import fastrsc.server.NotBuilt;
import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SkillTable;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.Test;

/**
 * A player's socials go with its saves: however often its packets change them, nothing of them is written alone, and a
 * save, its logout's final one too, stores them as they stand. A deliberate deviation (design §2, D-socials-every-realm).
 * Needs {@code -Dfastrsc.dataRoot}.
 */
class SocialsSavedTest {

    /** A store that keeps each character's ignores as its last save's row left them, and counts the writes of a character other than its saves. */
    private static final class Store implements CharacterStore {
        final List<Long> alone = new ArrayList<>();
        final List<String> saves = new ArrayList<>();
        final Map<Long, List<Long>> stored = new TreeMap<>();

        List<Long> stored(long id) {
            return stored.getOrDefault(id, List.of());
        }

        @Override
        public CompletableFuture<Optional<CharacterRow>> load(String username) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<CharacterRow> create(NewCharacter c) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Integer> registeredSince(String ip, long sinceSec) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<List<String>> usernames() {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<List<fastrsc.server.social.Backbone.Account>> accounts() {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Void> save(CharacterRow row) {
            return row(row, false);
        }

        @Override
        public CompletableFuture<Void> saveAndRelease(CharacterRow row) {
            return row(row, true);
        }

        private CompletableFuture<Void> row(CharacterRow row, boolean release) {
            saves.add(row.id() + (release ? " release" : ""));
            stored.put(row.id(), row.ignores().stream().map(CharacterRow.Ignore::hash).toList());
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
            alone.add(id);
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Void> saveCache(long id, Map<String, Object> cache) {
            alone.add(id);
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public void close() {}
    }

    private final GameWorld world;
    private final Store store = new Store();
    private final Logins logins;
    private final Friends friends;

    SocialsSavedTest() throws Exception {
        world = TestWorld.of("uranium.conf");
        logins = new Logins(world, store, Handoff.waiting(NotBuilt.STOPPING), SkillTable.of(world.config), false, 0, 0, 0,
                new Logins.OnlineCheck() {
                    @Override
                    public boolean online(long usernameHash) {
                        return false;
                    }

                    @Override
                    public int count() {
                        return 0;
                    }

                    @Override
                    public boolean atIndex(int index) {
                        return false;
                    }
                });
        logins.log = line -> {};
        logins.onDeparture(p -> {
            p.membership.ended();
            p.loggedIn = false;
            p.removed = true;
        });
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        friends = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {})
                .packets()
                .friends();
        friends.wire(new fastrsc.server.social.LocalBackbone(List.of(), h -> null), List::of, false);
    }

    /** {@code name}, loaded, its account fenced, in the world, as Logins.loaded and GameServer.join leave it. */
    private Player admitted(String name, int k) throws Exception {
        Player p = TestWorld.player(world, name, k, 120 + k, 648);
        p.databaseId = 100 + k;
        p.password = "pw";
        p.membership.admitted();
        java.lang.reflect.Field f = Logins.class.getDeclaredField("fence");
        f.setAccessible(true);
        Object fence = f.get(logins);
        for (String step : List.of("loaded", "admitted")) {
            var m = fence.getClass().getDeclaredMethod(step, Player.class);
            m.setAccessible(true);
            m.invoke(fence, p);
        }
        return p;
    }

    /** {@code p}'s ignore packets as its client sends them: {@code +name} a delayed ignore (194), {@code -name} a removal (241). */
    private void ignores(Player p, String... ops) {
        for (String op : ops) {
            friends.handle(p, op.startsWith("+") ? Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE : Inbound.Op.SOCIAL_REMOVE_IGNORE, op.substring(1));
        }
    }

    private static List<Long> listed(Player p) {
        return new ArrayList<>(p.ignores);
    }

    @Test
    void socials_spam_is_written_by_the_saves_alone() throws Exception {
        Player alice = admitted("alice", 0);
        int sent = 0;
        for (int t = 0; t < 40; t++) {
            // Each name but the tick's last two taken off again at once: the list grows by two a tick.
            for (int k = 0; k < 50; k++) {
                if (k % 2 == 1 && k < 48) {
                    ignores(alice, "-zq" + sent);
                } else {
                    sent++;
                    ignores(alice, "+zq" + sent);
                }
            }
            logins.runBetweenTicks();
        }
        assertEquals(List.of(), store.alone, "nothing of alice written but by a save");
        assertTrue(store.saves.isEmpty(), "no save asked");

        alice.saving = true;
        logins.queueSave(alice, false);
        logins.runBetweenTicks();
        assertEquals(List.of("100"), store.saves, "the save");
        assertEquals(listed(alice), store.stored(alice.databaseId), "the save's row has the list as it stands");
        assertEquals(List.of(), store.alone);
    }

    @Test
    void the_logouts_save_stores_the_socials_as_they_stand() throws Exception {
        Player alice = admitted("alice", 0);
        ignores(alice, "+first", "+second");
        alice.saving = true;
        logins.queueSave(alice, false);
        logins.runBetweenTicks();
        assertEquals(listed(alice), store.stored(alice.databaseId));

        ignores(alice, "+third", "-first", "+fourth", "-fourth");
        logins.runBetweenTicks();
        List<Long> list = listed(alice);
        assertFalse(list.equals(store.stored(alice.databaseId)), "the change waits for a save");
        alice.saving = true;
        logins.queueSave(alice, true);
        logins.runBetweenTicks();
        assertEquals("100 release", store.saves.getLast(), "the logout's final save");
        assertEquals(list, store.stored(alice.databaseId), "the final save's row has the lists as they stood");
        for (int k = 0; k < 4; k++) {
            logins.runBetweenTicks();
        }
        assertEquals(List.of(), store.alone, "nothing written alone");
        assertFalse(alice.membership.inWorld(), "alice left");
    }
}
