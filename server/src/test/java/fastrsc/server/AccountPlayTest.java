package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.function.BiConsumer;
import java.util.function.Supplier;
import org.junit.jupiter.api.Test;

/**
 * The play's account state against the store's answers, which a live world takes at a later boundary: a change of the
 * play's own made while an earlier one is being written is never lost to that earlier one's answer.
 */
class AccountPlayTest {

    /** The store's answers held until the test hands them over, as a live world's handoff does between ticks. */
    private final List<CompletableFuture<Optional<CharacterStore.AccountState>>> asked = new ArrayList<>();
    private final List<CharacterStore.AccountChange> changes = new ArrayList<>();
    private final List<Runnable> inbox = new ArrayList<>();

    private final Handoff later = new Handoff() {
        @Override
        public <T> void then(CompletableFuture<T> work, BiConsumer<? super T, ? super Throwable> then) {
            work.whenComplete((v, e) -> inbox.add(() -> then.accept(v, e)));
        }

        @Override
        public <T> CompletableFuture<T> compute(Supplier<T> work) {
            return CompletableFuture.completedFuture(work.get());
        }

        @Override
        public boolean waits() {
            return false;
        }
    };

    private final AccountPlay play = new AccountPlay(change -> {
        changes.add(change);
        CompletableFuture<Optional<CharacterStore.AccountState>> f = new CompletableFuture<>();
        asked.add(f);
        return f;
    }, later, line -> {}, p -> {});

    private static Player player() {
        Player p = new Player("Alice", 1, 18, 14);
        p.groupId = 10;
        p.accountRank = 10;
        return p;
    }

    private void answer(int k, CharacterStore.AccountState s) {
        asked.get(k).complete(Optional.of(s));
        List<Runnable> run = new ArrayList<>(inbox);
        inbox.clear();
        run.forEach(Runnable::run);
    }

    private static CharacterStore.AccountState state(long version, int rank, Map<String, Object> keys) {
        return new CharacterStore.AccountState(1, "Alice", "", rank, version, 0, keys);
    }

    /**
     * {@code ::setgroup} in one tick, a {@code ::mute} in the next before the group's answer: the answer is taken only
     * once the mute is written, and the mute stays, in play and in what is asked of the store.
     */
    @Test
    void a_mute_made_while_a_group_change_is_written_is_not_lost_to_its_answer() {
        Player p = player();
        p.groupId = 4;
        play.change(p);
        assertEquals(1, changes.size());
        p.cache.put("global_mute", -1L);
        answer(0, state(1, 4, Map.of()));
        assertEquals(-1L, p.cache.get("global_mute"), "the mute kept in play");
        assertEquals(2, changes.size(), "and asked of the store");
        assertEquals(List.of(new CharacterStore.KeyChange("global_mute", -1L, CharacterStore.KeyMode.SET, null)), changes.get(1).keys());
        answer(1, state(2, 4, Map.of("global_mute", -1L)));
        assertEquals(-1L, p.cache.get("global_mute"));
        assertEquals(4, p.groupId);
        assertEquals(2, p.accountVersion);
        assertEquals(0, p.accountPending);
        assertNull(p.accountLater);
    }

    /**
     * Another world's state arriving while the play's own change is written waits for it, and the later of the two
     * applies.
     */
    @Test
    void a_state_from_elsewhere_waits_for_the_plays_own_change_and_the_later_applies() {
        Player p = player();
        p.cache.put("mute_expires", 5_000L);
        play.change(p);
        play.taken(p, state(1, 10, Map.of("global_mute", -1L)));
        assertEquals(5_000L, p.cache.get("mute_expires"), "nothing taken while the play's change is written");
        answer(0, state(2, 10, Map.of("global_mute", -1L, "mute_expires", 5_000L)));
        assertEquals(-1L, p.cache.get("global_mute"));
        assertEquals(5_000L, p.cache.get("mute_expires"));
        assertEquals(2, p.accountVersion);
    }

    /**
     * An IP's lift of a player's mutes, from another world, is written only where the account still holds what this
     * world last knew: the change asked is conditional on it, and the store's answer is what the play keeps.
     */
    @Test
    void an_ip_lift_from_elsewhere_is_conditional_on_what_this_world_knew() {
        Player p = player();
        p.cache.put("global_mute", -1L);
        p.cache.put("mute_expires", -1L);
        play.change(p);
        play.lift(p);
        assertEquals(0L, p.cache.get("global_mute"));
        assertEquals(List.of(new CharacterStore.KeyChange("global_mute", 0L, CharacterStore.KeyMode.SET_IF, -1L),
                new CharacterStore.KeyChange("mute_expires", 0L, CharacterStore.KeyMode.SET_IF, -1L)), changes.get(1).keys());
        answer(0, state(1, 10, Map.of("global_mute", -1L, "mute_expires", -1L)));
        // Another world muted the account again before the lift reached the store: the lift wrote nothing of the keys.
        answer(1, state(3, 10, Map.of("global_mute", 99_000L, "mute_expires", 99_000L)));
        assertEquals(99_000L, p.cache.get("global_mute"));
        assertEquals(99_000L, p.cache.get("mute_expires"));
    }

    /**
     * {@code change} as it was before the cache counted its account writes: the play's keys rebuilt and compared at every
     * call. What it would write, from the player's fields as they stand; null for nothing.
     */
    private static CharacterStore.AccountChange rebuilt(Player p) {
        Map<String, Object> keys = new java.util.TreeMap<>();
        for (String k : CharacterStore.ACCOUNT_KEYS) {
            if (p.cache.get(k) != null) {
                keys.put(k, p.cache.get(k));
            }
        }
        boolean rank = p.groupId != p.accountRank;
        if (!rank && keys.equals(p.accountKeys)) {
            return null;
        }
        List<CharacterStore.KeyChange> changed = new ArrayList<>();
        for (String k : new java.util.TreeSet<>(CharacterStore.ACCOUNT_KEYS)) {
            if (!java.util.Objects.equals(keys.get(k), p.accountKeys.get(k))) {
                changed.add(new CharacterStore.KeyChange(k, keys.get(k), CharacterStore.KeyMode.SET, null));
            }
        }
        return new CharacterStore.AccountChange(p.username, rank ? p.groupId : null, null, changed, false, null, "in play", null, null);
    }

    /**
     * Writes of account keys and others through each of the cache's mutators, group changes, states from elsewhere and the
     * store's answers in a seeded random order: each {@code change} writes exactly what the rebuild at every call would
     * have, including nothing.
     */
    @Test
    void change_writes_what_a_rebuild_at_every_call_would() {
        java.util.Random r = new java.util.Random(20261119);
        List<String> keys = List.of("mute_expires", "global_mute", "shadow_mute", "total_played", "say_delay");
        List<Object> values = List.of(0L, -1L, 5_000L, 99_000L, true, false, 3);
        Player p = player();
        long version = 0;
        int answered = 0;
        int writes = 0;
        for (int step = 0; step < 50_000; step++) {
            String k = keys.get(r.nextInt(keys.size()));
            Object v = values.get(r.nextInt(values.size()));
            switch (r.nextInt(12)) {
                case 0, 1, 2 -> p.cache.put(k, v);
                case 3 -> p.cache.remove(k);
                case 4 -> p.cache.merge(k, v, (a, b) -> b);
                case 5 -> p.cache.compute(k, (key, old) -> r.nextBoolean() ? null : v);
                case 6 -> p.cache.putIfAbsent(k, v);
                case 7 -> p.groupId = r.nextBoolean() ? 10 : 4;
                case 8 -> play.taken(p, state(++version, r.nextBoolean() ? 10 : 4, r.nextBoolean() ? Map.of() : Map.of(k.length() % 2 == 0
                        ? "global_mute" : "mute_expires", -1L)));
                case 9 -> {
                    if (answered < asked.size()) {
                        answer(answered++, state(++version, p.groupId, Map.of()));
                    }
                }
                case 10 -> play.lift(p);
                default -> { }
            }
            CharacterStore.AccountChange want = rebuilt(p);
            int before = changes.size();
            play.change(p);
            if (want == null) {
                assertEquals(before, changes.size(), "step " + step + ": nothing written");
            } else {
                assertEquals(before + 1, changes.size(), "step " + step);
                assertEquals(want, changes.getLast(), "step " + step);
                writes++;
            }
        }
        org.junit.jupiter.api.Assertions.assertTrue(writes > 1_000, "the walk wrote " + writes + " changes");
    }
}
