package fastrsc.server.login;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.PidOrder;
import fastrsc.server.model.player.Player;
import fastrsc.server.model.player.Item;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.LoginHistory;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Purpose;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * The login executor (LoginExecutor.java): its passes take the saves, then the logins and registrations, each batch
 * in a seeded order; a successful login is loaded and its join held for the tick that starts next. The game thread
 * runs every pass and every decision; the store, bcrypt and RSA work go through a {@link fastrsc.server.Handoff}. In
 * lockstep and test mode the pass waits for each, so loads and saves land at the tick boundary (reference
 * LoginExecutor.runBetweenTicks). Live, a pass runs every 50 ms and at each tick's start, as upstream's login thread
 * runs every 50 ms (LoginExecutor.java:84); its requests go one at a time, each once the one before it is answered,
 * as that one thread takes them, and the store and the hashing run off the game thread meanwhile; only a login's
 * account read and password check are asked as it enters the lane, ahead of its turn ({@link #prefetch()}). A pass
 * takes new requests only once those of the passes before it are done, as that thread's passes run one after another.
 */
public final class Logins implements BankPins, Security, fastrsc.server.market.Market.Rows {

    /** The combat's poison, for a login carrying the {@code poisoned} key; set by the server once combat exists. */
    public fastrsc.server.combat.Poison poison;
    /** The world's {@code RSCPacketFilter}: the logins' rate, guesses, bans and players per IP. */
    public fastrsc.server.net.PacketFilter filter;
    /** Which addresses may log in and register ({@link fastrsc.server.net.ClientAddresses#standing}); any unless set. */
    public fastrsc.server.net.ClientAddresses addresses = fastrsc.server.net.ClientAddresses.NONE;
    /**
     * {@code password_logins}: whether a login may open an account by its game password. Off, a login opens one only on a
     * bot channel (D-bot-transport), and anything else is answered as a wrong password,
     * a deliberate deviation (design §2, D-password-logins). On unless set, as upstream.
     */
    public boolean passwordLogins = true;
    /**
     * {@code token_joins_per_tick}: the logins a token alone opens (a bot channel's, a hosted seat's: no bcrypt runs for
     * them) a tick admits, in a count of their own beside {@code max_logins_per_server_per_tick}, which then holds the
     * password logins alone (docs/bot-transport.md §5.1), a deliberate deviation (design §2, D-bot-logins). It counts what
     * their joins cost the game thread, in hosted seats' joins ({@link #tokenJoinCost}).
     */
    public int tokenJoinsPerTick = fastrsc.server.Settings.TOKEN_JOINS_PER_TICK;
    /**
     * {@code account_recovery}: whether accounts keep recovery questions and contact details and a forgotten password is
     * recovered by them, as upstream. Off, none is kept and no password is recovered, each request answered as for an
     * account that never set them, a deliberate deviation (design §2, D-security-details-unkept), and every forgotten
     * password and recovery attempt as for one without questions, a deliberate deviation (design §2, D-no-recovery).
     * On unless set, as upstream.
     */
    public boolean accountRecovery = true;

    /** {@code LoginResponse} codes (LoginResponse.java). */
    static final int INVALID_CREDENTIALS = 3;
    static final int ACCOUNT_LOGGEDIN = 4;
    static final int CLIENT_UPDATED = 5;
    static final int IP_IN_USE = 6;
    static final int SERVER_REJECT = 8;
    static final int USERNAME_ALREADY_IN_USE = 10;
    static final int LOGIN_ATTEMPTS_EXCEEDED = 7;
    static final int ACCOUNT_TEMP_DISABLED = 11;
    static final int ACCOUNT_PERM_DISABLED = 12;
    static final int WORLD_IS_FULL = 14;
    static final int NEED_MEMBERS_ACCOUNT = 15;
    static final int LOGINSERVER_OFFLINE = 16;
    static final int WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS = 24;
    static final int RECONNECT_SUCCESSFUL = 1;
    static final int USER = 10;
    /** {@code RegisterLoginResponse.UNSUCCESSFUL}, also what a login of 93 to 204 is sent for a code it does not know. */
    static final int REGISTER_UNSUCCESSFUL = 100;
    /** {@code RegisterLoginResponse.USERNAME_TAKEN_DISALLOWED}. */
    static final int USERNAME_TAKEN_DISALLOWED = 13;
    /** {@code RegisterLoginResponse.REGISTER_SUCCESSFUL}, which no login is answered. */
    static final int REGISTER_SUCCESSFUL = 2;
    /** {@code OpcodeIn.LOGIN}, {@code REGISTER_ACCOUNT} and {@code RELOGIN}'s opcodes (ReverseOpcodeLookup.java:13-19). */
    static final int LOGIN = 0;
    static final int REGISTER_ACCOUNT = 2;
    static final int RELOGIN = 19;
    /** {@code OpcodeIn.FORGOT_PASSWORD} and {@code RECOVERY_ATTEMPT} before a login (ReverseOpcodeLookup.java:16-17). */
    static final int FORGOT_PASSWORD = 4;
    static final int RECOVERY_ATTEMPT = 8;
    /** By group id (LoginResponse.java:53). */
    static final int[] LOGIN_SUCCESSFUL = {87, 86, 83, 82, 89, 89, 88, 88, 85, 84, 64, 89};
    /** {@code PreferredLanguage}'s locale names (PreferredLanguage.java:6-15). */
    private static final java.util.Set<String> LOCALES = java.util.Set.of("None", "en_UK_male", "en_UK_female",
            "en_UK_female_no_misgender", "en_UK_gender_neutral", "en_UK_male_proper", "en_UK_female_proper",
            "en_UK_female_no_misgender_proper", "en_UK_gender_neutral_proper");
    private static final int OWNER = 0;
    private static final int ADMIN = 1;

    /**
     * A login that succeeded: the player to bring into the world, and the connection it came on; for the login history,
     * the connection's and the client's facts (null while no history is kept) and whether it was a reconnect.
     */
    public record Join(Session session, Player player, CharacterRow row, LoginHistory.Client client, boolean reconnect) {}

    private final GameWorld world;
    private final ServerConfig config;
    private final CharacterStore store;
    private final SkillTable skills;
    private final int prayerCount;
    private final boolean autoCreate;
    private final int autoGroup;
    private final int autoX;
    private final int autoY;
    private final List<ExecutorRequest> queued = new ArrayList<>();
    /** The logins and registrations past a pass's cap, oldest first, which the next passes take first. */
    private final java.util.ArrayDeque<ExecutorRequest> waiting = new java.util.ArrayDeque<>();
    /**
     * The players logged in from a host, as {@code max_players_per_ip} counts them (LoginRequest.java:248-252): the
     * world's own, or across its realm's worlds when its host counts them so.
     */
    public java.util.function.ToIntFunction<String> playersOnIp = ip -> filter.playersCount(ip);
    private final List<Join> held = new ArrayList<>();
    private final OnlineCheck online;
    /** Every account this world holds, from its login's answer to its release (docs/item-integrity.md §15.4). */
    private final Fence fence = new Fence();
    private final List<Save> saves = new ArrayList<>();
    private int groupCount;
    private final fastrsc.server.Handoff handoff;
    /** The generic requests asked for since the last pass (LoginExecutor.java:51-52). */
    private final List<GenericRequest> generic = new ArrayList<>();
    /** The pass's generic requests and the logins admitted under the cap, waiting for the one in flight, which {@link #inFlight} marks. */
    private final java.util.ArrayDeque<Laned> lane = new java.util.ArrayDeque<>();
    private boolean inFlight;
    private boolean draining;
    /** Each store call's sequence number; by username hash, the last save's. */
    private long storeCalls;
    private final Map<Long, Long> lastSave = new java.util.HashMap<>();
    /**
     * By username hash, the last store call that wrote the account, or was answered after writing it: a read asked
     * before it may not see what it wrote.
     */
    private final Map<Long, Long> touched = new java.util.HashMap<>();
    /** The lane's logins whose account read and password check were asked as they entered the lane, by request. */
    private final Map<LoginRequest, Prefetch> prefetched = new java.util.IdentityHashMap<>();
    /** Whether a login's read is asked as it enters the lane: live, where the game thread does not wait for it. */
    boolean prefetch;
    private java.util.function.Consumer<Player> departure = p -> {};
    private java.util.function.BiConsumer<Player, Boolean> sessionLost = (p, logout) -> {};
    /** Where a failure off the game thread is told; set by the server. */
    public java.util.function.Consumer<String> log = line -> {};

    /**
     * Asks the world to log out {@code p}, a session the map started, for a direct login of its character, which takes it
     * over (docs/2026-11-24-world-map.md §7.8): its controls told so, then logged out as its own logout would.
     * A deliberate deviation (design §2, D-map-control).
     */
    public java.util.function.Consumer<Player> yieldToLogin = p -> {};

    /** Asks world {@code world} to do as {@link #yieldToLogin} for its player of the name, over the bus. */
    public java.util.function.ObjIntConsumer<String> yieldElsewhere = (name, world) -> {};
    /**
     * The deployment's socials: where its bus keeps the changes to them, a login keeps those it reads from before its claim
     * until its join (D-socials-every-realm).
     */
    public fastrsc.server.social.Backbone socials;

    /** How long a direct login waits for a map control's player to leave before it is answered as already logged in. */
    public static final long YIELD_MS = 10_000;

    private static final long YIELD_NANOS = java.util.concurrent.TimeUnit.MILLISECONDS.toNanos(YIELD_MS);

    /**
     * A direct login waiting for a map control's player of its character to leave, here ({@code world} 0) or on another
     * world: tried again each pass until the character is free, then answered as it would have been.
     */
    private static final class Yield {
        final LoginRequest r;
        final long since;
        long hash;
        int world;
        boolean asked;
        boolean late;

        Yield(LoginRequest r, long since) {
            this.r = r;
            this.since = since;
        }
    }

    private final List<Yield> yielding = new ArrayList<>();

    /** The yielding logins in the lane again, by request. */
    private final java.util.Map<LoginRequest, Yield> retrying = new java.util.IdentityHashMap<>();
    /** A privacy setting's cache key per setting (PlayerSettings.java:23-26). */
    private static final String[] BLOCK_ALL_CACHES = {
        "setting_block_all_chat", "setting_block_all_private", "setting_block_all_trade", "setting_block_all_duel"
    };
    /** Block private loaded at a login, which tells the player's friends; set by the server once its socials exist. */
    public java.util.function.ObjIntConsumer<Player> privateBlockLoaded = (p, index) -> {};
    /** An account made or saved, which the socials' account index follows; set by the server. */
    public java.util.function.Consumer<fastrsc.server.social.Backbone.Account> accountWritten = a -> {};
    /** A character registered or made at its first login here, with the IP it was made from: the staff index follows. */
    public java.util.function.BiConsumer<CharacterRow, String> characterMade = (row, ip) -> {};
    /** A save of the player committed: the staff index follows. */
    public java.util.function.Consumer<Player> characterSaved = p -> {};
    /** The deployment's account by name ({@code Backbone.account}), null for none, set by the server. */
    public java.util.function.Function<String, fastrsc.server.social.Backbone.Account> account = name -> null;
    private long arrivals;
    private int processedThisTick;
    /** What the token logins admitted this tick cost, in seats' joins ({@link #tokenJoinsPerTick}). */
    private int tokenJoinsThisTick;

    /** Who is in the world already, by username hash. */
    public interface OnlineCheck {
        boolean online(long usernameHash);

        int count();

        /** {@code World.getPlayer(index)}: a player at that server index; an index past the list throws, as the list's array does. */
        boolean atIndex(int index);
    }

    /**
     * @param autoCreate the reference's {@code auto_create_accounts} (reference ServerConfiguration.java:283-289),
     *     a test capability: an unknown username gets an account in {@code autoGroup} at ({@code autoX}, {@code autoY})
     */
    public Logins(GameWorld world, CharacterStore store, fastrsc.server.Handoff handoff, SkillTable skills, boolean autoCreate,
            int autoGroup, int autoX, int autoY, OnlineCheck online) {
        this.world = world;
        this.handoff = handoff;
        this.config = world.config;
        this.store = store;
        this.skills = skills;
        this.prayerCount = world.image.definitions().prayers().size();
        this.autoCreate = autoCreate;
        this.autoGroup = autoGroup;
        this.autoX = autoX;
        this.autoY = autoY;
        this.online = online;
        this.prefetch = !handoff.waits();
    }

    /**
     * The world's departure ({@code GameServer.depart}): the player out of every structure of the world, at its logout's
     * pass once its final row is taken, whatever then becomes of the save.
     */
    public void onDeparture(java.util.function.Consumer<Player> c) {
        this.departure = c;
    }

    /** The account fence. */
    public Fence fence() {
        return fence;
    }

    /**
     * Where a player goes whose save the store refused with {@link fastrsc.server.persist.SessionLost}: another world
     * holds its session. The flag says whether it was the logout's save.
     */
    public void onSessionLost(java.util.function.BiConsumer<Player, Boolean> c) {
        this.sessionLost = c;
    }

    /**
     * The pre-login pass handed over a login or registration packet (LoginPacketHandler.java:103, :578). A login's
     * password block is decrypted off the game thread live, as upstream decodes it on the IO thread
     * (LoginPacketHandler.java:196-233); the request joins the executor's queue once it is read.
     */
    public void submit(Session s, RsaKeys keys) {
        fastrsc.server.net.Frame f = s.loginFrame;
        long arrival = ++arrivals;
        s.loginFrame = null;
        boolean custom = s.connection.client() == fastrsc.server.net.FrameDecoder.Client.CUSTOM;
        // A packet whose RSA block would be decrypted past the host's read rate is not read: the connection closes
        // unanswered, a deliberate deviation (design §2, D-login-read-rate). A bot channel's login is the transport's own
        // frame, a token and no RSA block, its opens bounded by the transport's token buckets instead. An authentic
        // recovery attempt's blocks are decrypted only with account_recovery on.
        boolean decrypts = !s.connection.botChannel()
                && (f.opcode() == LOGIN || !custom && (f.opcode() == RELOGIN || f.opcode() == REGISTER_ACCOUNT
                        || f.opcode() == RECOVERY_ATTEMPT && accountRecovery));
        if (decrypts && !filter.loginReadAllowed(s.connection.hostAddress())) {
            log.accept("login reads from " + s.connection.hostAddress() + " past login_reads_per_second: closing the connection");
            s.connection.close();
            return;
        }
        if (s.connection.botChannel()) {
            submitBot(s, f, arrival);
            return;
        }
        // A connection the decoder has not marked custom takes the authentic paths (LoginPacketHandler.java:84-92).
        if (!custom) {
            submitAuthentic(s, f, keys, arrival);
            return;
        }
        if (f.opcode() == REGISTER_ACCOUNT) {
            // A custom client's registration goes to the executor only while the IP's login rate allows; else it is dropped
            // unanswered (LoginPacketHandler.java:739-742).
            if (filter.shouldAllowLogin(s.connection.hostAddress(), true)) {
                queued.add(RegisterRequest.parse(s, f.payload(), arrival));
            }
            return;
        }
        if (f.opcode() == FORGOT_PASSWORD) {
            forgotPassword(s, f.payload());
            return;
        }
        if (f.opcode() == RECOVERY_ATTEMPT) {
            // An inauthentic client's attempt: the account, both passwords, the client's uid, then five answers, each
            // normalized to 50 (LoginPacketHandler.java:953-966). It goes to the executor with no test first.
            byte[] b = f.payload();
            int[] at = {0};
            String user = sanitize(line(b, at).trim());
            String oldPass = line(b, at).trim();
            String newPass = line(b, at).trim();
            if (b.length - at[0] < 8) {
                // The uid's readLong throws past the end, and the channel's exception handler closes the connection
                // unanswered (LoginPacketHandler.java:958, RSCConnectionHandler.java:154-173).
                s.connection.close();
                return;
            }
            at[0] += 8;
            String[] answers = new String[5];
            for (int j = 0; j < 5; j++) {
                answers[j] = fastrsc.server.protocol.custom.Parser.normalize(line(b, at).trim(), 50);
            }
            generic.add(new GenericRequest.RecoveryAttempt(s, user, oldPass, newPass, answers, arrival));
            return;
        }
        if (f.opcode() != LOGIN) {
            // RELOGIN returns at once for a custom client, and an opcode ReverseOpcodeLookup does not name is no request
            // at all (LoginPacketHandler.java:79-81, :467-470).
            return;
        }
        handoff.then(handoff.compute(() -> LoginRequest.parse(s, f.payload(), keys, arrival)), (r, e) -> {
            if (e != null) {
                log.accept("could not read a login: " + cause(e));
            } else if (r == null) {
                // A read that threw: the channel's exception handler closes the connection, nothing sent
                // (RSCConnectionHandler.java:154-173).
                log.accept("could not read the login from " + s.connection.hostAddress() + ": closing the connection");
                s.connection.close();
            } else if (r.profile() == null || !r.profile().customClient()) {
                // Any other version on the custom login's framing has no protocol a client speaks: refused as a client
                // to update, a deliberate deviation (design §2, U63).
                log.accept("a custom client's login of version " + r.clientVersion() + " has no protocol: refused");
                s.connection.write(new byte[] {(byte) CLIENT_UPDATED});
                s.connection.close();
                refused(r, CLIENT_UPDATED, null);
            } else {
                queued.add(r);
            }
        });
    }

    /**
     * A bot channel's login: the transport's own frame, the custom login's plain layout whatever the family, its version
     * the channel's and its password the link's session token (docs/bot-transport.md §12.3). A version of no family is
     * refused as a client to update. Any other frame closes the channel, so a link registers no account, asks for no
     * forgotten password's questions and recovers no password, whatever {@code want_packet_register} and {@code
     * account_recovery} say: it logs in by its token alone. A deliberate deviation (design §2, D-bot-transport).
     */
    private void submitBot(Session s, fastrsc.server.net.Frame f, long arrival) {
        LoginRequest r = f.opcode() == LOGIN ? LoginRequest.parse(s, f.payload(), null, arrival) : null;
        if (r == null) {
            s.connection.close();
        } else if (r.profile() == null) {
            s.connection.write(new byte[] {(byte) CLIENT_UPDATED});
            s.connection.close();
            refused(r, CLIENT_UPDATED, null);
        } else {
            queued.add(r);
        }
    }

    /**
     * An authentic client's login (LoginPacketHandler.java:103-466), read off the game thread as the custom login's
     * password block is: past 204 the RSA and XTEA blocks, from 178 to 204 the one RSA block, from 93 to 177 the three
     * blocks held to the session id, below 93 the plain text. What the handler reads past the end of a block throws, and
     * the connection's exception handler closes it (RSCConnectionHandler.java:202-221). Below 178 the handler writes its
     * {@code 00} (93 to 177) or {@code 00 00} (below 93) once the packet is read, before the request is queued
     * (LoginPacketHandler.java:361, :429); a block of 93 to 177 that failed is answered 100 and closed there (:398-401).
     * Its registration is read the same way ({@link #authenticRegistration}), and its recovery attempt
     * ({@link #authenticRecoveryAttempt}).
     */
    private void submitAuthentic(Session s, fastrsc.server.net.Frame f, RsaKeys keys, long arrival) {
        if (f.opcode() != LOGIN && f.opcode() != RELOGIN) {
            if (f.opcode() == FORGOT_PASSWORD) {
                authenticForgotPassword(s, f.payload());
            } else if (f.opcode() == RECOVERY_ATTEMPT) {
                authenticRecoveryAttempt(s, f.payload(), keys, arrival);
            } else if (f.opcode() == REGISTER_ACCOUNT) {
                authenticRegistration(s, f, keys, arrival);
            }
            return;
        }
        boolean relogin = f.opcode() == RELOGIN;
        // The connection's session id as the handler reads it, the timer's draw or none yet (LoginPacketHandler.java:328).
        int sessionId = s.sessionId;
        handoff.then(handoff.compute(() -> authenticLogin(s, f, keys, relogin, arrival, sessionId)), (a, e) -> {
            if (e != null) {
                log.accept("Exception caught in RSCConnectionHandler Network I/O: " + cause(e));
                s.connection.close();
            } else if (a == null) {
                // A layout no branch takes: below 93 and under 30 bytes, which upstream leaves unanswered (:403).
                log.accept("an authentic client's login of " + f.length() + " bytes matches no layout");
            } else {
                if (a.before().length > 0) {
                    s.connection.write(a.before());
                }
                if (a.refused()) {
                    // A block that could not be read is refused before any version is looked at
                    // (LoginPacketHandler.java:398-401), a version of no family's as any other.
                    s.connection.write(new byte[] {(byte) REGISTER_UNSUCCESSFUL});
                    s.connection.close();
                } else if (a.request().profile() == null || a.request().profile().customClient()) {
                    // Any other version on the authentic framing has no protocol a client speaks: refused as a client to
                    // update, after what the handler wrote before its answer, a deliberate deviation (design §2, U63).
                    log.accept("an authentic client's login of version " + a.request().clientVersion()
                            + " has no protocol: refused");
                    s.connection.write(new byte[] {(byte) CLIENT_UPDATED});
                    s.connection.close();
                    refused(a.request(), CLIENT_UPDATED, null);
                } else {
                    queued.add(a.request());
                }
            }
        });
    }

    /**
     * An authentic client's registration (LoginPacketHandler.java:578-728), read off the game thread as its login is. Once
     * the packet is read the handler writes its layout's first bytes; the request joins the executor's queue while the
     * IP's login rate allows and no password block failed. One not queued is answered UNSUCCESSFUL and closed in the RSA
     * layouts (:668-671, :722-725) and left as it is in the packets of 80 and 32 bytes (:600-603, :614-617). A read that
     * throws closes the connection unanswered (RSCConnectionHandler.java:202-221). A version from 178 to 203 is refused
     * as an RSA layout not queued is, {@code 00}, UNSUCCESSFUL and the close, under either setting of
     * {@code want_packet_register}, a deliberate deviation (design §2, U65).
     */
    private void authenticRegistration(Session s, fastrsc.server.net.Frame f, RsaKeys keys, long arrival) {
        String ip = s.connection.hostAddress();
        log.accept("Registration attempt from: " + ip);
        int sessionId = s.sessionId;
        handoff.then(handoff.compute(() -> AuthenticRegisterRequest.parse(s, f.payload(), f.length(), keys::decrypt, sessionId,
                arrival)), (read, e) -> {
                    if (e != null) {
                        log.accept("Exception caught in RSCConnectionHandler Network I/O: " + cause(e));
                        s.connection.close();
                    } else if (read == null) {
                        s.connection.write(new byte[] {0});
                        registerAnswer(s, REGISTER_UNSUCCESSFUL, true);
                    } else {
                        s.connection.write(read.before());
                        if (filter.shouldAllowLogin(ip, true) && !read.errored()) {
                            queued.add(read.request());
                        } else if (read.blocks()) {
                            registerAnswer(s, REGISTER_UNSUCCESSFUL, true);
                        }
                    }
                });
    }

    /**
     * An authentic login as its layout reads it: the request, what the handler writes before the request runs, and
     * whether it refused the packet there.
     */
    private record Authentic(LoginRequest request, byte[] before, boolean refused) {}

    /** The login a packet of an authentic layout carries, by its version (LoginPacketHandler.java:145, :234, :316, :403). */
    private static Authentic authenticLogin(Session s, fastrsc.server.net.Frame f, RsaKeys keys, boolean relogin, long arrival,
            int sessionId) {
        var modern = fastrsc.server.protocol.rev235.LoginBlock.parse(f.payload(), f.length(), keys::decrypt);
        if (modern != null) {
            return new Authentic(LoginRequest.of235(s, relogin, modern, arrival), new byte[0], false);
        }
        var legacy = fastrsc.server.protocol.rev203.LoginBlock.parse(f.payload(), f.length(), keys::decrypt);
        if (legacy != null) {
            return new Authentic(LoginRequest.ofLegacy(s, relogin, legacy, arrival), new byte[0], false);
        }
        var blocks = fastrsc.server.protocol.rev177.LoginBlock.parse(f.payload(), f.length(), keys::decrypt, sessionId);
        if (blocks != null) {
            return new Authentic(LoginRequest.of177(s, relogin, blocks, arrival), new byte[] {0}, blocks.errored());
        }
        var retro = fastrsc.server.protocol.rev69.LoginBlock.parse(f.payload(), f.length());
        if (retro != null) {
            return new Authentic(LoginRequest.ofRetro(s, relogin, retro.version(), retro.username(), retro.password(), arrival),
                    new byte[] {0, 0}, false);
        }
        return null;
    }

    /**
     * A pass (LoginExecutor.run, LoginExecutor.java:57-74): the saves, then the logins and registrations, each batch
     * sorted by username then arrival and shuffled on {@code login-order} (no draw for fewer than two). A request past
     * {@code max_logins_per_server_per_tick} in the tick waits for the next pass, ahead of that pass's own, as the conf's
     * comment on the key says (preservation.conf:30), a deliberate deviation (design §2, U28); one whose connection has
     * closed meanwhile is dropped. At most the requests the cap admits in 30 s wait, the clients' socket timeout
     * (Client_Base PacketHandler.java:150, mudclient177-deob GameShell.java:1008): a request past them could not be
     * reached in time, and is dropped.
     */
    public void runBetweenTicks() {
        commitsDurable();
        retryUnreached();
        // Saves first, then logins (reference LoginExecutor.java:111-128), each batch shuffled. A save writes what the
        // player is as the pass takes it.
        retryFailed();
        settleLinked();
        long pass = world.savePass++;
        if (!saves.isEmpty() || !settling.isEmpty()) {
            List<Save> batch = new ArrayList<>(saves);
            saves.clear();
            batch.sort(Comparator.comparing((Save sv) -> sv.player().username).thenComparingLong(Save::arrival));
            shuffle(batch);
            // The saves a hand-over asked for come after the shuffle and take no part in it, so the draws of
            // login-order are upstream's whatever was handed over.
            settling.sort(Comparator.comparing((Save sv) -> sv.player().username));
            batch.addAll(settling);
            settling.clear();
            // The players whose logout this pass takes, in the batch's order. Each leaves the world at this pass, as the
            // reference removes each at its save in the pass (LoginExecutor.java:111-128 at the reference,
            // PlayerSaveRequest.java:43-46, :60-68), its final row taken as it leaves, whatever then becomes of the save:
            // nothing of it runs, is seen or changes after the row (docs/item-integrity.md §15),
            // a deliberate deviation (design §2, D-logout-leaves-at-its-pass).
            List<Player> leave = new ArrayList<>();
            java.util.Set<Player> finalIn = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
            for (Save sv : batch) {
                if (sv.logout() && finalIn.add(sv.player()) && sv.player().membership.inWorld()) {
                    leave.add(sv.player());
                }
            }
            // A pass holds at most a player's save and its logout save (PlayerSaveRequest.java:85-98), and both write the
            // player as the pass takes it: the logout's alone is written. A departing player's other saves are its final's.
            batch.removeIf(sv -> !sv.logout() && (finalIn.contains(sv.player()) || sv.player().departing));
            holdUnready(batch);
            List<CharacterRow> built = buildRows(batch);
            // Saves asked for together (a trade's, a duel's) commit in one
            // transaction, a deliberate deviation (design §2, D-joint-saves).
            // Every joint of the pass goes as one group: one transaction, each lane asked of once; past
            // MOST_CHARACTERS_A_GROUP characters the pass splits by joint (docs/item-integrity.md §14.3). Each save names
            // its joint within the group, so an outage leaves each joint's members to be written together, not the pass's.
            List<Joint> order = new ArrayList<>();
            java.util.Set<Joint> seen = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
            for (Save sv : batch) {
                Joint j = sv.player().joint;
                if (j != null && seen.add(j)) {
                    order.add(j);
                }
            }
            List<Integer> sizes = new ArrayList<>(order.size());
            for (Joint j : order) {
                sizes.add(j.members.size());
            }
            List<Integer> parts = split(sizes, MOST_CHARACTERS_A_GROUP);
            int firstGroup = groupCount + 1;
            java.util.Map<Joint, Integer> groups = new java.util.IdentityHashMap<>();
            java.util.Map<Joint, Long> jointIds = new java.util.IdentityHashMap<>();
            for (int k = 0; k < order.size(); k++) {
                groups.put(order.get(k), firstGroup + parts.get(k));
                jointIds.put(order.get(k), k + 1L);
                groupCount = Math.max(groupCount, firstGroup + parts.get(k));
            }
            java.util.Map<Joint, Cluster> clusters = new java.util.IdentityHashMap<>();
            List<CharacterStore.ToSave> rows = new ArrayList<>(batch.size());
            List<Joint> joints = new ArrayList<>(batch.size());
            for (int i = 0; i < batch.size(); i++) {
                Save sv = batch.get(i);
                Player p = sv.player();
                boolean release = sv.logout();
                Joint j = p.joint;
                int group = j == null ? 0 : groups.get(j);
                List<fastrsc.server.persist.StaffEditDone> edits = staffEdits(p);
                // A save carrying staff edits is never a lazy one: the edits' marks ride its commit (docs/staff-edits.md §4).
                boolean periodic = sv.periodic() && !release && !p.durableSave && edits.isEmpty();
                List<fastrsc.server.persist.Handover> rides = rides(p);
                CharacterRow row = built.get(i);
                // A hosted bot's memory as its seat holds it, in the same transaction, with a periodic or final save; a
                // durable one tells the seat and writes none (docs/hosted-engine.md §10):
                // a deliberate deviation (design §2, D-hosted-engine).
                fastrsc.server.persist.HostedMemory.Saved hosted = p.hostedMemory == null ? null : p.hostedMemory.take(release
                        ? fastrsc.server.persist.HostedMemory.FINAL : periodic ? fastrsc.server.persist.HostedMemory.PERIODIC
                        : fastrsc.server.persist.HostedMemory.DURABLE);
                rows.add(new CharacterStore.ToSave(row, release, periodic, group, rides, j == null ? 0 : jointIds.get(j), edits, hosted));
                if (release) {
                    historyClosed(p, row);
                    fence.asked(p, true);
                }
                joints.add(j);
                Cluster c = j == null ? null : clusters.computeIfAbsent(j, k -> new Cluster(world.audit.number(), k));
                if (c != null) {
                    c.take(rides);
                }
                world.audit.text('T', pass, p.databaseId + "\t" + p.username + "\t" + (release ? "logout" : periodic ? "autosave" : "save")
                        + "\t" + (c == null ? "0\t" : c.number + "\t" + c.members) + "\t" + held(p));
                p.durableSave = false;
                lastSave.put(p.usernameHash, ++storeCalls);
                touched.put(p.usernameHash, storeCalls);
            }
            for (Joint j : groups.keySet()) {
                for (Player m : j.members) {
                    m.joint = null;
                    jointAsked.put(m, j);
                }
            }
            long asked = System.nanoTime();
            // Before the store has the saves: a save it commits covers no change whose line the file was not handed.
            world.audit.flush();
            CharacterStore.Asked done = ask(rows);
            for (int i = 0; i < batch.size(); i++) {
                Save sv = batch.get(i);
                Joint j = joints.get(i);
                Cluster c = j == null ? null : clusters.get(j);
                List<fastrsc.server.persist.Handover> rides = rows.get(i).handovers();
                List<fastrsc.server.persist.StaffEditDone> carried = rows.get(i).staffEdits();
                fastrsc.server.persist.HostedMemory.Saved hosted = rows.get(i).hosted();
                java.util.concurrent.CompletableFuture<Void> durable = done.durable().get(i);
                handoff.then(done.saves().get(i), (v, e) -> {
                    if (j != null) {
                        jointAsked.remove(sv.player(), j);
                    }
                    touch(sv.player().usernameHash);
                    answered(sv.player(), pass, c, rides, e);
                    if (e == null) {
                        staffEditsStored(sv.player(), carried, durable);
                    }
                    world.metrics.saved(System.nanoTime() - asked, e == null ? fastrsc.server.ops.WorldMetrics.Saved.WRITTEN
                            : fastrsc.server.persist.Unreachable.is(cause(e)) ? fastrsc.server.ops.WorldMetrics.Saved.UNREACHABLE
                            : cause(e) instanceof fastrsc.server.persist.SessionLost ? fastrsc.server.ops.WorldMetrics.Saved.SESSION_LOST
                            : fastrsc.server.ops.WorldMetrics.Saved.FAILED);
                    if (e != null && j != null && !(cause(e) instanceof fastrsc.server.persist.SessionLost)) {
                        rejoin(j);
                    }
                    if (e == null) {
                        committed(sv.player(), pass, durable);
                        if (hosted != null) {
                            sv.player().hostedMemory.stored(hosted);
                        }
                    }
                    saved(sv, e);
                });
                // The player leaves here, whatever its save: once the store has answered, where the game thread waits for
                // it (lockstep, test mode), after that answer's work as upstream's pass removes it after its save and any
                // rename it ran (PlayerSaveRequest.java:43-46); live, before the answer comes.
                if (sv.logout() && sv.player().membership.inWorld()) {
                    depart(sv.player());
                }
            }
            // A logout whose final save this pass held back (a joint not ready, an auction house operation, a row that could
            // not be built) leaves too.
            for (Player p : leave) {
                if (p.membership.inWorld()) {
                    depart(p);
                }
            }
        }
        commitsDurable();
        // The lane takes a pass's requests only once it holds nothing of an earlier pass, as the login thread runs its
        // passes one after another, each processing what it admits before the next begins (LoginExecutor.java:57-74), so
        // requests that arrive meanwhile wait for the next pass, which admits up to the cap. Those past the cap wait for
        // the next too, a deliberate deviation (design §2, U28).
        boolean idle = !inFlight && lane.isEmpty();
        // Then the generic requests, all of them: their sort key is "" (reference LoginExecutor.java:206-220), so arrival
        // alone orders them before the shuffle.
        if (idle && !generic.isEmpty()) {
            List<GenericRequest> batch = new ArrayList<>(generic);
            generic.clear();
            batch.sort(Comparator.comparing(GenericRequest::orderKey).thenComparingLong(r -> r.arrival));
            shuffle(batch);
            lane.addAll(batch);
        }
        if (idle && (!queued.isEmpty() || !waiting.isEmpty())) {
            List<ExecutorRequest> batch = new ArrayList<>(queued);
            queued.clear();
            batch.sort(Comparator.comparing(ExecutorRequest::orderKey).thenComparingLong(ExecutorRequest::arrival));
            shuffle(batch);
            int cap = config.game().maxLoginsPerServerPerTick();
            int waited = waiting.size();
            List<ExecutorRequest> due = new ArrayList<>(waited + batch.size());
            due.addAll(waiting);
            waiting.clear();
            due.addAll(batch);
            long ticks = (long) Math.ceil(CLIENT_TIMEOUT_MS / (double) world.gameTick);
            long bound = (long) cap * ticks;
            long tokenBound = (long) tokenJoinsPerTick * ticks;
            int passwordsWaiting = 0;
            int tokensWaiting = 0;
            for (int i = 0; i < due.size(); i++) {
                ExecutorRequest r = due.get(i);
                if (i < waited && r.session().closed) {
                    continue;
                }
                // A login a token alone opens is admitted in a count of its own, the password logins' cap theirs alone:
                // both in the one shuffled order, a deliberate deviation (design §2, D-bot-logins). A hosted seat's
                // waits whatever the wait: it has no socket to time out (D-hosted-engine).
                int cost = r instanceof LoginRequest l && tokenOnly(l) ? tokenJoinCost(l) : 0;
                boolean token = cost > 0;
                if (token ? tokenJoinsThisTick == 0 || tokenJoinsThisTick + cost <= tokenJoinsPerTick : processedThisTick < cap) {
                    lane.add(r);
                    if (token) {
                        tokenJoinsThisTick += cost;
                    } else {
                        processedThisTick++;
                    }
                } else if (token && (r.session().connection.trusted() || tokensWaiting < tokenBound)) {
                    waiting.add(r);
                    tokensWaiting++;
                } else if (!token && passwordsWaiting < bound) {
                    waiting.add(r);
                    passwordsWaiting++;
                }
            }
            prefetch();
        }
        if (idle && !yielding.isEmpty()) {
            retryYielding();
        }
        fastrsc.server.player.Friends.sweepKeeping(world);
        drainLane();
        world.metrics.loginQueue(queued.size() + lane.size() + (inFlight ? 1 : 0));
        world.audit.flush();
    }

    /**
     * The direct logins waiting on a map control's player, back in the lane: each whose character has left this world,
     * each waiting on another world's, and each past {@link #YIELD_NANOS}, whose turn answers it as already logged in
     * should the character still be held. One whose connection has closed is dropped.
     * A deliberate deviation (design §2, D-map-control).
     */
    private void retryYielding() {
        long now = System.nanoTime();
        for (java.util.Iterator<Yield> i = yielding.iterator(); i.hasNext(); ) {
            Yield y = i.next();
            if (y.r.session().closed) {
                i.remove();
                continue;
            }
            y.late = now - y.since >= YIELD_NANOS;
            if (!y.late && y.world == 0 && fence.holds(y.hash)) {
                continue;
            }
            i.remove();
            retrying.put(y.r, y);
            lane.add(y.r);
        }
    }

    /**
     * {@code r}, a direct login whose credentials match, meets its character held by a map control's player, here
     * ({@code world} 0, {@code p}) or on another world: that player asked once to leave, and the login tried again each
     * pass until it has; one past {@link #YIELD_NANOS} is answered as already logged in.
     * A deliberate deviation (design §2, D-map-control).
     */
    private void yieldTo(LoginRequest r, String username, int world, Player p, Runnable done) {
        Yield y = retrying.remove(r);
        if (y == null) {
            y = new Yield(r, System.nanoTime());
        }
        if (y.late) {
            answer(r, ACCOUNT_LOGGEDIN, null, NOT_RENAMED);
            done.run();
            return;
        }
        y.hash = usernameToHash(username);
        if (!y.asked || y.world != world) {
            y.asked = true;
            y.world = world;
            log.accept("a login of " + username + " takes it over from the map" + (world == 0 ? "" : " on world " + world));
            if (world == 0) {
                yieldToLogin.accept(p);
            } else {
                yieldElsewhere.accept(username, world);
            }
        }
        yielding.add(y);
        done.run();
    }

    /**
     * Whether {@code r}, a direct login, takes its character over from {@code holder}: a map control's player, the login's
     * credentials matching and its account not banned. A map login never takes anything over.
     */
    private boolean beatsMap(LoginRequest r, Player holder, boolean matches, Optional<CharacterStore.LoginData> data) {
        return holder != null && holder.mapControlled && !mapLogin(r) && matches
                && !(data.isPresent() && banned(data.get().banned()) != 0);
    }

    /**
     * {@code p}'s final row: the one taken as it left the world, or, for one that left with its auction house operation in
     * flight or whose row could not be built then, taken now. Every try of its final save writes it.
     */
    private CharacterRow finalRow(Player p) {
        CharacterRow row = fence.row(p);
        if (row == null) {
            row = lastRow(p);
            fence.row(p, row);
        }
        return row;
    }

    /**
     * {@code p}'s row as its session ends, at its logout or at a stop: delayed ignores still waiting go into the row's own
     * cache, not the player's, with these saves alone, a periodic or a link's writing none:
     * a deliberate deviation (design §2, D-delayed-ignore-expires).
     */
    private CharacterRow lastRow(Player p) {
        CharacterRow row = toRow(p, true);
        // Where the bus orders the socials, their own delayed ignores are the row's.
        if (row.socials() instanceof fastrsc.server.persist.SocialsAt.Unordered) {
            fastrsc.server.player.Friends.keepDelayedIgnores(p, row.cache());
        }
        return row;
    }

    /**
     * Each save's row, in the batch's order, before any is handed to the store. A row that cannot be built is a programming
     * bug: its player is held unwritable ({@link #unbuildable}), its save and those of the rest of its joint out of
     * {@code batch}, so nothing passed between them is written on one side alone.
     */
    private List<CharacterRow> buildRows(List<Save> batch) {
        List<CharacterRow> built = new ArrayList<>(batch.size());
        java.util.Set<Joint> broken = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
        List<Save> unbuilt = new ArrayList<>();
        List<RuntimeException> why = new ArrayList<>();
        for (Save sv : batch) {
            Player p = sv.player();
            try {
                lifecycleFault.accept((sv.logout() ? "depart:snapshot " : "save:row ") + p.username);
                built.add(sv.logout() ? finalRow(p) : toRow(p, !sv.linked()));
            } catch (RuntimeException e) {
                built.add(null);
                unbuilt.add(sv);
                why.add(e);
                if (p.joint != null) {
                    broken.add(p.joint);
                }
            }
        }
        if (unbuilt.isEmpty()) {
            return built;
        }
        List<Save> keptSaves = new ArrayList<>(batch.size());
        List<CharacterRow> keptRows = new ArrayList<>(batch.size());
        for (int i = 0; i < batch.size(); i++) {
            Save sv = batch.get(i);
            if (built.get(i) == null) {
                continue;
            }
            if (sv.player().joint != null && broken.contains(sv.player().joint)) {
                continue;
            }
            keptSaves.add(sv);
            keptRows.add(built.get(i));
        }
        batch.clear();
        batch.addAll(keptSaves);
        for (int i = 0; i < unbuilt.size(); i++) {
            unwritable(unbuilt.get(i).player(), why.get(i));
        }
        return keptRows;
    }

    /**
     * The store asked for {@code rows}; a call that throws outright is every save's failure, asked again as a refused
     * save is (D-failed-save-retried), a final save with the row it left with: the store has written nothing of them.
     */
    private CharacterStore.Asked ask(List<CharacterStore.ToSave> rows) {
        try {
            lifecycleFault.accept("save:store");
            return store.saveAll(rows);
        } catch (RuntimeException e) {
            log.accept("ALERT the store's save call threw: " + e);
            List<java.util.concurrent.CompletableFuture<Void>> failedSaves = new ArrayList<>(rows.size());
            List<java.util.concurrent.CompletableFuture<Void>> failedDurable = new ArrayList<>(rows.size());
            for (int i = 0; i < rows.size(); i++) {
                failedSaves.add(java.util.concurrent.CompletableFuture.failedFuture(e));
                failedDurable.add(java.util.concurrent.CompletableFuture.failedFuture(e));
            }
            return new CharacterStore.Asked(failedSaves, failedDurable);
        }
    }

    /**
     * For a test, a step of the lifecycle reached, which may throw as a fault there would: {@code depart:snapshot} as a
     * final row is built, {@code save:row} as another row is, {@code save:store} as the store is asked.
     */
    public java.util.function.Consumer<String> lifecycleFault = step -> {};

    /**
     * {@code p}, whose logout save is queued, leaves the world now: its final row taken (but while an auction house
     * operation of its own is in flight, whose answer may still change its containers, when the save is next tried), its
     * account's fence holding the final save, then out of every structure of the world ({@link #onDeparture}). A final
     * row that cannot be built holds it unwritable once it has left.
     */
    private void depart(Player p) {
        RuntimeException unbuilt = null;
        if (fence.row(p) == null && p.auction == null && !unwritable.contains(p)) {
            try {
                lifecycleFault.accept("depart:snapshot " + p.username);
                historyClosed(p, finalRow(p));
            } catch (RuntimeException e) {
                unbuilt = e;
            }
        }
        fence.departing(p);
        departure.accept(p);
        if (unbuilt != null) {
            unwritable(p, unbuilt);
        }
    }

    /**
     * The players whose save row could not be built, a programming bug: none of them is written again, nor any player
     * whose saves go with theirs ({@link #unsettled}).
     */
    private final java.util.Set<Player> unwritable = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
    /** Each player whose joint's saves the store has and has not yet answered, by that joint: it still goes with them. */
    private final Map<Player, Joint> jointAsked = new java.util.IdentityHashMap<>();
    /** Whether the world has failed fast ({@code GameServer.failFast}): no more requests are run, no login answered. */
    public java.util.function.BooleanSupplier stopped = () -> false;

    /** Where a save row that cannot be built goes: the world's fail-fast ({@code GameServer.failFast}). */
    public java.util.function.BiConsumer<Player, RuntimeException> unbuildable = (p, e) -> {
        throw e;
    };

    private void unwritable(Player p, RuntimeException e) {
        log.accept("ALERT the save row of " + p.username + " cannot be built: " + e);
        unwritable.add(p);
        unbuildable.accept(p, e);
    }

    /** Whether {@code p}'s inventory, equipment and bank are as {@code row} holds them: for the membership check. */
    public boolean holdsAsRow(Player p, CharacterRow row) {
        return same(p.inventory, row.inventory()) && same(java.util.Arrays.asList(p.equipment), row.equipment())
                && same(p.bank, row.bank());
    }

    private static boolean same(List<fastrsc.server.model.player.Item> items, List<CharacterRow.Slot> slots) {
        int k = 0;
        for (fastrsc.server.model.player.Item it : items) {
            if (it == null) {
                continue;
            }
            if (k == slots.size()) {
                return false;
            }
            CharacterRow.Slot sl = slots.get(k++);
            if (sl.id() != it.id || sl.amount() != it.amount || sl.noted() != it.noted) {
                return false;
            }
        }
        return k == slots.size();
    }

    /**
     * {@code p}, whose join could not be made, leaves the world now, its final save queued for the next pass: its account
     * stays fenced until that save is answered.
     */
    public void departAtOnce(Player p) {
        p.saving = true;
        queueSave(p, true);
        depart(p);
    }

    /** {@code p}'s final save is answered: committed, or refused as its session lost. Its account is free here. */
    private void departed(Player p) {
        dropFailing(p);
        fence.release(p);
        p.source.gone();
    }

    private void dropFailing(Player p) {
        if (failing.remove(p)) {
            world.metrics.savesFailing(failing.size());
        }
    }

    /**
     * An admission not made (a connection closed before its join, a join that could not be made): the account free here,
     * its claim let go without a save, as nothing of the row has changed since it was read. One that fails leaves the
     * session this world's, released at the next beat or taken back by the next login here.
     */
    public void notAdmitted(Player p) {
        dropFailing(p);
        fence.release(p);
        var _ = store.release(p.databaseId);
    }

    /** A player leaves the world unsaved, its session lost: the account free here, the store holding nothing of it. */
    public void leftUnsaved(Player p) {
        dropFailing(p);
        fence.release(p);
        p.source.gone();
    }

    /**
     * For the membership check: each departing player whose final save is nowhere (not with the store, not queued, not
     * waiting to be asked again), which would hold its account for good; and any disagreement of the fence's own tables.
     */
    public List<String> orphanedFinals() {
        List<String> out = new ArrayList<>(fence.disagreements());
        for (Fence.Entry e : fence.entries()) {
            if (e.hold() != Fence.Hold.DEPARTING || e.asked()) {
                continue;
            }
            Player p = e.player;
            boolean queued = false;
            for (List<Save> l : List.of(saves, failed, settling, unreached)) {
                for (Save sv : l) {
                    if (sv.player() == p && sv.logout()) {
                        queued = true;
                    }
                }
            }
            if (!queued) {
                out.add(p.username + " departing, its final save nowhere");
            }
        }
        return out;
    }

    /**
     * The departing players whose final save the store does not have now (held for a joint or an auction house
     * operation, or waiting to be asked again), by username: for a test on the game thread.
     */
    public List<Player> departingUnasked() {
        return fence.departingUnasked();
    }

    /**
     * Every departing player, by username: a stop writes their final rows with everyone still in the world. One whose
     * final save has already committed and released its session is refused as its session lost, which the stop counts as
     * saved.
     */
    public List<Player> departingPlayers() {
        return fence.departing();
    }

    @Override
    public boolean awaitsDeparture(Player p) {
        if (p.joint == null) {
            return false;
        }
        for (Player m : p.joint.members) {
            if (m != p && m.departing) {
                return true;
            }
        }
        return false;
    }

    /** Commits the store has since found durable, each to count as its player's at this pass. */
    private final java.util.concurrent.ConcurrentLinkedQueue<Runnable> madeDurable = new java.util.concurrent.ConcurrentLinkedQueue<>();

    /**
     * {@code p}'s save of {@code pass} committed: it counts as {@code p}'s commit ({@code Player.committedPass}) once it is
     * durable, at once for one that waited for the log, else once the store finds the log holds it. A commit that did
     * not wait is answered before the log holds it, and a crash of the database may lose it, leaving {@code p} stored as
     * before that save: until the commit is durable, a hand-over from {@code p} links its taker (docs/item-integrity.md
     * §14.2).
     */
    private void committed(Player p, long pass, java.util.concurrent.CompletableFuture<Void> durable) {
        if (durable.state() == java.util.concurrent.Future.State.SUCCESS) {
            p.committedPass = Math.max(p.committedPass, pass);
        } else {
            durable.thenRun(() -> madeDurable.add(() -> p.committedPass = Math.max(p.committedPass, pass)));
        }
    }

    /** Every commit found durable since the last pass counts as its player's: at a pass's start and end. */
    private void commitsDurable() {
        for (Runnable r; (r = madeDurable.poll()) != null; ) {
            r.run();
        }
    }

    /** The most characters a pass's group holds before the pass splits by joint: what one transaction commits today. */
    static final int MOST_CHARACTERS_A_GROUP = 256;

    /**
     * Joints of these sizes, in order, into groups of at most {@code most} characters each: a joint is never split, one
     * larger than {@code most} is a group of its own. Each joint's group, from 0.
     */
    static List<Integer> split(List<Integer> sizes, int most) {
        List<Integer> out = new ArrayList<>(sizes.size());
        int group = 0;
        int size = 0;
        for (int n : sizes) {
            if (size > 0 && size + n > most) {
                group++;
                size = 0;
            }
            out.add(group);
            size += n;
        }
        return out;
    }

    /**
     * A joint as a pass took it, for the audit log: its number, its members' character ids, what passed between them,
     * and how the store answered each of its saves.
     */
    private static final class Cluster {
        final long number;
        final String members;
        final java.util.Set<Long> ids = new java.util.HashSet<>();
        final List<fastrsc.server.persist.Handover> handovers = new ArrayList<>();
        int waiting;
        final StringBuilder committed = new StringBuilder();
        final StringBuilder refused = new StringBuilder();

        Cluster(long number, Joint j) {
            this.number = number;
            StringBuilder b = new StringBuilder();
            for (Player m : j.members) {
                ids.add(m.databaseId);
                b.append(b.isEmpty() ? "" : ",").append(m.databaseId);
            }
            this.members = b.toString();
        }

        /** One of its saves, carrying {@code rides}: those between two of its members are the cluster's. */
        void take(List<fastrsc.server.persist.Handover> rides) {
            waiting++;
            for (fastrsc.server.persist.Handover h : rides) {
                if (ids.contains(h.giver())) {
                    handovers.add(h);
                }
            }
        }
    }

    /** The sum of what {@code p} holds, for its save's line where the audit log holds every change; else nothing. */
    private String held(Player p) {
        return world.audit.movements() ? Long.toHexString(fastrsc.server.audit.AuditLog.sum(p)) : "";
    }

    /** What {@code p} took from others since its last save was taken, which the save being taken now carries. */
    private static List<fastrsc.server.persist.Handover> rides(Player p) {
        if (p.handovers == null || p.handovers.isEmpty()) {
            return List.of();
        }
        List<fastrsc.server.persist.Handover> rides = List.copyOf(p.handovers);
        p.handovers.clear();
        return rides;
    }

    /**
     * The staff edits made to {@code p} not yet known stored, which every save taken carries, whatever became of an earlier
     * one: a save built after an edit holds the edit, so it holds the edit's mark too, and the store marks an edit once
     * (docs/staff-edits.md §4).
     */
    private static List<fastrsc.server.persist.StaffEditDone> staffEdits(Player p) {
        return p.staffEdits == null || p.staffEdits.isEmpty() ? List.of() : List.copyOf(p.staffEdits);
    }

    /**
     * {@code carried}, the staff edits a save of {@code p}'s that committed carried, known stored once that commit is
     * durable ({@code durable}), as {@link #committed} counts it: until then every save keeps carrying them, so a commit a
     * crash of the database lost leaves them to the next.
     */
    private void staffEditsStored(Player p, List<fastrsc.server.persist.StaffEditDone> carried,
            java.util.concurrent.CompletableFuture<Void> durable) {
        if (carried.isEmpty()) {
            return;
        }
        Runnable stored = () -> {
            if (p.staffEdits != null) {
                p.staffEdits.removeAll(carried);
            }
        };
        if (durable.state() == java.util.concurrent.Future.State.SUCCESS) {
            stored.run();
        } else {
            durable.thenRun(() -> madeDurable.add(stored));
        }
    }

    /**
     * The store's answer to a save, for the audit log. A save not written keeps what it carried for the next. When one
     * member of a cluster cannot be saved, for a reason that is not an outage, the others are, so what passed between
     * it and them is stored for one side only until its save goes through: each such hand-over is written again,
     * flagged, a deliberate deviation (design §2, D-audit-log).
     */
    private void answered(Player p, long pass, Cluster c, List<fastrsc.server.persist.Handover> rides, Throwable e) {
        Throwable why = e == null ? null : cause(e);
        boolean lost = why instanceof fastrsc.server.persist.SessionLost;
        boolean outage = why != null && fastrsc.server.persist.Unreachable.is(why);
        if (why != null && !lost && !rides.isEmpty()) {
            if (p.handovers == null) {
                p.handovers = new ArrayList<>(rides.size());
            }
            p.handovers.addAll(0, rides);
        }
        world.audit.text('A', pass, p.databaseId + "\t" + p.username + "\t"
                + (why == null ? "committed" : lost ? "session-lost" : outage ? "unreachable" : "refused") + "\t" + (c == null ? 0 : c.number)
                + "\t" + (why == null ? "" : why));
        if (c == null) {
            return;
        }
        if (why != null && !outage) {
            c.refused.append(c.refused.isEmpty() ? "" : ",").append(p.databaseId);
            for (fastrsc.server.persist.Handover h : c.handovers) {
                if (h.giver() == p.databaseId || h.taker() == p.databaseId) {
                    world.audit.flagged(p, h, c.number);
                }
            }
        } else if (why == null) {
            c.committed.append(c.committed.isEmpty() ? "" : ",").append(p.databaseId);
        }
        if (--c.waiting == 0 && !c.refused.isEmpty() && !c.committed.isEmpty()) {
            world.audit.text('C', pass, c.number + "\tsplit\t" + c.committed + "\t" + c.refused);
        }
    }

    /** How long a client waits for its login's answer: its socket's read timeout (Client_Base PacketHandler.java:150). */
    private static final int CLIENT_TIMEOUT_MS = 30_000;

    /**
     * Each login the lane took whose account no request ahead of it in the lane names, and which is neither in the world
     * nor waiting to join: its account read and password check asked now, for its turn to take up. Only reads go ahead of
     * their turn; the tests, the answers, the claims and every write stay in the lane's order, so a login answers as its
     * own read at its turn would have, unless the account was written since, when its turn reads it again.
     */
    private void prefetch() {
        if (!prefetch) {
            return;
        }
        java.util.Set<Long> named = new java.util.HashSet<>();
        for (Laned l : lane) {
            long hash = account(l);
            if (named.add(hash) && l instanceof LoginRequest r && !online.online(hash) && !fence.holds(hash)) {
                long asked = ++storeCalls;
                prefetched.put(r, new Prefetch(read(r, sanitize(r.username())), asked));
            }
        }
    }

    /** A login's read asked ahead of its turn, and the store call it was. */
    private record Prefetch(java.util.concurrent.CompletableFuture<Read> read, long asked) {}

    /** The username hash of the account a lane request names, 0 for a generic request with no player. */
    private static long account(Laned l) {
        return switch (l) {
            case LoginRequest r -> usernameToHash(sanitize(r.username()));
            case RegisterRequest g -> usernameToHash(sanitize(g.username()));
            case AuthenticRegisterRequest a -> usernameToHash(sanitize(a.username()));
            case GenericRequest.RecoveryAttempt a -> usernameToHash(sanitize(a.username));
            case GenericRequest g -> g.player == null ? 0 : g.player.usernameHash;
        };
    }

    private void touch(long hash) {
        touched.put(hash, ++storeCalls);
    }

    /** Starts the lane's requests one at a time: the next once the one before has been answered. */
    private void drainLane() {
        if (draining || stopped.getAsBoolean()) {
            return;
        }
        draining = true;
        try {
            while (!inFlight && !lane.isEmpty()) {
                Laned r = lane.poll();
                inFlight = true;
                // A registration or a generic request may write the account it names; a login's writes touch it where
                // they are asked.
                long writes = r instanceof LoginRequest ? 0 : account(r);
                if (writes != 0) {
                    touch(writes);
                }
                Runnable done = () -> {
                    if (writes != 0) {
                        touch(writes);
                    }
                    inFlight = false;
                    drainLane();
                };
                try {
                    switch (r) {
                        case LoginRequest l -> {
                            if (retrying.containsKey(l)) {
                                prefetched.remove(l);
                                process(l, null, done);
                            } else {
                                start(l, done);
                            }
                        }
                        case RegisterRequest g -> register(g, done);
                        case AuthenticRegisterRequest a -> registerAuthentic(a, done);
                        case GenericRequest.BankPinVerify v -> verifyBankPin(v, done);
                        case GenericRequest.BankPinChange c -> changeBankPin(c, done);
                        case GenericRequest.PasswordChange c -> changePassword(c, done);
                        case GenericRequest.RecoveryChange c -> changeRecovery(c, done);
                        case GenericRequest.RecoveryAttempt a -> recoveryAttempt(a, done);
                    }
                } catch (RuntimeException | Error t) {
                    inFlight = false;
                    throw t;
                }
            }
        } finally {
            draining = false;
        }
    }

    /**
     * {@code PlayerSaveRequest.processInternal} once the store has the row (PlayerSaveRequest.java:40-58): the account
     * index told and the save done; a logout save's player, out of the world since its row was taken, has its account
     * free here. A save that failed is asked again ({@link #failed}, {@link #unreached}), a logout's with the row it left
     * with; one refused because another world holds the session lets the player go unsaved ({@link #onSessionLost}).
     */
    private void saved(Save sv, Throwable e) {
        Player p = sv.player();
        if (sv.logout()) {
            fence.asked(p, false);
        }
        if (e != null && cause(e) instanceof fastrsc.server.persist.SessionLost lost) {
            // Another world holds the session (design §8): the player goes without another write. Saving stays set, so
            // nothing more is queued for it. A deliberate deviation (design §2, D-session-lost): upstream's catch keeps
            // the player (PlayerSaveRequest.java:51-57).
            log.accept("let " + p.username + " go unsaved: " + lost.getMessage());
            if (sv.logout()) {
                if (p.membership.inWorld()) {
                    depart(p);
                }
                departed(p);
            }
            sessionLost.accept(p, sv.logout());
            return;
        }
        if (e != null && fastrsc.server.persist.Unreachable.is(cause(e))) {
            // The database is out of reach (docs/backbone.md, Outages): the save is asked again once the retry pause has
            // passed, writing the player as that pass takes it, a logout's final row as it left with its release. Saving
            // stays set meanwhile, so no other save is queued for the player.
            // A deliberate deviation (design §2, D-postgres-wait): upstream's catch clears the flags and keeps the player,
            // its state unwritten (PlayerSaveRequest.java:51-57).
            unreached(sv, cause(e));
            return;
        }
        if (e != null) {
            // Asked again after a pause for as long as it fails, a deliberate deviation (design §2, D-failed-save-retried).
            // Saving stays set meanwhile, so no other save is queued for the player.
            failed(sv, cause(e));
            return;
        }
        reached();
        if (failing.remove(p)) {
            log.accept("saved " + p.username + " after its save had failed");
            world.metrics.savesFailing(failing.size());
        }
        if (!sv.linked()) {
            // What upstream does after its save: a link's save is none of its, so they wait for the player's own.
            accountWritten.accept(new fastrsc.server.social.Backbone.Account(p.username, p.formerName, p.groupId));
            characterSaved.accept(p);
            if (p.usernameChangePending != null) {
                p.usernameChangePending.run();
            }
        }
        p.saving = false;
        if (sv.logout()) {
            // The player leaves the world at its logout's pass (runBetweenTicks), here when the answer comes within it,
            // after the save's work as upstream's (PlayerSaveRequest.java:43-46, :60-73); its account is free here now.
            if (p.membership.inWorld()) {
                depart(p);
            }
            departed(p);
        } else if (p.saveAgain && !p.removed) {
            // A save asked for while this one was being written, which held the player as it was before the asking.
            p.saveAgain = false;
            p.saving = true;
            queueSave(p, false);
        }
    }

    /** How long a save the store refused waits before it is asked again, in game time. */
    static final long RETRY_FAILED_MS = 10_000;

    /** Saves the store refused for a reason other than an outage or a lost session, each to be asked again. */
    private final List<Save> failed = new ArrayList<>();
    /** The players whose save is failing, until one goes through. */
    private final java.util.Set<Player> failing = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
    private long retryFailedAt;

    private void failed(Save sv, Throwable e) {
        Player p = sv.player();
        failing.add(p);
        world.metrics.savesFailing(failing.size());
        log.accept("ALERT could not save " + p.username + ", asking again in " + RETRY_FAILED_MS / 1000 + " s; it stays at its last save"
                + " meanwhile, and what it gave away since may be duplicated if this world dies: " + e);
        failed.add(sv);
        retryFailedAt = world.gameTime() + RETRY_FAILED_MS;
    }

    /**
     * A save the store did not write, asked again as the kind of save it was: a departing player's final with the row it
     * left with (the fence's); none for a player that has left otherwise, whose final carries all it was.
     */
    private void again(Save sv) {
        Player p = sv.player();
        if (p.removed && !(sv.logout() && p.departing)) {
            return;
        }
        if (!sv.linked()) {
            queueSave(p, sv.logout());
            return;
        }
        for (Save s : saves) {
            if (s.player() == p && !s.logout()) {
                return;
            }
        }
        settle(p);
    }

    private void retryFailed() {
        if (failed.isEmpty() || world.gameTime() < retryFailedAt) {
            return;
        }
        for (Save sv : failed) {
            again(sv);
        }
        failed.clear();
    }

    /** {@code p} and every player whose saves go with its, its joint's whether asked or not: for a crash report. */
    public List<Player> goesWith(Player p) {
        java.util.Set<Player> out = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
        out.add(p);
        for (Joint j : new Joint[] {p.joint, jointAsked.get(p)}) {
            if (j != null) {
                out.addAll(j.members);
            }
        }
        return new ArrayList<>(out);
    }

    /** Whether {@code p} is held unwritable, for a test. */
    public boolean unwritable(Player p) {
        return unwritable.contains(p);
    }

    /** {@code a}'s and {@code b}'s next saves commit together. */
    public void together(Player a, Player b) {
        Joint j = a.joint != null ? a.joint : b.joint != null ? b.joint : new Joint();
        join(j, a);
        join(j, b);
    }

    /** The joints made by a hand-over, whose members are saved at the next pass whether or not they asked. */
    private final java.util.Set<Joint> linked = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());

    /**
     * An item passed between {@code a} and {@code b} ({@code GameWorld.link}): their saves commit together, at the next
     * pass, as the autosave interval's do, without waiting for the log's flush unless another save of theirs must.
     */
    public void link(Player a, Player b) {
        together(a, b);
        linked.add(a.joint);
    }

    /** The saves {@link #settleLinked} asks for, for the pass to take after its shuffle. */
    private final List<Save> settling = new ArrayList<>();

    /** A link's save of {@code p}, for this pass, after its shuffle. */
    private void settle(Player p) {
        settling.add(new Save(p, false, 0, true, true));
    }

    /** A save queued for every member of a linked joint that has none: the periodic kind, which may commit lazily. */
    private void settleLinked() {
        if (linked.isEmpty()) {
            return;
        }
        for (Joint j : linked) {
            for (Player m : j.members) {
                if (m.removed || m.joint == null) {
                    continue;
                }
                if (!m.saving) {
                    m.saving = true;
                    settle(m);
                } else {
                    boolean queued = false;
                    for (Save s : saves) {
                        queued |= s.player() == m;
                    }
                    if (!queued) {
                        m.saveAgain = true;
                    }
                }
            }
        }
        linked.clear();
    }

    private void join(Joint into, Player p) {
        Joint was = p.joint;
        if (was == into) {
            return;
        }
        if (was == null) {
            into.members.add(p);
            p.joint = into;
            return;
        }
        for (Player m : was.members) {
            into.members.add(m);
            m.joint = into;
        }
    }

    /** A joint whose transaction failed: its members still here are together again for the saves asked again. */
    private void rejoin(Joint j) {
        if (j.rejoined) {
            return;
        }
        j.rejoined = true;
        Player first = null;
        for (Player m : j.members) {
            if (m.removed && !m.departing) {
                continue;
            }
            if (first == null) {
                first = m;
            } else {
                together(first, m);
            }
        }
    }

    /**
     * Takes out of {@code batch}, for a later pass, the saves of a joint not all of whose members are in it: one whose
     * earlier save is still being written is asked again when that one is ({@link Player#saveAgain}), and one whose
     * save waits out an outage when it is asked again. A departing member is in it only with its final save, which is
     * then written with the rest; otherwise they wait for that save to be answered, so nothing it handed over is stored
     * on its taker's side before its own final row is. A member that has left the world, its final answered, is no
     * longer one.
     */
    private void holdUnready(List<Save> batch) {
        java.util.Set<Joint> unready = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
        // A player with an auction house operation not yet settled saves nothing until it is, nor does anyone its saves
        // go with: the operation's transaction writes the character, so the database holds it before or after, a
        // deliberate deviation (design §2, D-auction-operations).
        for (java.util.Iterator<Save> it = batch.iterator(); it.hasNext();) {
            Save sv = it.next();
            if (sv.player().auction != null) {
                it.remove();
                saves.add(sv);
                if (sv.player().joint != null) {
                    unready.add(sv.player().joint);
                }
            }
        }
        java.util.Set<Player> in = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
        for (Save sv : batch) {
            in.add(sv.player());
        }
        for (Save sv : batch) {
            Joint j = sv.player().joint;
            if (j == null || unready.contains(j)) {
                continue;
            }
            j.members.removeIf(m -> m.removed && !m.departing);
            for (Player m : j.members) {
                if (!in.contains(m)) {
                    unready.add(j);
                    if (m.departing) {
                        continue;
                    }
                    if (!m.saving) {
                        m.saving = true;
                        m.durableSave = true;
                        queue(m, false, false);
                    } else {
                        m.saveAgain = true;
                    }
                }
            }
        }
        if (unready.isEmpty()) {
            return;
        }
        for (java.util.Iterator<Save> it = batch.iterator(); it.hasNext();) {
            Save sv = it.next();
            if (sv.player().joint != null && unready.contains(sv.player().joint)) {
                it.remove();
                saves.add(sv);
            }
        }
    }

    /** How long a save the database was out of reach for waits before it is asked again, in game time. */
    static final long RETRY_UNREACHED_MS = 2_000;
    /** How often the log reminds that saves still wait, in game time. */
    private static final long REMIND_UNREACHED_MS = 60_000;

    /** Saves the database was out of reach for, each to be asked again once the pause after its failure has passed. */
    private final List<Save> unreached = new ArrayList<>();
    private long retryAt;
    private long unreachedSince = -1;
    private long remindAt;

    private void unreached(Save sv, Throwable e) {
        long now = world.gameTime();
        if (unreachedSince < 0) {
            unreachedSince = now;
            remindAt = now + REMIND_UNREACHED_MS;
            log.accept("the database is out of reach: saves wait for it and are written again once it answers (" + e + ")");
        } else if (now >= remindAt) {
            remindAt = now + REMIND_UNREACHED_MS;
            log.accept("the database is still out of reach after " + (now - unreachedSince) / 1000 + " s: " + (unreached.size() + 1)
                    + " saves wait for it");
        }
        unreached.add(sv);
        retryAt = now + RETRY_UNREACHED_MS;
        world.metrics.savesWaiting(unreached.size());
    }

    /** The saves that waited, asked again once their pause has passed; one already queued for the player is that save. */
    private void retryUnreached() {
        if (unreached.isEmpty() || world.gameTime() < retryAt) {
            return;
        }
        for (Save sv : unreached) {
            again(sv);
        }
        unreached.clear();
        world.metrics.savesWaiting(0);
    }

    /** A save went through: an outage the saves waited out is logged as over. */
    private void reached() {
        if (unreachedSince >= 0 && unreached.isEmpty()) {
            log.accept("the database answers again: the saves that waited for it for " + (world.gameTime() - unreachedSince) / 1000
                    + " s are written");
            unreachedSince = -1;
        }
    }

    private static Throwable cause(Throwable e) {
        return e instanceof java.util.concurrent.CompletionException && e.getCause() != null ? e.getCause() : e;
    }

    /** {@code Collections.shuffle} on {@code login-order}: no draw for fewer than two. */
    private <T> void shuffle(List<T> batch) {
        if (batch.size() < 2) {
            return;
        }
        var order = world.streams.stream(Purpose.LOGIN_ORDER, 0);
        for (int i = batch.size(); i > 1; i--) {
            int j = order.nextInt(i);
            T t = batch.get(i - 1);
            batch.set(i - 1, batch.get(j));
            batch.set(j, t);
        }
    }

    /**
     * A {@code BankPinVerifyRequest} for the next pass (Functions.java:977-978): {@code pin} is the four characters
     * entered. Once processed, the {@code bankpin} attribute is true if the PIN was right or there is none.
     */
    @Override
    public GenericRequest verifyBankPin(Player p, String pin) {
        GenericRequest r = new GenericRequest.BankPinVerify(p, pin, ++arrivals);
        generic.add(r);
        return r;
    }

    /**
     * A {@code BankPinChangeRequest} for the next pass (Functions.java:884, :910, :948): {@code oldPin} null to set one,
     * {@code newPin} null to remove it, both to change it.
     */
    @Override
    public GenericRequest changeBankPin(Player p, String oldPin, String newPin) {
        GenericRequest r = new GenericRequest.BankPinChange(p, oldPin, newPin, ++arrivals);
        generic.add(r);
        return r;
    }

    @Override
    public void loginAttempt(String ip) {
        filter.shouldAllowLogin(ip, true);
    }

    @Override
    public GenericRequest changePassword(Player p, String oldPassword, String newPassword) {
        GenericRequest r = new GenericRequest.PasswordChange(p, oldPassword, newPassword, ++arrivals);
        generic.add(r);
        return r;
    }

    @Override
    public GenericRequest changeRecovery(Player p, String[] questions, String[] answers) {
        GenericRequest r = new GenericRequest.RecoveryChange(p, questions, answers, ++arrivals);
        generic.add(r);
        return r;
    }

    /** {@code getString}: the bytes up to a newline or the end, each as a char; {@code at} moves past the newline. */
    private static String line(byte[] b, int[] at) {
        StringBuilder s = new StringBuilder();
        while (at[0] < b.length) {
            byte c = b[at[0]++];
            if (c == 10) {
                break;
            }
            s.append((char) c);
        }
        return s.toString();
    }

    /** One byte to a connection with no player, then its close, as the recovery's answers go. */
    private static void reply(Session s, int value) {
        s.connection.write(new byte[] {(byte) value});
        s.connection.close();
    }

    /**
     * An inauthentic client's FORGOT_PASSWORD (LoginPacketHandler.java:801-856), between ticks: past the packet filter
     * (else the connection closes), the account's recovery questions read; for an account with none, or no account, a 0
     * and the close (:818-822, :844-845), which the client shows as "Sorry, the recovery questions for this user have not
     * been set" (Client_Base mudclient.java:12661-12669); else a 1, then the five questions, each a byte of its length and
     * one more and the question with its newline (:846-848), and the close. A store failure is answered as the handler's
     * catch answers it, a 0 and the close (:851-854). With {@code account_recovery} off password recovery is off, a
     * deliberate deviation (design §2, D-no-recovery): no account is read and no questions are sent.
     */
    private void forgotPassword(Session s, byte[] payload) {
        if (!filter.shouldAllowPacket(s.connection, s.connection.hostAddress(), true)) {
            s.connection.close();
            return;
        }
        String user = sanitize(line(payload, new int[] {0}));
        if (!accountRecovery) {
            log.accept("Forgot password attempt from: " + s.connection.hostAddress() + " for " + user + ": password recovery is off");
            reply(s, 0);
            return;
        }
        log.accept("Forgot password attempt from: " + s.connection.hostAddress() + " for " + user);
        handoff.then(store.recovery(user, false), (questions, e) -> {
            if (e != null) {
                log.accept("Exception during inauthentic client forgot password: " + cause(e));
                reply(s, 0);
            } else if (questions.isEmpty()) {
                reply(s, 0);
            } else {
                s.connection.write(new byte[] {1});
                java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
                for (String q : questions.get().questions()) {
                    out.write(q.length() + 1);
                    out.writeBytes(q.getBytes(java.nio.charset.StandardCharsets.UTF_8));
                    out.write(10);
                }
                s.connection.write(out.toByteArray());
                s.connection.close();
            }
        });
    }

    /**
     * {@code RecoveryAttemptRequest.processInternal} (RecoveryAttemptRequest.java:90-174). Its IP is the channel's
     * {@code remoteAddress().toString()}, "/host:port", whose login attempt is counted and tested (:91-97). Then, with
     * {@code account_recovery} on, the account read: one online, or without recovery questions, is answered 0 and closed
     * (:112-122); else the old password checked against the two before the current one, and the five answers against
     * theirs, off the game thread (:127-133), the attempt kept (:135), and for four right of six a new password of 4 to 20
     * characters hashed with the account's legacy salt and a salt drawn on ({@code bcrypt-salt}, the account's hash),
     * written, and answered 1 (:138-158); anything else is answered 0 (:139-143, :160-167). A store failure is answered
     * as the catch answers it, a 0 and the close (:169-173).
     * <ul>
     *   <li>An attempt for a name with no account is answered as one without questions: a
     *       deliberate deviation (design §2, U151).</li>
     *   <li>Online is the account's session held by a world that is up, or its player on this world: a
     *       deliberate deviation (design §2, U153).</li>
     *   <li>The guess is counted under the connection's host, and a host past
     *       {@code max_password_guesses_per_five_minutes} is answered 0 and closed before anything is read, as its
     *       logins are refused: a deliberate deviation (design §2, U252).</li>
     *   <li>The server log holds no password hash: a deliberate deviation (design §2, U113).</li>
     * </ul>
     * The client shows 0 as "Sorry, recovery failed. You may try again in 1 hour" and 1 as "Your pass has been reset"
     * (Client_Base mudclient.java:12756-12785). With {@code account_recovery} off password recovery is off, a
     * deliberate deviation (design §2, D-no-recovery): after the IP's counts, nothing is read, checked, kept or set.
     */
    private void recoveryAttempt(GenericRequest.RecoveryAttempt r, Runnable done) {
        Session s = r.session;
        String host = s.connection.hostAddress();
        String ip = "/" + host + ":" + s.connection.clientPort();
        if (!accountRecovery) {
            filter.addPasswordAttempt(ip);
            if (filter.shouldAllowLogin(ip, false)) {
                log.accept("Recovery attempt for " + r.username + " aborted: password recovery is off");
            }
            reply(s, 0);
            processed(r, done);
            return;
        }
        if (!filter.shouldAllowLogin(ip, false)) {
            reply(s, 0);
            processed(r, done);
            return;
        }
        if (filter.guessesExceeded(host, filter.isHostAdmin(host))) {
            log.accept("Recovery attempt for " + r.username + " refused: " + host + " is past its password guesses");
            reply(s, 0);
            processed(r, done);
            return;
        }
        filter.addPasswordAttempt(host);
        long hash = usernameToHash(sanitize(r.username));
        handoff.then(store.forRecovery(r.username), (read, e) -> {
            if (e != null) {
                log.accept("could not read " + r.username + " for a recovery attempt: " + cause(e));
                reply(s, 0);
                processed(r, done);
                return;
            }
            boolean held = read.isPresent() && (read.get().online() || online.online(hash) || fence.holds(hash));
            if (read.isEmpty() || read.get().recovery().isEmpty() || held) {
                log.accept("Recovery attempt for " + r.username + " aborted due to "
                        + (held ? "player logged in." : "not having recovery."));
                reply(s, 0);
                processed(r, done);
                return;
            }
            String salt = read.get().data().salt();
            String current = read.get().data().password();
            CharacterStore.Recovery q = read.get().recovery().get();
            handoff.then(Hashing.run(() -> {
                int correct = checkPassword(r.oldPassword, salt, q.previous()) || checkPassword(r.oldPassword, salt, q.earlier()) ? 1 : 0;
                for (int j = 0; j < 5; j++) {
                    correct += checkPassword(r.answers[j], salt, q.answers().get(j)) ? 1 : 0;
                }
                return correct;
            }), (correct, e2) -> {
                if (e2 != null) {
                    log.accept("could not check " + r.username + "'s recovery answers: " + cause(e2));
                    reply(s, 0);
                    processed(r, done);
                    return;
                }
                handoff.then(store.addRecoveryAttempt(r.username, world.wallTime() / 1000, recorded(host)), (v, e3) -> {
                    if (e3 != null) {
                        log.accept("could not keep " + r.username + "'s recovery attempt: " + cause(e3));
                        reply(s, 0);
                        processed(r, done);
                    } else if (correct < 4) {
                        log.accept("Recovery attempt for " + r.username + " is NOT successful with " + correct + " correct guesses.");
                        reply(s, 0);
                        processed(r, done);
                    } else if (r.newPassword.length() < 4 || r.newPassword.length() > 20) {
                        log.accept("Recover attempt for " + r.username
                                + " is not successful. Password is either too long or too short");
                        reply(s, 0);
                        processed(r, done);
                    } else {
                        recover(r, hash, host, current, salt, correct, done);
                    }
                });
            });
        });
    }

    /** A recovery's new password hashed and written (RecoveryAttemptRequest.java:145-158), its row with no hash (U113). */
    private void recover(GenericRequest.RecoveryAttempt r, long hash, String host, String current, String legacy, int correct,
            Runnable done) {
        Session s = r.session;
        String bcryptSalt = BCrypt.gensalt(BCRYPT_WORK_FACTOR, world.streams.stream(Purpose.BCRYPT_SALT, hash));
        handoff.then(Hashing.run(() -> hashPassword(r.newPassword, legacy, bcryptSalt)), (hashed, e) -> {
            if (e != null) {
                log.accept("could not hash " + r.username + "'s recovered password: " + cause(e));
                reply(s, 0);
                processed(r, done);
                return;
            }
            handoff.then(store.changePassword(r.username, hashed), (v, e2) -> {
                if (e2 != null) {
                    log.accept("could not recover " + r.username + "'s password: " + cause(e2));
                    reply(s, 0);
                } else {
                    VerifiedPasswords.PROCESS.forget(current);
                    securityChange(r.username, host, CharacterStore.SecurityChange.PASSWORD, "(@Recovery) Password changed");
                    log.accept("Recovery attempt for " + r.username + " is successful with " + correct + " correct guesses");
                    reply(s, 1);
                }
                processed(r, done);
            });
        });
    }

    /**
     * An authentic client's FORGOT_PASSWORD (LoginPacketHandler.java:749-800), the branch every connection not marked
     * custom takes (:83-91): the name's hash read (a packet too short for it throws, and the connection's exception
     * handler closes it unanswered, RSCConnectionHandler.java:154-173), a short 0 (:776), the IP's login counted (:778);
     * then, with the login rate allowing it and recovery questions kept for the account, the successful 1
     * (ForgotPasswordResponse.java:3), the five questions each a byte of its length and its bytes, and the close
     * (:779-796); else the unsuccessful 0 (ForgotPasswordResponse.java:4) and the close (:797-799), a store failure as
     * well (:758-772). The account is read only once the rate allows, where upstream reads it first: the answer is the
     * same. The 177 client reads the short, then shows the 0 as "Sorry, the recovery questions for this user have not been
     * set" (mudclient177-deob mudclient.java:2510-2519). With {@code account_recovery} off password recovery is off, a
     * deliberate deviation (design §2, D-no-recovery): every one is answered 0.
     */
    private void authenticForgotPassword(Session s, byte[] payload) {
        if (payload.length < 8) {
            s.connection.close();
            return;
        }
        String ip = s.connection.hostAddress();
        if (!accountRecovery) {
            log.accept("Forgot password attempt from: " + ip + ": password recovery is off");
            s.connection.write(new byte[] {0, 0});
            filter.shouldAllowLogin(ip, true);
            reply(s, 0);
            return;
        }
        log.accept("Forgot password attempt from: " + ip);
        String username = sanitize(hashToUsername(java.nio.ByteBuffer.wrap(payload).getLong()));
        s.connection.write(new byte[] {0, 0});
        if (!filter.shouldAllowLogin(ip, true)) {
            reply(s, 0);
            return;
        }
        handoff.then(store.recovery(username, false), (questions, e) -> {
            if (e != null || questions.isEmpty()) {
                if (e != null) {
                    log.accept("error - trying to recover " + username + ": " + cause(e));
                }
                reply(s, 0);
                return;
            }
            s.connection.write(new byte[] {1});
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            for (String q : questions.get().questions()) {
                out.write(q.length());
                out.writeBytes(q.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            }
            s.connection.write(out.toByteArray());
            s.connection.close();
        });
    }

    /**
     * An authentic client's RECOVERY_ATTEMPT (LoginPacketHandler.java:863-951): the name's hash, the random.dat int, six
     * password blocks and five answers, each a length byte and that many RSA blocks of seven characters, each block a
     * length byte and its bytes; a read past the packet's end throws, and the connection closes unanswered
     * (RSCConnectionHandler.java:154-173). Then the 0 written after the read (:940) and the IP's login counted (:942).
     * With {@code account_recovery} on, the blocks are decrypted off the game thread as a login's are
     * ({@link AuthenticRecovery}), and the attempt queued as a custom client's ({@link #recoveryAttempt}) unless the
     * login rate refuses it or a block failed, which is answered with the unsuccessful 0 (RecoverResponse.java:4) and the
     * close (:946-947). The 177 client reads the first byte, then shows the 0 as "Sorry, recovery failed. You may try again
     * in 1 hour" (mudclient177-deob mudclient.java:2594-2623). With {@code account_recovery} off password recovery is off,
     * a deliberate deviation (design §2, D-no-recovery): no block is decrypted, and every one is answered as a failed
     * attempt, the 0 then 0.
     */
    private void authenticRecoveryAttempt(Session s, byte[] payload, RsaKeys keys, long arrival) {
        String ip = s.connection.hostAddress();
        if (accountRecovery) {
            int sessionId = s.sessionId;
            handoff.then(handoff.compute(() -> AuthenticRecovery.read(payload, keys::decrypt, sessionId)), (read, e) -> {
                if (e != null || read == null) {
                    log.accept("could not read a recovery attempt from " + ip + ": "
                            + (e != null ? cause(e) : "an answer longer than a client sends") + ": closing the connection");
                    s.connection.close();
                    return;
                }
                log.accept("Recovery attempt from: " + ip);
                s.connection.write(new byte[] {0});
                if (filter.shouldAllowLogin(ip, true) && !read.errored()) {
                    generic.add(new GenericRequest.RecoveryAttempt(s, read.username(), read.oldPassword(), read.newPassword(),
                            read.answers(), arrival));
                } else {
                    reply(s, 0);
                }
            });
            return;
        }
        int at = 12;
        for (int i = 0; i < 6 && at >= 0; i++) {
            at = block(payload, at);
        }
        for (int i = 0; i < 5 && at >= 0; i++) {
            if (at >= payload.length) {
                at = -1;
                break;
            }
            int blocks = (int) Math.ceil((payload[at++] & 0xFF) / 7.0);
            for (int j = 0; j < blocks && at >= 0; j++) {
                at = block(payload, at);
            }
        }
        if (at < 0) {
            s.connection.close();
            return;
        }
        log.accept("Recovery attempt from: " + ip + ": password recovery is off");
        s.connection.write(new byte[] {0});
        filter.shouldAllowLogin(ip, true);
        reply(s, 0);
    }

    /** Past one length-prefixed block of {@code b} at {@code at}, or -1 when it runs past the end. */
    private static int block(byte[] b, int at) {
        if (at < 0 || at >= b.length) {
            return -1;
        }
        int end = at + 1 + (b[at] & 0xFF);
        return end <= b.length ? end : -1;
    }

    /** The days between wall time now and {@code dateSet} seconds (reference DataConversions.getDaysSinceTime). */
    private long daysSince(long dateSet) {
        return (world.wallTime() / 1000 - dateSet) / 86400;
    }

    /**
     * A security-settings packet whose store call failed: upstream's query throws its {@code GameDatabaseException} out of
     * the handler (SecuritySettingsHandler.java:50, :55, :66, :76, :136, :147, :165), the packet fails
     * (PayloadProcessorManager.java:166-168), and the player is asked to leave once any fight ends, "Malformed packet!"
     * (Player.java:2515-2525).
     */
    private static void packetFailed(Player p) {
        p.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, LoginHistory.End.ERROR, "malformed packet");
    }

    /**
     * CANCEL_RECOVERY_REQUEST (SecuritySettingsHandler.java:43-60): a pending change of the recovery questions younger than
     * fourteen days removed, its security change row written, "You no longer have pending recovery question changes.";
     * else logged and nothing sent. With {@code account_recovery} off no questions are kept, so none is ever pending: a
     * deliberate deviation (design §2, D-security-details-unkept).
     */
    @Override
    public void cancelRecoveryChange(Player p) {
        log.accept("Cancel recovery request from: " + p.loginIp);
        if (!accountRecovery) {
            log.accept(p.loginIp + " - Cancel recovery failed: Recovery questions not set or they are not recent");
            return;
        }
        handoff.then(store.recovery(p.username, true), (pending, e) -> {
            if (e != null) {
                log.accept("could not read " + p.username + "'s recovery questions: " + cause(e));
                packetFailed(p);
            } else if (pending.isEmpty() || daysSince(pending.get().dateSet()) >= 14) {
                log.accept(p.loginIp + " - Cancel recovery failed: Recovery questions not set or they are not recent");
            } else {
                handoff.then(store.cancelRecoveryChange(p.username), (v, e2) -> {
                    if (e2 != null) {
                        log.accept("could not cancel " + p.username + "'s recovery change: " + cause(e2));
                        packetFailed(p);
                        return;
                    }
                    // SecuritySettingsHandler.java:56.
                    securityChange(p, CharacterStore.SecurityChange.RECOVERY, "Player canceled pending request");
                    message(p, "You no longer have pending recovery question changes.");
                    log.accept(p.loginIp + " - Cancel recovery request successful");
                });
            }
        });
    }

    /**
     * CHANGE_RECOVERY_REQUEST's test (SecuritySettingsHandler.java:66-72): with no pending change, or one fourteen days
     * old, the screen; else "You have pending recovery questions to get applied". With {@code account_recovery} off no
     * questions are kept, so none is ever pending: a deliberate deviation (design §2, D-security-details-unkept).
     */
    @Override
    public void recoveryScreen(Player p, Runnable screen) {
        if (!accountRecovery) {
            screen.run();
            return;
        }
        handoff.then(store.recovery(p.username, true), (pending, e) -> {
            if (e != null) {
                log.accept("could not read " + p.username + "'s recovery questions: " + cause(e));
                packetFailed(p);
            } else if (pending.isEmpty() || daysSince(pending.get().dateSet()) >= 14) {
                screen.run();
            } else {
                message(p, "You have pending recovery questions to get applied");
            }
        });
    }

    /**
     * CHANGE_DETAILS_REQUEST's test (SecuritySettingsHandler.java:75-84): with no contact details, or details a day old,
     * the screen; else "You have modified your details within 24 hours". With {@code account_recovery} off none are kept:
     * a deliberate deviation (design §2, D-security-details-unkept).
     */
    @Override
    public void detailsScreen(Player p, Runnable screen) {
        if (!accountRecovery) {
            screen.run();
            return;
        }
        handoff.then(store.contactDetails(p.username), (details, e) -> {
            if (e != null) {
                log.accept("could not read " + p.username + "'s contact details: " + cause(e));
                packetFailed(p);
            } else if (details.isEmpty() || daysSince(details.get().dateModified()) >= 1) {
                screen.run();
            } else {
                message(p, "You have modified your details within 24 hours");
            }
        });
    }

    /**
     * SET_DETAILS (SecuritySettingsHandler.java:111-172): the email cut to 255 and, unless blank, checked; then the row
     * inserted (each field trimmed and cut, the email trimmed, wall seconds and the player's IP), "Your contact details were
     * successfully set!", or, where one stands, each field shorter than two characters taken from it
     * (DataConversions.updateIfEmpty) and the row updated, "Your contact details were successfully updated!"; then its
     * security change row. A store failure fails the packet as upstream's exception does ({@link #packetFailed}); so does a
     * field that is null, which {@code maxLenString} or {@code email.trim()} throws on (DataConversions.java:198-205,
     * SecuritySettingsHandler.java:151-161). With {@code account_recovery} off nothing is kept, so a second set is
     * answered as the first, where upstream's says "updated": a deliberate deviation (design §2, D-security-details-unkept).
     */
    @Override
    public void setDetails(Player p, String[] details) {
        String fullName = details[0];
        String zipCode = details[1];
        String country = details[2];
        String email = maxLen(details[3], 255, false);
        if (!email.trim().isEmpty() && !email.trim().matches(EMAIL)) {
            message(p, "Could not set details, invalid email!");
            log.accept(p.loginIp + " - Set contact details failed: invalid email supplied.");
            return;
        }
        if (!accountRecovery) {
            if (fullName == null || zipCode == null || country == null) {
                log.accept("could not set " + p.username + "'s contact details: a field is null");
                packetFailed(p);
                return;
            }
            message(p, "Your contact details were successfully set!");
            log.accept(p.loginIp + " - Contact details change successful");
            return;
        }
        handoff.then(store.contactDetails(p.username), (stored, e) -> {
            if (e != null) {
                log.accept("could not read " + p.username + "'s contact details: " + cause(e));
                packetFailed(p);
                return;
            }
            boolean insert = stored.isEmpty();
            String name = insert ? fullName : updateIfEmpty(fullName, stored.get().fullName());
            String zip = insert ? zipCode : updateIfEmpty(zipCode, stored.get().zipCode());
            String land = insert ? country : updateIfEmpty(country, stored.get().country());
            String mail = insert ? email : updateIfEmpty(email, stored.get().email());
            if (name == null || zip == null || land == null || mail == null) {
                log.accept("could not set " + p.username + "'s contact details: a kept field is null");
                packetFailed(p);
                return;
            }
            CharacterStore.ContactDetails made = new CharacterStore.ContactDetails(maxLen(name, 100, true), maxLen(zip, 10, true),
                    maxLen(land, 100, true), mail.trim(), world.wallTime() / 1000, recorded(p.loginIp));
            handoff.then(store.putContactDetails(p.username, made, insert), (v, e2) -> {
                if (e2 != null) {
                    log.accept("could not keep " + p.username + "'s contact details: " + cause(e2));
                    packetFailed(p);
                    return;
                }
                message(p, insert ? "Your contact details were successfully set!" : "Your contact details were successfully updated!");
                // SecuritySettingsHandler.java:169, whose message is empty.
                securityChange(p, CharacterStore.SecurityChange.CONTACT, "");
                log.accept(p.loginIp + " - Contact details change successful");
            });
        });
    }

    /** {@code DataConversions.isValidEmailAddress}'s stricter filter (DataConversions.java:173-181). */
    private static final String EMAIL = "[A-Z0-9a-z._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,4}";

    /** {@code DataConversions.maxLenString} (DataConversions.java:198-205). */
    private static String maxLen(String s, int len, boolean trim) {
        String res = trim ? s.trim() : s;
        return res.length() > len ? res.substring(0, len) : res;
    }

    /** {@code DataConversions.updateIfEmpty} (DataConversions.java:183-185). */
    private static String updateIfEmpty(String checked, String other) {
        return checked == null || checked.length() < 2 ? other : checked;
    }

    private static void message(Player p, String text) {
        p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, text));
    }

    /** {@link #securityChange(String, String, String, String)} of the player's, from its IP. */
    private void securityChange(Player p, String event, String message) {
        securityChange(p.username, p.loginIp, event, message);
    }

    /**
     * A {@code SecurityChangeLog} (SecurityChangeLog.java:27-35): the account's row from {@code host} at wall seconds now.
     * Upstream queues it for its logger thread, apart from the change it records (MySqlGameLogger.java:93-120); so a row
     * the store fails to keep is logged, and the change stands.
     */
    private void securityChange(String username, String host, String event, String message) {
        CharacterStore.SecurityChange row = new CharacterStore.SecurityChange(event, world.wallTime() / 1000, recorded(host), message);
        handoff.then(store.addSecurityChange(username, row), (v, e) -> {
            if (e != null) {
                log.accept("could not keep " + username + "'s security change (" + event + "): " + cause(e));
            }
        });
    }

    /**
     * {@code PasswordChangeRequest.processInternal} (PasswordChangeRequest.java:69-113): the current password as stored now
     * checked first (a client from 93 on), then the new one's length (4 to 20); then the new one hashed with a salt drawn
     * on ({@code bcrypt-salt}, the player's hash; reference LoginExecutorProcess.java:37-42) off the game thread live,
     * and written, the old one kept as the previous of the recovery questions, the previous as the earlier (:95-103), and
     * its security change row written. A failure in the store sends nothing, as upstream's catch logs it. Both the check
     * and the hash take the account's legacy salt (PasswordChangeRequest.java:75, :92). The row holds no hash,
     * a deliberate deviation (design §2, U113).
     * With {@code account_recovery} off no questions are kept, so neither are the passwords before, and no row is
     * written: a deliberate deviation (design §2, D-security-details-unkept).
     */
    private void changePassword(GenericRequest.PasswordChange r, Runnable done) {
        Player p = r.player;
        log.accept("Password change attempt from: " + p.loginIp);
        handoff.then(store.loginData(p.username), (stored, e) -> {
            if (e != null || stored.isEmpty()) {
                log.accept("could not read " + p.username + "'s password: " + (e == null ? "no account" : cause(e)));
                processed(r, done);
                return;
            }
            String current = stored.get().password();
            String legacy = stored.get().salt();
            handoff.then(Hashing.run(() -> !p.profile.oldPasswordOnChange() || checkPassword(r.oldPassword, legacy, current)), (matches, e2) -> {
                if (e2 != null) {
                    log.accept("could not check " + p.username + "'s password: " + cause(e2));
                    processed(r, done);
                } else if (!matches) {
                    log.accept(p.loginIp + " - Pass change failed: The current password did not match players record.");
                    message(p, "No changes made, your current password did not match");
                    processed(r, done);
                } else if (r.newPassword.length() < 4 || r.newPassword.length() > 20) {
                    log.accept(p.loginIp + " - Pass change failed: New password is either too long or too short.");
                    message(p, "No changes made, your new password must be 4-20 characters.");
                    processed(r, done);
                } else {
                    String salt = BCrypt.gensalt(BCRYPT_WORK_FACTOR, world.streams.stream(Purpose.BCRYPT_SALT, p.usernameHash));
                    handoff.then(Hashing.run(() -> hashPassword(r.newPassword, legacy, salt)), (hash, e3) -> {
                        if (e3 != null) {
                            log.accept("could not hash " + p.username + "'s password: " + cause(e3));
                            processed(r, done);
                            return;
                        }
                        handoff.then(store.changePassword(p.username, hash, accountRecovery ? current : null), (v, e4) -> {
                            if (e4 != null) {
                                log.accept("could not change " + p.username + "'s password: " + cause(e4));
                            } else {
                                VerifiedPasswords.PROCESS.forget(current);
                                if (accountRecovery) {
                                    securityChange(p, CharacterStore.SecurityChange.PASSWORD, "Password changed");
                                }
                                message(p, "Your password was successfully changed!");
                                log.accept(p.loginIp + " - Password change successful");
                            }
                            processed(r, done);
                        });
                    });
                }
            });
        });
    }

    /**
     * {@code RecoveryChangeRequest.processInternal} (RecoveryChangeRequest.java:69-158): with questions already set, a
     * change only once no pending one younger than fourteen days stands ("You have pending recovery questions to get
     * applied"); every field filled ("Could not set recovery questions, one or more fields empty"); each question cut to
     * 50, each answer hashed as a password with the account's legacy salt, the five salts drawn in order on
     * ({@code bcrypt-salt}, the player's hash), then the questions inserted, "Recovery questions set successfully!", or
     * the change, "Your request to change recovery has been submitted", and the security change row. Upstream's insert of
     * a change where an old one stands fails on its primary key, and its catch sends nothing: so here. Nothing ever applies
     * a pending change, as upstream.
     * <p>
     * With {@code account_recovery} off it is answered as for an account that has never set its questions: every field
     * filled, then "Recovery questions set successfully!", the five salts drawn as a set that kept them draws them, so the
     * stream moves as the recorded server's. Nothing is kept, so a second set is answered as the first, where upstream's
     * submits a change of them or refuses one while a change is pending: a
     * deliberate deviation (design §2, D-security-details-unkept).
     */
    private void changeRecovery(GenericRequest.RecoveryChange r, Runnable done) {
        Player p = r.player;
        log.accept("Recovery questions change from: " + p.loginIp);
        boolean all = true;
        for (String[] fields : List.of(r.questions, r.answers)) {
            for (String f : fields) {
                if (f == null || f.trim().isEmpty()) {
                    all = false;
                }
            }
        }
        boolean containsAllInfo = all;
        if (!accountRecovery) {
            if (!containsAllInfo) {
                message(p, "Could not set recovery questions, one or more fields empty");
                log.accept(p.loginIp + " - Set recovery questions failed: One or more fields are empty.");
                processed(r, done);
                return;
            }
            for (int i = 0; i < 5; i++) {
                var _ = BCrypt.gensalt(BCRYPT_WORK_FACTOR, world.streams.stream(Purpose.BCRYPT_SALT, p.usernameHash));
            }
            message(p, "Recovery questions set successfully!");
            processed(r, done);
            return;
        }
        handoff.then(store.recovery(p.username, false), (set, e) -> {
            if (e != null) {
                log.accept("could not read " + p.username + "'s recovery questions: " + cause(e));
                processed(r, done);
            } else if (set.isEmpty()) {
                changeRecovery(r, false, containsAllInfo, done);
            } else {
                handoff.then(store.recovery(p.username, true), (pending, e2) -> {
                    if (e2 != null) {
                        log.accept("could not read " + p.username + "'s recovery questions: " + cause(e2));
                        processed(r, done);
                    } else if (pending.isEmpty() || daysSince(pending.get().dateSet()) >= 14) {
                        changeRecovery(r, true, containsAllInfo, done);
                    } else {
                        message(p, "You have pending recovery questions to get applied");
                        log.accept(p.loginIp + " - Set recovery questions failed: There is a pending request to be applied.");
                        processed(r, done);
                    }
                });
            }
        });
    }

    private void changeRecovery(GenericRequest.RecoveryChange r, boolean recoverySet, boolean containsAllInfo, Runnable done) {
        Player p = r.player;
        if (!containsAllInfo) {
            message(p, "Could not set recovery questions, one or more fields empty");
            log.accept(p.loginIp + " - Set recovery questions failed: One or more fields are empty.");
            processed(r, done);
            return;
        }
        // The account's legacy salt, read as each answer is hashed with it (RecoveryChangeRequest.java:115-119).
        handoff.then(store.loginData(p.username), (data, e0) -> {
            if (e0 != null || data.isEmpty()) {
                log.accept("could not read " + p.username + "'s password: " + (e0 == null ? "no account" : cause(e0)));
                processed(r, done);
                return;
            }
            hashRecovery(r, recoverySet, data.get().salt(), done);
        });
    }

    private void hashRecovery(GenericRequest.RecoveryChange r, boolean recoverySet, String legacy, Runnable done) {
        Player p = r.player;
        List<String> questions = new ArrayList<>();
        List<String> salts = new ArrayList<>();
        for (int i = 0; i < 5; i++) {
            questions.add(maxLen(r.questions[i], 50, true));
            salts.add(BCrypt.gensalt(BCRYPT_WORK_FACTOR, world.streams.stream(Purpose.BCRYPT_SALT, p.usernameHash)));
        }
        handoff.then(Hashing.run(() -> {
            List<String> hashed = new ArrayList<>();
            for (int i = 0; i < 5; i++) {
                hashed.add(hashPassword(r.answers[i], legacy, salts.get(i)));
            }
            return hashed;
        }), (answers, e) -> {
            if (e != null) {
                log.accept("could not hash " + p.username + "'s recovery answers: " + cause(e));
                processed(r, done);
                return;
            }
            CharacterStore.Recovery made = new CharacterStore.Recovery(questions, answers, world.wallTime() / 1000, recorded(p.loginIp),
                    null, null);
            handoff.then(store.addRecovery(p.username, made, recoverySet), (v, e2) -> {
                if (e2 != null) {
                    log.accept("could not keep " + p.username + "'s recovery questions: " + cause(e2));
                } else {
                    // RecoveryChangeRequest.java:147-148: the name in the braces, no question or answer.
                    securityChange(p, CharacterStore.SecurityChange.RECOVERY, "Added questions/answers {" + p.username + "}");
                    message(p, recoverySet ? "Your request to change recovery has been submitted" : "Recovery questions set successfully!");
                }
                processed(r, done);
            });
        });
    }

    /**
     * {@code BankPinVerifyRequest.processInternal} (BankPinVerifyRequest.java:43-77): nothing for a player already
     * through; with a PIN kept, the bcrypt check off the game thread live, then "Bank pin incorrect" or the attribute set
     * with its line; with none, the attribute set. First of all the IP's login rate (RSCPacketFilter.shouldAllowLogin),
     * which counts the request. The check takes the account's legacy salt.
     */
    private void verifyBankPin(GenericRequest.BankPinVerify r, Runnable done) {
        Player p = r.player;
        if (!filter.shouldAllowLogin(p.loginIp, false)) {
            p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, "Bank pin not able to be verified due to previous requests. Please try again."));
            processed(r, done);
            return;
        }
        if (Boolean.TRUE.equals(p.attributes.get("bankpin"))) {
            processed(r, done);
            return;
        }
        // The account's legacy salt is read first (BankPinVerifyRequest.java:54-56); a failure is the catch's line.
        handoff.then(store.loginData(p.username), (data, e0) -> {
            if (e0 != null || data.isEmpty()) {
                p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, "There was an error while attempting to verify your bank pin."));
                log.accept("could not verify " + p.username + "'s bank pin: " + (e0 == null ? "no account" : cause(e0)));
                processed(r, done);
                return;
            }
            checkBankPin(r, data.get().salt(), done);
        });
    }

    private void checkBankPin(GenericRequest.BankPinVerify r, String legacy, Runnable done) {
        Player p = r.player;
        if (!p.cache.containsKey("bank_pin")) {
            p.attributes.put("bankpin", true);
            processed(r, done);
            return;
        }
        String stored = String.valueOf(p.cache.get("bank_pin"));
        handoff.then(Hashing.run(() -> checkPassword(r.pin, legacy, stored)), (matches, e) -> {
            if (e != null) {
                p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, "There was an error while attempting to verify your bank pin."));
                log.accept("could not verify " + p.username + "'s bank pin: " + cause(e));
            } else if (!matches) {
                p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, "Bank pin incorrect"));
                log.accept("Bank pin guess fail for " + p.username);
            } else {
                p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, "You have correctly entered your bank pin"));
                p.attributes.put("bankpin", true);
            }
            processed(r, done);
        });
    }

    /**
     * {@code BankPinChangeRequest.processInternal} (BankPinChangeRequest.java:44-121), its tests in order, each a QUEST
     * line: neither PIN (a suspicious player), a PIN already set, none to remove, none to change; then the old PIN's
     * bcrypt check, then the new one hashed with a salt drawn as a registration's is ({@code bcrypt-salt}, the player's
     * hash; reference LoginExecutorProcess.java:37-42), stored, or the PIN removed; the attribute set. Its two
     * {@code == "cancel"} tests never hold: a PIN read from a packet is never that literal.
     */
    private void changeBankPin(GenericRequest.BankPinChange r, Runnable done) {
        Player p = r.player;
        if (!filter.shouldAllowLogin(p.loginIp, false)) {
            quest(p, "Bank pin not able to be reset due to previous requests. Please try again.");
            processed(r, done);
            return;
        }
        boolean has = p.cache.containsKey("bank_pin");
        String refusal = null;
        if (r.newPin == null && r.oldPin == null) {
            world.log("player " + p.username + " suspicious for no new or old bank pin set when attempting to change bank pin");
            processed(r, done);
            return;
        } else if (has && r.oldPin == null) {
            refusal = "You already have a bank pin";
        } else if (!has && r.newPin == null) {
            refusal = "You do not have a bank pin to remove";
        } else if (!has && r.oldPin != null) {
            refusal = "You do not have a bank pin to change";
        }
        if (refusal != null) {
            quest(p, refusal);
            processed(r, done);
            return;
        }
        // The account's legacy salt, which the check and the hash take (BankPinChangeRequest.java:87-100).
        handoff.then(store.loginData(p.username), (data, e0) -> {
            if (e0 != null || data.isEmpty()) {
                changeFailed(r, e0 != null ? e0 : new IllegalStateException("no account " + p.username), done);
                return;
            }
            String legacy = data.get().salt();
            if (r.oldPin != null) {
                String stored = String.valueOf(p.cache.get("bank_pin"));
                handoff.then(Hashing.run(() -> checkPassword(r.oldPin, legacy, stored)), (matches, e) -> {
                    if (e != null) {
                        changeFailed(r, e, done);
                    } else if (!matches) {
                        quest(p, "Can not change bank pin: Invalid old bank pin");
                        log.accept("Bank pin guess fail for " + p.username);
                        processed(r, done);
                    } else {
                        setBankPin(r, legacy, done);
                    }
                });
                return;
            }
            setBankPin(r, legacy, done);
        });
    }

    private void setBankPin(GenericRequest.BankPinChange r, String legacy, Runnable done) {
        Player p = r.player;
        if (r.newPin == null) {
            quest(p, "Your bank pin has been removed");
            p.cache.remove("bank_pin");
            p.attributes.put("bankpin", true);
            processed(r, done);
            return;
        }
        String salt = BCrypt.gensalt(BCRYPT_WORK_FACTOR, world.streams.stream(Purpose.BCRYPT_SALT, p.usernameHash));
        handoff.then(Hashing.run(() -> hashPassword(r.newPin, legacy, salt)), (hash, e) -> {
            if (e != null) {
                changeFailed(r, e, done);
                return;
            }
            quest(p, r.oldPin == null ? "Bank pin set" : "Bank pin changed");
            p.cache.put("bank_pin", hash);
            p.attributes.put("bankpin", true);
            processed(r, done);
        });
    }

    /** {@code BankPinChangeRequest}'s catch: its line, nothing changed (BankPinChangeRequest.java:114-120). */
    private void changeFailed(GenericRequest.BankPinChange r, Throwable e, Runnable done) {
        quest(r.player, "There was an error while attempting to change your bank pin");
        log.accept("Skipping bank pin change for Player " + r.player.username + ": " + cause(e));
        processed(r, done);
    }

    private static void quest(Player p, String text) {
        p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 3, text));
    }

    private static void processed(GenericRequest r, Runnable done) {
        r.markProcessed();
        done.run();
    }

    /**
     * {@code Player.save}: a {@code PlayerSaveRequest} for the next between-ticks pass (reference Player.java:2759-2769).
     * The save requests are a set of (player, logout) (LoginExecutor.java:50, PlayerSaveRequest.java:85-98), so a save
     * asked for again before its pass is one save.
     */
    public void queueSave(Player p, boolean logout) {
        p.durableSave = true;
        queue(p, logout, false);
    }

    /** The autosave interval's save, which the store may commit lazily unless another save was asked of the player. */
    public void queuePeriodicSave(Player p) {
        queue(p, false, true);
    }

    private void queue(Player p, boolean logout, boolean periodic) {
        for (Save s : saves) {
            if (s.player() == p && s.logout() == logout) {
                return;
            }
        }
        saves.add(new Save(p, logout, ++arrivals, periodic, false));
    }

    /**
     * A save asked for. {@code linked}: asked for by a hand-over's link alone, which writes the row and does nothing
     * else to the player, a deliberate deviation (design §2, D-handovers-saved-together).
     */
    private record Save(Player player, boolean logout, long arrival, boolean periodic, boolean linked) {}

    @Override
    public List<Player> joined(Player p) {
        if (p.joint == null) {
            return List.of(p);
        }
        List<Player> others = new ArrayList<>();
        for (Player m : p.joint.members) {
            if (m != p && !m.removed) {
                others.add(m);
            }
        }
        others.sort(Comparator.comparing((Player m) -> m.username));
        List<Player> out = new ArrayList<>(others.size() + 1);
        out.add(p);
        out.addAll(others);
        return out;
    }

    /** The row an auction house operation writes (docs/auction-house.md §2). */
    @Override
    public CharacterStore.ToSave operationRow(Player p, List<fastrsc.server.model.player.Item> inventory,
            List<fastrsc.server.model.player.Item> bank) {
        return new CharacterStore.ToSave(rowOf(p, false, inventory, bank), false, false, 0, rides(p), 0, staffEdits(p));
    }

    /** The player as the store keeps it, {@code PlayerService.savePlayer} (PlayerService.java). */
    private CharacterRow toRow(Player p, boolean upstreams) {
        return rowOf(p, upstreams, p.inventory, p.bank);
    }

    // The row is built here, on the game thread, a deliberate deviation (design §2, U20).
    private CharacterRow rowOf(Player p, boolean upstreams, List<fastrsc.server.model.player.Item> inventory,
            List<fastrsc.server.model.player.Item> bankItems) {
        // PlayerService.savePlayerCache (PlayerService.java:431-434): the OpenPK points, then the spell timer, into the cache
        // with every save. A save upstream does not make (a link's) writes them into the row and leaves the player's
        // cache as it is.
        java.util.Map<String, Object> cache = upstreams ? p.cache : new java.util.HashMap<>(p.cache);
        if (config.custom().wantOpenpkPoints()) {
            cache.put("openpk_points", p.openPkPoints);
        }
        cache.put("last_spell_cast", p.lastSpellCast);
        List<CharacterRow.Slot> inv = new ArrayList<>();
        for (int i = 0; i < inventory.size(); i++) {
            var it = inventory.get(i);
            inv.add(new CharacterRow.Slot(i, it.id, it.amount, it.noted, it.wielded));
        }
        List<CharacterRow.Slot> eq = new ArrayList<>();
        for (int i = 0; i < p.equipment.length; i++) {
            var it = p.equipment[i];
            if (it != null) {
                eq.add(new CharacterRow.Slot(i, it.id, it.amount, it.noted, true));
            }
        }
        List<CharacterRow.Slot> bank = new ArrayList<>();
        for (int i = 0; i < bankItems.size(); i++) {
            var it = bankItems.get(i);
            bank.add(new CharacterRow.Slot(i, it.id, it.amount, it.noted, false));
        }
        // querySavePlayerData stores the points the completed quests give, and sets them on the player
        // (GameDatabase.java:817, Player.java:1401-1410), whatever the quests' rewards added.
        int was = p.questPoints;
        int questPoints = world.calculateQuestPoints(p);
        if (!upstreams) {
            p.questPoints = was;
        }
        // registerPlayer wrote this session's login stamp as the player joined (World.java:678); a save writes it as it stands.
        long lastLogin = p.loginIp != null ? p.loginStamp : p.lastLogin;
        String lastIp = p.recordedIp();
        List<CharacterRow.Friend> friends = storedFriends(p);
        List<CharacterRow.Ignore> ignores = storedIgnores(p);
        CharacterRow.Settings settings = new CharacterRow.Settings(p.privacySetting(0), p.privacySetting(1), p.privacySetting(2), p.privacySetting(3),
                p.gameSettings[0], p.gameSettings[1], p.gameSettings[2]);
        CharacterRow.IronMan ironMan = config.custom().spawnIronManNpcs()
                ? new CharacterRow.IronMan(p.ironMan, p.ironManRestriction, p.ironManHcDeath) : null;
        // savePlayerBankPresets writes every preset with each save on a world that has them, and nothing on another
        // (GameDatabase.java:895-948, PlayerService.java:89).
        List<CharacterRow.Preset> presets = null;
        if (config.custom().wantBankPresets()) {
            presets = new ArrayList<>(Player.BANK_PRESETS);
            for (int k = 0; k < Player.BANK_PRESETS; k++) {
                presets.add(new CharacterRow.Preset(presetSlots(p.presetInventory[k]), presetSlots(p.presetEquipment[k])));
            }
        }
        CharacterRow row = new CharacterRow(p.databaseId, p.username, p.password, p.groupId, p.x, p.y, p.createdAt, lastLogin, lastIp,
                p.fatigue, p.combatStyle, questPoints, p.level.clone(), p.maxLevel.clone(), storedXp(p), inv, eq, bank,
                new java.util.TreeMap<>(cache), questsInMapOrder(p), killsInPutOrder(p),
                new CharacterRow.Appearance(p.hairColour, p.topColour, p.trouserColour, p.skinColour, p.headSprite, p.bodySprite,
                        p.male), new CharacterRow.Counts(p.pkKills, p.pkDeaths, p.npcKills), settings, ironMan, friends, ignores,
                presets, p.expCaps.clone(), p.accountVersion, 0);
        boolean busOrdered = socials != null && socials.readThrough().isPresent();
        return busOrdered ? ordered(p, row, world.wallTime()) : row;
    }

    /**
     * On a world whose bus keeps the changes to the socials, {@code row} with the friends, ignores, four stored privacy
     * settings and waiting delayed ignores as the bus orders the changes to them, at the place on the bus of the last
     * change of the name they hold, which the save writes over an older one alone; none for a player whose socials this
     * world does not hold so. A deliberate deviation (design §2, D-socials-every-realm).
     */
    private static CharacterRow ordered(Player p, CharacterRow row, long now) {
        fastrsc.server.social.Ordered o = p.ordered;
        if (o == null) {
            return row.withSocials(fastrsc.server.persist.SocialsAt.KEPT);
        }
        o.socials.expire(now);
        return o.socials.put(row, new fastrsc.server.persist.SocialsAt.At(o.at));
    }

    /**
     * The kill counts in the order upstream's {@code killCache} first had them put (Player.java:111, :3661-3662), which
     * the store keeps, so a login puts them back in it and {@code ::kills} lists them as upstream's {@code HashMap} would
     * after a relog too.
     */
    private static Map<Integer, Integer> killsInPutOrder(Player p) {
        Map<Integer, Integer> out = new java.util.LinkedHashMap<>();
        for (int id : p.killsPut) {
            out.put(id, p.kills.get(id));
        }
        return out;
    }

    /** A tick has run: the per-tick login cap starts over (Server.java:764). */
    public void tickDone() {
        processedThisTick = 0;
        tokenJoinsThisTick = 0;
    }

    /**
     * The joins held for the tick about to start. The reference holds each tick's joins in a TreeMap by lower-cased
     * username and queues them in that order, so the server indices go out by name, not by the login batch's shuffled
     * order (reference LockstepGate.java:437, :455-474). Live, upstream queues each "Login Player" event as its login is
     * answered (LoginRequest.java:144), so the joins go in that order.
     */
    public List<Join> takeJoins() {
        List<Join> out = new ArrayList<>(held);
        if (handoff.waits()) {
            out.sort(Comparator.comparing(j -> j.player().username.toLowerCase(java.util.Locale.ROOT)));
        }
        held.clear();
        return out;
    }

    /**
     * {@code LoginRequest.processInternal}: validate, answer, and on success load and hold the join. The stored row is
     * read first, then every test but the password's on the game thread, then the password off it.
     */
    private void start(LoginRequest r, Runnable done) {
        Prefetch ahead = prefetched.remove(r);
        // A world whose countdown has run out takes no login (LoginRequest.java:168-170).
        if (world.countdown.shuttingDown() || world.countdown.restarting()) {
            answer(r, WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS, null, NOT_RENAMED);
            done.run();
            return;
        }
        // validateLogin's first test, before the account is read (LoginRequest.java:172-174), once per request. A login a
        // token alone opens is not counted in it nor held to it, its count a tick's (token_joins_per_tick): a
        // deliberate deviation (design §2, D-bot-logins).
        if (!tokenOnly(r) && !filter.shouldAllowLogin(r.session().connection.hostAddress(), false)) {
            answer(r, LOGIN_ATTEMPTS_EXCEEDED, null, NOT_RENAMED);
            done.run();
            return;
        }
        if (addressRefused(r.session(), r.username(), "login")) {
            answer(r, SERVER_REJECT, null, NOT_RENAMED);
            done.run();
            return;
        }
        process(r, ahead, done);
    }

    /**
     * Whether the {@code what} (a login, a registration) of {@code username} on {@code s} is refused under
     * {@code public_clients_only}: its address is not public and the account is not one of {@code operator_local_accounts}
     * ({@link fastrsc.server.net.ClientAddresses#standing}). Upstream takes any address, a
     * deliberate deviation (design §2, D-public-clients). A hosted seat has no peer: its hosted token, which its realm's
     * JVM minted for a bot its user wants run, opens it, and its address is its user's as the website recorded it, so it
     * is never refused for its address, which is recorded only where public, an operator-local session's otherwise: a
     * deliberate deviation (design §2, D-hosted-engine).
     */
    private boolean addressRefused(Session s, String username, String what) {
        if (s.connection.trusted()) {
            return false;
        }
        String host = s.connection.hostAddress();
        if (addresses.standing(host, username) != fastrsc.server.net.ClientAddresses.Standing.REFUSED) {
            return false;
        }
        log.accept("refusing the " + what + " of " + sanitize(username) + " from " + host + ": not a public address, nor an"
                + " account of operator_local_accounts (public_clients_only)");
        return true;
    }

    /**
     * {@code ip}, an admin's login's, the packet filter's admin host from now on (LoginRequest.java:275-278). A hosted
     * seat's address is its user's, no host it connected from, and seats with none known share 0.0.0.0: a seat makes no
     * admin host, a deliberate deviation (design §2, D-hosted-engine).
     */
    private void adminHost(LoginRequest r, String ip) {
        if (!r.session().connection.trusted()) {
            filter.addAdminHost(ip);
        }
    }

    /**
     * Whether the {@code what} (a registration, an auto-create) of {@code username} on {@code s} is refused under
     * {@code public_clients_only}: its address is not public, whatever the name. The operator's accounts are made by the
     * tools; one of {@code operator_local_accounts} is a name no registration takes.
     * A deliberate deviation (design §2, D-public-clients).
     */
    private boolean makingRefused(Session s, String username, String what) {
        String host = s.connection.hostAddress();
        if (!addresses.publicOnly() || fastrsc.server.net.ClientAddresses.isPublic(host)) {
            return false;
        }
        log.accept("refusing the " + what + " of " + sanitize(username) + " from " + host + ": not a public address"
                + " (public_clients_only)");
        return true;
    }

    /**
     * The address a row of {@code host}'s session is stored with (an account made, the login history, a login nonce,
     * contact details, recovery questions, a security change): {@code host}, or under {@code public_clients_only} for
     * one not public, an operator-local session's, 0.0.0.0, which names no host:
     * a deliberate deviation (design §2, D-public-clients).
     */
    private String recorded(String host) {
        return addresses.publicOnly() && !fastrsc.server.net.ClientAddresses.isPublic(host) ? "0.0.0.0" : host;
    }

    /** {@code UsernameChangeType}: not renamed, inappropriate, released (UsernameChangeType.java:7-13). */
    static final int NOT_RENAMED = -1;
    static final int INAPPROPRIATE = 1;
    static final int RELEASED = 3;

    /**
     * A login's read of its account and, for an account found, its password checked against it off the game thread, or,
     * {@code heldBack}, left unchecked for the guesses that refused it.
     */
    private record Read(Optional<CharacterStore.ForLogin> account, boolean matches, boolean heldBack) {
        Read(Optional<CharacterStore.ForLogin> account, boolean matches) {
            this(account, matches, false);
        }
    }

    /**
     * The account and its login data in one store call, and the password checked right after them off the game thread,
     * before any other test (LoginRequest.java:186-199): the game thread takes the login back once for all three, or takes
     * up {@code ahead}, the read asked as the login entered the lane, when it still answers as one asked now would.
     */
    private void process(LoginRequest r, Prefetch ahead, Runnable done) {
        String username = sanitize(r.username());
        if (ahead != null) {
            java.util.function.BiConsumer<Read, Throwable> take = (got, e) -> {
                if (e != null || !current(ahead, username, got)) {
                    process(r, null, done);
                } else {
                    taken(r, username, got, null, ahead.asked(), done);
                }
            };
            if (!ahead.read().isDone()) {
                handoff.then(ahead.read(), take);
                return;
            }
            // Taken up here, on the game thread, with no hop through the inbox: the read is in hand.
            Read got = null;
            Throwable failed = null;
            try {
                got = ahead.read().join();
            } catch (java.util.concurrent.CompletionException | java.util.concurrent.CancellationException e) {
                failed = e;
            }
            take.accept(got, failed);
            return;
        }
        long asked = ++storeCalls;
        handoff.then(read(r, username), (got, e) -> taken(r, username, got, e, asked, done));
    }

    /**
     * Whether a read asked ahead of the login's turn answers as one asked now would: no write of the account was asked
     * or answered since, and the account found is stored here, as a first login's character takes the time of its read.
     * A read that failed is asked again at the turn.
     */
    private boolean current(Prefetch ahead, String username, Read got) {
        if (touched.getOrDefault(usernameToHash(username), 0L) > ahead.asked()) {
            return false;
        }
        return got.account().isEmpty() || got.account().get().row().id() != 0;
    }

    /**
     * The account and its login data in one store call, and the password checked right after them off the game thread.
     * A bot channel's password, its link's session token, is looked up as a token in the same read: a live token of the
     * account here matches. A socket's password is the password's to match as ever, a token's shape too: a token logs in
     * in a link's HELLO alone (docs/bot-transport.md §12.3). Every other test, and every answer, is the password's.
     */
    private java.util.concurrent.CompletableFuture<Read> read(LoginRequest r, String username) {
        if (mapLogin(r)) {
            return store.loadForLogin(username, null).thenApply(read -> new Read(read, read.isPresent()));
        }
        // The guesses as the read is asked, which the read's thread may hold the password check back for (D-guesses-first).
        fastrsc.server.net.PacketFilter.Guesses guesses = filter.guesses(r.session().connection.hostAddress(), usernameToHash(username));
        // A hosted seat's token is a hosted bot's, which nothing else opens: a deliberate deviation (design §2, D-hosted-engine).
        return store.loadForLogin(username, tokenOnly(r) ? SessionTokens.lookup(r.password()) : null,
                r.session().connection.trusted()).thenCompose(read -> read.isEmpty()
                ? java.util.concurrent.CompletableFuture.completedFuture(new Read(read, false))
                : read.get().token() ? java.util.concurrent.CompletableFuture.completedFuture(new Read(read, true))
                : noPassword(r) ? java.util.concurrent.CompletableFuture.completedFuture(new Read(read, false))
                : guesses.refuse(adminGroup(read.get().row()), read.get().row().lastIp())
                ? java.util.concurrent.CompletableFuture.completedFuture(new Read(read, false, true))
                : Hashing.run(() -> VerifiedPasswords.PROCESS.check(r.password(), read.get().data().salt(), read.get().data().password()))
                        .thenApply(matches -> new Read(read, matches)));
    }

    /**
     * A bot channel's login, which a login token alone opens: no password is checked for it, so no bcrypt runs for it, no
     * former name's password is tried and no guess is counted; and no account is made for it.
     * A deliberate deviation (design §2, D-bot-transport).
     */
    private static boolean tokenOnly(LoginRequest r) {
        return r.session().connection.botChannel();
    }

    /**
     * What a token login's join costs the game thread, in hosted seats' joins: a seat's 1 (about 0.4 ms), a bot channel's
     * 4, for the login state and the first view it is sent (about 1.5 ms). D-bot-logins.
     */
    private static int tokenJoinCost(LoginRequest r) {
        return r.session().connection.trusted() ? 1 : 4;
    }

    /**
     * A map control's login (docs/2026-11-24-world-map.md §7.8), which the map link's right opens: it reads no token and
     * no password, counts no guess and makes no account; its account found is its to open.
     * A deliberate deviation (design §2, D-map-control).
     */
    private static boolean mapLogin(LoginRequest r) {
        return r.session().connection.mapChannel();
    }

    /**
     * Whether {@code r}'s player is held to {@code max_players_per_ip} and counted in it: a socket's, a browser
     * channel's and a map control's, not a bot channel's (D-bot-per-ip, D-browser-link, D-map-control).
     */
    private static boolean countsOnIp(LoginRequest r) {
        fastrsc.server.net.Connection c = r.session().connection;
        return !c.botChannel() || c.browserChannel() || c.mapChannel();
    }

    /**
     * A login no game password opens: a bot channel's, or any under {@code password_logins} off, where only a bot channel
     * opens an account, no password and no former name's password is checked, and no account is made by one; a guess is still
     * counted, as for a wrong password, a deliberate deviation (design §2, D-password-logins).
     */
    private boolean noPassword(LoginRequest r) {
        return tokenOnly(r) || !passwordLogins;
    }

    /** The login's read in hand, asked as store call {@code asked}. */
    private void taken(LoginRequest r, String username, Read got, Throwable e, long asked, Runnable done) {
        Optional<CharacterRow> found = got == null ? Optional.empty() : got.account().map(CharacterStore.ForLogin::row);
        if (e != null) {
            unsuccessful(r, e, done);
        } else if (found.isPresent() && got.heldBack()) {
            heldBack(r, username, found, got.account().map(CharacterStore.ForLogin::data), asked, done);
        } else if (found.isPresent()) {
            checked(r, username, found, got.account().map(CharacterStore.ForLogin::data), NOT_RENAMED, got.matches(), asked, done);
        } else {
            // No account by the name: one whose name was taken from it (LoginRequest.java:178-185).
            handoff.then(store.involuntaryChange(username), (change, e2) -> {
                if (e2 != null) {
                    unsuccessful(r, e2, done);
                } else if (change.isEmpty()) {
                    loaded(r, username, found, NOT_RENAMED, asked, done);
                } else {
                    String now = change.get().username();
                    handoff.then(store.load(now), (row, e3) -> {
                        if (e3 != null) {
                            unsuccessful(r, e3, done);
                        } else {
                            loaded(r, now, row, change.get().changeType(), asked, done);
                        }
                    });
                }
            });
        }
    }

    /** The reference's auto-create for no account found by either name (reference LoginRequest.java:217-223). */
    private void loaded(LoginRequest r, String username, Optional<CharacterRow> found, int changeType, long asked, Runnable done) {
        if (found.isPresent() || !autoCreate || noPassword(r)) {
            withLoginData(r, username, found, changeType, asked, done);
            return;
        }
        if (makingRefused(r.session(), username, "auto-create")) {
            withLoginData(r, username, found, changeType, asked, done);
            return;
        }
        long nowSec = world.wallTime() / 1000;
        touch(usernameToHash(username));
        // The creation IP is the login's (reference LoginRequest.java:219, GameDatabase.java:410-420); the last IP
        // stays the players table's login_ip default (core.sql:281), as the reference's auto-create sets the group,
        // the tile and the login date only (reference MySqlGameDatabase.java:481-492).
        String made = recorded(r.session().connection.hostAddress());
        handoff.then(store.create(new NewCharacter(username, r.password(), made, "0.0.0.0",
                autoGroup, autoX, autoY,
                nowSec, nowSec, skills.minLevels().clone(), skills.newXp())), (row, e2) -> {
                    touch(usernameToHash(username));
                    if (e2 != null) {
                        unsuccessful(r, e2, done);
                        return;
                    }
                    accountWritten.accept(new fastrsc.server.social.Backbone.Account(row.username(), "", row.groupId()));
                    characterMade.accept(row, made);
                    withLoginData(r, username, Optional.of(row), changeType, asked, done);
                });
    }

    /**
     * {@code getPlayerLoginData}: the legacy salt and the ban that the login's tests read beside the row. An account found
     * by the name asked for has its password checked at once, off the game thread live as upstream's runs off it: a wrong
     * one may be the password of the account whose name was released to this one, which the login then is
     * (LoginRequest.java:186-199).
     */
    private void withLoginData(LoginRequest r, String username, Optional<CharacterRow> found, int changeType, long asked,
            Runnable done) {
        if (found.isEmpty()) {
            validate(r, username, found, Optional.empty(), changeType, false, asked, done);
            return;
        }
        handoff.then(store.loginData(username), (data, e) -> {
            if (e != null) {
                unsuccessful(r, e, done);
                return;
            }
            withPassword(r, username, found, data, changeType, asked, done);
        });
    }

    /** The password of the account found, checked off the game thread live, against the login data read with it. */
    private void withPassword(LoginRequest r, String username, Optional<CharacterRow> found, Optional<CharacterStore.LoginData> data,
            int changeType, long asked, Runnable done) {
        if (!noPassword(r) && guessesRefuse(r, username, found)) {
            validate(r, username, found, data, changeType, false, asked, done);
            return;
        }
        var check = noPassword(r) ? java.util.concurrent.CompletableFuture.completedFuture(false)
                : Hashing.run(() -> VerifiedPasswords.PROCESS.check(r.password(), salt(data), password(found.get(), data)));
        handoff.then(check, (matches, e2) -> {
            if (e2 != null) {
                unsuccessful(r, e2, done);
            } else {
                checked(r, username, found, data, changeType, matches, asked, done);
            }
        });
    }

    /**
     * The password checked: the login's other tests, or a wrong one maybe the password of the account whose name was
     * released to this one (LoginRequest.java:186-199).
     */
    private void checked(LoginRequest r, String username, Optional<CharacterRow> found, Optional<CharacterStore.LoginData> data,
            int changeType, boolean matches, long asked, Runnable done) {
        if (matches || changeType != NOT_RENAMED || noPassword(r)) {
            validate(r, username, found, data, changeType, matches, asked, done);
        } else {
            released(r, username, found, data, asked, done);
        }
    }

    /** {@code getPlayerLoginDataByFormerName("$" + username)} and its password (LoginRequest.java:189-198). */
    private void released(LoginRequest r, String username, Optional<CharacterRow> found, Optional<CharacterStore.LoginData> data,
            long asked, Runnable done) {
        if (guessesRefuse(r, username, found)) {
            validate(r, username, found, data, NOT_RENAMED, false, asked, done);
            return;
        }
        handoff.then(store.loginDataByFormerName("$" + username), (former, e) -> {
            if (e != null) {
                unsuccessful(r, e, done);
            } else if (former.isEmpty()) {
                validate(r, username, found, data, NOT_RENAMED, false, asked, done);
            } else {
                CharacterStore.LoginData d = former.get().data();
                handoff.then(Hashing.run(() -> VerifiedPasswords.PROCESS.check(r.password(), d.salt(), d.password())), (matches, e2) -> {
                    if (e2 != null) {
                        unsuccessful(r, e2, done);
                    } else if (!matches) {
                        validate(r, username, found, data, NOT_RENAMED, false, asked, done);
                    } else {
                        String now = former.get().username();
                        handoff.then(store.load(now), (row, e3) -> {
                            if (e3 != null) {
                                unsuccessful(r, e3, done);
                            } else {
                                validate(r, now, row, Optional.of(d), RELEASED, true, asked, done);
                            }
                        });
                    }
                });
            }
        });
    }

    /**
     * A login read with its password left unchecked, the guesses refusing it as it was read: refused as {@link #validate}
     * refuses it while they still do, else read and checked again as a login asked now.
     */
    private void heldBack(LoginRequest r, String username, Optional<CharacterRow> found, Optional<CharacterStore.LoginData> data,
            long asked, Runnable done) {
        if (guessesRefuse(r, username, found)) {
            validate(r, username, found, data, NOT_RENAMED, false, asked, done);
        } else {
            process(r, null, done);
        }
    }

    /**
     * Whether the guesses refuse {@code r}, a password login of {@code found} by {@code username} or of no account:
     * {@link #validate}'s first test. A password login they refuse has no password checked, neither its account's nor a
     * former name's, which the account a former name leads to, an admin's, would pass.
     * A deliberate deviation (design §2, D-guesses-first).
     */
    private boolean guessesRefuse(LoginRequest r, String username, Optional<CharacterRow> found) {
        long account = found.isPresent() ? usernameToHash(username) : fastrsc.server.net.PacketFilter.NO_ACCOUNT;
        return !tokenOnly(r) && filter.guesses(r.session().connection.hostAddress(), account)
                .refuse(found.isPresent() && adminGroup(found.get()), found.map(CharacterRow::lastIp).orElse(null));
    }

    private static boolean adminGroup(CharacterRow row) {
        return row.groupId() == OWNER || row.groupId() == ADMIN;
    }

    private static String salt(Optional<CharacterStore.LoginData> data) {
        return data.map(CharacterStore.LoginData::salt).orElse("");
    }

    private static String password(CharacterRow row, Optional<CharacterStore.LoginData> data) {
        return data.map(CharacterStore.LoginData::password).orElse(row.password());
    }

    /**
     * {@code LoginRequest.validateLogin} (LoginRequest.java:172-316), for what a custom client on this host can meet:
     * the tests in its order, the account's ban (12 for good, 11 while one runs, LoginRequest.java:254-263) after the
     * players per IP, the password's last, as checked already. {@code username} is the account's, which a former name
     * may have led to; the request's name is still the one the host counts (LoginRequest.java:182, :196, :289), which
     * the player's logout never takes back. A save of the account asked for after the row was read means the row may be
     * older than what is stored: the login starts over.
     */
    private void validate(LoginRequest r, String username, Optional<CharacterRow> found, Optional<CharacterStore.LoginData> data,
            int changeType, boolean matches, long asked, Runnable done) {
        if (stale(username, asked)) {
            process(r, null, done);
            return;
        }
        // The account found stands by its own name, which a former name may have led to, as the early test stood by the
        // name typed: a deliberate deviation (design §2, D-public-clients).
        if (found.isPresent() && addressRefused(r.session(), username, "login")) {
            answer(r, SERVER_REJECT, null, NOT_RENAMED);
            done.run();
            return;
        }
        String ip = r.session().connection.hostAddress();
        int group = found.map(CharacterRow::groupId).orElse(USER);
        boolean admin = filter.isHostAdmin(ip) || group == OWNER || group == ADMIN;
        int refusal = 0;
        // A host's password guesses hold its password logins alone: a deliberate deviation (design §2, D-bot-logins).
        // An account's hold them too (D-account-guesses).
        if (guessesRefuse(r, username, found)) {
            refusal = LOGIN_ATTEMPTS_EXCEEDED;
        } else if (filter.isHostIpBanned(ip) && !admin) {
            refusal = ACCOUNT_TEMP_DISABLED;
        } else if (r.clientVersion() != config.game().clientVersion() && !admin
                && (r.profile().enforceClientVersion() == fastrsc.server.protocol.ClientProfile.VersionGate.CUSTOM
                        ? config.game().enforceCustomClientVersion() : config.custom().wantCustomSprites())) {
            refusal = CLIENT_UPDATED;
        } else if (world.countdown.timeUntilShutdown() > 0 && world.countdown.timeUntilShutdown() < 30000 && !admin) {
            // The last 30 s of a countdown (LoginRequest.java:230-233).
            refusal = WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS;
        } else if (found.isEmpty()) {
            if (!tokenOnly(r)) {
                filter.addPasswordAttempt(ip);
            }
            refusal = INVALID_CREDENTIALS;
        } else if (attachable(r, username, matches, data)) {
            // A login of a character in the world here attaches a session to it, which neither the world's size, the
            // host's players nor the claim count again: a deliberate deviation (design §2, D-attach).
            refusal = ATTACH;
        } else if (online.count() >= config.game().maxPlayers() && !admin) {
            refusal = WORLD_IS_FULL;
        } else if (online.online(usernameToHash(username)) || fence.holds(usernameToHash(username))) {
            // Deliberate deviations (design §2, U1, U2): upstream's test sees only the world list (LoginRequest.java:244),
            // so a second login answered before the first joins is answered too; here a login pending its join refuses it.
            // Upstream tests the request's name, so the account a former name leads to passes it even while online; this
            // one is tested. A player out of the world with its final save not yet answered is still logged in, as
            // upstream's stays in the world list until its save succeeds (PlayerSaveRequest.java:43-46, :60-68).
            refusal = ACCOUNT_LOGGEDIN;
        } else if (!admin && !ip.equals("127.0.0.1") && countsOnIp(r)
                && playersOnIp.applyAsInt(ip) >= world.maxPlayersPerIp.getAsInt()) {
            // A bot channel's player is held to the transport's cap of bot players a host, not to max_players_per_ip, and
            // is not counted in it: a deliberate deviation (design §2, D-bot-per-ip). A browser channel's is a player's,
            // as a socket's is: a deliberate deviation (design §2, D-browser-link).
            log.accept(ip + " is using " + playersOnIp.applyAsInt(ip) + " out of " + world.maxPlayersPerIp.getAsInt()
                    + " allowed sessions, rejecting additional connection.");
            refusal = IP_IN_USE;
        } else if (data.isPresent() && banned(data.get().banned()) != 0) {
            refusal = banned(data.get().banned());
        }
        if (refusal == ATTACH) {
            if (admin) {
                adminHost(r, ip);
            }
            CharacterRow row = found.get();
            if (r.rev235() == null) {
                attach(r, row, done);
                return;
            }
            // A 235 client's nonces are held to its account's as any login's (LoginRequest.java:270-273).
            handoff.then(store.insertLoginAttempt(row.id(), recorded(ip), world.wallTime() / 1000, r.clientVersion(),
                    r.rev235().nonceString()), (inserted, e) -> {
                        if (e != null) {
                            unsuccessful(r, e, done);
                        } else if (!inserted) {
                            answer(r, INVALID_CREDENTIALS, row, NOT_RENAMED);
                            done.run();
                        } else {
                            attach(r, row, done);
                        }
                    });
            return;
        }
        if (refusal == ACCOUNT_LOGGEDIN) {
            Player holder = fence.player(usernameToHash(username));
            if (beatsMap(r, holder, matches, data)) {
                yieldTo(r, username, 0, holder, done);
                return;
            }
        }
        if (refusal != 0) {
            answer(r, refusal, null, NOT_RENAMED);
            done.run();
            return;
        }
        CharacterRow row = found.get();
        if (!matches) {
            if (!tokenOnly(r)) {
                filter.addPasswordAttempt(ip);
                filter.addAccountGuess(usernameToHash(username));
            }
            answer(r, INVALID_CREDENTIALS, row, NOT_RENAMED);
            done.run();
        } else if (r.rev235() != null) {
            nonces(r, row, admin, ip, changeType, done);
        } else {
            // Only once the password is known: an admin's host from then on (LoginRequest.java:275-278).
            if (admin) {
                adminHost(r, ip);
            }
            claim(r, row, changeType, done);
        }
    }

    /** {@link #validate}'s mark for a login that attaches to its character's player here, no answer of the client's. */
    private static final int ATTACH = -1;

    /**
     * {@code sessions_per_character}: how many sessions one character may have on the world at once, its first among
     * them; 1 attaches none. A deliberate deviation (design §2, D-attach).
     */
    public int sessionsPerCharacter = 1;

    /**
     * How many sessions {@code p}, a player this world holds, has now, or -1 where no session attaches to it: not yet in
     * the world, leaving, played from the map, or its session another world's. The world's to say. D-attach.
     */
    public java.util.function.ToIntFunction<Player> sessions = p -> -1;

    /** A session attaching to its character's player at the next tick: its connection's session, the player, the login. */
    public record Attach(Session session, Player player, LoginRequest request) {}

    private final List<Attach> attaching = new ArrayList<>();

    /** The sessions answered as attaching since the last call, in the order answered, for the tick about to start. */
    public List<Attach> takeAttaches() {
        List<Attach> out = List.copyOf(attaching);
        attaching.clear();
        return out;
    }

    /**
     * Whether {@code r}, whose credentials match, attaches to its character's player here: one the world holds in it and
     * lets a session attach to, the login's client and the player's both of the custom protocol (a session is served by
     * the player's profile; another family's login is refused as already logged in), under {@link #sessionsPerCharacter}
     * with the attaches answered and not yet made, its account not banned. A map control's login attaches to nothing: it
     * has a path of its own (D-map-control). D-attach.
     */
    private boolean attachable(LoginRequest r, String username, boolean matches, Optional<CharacterStore.LoginData> data) {
        if (sessionsPerCharacter <= 1 || !matches || mapLogin(r)) {
            return false;
        }
        Player holder = fence.player(usernameToHash(username));
        if (holder == null || !holder.profile.customClient() || !r.profile().customClient()) {
            return false;
        }
        int n = sessions.applyAsInt(holder);
        if (n < 0) {
            return false;
        }
        for (Attach a : attaching) {
            if (a.player() == holder) {
                n++;
            }
        }
        if (n >= sessionsPerCharacter) {
            log.accept("a login of " + username + " past its " + sessionsPerCharacter + " sessions, refused as already logged in");
            return false;
        }
        return !(data.isPresent() && banned(data.get().banned()) != 0);
    }

    /**
     * {@code r} answered as the login its account's group is answered, and its session attached to the character's player
     * at the next tick's start ({@link #takeAttaches}): no player made, no claim, no slot. D-attach.
     */
    private void attach(LoginRequest r, CharacterRow row, Runnable done) {
        retrying.remove(r);
        Player holder = fence.player(usernameToHash(row.username()));
        if (holder == null || sessions.applyAsInt(holder) < 0) {
            // Left meanwhile: the login is answered as the character's state now answers it.
            answer(r, ACCOUNT_LOGGEDIN, null, NOT_RENAMED);
            done.run();
            return;
        }
        int response = LOGIN_SUCCESSFUL[row.groupId()];
        boolean legacy = r.clientVersion() <= 204;
        int code = !legacy ? response : r.clientVersion() < 93 ? retroCode(response) : legacyCode(response);
        r.session().connection.write(new byte[] {(byte) code});
        world.metrics.loginAnswered(response, true);
        attaching.add(new Attach(r.session(), holder, r));
        done.run();
    }

    /**
     * The login's row with a 235 client's nonces (LoginRequest.java:270-273): nonces a login has used before break the
     * table's unique key, and the login is refused as a wrong password is, though no guess is counted. Every other
     * client's row carries none and never fails.
     */
    private void nonces(LoginRequest r, CharacterRow row, boolean admin, String ip, int changeType, Runnable done) {
        handoff.then(store.insertLoginAttempt(row.id(), recorded(ip), world.wallTime() / 1000, r.clientVersion(),
                r.rev235().nonceString()),
                (inserted, e) -> {
                    if (e != null) {
                        unsuccessful(r, e, done);
                    } else if (!inserted) {
                        answer(r, INVALID_CREDENTIALS, row, NOT_RENAMED);
                        done.run();
                    } else {
                        if (admin) {
                            filter.addAdminHost(ip);
                        }
                        claim(r, row, changeType, done);
                    }
                });
    }

    /**
     * The slots a login may take now: those the world's players and the joins held for it leave, within its
     * {@code max_players}, past which a login is refused as a full world.
     */
    public long freeSlots() {
        int players = online.count();
        return Math.min((long) PidOrder.SLOTS - players - held.size(), (long) config.game().maxPlayers() - players);
    }

    /**
     * A slot in the world list, then the session claim (design §8), the login's last tests: the character as it stood
     * when the claim took hold, or already logged in while a claim of the identity is held, here or on another world.
     */
    private void claim(LoginRequest r, CharacterRow row, int changeType, Runnable done) {
        if (online.count() + held.size() >= PidOrder.SLOTS) {
            // The world list and the joins held for it fill the slots: a login past them is refused as a full world, a
            // deliberate deviation (design §2, U233).
            answer(r, WORLD_IS_FULL, null, NOT_RENAMED);
            done.run();
            return;
        }
        long hash = usernameToHash(row.username());
        touch(hash);
        fastrsc.server.player.Friends.keep(world, socials, hash);
        handoff.then(store.claim(row, mapLogin(r)), (claimed, e) -> {
            touch(hash);
            if (e != null && cause(e) instanceof fastrsc.server.persist.HeldByMap h) {
                // Another world holds the character for a map login: a direct login takes it over once that world has
                // logged it out, a map login is answered as already logged in. A deliberate deviation (design §2, D-map-control).
                if (mapLogin(r)) {
                    answer(r, ACCOUNT_LOGGEDIN, null, NOT_RENAMED);
                    done.run();
                } else {
                    yieldTo(r, row.username(), h.world, null, done);
                }
            } else if (e != null && cause(e) instanceof fastrsc.server.persist.OnlineLimitReached) {
                // The user has their online limit's characters logged in in this realm, which upstream has no per person:
                // answered as the players per IP are, "You may only use 1 character at once."
                // (mudclient.java:14916-14918), a deliberate deviation (design §2, D-online-limit).
                answer(r, IP_IN_USE, null, NOT_RENAMED);
                done.run();
            } else if (e != null && cause(e) instanceof fastrsc.server.persist.SessionTokenRefused) {
                // Its token revoked between the read and the claim: the wrong password a read after it answers.
                answer(r, INVALID_CREDENTIALS, null, NOT_RENAMED);
                done.run();
            } else if (e != null) {
                unsuccessful(r, e, done);
            } else if (claimed.isEmpty()) {
                answer(r, ACCOUNT_LOGGEDIN, null, NOT_RENAMED);
                done.run();
            } else if (banned(claimed.get().accountBanned()) != 0) {
                // A ban committed between the login's read and its claim, which held the session while the claim waited:
                // refused as the read's ban is (docs/account-changes.md §4.4), the claim let go.
                int refusal = banned(claimed.get().accountBanned());
                // One that fails leaves the session this world's, whose next claim takes it again (CharacterStore.release).
                var _ = store.release(claimed.get().id());
                answer(r, refusal, null, NOT_RENAMED);
                done.run();
            } else if (r.reconnecting() && r.clientVersion() <= 204) {
                // A reconnect of 204 or below is answered as one, before the host counts the player (LoginRequest.java:286-290).
                answer(r, RECONNECT_SUCCESSFUL, claimed.get(), changeType);
                done.run();
            } else {
                // The account's name, which the logout takes off (PlayerSaveRequest.java:63), not the name typed, a
                // deliberate deviation (design §2, U29).
                if (countsOnIp(r)) {
                    filter.addLoggedInPlayer(r.session().connection.hostAddress(), usernameToHash(claimed.get().username()));
                }
                answer(r, LOGIN_SUCCESSFUL[claimed.get().groupId()], claimed.get(), changeType);
                done.run();
            }
        });
    }

    /**
     * The refusal of a ban, 0 for none in force (LoginRequest.java:254-263): upstream's wall clock is the wall time here, as
     * the reference reads {@code getServer().now()} (LoginRequest.java:259).
     */
    private int banned(long until) {
        if (until == -1) {
            return ACCOUNT_PERM_DISABLED;
        }
        return (double) (until - world.wallTime()) >= 1 ? ACCOUNT_TEMP_DISABLED : 0;
    }

    private boolean stale(String username, long asked) {
        return lastSave.getOrDefault(usernameToHash(username), 0L) > asked;
    }

    /**
     * {@code RegisterLoginResponse.translateNewToOld} for a login of 93 or above (RegisterLoginResponse.java:29-80, :119): a
     * success 0, the codes these clients know as they are, any other 100.
     */
    public static int legacyCode(int response) {
        return LoginCodes.legacy(response);
    }

    /** {@code validateLogin}'s database failure: {@code LOGIN_UNSUCCESSFUL}, 0 (LoginRequest.java:281-284). */
    private void unsuccessful(LoginRequest r, Throwable e, Runnable done) {
        if (cause(e) instanceof Hashing.Busy) {
            answer(r, LOGINSERVER_OFFLINE, null, NOT_RENAMED);
            done.run();
            return;
        }
        log.accept("Database Exception during validateLogin: " + cause(e));
        answer(r, 0, null, NOT_RENAMED);
        done.run();
    }

    /**
     * {@code translateNewToOld} for a login below 93 (RegisterLoginResponse.java:81-119): a success or a reconnect 0, the
     * codes these clients know as theirs (a taken name 4, a full world 2), any other 100.
     */
    public static int retroCode(int response) {
        return LoginCodes.retro(response);
    }

    /**
     * {@code getVersion} with the player loaded (LoginPacketHandler.java:455, :971-1018): below 61, the version
     * {@code ::setversion} stored, when it is 14 to 60 (RegularPlayer.java:1292-1297). A stored version of no family,
     * which only an imported character holds, is ignored and the login's version kept,
     * a deliberate deviation (design §2, U116).
     */
    static int playerVersion(int version, Player p) {
        if (version >= 61) {
            return version;
        }
        Object stored = p.cache.get("client_version");
        if (stored instanceof Integer v && v >= 14 && v < 61 && fastrsc.server.protocol.ClientProfile.Family.of(v) != null) {
            return v;
        }
        return version;
    }

    /**
     * The answer, and for a success the player loaded and its join held for the next tick. A client of 204 or below is sent
     * the code {@code translateNewToOld} makes of it (LoginRequest.java:133-135), and loaded on 0, 1 or any code with
     * 0x40, the translated 100 among them (LoginRequest.java:293-296); its connection is closed past 1 but for 25 from 178
     * on (LoginPacketHandler.java:280-286), on any but 0 and 1 below (:370-373, :438-441). Every other client is closed
     * and not loaded without 0x40 (LoginPacketHandler.java:198-205, :545-548). The 100 a database failure translates to
     * has no row here to load, where upstream loads the player anyway on its closed connection (LoginRequest.java:138-140).
     */
    private void answer(LoginRequest r, int response, CharacterRow row, int changeType) {
        retrying.remove(r);
        Session s = r.session();
        boolean legacy = r.clientVersion() <= 204;
        int code = !legacy ? response : r.clientVersion() < 93 ? retroCode(response) : legacyCode(response);
        boolean loads = (code & 0x40) != 0 || legacy && (code == 0 || code == 1);
        if (loads && row != null && fence.holds(usernameToHash(row.username()))) {
            // Its account held here already, by a login answered since this one was validated: refused as the
            // validation would refuse it now, its claim the other's.
            log.accept("ALERT " + row.username() + " answered while its account is held here: refused");
            response = 4;
            row = null;
            code = !legacy ? response : r.clientVersion() < 93 ? retroCode(response) : legacyCode(response);
            loads = (code & 0x40) != 0 || legacy && (code == 0 || code == 1);
        }
        // The player is made of its row before the answer goes: one whose row the load or the join cannot read is refused
        // here, alone. Upstream sends the success, then its load throws out of the login thread's pass, which keeps the
        // request and tries it again at every pass after, each time sending a success and holding back the logins behind it
        // (LoginRequest.java:136-139, LoginExecutor.java:64-72, :133-136), a deliberate deviation (design §2, D-unloadable-character-refused).
        Player p = null;
        RuntimeException unloadable = null;
        CharacterRow read = row;
        String name = row == null ? null : row.username();
        if (loads && row != null && stopped.getAsBoolean()) {
            // The world failed fast while this login was claimed: let go, as a world stopping takes no player.
            filter.removeLoggedInPlayer(r.session().connection.hostAddress(), usernameToHash(row.username()));
            var _ = store.release(row.id());
            response = WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS;
            row = null;
            code = !legacy ? response : r.clientVersion() < 93 ? retroCode(response) : legacyCode(response);
            loads = (code & 0x40) != 0 || legacy && (code == 0 || code == 1);
        }
        if (loads && row != null) {
            try {
                p = load(r, row);
            } catch (RuntimeException e) {
                unloadable = e;
                notLoaded(r, row, e);
                response = LOGIN_UNSUCCESSFUL;
                row = null;
                code = !legacy ? response : r.clientVersion() < 93 ? retroCode(response) : legacyCode(response);
                loads = (code & 0x40) != 0 || legacy && (code == 0 || code == 1);
            }
        }
        s.connection.write(new byte[] {(byte) code});
        world.metrics.loginAnswered(response, loads);
        boolean closes = !legacy ? !loads : r.clientVersion() > 177 ? code > 1 && code != 25 : code != 0 && code != 1;
        if (closes) {
            s.connection.close();
        }
        // A refusal carries no row, so nothing loads where its translated code counts as a success,
        // a deliberate deviation (design §2, U3).
        if (!loads || row == null) {
            refused(r, response, unloadable != null ? read : row);
            if (unloadable instanceof UnsupportedOperationException u) {
                world.notBuilt.contain(u, "player " + name, "its login");
            }
            return;
        }
        p.loginResponse = code;
        p.clientLimits = r.limits();
        p.mapControlled = s.connection.mapChannel();
        p.isaacKeys = r.isaacKeys();
        p.sessionId = r.sessionId();
        fastrsc.server.player.PlayerEvents.loggedIn(world, p, skills, poison);
        p.loggedIn = true;
        p.usernameChangeType = changeType;
        fence.loaded(p);
        held.add(new Join(s, p, row, world.loginHistory.keeps() ? client(r, p.profile, p.clientVersion) : null, r.reconnecting()));
    }

    /** {@code validateLogin}'s database failure, {@code LOGIN_UNSUCCESSFUL} (LoginRequest.java:281-284): what a login whose character cannot be loaded is answered. */
    static final int LOGIN_UNSUCCESSFUL = 0;

    /**
     * The login's player as its row makes it, and every read of the row that the load, its events and its join make which
     * throws on what the row holds, made now: what throws here is the row's, refused before the answer goes.
     */
    private Player load(LoginRequest r, CharacterRow row) {
        checkRow(row);
        Player p = fromRow(row, true);
        int version = playerVersion(r.clientVersion(), p);
        p.profile = r.profileAs(version);
        p.clientVersion = version;
        fastrsc.server.player.PlayerEvents.validateLogin(p);
        joinable.accept(p, r.session().connection.hostAddress());
        return p;
    }

    /**
     * The items the load and the join read the definitions of: the inventory's, and on a world with the equipment tab the
     * equipment's ({@code loadItems}, {@code WorldEntry.shown}, {@code checkEquipment}, {@code sendEquipment}).
     */
    private void checkRow(CharacterRow row) {
        List<List<CharacterRow.Slot>> read = config.custom().wantEquipmentTab() ? List.of(row.inventory(), row.equipment())
                : List.of(row.inventory());
        for (List<CharacterRow.Slot> slots : read) {
            for (CharacterRow.Slot sl : slots) {
                if (world.image.definitions().item(sl.id()) == null) {
                    throw new IllegalStateException("item " + sl.id() + " has no definition");
                }
            }
        }
    }

    /** The world's reads of a join that throw on what the character holds ({@code GameServer.validateJoin}), with its IP. */
    public java.util.function.BiConsumer<Player, String> joinable = (p, ip) -> {};

    /**
     * A login whose character cannot be loaded: its claim let go unsaved, nothing of it read having changed, and its
     * host's count of logged-in players down again.
     */
    private void notLoaded(LoginRequest r, CharacterRow row, RuntimeException e) {
        log.accept("ALERT could not load " + row.username() + ", its login refused: " + e);
        world.metrics.engineException();
        filter.removeLoggedInPlayer(r.session().connection.hostAddress(), usernameToHash(row.username()));
        var _ = store.release(row.id());
    }

    /**
     * The login history's facts of the connection {@code r} came on and of its client, served as {@code profile} at
     * {@code version} (a stored {@code ::setversion} may change both from the login's, {@link #playerVersion}); a profile
     * of null for a version of no family.
     */
    private LoginHistory.Client client(LoginRequest r, fastrsc.server.protocol.ClientProfile profile, int version) {
        fastrsc.server.net.Connection c = r.session().connection;
        fastrsc.server.net.Wire.Handshake h = c.handshake();
        return new LoginHistory.Client(recorded(c.hostAddress()), c.clientPort(), c.webSocket(), h == null ? null : h.tls(),
                LoginHistory.cut(h == null ? null : h.userAgent()), LoginHistory.cut(h == null ? null : h.origin()),
                LoginHistory.cut(h == null ? null : h.forwardedFor()),
                profile == null ? null : profile.family().name().toLowerCase(java.util.Locale.ROOT),
                version, r.limits() != null && r.limits().androidClient(), r.uid(),
                LoginHistory.cut(r.limits() == null ? null : r.limits().mapHash()));
    }

    /**
     * A refused login, for the login history: the name as typed, the character the login read where it read one, answered
     * {@code response} (before a client's translation of it).
     */
    private void refused(LoginRequest r, int response, CharacterRow row) {
        fastrsc.server.player.Friends.notJoining(world, usernameToHash(sanitize(r.username())));
        if (world.loginHistory.keeps()) {
            world.loginHistory.add(new LoginHistory.Refused(world.wallTime(), LoginHistory.cut(sanitize(r.username())),
                    row == null ? 0 : row.id(), client(r, r.profile(), r.clientVersion()), r.reconnecting(), response));
        }
    }

    /**
     * The login history's close of {@code p}'s session, once: at its final save, with the row that save writes, or with
     * none ({@code row} null) where the player leaves without one. Only once the player has logged out
     * ({@code logoutMs} stamped), so a save of a player still online closes nothing.
     */
    public void historyClosed(Player p, CharacterRow row) {
        LoginHistory.Session s = p.history;
        if (s == null || p.logoutMs == 0) {
            return;
        }
        p.history = null;
        p.closedHistory = s;
        LoginHistory.End end = p.logoutEnd != null ? p.logoutEnd : LoginHistory.End.UNKNOWN;
        world.loginHistory.add(new LoginHistory.Closed(s, p.logoutMs, end, LoginHistory.cut(p.logoutDetail), row, p.x, p.y,
                row == null ? p.maxLevel.clone() : null));
    }

    /**
     * {@code PlayerService.loadPlayerInventory}, {@code loadPlayerEquipment} and {@code loadPlayerBank}
     * (PlayerService.java:225-291): a wielded item shows on the player, from the inventory on a world
     * without the equipment tab (Inventory.java:45-60), from the tab on one with it.
     */
    private void loadItems(Player p, CharacterRow row) {
        boolean tab = config.custom().wantEquipmentTab();
        for (CharacterRow.Slot s : row.inventory()) {
            ItemDef d = world.image.definitions().item(s.id());
            boolean wielded = !tab && s.wielded() && d != null && d.isWearable();
            p.inventory.add(new Item(s.id(), s.amount(), s.noted(), wielded));
        }
        if (tab) {
            for (CharacterRow.Slot s : row.equipment()) {
                ItemDef d = world.image.definitions().item(s.id());
                if (d.isWearable()) {
                    p.equipment[d.wornItemIndex()] = new Item(s.id(), s.amount(), s.noted(), false);
                }
            }
        }
        lookRules().wear(p.wornItems, row.inventory(), row.equipment());
        for (CharacterRow.Slot s : row.bank()) {
            p.bank.add(new Item(s.id(), s.amount(), false, false));
        }
        if (config.custom().wantBankPresets() && row.presets() != null) {
            loadPresets(p, row.presets());
        }
    }

    /**
     * {@code PlayerService.loadPlayerBankPresets} (PlayerService.java:312-330) through {@code BankPreset.loadFromByteData}
     * (BankPreset.java:52-95), as upstream's MySQL store reads the rows back (MySqlGameDatabase.java:746-788; its SQLite
     * store reads none, JDBCDatabase.java:33-62): an item with no definition left empty; an amount kept only for a stack
     * or a note in the inventory and a stack in the equipment, else 1; worn pieces never noted.
     */
    private void loadPresets(Player p, List<CharacterRow.Preset> presets) {
        for (int k = 0; k < Math.min(Player.BANK_PRESETS, presets.size()); k++) {
            for (CharacterRow.Slot s : presets.get(k).inventory()) {
                ItemDef d = world.image.definitions().item(s.id());
                if (d != null && s.slot() >= 0 && s.slot() < Player.INVENTORY_SIZE) {
                    p.presetInventory[k][s.slot()] = new Item(s.id(), d.isStackable() || s.noted() ? s.amount() : 1, s.noted(), false);
                }
            }
            for (CharacterRow.Slot s : presets.get(k).equipment()) {
                ItemDef d = world.image.definitions().item(s.id());
                if (d != null && s.slot() >= 0 && s.slot() < Player.EQUIPMENT_SLOTS) {
                    p.presetEquipment[k][s.slot()] = new Item(s.id(), d.isStackable() ? s.amount() : 1, false, false);
                }
            }
        }
    }

    /** One preset container's items as the store keeps them: each filled slot at its index. */
    private static List<CharacterRow.Slot> presetSlots(Item[] items) {
        List<CharacterRow.Slot> out = new ArrayList<>();
        for (int i = 0; i < items.length; i++) {
            Item it = items[i];
            if (it != null) {
                out.add(new CharacterRow.Slot(i, it.id, it.amount, it.noted, false));
            }
        }
        return out;
    }

    /** What this world's stored characters show ({@link fastrsc.server.player.Look}). */
    public fastrsc.server.player.Look.Rules lookRules() {
        return new fastrsc.server.player.Look.Rules(world.image.definitions(), config.custom().wantEquipmentTab(),
                config.custom().wantCustomSprites());
    }

    /** The player's experience as a row keeps it ({@code Xp.stored}). */
    private static long[] storedXp(Player p) {
        long[] out = new long[p.xp.length];
        for (int i = 0; i < out.length; i++) {
            out[i] = fastrsc.server.player.Xp.stored(p.xp[i]);
        }
        return out;
    }

    /**
     * {@code PlayerService.loadPlayer} for a login: a player as its stored row makes it, its session's
     * timers at the current game time. Without {@code login}, {@code loadSaved} (reference PlayerService.java:88-104): the rows
     * alone, without the language the login writes into the cache.
     */
    public Player fromRow(CharacterRow row, boolean login) {
        Player p = new Player(row.username(), usernameToHash(row.username()), skills.count(), prayerCount);
        p.databaseId = row.id();
        p.password = row.password();
        p.createdAt = row.createdAt();
        p.lastLogin = row.lastLogin();
        p.lastIp = row.lastIp();
        // PlayerService.java:171: the account's former name, which the deployment's account index holds for every identity.
        fastrsc.server.social.Backbone.Account account = this.account.apply(row.username());
        p.formerName = account == null ? "" : account.formerName();
        long now = world.gameTime();
        p.sessionStart = now;
        p.lastExchangeTime = now;
        p.lastClientActivity = now;
        p.lastSaveTime = now;
        p.lastTimedEvent = now;
        p.lastMoved = now;
        p.x = row.x();
        p.y = row.y();
        System.arraycopy(row.level(), 0, p.level, 0, Math.min(p.level.length, row.level().length));
        System.arraycopy(row.maxLevel(), 0, p.maxLevel, 0, Math.min(p.maxLevel.length, row.maxLevel().length));
        for (int i = 0; i < Math.min(p.xp.length, row.xp().length); i++) {
            p.xp[i] = fastrsc.server.player.Xp.loaded(world.uncappedExperience, row.xp()[i]);
        }
        p.groupId = row.groupId();
        p.fatigue = row.fatigue();
        p.combatStyle = row.combatStyle();
        p.questPoints = row.questPoints();
        CharacterRow.Appearance a = row.appearance();
        p.hairColour = a.hairColour();
        p.topColour = a.topColour();
        p.trouserColour = a.trouserColour();
        p.skinColour = a.skinColour();
        p.headSprite = a.headSprite();
        p.bodySprite = a.bodySprite();
        p.male = a.male();
        // PlayerService.loadPlayerData: the kill and death counts (PlayerService.java:186-188).
        p.pkKills = row.counts().pkKills();
        p.pkDeaths = row.counts().pkDeaths();
        p.npcKills = row.counts().npcKills();
        // PlayerService.loadPlayerData's settings (PlayerService.java:196-203), before the cache is loaded: each privacy
        // setting stored as setPrivacySetting takes it, so block private reaches the friends of a player still loading.
        CharacterRow.Settings settings = row.settings();
        int[] privacy = {settings.blockChat(), settings.blockPrivate(), settings.blockTrade(), settings.blockDuel()};
        for (int i = 0; i < privacy.length; i++) {
            if (p.privacy[i] == privacy[i]) {
                continue;
            }
            p.privacy[i] = privacy[i];
            p.cache.put(BLOCK_ALL_CACHES[i], privacy[i] == 2);
            if (i == 1 && login) {
                // Upstream's Entity index is 0 until the player is registered.
                privateBlockLoaded.accept(p, 0);
            }
        }
        p.gameSettings[0] = settings.cameraAuto();
        p.gameSettings[1] = settings.oneMouse();
        p.gameSettings[2] = settings.soundOff();
        p.cache.putAll(row.cache());
        p.flags = row.userFlags();
        // PlayerService.loadPlayerLanguage (PlayerService.java:493-499): the stored locale when it is
        // a known one, else "None", written back into the cache either way (Player.java:4297-4300).
        if (login) {
            Object language = p.cache.get("preferredLanguage");
            p.preferredLanguage = language instanceof String l && LOCALES.contains(l) ? l : "None";
            p.cache.put("preferredLanguage", p.preferredLanguage);
        }
        for (Map.Entry<Integer, Integer> q : row.quests().entrySet()) {
            p.setQuestStage(q.getKey(), q.getValue());
        }
        row.kills().forEach(p::putKills);
        // PlayerService.loadPlayerData's capped_experience (PlayerService.java:385, Skills.java:409-414).
        if (row.expCaps() != null) {
            System.arraycopy(row.expCaps(), 0, p.expCaps, 0, Math.min(p.expCaps.length, row.expCaps().length));
        }
        // The account's state as the load read it, which the play is compared with (docs/account-changes.md §4.5).
        p.accountRank = row.groupId();
        p.accountFlags = row.userFlags();
        p.accountVersion = row.accountVersion();
        // PlayerService.loadPlayerLastRecoveryChangeRequest (PlayerService.java:388-395); none kept with account_recovery off.
        p.lastRecoveryChangeRequest = accountRecovery ? row.recoveryChangeSet() : 0;
        // PlayerService.loadPlayerLastSpellCast: the stored timer, else the load's own time (reference PlayerService.java:376-382).
        p.lastSpellCast = p.cache.get("last_spell_cast") instanceof Long l ? l : world.wallTime();
        p.resetWornItems();
        loadItems(p, row);
        // PlayerData's iron man columns are read only on worlds with the iron man NPCs; an account with no iron man row
        // there, never saved on such a world, reads 0 for each (MySqlGameDatabase.java:593-597).
        if (config.custom().spawnIronManNpcs()) {
            CharacterRow.IronMan im = row.ironMan();
            p.ironMan = im == null ? 0 : im.mode();
            p.ironManRestriction = im == null ? 0 : im.restriction();
            p.ironManHcDeath = im == null ? 0 : im.hcDeath();
        }
        p.unlockedSkinColours = WorldEntry.unlockedSkinColours(p);
        // Social.addFriends and addIgnore: the stored lists, then the global friend on a world that has one (Social.java:102-119).
        for (CharacterRow.Friend f : row.friends()) {
            p.friends.put(f.hash(), f.name());
            p.friendFormerNames.put(f.hash(), f.formerName());
        }
        if (config.custom().wantGlobalFriend()) {
            p.friends.put(Long.MIN_VALUE, "Global$");
        }
        for (CharacterRow.Ignore g : row.ignores()) {
            p.ignores.add(g.hash());
            p.ignoreFormerHashes.put(g.hash(), g.formerHash());
        }
        // Where the bus keeps the changes to the socials, the login's as the bus orders them, at the place its claim read
        // them at: a deliberate deviation (design §2, D-socials-every-realm).
        if (login && socials != null && socials.readThrough().isPresent()
                && row.socials() instanceof fastrsc.server.persist.SocialsAt.At(long at)) {
            p.ordered = new fastrsc.server.social.Ordered(fastrsc.server.persist.Socials.of(row), at);
        }
        return p;
    }

    /**
     * {@code PlayerService.savePlayerMaxSkill} (PlayerService.java:460-462): upstream writes on the calling
     * thread; here the store's thread takes it, ahead of any save queued after it.
     */
    public void saveMaxSkill(Player p, int skill, int level) {
        handoff.then(store.saveMaxSkill(p.databaseId, skill, level), (v, e) -> {
            if (e != null && cause(e) instanceof fastrsc.server.persist.SessionLost lost && !p.sessionLost) {
                log.accept("let " + p.username + " go unsaved: " + lost.getMessage());
                p.saving = true;
                sessionLost.accept(p, false);
            } else if (e != null) {
                log.accept("could not save " + p.username + "'s maximum " + skill + ": " + cause(e));
            }
        });
    }

    /**
     * {@code World.registerPlayer}'s {@code PlayerOnlineFlagQuery} (World.java:678): the login's wall seconds and the
     * client's IP written as the player joins. Upstream writes on the game thread; here the store's thread takes it, ahead
     * of any save queued after it, and in test mode it lands before the next tick.
     */
    public void stampLogin(Player p) {
        handoff.then(store.stampLogin(p.databaseId, p.loginStamp, p.recordedIp()), (v, e) -> {
            if (e != null && cause(e) instanceof fastrsc.server.persist.SessionLost lost && !p.sessionLost) {
                log.accept("let " + p.username + " go unsaved: " + lost.getMessage());
                p.saving = true;
                sessionLost.accept(p, false);
            } else if (e != null) {
                log.accept("could not stamp " + p.username + "'s login: " + cause(e));
            }
        });
    }

    /** The friends a save stores: querySavePlayerFriends skips a hash with no name, the global friend's (MySqlGameDatabase.java:1772-1774). */
    private static List<CharacterRow.Friend> storedFriends(Player p) {
        List<CharacterRow.Friend> friends = new ArrayList<>();
        for (Map.Entry<Long, String> f : p.friends.entrySet()) {
            if (f.getKey() >= 0L) {
                friends.add(new CharacterRow.Friend(f.getKey(), f.getValue(), p.friendFormerNames.get(f.getKey())));
            }
        }
        return friends;
    }

    private static List<CharacterRow.Ignore> storedIgnores(Player p) {
        List<CharacterRow.Ignore> ignores = new ArrayList<>();
        for (long hash : p.ignores) {
            ignores.add(new CharacterRow.Ignore(hash, p.ignoreFormerHashes.get(hash)));
        }
        return ignores;
    }

    /**
     * {@code PlayerService.savePlayerCache}'s write ({@code querySavePlayerCache}, PlayerService.java:440,
     * GameDatabase.java:1000-1025): the cache alone, as it stands now; upstream writes on the calling thread, here the
     * store's thread takes it, ahead of any save queued after it. Nothing else of the player is saved or recounted.
     */
    public void saveCache(Player p) {
        handoff.then(store.saveCache(p.databaseId, new java.util.TreeMap<>(p.cache)), (v, e) -> {
            if (e != null && cause(e) instanceof fastrsc.server.persist.SessionLost lost && !p.sessionLost) {
                log.accept("let " + p.username + " go unsaved: " + lost.getMessage());
                p.saving = true;
                sessionLost.accept(p, false);
            } else if (e != null) {
                log.accept("could not save " + p.username + "'s cache: " + cause(e));
            }
        });
    }

    /**
     * {@code PlayerSaveRequest} run now for each of {@code players}: what the final save of everyone online does. They are
     * asked for at once and waited for in order; each failure is told to {@code failed}. A player whose auction house
     * operation is not settled is not saved (docs/auction-house.md §5).
     */
    public void saveNow(List<Player> players, java.util.function.BiConsumer<Player, RuntimeException> failed) {
        List<CharacterStore.ToSave> rows = new ArrayList<>(players.size());
        List<Player> asked = new ArrayList<>(players.size());
        List<Cluster> of = new ArrayList<>(players.size());
        // Every row built first: one that cannot be built holds its player unwritable, and it and every player whose saves
        // go with its are left unwritten, so nothing passed between them is written on one side alone.
        java.util.Map<Player, CharacterRow> built = new java.util.IdentityHashMap<>();
        for (Player p : players) {
            if (p.auction != null || unwritable.contains(p)) {
                continue;
            }
            try {
                lifecycleFault.accept("save:stop " + p.username);
                built.put(p, p.departing ? finalRow(p) : lastRow(p));
            } catch (RuntimeException e) {
                log.accept("ALERT the save row of " + p.username + " cannot be built: " + e);
                unwritable.add(p);
            }
        }
        java.util.Set<Player> unsettled = unsettled(players);
        java.util.Set<Player> unwritten = joined(players, unwritable, true);
        // Each joint as one group, a transaction of its own, as the pass writes it (docs/item-integrity.md §14.4): one
        // member's save never commits without the rest.
        java.util.Map<Joint, Integer> groups = new java.util.IdentityHashMap<>();
        java.util.Map<Joint, Cluster> clusters = new java.util.IdentityHashMap<>();
        for (Player p : players) {
            if (unwritten.contains(p)) {
                failed.accept(p, new Unwritable(p.username));
                continue;
            }
            if (unsettled.contains(p)) {
                failed.accept(p, new Unsettled(p.username));
                continue;
            }
            try {
                Joint j = p.joint;
                int group = j == null ? 0 : groups.computeIfAbsent(j, k -> ++groupCount);
                List<fastrsc.server.persist.Handover> rides = rides(p);
                CharacterRow row = built.get(p);
                rows.add(new CharacterStore.ToSave(row, false, false, group, rides, group, staffEdits(p)));
                historyClosed(p, row);
                asked.add(p);
                Cluster c = j == null ? null : clusters.computeIfAbsent(j, k -> new Cluster(world.audit.number(), k));
                if (c != null) {
                    c.take(rides);
                }
                of.add(c);
                world.audit.text('T', world.savePass, p.databaseId + "\t" + p.username + "\tsave\t"
                        + (c == null ? "0\t" : c.number + "\t" + c.members) + "\t" + held(p));
            } catch (RuntimeException e) {
                failed.accept(p, e);
            }
        }
        world.audit.flush();
        CharacterStore.Asked done = store.saveAll(rows);
        for (int i = 0; i < asked.size(); i++) {
            try {
                done.saves().get(i).join();
                answered(asked.get(i), world.savePass, of.get(i), rows.get(i).handovers(), null);
            } catch (RuntimeException e) {
                answered(asked.get(i), world.savePass, of.get(i), rows.get(i).handovers(), e);
                failed.accept(asked.get(i), e);
            }
        }
        world.audit.flush();
    }

    /**
     * The players with an auction house operation not settled, and every player whose saves go with one of theirs: none is
     * saved, as the operation's transaction writes them all, so the database keeps them as they stood before it or after
     * it, a deliberate deviation (design §2, D-auction-operations).
     */
    private java.util.Set<Player> unsettled(List<Player> players) {
        java.util.Set<Player> seeds = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
        for (Player p : players) {
            if (p.auction != null) {
                seeds.add(p);
            }
        }
        return joined(players, seeds, false);
    }

    /**
     * {@code seeds} among {@code players}, and every player whose saves go with one of theirs; with {@code asked}, also
     * through the joints whose saves the store has and has not yet answered, which may yet be refused.
     */
    private java.util.Set<Player> joined(List<Player> players, java.util.Set<Player> seeds, boolean asked) {
        java.util.Set<Player> out = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
        java.util.ArrayDeque<Player> next = new java.util.ArrayDeque<>();
        for (Player p : players) {
            if (seeds.contains(p) && out.add(p)) {
                next.add(p);
            }
        }
        while (!next.isEmpty()) {
            Player p = next.poll();
            for (Joint j : new Joint[] {p.joint, asked ? jointAsked.get(p) : null}) {
                if (j != null) {
                    for (Player m : j.members) {
                        if (out.add(m)) {
                            next.add(m);
                        }
                    }
                }
            }
        }
        return out;
    }

    /** A save not made: the player's row, or that of one its saves go with, cannot be built. */
    static final class Unwritable extends IllegalStateException {
        private static final long serialVersionUID = 1L;

        Unwritable(String username) {
            super(username + " is not written: its row, or that of one its saves go with, cannot be built");
        }
    }

    /** A save not made: an auction house operation of the player's, or of one its saves go with, is not settled. */
    static final class Unsettled extends IllegalStateException {
        private static final long serialVersionUID = 1L;

        Unsettled(String name) {
            super(name + " is not saved: an auction house operation of theirs, or of a player their saves go with, is not settled,"
                    + " so the database keeps them as they stood before it or after it");
        }
    }

    /** How often a stop asks again for the saves the store refused, and how long it waits between. */
    private static final int STOP_TRIES = 5;
    private static final long STOP_PAUSE_MS = 2_000;

    /**
     * The stop's saves of everyone online: a save the store refuses is asked again a few times, since a stop that saves
     * some and not others leaves what passed between them half saved, as a crash does. Whoever is still unsaved is named
     * in one line for the operator. A deliberate deviation (design §2, D-stop-saves-retried): upstream logs each failure
     * and stops (PlayerSaveRequest.java:51-57).
     */
    public void saveAtStop(List<Player> players) {
        List<Player> left = new ArrayList<>(players);
        List<Player> unsettled = new ArrayList<>();
        for (int attempt = 1; !left.isEmpty(); attempt++) {
            List<Player> unsaved = new ArrayList<>();
            saveNow(left, (p, e) -> {
                if (p.departing && cause(e) instanceof fastrsc.server.persist.SessionLost) {
                    // Its final save committed and released its session, the answer not yet run: written already.
                    return;
                }
                if (e instanceof Unsettled || e instanceof Unwritable) {
                    // Asking again changes nothing: the stop's auction house pass has settled what it could.
                    unsettled.add(p);
                } else {
                    unsaved.add(p);
                }
                log.accept("could not save " + p.username + " at shutdown: " + e);
            });
            left = unsaved;
            if (left.isEmpty() || attempt == STOP_TRIES) {
                break;
            }
            try {
                Thread.sleep(STOP_PAUSE_MS);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                break;
            }
        }
        left.addAll(unsettled);
        if (!left.isEmpty()) {
            StringBuilder names = new StringBuilder();
            for (Player p : left) {
                names.append(names.isEmpty() ? "" : ", ").append(p.username);
            }
            log.accept("ALERT stopped with " + left.size() + " of " + players.size() + " characters unsaved, each at its last save;"
                    + " what passed between them and the saved since then is half saved: " + names);
        }
    }

    /** Every stored character, loaded as an offline player, in username order. */
    public List<Player> offlinePlayers() {
        List<Player> out = new ArrayList<>();
        for (String name : store.usernames().join()) {
            out.add(fromRow(store.load(name).join().orElseThrow(), false));
        }
        return out;
    }

    /**
     * {@code DataConversions.checkPassword} (DataConversions.java:150-163): the plain text under the account's legacy salt
     * ({@link #compatible}); a stored password outside the bcrypt format of work factor 10 is compared as that text.
     */
    static boolean checkPassword(String plain, String salt, String stored) {
        if (plain == null || plain.isEmpty() || stored == null || stored.isEmpty()) {
            return false;
        }
        String compatible = compatible(plain, salt);
        if (!isBcrypt(stored)) {
            return sameText(compatible, stored);
        }
        return BCrypt.checkpw(compatible, stored);
    }

    /** {@code a.equals(b)} in time that depends on the texts' lengths alone, not on where they first differ. */
    static boolean sameText(String a, String b) {
        int diff = a.length() ^ b.length();
        for (int i = 0, n = Math.max(a.length(), b.length()); i < n; i++) {
            diff |= (i < a.length() ? a.charAt(i) : 0) ^ (i < b.length() ? b.charAt(i) : 0);
        }
        return diff == 0;
    }

    /** {@code bcryptTest} (DataConversions.java:41-42): whether a stored password is a bcrypt hash. */
    static boolean isBcrypt(String stored) {
        return stored.length() >= BCRYPT_PREFIX.length() && stored.startsWith(BCRYPT_PREFIX);
    }

    /** {@code DataConversions.hashPassword} (DataConversions.java:142-148): bcrypt over the salted text, its salt drawn. */
    static String hashPassword(String plain, String salt, String bcryptSalt) {
        if (plain == null || plain.isEmpty()) {
            return null;
        }
        return BCrypt.hashpw(compatible(plain, salt), bcryptSalt);
    }

    /**
     * {@code hashPasswordCompatibility} (DataConversions.java:133-136): an account from before bcrypt keeps a salt, and its
     * passwords are {@code sha512(salt + md5(password))}, each digest lower-case hex of the platform charset's bytes
     * (DataConversions.java:85-110, :165-168); with no salt the password itself.
     */
    static String compatible(String password, String salt) {
        if (salt == null || salt.isEmpty()) {
            return password;
        }
        return hex("SHA-512", salt + hex("MD5", password));
    }

    private static String hex(String algorithm, String s) {
        try {
            byte[] digest = java.security.MessageDigest.getInstance(algorithm).digest(s.getBytes(java.nio.charset.Charset.defaultCharset()));
            return String.format("%0" + (digest.length << 1) + "x", new java.math.BigInteger(1, digest));
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * How far back the registration throttle counts: upstream's timeout of 1 "minutes" (CharacterCreateRequest.java:181,
     * :283) is made seconds (GameDatabase.java:404), and the query multiplies it by 60 again (MySqlGameDatabase.java:485).
     */
    private static final long REGISTRATION_WINDOW_SEC = 60 * 60;

    /** {@code bcryptTest}: the stored format's prefix at the work factor hashes are made with (DataConversions.java:41-42). */
    private static final String BCRYPT_PREFIX = "$2y$10$";
    private static final int BCRYPT_WORK_FACTOR = 10;

    /**
     * {@code CharacterCreateRequest.processInternal} for a custom client (CharacterCreateRequest.java:133-220):
     * each test answers with its code and closes the connection, a success with 0 and leaves it open. The
     * registration throttle counts the accounts made from the IP in the last {@link #REGISTRATION_WINDOW_SEC} of wall
     * time, as the reference stamps creation; 127.0.0.1 is never throttled unless localhost is restricted.
     */
    private void register(RegisterRequest r, Runnable done) {
        Session s = r.session();
        int refusal = -1;
        String username = r.username();
        if (!config.custom().wantPacketRegister()) {
            refusal = REGISTER_UNSUCCESSFUL;
        } else if (username.length() < 2 || username.length() > 12) {
            refusal = 7;
        } else if (RegisterRequest.disallowed(username, config.client().charNameCanContainMod(), config.client().charNameCanEqualGlobal())
                || AdminOnlyNames.holds(username) || addresses.operatorLocal(username)) {
            // A name only an Admin gives is answered as one not allowed, a deliberate deviation (design §2, D-admin-only-names);
            // so is one of operator_local_accounts, a deliberate deviation (design §2, D-public-clients).
            refusal = 8;
        } else if (r.password().length() < 4 || r.password().length() > 20) {
            refusal = 8;
        } else if (config.client().wantEmail() && !r.email().matches("[A-Z0-9a-z._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,4}")) {
            refusal = 6;
        }
        if (refusal < 0 && makingRefused(s, username, "registration")) {
            // The code a restricted localhost is answered (below).
            refusal = 5;
        }
        if (refusal >= 0) {
            registerAnswer(s, refusal, true);
            done.run();
            return;
        }
        String ip = s.connection.hostAddress();
        if (config.game().wantRegistrationLimit()) {
            boolean localhost = ip.equals("127.0.0.1");
            if (config.game().isLocalhostRestricted() && localhost) {
                registerAnswer(s, 5, true);
                done.run();
                return;
            }
            if (!localhost) {
                handoff.then(store.registeredSince(ip, world.wallTime() / 1000 - REGISTRATION_WINDOW_SEC), (count, e) -> {
                    if (e != null) {
                        registrationFailed(r, e, done);
                    } else if (count >= config.game().registrationLimitCount()) {
                        registerAnswer(s, 5, true);
                        done.run();
                    } else {
                        create(r, ip, done);
                    }
                });
                return;
            }
        }
        create(r, ip, done);
    }

    /** The name's test, then the account: its password hashed with a salt four draws on (bcrypt-salt, the name's hash). */
    private void create(RegisterRequest r, String ip, Runnable done) {
        Session s = r.session();
        String username = r.username();
        handoff.then(store.load(username), (found, e) -> {
            if (e != null) {
                registrationFailed(r, e, done);
                return;
            }
            if (found.isPresent()) {
                registerAnswer(s, 2, true);
                done.run();
                return;
            }
            makeAccount(username, r.password(), ip, (row, e2) -> {
                if (e2 != null) {
                    registrationFailed(r, e2, done);
                } else {
                    registerAnswer(s, 0, false);
                    done.run();
                }
            });
        });
    }

    /**
     * {@code createPlayer} with the password hashed (CharacterCreateRequest.java:201-203, :295-297): bcrypt with a salt four
     * draws on (bcrypt-salt, the name's hash), the hashing off the game thread live; the account index and the staff
     * index told before {@code then} runs with the row, or with the failure and nothing told.
     */
    private void makeAccount(String username, String password, String ip, java.util.function.BiConsumer<CharacterRow, Throwable> then) {
        String salt = BCrypt.gensalt(BCRYPT_WORK_FACTOR, world.streams.stream(Purpose.BCRYPT_SALT, usernameToHash(username)));
        handoff.then(Hashing.run(() -> BCrypt.hashpw(password, salt)), (hash, e) -> {
            if (e != null) {
                then.accept(null, e);
                return;
            }
            // The players table's defaults: group 10 at (216, 451), never logged in (core.sqlite:234-275).
            String made = recorded(ip);
            handoff.then(store.create(new NewCharacter(username, hash, made, "0.0.0.0", 10, 216, 451, world.wallTime() / 1000, 0,
                    skills.minLevels().clone(), skills.newXp())), (row, e2) -> {
                        if (e2 == null) {
                            accountWritten.accept(new fastrsc.server.social.Backbone.Account(username, "", 10));
                            characterMade.accept(row, made);
                        }
                        then.accept(row, e2);
                    });
        });
    }

    /**
     * {@code CharacterCreateRequest.processInternal} for an authentic client (CharacterCreateRequest.java:133-149): refused
     * UNSUCCESSFUL while {@code want_packet_register} is off, else {@code validateRegister} (:222-315), its tests in its
     * order after the account's read, whose failure is UNSUCCESSFUL as any later database failure is (:306-309): the
     * host's password guesses, its ban, a client to update, a full world, a name taken, a player of the name in the
     * world, the host's players against the world's limit as {@code ::setmaxplayersperip} leaves it (:264), a name not
     * allowed, the registrations from the host in the last hour, then the account.
     * The account's own ban (:268-276) is never met, a name with an account being taken already (:255). A name whose
     * hash is 0 and a blank password are refused UNSUCCESSFUL before any test,
     * a deliberate deviation (design §2, U163).
     */
    private void registerAuthentic(AuthenticRegisterRequest r, Runnable done) {
        if (!config.custom().wantPacketRegister()) {
            registerAnswer(r.session(), REGISTER_UNSUCCESSFUL, true);
            done.run();
            return;
        }
        String username = r.username();
        if (username.isEmpty() || r.password().isEmpty()) {
            authenticRegisterAnswer(r, REGISTER_UNSUCCESSFUL);
            done.run();
            return;
        }
        if (makingRefused(r.session(), username, "registration")) {
            // The code a restricted localhost is answered (below).
            authenticRegisterAnswer(r, IP_IN_USE);
            done.run();
            return;
        }
        String ip = r.session().connection.hostAddress();
        boolean admin = filter.isHostAdmin(ip);
        boolean localhost = ip.equals("127.0.0.1");
        handoff.then(store.load(username), (found, e) -> {
            if (e != null) {
                authenticRegistrationFailed(r, e, done);
                return;
            }
            int refusal = -1;
            if (filter.guessesExceeded(ip, admin)) {
                refusal = LOGIN_ATTEMPTS_EXCEEDED;
            } else if (filter.isHostIpBanned(ip) && !admin) {
                refusal = ACCOUNT_TEMP_DISABLED;
            } else if (r.version() != config.game().clientVersion() && !admin
                    && (r.version() > 10000 ? config.game().enforceCustomClientVersion() : config.custom().wantCustomSprites())) {
                refusal = CLIENT_UPDATED;
            } else if (online.count() >= config.game().maxPlayers() && !admin) {
                refusal = WORLD_IS_FULL;
            } else if (found.isPresent()) {
                refusal = INVALID_CREDENTIALS;
            } else if (online.online(usernameToHash(username))) {
                refusal = ACCOUNT_LOGGEDIN;
            } else if (config.game().isLocalhostRestricted() && localhost
                    || !localhost && playersOnIp.applyAsInt(ip) >= world.maxPlayersPerIp.getAsInt() && !admin) {
                refusal = IP_IN_USE;
            } else if (RegisterRequest.disallowed(username, config.client().charNameCanContainMod(),
                    config.client().charNameCanEqualGlobal()) || AdminOnlyNames.holds(username) || addresses.operatorLocal(username)) {
                // As the custom client's registration, a deliberate deviation (design §2, D-admin-only-names), and
                // a deliberate deviation (design §2, D-public-clients) for a name of operator_local_accounts.
                refusal = USERNAME_TAKEN_DISALLOWED;
            } else if (config.game().wantRegistrationLimit() && config.game().isLocalhostRestricted() && localhost) {
                refusal = LOGIN_ATTEMPTS_EXCEEDED;
            }
            if (refusal >= 0) {
                authenticRegisterAnswer(r, refusal);
                done.run();
            } else if (config.game().wantRegistrationLimit() && !localhost) {
                handoff.then(store.registeredSince(ip, world.wallTime() / 1000 - REGISTRATION_WINDOW_SEC), (count, e2) -> {
                    if (e2 != null) {
                        authenticRegistrationFailed(r, e2, done);
                    } else if (count >= config.game().registrationLimitCount()) {
                        // The closest code these clients know (CharacterCreateRequest.java:288).
                        authenticRegisterAnswer(r, LOGIN_ATTEMPTS_EXCEEDED);
                        done.run();
                    } else {
                        createAuthentic(r, ip, done);
                    }
                });
            } else {
                createAuthentic(r, ip, done);
            }
        });
    }

    private void createAuthentic(AuthenticRegisterRequest r, String ip, Runnable done) {
        makeAccount(r.username(), r.password(), ip, (row, e) -> {
            if (e != null) {
                authenticRegistrationFailed(r, e, done);
            } else {
                authenticRegisterAnswer(r, REGISTER_SUCCESSFUL);
                done.run();
            }
        });
    }

    /** {@code validateRegister}'s catch (CharacterCreateRequest.java:306-309). */
    private void authenticRegistrationFailed(AuthenticRegisterRequest r, Throwable e, Runnable done) {
        log.accept("Database Exception during validateRegister: " + cause(e));
        authenticRegisterAnswer(r, REGISTER_UNSUCCESSFUL);
        done.run();
    }

    /**
     * {@code validateRegister}'s code as the client is sent it (CharacterCreateRequest.java:142-148): past 204 as it is,
     * else what {@code translateNewToOld} makes of it when registering; the connection closed unless the byte sent is
     * REGISTER_SUCCESSFUL, so a client below 93, whose success is sent as 0, is closed on it too.
     */
    private void authenticRegisterAnswer(AuthenticRegisterRequest r, int response) {
        int code = registerCode(response, r.version());
        registerAnswer(r.session(), code, code != REGISTER_SUCCESSFUL);
    }

    /**
     * {@code translateNewToOld(response, version, true)} for a version of 204 or below (RegisterLoginResponse.java:29-119),
     * the response itself past it: from 93 a success stays 2 (:37-39) and a name not allowed, which the switch does not
     * name, is 100; below 93 a success is 0, a taken name 3, a player of the name or the host's players 4, a full world 2.
     */
    static int registerCode(int response, int version) {
        if (version > 204) {
            return response;
        }
        if (version < 93) {
            return retroCode(response);
        }
        return response == REGISTER_SUCCESSFUL ? REGISTER_SUCCESSFUL : legacyCode(response);
    }

    /** {@code CharacterCreateRequest.processInternal}'s catch: 5, and the connection closed (CharacterCreateRequest.java:214-218). */
    private void registrationFailed(RegisterRequest r, Throwable e, Runnable done) {
        log.accept("Error while registering " + r.username() + ": " + cause(e));
        registerAnswer(r.session(), 5, true);
        done.run();
    }

    private static void registerAnswer(Session s, int code, boolean close) {
        s.connection.write(new byte[] {(byte) code});
        if (close) {
            s.connection.close();
        }
    }

    /** {@code DataConversions.sanitizeUsername} (DataConversions.java:470-474). */
    static String sanitize(String username) {
        return Usernames.sanitize(username);
    }

    /**
     * The quest stages as {@code querySavePlayerQuests} writes them, in the stage map's key order
     * (GameDatabase.java:998-1011); they load back in that order, which rebuilds the same map.
     */
    private static Map<Integer, Integer> questsInMapOrder(Player p) {
        Map<Integer, Integer> out = new java.util.LinkedHashMap<>();
        for (int id : p.questIterationOrder()) {
            out.put(id, p.quests.get(id));
        }
        return out;
    }

    /** {@code DataConversions.usernameToHash}: base 37 over at most 12 characters (DataConversions.java:548-575). */
    public static long usernameToHash(String s) {
        s = s.toLowerCase();
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            b.append((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') ? c : ' ');
        }
        String t = b.toString().trim();
        if (t.length() > 12) {
            t = t.substring(0, 12);
        }
        long l = 0;
        for (int j = 0; j < t.length(); j++) {
            char c = t.charAt(j);
            l *= 37L;
            if (c >= 'a' && c <= 'z') {
                l += 1 + c - 97;
            } else if (c >= '0' && c <= '9') {
                l += 27 + c - 48;
            }
        }
        return l;
    }

    /**
     * {@code DataConversions.hashToUsername} (DataConversions.java:432-451): a letter after a space or at the
     * start in upper case, the rest lower; a negative hash is "invalid_name".
     */
    public static String hashToUsername(long l) {
        return Usernames.hashToUsername(l);
    }
}
