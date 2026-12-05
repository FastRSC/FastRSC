package fastrsc.server.persist;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import java.util.Optional;
import org.junit.jupiter.api.Test;

/**
 * A store serving one world grants a character's claim once until it is released, by the logout's save or for a claim
 * that never joined: a second login of an account pending or joined is refused (a deliberate deviation (design §2, U1)).
 */
class ClaimTest {

    private static CharacterRow make(CharacterStore store, String name) {
        return store.create(new NewCharacter(name, "pw", "1.2.3.4", "1.2.3.4", 4, 120, 648, 0, 0, new int[18], new int[18]))
                .join();
    }

    private static long granted(Optional<CharacterRow> claim) {
        assertTrue(claim.isPresent(), "the claim is granted");
        return claim.orElseThrow().id();
    }

    @Test
    void a_claim_is_granted_once_until_it_is_released() {
        try (OneWorld.Offline world = OneWorld.offline(TestPostgres.scratch("claims"))) {
            CharacterStore store = world.store();
            CharacterRow twice = make(store, "twice");
            CharacterRow other = make(store, "other");
            assertEquals(twice.id(), granted(store.claim(twice).join()));
            assertEquals(Optional.empty(), store.claim(twice).join());
            assertEquals(other.id(), granted(store.claim(other).join()));
            store.saveAndRelease(twice).join();
            assertEquals(twice.id(), granted(store.claim(twice).join()));
            assertEquals(Optional.empty(), store.claim(twice).join());
            store.release(twice.id()).join();
            assertEquals(twice.id(), granted(store.claim(twice).join()));
        }
    }
}
