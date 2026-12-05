package fastrsc.server.ops;

import fastrsc.server.protocol.ClientProfile;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicIntegerArray;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicLongArray;
import java.util.function.Supplier;

/**
 * One world's numbers for the metrics endpoint. The game thread records a tick's duration and the players online once
 * a tick, and a login's answer, a save's completion, a join and a leave as each happens: an atomic add or a volatile
 * write each, none of which waits. The endpoint reads them on its own thread.
 */
public final class WorldMetrics implements Metrics.Source {

    /** A live tick's duration, in seconds: the 430 and 640 ms ticks among the bounds. */
    static final double[] TICK_BOUNDS = {0.005, 0.01, 0.025, 0.05, 0.1, 0.2, 0.32, 0.43, 0.64, 1, 2, 5};
    /** A save from the pass that asks for it to its completion on the game thread, in seconds. */
    static final double[] SAVE_BOUNDS = {0.002, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10, 30};

    /** How a save ended. */
    public enum Saved {
        WRITTEN, UNREACHABLE, SESSION_LOST, FAILED
    }

    /** Every world's metrics registered in this JVM, which a realm's totals are summed from. */
    private static final Set<WorldMetrics> REGISTERED = ConcurrentHashMap.newKeySet();

    private final String world;
    private final String realm;
    private final String name;
    private final String[] labels;
    private final Histogram ticks = new Histogram(TICK_BOUNDS);
    private final AtomicLong late = new AtomicLong();
    private final AtomicLong skipped = new AtomicLong();
    private volatile int online;
    private final AtomicIntegerArray families = new AtomicIntegerArray(ClientProfile.Family.values().length);
    private final AtomicLong logins = new AtomicLong();
    private final AtomicLongArray refusals = new AtomicLongArray(256);
    private volatile int loginQueue;
    private final Histogram saves = new Histogram(SAVE_BOUNDS);
    private final AtomicLongArray saveOutcomes = new AtomicLongArray(Saved.values().length);
    private volatile int savesWaiting;
    private volatile int savesFailing;
    private final AtomicLong notBuilt = new AtomicLong();
    private final AtomicLong unreachable = new AtomicLong();
    private final AtomicLong pluginExceptions = new AtomicLong();
    private final AtomicLong engineExceptions = new AtomicLong();
    /** The world's open connections, TCP then WebSocket; read at each scrape. */
    private volatile Supplier<int[]> connections = () -> new int[2];
    private volatile Supplier<fastrsc.server.net.BotTransport.LinkTotals> botLinks = () -> null;
    /** The audit log's lines, bytes and failed writes so far; read at each scrape. */
    private volatile Supplier<long[]> audit = () -> new long[3];

    /**
     * @param world the world's number, as its {@code world_number} has it
     * @param realm the realm whose rules it runs
     * @param name its {@code server_name}
     */
    public WorldMetrics(int world, String realm, String name) {
        this.world = Integer.toString(world);
        this.realm = realm;
        this.name = name;
        this.labels = Exposition.labels("world", this.world, "realm", realm);
    }

    public void audit(Supplier<long[]> counts) {
        audit = counts;
    }

    /** Shown at the endpoint from now on. */
    public void register() {
        REGISTERED.add(this);
        Metrics.add(this);
    }

    public void deregister() {
        Metrics.remove(this);
        REGISTERED.remove(this);
    }

    public String realm() {
        return realm;
    }

    // ---- recorded by the world ----

    /** A live tick ran for {@code nanos}. */
    public void tick(long nanos, int playersOnline) {
        ticks.record(nanos);
        online = playersOnline;
    }

    /** A live tick was late: the next one started more than a tenth of a tick after it was due ({@code LiveTicks}). */
    public void late() {
        late.incrementAndGet();
    }

    /** The live driver skipped {@code count} ticks it fell behind by. */
    public void skipped(long count) {
        skipped.addAndGet(count);
    }

    public long lateCount() {
        return late.get();
    }

    public long skippedCount() {
        return skipped.get();
    }

    public void joined(ClientProfile.Family family) {
        families.incrementAndGet(family.ordinal());
    }

    public void left(ClientProfile.Family family) {
        families.decrementAndGet(family.ordinal());
    }

    /** A login answered with {@code response}; {@code loads} when the player goes on to join. */
    public void loginAnswered(int response, boolean loads) {
        if (loads) {
            logins.incrementAndGet();
        } else {
            refusals.incrementAndGet(response & 0xFF);
        }
    }

    /** Logins waiting for the lane, and the one it runs. */
    public void loginQueue(int length) {
        loginQueue = length;
    }

    public void saved(long nanos, Saved outcome) {
        saves.record(nanos);
        saveOutcomes.incrementAndGet(outcome.ordinal());
    }

    /** Saves the database was out of reach for, to be written again. */
    public void savesWaiting(int count) {
        savesWaiting = count;
    }

    /** Characters whose save the store refused for a reason other than an outage, being asked again. */
    public void savesFailing(int count) {
        savesFailing = count;
    }

    public void notBuiltContained() {
        notBuilt.incrementAndGet();
    }

    /** A guard no caller should take ({@code Unreachable}) that was reached, contained. */
    public void unreachableContained() {
        unreachable.incrementAndGet();
    }

    public long unreachableCount() {
        return unreachable.get();
    }

    /** A content plugin or block that threw, logged and gone past as upstream's handler does. */
    public void pluginException() {
        pluginExceptions.incrementAndGet();
    }

    /** An engine event, a player's stage or a view update that threw, logged and gone past. */
    public void engineException() {
        engineExceptions.incrementAndGet();
    }

    public void connections(Supplier<int[]> tcpAndWebSocket) {
        this.connections = tcpAndWebSocket;
    }

    /** The bot transport's open links together. */
    public void botLinks(Supplier<fastrsc.server.net.BotTransport.LinkTotals> links) {
        this.botLinks = links;
    }

    // ---- read by the endpoint ----

    public int online() {
        return online;
    }

    public long ticks() {
        return ticks.count();
    }

    public long loginsAccepted() {
        return logins.get();
    }

    public long refusals(int code) {
        return refusals.get(code & 0xFF);
    }

    public long savedCount(Saved outcome) {
        return saveOutcomes.get(outcome.ordinal());
    }

    public long notBuiltCount() {
        return notBuilt.get();
    }

    public long pluginExceptions() {
        return pluginExceptions.get();
    }

    public long engineExceptions() {
        return engineExceptions.get();
    }

    @Override
    public void write(Exposition out) {
        out.gauge("fastrsc_world_info", "A world of this JVM: its number, realm and name.",
                Exposition.labels("world", world, "realm", realm, "name", name), 1);
        ticks.write(out, "fastrsc_tick_seconds", "Live ticks' durations on the game thread.", labels);
        out.counter("fastrsc_ticks_late_total", "Ticks after which the next started more than a tenth of a tick after it was due.", labels, late.get());
        out.counter("fastrsc_ticks_skipped_total", "Ticks skipped because the world fell whole ticks behind.", labels, skipped.get());
        out.gauge("fastrsc_players_online", "Players in the world list, as of the last tick.", labels, online);
        for (ClientProfile.Family f : ClientProfile.Family.values()) {
            int n = families.get(f.ordinal());
            if (n != 0) {
                out.gauge("fastrsc_players_by_family", "Players in the world list by client family.",
                        with("family", f.name().toLowerCase(java.util.Locale.ROOT)), n);
            }
        }
        int[] c = connections.get();
        out.gauge("fastrsc_connections", "Open connections, by transport.", with("transport", "tcp"), c[0]);
        out.gauge("fastrsc_connections", "Open connections, by transport.", with("transport", "websocket"), c[1]);
        fastrsc.server.net.BotTransport.LinkTotals l = botLinks.get();
        if (l != null) {
            out.gauge("fastrsc_bot_links", "Open bot transport links.", labels, l.links());
            out.gauge("fastrsc_bot_link_channels", "Channels on the open bot transport links.", labels, l.channels());
            out.gauge("fastrsc_bot_link_channels_max", "The most channels on one open bot transport link.", labels, l.channelsMax());
            out.gauge("fastrsc_bot_link_opens_in_flight", "Opens not yet answered on the open bot transport links.", labels, l.opensInFlight());
            out.gauge("fastrsc_bot_link_queue_peak_bytes", "The most any open bot transport link has had waiting to be written since it"
                    + " opened.", labels, l.queuePeakMax());
            out.gauge("fastrsc_bot_link_write_seconds_max", "The longest any open bot transport link's write under way has taken; 0 for"
                    + " none.", labels, l.writingNanosMax() / 1e9);
            out.gauge("fastrsc_bot_link_since_write_seconds_max", "The longest since any open bot transport link's last write ended.",
                    labels, l.sinceWriteNanosMax() / 1e9);
            out.counter("fastrsc_bot_link_read_bytes_total", "Bytes the bot transport's links have read.", labels, l.readBytes());
            out.counter("fastrsc_bot_link_written_bytes_total", "Bytes the bot transport's links have written, as sent.", labels,
                    l.writtenBytes());
        }
        out.counter("fastrsc_logins_total", "Logins answered with a success and loaded.", labels, logins.get());
        for (int code = 0; code < 256; code++) {
            long n = refusals.get(code);
            if (n != 0) {
                out.counter("fastrsc_login_refusals_total", "Logins refused, by the answer's code (upstream's LoginResponse).",
                        with("code", Integer.toString(code)), n);
            }
        }
        out.gauge("fastrsc_login_queue", "Logins waiting for the login lane, with the one it runs.", labels, loginQueue);
        saves.write(out, "fastrsc_save_seconds", "Saves from the pass that asks to their completion.", labels);
        for (Saved s : Saved.values()) {
            out.counter("fastrsc_saves_total", "Saves completed, by outcome.", with("outcome", s.name().toLowerCase(java.util.Locale.ROOT)),
                    saveOutcomes.get(s.ordinal()));
        }
        out.gauge("fastrsc_saves_waiting", "Saves the database was out of reach for, waiting to be written again.", labels, savesWaiting);
        out.gauge("fastrsc_saves_failing", "Characters whose save fails for a reason other than an outage, asked again: each is at its last"
                + " save until one goes through.", labels, savesFailing);
        long[] a = audit.get();
        out.counter("fastrsc_audit_lines_total", "Lines written to the world's audit log.", labels, a[0]);
        out.counter("fastrsc_audit_bytes_total", "Bytes written to the world's audit log, uncompressed.", labels, a[1]);
        out.counter("fastrsc_audit_write_failures_total", "Writes of the audit log that failed, each losing its lines.", labels, a[2]);
        out.counter("fastrsc_not_built_contained_total", "Actions that reached something fastrsc has not built, contained.", labels,
                notBuilt.get());
        out.counter("fastrsc_unreachable_contained_total", "Actions that reached a guard no caller should take, contained.", labels,
                unreachable.get());
        out.counter("fastrsc_exceptions_contained_total", "Exceptions logged and gone past, by where they were thrown.",
                with("kind", "plugin"), pluginExceptions.get());
        out.counter("fastrsc_exceptions_contained_total", "Exceptions logged and gone past, by where they were thrown.",
                with("kind", "engine"), engineExceptions.get());
    }

    /** Each realm's players across its worlds in this JVM. */
    static void writeRealms(Exposition out) {
        Map<String, Integer> online = new TreeMap<>();
        for (WorldMetrics w : REGISTERED) {
            online.merge(w.realm, w.online, Integer::sum);
        }
        online.forEach((realm, n) -> out.gauge("fastrsc_realm_players_online", "Players across the realm's worlds in this JVM.",
                Exposition.labels("realm", realm), n));
    }

    private String[] with(String key, String value) {
        return Exposition.labels("world", world, "realm", realm, key, value);
    }
}
