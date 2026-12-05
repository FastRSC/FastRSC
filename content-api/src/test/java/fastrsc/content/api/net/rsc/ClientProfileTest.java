package fastrsc.content.api.net.rsc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.protocol.ClientProfile;
import org.junit.jupiter.api.Test;

/**
 * The profile's limits for every version of the 13 families against {@code ClientLimitations.setKnownLimitations}
 * (ClientLimitations.java:31-205), which content keeps as upstream wrote it; and a custom client's from its login packet.
 */
class ClientProfileTest {

    private static final int[] AUTHENTIC = {38, 39, 40, 69, 115, 140, 177, 196, 197, 198, 199, 200, 201, 202, 203, 233, 234, 235};

    @Test
    void anAuthenticFamilysLimitsAreItsVersions() {
        for (int v : AUTHENTIC) {
            ClientProfile p = ClientProfile.of(v, ClientProfile.LoginLimits.NONE, false);
            ClientLimitations l = new ClientLimitations(v);
            String at = "version " + v;
            assertEquals(l.maxItemId, p.maxItemId(), at);
            assertEquals(l.maxNpcId, p.maxNpcId(), at);
            assertEquals(l.maxSceneryId, p.maxSceneryId(), at);
            assertEquals(l.maxBoundaryId, p.maxBoundaryId(), at);
            assertEquals(l.maxAnimationId, p.maxAnimationId(), at);
            assertEquals(l.maxSkinColor, p.maxSkinColor(), at);
            assertEquals(l.maxFriends, p.maxFriends(), at);
            assertEquals(l.maxIgnore, p.maxIgnore(), at);
            assertEquals(l.maxServerId, p.npcIndexModulo(), at);
            assertEquals(l.maxDialogueOptions, p.maxMenuOptions(), at);
            assertEquals(l.supportsSkillUpdate, p.skillUpdatePacket(), at);
            assertEquals(l.supportsMessageBox, p.messageBox(), at);
            assertEquals(l.supportsSystemUpdateTimer, p.systemUpdateTimer(), at);
            assertEquals(l.supportsConfirmTrade, p.tradeConfirmScreen(), at);
            assertEquals(l.supportsItemBank, p.itemBank(), at);
            assertEquals(l.supportsClickMine, p.clickMine(), at);
            assertEquals(l.supportsClickFish, p.clickFish(), at);
            assertEquals(l.supportsClickWoodcut, p.clickWoodcut(), at);
            assertEquals(l.supportsTypedPickaxes, p.typedPickaxes(), at);
            assertEquals(l.maxItemId, p.shopMaxItemId(), at);
            // Player.java:3956-3957: 14 to 38 have no quest points.
            assertEquals(v > 38, p.questPoints(), at);
            // GameStateUpdater.java:63 (isUsing233CompatibleClient) and :606 (92 to 204).
            assertEquals(v >= 233, p.appearanceKeepalive(), at);
            assertEquals(v >= 92 && v <= 204, p.echoesOwnChat(), at);
            // ActionSender.java:113-116 (isRetroClient): 38, 39, 40 and 69.
            assertEquals(v > 69, p.inventorySlotUpdates(), at);
            // GameStateUpdater.java:147, :303, :687 (isUsing38CompatibleClient, isUsing39CompatibleClient): 38, 39 and 40.
            assertEquals(v <= 40, p.retroView(), at);
        }
    }

    @Test
    void aCustomClientsLimitsAreItsLoginPackets() {
        ClientProfile.LoginLimits sent = new ClientProfile.LoginLimits(1500, 900, 1300, 300, 250, 9, true);
        for (int v : new int[] {10001, 10009, 10010, 19999}) {
            ClientProfile p = ClientProfile.of(v, sent, true);
            ClientLimitations l = new ClientLimitations(v);
            String at = "version " + v;
            assertEquals(1500, p.maxItemId(), at);
            assertEquals(900, p.maxNpcId(), at);
            assertEquals(1300, p.maxSceneryId(), at);
            assertEquals(300, p.maxBoundaryId(), at);
            assertEquals(250, p.maxAnimationId(), at);
            assertEquals(9, p.maxSkinColor(), at);
            assertEquals(true, p.androidClient(), at);
            assertEquals(true, p.webSocket(), at);
            assertEquals(l.maxFriends, p.maxFriends(), at);
            assertEquals(l.maxIgnore, p.maxIgnore(), at);
            assertEquals(l.supportsSystemUpdateTimer, p.systemUpdateTimer(), at);
            assertEquals(v >= 10009, p.playerUnlockedAppearances(), at);
            assertEquals(v == 10009 || v == 10010, p.wholeBankAfterUpdate(), at);
            // The client's own item limit, a deliberate deviation (design §2, U89): upstream's is NOTHING (-1) for every
            // custom client (ActionSender.java:1945-1947).
            assertEquals(1500, p.shopMaxItemId(), at);
            assertEquals(false, p.appearanceKeepalive(), at);
            assertEquals(false, p.echoesOwnChat(), at);
            assertEquals(true, p.inventorySlotUpdates(), at);
            assertEquals(false, p.retroView(), at);
        }
        assertEquals(0, ClientProfile.of(10010, ClientProfile.LoginLimits.NONE, false).maxItemId());
        assertEquals(-1, ClientProfile.of(10010, ClientProfile.LoginLimits.NONE, false).shopMaxItemId(), "none sent: any");
    }

    @Test
    void aVersionOfNoFamilyHasNoProfile() {
        for (int v : new int[] {0, 14, 37, 41, 68, 70, 114, 116, 139, 141, 176, 178, 195, 204, 232, 236, 10000, 20000, 20010000}) {
            assertNull(ClientProfile.of(v, ClientProfile.LoginLimits.NONE, false), "version " + v);
        }
    }
}
