package fastrsc.server.net;

import fastrsc.server.social.StaffOrder;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.LongSupplier;

/**
 * {@code RSCPacketFilter}: the network's and the logins' limits per IP, their rates on game time (design §2: the reference's
 * lockstep patches read {@code getServer().now()} where upstream reads the wall clock, RSCPacketFilter.java:363-680),
 * a ban's or mute's end on wall time, which every world of a deployment reads alike. Game thread
 * only. A rate counts the events of its host or connection less than a second (password guesses five minutes) of game
 * time old; game time stands still within a tick, so every event between two ticks counts at the same instant.
 * {@code 127.0.0.1} and the hosts an admin logged in from are exempt where upstream exempts them.
 */
public final class PacketFilter {

    static final String LOCALHOST = "127.0.0.1";
    private static final long SECOND = 1000;
    private static final long FIVE_MINUTES = 5 * 60 * 1000;

    private final ServerConfig config;
    private final LongSupplier gameTime;
    private final LongSupplier wallTime;
    private final Consumer log;
    private final Map<String, ArrayDeque<Long>> connectionAttempts = new HashMap<>();
    private final Map<String, ArrayDeque<Long>> loginAttempts = new HashMap<>();
    private final Map<String, ArrayDeque<Long>> passwordAttempts = new HashMap<>();
    /** Each account's last wrong passwords, by its username hash, oldest first: at most {@link #ACCOUNT_GUESSES}. */
    private final Map<Long, ArrayDeque<Long>> accountGuesses = new HashMap<>();
    private final Map<Connection, Times> packets = new HashMap<>();
    private final Map<String, Integer> connectionCounts = new HashMap<>();
    /** {@code connections}: each host's connections as they registered, which only the idle clean reads and changes. */
    private final Map<String, List<Connection>> connections = new HashMap<>();
    /** The connections of the players online from a host, set by the server, for the idle clean. */
    public java.util.function.Function<String, Set<Connection>> loggedInConnections = host -> Set.of();
    /** Each change to a host's logged-in players, by how many: what a count across the realm's worlds follows. */
    public java.util.function.ObjIntConsumer<String> loggedInCounted = (host, delta) -> {};
    /**
     * {@code MAX_CONNECTIONS_PER_IP} and {@code MAX_CONNECTIONS_PER_SECOND} as they stand: fields of upstream's config
     * that {@code ::smcpi} and {@code ::smcps} set in play (Admins.java:405-427) and each new connection reads
     * (RSCPacketFilter.java:397-398), so the server hands over the world's; the config's until then.
     */
    public java.util.function.IntSupplier maxConnectionsPerIp;
    public java.util.function.IntSupplier maxConnectionsPerSecond;
    private final Set<String> adminHosts = new HashSet<>();
    /**
     * {@code public_clients_only}: a host not public is never IP banned or muted, as 127.0.0.1 never is, its sessions the
     * operator's own; a deliberate deviation (design §2, D-public-clients). Off unless the server sets it.
     */
    public boolean publicOnly;
    /** Until when (wall ms) each host is banned; -1 for good. */
    private final HashMap<String, Long> ipBans = new Holds();
    /** Until when (wall ms) each host is muted; -1 for good. */
    private final HashMap<String, Long> ipMutes = new Holds();
    /** The data root, upstream's working directory, where {@code ipbans.txt} and {@code ipmutes.txt} live. */
    private Path dataRoot;
    /** The deployment the world's IP bans and mutes are shared with; null for a world on its own, which keeps the files. */
    private Shared shared;
    /** With a deployment: its hosts banned, and muted, for good, as the store lists them, in place of the files' lines. */
    private final Set<String> listedBans = new java.util.LinkedHashSet<>();
    private final Set<String> listedMutes = new java.util.LinkedHashSet<>();
    /** With a deployment: the last version of each kind's changes this world holds, the store's order of their commits. */
    private long banVersion;
    private long muteVersion;
    private final Map<String, Set<Long>> loggedIn = new HashMap<>();

    /**
     * A deployment's side of the IP bans and mutes, a deliberate deviation (design §2, D-ip-sanctions-shared): upstream
     * keeps one world's in its memory and two files of its working directory (RSCPacketFilter.java:94-140, :198-323).
     */
    public interface Shared {
        /**
         * A ban or mute made, lifted or made for good on this world, a staff command's or the filter's own over a limit:
         * the store holds the host as {@code o} says and its list takes what {@code o.list()} says, and the change, with
         * the kind's version, goes to every world, this one among them. The world's own filter has the change already.
         */
        void changed(StaffOrder.IpSanctioned o);

        /** {@code clearAllIpBans}, {@code clearAllIpMutes} and the reloads on this world, as {@link #changed}. */
        void told(StaffOrder o);

        /** How the store holds the host's ban or mute ({@link fastrsc.server.persist.IpSanctionList#stored}), off the calling thread. */
        java.util.concurrent.CompletableFuture<Long> stored(boolean mute, String host);
    }

    /** Where the filter's lines go, as upstream's logger would write them. */
    public interface Consumer {
        void line(String s);
    }

    /**
     * @param gameTime the world's game time, ms, which the rate limits' windows count on
     * @param wallTime the world's wall time, ms, which a ban's or mute's end is
     */
    public PacketFilter(ServerConfig config, LongSupplier gameTime, LongSupplier wallTime, Consumer log) {
        this.config = config;
        this.maxConnectionsPerIp = () -> config.game().maxConnectionsPerIp();
        this.maxConnectionsPerSecond = () -> config.game().maxConnectionsPerSecond();
        this.gameTime = gameTime;
        this.wallTime = wallTime;
        this.log = log;
    }

    /**
     * {@code load} (RSCPacketFilter.java:89-92): {@code loadIpBans} then {@code loadIpMutes} from the data root, upstream's
     * working directory.
     */
    public void load(Path dataRoot) {
        this.dataRoot = dataRoot;
        loadIpBans();
        loadIpMutes();
    }

    /**
     * {@code load} for a world of a deployment: what every world holds, as the store has it, in place of the two files'
     * lines, a ban for a while until its stored end; the store's list kept for the reloads; and {@code shared} told of
     * every change from here on.
     */
    public void loadShared(fastrsc.server.persist.IpSanctionList.Held bans, fastrsc.server.persist.IpSanctionList.Held mutes,
            Shared shared) {
        this.shared = shared;
        take(bans, listedBans, ipBans, "banned IPs.");
        take(mutes, listedMutes, ipMutes, "muted IPs.");
        banVersion = bans.version();
        muteVersion = mutes.version();
    }

    private void take(fastrsc.server.persist.IpSanctionList.Held held, Set<String> listed, Map<String, Long> into, String loaded) {
        for (String host : held.list()) {
            listed.add(key(host));
        }
        held.held().forEach((host, until) -> into.merge(key(host), until, PacketFilter::longer));
        log.line("Loaded " + into.size() + " " + loaded);
    }

    /**
     * {@code loadIpBans} (RSCPacketFilter.java:94-116): each line of {@code ipbans.txt} a host banned for good. A missing
     * file is made, empty, and nothing more read; a failure is logged.
     */
    public void loadIpBans() {
        loadList(BAN_FILE, ipBans, "Created new IP bans file at ", "banned IPs.");
    }

    /** {@code loadIpMutes} (RSCPacketFilter.java:118-140): the same for {@code ipmutes.txt}, each line a host muted for good. */
    public void loadIpMutes() {
        loadList(MUTE_FILE, ipMutes, "Created new IP mutes file at ", "muted IPs.");
    }

    /**
     * {@code reloadIpBans} (RSCPacketFilter.java:142-147): the file's bans for good read again, in a deployment the
     * list's, on every world and in the store. Only the bans for good are forgotten before the read, and a timed ban
     * stays, so that a reload is no lift of one the staff member could not lift themselves (SanctionReach),
     * a deliberate deviation (design §2, D-sanction-reach).
     */
    public void reloadIpBans() {
        ipBans.values().removeIf(until -> until == -1L);
        loadIpBans();
        if (shared != null) {
            shared.told(new StaffOrder.IpSanctionsReloaded(false, 0));
        }
    }

    /** {@code reloadIpMutes} (RSCPacketFilter.java:149-154), as {@link #reloadIpBans}, a deliberate deviation (design §2, D-sanction-reach). */
    public void reloadIpMutes() {
        ipMutes.values().removeIf(until -> until == -1L);
        loadIpMutes();
        if (shared != null) {
            shared.told(new StaffOrder.IpSanctionsReloaded(true, 0));
        }
    }

    private static final String BAN_FILE = "ipbans.txt";
    private static final String BAN_TEMP_FILE = "ipbans.temp";
    private static final String MUTE_FILE = "ipmutes.txt";
    private static final String MUTE_TEMP_FILE = "ipmutes.temp";

    private void loadList(String name, Map<String, Long> into, String created, String loaded) {
        if (shared != null) {
            Set<String> listed = into == ipBans ? listedBans : listedMutes;
            for (String host : listed) {
                into.put(host, -1L);
            }
            log.line("Loaded " + listed.size() + " " + loaded);
            return;
        }
        Path file = dataRoot.resolve(name);
        try {
            // File.createNewFile: made only where none is.
            try {
                Files.createFile(file);
                log.line(created + file.toAbsolutePath());
                return;
            } catch (java.nio.file.FileAlreadyExistsException exists) {
                // read it below
            }
            int counter = 0;
            try (java.io.BufferedReader reader = Files.newBufferedReader(file, java.nio.charset.Charset.defaultCharset())) {
                for (String line; (line = reader.readLine()) != null; ) {
                    counter++;
                    into.put(key(line.trim()), -1L);
                }
            }
            log.line("Loaded " + counter + " " + loaded);
        } catch (IOException e) {
            log.line("could not read " + file + ": " + e);
        }
    }

    /**
     * {@code shouldAllowPacket} (RSCPacketFilter.java:344-377): the packet counted against its connection, then refused
     * while the host is banned (when {@code doIpBans}), or when the connection sent more than {@code max_packets_per_second}
     * in the last second, from a host no admin logged in from; with {@code doIpBans} that bans the host for
     * {@code network_flood_ip_ban_minutes}.
     */
    public boolean shouldAllowPacket(Connection c, String host, boolean doIpBans) {
        Times times = packets.get(c);
        if (times == null) {
            times = new Times();
            packets.put(c, times);
        }
        long now = gameTime.getAsLong();
        times.add(now);
        if (doIpBans && isHostIpBanned(host)) {
            return false;
        }
        int pps = times.recent(now, SECOND);
        boolean allow = isHostAdmin(host) || pps <= config.game().maxPacketsPerSecond();
        if (!allow) {
            log.line(host + " filtered for exceeding the PPS limit: " + pps + "/" + config.game().maxPacketsPerSecond());
            if (doIpBans) {
                floodBan(host, "packets per second limit");
            }
        }
        return allow;
    }

    /**
     * {@code shouldAllowConnection} (RSCPacketFilter.java:379-415): the connection counted, then refused while the host
     * is banned (when {@code doIpBans}), or while the host holds more than {@code max_connections_per_ip} or opened more
     * than {@code max_connections_per_second} in the last second, unless it is 127.0.0.1 or an admin's.
     */
    public boolean shouldAllowConnection(Connection c, String host, boolean doIpBans) {
        connections.computeIfAbsent(host, k -> new ArrayList<>()).add(c);
        connectionCounts.merge(host, 1, Integer::sum);
        connectionAttempts.computeIfAbsent(host, k -> new ArrayDeque<>()).add(gameTime.getAsLong());
        if (doIpBans && isHostIpBanned(host)) {
            return false;
        }
        int cps = recent(connectionAttempts.get(host), SECOND);
        int count = connectionCounts.getOrDefault(host, 0);
        boolean countExceeds = count > maxConnectionsPerIp.getAsInt();
        boolean rateExceeds = cps > maxConnectionsPerSecond.getAsInt();
        boolean allow = host.equals(LOCALHOST) || isHostAdmin(host) || !countExceeds && !rateExceeds;
        if (!allow) {
            if (rateExceeds) {
                log.line(host + " filtered for exceeding the connections per second limit: " + cps + "/"
                        + maxConnectionsPerSecond.getAsInt());
            }
            if (countExceeds) {
                log.line(host + " filtered for exceeding the connection count limit: " + count + "/" + maxConnectionsPerIp.getAsInt());
            }
            if (doIpBans) {
                floodBan(host, "connections per second or connection count limit");
            }
        }
        return allow;
    }

    /**
     * {@code RSCConnectionHandler.channelRegistered} (RSCConnectionHandler.java:125-133): a connection refused is closed
     * and its host banned for {@code network_flood_ip_ban_minutes}.
     */
    public boolean admit(Connection c, String host) {
        if (shouldAllowConnection(c, host, false)) {
            return true;
        }
        log.line("Channel register not allowed for IP " + host + ", temporarily banning IP and closing channel");
        floodBan(host, "not should allow connection");
        return false;
    }

    /**
     * {@code removeConnection} (RSCPacketFilter.java:500-517), as the connection unregisters. Its packet times go
     * too: a closed connection sends nothing more, so no count changes. A deliberate deviation (design §2, U9).
     */
    public void removeConnection(Connection c, String host) {
        List<Connection> held = connections.get(host);
        if (held != null) {
            held.remove(c);
            if (held.isEmpty()) {
                connections.remove(host);
            }
        }
        Integer count = connectionCounts.getOrDefault(host, 0);
        if (count > 1) {
            connectionCounts.put(host, count - 1);
        } else {
            connectionCounts.remove(host);
        }
        packets.remove(c);
    }

    /** A closed connection's packet times, taken by packets read before its close and handled after it: they go too (U9). */
    public void forget(Connection c) {
        packets.remove(c);
    }

    /**
     * Forgets the hosts whose attempts have all aged out of their windows; an empty list counts as none,
     * a deliberate deviation (design §2, U9).
     */
    public void sweep() {
        long t = gameTime.getAsLong();
        connectionAttempts.values().removeIf(times -> {
            times.removeIf(at -> t - at >= SECOND);
            return times.isEmpty();
        });
        loginAttempts.values().removeIf(times -> {
            times.removeIf(at -> t - at >= SECOND);
            return times.isEmpty();
        });
        passwordAttempts.values().removeIf(times -> {
            times.removeIf(at -> t - at >= FIVE_MINUTES);
            return times.isEmpty();
        });
        accountGuesses.values().removeIf(times -> {
            times.removeIf(at -> t - at >= FIVE_MINUTES);
            return times.isEmpty();
        });
        loginReads.values().removeIf(times -> {
            times.removeIf(at -> t - at >= SECOND);
            return times.isEmpty();
        });
        loggedIn.values().removeIf(Set::isEmpty);
    }

    /** The hosts the attempt lists hold, for a test. */
    int hostsHeld() {
        Set<String> hosts = new HashSet<>(connectionAttempts.keySet());
        hosts.addAll(loginAttempts.keySet());
        hosts.addAll(passwordAttempts.keySet());
        hosts.addAll(loginReads.keySet());
        hosts.addAll(loggedIn.keySet());
        return hosts.size();
    }

    /** The accounts whose wrong passwords are held, for a test. */
    int accountsHeld() {
        return accountGuesses.size();
    }

    /** The connections whose packet times are held, for a test. */
    public int connectionsHeld() {
        return packets.size();
    }

    /**
     * {@code removePlayerConnPacket} (RSCPacketFilter.java:466-476), as its player leaves the world: its test reads the
     * logged-in hosts by the connection's {@code remoteAddress().toString()}, "/host:port", which no host key ever is, so
     * the connection's packet times always go.
     */
    public void removePlayerConnection(Connection c) {
        packets.remove(c);
    }

    /**
     * {@code shouldAllowLogin} (RSCPacketFilter.java:417-432): the attempt counted, then refused while the host is banned
     * (when {@code doIpBans}), or when it tried more than {@code max_logins_per_second} in the last second, unless an
     * admin logged in from it.
     */
    public boolean shouldAllowLogin(String host, boolean doIpBans) {
        loginAttempts.computeIfAbsent(host, k -> new ArrayDeque<>()).add(gameTime.getAsLong());
        if (doIpBans && isHostIpBanned(host)) {
            return false;
        }
        return isHostAdmin(host) || recent(loginAttempts.get(host), SECOND) <= config.game().maxLoginsPerSecond();
    }

    /** {@code login_reads_per_second}: the login packets a host may have read in a second, 0 for any number. */
    public int loginReadsPerSecond;
    private final Map<String, ArrayDeque<Long>> loginReads = new HashMap<>();

    /**
     * Whether a login or registration packet from the host is read, its RSA blocks decrypted: not past
     * {@code login_reads_per_second}, or twice {@code max_logins_per_second} if that is more, in the last second, an IPv6
     * host's /64 counted as one; never for 127.0.0.1 or a host an admin logged in from,
     * a deliberate deviation (design §2, D-login-read-rate).
     */
    public boolean loginReadAllowed(String host) {
        if (loginReadsPerSecond <= 0 || host.equals(LOCALHOST) || isHostAdmin(host)) {
            return true;
        }
        ArrayDeque<Long> times = loginReads.computeIfAbsent(network(host), k -> new ArrayDeque<>());
        if (recent(times, SECOND) >= Math.max(loginReadsPerSecond, 2 * config.game().maxLoginsPerSecond())) {
            return false;
        }
        times.add(gameTime.getAsLong());
        return true;
    }

    /** An IPv4 host as it is, an IPv6 one as its first four groups, the /64 one holder is given. */
    static String network(String host) {
        if (host.indexOf(':') < 0) {
            return host;
        }
        String[] groups = host.split(":", 5);
        return groups.length < 5 ? host : String.join(":", groups[0], groups[1], groups[2], groups[3]) + "::/64";
    }

    /** {@code addPasswordAttempt}: a wrong password, or an unknown account, from {@code host}. */
    public void addPasswordAttempt(String host) {
        passwordAttempts.computeIfAbsent(host, k -> new ArrayDeque<>()).add(gameTime.getAsLong());
    }

    /** {@code getPasswordAttemptsCount}: the host's password guesses in the last five minutes. */
    public int passwordAttempts(String host) {
        return recent(passwordAttempts.get(host), FIVE_MINUTES);
    }

    /** Whether the host's guesses bar its logins (LoginRequest.java:208-210): never 127.0.0.1's, nor for an admin. */
    public boolean guessesExceeded(String host, boolean admin) {
        return !host.equals(LOCALHOST) && passwordAttempts(host) >= config.game().maxPasswordGuessesPerFiveMinutes() && !admin;
    }

    public boolean isHostAdmin(String host) {
        return adminHosts.contains(host);
    }

    /** No account's username hash, which {@link #guesses} is asked with for a login of no account. */
    public static final long NO_ACCOUNT = -1;
    /** The wrong passwords an account takes in five minutes before each next guess at it waits {@link #ACCOUNT_SPACING}. */
    static final int ACCOUNT_GUESSES = 10;
    static final long ACCOUNT_SPACING = 30 * SECOND;

    /**
     * A wrong password for the account of username hash {@code account}. Past {@link #ACCOUNT_GUESSES} of them in five
     * minutes, from any hosts, a password login of the account waits {@link #ACCOUNT_SPACING} from the last before it is
     * checked, refused with {@code LOGIN_ATTEMPTS_EXCEEDED} until then; a login from the host it last logged in from, from
     * 127.0.0.1 or from an admin's host never waits. A guesser that stops leaves the account open again 30 s on.
     * A deliberate deviation (design §2, D-account-guesses).
     */
    public void addAccountGuess(long account) {
        ArrayDeque<Long> times = accountGuesses.computeIfAbsent(account, k -> new ArrayDeque<>());
        times.add(gameTime.getAsLong());
        if (times.size() > ACCOUNT_GUESSES) {
            times.poll();
        }
    }

    /** What the guesses say of a password login from {@code host} of the account of username hash {@code account} now. */
    public Guesses guesses(String host, long account) {
        boolean exempt = host.equals(LOCALHOST) || isHostAdmin(host);
        boolean hostOver = !exempt && passwordAttempts(host) >= config.game().maxPasswordGuessesPerFiveMinutes();
        return new Guesses(host, hostOver, !exempt && accountWaits(account));
    }

    private boolean accountWaits(long account) {
        ArrayDeque<Long> times = accountGuesses.get(account);
        return times != null && recent(times, FIVE_MINUTES) >= ACCOUNT_GUESSES
                && gameTime.getAsLong() - times.peekLast() < ACCOUNT_SPACING;
    }

    /**
     * A password login's guesses as they stood, which hold no state of the filter's and so are read on any thread:
     * {@code hostOver} its host's guesses past {@code max_password_guesses_per_five_minutes}, which an admin's account
     * passes, and {@code accountWaits} its account's, which a login from the host the account last logged in from passes.
     */
    public record Guesses(String host, boolean hostOver, boolean accountWaits) {
        /** Whether they refuse the login of an account of an admin's group or not, last logged in from {@code home}. */
        public boolean refuse(boolean adminAccount, String home) {
            return hostOver && !adminAccount || accountWaits && !host.equals(home);
        }
    }

    /** {@code addAdminHost}: an admin logged in from the host with the right password (LoginRequest.java:276-278). */
    public void addAdminHost(String host) {
        adminHosts.add(host);
    }

    /** {@code isHostIpBanned}: banned until a wall time not yet passed, or for good; never an admin's host. */
    public boolean isHostIpBanned(String host) {
        if (isHostAdmin(host)) {
            return false;
        }
        Long until = ipBans.get(key(host));
        return until != null && (until >= wallTime.getAsLong() || until == -1);
    }

    /**
     * {@code ipBanHost} (RSCPacketFilter.java:198-259): never 127.0.0.1 nor an admin's host. A ban for good ({@code until}
     * -1) of a host not banned, or banned with 0, appends it to {@code ipbans.txt}; a lift (0) of a host banned with
     * anything but 0 writes the file again without it; each through {@code ipbans.temp} moved over the file, a failure
     * logged. Then the host is banned until {@code until} (wall ms), or its ban forgotten. A ban for good of a host
     * already banned for a while is appended too, unless the file has it, so a reload keeps it,
     * a deliberate deviation (design §2, D-sanction-reach).
     *
     * <p>In a deployment the store's list stands for the file, under the same two tests, the store holds the host as this
     * world does, and every other world takes the change: a deliberate deviation (design §2, D-ip-sanctions-shared).
     */
    public void ipBanHost(String host, long until, String reason) {
        if (isHostAdmin(host) || host.equals(LOCALHOST)) {
            log.line(until != 0 ? "Won't IP ban Afman " + host + ", would have been banned " + time(until) + " for " + reason
                    : "Won't un-IP ban Afman " + host + " for " + reason);
            return;
        }
        if (until != 0 && !ClientAddresses.relatable(host, publicOnly)) {
            log.line("Won't IP ban " + host + ", " + unsanctionable(host) + ", for " + reason);
            return;
        }
        host = key(host);
        StaffOrder.Listed list = rewrite(BAN_FILE, BAN_TEMP_FILE, ipBans, listedBans, host, until);
        log.line(until != 0 ? "IP Banned " + host + " " + time(until) + " for " + reason : "un-IP Banned " + host + " for " + reason);
        if (until == 0) {
            ipBans.remove(host);
        } else {
            ipBans.put(host, until);
        }
        if (shared != null) {
            shared.changed(new StaffOrder.IpSanctioned(false, host, until, list, 0, 0));
        }
    }

    /**
     * The filter's own ban of a host over a limit, for {@code network_flood_ip_ban_minutes} (RSCPacketFilter.java:372,
     * :413; RSCConnectionHandler.java:131), {@link #ipBanHost}'s: in a deployment every world's, as a staff command's is.
     */
    private void floodBan(String host, String reason) {
        if (!floodBanned(host)) {
            ipBanHost(host, wallTime.getAsLong() + floodBanMs(), reason);
        }
    }

    /** {@code ipMuteHost} (RSCPacketFilter.java:261-323): {@link #ipBanHost}'s rules over {@code ipmutes.txt}. */
    public void ipMuteHost(String host, long until, String reason) {
        if (isHostAdmin(host) || host.equals(LOCALHOST)) {
            log.line(until != 0 ? "Won't IP mute Afman " + host + ", would have been muted " + time(until) + " for " + reason
                    : "Won't un-IP mute Afman " + host + " for " + reason);
            return;
        }
        if (until != 0 && !ClientAddresses.relatable(host, publicOnly)) {
            log.line("Won't IP mute " + host + ", " + unsanctionable(host) + ", for " + reason);
            return;
        }
        host = key(host);
        StaffOrder.Listed list = rewrite(MUTE_FILE, MUTE_TEMP_FILE, ipMutes, listedMutes, host, until);
        log.line(until != 0 ? "IP Muted " + host + " " + time(until) + " for " + reason : "un-IP Muted " + host + " for " + reason);
        if (until == 0) {
            ipMutes.remove(host);
        } else {
            ipMutes.put(host, until);
        }
        if (shared != null) {
            shared.changed(new StaffOrder.IpSanctioned(true, host, until, list, 0, 0));
        }
    }

    /**
     * Why {@code host} is never banned or muted ({@link ClientAddresses#relatable}): it names no host, or, under
     * {@link #publicOnly}, it is not public, which only an operator-local account's session has:
     * a deliberate deviation (design §2, D-related-addresses).
     */
    private String unsanctionable(String host) {
        return ClientAddresses.relatable(host, false) ? "not a public address (public_clients_only)" : "an address that names no host";
    }

    /**
     * Whether an order of the kind, at {@code version}, is past every one this world holds, which it then holds: the
     * store's versions are its commits' order, so applying only later ones leaves every world at the kind's latest
     * change, whatever reached it first. An order with no version, an older jar's, is applied as it comes.
     */
    private boolean later(boolean mute, long version) {
        if (version == 0) {
            return true;
        }
        if (version <= (mute ? muteVersion : banVersion)) {
            return false;
        }
        if (mute) {
            muteVersion = version;
        } else {
            banVersion = version;
        }
        return true;
    }

    /**
     * A ban or mute, a staff command's or a filter's own, this world's too, once the store has it, at this world's tick
     * boundary: the host banned or muted here as the change left it, with no test of this world's admin hosts beyond the
     * one every read makes ({@link #isHostIpBanned}, {@link #isHostIpMuted}), and this world's copy of the deployment's
     * list following the store; nothing for a change of the kind this world holds a later one of. Whether it was applied.
     */
    public boolean sanctionedElsewhere(StaffOrder.IpSanctioned o) {
        if (!later(o.mute(), o.version())) {
            return false;
        }
        Set<String> listed = o.mute() ? listedMutes : listedBans;
        String host = key(o.host());
        switch (o.list()) {
            case ADDED -> listed.add(host);
            case REMOVED -> listed.remove(host);
            case UNTOUCHED -> {}
        }
        Map<String, Long> list = o.mute() ? ipMutes : ipBans;
        if (o.until() == 0) {
            list.remove(host);
        } else {
            list.put(host, o.until());
        }
        return true;
    }

    /**
     * A {@code clearAllIpBans} or {@code clearAllIpMutes}, this world's too, at this world's tick boundary, under
     * {@link #sanctionedElsewhere}'s order: a host change of the kind committed before it is cleared, one after it holds.
     */
    public void clearedElsewhere(StaffOrder.IpSanctionsCleared o) {
        if (later(o.mute(), o.version())) {
            (o.mute() ? ipMutes : ipBans).clear();
        }
    }

    /**
     * The host's ban ({@code mute} false) or mute for a staff command's reach test: -1 for good, 0 for none, else its end
     * in wall ms; in a deployment the later of this world's, as it is now, and the store's, read off the game thread, so a
     * hold made elsewhere counts before this world is told of it, and one made here before the store has it,
     * a deliberate deviation (design §2, D-sanction-reach).
     */
    public java.util.concurrent.CompletableFuture<Long> heldForReach(boolean mute, String host) {
        String key = key(host);
        long here = (mute ? ipMutes : ipBans).getOrDefault(key, 0L);
        return shared == null ? java.util.concurrent.CompletableFuture.completedFuture(here)
                : shared.stored(mute, key).thenApply(stored -> fastrsc.server.staff.SanctionReach.later(here, stored));
    }

    /**
     * A {@code reloadIpBans} or {@code reloadIpMutes}, this world's too, at this world's tick boundary: the holds for good
     * made the list's, the timed ones kept, a deliberate deviation (design §2, D-sanction-reach).
     */
    public void reloadedElsewhere(StaffOrder.IpSanctionsReloaded o) {
        if (!later(o.mute(), o.version())) {
            return;
        }
        boolean mute = o.mute();
        Map<String, Long> list = mute ? ipMutes : ipBans;
        list.values().removeIf(until -> until == -1L);
        for (String host : mute ? listedMutes : listedBans) {
            list.put(host, -1L);
        }
    }

    private static String time(long until) {
        return until == -1 ? "permanently" : "until " + until;
    }

    /**
     * The file's rewrite for a ban or mute for good or a lift, on the calling thread, and what it did to the list; in a
     * deployment this world's copy of the store's list changes in the file's place.
     */
    private StaffOrder.Listed rewrite(String name, String tempName, Map<String, Long> list, Set<String> listed, String host, long until) {
        Long held = list.get(host);
        Path file = dataRoot == null ? null : dataRoot.resolve(name);
        // A host held for a while and made for good is listed too, so a reload holds it still, a deliberate deviation (design §2, D-sanction-reach).
        boolean add = until == -1 && (held == null || held == 0 || !(shared != null ? listed.contains(host) : fileHas(file, host)));
        StaffOrder.Listed change = add ? StaffOrder.Listed.ADDED
                : until == 0 && held != null && held != 0 ? StaffOrder.Listed.REMOVED : StaffOrder.Listed.UNTOUCHED;
        if (shared != null) {
            switch (change) {
                case ADDED -> listed.add(host);
                case REMOVED -> listed.remove(host);
                case UNTOUCHED -> {}
            }
            return change;
        }
        Path temp = dataRoot.resolve(tempName);
        try {
            if (add) {
                Files.copy(file, temp, java.nio.file.StandardCopyOption.REPLACE_EXISTING);
                try (java.io.BufferedWriter writer = Files.newBufferedWriter(temp, StandardCharsets.UTF_8,
                        java.nio.file.StandardOpenOption.WRITE, java.nio.file.StandardOpenOption.APPEND)) {
                    writer.write(host);
                    writer.newLine();
                }
                Files.move(temp, file, java.nio.file.StandardCopyOption.ATOMIC_MOVE, java.nio.file.StandardCopyOption.REPLACE_EXISTING);
            } else if (until == 0 && held != null && held != 0) {
                try (java.io.BufferedReader reader = Files.newBufferedReader(file);
                        java.io.BufferedWriter writer = Files.newBufferedWriter(temp)) {
                    for (String line; (line = reader.readLine()) != null; ) {
                        if (!key(line.trim()).equals(host)) {
                            writer.write(line);
                            writer.newLine();
                        }
                    }
                }
                Files.move(temp, file, java.nio.file.StandardCopyOption.REPLACE_EXISTING, java.nio.file.StandardCopyOption.ATOMIC_MOVE);
            }
        } catch (IOException e) {
            log.line("could not rewrite " + file + ": " + e);
        }
        return change;
    }

    /** Whether a line of the list file is {@code host}, as a reload reads it; a file that cannot be read has none. */
    private boolean fileHas(Path file, String host) {
        try (java.util.stream.Stream<String> lines = Files.lines(file, StandardCharsets.UTF_8)) {
            return lines.anyMatch(line -> key(line.trim()).equals(host));
        } catch (IOException | java.io.UncheckedIOException e) {
            return false;
        }
    }

    /**
     * {@code clearAllIpBans} (RSCPacketFilter.java:716-727): every IP ban forgotten, {@code ipbans.txt} left as it is, so the
     * bans for good come back at the next reload or boot; how many there were. In a deployment every world forgets its
     * own and the store holds none, so a world that boots holds none either; the store's list stays for the reloads.
     */
    public int clearAllIpBans() {
        int size = ipBans.size();
        ipBans.clear();
        if (shared != null) {
            shared.told(new StaffOrder.IpSanctionsCleared(false, 0));
        }
        return size;
    }

    /** {@code clearAllIpMutes} (RSCPacketFilter.java:732-743): the same for the IP mutes. */
    public int clearAllIpMutes() {
        int size = ipMutes.size();
        ipMutes.clear();
        if (shared != null) {
            shared.told(new StaffOrder.IpSanctionsCleared(true, 0));
        }
        return size;
    }

    /**
     * {@code cleanIdleConnections(host)} (RSCPacketFilter.java:533-560): the host's connections that no player online from
     * it holds taken off its list, which nothing else reads (the connection counts are apart, :496-498); how many.
     */
    public int cleanIdleConnections(String host) {
        List<Connection> held = connections.get(host);
        if (held == null || held.isEmpty()) {
            return 0;
        }
        Set<Connection> online = loggedInConnections.apply(host);
        int before = held.size();
        held.removeIf(c -> !online.contains(c));
        return before - held.size();
    }

    /** {@code isHostIpMuted} (RSCPacketFilter.java:335-343): muted until a wall time not yet passed, or for good; never an admin's host. */
    public boolean isHostIpMuted(String host) {
        if (isHostAdmin(host)) {
            return false;
        }
        Long until = ipMutes.get(key(host));
        return until != null && (until >= wallTime.getAsLong() || until == -1);
    }

    /** {@code getIpBans}: the hosts banned and until when, the map itself as upstream hands it out. */
    public HashMap<String, Long> ipBans() {
        return ipBans;
    }

    /** {@code getIpMutes}: the hosts muted and until when, the map itself as upstream hands it out. */
    public HashMap<String, Long> ipMutes() {
        return ipMutes;
    }

    /** Until when (wall ms) {@code host} is muted, -1 for good; null for no mute: the mute its key holds ({@link #key}). */
    public Long ipMuteOf(String host) {
        return ipMutes.get(key(host));
    }

    /**
     * The key a host's ban or mute is held by: {@link ClientAddresses#sanctionKey}, an IPv6 address by its /56, so every
     * form of one address, and every /64 of one site, is one hold; text that does not read, trimmed.
     * A deliberate deviation (design §2, D-ipv6-sanction-prefix).
     */
    static String key(String host) {
        String k = ClientAddresses.sanctionKey(host);
        return k != null ? k : host.trim();
    }

    private static Long longer(Long a, Long b) {
        return a == -1L || b == -1L ? -1L : Math.max(a, b);
    }

    /**
     * A host's holds, each by its {@link #key}: whatever form of an address a caller looks one up, puts or removes by, a
     * staff command's typed one among them, is the key's.
     * A deliberate deviation (design §2, D-ipv6-sanction-prefix).
     */
    private static final class Holds extends HashMap<String, Long> {
        @Override
        public Long get(Object host) {
            return super.get(keyOf(host));
        }

        @Override
        public boolean containsKey(Object host) {
            return super.containsKey(keyOf(host));
        }

        @Override
        public Long getOrDefault(Object host, Long otherwise) {
            return super.getOrDefault(keyOf(host), otherwise);
        }

        @Override
        public Long remove(Object host) {
            return super.remove(keyOf(host));
        }

        @Override
        public Long put(String host, Long until) {
            return super.put(key(host), until);
        }

        @Override
        public Long merge(String host, Long until, java.util.function.BiFunction<? super Long, ? super Long, ? extends Long> f) {
            return super.merge(key(host), until, f);
        }

        private static Object keyOf(Object host) {
            return host instanceof String h ? key(h) : host;
        }
    }

    /** {@code getPlayersCount}: the players logged in from the host. */
    public int playersCount(String host) {
        Set<Long> s = loggedIn.get(host);
        return s == null ? 0 : s.size();
    }

    /** {@code addLoggedInPlayer}: a login validated (LoginRequest.java:289). */
    public void addLoggedInPlayer(String host, long usernameHash) {
        if (loggedIn.computeIfAbsent(host, k -> new HashSet<>()).add(usernameHash)) {
            loggedInCounted.accept(host, 1);
        }
    }

    /** {@code removeLoggedInPlayer}: a player left (PlayerSaveRequest.java:63, World.java:893). */
    public void removeLoggedInPlayer(String host, long usernameHash) {
        Set<Long> s = loggedIn.get(host);
        if (s != null && s.remove(usernameHash)) {
            loggedInCounted.accept(host, -1);
        }
    }

    /**
     * {@code recalculateLoggedInCounts} (RSCPacketFilter.java:744-774): each host's players dropped that {@code onlineFrom}
     * does not find online from it; the number of hosts any was dropped from.
     */
    public int recalculateLoggedIn(java.util.function.BiPredicate<Long, String> onlineFrom) {
        int fixed = 0;
        for (Map.Entry<String, Set<Long>> e : loggedIn.entrySet()) {
            int before = e.getValue().size();
            if (e.getValue().removeIf(h -> !onlineFrom.test(h, e.getKey()))) {
                fixed++;
                loggedInCounted.accept(e.getKey(), e.getValue().size() - before);
            }
        }
        return fixed;
    }

    /** The hosts banned now, for a test. */
    public List<String> bannedHosts() {
        List<String> out = new ArrayList<>();
        for (String h : ipBans.keySet()) {
            if (isHostIpBanned(h)) {
                out.add(h);
            }
        }
        return out;
    }

    private long floodBanMs() {
        return config.game().networkFloodIpBanMinutes() * 60L * 1000L;
    }

    /** {@code getConnectionsPerSecond} (reference RSCPacketFilter.java:624-644): the host's connections in the last second. */
    public int connectionsPerSecond(String host) {
        return recent(connectionAttempts.get(host), SECOND);
    }

    /** {@code getConnectionCount} (reference RSCPacketFilter.java:670-674): the host's connections open. */
    public int connectionCount(String host) {
        return connectionCounts.getOrDefault(host, 0);
    }

    /**
     * A connection's packet times, as {@link #recent} keeps a deque of them, unboxed: added in the order they come, so
     * while none comes before the one ahead of it, the ones to drop lead.
     */
    static final class Times {
        private long[] at = new long[16];
        private int head;
        private int size;
        private boolean ordered = true;

        void add(long t) {
            if (size == at.length) {
                long[] grown = new long[at.length * 2];
                for (int i = 0; i < size; i++) {
                    grown[i] = at[(head + i) & (at.length - 1)];
                }
                at = grown;
                head = 0;
            }
            if (size > 0 && t < at[(head + size - 1) & (at.length - 1)]) {
                ordered = false;
            }
            at[(head + size) & (at.length - 1)] = t;
            size++;
        }

        /** {@link #recent}: the times less than {@code window} ms before {@code now}; the older ones go. */
        int recent(long now, long window) {
            int mask = at.length - 1;
            if (ordered) {
                while (size > 0 && now - at[head] >= window) {
                    head = (head + 1) & mask;
                    size--;
                }
                return size;
            }
            int kept = 0;
            for (int i = 0; i < size; i++) {
                long t = at[(head + i) & mask];
                if (now - t < window) {
                    at[(head + kept) & mask] = t;
                    kept++;
                }
            }
            size = kept;
            ordered = true;
            for (int i = 1; i < size && ordered; i++) {
                ordered = at[(head + i) & mask] >= at[(head + i - 1) & mask];
            }
            return size;
        }
    }

    /** The events less than {@code window} ms old; the older ones go, as upstream's counts drop them. */
    private int recent(ArrayDeque<Long> times, long window) {
        if (times == null) {
            return 0;
        }
        long t = gameTime.getAsLong();
        times.removeIf(at -> t - at >= window);
        return times.size();
    }

    /**
     * Whether a flood's ban would add nothing: its host is banned already, for a while or for good, so its ban is
     * neither written again nor handed on to every world, nor a ban for good cut short.
     * A deliberate deviation (design §2, D-flood-ban-once).
     */
    private boolean floodBanned(String host) {
        return isHostIpBanned(host);
    }
}
