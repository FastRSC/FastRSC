package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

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
import org.junit.jupiter.api.Test;

/**
 * The security-settings packets answered on the game thread with no store call under {@code account_recovery} off (the
 * contact details and recovery questions are not kept, a deliberate deviation (design §2, D-security-details-unkept)):
 * each screen opens, a cancel
 * sends nothing, and a contact detail of null fails the packet as upstream's {@code maxLenString} throwing on it does
 * (DataConversions.java:198-205): the player is asked to leave once any fight ends, "Malformed packet!"
 * (PayloadProcessorManager.java:166-168, Player.java:2515-2525). Needs {@code -Dfastrsc.dataRoot}.
 */
class SecurityStoreFailureTest {

    /** A store every call of which fails the test: none of these packets reaches it. */
    private static final class Store implements CharacterStore {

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
    void the_security_screens_open_and_a_null_detail_asks_the_player_to_leave() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        List<String> shown = new ArrayList<>();
        Player details = handled(world, (l, p) -> l.detailsScreen(p, () -> shown.add("details")));
        Player recovery = handled(world, (l, p) -> l.recoveryScreen(p, () -> shown.add("recovery")));
        Player cancel = handled(world, Logins::cancelRecoveryChange);
        assertEquals(List.of("details", "recovery"), shown);
        for (Player p : List.of(details, recovery, cancel)) {
            assertFalse(p.unregisterRequested);
            assertEquals("", new String(p.out.take(), java.nio.charset.StandardCharsets.ISO_8859_1));
        }
        Player set = handled(world, (l, p) -> l.setDetails(p, new String[] {"A Name", "12345", "Land", ""}));
        assertFalse(set.unregisterRequested);
        assertTrue(new String(set.out.take(), java.nio.charset.StandardCharsets.ISO_8859_1).contains("Your contact details were successfully set!"));
        Player none = handled(world, (l, p) -> l.setDetails(p, new String[] {null, "12345", "Land", ""}));
        assertTrue(none.unregisterRequested && none.unregisterForce == Player.Force.WAIT_UNTIL_COMBAT_ENDS, "a null field: the player stays");
        assertFalse(new String(none.out.take(), java.nio.charset.StandardCharsets.ISO_8859_1).contains("successfully"));
    }

    private interface Packet {
        void handle(Logins logins, Player p);
    }

    private static Player handled(GameWorld world, Packet packet) {
        Store store = new Store();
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
        logins.accountRecovery = false;
        Player p = TestWorld.player(world, "security", 1, 120, 648);
        p.loginIp = "10.0.0.1";
        packet.handle(logins, p);
        return p;
    }
}
