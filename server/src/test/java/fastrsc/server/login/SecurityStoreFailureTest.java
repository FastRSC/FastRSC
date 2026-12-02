package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.Handoff;
import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.NewCharacter;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;
import org.junit.jupiter.api.Test;

/**
 * A security-settings packet whose store call fails: upstream's query throws a {@code GameDatabaseException} out of the
 * handler (SecuritySettingsHandler.java:50, :55, :66, :76, :136, :147, :165), the packet fails
 * (PayloadProcessorManager.java:166-168), and the player is asked to leave once any fight ends, "Malformed packet!"
 * (Player.java:2515-2525). So does a contact detail kept as null, which {@code maxLenString} or {@code email.trim()} throws
 * on (DataConversions.java:198-205, SecuritySettingsHandler.java:151-161). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class SecurityStoreFailureTest {

    private static final RuntimeException DOWN = new IllegalStateException("the store is out of reach");

    /** What the store answers each call with: a failure, or the row given. */
    private static final class Store implements CharacterStore {
        Optional<ContactDetails> details;
        Optional<Recovery> pending;
        boolean writesFail;

        @Override
        public CompletableFuture<Optional<ContactDetails>> contactDetails(String username) {
            return details == null ? CompletableFuture.failedFuture(DOWN) : CompletableFuture.completedFuture(details);
        }

        @Override
        public CompletableFuture<Void> putContactDetails(String username, ContactDetails d, boolean insert) {
            return writesFail ? CompletableFuture.failedFuture(DOWN) : CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Optional<Recovery>> recovery(String username, boolean wanted) {
            return pending == null ? CompletableFuture.failedFuture(DOWN) : CompletableFuture.completedFuture(pending);
        }

        @Override
        public CompletableFuture<Void> cancelRecoveryChange(String username) {
            return writesFail ? CompletableFuture.failedFuture(DOWN) : CompletableFuture.completedFuture(null);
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
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void close() {}
    }

    @Test
    void a_store_failure_in_a_security_packet_asks_the_player_to_leave() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        long now = world.wallTime() / 1000;
        CharacterStore.Recovery recent = new CharacterStore.Recovery(List.of("q", "q", "q", "q", "q"), List.of("a", "a", "a", "a", "a"), now - 86400, "10.0.0.1",
                null, null);
        CharacterStore.ContactDetails kept = new CharacterStore.ContactDetails("A Name", "12345", "Land", null, now - 3 * 86400, "10.0.0.1");
        List<String> cases = new ArrayList<>();
        // Each case: the store's answers, then the packet; every one leaves its player asked to leave and shown nothing.
        failing(world, cases, "the details screen's read", s -> {}, (l, p) -> l.detailsScreen(p, () -> cases.add("details screen shown")));
        failing(world, cases, "the recovery screen's read", s -> {}, (l, p) -> l.recoveryScreen(p, () -> cases.add("recovery screen shown")));
        failing(world, cases, "the cancel's read", s -> {}, (l, p) -> l.cancelRecoveryChange(p));
        failing(world, cases, "the cancel's delete", s -> {
            s.pending = Optional.of(recent);
            s.writesFail = true;
        }, (l, p) -> l.cancelRecoveryChange(p));
        failing(world, cases, "the details' read", s -> {}, (l, p) -> l.setDetails(p, new String[] {"A Name", "12345", "Land", ""}));
        failing(world, cases, "the details' insert", s -> {
            s.details = Optional.empty();
            s.writesFail = true;
        }, (l, p) -> l.setDetails(p, new String[] {"A Name", "12345", "Land", ""}));
        failing(world, cases, "a kept email of null", s -> s.details = Optional.of(kept),
                (l, p) -> l.setDetails(p, new String[] {"A Name", "12345", "Land", ""}));
        assertEquals(List.of(), cases);
    }

    private interface Packet {
        void handle(Logins logins, Player p);
    }

    private static void failing(GameWorld world, List<String> wrong, String what, Consumer<Store> answers, Packet packet) {
        Store store = new Store();
        answers.accept(store);
        Logins logins = new Logins(world, store, Handoff.waiting(world.notBuilt), SkillTable.of(world.config), false, 0, 0, 0,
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
        Player p = TestWorld.player(world, "security", 1, 120, 648);
        p.loginIp = "10.0.0.1";
        packet.handle(logins, p);
        if (!p.unregisterRequested || p.unregisterForce != Player.Force.WAIT_UNTIL_COMBAT_ENDS) {
            wrong.add(what + ": the player stays");
        }
        assertFalse(new String(p.out.take(), java.nio.charset.StandardCharsets.ISO_8859_1).contains("successfully"), what);
    }
}
