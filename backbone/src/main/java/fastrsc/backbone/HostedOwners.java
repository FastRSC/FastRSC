package fastrsc.backbone;

import fastrsc.backbone.admin.HostedBots;
import fastrsc.server.net.MapLinks;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;
import org.postgresql.PGConnection;

/**
 * The realm's hosted bots as their owners' open pages watch them (docs/hosted-engine.md §13): each page's login's bots of
 * the realm, read when it starts watching and again at each ring of the owners' doorbell ({@code fastrsc_hosted_owner},
 * V41__hosted_owner_notify.sql) for its user, which any change of one of the user's bots or files rings, and sent to it
 * whole: {@code {"bots": [bot], "running"}}, as {@code /api/me/hosted} answers, of the realm alone. A lost connection is
 * listened on again, and every page sent its bots afresh, since a ring may have gone unheard meanwhile.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public final class HostedOwners implements MapLinks.Owners, AutoCloseable {

    static final String CHANNEL = "fastrsc_hosted_owner";

    /** A page's watch: the names of its login's characters, lowercased, its user's ids, and where its bots go. */
    private static final class Watch {
        final Set<String> names;
        final Consumer<Object> to;
        volatile long[] users = new long[0];
        volatile boolean stopped;
        /** The rings not yet answered by a read begun after them: one read at a time, the last one read last. */
        final java.util.concurrent.atomic.AtomicInteger due = new java.util.concurrent.atomic.AtomicInteger();

        Watch(Set<String> names, Consumer<Object> to) {
            this.names = names;
            this.to = to;
        }
    }

    private final Database db;
    private final short realm;
    private final Consumer<String> log;
    /** The watches of each user. */
    private final Map<Long, Set<Watch>> byUser = new ConcurrentHashMap<>();
    /** Where each watch's reads run, in turn for each, off the links' threads. */
    private final ExecutorService reads = Executors.newVirtualThreadPerTaskExecutor();
    private final Thread reader;
    private volatile boolean closed;

    private HostedOwners(Database db, short realm, Consumer<String> log) {
        this.db = db;
        this.realm = realm;
        this.log = log;
        this.reader = Thread.ofPlatform().daemon().name("hosted owners " + realm).unstarted(this::read);
    }

    /** The owners' watch of realm {@code realm}'s bots, listening. */
    public static HostedOwners start(Database db, short realm, Consumer<String> log) {
        HostedOwners o = new HostedOwners(db, realm, log);
        o.reader.start();
        return o;
    }

    @Override
    public Runnable watch(List<String> characters, Consumer<Object> to) {
        Set<String> names = new HashSet<>();
        for (String c : characters) {
            names.add(c.toLowerCase(Locale.ROOT));
        }
        Watch w = new Watch(Set.copyOf(names), to);
        reads.execute(() -> start(w));
        return () -> stop(w);
    }

    /** {@code w}'s users found, it kept under each, and its bots sent. */
    private void start(Watch w) {
        try {
            long[] users = db.snapshot(c -> users(c, w.names));
            synchronized (w) {
                if (w.stopped) {
                    return;
                }
                w.users = users;
                for (long u : users) {
                    byUser.compute(u, (k, s) -> {
                        Set<Watch> kept = s == null ? ConcurrentHashMap.newKeySet() : s;
                        kept.add(w);
                        return kept;
                    });
                }
            }
        } catch (RuntimeException e) {
            log.accept("hosted owners: a page's bots not read: " + e);
            return;
        }
        due(w);
    }

    private void stop(Watch w) {
        synchronized (w) {
            w.stopped = true;
            for (long u : w.users) {
                byUser.computeIfPresent(u, (k, s) -> {
                    s.remove(w);
                    return s.isEmpty() ? null : s;
                });
            }
        }
    }

    /** The users whose accounts of the realm are named in {@code names}. */
    private long[] users(Connection c, Set<String> names) throws SQLException {
        if (names.isEmpty()) {
            return new long[0];
        }
        try (PreparedStatement p = c.prepareStatement("SELECT DISTINCT a.user_id FROM accounts a JOIN characters ch ON ch.account_id = a.id"
                + " WHERE ch.realm = ? AND lower(a.username) = ANY(?) AND a.user_id IS NOT NULL ORDER BY a.user_id")) {
            p.setShort(1, realm);
            p.setArray(2, c.createArrayOf("text", names.toArray()));
            List<Long> out = new ArrayList<>();
            try (ResultSet r = p.executeQuery()) {
                while (r.next()) {
                    out.add(r.getLong(1));
                }
            }
            return out.stream().mapToLong(Long::longValue).toArray();
        }
    }

    /** {@code w} sent its bots as they stand after its rings so far, on a thread of its own unless one sends already. */
    private void due(Watch w) {
        if (w.due.getAndIncrement() == 0) {
            reads.execute(() -> drain(w));
        }
    }

    /** {@code w} sent its bots, read again while rings came during the read. */
    private void drain(Watch w) {
        int n;
        do {
            n = w.due.get();
            try {
                send(w);
            } catch (RuntimeException e) {
                log.accept("hosted owners: bots not sent: " + e);
            }
        } while (w.due.addAndGet(-n) > 0);
    }

    /** {@code w} sent its bots as they stand. */
    private void send(Watch w) {
        if (w.stopped) {
            return;
        }
        Map<String, Object> d = db.snapshot(c -> {
            List<HostedBots.Bot> bots = new ArrayList<>();
            long running = 0;
            for (long u : w.users) {
                bots.addAll(HostedBots.list(c, u, realm, w.names));
                running += HostedBots.running(c, u);
            }
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("bots", bots);
            o.put("running", running);
            return o;
        });
        w.to.accept(d);
    }

    /** The watches of {@code users} sent their bots, off the reader's thread. */
    private void rung(Set<Long> users) {
        Set<Watch> rung = new HashSet<>();
        for (long u : users) {
            Set<Watch> s = byUser.get(u);
            if (s != null) {
                rung.addAll(s);
            }
        }
        for (Watch w : rung) {
            due(w);
        }
    }

    private void read() {
        long backoff = 100;
        boolean again = false;
        while (!closed) {
            try (Connection c = db.dedicated("hosted owners")) {
                try (Statement s = c.createStatement()) {
                    s.execute("LISTEN " + CHANNEL);
                }
                PGConnection pg = c.unwrap(PGConnection.class);
                backoff = 100;
                if (again) {
                    rung(Set.copyOf(byUser.keySet()));
                }
                again = true;
                while (!closed) {
                    var got = pg.getNotifications(1_000);
                    if (got == null || got.length == 0) {
                        continue;
                    }
                    Set<Long> users = new HashSet<>();
                    for (var n : got) {
                        try {
                            users.add(Long.parseLong(n.getParameter()));
                        } catch (NumberFormatException e) {
                            log.accept("hosted owners: a ring of no user: " + n.getParameter());
                        }
                    }
                    rung(users);
                }
            } catch (SQLException | RuntimeException e) {
                if (closed) {
                    return;
                }
                log.accept("hosted owners: listening again after " + e);
                try {
                    Thread.sleep(backoff);
                } catch (InterruptedException ie) {
                    return;
                }
                backoff = Math.min(5_000, backoff * 2);
            }
        }
    }

    @Override
    public void close() {
        closed = true;
        reader.interrupt();
        reads.shutdownNow();
    }
}
