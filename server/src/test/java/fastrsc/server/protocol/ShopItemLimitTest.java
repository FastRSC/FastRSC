package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

/**
 * The highest item a shop lists a client, the lower of its own and {@code restrict_item_id} (ActionSender.java:1945-1947).
 * A custom client's own is the limit its login sent, a deliberate deviation (design §2, U89): upstream takes {@code NOTHING},
 * -1, for every custom client, which compares as the unsigned maximum, so the world's always won.
 */
class ShopItemLimitTest {

    @Test
    void aCustomClientsOwnLimitApplies() {
        var limits = new ClientProfile.LoginLimits(1000, 793, 1188, 213, 228, 4, false);
        assertEquals(1000, ClientProfile.of(10010, limits, false).shopMaxItemId());
    }

    @Test
    void aCustomClientThatSentNoLimitsHasNone() {
        assertEquals(-1, ClientProfile.of(10010, ClientProfile.LoginLimits.NONE, false).shopMaxItemId());
    }

    @Test
    void anAuthenticClientsIsItsVersions() {
        assertEquals(1289, ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false).shopMaxItemId());
        assertEquals(306, ClientProfile.of(38, ClientProfile.LoginLimits.NONE, false).shopMaxItemId());
    }
}
