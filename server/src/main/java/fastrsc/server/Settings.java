package fastrsc.server;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.util.Optional;

/**
 * The settings fastrsc reads besides upstream's {@code ServerConfig}: the reference's lockstep and
 * embedded keys, the test capability that gates them, and where a world on its own keeps its characters.
 *
 * @param testCapability {@code test_capability}: the lockstep driver, {@code boot_seed} and
 *     {@code clock_origin}, the digest and dump, the embedded API and the test commands. Off unless set
 * @param lockstep {@code lockstep}: ticks only when the host asks, and both clocks count its ticks
 * @param digest {@code digest}: under the test capability, the world keeps its digest of each tick and what feeds it (the
 *     drawn streams, the scenery ledger); false for a host that never asks for it, which then ticks without that work.
 *     True unless set; set, it needs the test capability
 * @param npcSleep {@code npc_sleep}: an idle NPC far from every player sleeps, skipped by the NPC phases, and catches up
 *     on its idle walking when a player comes near ({@link fastrsc.server.npc.NpcAi#sleepPass}): for a world that only
 *     the players' surroundings matter in, the bot lab's. Off unless set; set, it needs the test capability
 * @param bootSeed {@code boot_seed}: the streams' key, before the world loads; empty for a secret key
 * @param clockOrigin {@code clock_origin}: the wall time at tick 0, epoch ms, a tick's length on each tick; empty for
 *     the host's clock, or in lockstep the boot's hour
 * @param durationTick {@code duration_tick}, else the game tick (reference ServerConfiguration.java:503); the reference's
 *     harness key, which upstream has none of, so a test capability
 * @param autoCreate {@code auto_create_accounts}: an unknown username gets an account at its first login, in
 *     group {@code auto_create_group_id} at ({@code auto_create_x}, {@code auto_create_y}) (reference
 *     ServerConfiguration.java:283-289, :745-748). A test capability
 * @param store where a world on its own keeps its characters, clans and auction house; empty for a world whose host
 *     makes its store
 * @param notBuilt {@code not_built}: {@code stop}, a "not built" refusal stops the tick, or {@code contain}, it is logged and
 *     only its action fails ({@link NotBuilt}). Unset, a world with the test capability stops, as tests and replays want
 *     the gap to show, and a live one contains
 * @param stopCountdownSeconds {@code stop_countdown_seconds}: a stop of the JVM (SIGTERM) runs upstream's update countdown of
 *     this many seconds first, its players shown {@code ::update}'s message, then the final saves; 0, the default, stops at
 *     once
 * @param gameLogs {@code game_logs}: the game log tables kept, by kind ({@code chat}, {@code private_messages},
 *     {@code trades}, {@code staff}, {@code generic}, {@code live_feed}, {@code reports}), comma-separated; {@code all},
 *     the default, keeps every one, {@code none} none
 * @param auditLog {@code audit_log}: the world keeps its audit log ({@link fastrsc.server.audit.AuditLog}) in
 *     {@code audit} under its log directory: the hand-overs between characters and the saves. On unless set to false
 * @param auditMovements {@code audit_movements}: the audit log also holds every change of an inventory, a bank or what
 *     is worn. Off unless set
 * @param worldFeed {@code world_feed} and its keys: the world's whole state for the map
 *     ({@link fastrsc.server.feed.FeedSettings})
 * @param rockRespawnPercent {@code rock_respawn_percent}: the share of its time, in percent, an emptied rock stays empty,
 *     rounded down, at least a tick; 100, the default, is Jagex's on a world at its tick (U235) and upstream's elsewhere.
 *     1 or more
 * @param respawnPopulation {@code respawn_population}: on a world at Jagex's tick an emptied rock's Jagex ticks (U235), a
 *     taken ground item's 2001 ticks (U239) and a killed NPC's Jagex ticks, for a type with them (U242), are cut by the
 *     world's players at the emptying, the take or the kill, × (this − players) / this rounded down, the players counted
 *     up to half of it; {@value #JAGEX_RESPAWN_POPULATION}, the default, the recordings', 0 for none. 0, or 2 or more
 * @param itemRespawnPercent {@code item_respawn_percent}: the share of its time, in percent, a taken world spawn stays gone,
 *     rounded down, at least a tick; 100, the default, is Jagex's on a world at its tick (U239) and upstream's elsewhere.
 *     1 or more
 * @param staffCommands the {@code staff_command_<name>} and {@code staff_auction_delete} switches, every one on unless set
 *     ({@link fastrsc.server.staff.StaffCommands})
 * @param sleepwords the {@code sleepword_} keys: how generated sleep words are made, checked and kept, upstream's unless set
 *     ({@link fastrsc.server.player.SleepwordSettings})
 * @param crash where a live world keeps its crash reports ({@link Crash})
 * @param inbound a live world's inbound log ({@link Inbound})
 * @param securityChangeSeconds {@code security_change_interval_seconds}: the fewest seconds of game time between two of a
 *     player's password changes asked for, and between two of its recovery questions changes, {@value #SECURITY_CHANGE_SECONDS}
 *     unless set, 0 for none; one of each waiting at a time whatever it is ({@link fastrsc.server.player.Packets},
 *     D-change-password-rate)
 * @param clientAddresses {@code trusted_proxies}, {@code client_address_headers} and {@code proxy_protocol}: whose word on a
 *     connection's client is taken; {@code public_clients_only} and {@code operator_local_accounts}: whether a session
 *     must have a public address, and the accounts that need none ({@link fastrsc.server.net.ClientAddresses}); none and
 *     any address unless set
 * @param wsServerPath {@code ws_server_path}: the request path the WebSocket port serves its upgrade on, any case;
 *     upstream's {@code /} unless set
 * @param wsOrigins {@code ws_origins}: the origins, {@code https://host[:port]} by spaces or commas, whose pages a
 *     browser's WebSocket is taken from; none, the default, for any, upstream's
 * @param auctionMaxListings {@code auction_max_listings}: the most auction house listings a seller may have at once,
 *     0 for any number, as upstream, unless set (D-auction-bounds)
 * @param auctionMaxListingsPerItem {@code auction_max_listings_per_item}: the most listings of one item id, noted or not,
 *     a seller may have at once, 0 for any number, as upstream, unless set (D-auction-bounds)
 * @param loginReadsPerSecond {@code login_reads_per_second}: the login and registration packets a host may have read, their
 *     RSA block decrypted, in a second, {@value #LOGIN_READS_PER_SECOND} unless set, 0 for any number (D-login-read-rate)
 * @param botTransport the {@code fastrsc_websocket} and {@code bot_transport_*} keys ({@link fastrsc.server.net.BotSettings}), off unless set
 * @param bindAddress {@code bind_address}: the one address, a literal, the world's game, WebSocket and bot transport ports
 *     listen on, {@code 127.0.0.1} for a world reached only through a proxy on the box; every interface, upstream's,
 *     unless set
 * @param passwordLogins {@code password_logins}: whether a login may open an account by its game password; false for a
 *     deployment whose players log in only by the website's login tokens, a launcher's session token or the bot
 *     transport, a login by anything else answered as a wrong password (D-password-logins). True, upstream's, unless set.
 *     A fastrsc link's login takes its session or browser token alone, whatever this is (D-bot-transport)
 * @param passwordChanges {@code password_changes}: whether a player may change its game password in game; false for a
 *     deployment whose players never log in by it. A player on a fastrsc link changes none whatever this is
 *     (D-password-changes). True, upstream's, unless set
 * @param accountRecovery {@code account_recovery}: whether accounts keep recovery questions and contact details and a
 *     forgotten password is recovered by them, as upstream; false for a deployment that recovers accounts some other
 *     way, which keeps none of them and recovers no password (D-security-details-unkept, D-no-recovery). True,
 *     upstream's, unless set
 * @param hostedEngineSocket {@code hosted_engine_socket}: the path of the Unix domain socket the hosted engine's links
 *     reach the JVM's worlds of the realm on (docs/hosted-engine.md), in a directory only the service's user can open;
 *     none unless set. A deliberate deviation (design §2, D-hosted-engine)
 * @param tokenJoinsPerTick {@code token_joins_per_tick}: the token logins a tick admits, in hosted seats' joins (D-bot-logins)
 * @param sessionsPerCharacter {@code sessions_per_character}: how many sessions one character may have on a world at
 *     once, a login of a character in the world here attaching while it has fewer; 1, upstream's one session, unless
 *     set. A deliberate deviation (design §2, D-attach)
 */
public record Settings(boolean testCapability, boolean lockstep, boolean digest, boolean npcSleep, Optional<Long> bootSeed, Optional<Long> clockOrigin, int durationTick,
        boolean autoCreate, int autoCreateGroup, int autoCreateX, int autoCreateY, Optional<Store> store, NotBuilt.Mode notBuilt,
        int stopCountdownSeconds, java.util.Set<fastrsc.server.persist.GameLogRow.Table> gameLogs, boolean auditLog,
        boolean auditMovements, fastrsc.server.feed.FeedSettings worldFeed, int rockRespawnPercent,
        int respawnPopulation, int itemRespawnPercent, fastrsc.server.staff.StaffCommands staffCommands,
        fastrsc.server.player.SleepwordSettings sleepwords, Crash crash, Inbound inbound,
        int securityChangeSeconds, fastrsc.server.net.ClientAddresses clientAddresses, String wsServerPath,
        java.util.List<String> wsOrigins, int auctionMaxListings, int auctionMaxListingsPerItem, int loginReadsPerSecond,
        fastrsc.server.net.BotSettings botTransport, Optional<java.net.InetAddress> bindAddress, boolean passwordLogins,
        boolean passwordChanges, boolean accountRecovery, Optional<String> hostedEngineSocket, int tokenJoinsPerTick,
        int sessionsPerCharacter) {

    /**
     * {@code token_joins_per_tick}'s default: the token logins (bot channels, hosted seats) a tick admits, counted in
     * hosted seats' joins, past {@code max_logins_per_server_per_tick}, which holds the password logins alone
     * (docs/bot-transport.md §5.1). A seat's join takes the game thread about 0.4 ms, so 160 are a tenth of a 640 ms tick.
     */
    public static final int TOKEN_JOINS_PER_TICK = 160;

    /**
     * Where a live world keeps its crash reports ({@link fastrsc.server.ops.CrashReports}).
     *
     * @param dir {@code crash_dir}: their directory; empty for {@code crashes} beside the world's log
     * @param capMb {@code crash_dir_cap_mb}: past this many MB of reports the oldest go; 256 unless set
     */
    public record Crash(Optional<java.nio.file.Path> dir, int capMb) {}

    /**
     * A live world's inbound log ({@link fastrsc.server.ops.InboundLog}).
     *
     * @param ringMb {@code inbound_ring_mb}: the ring of the last packets in memory, in MB; 32 unless set
     * @param logDir {@code inbound_log_dir}: where the log's segments go on disk; empty, the default, for none
     * @param logMb {@code inbound_log_mb}: the most the segments take on disk, in MB, the oldest deleted past it; 10240
     *     unless set
     */
    public record Inbound(int ringMb, Optional<java.nio.file.Path> logDir, long logMb) {}

    /**
     * {@code security_change_interval_seconds}' default: shorter than a player takes to type its passwords again after a
     * refusal, and than the explorer corpora's change after a wrong one (four ticks); one bcrypt a second a player at most.
     */
    public static final int SECURITY_CHANGE_SECONDS = 1;

    /** {@code auction_max_listings}' default: no bound, as upstream. */
    public static final int AUCTION_MAX_LISTINGS = 0;

    /** {@code login_reads_per_second}' default. */
    public static final int LOGIN_READS_PER_SECOND = 100;

    /**
     * {@code respawn_population}'s default, 1,000: the recordings' rocks, ground items and NPC respawns at their worlds'
     * labelled populations fit it, where Lost City's {@code ~scale_by_playercount} has 4,000 (player_count.rs2) (U235,
     * U242).
     */
    public static final int JAGEX_RESPAWN_POPULATION = 1000;

    /**
     * A world on its own's Postgres database, named as upstream's {@code db_host} and {@code db_name} name its own: a URL
     * would not survive a conf file, whose reader sets nothing for a value with two colons (YMLReader.java:50-81).
     *
     * @param host {@code store_host}, the server's host and port, {@code localhost:5432}
     * @param database {@code store_database}; with {@code store_scratch} the server's database the scratch one is made
     *     through, {@code postgres} unless set
     * @param scratch {@code store_scratch}: the world keeps its rows in a database of its own, made on the server as it
     *     boots and dropped at shutdown. A test capability: a live world keeps its rows across restarts
     * @param user {@code store_user}, by default {@code postgres}
     * @param passwordFile {@code store_password_file}: the file whose first line is the password; empty for none
     */
    public record Store(String host, String database, boolean scratch, String user, Optional<String> passwordFile) {

        /** The database's JDBC URL. */
        public String url() {
            return "jdbc:postgresql://" + host + "/" + database;
        }
    }

    /**
     * @param hostedStore the world's host makes its store ({@link WorldHost#hostsStore}): the world names no
     *     {@code store_host}
     */
    public static Settings read(ConfSettings raw, int gameTick, boolean hostedStore) {
        boolean test = bool(raw, "test_capability");
        boolean lockstep = bool(raw, "lockstep");
        Optional<Long> seed = raw.get("boot_seed").map(Long::valueOf);
        Optional<Long> origin = raw.get("clock_origin").map(Long::valueOf);
        Optional<Integer> durationTick = raw.get("duration_tick").map(Integer::parseInt);
        if (!test && (lockstep || seed.isPresent() || origin.isPresent() || durationTick.isPresent())) {
            throw new ConfigException("lockstep, boot_seed, clock_origin and duration_tick need test_capability");
        }
        if (!test && raw.get("digest").isPresent()) {
            throw new ConfigException("digest needs test_capability");
        }
        boolean digest = test && strictBool(raw, "digest", true);
        if (!test && raw.get("npc_sleep").isPresent()) {
            throw new ConfigException("npc_sleep needs test_capability");
        }
        boolean npcSleep = strictBool(raw, "npc_sleep");
        boolean autoCreate = bool(raw, "auto_create_accounts");
        if (autoCreate && !test) {
            throw new ConfigException("auto_create_accounts needs test_capability");
        }
        Optional<String> host = text(raw, "store_host");
        Optional<String> database = text(raw, "store_database");
        boolean scratch = bool(raw, "store_scratch");
        if (scratch && !test) {
            throw new ConfigException("store_scratch needs test_capability: a live world keeps its characters and auctions"
                    + " across restarts in the database its store_host and store_database name");
        }
        // The retired key is taken where it agrees with want_experience_cap, so a conf keeping it boots as before on
        // either jar; one that disagrees would boot other than its operator meant.
        Optional<String> retired = text(raw, "uncapped_experience");
        if (retired.isPresent() && !retired.get().equalsIgnoreCase(String.valueOf(!bool(raw, "want_experience_cap")))) {
            throw new ConfigException("uncapped_experience is gone: a realm without want_experience_cap holds experience uncapped"
                    + " (D-uncapped-experience); take the line out, and set want_experience_cap: false where it was true");
        }
        if (hostedStore && (host.isPresent() || database.isPresent() || scratch)) {
            throw new ConfigException("a world on its deployment's store names no store_host, store_database or store_scratch");
        }
        if (!hostedStore && (host.isEmpty() || database.isEmpty() && !scratch)) {
            throw new ConfigException("a world on its own needs a store_host and a store_database: the Postgres database it keeps"
                    + " its characters in");
        }
        Optional<Store> store = host.map(h -> new Store(h, database.orElse("postgres"), scratch, text(raw, "store_user").orElse("postgres"),
                text(raw, "store_password_file")));
        NotBuilt.Mode notBuilt = text(raw, "not_built").map(v -> switch (v.toLowerCase(java.util.Locale.ROOT)) {
            case "stop" -> NotBuilt.Mode.STOP;
            case "contain" -> NotBuilt.Mode.CONTAIN;
            default -> throw new ConfigException("not_built is stop or contain, not " + v);
        }).orElse(test ? NotBuilt.Mode.STOP : NotBuilt.Mode.CONTAIN);
        int stopCountdown = integer(raw, "stop_countdown_seconds", 0);
        if (stopCountdown < 0) {
            throw new ConfigException("stop_countdown_seconds is 0 or more, not " + stopCountdown);
        }
        int rockRespawnPercent = integer(raw, "rock_respawn_percent", 100);
        if (rockRespawnPercent < 1) {
            throw new ConfigException("rock_respawn_percent is 1 or more, not " + rockRespawnPercent);
        }
        int respawnPopulation = integer(raw, "respawn_population", JAGEX_RESPAWN_POPULATION);
        if (respawnPopulation < 0 || respawnPopulation == 1) {
            throw new ConfigException("respawn_population is 0, or 2 or more, not " + respawnPopulation);
        }
        int itemRespawnPercent = integer(raw, "item_respawn_percent", 100);
        if (itemRespawnPercent < 1) {
            throw new ConfigException("item_respawn_percent is 1 or more, not " + itemRespawnPercent);
        }
        int securityChangeSeconds = integer(raw, "security_change_interval_seconds", SECURITY_CHANGE_SECONDS);
        if (securityChangeSeconds < 0) {
            throw new ConfigException("security_change_interval_seconds is 0 or more, not " + securityChangeSeconds);
        }
        int auctionMaxListings = integer(raw, "auction_max_listings", AUCTION_MAX_LISTINGS);
        if (auctionMaxListings < 0) {
            throw new ConfigException("auction_max_listings is 0 or more, not " + auctionMaxListings);
        }
        int auctionMaxListingsPerItem = integer(raw, "auction_max_listings_per_item", 0);
        if (auctionMaxListingsPerItem < 0) {
            throw new ConfigException("auction_max_listings_per_item is 0 or more, not " + auctionMaxListingsPerItem);
        }
        int tokenJoinsPerTick = integer(raw, "token_joins_per_tick", TOKEN_JOINS_PER_TICK);
        if (tokenJoinsPerTick < 1) {
            throw new ConfigException("token_joins_per_tick is 1 or more, not " + tokenJoinsPerTick);
        }
        int sessionsPerCharacter = integer(raw, "sessions_per_character", 1);
        if (sessionsPerCharacter < 1) {
            throw new ConfigException("sessions_per_character is 1 or more, not " + sessionsPerCharacter);
        }
        int loginReadsPerSecond = integer(raw, "login_reads_per_second", LOGIN_READS_PER_SECOND);
        if (loginReadsPerSecond < 0) {
            throw new ConfigException("login_reads_per_second is 0 or more, not " + loginReadsPerSecond);
        }
        return new Settings(test, lockstep, digest, npcSleep, seed, origin, durationTick.orElse(gameTick), autoCreate,
                integer(raw, "auto_create_group_id", 1), integer(raw, "auto_create_x", 122), integer(raw, "auto_create_y", 647), store,
                notBuilt, stopCountdown, gameLogs(text(raw, "game_logs").orElse("all")),
                raw.get("audit_log").map(Boolean::parseBoolean).orElse(true), bool(raw, "audit_movements"),
                fastrsc.server.feed.FeedSettings.read(raw), rockRespawnPercent, respawnPopulation,
                itemRespawnPercent, fastrsc.server.staff.StaffCommands.read(raw), fastrsc.server.player.SleepwordSettings.read(raw),
                crash(raw), inbound(raw), securityChangeSeconds,
                fastrsc.server.net.ClientAddresses.read(raw), wsServerPath(raw), wsOrigins(raw), auctionMaxListings,
                auctionMaxListingsPerItem, loginReadsPerSecond, fastrsc.server.net.BotSettings.read(raw), bindAddress(raw),
                strictBool(raw, "password_logins", true), strictBool(raw, "password_changes", true),
                accountRecovery(raw), text(raw, "hosted_engine_socket"), tokenJoinsPerTick, sessionsPerCharacter);
    }

    /** {@code account_recovery} as {@link #read} takes it, for the operator's tools that read a world's conf without booting it. */
    public static boolean accountRecovery(ConfSettings raw) {
        return strictBool(raw, "account_recovery", true);
    }

    private static Optional<java.net.InetAddress> bindAddress(ConfSettings raw) {
        return text(raw, "bind_address").map(v -> {
            java.net.InetAddress a = fastrsc.server.net.ClientAddresses.literal(v);
            if (a == null) {
                throw new ConfigException("bind_address is an address literal, 127.0.0.1 or ::1, not " + v);
            }
            return a;
        });
    }

    private static Crash crash(ConfSettings raw) {
        int cap = integer(raw, "crash_dir_cap_mb", 256);
        if (cap < 1) {
            throw new ConfigException("crash_dir_cap_mb is 1 or more, not " + cap);
        }
        return new Crash(text(raw, "crash_dir").map(java.nio.file.Path::of), cap);
    }

    private static Inbound inbound(ConfSettings raw) {
        int ring = integer(raw, "inbound_ring_mb", 32);
        if (ring < 1 || ring > 2047) {
            throw new ConfigException("inbound_ring_mb is 1 to 2047, not " + ring);
        }
        long log = raw.get("inbound_log_mb").map(String::trim).map(Long::parseLong).orElse(10_240L);
        if (log < 64) {
            throw new ConfigException("inbound_log_mb is 64 or more, not " + log);
        }
        return new Inbound(ring, text(raw, "inbound_log_dir").map(java.nio.file.Path::of), log);
    }

    /**
     * {@code ws_server_path}: {@code /}, the default, or {@code /} and segments of unreserved characters, none empty, with
     * no query, escape or trailing {@code /}.
     */
    public static String wsServerPath(ConfSettings raw) {
        String path = text(raw, "ws_server_path").orElse("/");
        if (!path.equals("/") && !path.matches("(/[A-Za-z0-9._~-]+)+")) {
            throw new ConfigException("ws_server_path is / or /<segment>/..., letters, digits, . _ ~ and -, not " + path);
        }
        return path;
    }

    private static java.util.List<String> wsOrigins(ConfSettings raw) {
        java.util.List<String> out = new java.util.ArrayList<>();
        for (String o : text(raw, "ws_origins").orElse("").split("[\\s,]+")) {
            if (o.isEmpty()) {
                continue;
            }
            if (!o.matches("https?://[A-Za-z0-9.-]+(:[0-9]{1,5})?")) {
                throw new ConfigException("ws_origins lists origins, https://host or https://host:port, not " + o);
            }
            out.add(o);
        }
        return java.util.List.copyOf(out);
    }

    private static java.util.Set<fastrsc.server.persist.GameLogRow.Table> gameLogs(String value) {
        java.util.Set<fastrsc.server.persist.GameLogRow.Table> kept = java.util.EnumSet.noneOf(fastrsc.server.persist.GameLogRow.Table.class);
        for (String kind : value.split(",")) {
            String k = kind.trim().toLowerCase(java.util.Locale.ROOT);
            if (k.equals("all")) {
                kept.addAll(java.util.EnumSet.allOf(fastrsc.server.persist.GameLogRow.Table.class));
            } else if (!k.equals("none")) {
                java.util.Set<fastrsc.server.persist.GameLogRow.Table> t = fastrsc.server.persist.GameLogRow.Table.ofKind(k);
                if (t.isEmpty()) {
                    throw new ConfigException("game_logs names chat, private_messages, trades, staff, generic, live_feed, drops, reports,"
                            + " all or none, not " + kind.trim());
                }
                kept.addAll(t);
            }
        }
        return kept;
    }

    private static Optional<String> text(ConfSettings raw, String key) {
        return raw.get(key).map(String::trim).filter(v -> !v.isEmpty());
    }

    private static int integer(ConfSettings raw, String key, int otherwise) {
        return raw.get(key).map(Integer::parseInt).orElse(otherwise);
    }

    /** A key that is true or false, false unless set: any other value refuses the boot rather than reading as false. */
    private static boolean strictBool(ConfSettings raw, String key) {
        return strictBool(raw, key, false);
    }

    /** A key that is true or false, {@code otherwise} unless set: any other value refuses the boot. */
    private static boolean strictBool(ConfSettings raw, String key, boolean otherwise) {
        String v = text(raw, key).orElse(String.valueOf(otherwise)).toLowerCase(java.util.Locale.ROOT);
        if (!v.equals("true") && !v.equals("false")) {
            throw new ConfigException(key + " is true or false, not " + v);
        }
        return v.equals("true");
    }

    private static boolean bool(ConfSettings raw, String key) {
        return raw.get(key).map(Boolean::parseBoolean).orElse(false);
    }
}
