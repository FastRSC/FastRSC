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
 * @param maxNpcId the highest NPC id the client has; one past it is not added to the view (design §2, U260)
 * @param maxSceneryId the highest scenery id the client has; one past it is not sent (design §2, U260)
 * @param maxBoundaryId the highest boundary id the client has; one past it is not sent (design §2, U260)
 * @param maxAnimationId the highest sprite index the client has, its sprites less one; a worn sprite goes out as its
 *     index plus one, 0 for none, and one past the last is sent as 0 (design §2, U260). 38's is its sprites' count,
 *     but 38 is sent its own conversion of them
 * @param maxFriends the most friends the client's list holds, its arrays' length; a name past it crashes the client
 * @param maxIgnore the most ignores the client's list holds, its arrays' length; a name past it crashes the client
 * @param friendListWhole the friend list is one packet the client takes in place of its own; otherwise it is sent one
 *     update per friend, each kept by the client, a name it does not hold added at its list's end
 * @param skillUpdatePacket {@code ClientLimitations.supportsSkillUpdate}
 * @param guessedClientVersion the version was guessed, and {@code ::setversion} may change it (RegularPlayer.java:1276-1296)
 * @param authenticGameSettings the game setting indices are the authentic 0 camera, 1 PK mode, 2 mouse, 3 sound, not the
 *     custom client's own (GameSettingHandler.java:101-114, upstream's {@code getClientVersion() <= 235})
 * @param wholeBankAfterUpdate a bank slot's update is followed by the whole bank on a custom-bank world, which upstream
 *     sends only clients 10009 and 10010 (ActionSender.java:2007)
 * @param shopMaxItemId the highest item a shop lists, the lower of it and {@code restrict_item_id}; -1 for any. A custom
 *     client's is the limit its login sent, -1 when it sent none, a deliberate deviation (design §2, U89)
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
 *     A player update is kept within it, a deliberate deviation (design §2, U101)
 * @param maxPlayersInView the most players the view holds: 251 for an authentic client, as Jagex's server held it, 255
 *     for the custom client, the most its 8-bit count can say, tested before a player is added;
 *     a deliberate deviation (design §2, U45)
 * @param maxGroundItems the most ground items the viewer is shown: the share of its client's scene sprites a frame left
 *     when its view is full of players and NPCs and its client holds its teleport bubbles, and no more than its
 *     client's list of ground items
 * @param maxScenery the most scenery the viewer is shown, its client's list of scenery
 * @param maxBoundaries the most boundaries the viewer is shown, its client's list of boundaries; past each of the three
 *     the viewer is shown the nearest, a deliberate deviation (design §2, U257)
 * @param overheadSlots the entries the client draws over the mobs in its view each frame, of each kind (chat lines, action
 *     bubbles, health bars), its own among them; one past them crashes it. The view keeps each kind within them,
 *     deliberate deviations (design §2, U254, U255, U256)
 * @param knownLimits the ids the client has are known: an authentic family's, or those a custom client's login sent; a
 *     custom client that sent none is sent every id
 * @param skills the skills the client's stat arrays hold, in the server's numbering; a stat or experience update of a
 *     skill past them is not sent (design §2, U260). The custom client's are the world's own, as the server sends them it
 * @param projectileSlots the projectiles in flight the viewer is shown at once, its own among them: the share of its
 *     client's scene sprites kept for them, which {@code maxGroundItems} leaves; past them the viewer's own, those aimed
 *     at it and the nearest are shown, a deliberate deviation (design §2, U261)
 */
public record ClientProfile(Family family, int version, boolean webSocket, boolean notedItems, boolean customPrivacyOptions,
        boolean bankPinInterface, boolean customClientDialogue, boolean customSleepCaptcha, boolean dropX, boolean equipmentTab,
        boolean playerUnlockedAppearances, boolean bankWithdrawInventoryFirst, int npcIndexModulo, int maxViewRadius,
        int maxMenuOptions, boolean bankDisplayLimit, boolean questPoints, boolean retroShopPrices, boolean shopMultiBuy,
        boolean legacyPrivateMessageFeedback, boolean friendRenames, boolean oldPasswordOnChange, boolean retroAppearanceIds,
        boolean retroWorldLayout, boolean depletedRockScenery, int maxItemId, int maxNpcId, int maxSceneryId, int maxBoundaryId,
        int maxAnimationId, int maxSkinColor, int maxFriends, int maxIgnore, boolean friendListWhole, boolean skillUpdatePacket,
        boolean messageBox,
        boolean systemUpdateTimer, boolean tradeConfirmScreen, boolean itemBank, boolean clickMine, boolean clickFish,
        boolean clickWoodcut, boolean typedPickaxes, boolean androidClient, LoginCodes loginResponseCodes,
        VersionGate enforceClientVersion, boolean guessedClientVersion, boolean authenticGameSettings, boolean wholeBankAfterUpdate,
        int shopMaxItemId, boolean spellChecksFirst, int sceneryGridRange, boolean appearanceKeepalive, boolean echoesOwnChat,
        boolean inventorySlotUpdates, boolean retroView, int maxPacketLength, int maxPlayersInView, int maxGroundItems,
        int maxScenery, int maxBoundaries, int overheadSlots, boolean knownLimits, int skills, int projectileSlots) {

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

    /** An authentic client's bank: its count in a byte, its arrays 256 long in the 177 client. */
    private static final int AUTHENTIC_BANK = 255;

    /**
     * The most bank items the client is shown, its first ones: 255 for an authentic client, every one for the custom
     * client, whose bank holds the largest a world has; the rest stay in the bank unshown.
     * A deliberate deviation (design §2, U258).
     */
    public int maxBankShown() {
        return family == Family.CUSTOM ? UNBOUNDED : AUTHENTIC_BANK;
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
                    limits.maxSceneryId(), limits.maxBoundaryId(), limits.maxAnimationId(), limits.maxSkinColor(), 200, 100, false, true, true,
                    true, true, true, true, true, true, true, limits.androidClient(), LoginCodes.MODERN, VersionGate.CUSTOM, false, false,
                    version == 10009 || version == 10010, limits.maxItemId() > 0 ? limits.maxItemId() : -1, true, -1, false, false,
                    true, false, CUSTOM_PACKET_BUFFER, CUSTOM_VIEW, groundItems(CUSTOM_VIEW, CUSTOM_GROUND_ITEMS),
                    CUSTOM_SCENERY, BOUNDARIES, CUSTOM_OVERHEADS, !limits.equals(LoginLimits.NONE), UNBOUNDED, PROJECTILE_SLOTS);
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
                MAX_ANIMATION_ID[i], 4, MAX_FRIENDS[i], MAX_IGNORE[i], !r235, from115, from140, f.ordinal() >= Family.R196.ordinal(), from115,
                from115, from140, from140, from140, from177, false, retro ? LoginCodes.RETRO : r235 ? LoginCodes.MODERN : LoginCodes.LEGACY,
                VersionGate.SPRITES, retro, true, false, MAX_ITEM_ID[i], false, 4, r235, version >= 92 && version <= 204, !retro,
                f == Family.R38, PACKET_BUFFER[i], AUTHENTIC_VIEW, groundItems(AUTHENTIC_VIEW, GROUND_ITEMS[i]), SCENERY,
                BOUNDARIES, OVERHEADS[i], true, SKILLS[i], PROJECTILE_SLOTS);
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
     * The custom client's overhead arrays, 150 entries of each kind (Client_Base mudclient.java:104-113, :417-419), which
     * each frame fills from the players and NPCs in its lists without a bound.
     */
    private static final int CUSTOM_OVERHEADS = 150;

    /**
     * The authentic families' overhead arrays, 38 to 235 in Family's order: 50 entries of each kind in every client at
     * hand. 38: {@code receivedMessages}, {@code actionBubbleX} and {@code healthBarX} (mudclient38-deob mudclient.java:6468-6479).
     * 177: {@code field_408} to {@code field_422} (mudclient177-deob mudclient.java:12825-12827, filled at :6726-6757 and
     * :7057-7095). 235: the counters {@code Ef}, {@code jc} and {@code Bc} into their arrays of 50 (rsclassic-1091943135.jar).
     * No 69, 115, 140 or 196 to 203 client is at hand: theirs are taken as the clients' on either side, all 50.
     */
    private static final int[] OVERHEADS = {50, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50};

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

    /**
     * The sprites a client's scene draws a frame, every family alike: {@code new Scene(surface, 15000, 15000, 1000)} in
     * mudclient38-deob (mudclient.java:340) and mudclient177-deob (mudclient.java:886), rsc-c's {@code scene_new(...,
     * 15000, 15000, 1000)} (mudclient.c:2626), 235's {@code lb(li, 15000, 15000, 1000)} (rsclassic-1091943135.jar), and
     * Client_Base's {@code new Scene(surface, 25000, 50000, 1000)} (mudclient.java:17753). A frame draws a sprite for
     * each player the client holds, the viewer among them, one for each of their projectiles in flight (the custom
     * client's NPCs' too), one for each NPC, ground item and teleport bubble; the next past the scene's arrays throws.
     */
    private static final int SCENE_SPRITES = 1000;

    /** The teleport bubbles a client holds: each family tests its 50 before it adds one (mudclient177-deob mudclient.java:5757). */
    private static final int TELEPORT_BUBBLES = 50;

    /** The NPCs a view holds, every family alike ({@code ViewUpdater.updateNpcs}). */
    private static final int NPCS_IN_VIEW = 255;

    /**
     * The scene sprites kept for projectiles in flight, every family alike. Each client keeps one projectile a mob, set by
     * the update that shows it and drawn for 40 logic cycles, 0.8 s, while its caster is in the client's lists, whether
     * on screen or not: {@code field_634} to {@code field_637} of each player, drawn at mudclient177-deob
     * mudclient.java:6220-6247 and counted down at :3273-3290; 38's {@code projectileRange} (mudclient38-deob
     * mudclient.java:3124-3147, {@code uz = 40} at :6454); 235's {@code ta.w} against {@code nc = 40}
     * (rsclassic-1091943135.jar, the players' loop before the NPCs'); Client_Base's for its players and its NPCs
     * (mudclient.java:5172-5239, {@code projectileMaxRange = 40}). A view full of players, each with one in flight,
     * reaches 252 more sprites (the custom client's 256, and its 255 NPCs' too). Jagex's server showed a 235 viewer at
     * most 5 in flight at once in 10,034 recordings; 50 is ten times that, and leaves a full view 393 ground items.
     */
    private static final int PROJECTILE_SLOTS = 50;

    /**
     * The authentic families' lists of ground items, 38 to 235 in Family's order: 38's {@code maxGroundItems = 500}
     * (mudclient38-deob mudclient.java:6397); 177's 5,000 (mudclient177-deob mudclient.java:12686), rsc-c's
     * {@code GROUND_ITEMS_MAX} (mudclient.h:172) and 235's {@code new int[5000]} (client.java:55305 decompiled). The
     * families with no client at hand are taken as the clients' on either side.
     */
    private static final int[] GROUND_ITEMS = {500, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000};

    /** The custom client's list of ground items: {@code groundItemID = new int[5000]} (Client_Base mudclient.java:127). */
    private static final int CUSTOM_GROUND_ITEMS = 5000;

    /**
     * An authentic client's list of scenery: 38's {@code maxObjects = 1500} (mudclient38-deob mudclient.java:6402), 177's
     * (mudclient177-deob mudclient.java:12691), rsc-c's {@code OBJECTS_MAX} (mudclient.h:167) and 235's
     * {@code new ca[1500]} (client.java:55392 decompiled).
     */
    private static final int SCENERY = 1500;

    /** The custom client's list of scenery: {@code gameObjectInstanceID = new int[5000]} (Client_Base mudclient.java:124). */
    private static final int CUSTOM_SCENERY = 5000;

    /**
     * Every family's list of boundaries: 38's {@code maxWallObjects = 500} (mudclient38-deob mudclient.java:6410), 177's
     * (mudclient177-deob mudclient.java:12699), rsc-c's {@code WALL_OBJECTS_MAX} (mudclient.h:166), 235's
     * {@code new ca[500]} (client.java:55429 decompiled) and Client_Base's (mudclient.java:227).
     */
    private static final int BOUNDARIES = 500;

    /**
     * The ground items a client of {@code view} players in view and a list of {@code list} is shown: the scene's sprites
     * less the viewer's own, the view's players and NPCs, the teleport bubbles and the projectiles' slots,
     * 1000 - (1 + 251) - 255 - 50 - 50 = 393 for an authentic client and 1000 - (1 + 255) - 255 - 50 - 50 = 389 for the
     * custom client, within its list.
     */
    private static int groundItems(int view, int list) {
        return Math.min(list, SCENE_SPRITES - (1 + view) - NPCS_IN_VIEW - TELEPORT_BUBBLES - PROJECTILE_SLOTS);
    }

    // The authentic families' limits, 38 to 235 in Family's order (ClientLimitations.java:31-205).
    private static final int[] NPC_INDEX_MODULO = {1000, 1000, 1500, 2500, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000};
    private static final int[] MAX_ITEM_ID = {306, 382, 581, 736, 1289, 1289, 1289, 1289, 1289, 1289, 1289, 1289};
    private static final int[] MAX_NPC_ID = {157, 173, 249, 371, 793, 793, 793, 793, 793, 793, 793, 793};
    private static final int[] MAX_SCENERY_ID = {179, 194, 260, 381, 1188, 1188, 1188, 1188, 1188, 1188, 1188, 1188};
    private static final int[] MAX_BOUNDARY_ID = {46, 47, 73, 112, 213, 213, 213, 213, 213, 213, 213, 213};
    private static final int[] MAX_ANIMATION_ID = {115, 122, 122, 174, 228, 228, 228, 228, 228, 228, 228, 228};
    /**
     * The authentic families' friend and ignore lists, 38 to 235 in Family's order, the lengths of each client's arrays,
     * which it writes past without a test: 38, 39, 40 and 69 hold 50 and 50 (mudclient38-deob GameConnection.java:26-29,
     * the 39, 40 and 69 jars' {@code long[50]} pairs); 115 to 177, 100 and 50 (the 106, 115, 136, 149 and 175 jars,
     * mudclient177-deob GameConnection.java:716-718); 196 to 199, 200 and 50 (the 196, 197 and 198 jars, the 199 deob);
     * 201 to 235, 200 and 100 (the 201 jar; rsc-c's {@code SOCIAL_LIST_MAX * 2} and {@code SOCIAL_LIST_MAX},
     * mudclient.h:159, :621-624; the 235 client's {@code String[200]} friend and {@code String[100]} ignore arrays). They
     * are {@code ClientLimitations}' too (ClientLimitations.java:32-33, :171-205). No 140 client is at hand: its
     * lists are taken as 136's and 149's.
     */
    private static final int[] MAX_FRIENDS = {50, 50, 100, 100, 100, 200, 200, 200, 200, 200, 200, 200};
    private static final int[] MAX_IGNORE = {50, 50, 50, 50, 50, 50, 50, 50, 100, 100, 100, 100};

    /**
     * The authentic families' stat arrays, 38 to 235 in Family's order: 18 in 177 (mudclient177-deob
     * mudclient.java:12714-12716), rsc-c ({@code PLAYER_SKILL_COUNT}, mudclient.h:174) and 235 ({@code new int[18]},
     * client.java:55322 decompiled), and as many as each family's stats packet fills: 115's 16, 140's 18
     * (rev177.Generator), 69's 16 (rev69.Generator), 38's attack to thieving of the server's numbering
     * (rev38.Generator). 38 and 69 are sent no single stat.
     */
    private static final int[] SKILLS = {18, 16, 16, 18, 18, 18, 18, 18, 18, 18, 18, 18};

    /**
     * The hair colours every client holds, ten: 38's {@code characterHairColors} (mudclient38-deob mudclient.java:6463),
     * 177's {@code field_436} (mudclient177-deob mudclient.java:12837), 235's {@code Dg} (client.java:55321 decompiled)
     * and Client_Base's {@code playerHairColors} (mudclient.java:147); and the top and trouser colours, fifteen, in the
     * arrays beside them.
     */
    private static final int MAX_HAIR_COLOUR = 9;
    private static final int MAX_CLOTHING_COLOUR = 14;

    // A client is sent no id it lacks, a deliberate deviation (design §2, U260): the view and the stat updates test these.

    /** Whether the client has the NPC of {@code id}; one it lacks is not added to the view (design §2, U260). */
    public boolean hasNpc(int id) {
        return id <= maxNpcId || !knownLimits;
    }

    /** Whether the client has the scenery of {@code id}; one it lacks is not sent (design §2, U260). */
    public boolean hasScenery(int id) {
        return id <= maxSceneryId || !knownLimits;
    }

    /** Whether the client has the boundary of {@code id}; one it lacks is not sent (design §2, U260). */
    public boolean hasBoundary(int id) {
        return id <= maxBoundaryId || !knownLimits;
    }

    /** Whether the client has the item of {@code id}, to draw in an action bubble or on the ground (design §2, U260). */
    public boolean hasItem(int id) {
        return id <= maxItemId || !knownLimits;
    }

    /** The worn sprite {@code id}, its index plus one, as the client is sent it: 0 past its sprites (design §2, U260). */
    public int worn(int id) {
        return id - 1 <= maxAnimationId || !knownLimits ? id : 0;
    }

    /** Whether the client's stat arrays hold {@code skill} (design §2, U260). */
    public boolean hasSkill(int skill) {
        return skill < skills;
    }

    /** A hair colour as a client is sent it: past the ten every client holds, the last (design §2, U260). */
    public static int hairColour(int colour) {
        return Math.min(colour, MAX_HAIR_COLOUR);
    }

    /** A top or trouser colour as a client is sent it: past the fifteen every client holds, the last (design §2, U260). */
    public static int clothingColour(int colour) {
        return Math.min(colour, MAX_CLOTHING_COLOUR);
    }

    /** {@code safeNPCIndex} (GameStateUpdater.java:137-142): the index the client is told an NPC by. */
    public int npcIndex(int index) {
        return npcIndexModulo == 0 ? index : index % npcIndexModulo;
    }

    /** Whether the client speaks the custom protocol: content's {@code isUsingCustomClient} (Player.java:4008-4010). */
    public boolean customClient() {
        return family == Family.CUSTOM;
    }
}
