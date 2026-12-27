package fastrsc.server.model.player;

import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * A logged-in player: the state the digest, world entry and the view read. Owned by the game thread.
 */
public final class Player extends fastrsc.server.model.Mob {

    /** {@code Equipment.SLOT_COUNT}. */
    public static final int EQUIPMENT_SLOTS = 14;
    /** {@code Inventory.MAX_SIZE}. */
    public static final int INVENTORY_SIZE = 30;
    /** {@code Player.MAX_FATIGUE}. */
    public static final int MAX_FATIGUE = 150_000;
    /** The appearance sprite slots ({@code Player.wornItems}, Player.java:354). */
    public static final int WORN_SLOTS = 12;
    /** {@code BankPreset.PRESET_COUNT}. */
    public static final int BANK_PRESETS = 2;

    public final String username;
    public final long usernameHash;
    public int index = -1;

    public final int[] level;
    public final int[] maxLevel;
    /** The experience by skill, in quarter points, as the world holds it ({@code fastrsc.server.player.Xp}). */
    public final long[] xp;
    /**
     * {@code Skills.expCaps} (Skills.java:28, :220-222): the second each skill first reached the experience limit or
     * wrapped, 0 for never. Nothing reads it but the stamp itself; it is not stored.
     */
    public final long[] expCaps;

    public int fatigue;
    public int combatStyle;
    public final boolean[] prayers;
    /** {@code Player.skullEvent}: the "Player Add Skull" event while skulled, else null. */
    public fastrsc.server.event.GameEvent skullEvent;
    /** {@code Player.chargeEvent}: the "Charge Spell Removal" event while charged, else null. */
    public fastrsc.server.event.GameEvent chargeEvent;
    /** {@code PlayerSettings.attackedBy}: game ms each player last attacked this one, by username hash. */
    public final java.util.HashMap<Long, Long> attackedBy = new java.util.HashMap<>();
    /** {@code Player.kills} and {@code deaths}: players killed and deaths to a player, in the wilderness. */
    public int pkKills;
    public int pkDeaths;
    /** {@code lastAntidote} and {@code poisonProtectionTime}: game ms, 0 for none (Player.java:232-236). */
    public long lastAntidote;
    public long poisonProtectionTime;
    /** {@code Player.cannonEvent} (Player.java:118): content's cannon firing, which every reset stops. */
    public fastrsc.server.event.GameEvent cannonEvent;

    public final ItemList inventory = new ItemList();
    public final Item[] equipment = new Item[EQUIPMENT_SLOTS];
    public final ItemList bank = new ItemList();
    /** Each preset's 30 inventory and 14 equipment slots; null for an empty one. */
    public final Item[][] presetInventory = new Item[BANK_PRESETS][INVENTORY_SIZE];
    public final Item[][] presetEquipment = new Item[BANK_PRESETS][EQUIPMENT_SLOTS];
    /** The quests' stages by quest id; changed only through {@link #setQuestStage}. */
    public final Map<Integer, Integer> quests = new TreeMap<>();
    public int questPoints;
    /** The NPC kills by NPC id; changed only through {@link #putKills}. */
    public final Map<Integer, Integer> kills = new TreeMap<>();
    /**
     * The ids of {@link #kills} in the order upstream's {@code killCache} first had them put (Player.java:111): the
     * login's rows (PlayerService.java:363-369), then each NPC's first kill (Player.java:3661-3662). Nothing is ever
     * removed from that {@code HashMap}, so its iteration order, which {@code ::kills} lists in
     * (RegularPlayer.java:1148, :1164), follows from this order alone. Upstream's rows come back as they were first
     * inserted (MySqlQueries.java:158 has no ORDER BY, over a table keyed by its {@code ID} alone), which is first-kill
     * order within a bucket; the store hands a login its rows by NPC id, so two ids of one bucket that were both loaded
     * list the lower first until the store keeps this order.
     */
    public final List<Integer> killsPut = new ArrayList<>();
    public int npcKills;
    /** {@code Player.lastNpcKilledId}: -1 for none this session. */
    public int lastNpcKilledId = -1;
    /** The {@code can_range_again} attribute: a tick before which no shot is fired; 0 for none. */
    public long canRangeAgain;
    /** {@code Player.rangeEvent} and {@code throwingEvent}: the shooting under way, null for none. */
    public fastrsc.server.event.GameEvent rangeEvent;
    public fastrsc.server.event.GameEvent throwingEvent;
    /** The {@code warned_xp_off} attribute: told once a session that experience is off. */
    public boolean warnedXpOff;
    /** The player cache: Integer, String, Boolean or Long values. */
    public final PlayerCache cache = new PlayerCache();
    /** The user's mutes and map opt-out in play ({@code setMuteExpires} and the rest, Player.java:1346-1376). */
    public fastrsc.server.persist.CharacterStore.UserFlags flags = fastrsc.server.persist.CharacterStore.UserFlags.NONE;
    /**
     * The account's state as this world last knew it stored (docs/account-changes.md §4.5): its rank and its user's
     * flags, at {@link #accountVersion}. The play is compared with it at each tick boundary, and what differs is an
     * account change; a later state from another world is taken into both.
     */
    public int accountRank;
    public fastrsc.server.persist.CharacterStore.UserFlags accountFlags = fastrsc.server.persist.CharacterStore.UserFlags.NONE;
    public long accountVersion;
    /**
     * {@code lastRecoveryChangeRequest} (Player.java:248): the wall second of the account's pending recovery change as the
     * load read it, 0 for none; the welcome box counts the days since it.
     */
    public long lastRecoveryChangeRequest;
    /** The account changes of this player's play not yet committed: while any is, a later state waits in {@link #accountLater}. */
    public int accountPending;
    public fastrsc.server.persist.CharacterStore.AccountState accountLater;

    public boolean sleeping;
    /** {@code sleepStateFatigue}: the fatigue the sleep screen shows, falling while the player sleeps. */
    public int sleepStateFatigue;
    /** The generated sleep word, or the prerendered image's index, the answer is checked against. */
    public String sleepword;
    public int prerenderedSleepwordIndex;
    /**
     * The picture of the word the player sleeps on, which a session attaching while it sleeps is sent; null awake.
     * A deliberate deviation (design §2, D-attach).
     */
    public java.util.concurrent.CompletableFuture<byte[]> sleepPicture;
    /** {@code incorrectSleepTries}: wrong answers since the last right one, counted on worlds with fatigue. */
    public int incorrectSleepTries;
    public int groupId = 10;
    /** {@code denyAllLogoutRequests}, staff's {@code ::stayin} (Player.java:138, :2095-2106); for the session only. */
    public boolean denyAllLogoutRequests;
    /**
     * Auto camera, one mouse button, sound off: the players table's {@code cameraauto},
     * {@code onemouse} and {@code soundoff}, whose column defaults a new character gets (1, 0, 0).
     */
    public final boolean[] gameSettings = {true, false, false};
    /**
     * {@code Player.preferredLanguage} as a locale name: set at login from the cache (PlayerService.java:
     * 472-478) and kept for the session, whatever later happens to the cache key.
     */
    public String preferredLanguage = "None";
    /** Block chat, private, trade, duel, hide status: the players table's {@code block_*} columns. */
    public final int[] privacy = new int[5];

    /** Game-time seconds of the last login, from the store; 0 for a character that never logged in. */
    public long lastLogin;
    public String lastIp = "0.0.0.0";
    /**
     * This session's login, which {@code World.registerPlayer} writes on the stored account as it joins (World.java:678):
     * game-time seconds and the client's IP; 0 and null before the player joins.
     */
    public long loginStamp;
    public String loginIp;
    /**
     * Whether this session is the operator's own from an address not public, under {@code public_clients_only}
     * ({@link fastrsc.server.net.ClientAddresses.Standing#OPERATOR_LOCAL}): {@link #loginIp} is still its connection's, which
     * the packet filter counts, but the account keeps {@link #lastIp}, so the address is matched and sanctioned nowhere.
     */
    public boolean operatorLocal;

    /**
     * Whether this session plays over a fastrsc link (a bot channel, the launcher's or the browser client's), whose login a
     * session or browser token opened, never a game password (D-bot-transport, D-browser-link).
     */
    public boolean linked;

    /**
     * Whether a map control plays this session (docs/2026-11-24-world-map.md §7.8): a direct login of the character takes
     * it over. A deliberate deviation (design §2, D-map-control).
     */
    public boolean mapControlled;

    /**
     * Whether a hosted bot plays this session (docs/hosted-engine.md): its outbox writes typed records for its engine and
     * it is sent no view. A deliberate deviation (design §2, D-hosted-engine).
     */
    public boolean hosted;
    /**
     * A hosted bot whose engine checks its views against the server's: its view, made as a socket player's and written
     * nowhere, keeps the chat its updates carried, and the engine is told what it holds each tick
     * (HostedGenerator.VIEW_CHECK). D-hosted-engine.
     */
    public boolean viewChecked;
    /**
     * A hosted bot whose views are not checked: its view keeps its NPCs and its zone alone, what content reads of it (the
     * cannon's targets, the zone change); its engine makes the rest from the world's feed. D-hosted-engine.
     */
    public boolean viewNpcsOnly;
    /**
     * A hosted-family channel's player's view updates, its custom client's frames within that client's buffer, which the
     * update writes to the seat as VIEW records ({@link fastrsc.server.protocol.HostedView}); null for any other
     * session. D-hosted-family.
     */
    public Outbox viewOut;
    /**
     * A hosted bot's memory, its seat's, which its saves take and write with it (docs/hosted-engine.md §10); null for
     * any other session. D-hosted-engine.
     */
    public fastrsc.server.persist.HostedMemory.Source hostedMemory;

    /** The address this session writes on the account: the login's; the stored one before the join, and when operator-local. */
    public String recordedIp() {
        return loginIp != null && !operatorLocal ? loginIp : lastIp;
    }
    /**
     * {@code LoginRequest.usernameChangeType} (LoginRequest.java:40): how the login's name led to this account, -1 when it
     * is the account's own; the join explains an inappropriate (1) or released (3) one (ActionSender.java:2171-2182).
     */
    public int usernameChangeType = -1;
    /** {@code Player.changingAppearance}: the appearance screen is open, so an appearance packet is taken. */
    public boolean changingAppearance;
    /** {@code changingRecovery} and {@code changingDetails}: the recovery or contact details screen was sent. */
    public boolean changingRecovery;
    public boolean changingDetails;
    /** The {@code failedTicks} attribute: ticks in a row {@code guardPlayer} caught (Server.java:676-683). */
    public int failedTicks;
    /**
     * {@code UpdateFlags.hpUpdate}: the server index its {@code HpUpdate} was made with, -1 for none; the hits are read as
     * the update is written (HpUpdate.java:12-24).
     */
    public int hpUpdate = -1;
    /** {@code openPkPoints}, kept in the cache's {@code openpk_points} over a logout or a save (Player.java:1017-1019). */
    public long openPkPoints;
    /** {@code currentLogin}: game ms of {@code setLoggedIn(true)} (Player.java:2079). */
    public long currentLogin;
    public int ironMan;
    public int ironManRestriction = 1;
    /** {@code IRON_MAN_HC_DEATH}: what a hardcore iron man became at its death (Player.java:512-515). */
    public int ironManHcDeath;
    /** {@code Player.party}, null out of one. */
    public Party party;
    /** {@code activePartyInvitation}: the invite this player has yet to answer. */
    public Party.Invite partyInvite;
    /** {@code expShared}, only ever set to 0 (Party.java:65). */
    public int expShared;

    /** {@code PlayerAppearance}: hair, top, trouser and skin colours, head and body sprites. */
    public int hairColour = 2;
    public int topColour = 8;
    public int trouserColour = 14;
    public int skinColour;
    public int headSprite = 1;
    public int bodySprite = 2;
    /**
     * {@code PlayerAppearance.impersonatingNpc} with its {@code npcAppearance} (PlayerAppearance.java:19-20, :184-191),
     * the state of the appearance object the player has now: {@code PlayerSettings.setAppearance} hands over another
     * (PlayerSettings.java:115-117), and the appearance screen makes a new one (PlayerAppearanceUpdater.java:62-95).
     * Saves keep the player's own colours (GameDatabase.java:818-821).
     */
    public Impersonation impersonation = new Impersonation();
    public boolean male = true;
    /** {@code Player.wornItems}: the appearance id shown per sprite slot. */
    public final int[] wornItems = new int[WORN_SLOTS];
    public int appearanceId;
    /** {@code UpdateFlags.appearanceChanged}, true for a new player (UpdateFlags.java:19). */
    public boolean appearanceChanged = true;
    public boolean[] unlockedSkinColours = new boolean[0];

    /** Friends by username hash, in hash order ({@code Social.friendList}, a TreeMap), with the names as added. */
    public final TreeMap<Long, String> friends = new TreeMap<>();
    /** {@code friendListFormerNames}. */
    public final TreeMap<Long, String> friendFormerNames = new TreeMap<>();
    /** {@code Social.ignoreList}, in the order added, a name twice when ignored twice. */
    public final Ignores ignores = new Ignores();
    /** {@code ignoreListFormerNames}: each ignored hash's former name's hash, kept when the hash is unignored. */
    public final TreeMap<Long, Long> ignoreFormerHashes = new TreeMap<>();
    /**
     * The name's socials as the bus orders the changes to them, which its saves store, on a world whose bus keeps its
     * messages; null on another, or once the bus lost changes this world had yet to read.
     * A deliberate deviation (design §2, D-socials-every-realm).
     */
    public fastrsc.server.social.Ordered ordered;
    /** This session's number on its world, which its changes to its socials carry. */
    public long socialsSession;
    /** {@code getFormerName}: "" for an account never renamed. */
    public String formerName = "";
    /** {@code privateMessageQueue}: at most two, one delivered a tick (Player.java:2364-2368). */
    public final java.util.ArrayDeque<PrivateMessage> privateMessages = new java.util.ArrayDeque<>();
    /** This player as other players' socials read it, made once ({@code Friends.peer}). */
    public fastrsc.server.social.Peer peer;

    /** A private message waiting in the queue: the line and the friend's hash. */
    public record PrivateMessage(String message, long friend) {}

    /** The friends this session's client holds, by hash, as {@code Friends.shownFriends} keeps them. */
    public java.util.TreeSet<Long> shownFriends;
    /** The ignores it holds, by hash; both null until it is sent its first list, neither past its profile's limit. */
    public java.util.TreeSet<Long> shownIgnores;

    public boolean loggedIn;
    /**
     * The client's version: the profile's at login, which {@code ::setversion} may change (RegularPlayer.java:1293). Content
     * reads it for what was out by a client version (docs/protocol-layer.md §5.4); the codec stays the profile's.
     */
    public int clientVersion;
    /** The code its login was answered with, which a session's recording begins with (LoginPacketHandler.java:62-65). */
    public int loginResponse;
    /** With {@code want_pcap_logging}, the session's recording (net.Pcap); else null. */
    public fastrsc.server.net.Pcap.Recorder pcap;
    /** {@code questStages}' key order: a ConcurrentHashMap (Player.java:113), which is only ever put into. */
    public final ConcurrentHashOrder questOrder = new ConcurrentHashOrder();
    private long questWrites;
    /** {@code Player.unregisterRequest}: asked for during the tick, decided at its logout phase. */
    public boolean unregisterRequested;
    /** The request's {@code UnregisterForcefulness}. */
    public Force unregisterForce;
    /** {@code Player.unregisterEvent}: the "Unregister Player" event, once a request has had to wait; never cleared. */
    public fastrsc.server.event.GameEvent unregisterEvent;

    /** {@code UnregisterForcefulness}: a logout packet fails in combat, a closed channel waits it out, the wait's end forces. */
    public enum Force {
        FORCED, WAIT_UNTIL_COMBAT_ENDS, FAIL_IN_COMBAT
    }
    /** The login history's session, open from the join to its close; null before and after. */
    public fastrsc.server.persist.LoginHistory.Session history;
    /** The session once closed with its final save's row, which a refusal of that save corrects; null before. */
    public fastrsc.server.persist.LoginHistory.Session closedHistory;
    /** How the session is to end in the login history, as the unregister request taken said; null for none yet. */
    public fastrsc.server.persist.LoginHistory.End logoutEnd;
    /** What the end's caller said of it, null for nothing. */
    public String logoutDetail;
    /** The end the unregister request waiting for the logout phase gives, and what its caller said; null for none. */
    private fastrsc.server.persist.LoginHistory.End requestEnd;
    private String requestDetail;
    /** The logout's wall ms, for the login history; 0 before the logout. */
    public long logoutMs;
    /** {@code isUnregistering}: the logout has begun; the save that ends it is queued. */
    public boolean unregistering;
    /** The logout save has finished: the player leaves the world list between ticks. */
    public boolean unregistered;
    /** The connection's read side has ended. */
    public boolean connectionClosed;
    /** Another world holds this player's session: it logs out and leaves without being saved (design §8). */
    public boolean sessionLost;
    /** Game time of the player's construction at login ({@code sessionStart}, reference Player.java:446). */
    public long sessionStart;
    /** The logout save is queued: the connection is closing and nothing more goes out. */
    public boolean logoutQueued;
    /** The store's row id, the stored password and when the character was made (wall seconds). */
    public long databaseId;
    /** This player as the items its pack or stake leaves keep it. */
    public final fastrsc.server.model.GroundItem.Source source = new fastrsc.server.model.GroundItem.Source(this);
    public String password;
    public long createdAt;
    /** {@code Player.activity}: steps and saves towards a kitten's growth (Player.java:1950-1958). */
    public int activity;
    /** {@code lastSpellCast}: wall ms, 0 for never, stored in the cache ({@code last_spell_cast}) with every save. */
    public long lastSpellCast;
    public long lastShot;
    /**
     * {@code usernameChangePending}: a staff rename, content's {@code UsernameChange.doChangeUsername}, run after each save
     * that succeeds (PlayerService.java:102-105); it does nothing until the save is the logout's. Null for none.
     */
    public Runnable usernameChangePending;
    /** {@code lastReport}: game ms of the last abuse report taken, 0 for never (Player.java:256). */
    public long lastReport;
    /** {@code lastExchangeTime} and {@code lastClientActivity}: game ms, the player's construction at first (reference Player.java:145, :262). */
    public long lastExchangeTime;
    public long lastClientActivity;
    /** {@code lastSaveTime}, {@code lastTimedEvent} and {@code Mob.lastMovement}: game ms, the player's construction at first. */
    public long lastSaveTime;
    public long lastTimedEvent;
    public long lastMoved;
    /**
     * The movement timer's count, the ticks out of combat since {@code lastMoved} was last set, and the {@code lastMoved}
     * it counts from (PlayerEvents.updateTimeouts). Upstream counts game time since {@code lastMoved}
     * (GameStateUpdater.java:121-131).
     */
    public int stillTicks;
    public long stillSince;
    /** {@code Mob.warnedToMove}: told to move by the idle check. */
    public boolean warnedToMove;
    /**
     * {@code Player.speakTongues} (Player.java:141), content's to set: its public and private chat garbled
     * (ChatHandler.java:46-50, FriendHandler.java:180-184).
     */
    public boolean speakTongues;
    /**
     * {@code Player.preferredIcon} (Player.java:137), content's to set ({@code ::set_icon}, PlayerModerator.java:803-812):
     * the icon staff chose, -1 for none; never saved.
     */
    public int preferredIcon = -1;
    /** {@code Player.isSaving}: a save is queued and not yet written. */
    public boolean saving;
    /**
     * A save other than the periodic autosave was asked for (a trade's, a duel's, the bank's, the auction house's,
     * content's): the next save taken commits durably whatever the store does with autosaves.
     */
    public boolean durableSave;
    /**
     * A save other than the periodic autosave was asked for while one was being written: another is taken once that
     * one is, so the save asked for is never left to the next autosave, a deliberate deviation (design §2, D-forced-save-retaken).
     */
    public boolean saveAgain;
    /** Its place in the world, which only the world's lifecycle moves (docs/item-integrity.md §15.4). */
    public final Membership membership = new Membership();
    /** Its friends and clan were told it is online, at its admission; told it left at its departure. */
    public boolean announced;
    /**
     * Out of the world with its final save not yet answered: its row taken as it left, its account refused a login here
     * and its session held from every other world until that save commits (docs/item-integrity.md §15).
     */
    public boolean departing;
    /** The save pass ({@code GameWorld.savePass}) of the player's last save the store has written; -1 before any. */
    public long committedPass = -1;
    /** What this player took from other characters since its last save was taken, which that save carries; null for none. */
    public java.util.List<fastrsc.server.persist.Handover> handovers;
    /**
     * The staff edits made to this player (docs/staff-edits.md §4) whose save has not yet committed: every save taken
     * carries all of them, and one that commits takes off those it carried. Null for none.
     */
    public java.util.List<fastrsc.server.persist.StaffEditDone> staffEdits;
    /**
     * The ids of the staff edits made to this player this session, each with its refusal (empty for one made): an edit
     * delivered again is made once. Null for none.
     */
    public java.util.Map<String, String> staffEditsMade;
    /** Whose next saves commit together with this player's (a trade's, a duel's, the auction house's); null for none. */
    public fastrsc.server.login.Joint joint;
    /**
     * The player's auction house operation not yet settled, holding what it paid; null for none. While there is one the
     * player's saves wait, so the database holds the state before it or after it (docs/auction-house.md §2).
     */
    public fastrsc.server.market.Escrow auction;
    /**
     * The prayer drain's count, in drain rate: it starts at 0 at login and after running out of prayer, and is kept
     * across everything else (Prayers.drain). Upstream keeps {@code prayerStatePoints} instead, 120ths of a level that
     * every level set starts again (Skills.java:118-121).
     */
    public int prayerDrain;
    /** The player's {@code StatRestorationEvent}, for the resync a level change asks for. */
    public fastrsc.server.player.PlayerStatRestore statRestore;

    /** Packets read while the player was in the world, for its next tick. */
    public final java.util.ArrayDeque<fastrsc.server.net.Frame> incoming = new java.util.ArrayDeque<>();
    /** {@code Player.walkToAction}: what to do on arrival, null for nothing. */
    public fastrsc.server.action.WalkToAction walkToAction;
    /** The walk-to action running now, which a trigger it hands over belongs to; null outside one. */
    public fastrsc.server.action.WalkToAction runningWalkToAction;
    /** {@code Player.lastExecutedWalkToAction}. */
    public fastrsc.server.action.WalkToAction lastExecutedWalkToAction;
    /** {@code Player.menuHandler}: the open option menu, null for none. */
    public MenuHandler menuHandler;
    /** {@code Player.option}: the menu option answered, -1 for none yet. */
    public int option = -1;
    /**
     * {@code UpdateFlags.actionBubble}: the item shown in a bubble over the player this tick, -1 for none; a
     * second replaces the first; reset at cleanup.
     */
    public int actionBubble = -1;
    /** {@code Player.canceledMenuHandler} (Player.java:151): a packet cancelled the open menu. */
    public boolean canceledMenuHandler;
    /**
     * {@code Player.multiEndedEarly}: another player took the NPC this one's open menu was with, after
     * twenty seconds; the dialogue that opened it reads and clears it.
     */
    public boolean multiEndedEarly;
    /** {@code Player.shop}: the shop being looked at, null for none. */
    public fastrsc.server.model.Shop shop;
    /** {@code Player.inBank}: the bank screen is open. */
    public boolean accessingBank;
    /** {@code Mob.interactingNpc} and {@code Mob.npcInteraction}. */
    public fastrsc.server.model.Npc interactingNpc;
    public fastrsc.server.model.Npc.Interaction npcInteraction;
    /** {@code Player.click}: 0 for a first command, 1 for a second. */
    public int click;
    /** {@code Player.batch}: the plugin batch running, set and cleared by content. */
    public fastrsc.server.player.Batch batch;

    /** Global chat's reading of this player's cache. */
    public fastrsc.server.player.GlobalChat.Reader globalReader;
    /** The trade screen's state ({@code Player.trade}). */
    public final Trade trade = new Trade(this);
    public final Duel duel = new Duel(this);
    /** {@code lastTileClicked}: the tile the player-blocking test last looked at, packed; -1 for none (Player.java:645-651). */
    public int lastTileClicked = -1;
    /** {@code sceneryMorph}: the scenery a player walks as, -1 for none (Player.java:147, :4393-4400). */
    public int sceneryMorph = -1;
    /** {@code WalkingQueue.playerWasWalking}: a step was taken from a path since the queue last ran dry. */
    public boolean wasWalking;
    /** {@code Player.requiresOfferUpdate}: send the trade offers at the end of this player's tick. */
    public boolean requiresOfferUpdate;
    /** What the client can do, chosen at login; a custom client that sent no limits until then. */
    public fastrsc.server.protocol.ClientProfile profile = fastrsc.server.protocol.ClientProfile.of(10010,
            fastrsc.server.protocol.ClientProfile.LoginLimits.NONE, false);
    /** The client's limitations from the login packet, which content reads; null when it sent none. */
    public fastrsc.server.login.LoginRequest.ClientLimits clientLimits;
    /** An authentic client's four ISAAC keys from its login block, which seed both ciphers at the join; null for a custom client. */
    public int[] isaacKeys;
    /**
     * {@code Player.sessionId} (Player.java:83): the session id a client of 93 to 177 logged in with, which its security
     * blocks carry (LoginPacketHandler.java:389); 0 for any other.
     */
    public int sessionId;
    /**
     * What the client's KNOWN_PLAYERS packet last said (KnownPlayersHandler.java:10-16, Player.java:157-159): the count,
     * and the server indices it listed; null until one came, as only a client of 61 to 204 sends it.
     */
    public int knownPlayersCount;
    public int[] knownPlayerPids;

    /** {@code isKnownPlayer} (Player.java:4096-4103). */
    public boolean knownPlayer(int index) {
        for (int i = 0; i < knownPlayersCount; i++) {
            if (knownPlayerPids[i] == index) {
                return true;
            }
        }
        return false;
    }

    /** {@code PlayerSettings.BLOCK_ALL_CACHES} (PlayerSettings.java:23-29). */
    private static final String[] BLOCK_ALL_CACHES = {
        "setting_block_all_chat", "setting_block_all_private", "setting_block_all_trade", "setting_block_all_duel",
        "setting_hide_all_status"
    };

    /**
     * {@code getPrivacySetting(i, isUsingCustomClient())} (PlayerSettings.java:70-84): a custom client's setting as stored;
     * an authentic client's 0 none, else 2 all when its block-all flag is set and 1 non-friends when not.
     */
    public int privacySetting(int i) {
        if (profile.customPrivacyOptions() || privacy[i] == 0) {
            return privacy[i];
        }
        return cache.get(BLOCK_ALL_CACHES[i]) instanceof Boolean b && b ? 2 : 1;
    }

    /** The walking queue: packed tiles still to step, oldest first. */
    public final java.util.ArrayDeque<int[]> walkQueue = new java.util.ArrayDeque<>();
    /**
     * {@code WalkingQueue.path != null}: a path is set, its steps maybe all taken. A set path that is
     * empty is reset at the next step, which runs a drop waiting on the walk; no path is not.
     */
    public boolean pathSet;
    /** {@code Mob.dropItemEvent} and {@code dropItemIndex}: a drop waiting for the walk to end; null for none. */
    public Item dropItemEvent;
    public int dropItemIndex = -1;

    /**
     * What the client has been told is around the player: its first session's, which content reads. Another session
     * that becomes the first brings its own ({@link #attached}).
     */
    public fastrsc.server.view.PlayerView view = new fastrsc.server.view.PlayerView();

    /** This tick's outbound frames of its first session, handed to the writer at the update phase. */
    public Outbox out = new Outbox();

    /**
     * The character's other sessions on this world beside its first (docs/hosted-engine.md §11), in the order they
     * attached: each sent every event as the first is, in its own protocol, and its own view. Empty for a player of one
     * session, as every player is where {@code sessions_per_character} is 1.
     * A deliberate deviation (design §2, D-attach).
     */
    public final java.util.ArrayList<Attached> attached = new java.util.ArrayList<>(0);

    /**
     * A session attached to the character beside its first: its connection's session, its outbox, and its view, none for
     * a hosted seat, which is sent none. D-attach.
     */
    public static final class Attached {
        public final fastrsc.server.login.Session session;
        public final Outbox out;
        public final fastrsc.server.view.PlayerView view;

        public Attached(fastrsc.server.login.Session session, Outbox out, fastrsc.server.view.PlayerView view) {
            this.session = session;
            this.out = out;
            this.view = view;
        }
    }

    /** The player's region list links ({@code Regions}), and how often it has been taken out of a region's list. */
    public int region = -1;
    public Player regionPrev;
    public Player regionNext;
    public int regionRemovals;
    /** The tile within its region this player is listed on ({@code Regions}), -1 for none, and its tile list's links. */
    public int countedTile = -1;
    public Player tilePrev;
    public Player tileNext;

    public Player(String username, long usernameHash, int skills, int prayerCount) {
        this.username = username;
        this.usernameHash = usernameHash;
        this.level = new int[skills];
        this.maxLevel = new int[skills];
        this.xp = new long[skills];
        this.expCaps = new long[skills];
        this.prayers = new boolean[prayerCount];
    }

    @Override
    public boolean isPlayer() {
        return true;
    }

    @Override
    public int index() {
        return index;
    }

    public String username() {
        return username;
    }

    /** While a staff command's task runs, the text it answers its staff member with ({@link fastrsc.server.staff.StaffAudit}); else null. */
    public StringBuilder staffAnswer;

    public void send(Outbound p) {
        // A stat of a skill the client's arrays lack is not sent, a deliberate deviation (design §2, U260).
        int skill = p instanceof Outbound.Stat s ? s.skill() : p instanceof Outbound.Experience e ? e.skill()
                : p instanceof Outbound.ExperienceChange c ? c.skill() : -1;
        if (skill >= 0 && !profile.hasSkill(skill)) {
            return;
        }
        if (staffAnswer != null) {
            fastrsc.server.staff.StaffAudit.answered(staffAnswer, p);
        }
        out.send(p);
        for (int i = 0, n = attached.size(); i < n; i++) {
            attached.get(i).out.send(p);
        }
    }

    /** {@link Outbox#sendLater} on every session's outbox: a frame whose payload is still being made. D-attach. */
    public void sendLater(int opcode, java.util.concurrent.CompletableFuture<byte[]> payload) {
        out.sendLater(opcode, payload);
        for (int i = 0, n = attached.size(); i < n; i++) {
            attached.get(i).out.sendLater(opcode, payload);
        }
    }

    /** 111, whether the player is on tutorial island with its skip option, as {@link Outbox#toldOnTutorial} keeps it. */
    public void sendOnTutorial(boolean on) {
        out.toldOnTutorial = on;
        for (int i = 0, n = attached.size(); i < n; i++) {
            attached.get(i).out.toldOnTutorial = on;
        }
        send(new Outbound.OnTutorial(on));
    }

    /** 115, whether the player stands on the black hole, as {@link Outbox#toldOnBlackHole} keeps it. */
    public void sendOnBlackHole(boolean on) {
        out.toldOnBlackHole = on;
        for (int i = 0, n = attached.size(); i < n; i++) {
            attached.get(i).out.toldOnBlackHole = on;
        }
        send(new Outbound.OnBlackHole(on));
    }

    /** {@link #send} of a message whose payload {@code kept} may hold already (Outbox#send(ServerMessage, Kept)). */
    public void send(Outbound.ServerMessage p, fastrsc.server.protocol.Outbox.Kept kept) {
        if (staffAnswer != null) {
            fastrsc.server.staff.StaffAudit.answered(staffAnswer, p);
        }
        out.send(p, kept);
        for (int i = 0, n = attached.size(); i < n; i++) {
            attached.get(i).out.send(p, kept);
        }
    }

    /**
     * Whether the player may log out: always with a menu open; never for a staff member who
     * denies logouts ({@code ::stayin}) and whose client was active in the last 30 s; else for a player not fighting, in
     * no duel. A menu open lets a player out only while it owns no script but the menu's: a dropped connection would
     * otherwise end another script mid-way (GameWorld.free), a deliberate deviation (design §2, D-menu-cancel-keeps-busy).
     */
    public boolean canLogout(fastrsc.server.model.GameWorld world) {
        if (menuHandler != null && world.ownedScripts.applyAsInt(this) <= 1) {
            return true;
        }
        if (denyAllLogoutRequests && world.gameTime() - lastClientActivity < world.scaledGameMs(30000)) {
            return false;
        }
        if (inCombat() || duel.active) {
            return false;
        }
        long now = world.gameTime();
        boolean cooled = (now - lastClientActivity > world.scaledGameMs(30000) || now - combatTimer > world.scaledGameMs(10000))
                && now - lastShot > world.scaledGameMs(10000)
                && now - lastExchangeTime > world.scaledGameMs(3000);
        return !busy && cooled;
    }

    /**
     * {@code Player.setClientVersion} (Player.java:3948-3950). The player is served as a client of the new version from
     * its next packet: its profile and its generator change with it, on the same u16 frames. A version of no family is
     * refused, and the player keeps its own: a deliberate deviation (design §2, U116).
     *
     * @return whether the version was set
     */
    public boolean setClientVersion(fastrsc.server.model.GameWorld world, int version) {
        fastrsc.server.protocol.ClientProfile.Family family = fastrsc.server.protocol.ClientProfile.Family.of(version);
        if (family == null) {
            return false;
        }
        if (fastrsc.server.protocol.Codecs.framing(family) != fastrsc.server.protocol.Codecs.framing(profile.family())) {
            throw new fastrsc.server.Unreachable("::setversion takes a version of 15 to 92 from a client of 15 to 92 (RegularPlayer.java:1277, :1292), all on"
                    + " one framing; not " + version + ", served as " + family + " on other frames");
        }
        clientVersion = version;
        profile = fastrsc.server.protocol.ClientProfile.of(version, fastrsc.server.protocol.ClientProfile.LoginLimits.NONE, profile.webSocket());
        out.plain(fastrsc.server.protocol.Codecs.framing(family), fastrsc.server.protocol.Codecs.generator(family, world));
        return true;
    }

    /** {@code Player.unregister}: one request at a time (Player.java:972-978). The login history's end stays as it is. */
    public void unregister(Force force) {
        unregister(force, null, null);
    }

    /**
     * {@link #unregister(Force)}, with the login history's end the request gives the session should the logout phase
     * take it ({@link #requestTaken}): {@code end} null keeps the end a request before it gave, as a fight's wait forcing
     * the logout does. Nothing the game reads.
     */
    public void unregister(Force force, fastrsc.server.persist.LoginHistory.End end, String detail) {
        if (unregistering || unregisterRequested) {
            return;
        }
        unregisterRequested = true;
        unregisterForce = force;
        requestEnd = end;
        requestDetail = detail;
    }

    /**
     * {@link #unregister(Force)} forced, with {@code end}: a request not yet taken (a closed connection's, which would
     * wait out a fight) is made forced and takes {@code end}. Nothing once the logout has begun.
     */
    public void unregisterForced(fastrsc.server.persist.LoginHistory.End end) {
        if (unregistering) {
            return;
        }
        unregisterRequested = true;
        unregisterForce = Force.FORCED;
        requestEnd = end;
        requestDetail = null;
    }

    /**
     * The logout phase took the request, to log out now or once a fight ends: its end is the session's, unless one taken
     * before it waits out a fight already, whose end stands (a connection lost in a fight is not then a time-out) but
     * against a kick, a ban or another world's claim, which end the session whatever came first.
     */
    public void requestTaken() {
        if (requestEnd != null && (logoutEnd == null || requestEnd == fastrsc.server.persist.LoginHistory.End.KICKED
                || requestEnd == fastrsc.server.persist.LoginHistory.End.BANNED
                || requestEnd == fastrsc.server.persist.LoginHistory.End.SESSION_LOST)) {
            logoutEnd = requestEnd;
            logoutDetail = requestDetail;
        }
        requestEnd = null;
        requestDetail = null;
    }

    /** The logout phase refused the request (a logout in a fight): the end it gave goes with it. */
    public void requestRefused() {
        requestEnd = null;
        requestDetail = null;
    }

    /**
     * A session attached to a player whose every session had closed, which stood waiting out its fight as a lost
     * connection does: the wait ended, its request with it, as though no connection had closed. A forced request (a kick,
     * a ban, another world's session) is not a closed connection's, and stands. A deliberate deviation (design §2, D-attach).
     */
    public void connectionRestored() {
        connectionClosed = false;
        if (unregisterRequested && unregisterForce != Force.FORCED) {
            unregisterRequested = false;
            requestEnd = null;
            requestDetail = null;
        }
        if (unregisterEvent != null) {
            unregisterEvent.stop();
            unregisterEvent = null;
        }
        if (logoutEnd == fastrsc.server.persist.LoginHistory.End.CONNECTION_LOST) {
            logoutEnd = null;
            logoutDetail = null;
        }
    }

    /** One {@code PlayerAppearance} object's impersonation: the NPC shown, null for none. */
    public static final class Impersonation {
        public NpcAppearance npc;
    }

    /** {@code PlayerAppearance.getHairColour} (PlayerAppearance.java:58-62): what an appearance block shows. */
    public int shownHairColour() {
        return impersonation.npc == null ? hairColour : impersonation.npc.shownHair();
    }

    /** {@code PlayerAppearance.getTopColour} (PlayerAppearance.java:116-120). */
    public int shownTopColour() {
        return impersonation.npc == null ? topColour : impersonation.npc.shownTop();
    }

    /** {@code PlayerAppearance.getTrouserColour} (PlayerAppearance.java:126-130). */
    public int shownTrouserColour() {
        return impersonation.npc == null ? trouserColour : impersonation.npc.shownTrousers();
    }

    /**
     * {@code PlayerAppearance.getSkinColour(limit)} (PlayerAppearance.java:77-81) with the viewer's client's
     * {@code maxSkinColor}, a deliberate deviation (design §2, U56).
     */
    public int shownSkinColour(int viewerLimit) {
        return impersonation.npc == null ? skinColour : impersonation.npc.shownSkin(viewerLimit);
    }

    /**
     * {@link #shownSkinColour(int)} with {@code viewer}'s limit, and the player's own colour past it the nearest within it,
     * as an NPC's is: a deliberate deviation (design §2, U260).
     */
    public int shownSkinColour(fastrsc.server.protocol.ClientProfile viewer) {
        if (impersonation.npc != null) {
            return impersonation.npc.shownSkin(viewer.maxSkinColor());
        }
        return skinColour <= viewer.maxSkinColor() || !viewer.knownLimits() ? skinColour
                : NpcAppearance.nearestSkin(skinColour, viewer.maxSkinColor());
    }

    /** {@code Player.isRanging} (Player.java:2138-2140). */
    public boolean ranging() {
        return rangeEvent != null || throwingEvent != null;
    }

    /** {@code Player.resetRange} (Player.java:2679-2688): the shooting stops; the event leaves the store at the cleanup. */
    @Override
    public void resetRange() {
        if (rangeEvent != null) {
            rangeEvent.stop();
            rangeEvent = null;
        }
        if (throwingEvent != null) {
            throwingEvent.stop();
            throwingEvent = null;
        }
    }

    /** {@code Player.isAntidoteProtected} (reference Player.java:2072-2074): game ms, unscaled. */
    public boolean antidoteProtected(fastrsc.server.model.GameWorld world) {
        return world.gameTime() - lastAntidote < poisonProtectionTime;
    }

    /** {@code Player.isSkulled}. */
    public boolean skulled() {
        return skullEvent != null;
    }

    /** {@code Player.canBeReattacked} (Player.java:4552-4554): a retreat's immunity, in ticks. */
    public boolean canBeReattacked(fastrsc.server.model.GameWorld world) {
        return ranAwayTimer + world.config.game().pvpReattackTimer() <= world.tick();
    }

    /** {@code Player.isAdmin}: owner or admin (Player.java:2009-2011, Group.java:8-16). */
    public boolean isAdmin() {
        return groupId == 0 || groupId == 1;
    }

    /** {@code Player.isMod}: a moderator or above (Player.java:2017-2019, Group.java:8-16). */
    public boolean isMod() {
        return isMod(groupId);
    }

    /** {@link #isMod()} of a player of {@code groupId}. */
    public static boolean isMod(int groupId) {
        return groupId >= 0 && groupId <= 3;
    }

    /** {@code Player.hasElevatedPriveledges}: owner, admin, super moderator or moderator (Player.java:2022-2031). */
    public boolean hasElevatedPrivileges() {
        return groupId >= 0 && groupId <= 3;
    }

    /** {@code Player.isPlayerMod}: a player moderator, or a moderator or above (Player.java:2021-2023). */
    public boolean isPlayerMod() {
        return groupId == 8 || isMod();
    }

    public int totalLevel() {
        int t = 0;
        for (int m : maxLevel) {
            t += m;
        }
        return t;
    }

    /** {@code getQuestStages().put}. */
    public void setQuestStage(int id, int stage) {
        questWrites++;
        if (quests.put(id, stage) == null) {
            questOrder.putNew(id);
        }
    }

    /** How many stages {@link #setQuestStage} has set; never negative. */
    public long questWrites() {
        return questWrites;
    }

    /** {@code getKillCache().put}: a first put takes its place in {@link #killsPut}. */
    public void putKills(int npcId, int count) {
        if (kills.put(npcId, count) == null) {
            killsPut.add(npcId);
        }
    }

    /** {@code questStages.keySet()} in its ConcurrentHashMap's order. */
    public List<Integer> questIterationOrder() {
        return questOrder.order();
    }

    /**
     * {@code trackedDamageFromMob} (Player.java:385, :4523-4551): each hit landed on this player, and what the
     * defense cape blocked of it, by the mob that dealt it: a player under its username hash (its UUID),
     * an NPC as itself, respawns and all.
     */
    private final Map<Object, int[]> trackedDamage = new java.util.HashMap<>();

    private static Object trackKey(fastrsc.server.model.Mob m) {
        return m instanceof Player p ? (Object) p.usernameHash : m;
    }

    public void trackDamage(fastrsc.server.model.Mob source, int damage, int blocked) {
        int[] t = trackedDamage.computeIfAbsent(trackKey(source), k -> new int[2]);
        t[0] += damage;
        t[1] += blocked;
    }

    /** {@code getTrackedDamage}: -1 for a mob that has dealt none. */
    public int trackedDamageFrom(fastrsc.server.model.Mob source) {
        int[] t = trackedDamage.get(trackKey(source));
        return t == null ? -1 : t[0];
    }

    /** {@code getTrackedBlockedDamage}: -1 for a mob that has dealt none. */
    public int trackedBlockedDamage(fastrsc.server.model.Mob source) {
        int[] t = trackedDamage.get(trackKey(source));
        return t == null ? -1 : t[1];
    }

    public void resetTrackedDamage(fastrsc.server.model.Mob source) {
        trackedDamage.remove(trackKey(source));
    }

    public int cacheInt(String key, int otherwise) {
        return cache.get(key) instanceof Integer i ? i : otherwise;
    }

    public boolean cacheBool(String key, boolean otherwise) {
        return cache.get(key) instanceof Boolean b ? b : otherwise;
    }

    /** {@code Point.inBounds}: inclusive on every side. */
    public boolean inBounds(int x1, int y1, int x2, int y2) {
        return x >= x1 && x <= x2 && y >= y1 && y <= y2;
    }

    /** {@code PlayerAppearance.getSprites} ({@link fastrsc.server.player.Look#base}). */
    public void resetWornItems() {
        fastrsc.server.player.Look.base(wornItems, headSprite, bodySprite);
        appearanceChanged = true;
    }
}
