package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import java.util.ArrayList;
import java.util.List;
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

    private static CharacterStore.AccountState state(long version, int rank, CharacterStore.UserFlags flags) {
        return new CharacterStore.AccountState(1, "Alice", "", rank, version, 0, flags);
    }

    private static CharacterStore.UserFlags flags(Long muteExpires, Long globalMute) {
        return new CharacterStore.UserFlags(muteExpires, globalMute, null, false);
    }

    private static final CharacterStore.UserFlags NONE = CharacterStore.UserFlags.NONE;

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
        p.flags = flags(null, -1L);
        answer(0, state(1, 4, NONE));
        assertEquals(-1L, p.flags.globalMute(), "the mute kept in play");
        assertEquals(2, changes.size(), "and asked of the store");
        assertEquals(List.of(new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, -1L, CharacterStore.FlagMode.SET)),
                changes.get(1).flags());
        answer(1, state(2, 4, flags(null, -1L)));
        assertEquals(-1L, p.flags.globalMute());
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
        p.flags = flags(5_000L, null);
        play.change(p);
        play.taken(p, state(1, 10, flags(null, -1L)));
        assertEquals(5_000L, p.flags.muteExpires(), "nothing taken while the play's change is written");
        answer(0, state(2, 10, flags(5_000L, -1L)));
        assertEquals(-1L, p.flags.globalMute());
        assertEquals(5_000L, p.flags.muteExpires());
        assertEquals(2, p.accountVersion);
    }

    /**
     * An IP's lift of a player's mutes, from another world, is written only where the account still holds what this
     * world last knew: the change asked is conditional on it, and the store's answer is what the play keeps.
     */
    @Test
    void an_ip_lift_from_elsewhere_is_conditional_on_what_this_world_knew() {
        Player p = player();
        p.flags = flags(-1L, -1L);
        play.change(p);
        play.lift(p);
        assertEquals(0L, p.flags.globalMute());
        assertEquals(List.of(new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, 0L, CharacterStore.FlagMode.SET_IF, -1L),
                new CharacterStore.FlagChange(CharacterStore.Flag.MUTE_EXPIRES, 0L, CharacterStore.FlagMode.SET_IF, -1L)), changes.get(1).flags());
        answer(0, state(1, 10, flags(-1L, -1L)));
        // Another world muted the account again before the lift reached the store: the lift wrote nothing of the flags.
        answer(1, state(3, 10, flags(99_000L, 99_000L)));
        assertEquals(99_000L, p.flags.globalMute());
        assertEquals(99_000L, p.flags.muteExpires());
    }

    /** What {@code change} should write from the player's fields as they stand, each flag that differs; null for nothing. */
    private static CharacterStore.AccountChange expected(Player p) {
        boolean rank = p.groupId != p.accountRank;
        List<CharacterStore.FlagChange> changed = new ArrayList<>();
        for (CharacterStore.Flag f : CharacterStore.Flag.values()) {
            if (!java.util.Objects.equals(p.flags.get(f), p.accountFlags.get(f))) {
                changed.add(new CharacterStore.FlagChange(f, p.flags.get(f), CharacterStore.FlagMode.SET));
            }
        }
        if (!rank && changed.isEmpty()) {
            return null;
        }
        return new CharacterStore.AccountChange(p.username, rank ? p.groupId : null, null, changed, false, null, "in play", null, null);
    }

    /**
     * Changes of the flags, group changes, states from elsewhere and the store's answers in a seeded random order: each
     * {@code change} writes exactly the flags that differ from what the world last knew stored, and nothing when none does.
     */
    @Test
    void change_writes_the_flags_that_differ() {
        java.util.Random r = new java.util.Random(20261119);
        CharacterStore.Flag[] all = CharacterStore.Flag.values();
        List<Long> ends = java.util.Arrays.asList(null, 0L, -1L, 5_000L, 99_000L);
        Player p = player();
        long version = 0;
        int answered = 0;
        int writes = 0;
        for (int step = 0; step < 50_000; step++) {
            CharacterStore.Flag f = all[r.nextInt(all.length)];
            Object v = switch (f) {
                case MUTE_EXPIRES, GLOBAL_MUTE -> ends.get(r.nextInt(ends.size()));
                case SHADOW_MUTE -> r.nextInt(3) == 0 ? null : r.nextBoolean();
                case MAP_HIDDEN -> r.nextBoolean();
            };
            switch (r.nextInt(10)) {
                case 0, 1, 2, 3 -> p.flags = p.flags.with(f, v);
                case 4 -> p.groupId = r.nextBoolean() ? 10 : 4;
                case 5 -> play.taken(p, state(++version, r.nextBoolean() ? 10 : 4, r.nextBoolean() ? NONE : NONE.with(r.nextBoolean()
                        ? CharacterStore.Flag.GLOBAL_MUTE : CharacterStore.Flag.MUTE_EXPIRES, -1L)));
                case 6 -> {
                    if (answered < asked.size()) {
                        answer(answered++, state(++version, p.groupId, NONE));
                    }
                }
                case 7 -> play.lift(p);
                default -> { }
            }
            CharacterStore.AccountChange want = expected(p);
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
