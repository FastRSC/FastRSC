package fastrsc.server.protocol;

/**
 * What a player's client can do, chosen once at login from its family, its version, the limits a custom client sends in
 * its login packet (LoginPacketHandler.java:509-535) and the transport. The engine and content read capabilities only;
 * the family is the protocol layer's, which picks the decoder and the generator by it.
 *
 * <p>The authentic values are {@code ClientLimitations.setKnownLimitations}' (net/rsc/ClientLimitations.java:31-205) and
 * the version tests of upstream's game logic, each listed with the capability that replaces it in
 * docs/protocol-layer-appendices.md, Appendix B.
 *
 * @param version the version the client logged in with, for the logs and the {@code logins} row
 * @param webSocket whether the connection came over WebSocket
 * @param notedItems the client draws notes; otherwise a note shows as a Shantay pass and a noted offer is spelt out
 * @param customPrivacyOptions privacy settings are the custom 0 to 2, not the authentic flag mapped through the
 *     block-all caches (PlayerSettings.java:70-71)
 * @param bankPinInterface the PIN keypad; otherwise PINs go through five-option menus
 * @param customClientDialogue the PIN opt-out banter (plugins/Functions.java:1009)
 * @param customSleepCaptcha a random sleep word; otherwise always "asleep"
 * @param dropX the drop amount is honoured, on a world that wants it
 * @param equipmentTab the equipment tab's slot -1 actions are honoured, on a world that wants it
 * @param playerUnlockedAppearances the unlocked-appearances packet and the skin colours past 4
 * @param bankWithdrawInventoryFirst a withdraw adds to the inventory before it takes from the bank (Bank.java:499)
 * @param npcIndexModulo NPC indices are sent modulo it (GameStateUpdater.java:137-139); 0 for none
 * @param maxViewRadius the furthest a mob is shown when {@code VIEW_DISTANCE} is past 2 (Mob.java:377-379); -1 for no
 *     limit but the view distance
 * @param maxMenuOptions the options a menu shows (ActionSender.java:1212)
 * @param bankDisplayLimit the "Unable to display all items" warning past 48 slots, or 192 on a members world
 *     (ActionSender.java:1886-1890, :1915)
 * @param questPoints quest points are shown (Player.java:3956-3957)
 * @param retroShopPrices the pre-205 shop price model (Shop.java:179)
 * @param shopMultiBuy a buy or sell of more than one
 * @param legacyPrivateMessageFeedback a private message refused or to an account offline is answered "is offline or has
 *     privacy mode enabled", a client of 204 or below (GameStateUpdater.java:1345-1346, :1359-1363)
 * @param friendRenames the client applies a rename itself
 * @param oldPasswordOnChange the current password is asked for (PasswordChangeRequest.java:80)
 * @param depletedRockScenery a depleted rock is shown as one (GameStateUpdater.java:1111-1116)
 * @param skillUpdatePacket {@code ClientLimitations.supportsSkillUpdate}
 * @param guessedClientVersion the version was guessed, and {@code ::setversion} may change it (RegularPlayer.java:1276-1296)
 * @param authenticGameSettings the game setting indices are the authentic 0 camera, 1 PK mode, 2 mouse, 3 sound, not the
 *     custom client's own (GameSettingHandler.java:101-114, upstream's {@code getClientVersion() <= 235})
 * @param wholeBankAfterUpdate a bank slot's update is followed by the whole bank on a custom-bank world, which upstream
 *     sends only clients 10009 and 10010 (ActionSender.java:2007)
 * @param shopMaxItemId the highest item a shop lists, the lower of it and {@code restrict_item_id}; -1 for any. A custom
 *     client's is the limit its login sent, -1 when it sent none; upstream takes {@code NOTHING} for every custom client
 *     (ActionSender.java:1945-1947), so its own limit never applied, a deliberate deviation (design §2, U89)
 * @param spellChecksFirst a spell's checks run before its kind is looked at, so a cast on a boundary is checked before it
 *     is refused; upstream's other branch refuses it first (SpellHandler.java:261, :369-380, :441-447)
 * @param sceneryGridRange the 8-tile cells within which scenery is added to the view; -1 for the view distance
 *     (GameStateUpdater.java:1084-1090)
 * @param appearanceKeepalive while the appearance screen is open the view is the keepalive alone
 *     (GameStateUpdater.java:63-65)
 * @param echoesOwnChat the client shows its own public chat itself, so the server sends it back only when a plugin said
 *     it (GameStateUpdater.java:603-614)
 * @param inventorySlotUpdates an inventory slot's change or removal goes as its own packet; a 38 or 69 client is sent the
 *     whole inventory instead (ActionSender.java:113-116, :1329-1337, :1825-1829)
 * @param retroView the mobs in view are 38's (GameStateUpdater.java:147-198, :303-382, :687-1043): each one shown sent
 *     whole every tick, those dropped cleared by index first, a moving player dropped and shown anew, and appearances in a
 *     packet apart
 * @param maxPacketLength the longest packet, opcode and payload, the client's read buffer holds; a longer one crashes it.
 *     Upstream bounds no packet; a player update is kept within it, a deliberate deviation (design §2, U101)
 * @param maxPlayersInView the most players the view holds: 251 for an authentic client, as Jagex's server held it, 255
 *     for the custom client, the most its 8-bit count can say. Upstream adds a player and then tests 255
 *     (GameStateUpdater.java:374-376, :445-447), so its count wraps; a deliberate deviation (design §2, U45)
 */
public record ClientProfile(Family family, int version, boolean webSocket, boolean notedItems, boolean customPrivacyOptions,
        boolean bankPinInterface, boolean customClientDialogue, boolean customSleepCaptcha, boolean dropX, boolean equipmentTab,
        boolean playerUnlockedAppearances, boolean bankWithdrawInventoryFirst, int npcIndexModulo, int maxViewRadius,
        int maxMenuOptions, boolean bankDisplayLimit, boolean questPoints, boolean retroShopPrices, boolean shopMultiBuy,
        boolean legacyPrivateMessageFeedback, boolean friendRenames, boolean oldPasswordOnChange, boolean retroAppearanceIds,
        boolean retroWorldLayout, boolean depletedRockScenery, int maxItemId, int maxNpcId, int maxSceneryId, int maxBoundaryId,
        int maxAnimationId, int maxSkinColor, int maxFriends, int maxIgnore, boolean skillUpdatePacket, boolean messageBox,
        boolean systemUpdateTimer, boolean tradeConfirmScreen, boolean itemBank, boolean clickMine, boolean clickFish,
        boolean clickWoodcut, boolean typedPickaxes, boolean androidClient, LoginCodes loginResponseCodes,
        VersionGate enforceClientVersion, boolean guessedClientVersion, boolean authenticGameSettings, boolean wholeBankAfterUpdate,
        int shopMaxItemId, boolean spellChecksFirst, int sceneryGridRange, boolean appearanceKeepalive, boolean echoesOwnChat,
        boolean inventorySlotUpdates, boolean retroView, int maxPacketLength, int maxPlayersInView) {

    /**
     * Upstream's 13 parser and generator families (Player.java:2486-2512, ActionSender.java:56-85), by the versions each
     * serves (Player.java:3952-4010). Only the protocol layer reads it.
     */
    public enum Family {
        CUSTOM, R38, R69, R115, R140, R177, R196, R198, R199, R201, R202, R203, R235;

        /**
         * The family of a version; null for any other, which upstream silently serves as custom (ActionSender.java:83,
         * Player.java:2511) and fastrsc refuses at login.
         */
        public static Family of(int version) {
            if (version > 10000 && version < 20000) {
                return CUSTOM;
            }
            return switch (version) {
                case 38, 39, 40 -> R38;
                case 69 -> R69;
                case 115 -> R115;
                case 140 -> R140;
                case 177 -> R177;
                case 196 -> R196;
                case 197, 198 -> R198;
                case 199 -> R199;
                case 200, 201 -> R201;
                case 202 -> R202;
                case 203 -> R203;
                case 233, 234, 235 -> R235;
                default -> null;
            };
        }
    }

    /** The login code table: below 93, 93 to 204 through {@code translateNewToOld}, or the 0x40-bit codes. */
    public enum LoginCodes { RETRO, LEGACY, MODERN }

    /**
     * The setting that refuses a version other than {@code client_version} (LoginRequest.java:218-224): custom is
     * {@code enforce_custom_client_version}, sprites {@code want_custom_sprites}.
     */
    public enum VersionGate { CUSTOM, SPRITES }

    /** {@code maxMenuOptions} for a client with no limit. */
    public static final int UNBOUNDED = Integer.MAX_VALUE;

    /** {@code ClientLimitations}' fields a custom client's login packet sets; zeros when it sent none. */
    public record LoginLimits(int maxItemId, int maxNpcId, int maxSceneryId, int maxBoundaryId, int maxAnimationId, int maxSkinColor,
            boolean androidClient) {
        public static final LoginLimits NONE = new LoginLimits(0, 0, 0, 0, 0, 0, false);
    }

    /** The profile of a client of {@code version}; null for a version of no family. */
    public static ClientProfile of(int version, LoginLimits limits, boolean webSocket) {
        Family f = Family.of(version);
        if (f == null) {
            return null;
        }
        if (f == Family.CUSTOM) {
            return new ClientProfile(f, version, webSocket, true, true, true, true, true, true, true, version >= 10009, false, 0, -1,
                    UNBOUNDED, false, true, false, true, false, true, true, false, false, true, limits.maxItemId(), limits.maxNpcId(),
                    limits.maxSceneryId(), limits.maxBoundaryId(), limits.maxAnimationId(), limits.maxSkinColor(), 200, 100, true, true,
                    true, true, true, true, true, true, true, limits.androidClient(), LoginCodes.MODERN, VersionGate.CUSTOM, false, false,
                    version == 10009 || version == 10010, limits.maxItemId() > 0 ? limits.maxItemId() : -1, true, -1, false, false,
                    true, false, CUSTOM_PACKET_BUFFER, CUSTOM_VIEW);
        }
        int i = f.ordinal() - 1;
        boolean r235 = f == Family.R235;
        boolean from115 = f.ordinal() >= Family.R115.ordinal();
        boolean from140 = f.ordinal() >= Family.R140.ordinal();
        boolean from177 = f.ordinal() >= Family.R177.ordinal();
        boolean retro = f == Family.R38 || f == Family.R69;
        return new ClientProfile(f, version, webSocket, false, false, false, false, false, false, false, false, true,
                NPC_INDEX_MODULO[i], 15, 5, true, f != Family.R38 || version != 38, !r235, r235, !r235, r235, f != Family.R38 && f != Family.R69,
                f == Family.R38, retro, from177, MAX_ITEM_ID[i], MAX_NPC_ID[i], MAX_SCENERY_ID[i], MAX_BOUNDARY_ID[i],
                MAX_ANIMATION_ID[i], 4, MAX_FRIENDS[i], MAX_IGNORE[i], from115, from140, f.ordinal() >= Family.R196.ordinal(), from115,
                from115, from140, from140, from140, from177, false, retro ? LoginCodes.RETRO : r235 ? LoginCodes.MODERN : LoginCodes.LEGACY,
                VersionGate.SPRITES, retro, true, false, MAX_ITEM_ID[i], false, 4, r235, version >= 92 && version <= 204, !retro,
                f == Family.R38, PACKET_BUFFER[i], AUTHENTIC_VIEW);
    }

    /**
     * The custom client's read buffer: {@code packetsIncoming}, 30,000 bytes (Client_Base PacketHandler.java:33), into which
     * {@code readIncomingPacket} reads the frame's length less its own two bytes, the opcode and the payload
     * (Network_Base.java:97-104).
     */
    private static final int CUSTOM_PACKET_BUFFER = 30_000;

    /** The custom client's view: as many players as its 8-bit count says. */
    private static final int CUSTOM_VIEW = 255;

    /**
     * An authentic client's view, every family alike: none of 14.2 million SEND_PLAYER_COORDS in Jagex's 10,034 archive
     * recordings holds more than 251 players, and ten stay at exactly 251, one player in for each one out (design §2, U45).
     */
    private static final int AUTHENTIC_VIEW = 251;

    /**
     * The authentic families' read buffers, 38 to 235 in Family's order: every Jagex client at hand reads a packet, its
     * opcode and payload, into one of 5,000 bytes. 38: {@code pdata} (mudclient38-deob GameConnection.java:20, read at
     * :234-239). 177: {@code incomingBytes} (mudclient177-deob GameConnection.java:715, read by Packet.java:158-178). 203:
     * rsc-c's {@code incoming_packet}, its port of the 204 client built for 177, 203 or 204 (packet-stream.h:47,
     * mudclient.h:642). 235: {@code client.mg = new ja(5000)}, the buffer its packet handlers read
     * (rsclassic-1091943135.jar), and its own report of a longer packet, "length == 6971 off == 0 buffer length == 5000"
     * (docs/real-client.md §5.1). No 69, 115, 140 or 196 to 202 client is at hand: theirs are taken as the clients' on
     * either side, all 5,000.
     */
    private static final int[] PACKET_BUFFER = {5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000};

    // The authentic families' limits, 38 to 235 in Family's order (ClientLimitations.java:31-205).
    private static final int[] NPC_INDEX_MODULO = {1000, 1000, 1500, 2500, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000};
    private static final int[] MAX_ITEM_ID = {306, 382, 581, 736, 1289, 1289, 1289, 1289, 1289, 1289, 1289, 1289};
    private static final int[] MAX_NPC_ID = {157, 173, 249, 371, 793, 793, 793, 793, 793, 793, 793, 793};
    private static final int[] MAX_SCENERY_ID = {179, 194, 260, 381, 1188, 1188, 1188, 1188, 1188, 1188, 1188, 1188};
    private static final int[] MAX_BOUNDARY_ID = {46, 47, 73, 112, 213, 213, 213, 213, 213, 213, 213, 213};
    private static final int[] MAX_ANIMATION_ID = {115, 122, 122, 174, 228, 228, 228, 228, 228, 228, 228, 228};
    private static final int[] MAX_FRIENDS = {50, 50, 100, 100, 100, 200, 200, 200, 200, 200, 200, 200};
    private static final int[] MAX_IGNORE = {50, 50, 50, 50, 50, 50, 50, 50, 100, 100, 100, 100};

    /** {@code safeNPCIndex} (GameStateUpdater.java:137-142): the index the client is told an NPC by. */
    public int npcIndex(int index) {
        return npcIndexModulo == 0 ? index : index % npcIndexModulo;
    }

    /** Whether the client speaks the custom protocol: content's {@code isUsingCustomClient} (Player.java:4008-4010). */
    public boolean customClient() {
        return family == Family.CUSTOM;
    }
}
