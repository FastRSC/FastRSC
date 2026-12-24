import fastrsc.backbone.Database;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.bus.PgBus;
import fastrsc.backbone.store.IpSanctions;
import fastrsc.backbone.store.LoginHistoryRows;
import fastrsc.backbone.store.WordLists;
import fastrsc.server.persist.IpSanctionList;
import fastrsc.server.persist.LoginHistory;
import fastrsc.server.player.WordFilter;
import fastrsc.server.player.WordFilter.Kind;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.social.StaffOrder.Listed;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.CompletableFuture;

/**
 * The Java store's side of rust/backbone/tests/store_rest_parity.rs, run on the server's jar against the Postgres the
 * test started: {@code seed <host:port> <user> <data root> <out>} makes a scratch database, fills it with the rows the
 * script needs ({@code store_rest_setup.sql}), and runs the script of {@code IpSanctions}', {@code WordLists}' and
 * {@code LoginHistoryRows}' calls on it, on Postgres's bus and on the memory bus, each answer a line of
 * {@code <out>/java.answers}; the Rust test runs the same script and compares the answers, every table's rows and the
 * statements each sent.
 */
public final class StoreRestParity {

    static final long NOW = 1_794_618_000_123L;
    static final int WORLD = 1;
    static final long INSTANCE = 7;

    final List<String> answers = new ArrayList<>();
    final String url;
    final String user;
    Database db;

    StoreRestParity(String url, String user) {
        this.url = url;
        this.user = user;
    }

    public static void main(String[] args) throws Exception {
        if (!args[0].equals("seed")) {
            throw new IllegalArgumentException(args[0]);
        }
        Database.Config scratch = Database.scratch(config(args[1], "postgres", args[2], "fastrsc rest parity"), "jrest");
        String database = scratch.url().substring(scratch.url().lastIndexOf('/') + 1);
        StoreRestParity p = new StoreRestParity("jdbc:postgresql://" + args[1] + "/" + database, args[2]);
        p.db = Database.open(scratch);
        p.run(Path.of(args[3]));
        p.db.close();
        Files.createDirectories(Path.of(args[4]));
        Files.write(Path.of(args[4]).resolve("java.answers"), p.answers);
        System.out.println("database " + database);
    }

    static Database.Config config(String host, String database, String user, String name) {
        return Database.Config.of("jdbc:postgresql://" + host + "/" + database, user, null, name).withPool(4);
    }

    // ---- the test's own connection, whose statements are not compared ----

    Connection test() throws Exception {
        Properties p = new Properties();
        p.setProperty("user", user);
        p.setProperty("ApplicationName", "fastrsc test");
        return DriverManager.getConnection(url, p);
    }

    void exec(String sql) throws Exception {
        try (Connection c = test(); Statement s = c.createStatement()) {
            s.execute(sql);
        }
    }

    long one(String sql) throws Exception {
        try (Connection c = test(); Statement s = c.createStatement(); ResultSet rs = s.executeQuery(sql)) {
            rs.next();
            return rs.getLong(1);
        }
    }

    // ---- the answers ----

    void say(String line) {
        answers.add(line);
    }

    void done(CompletableFuture<?> f) {
        try {
            f.join();
            say("ok");
        } catch (RuntimeException e) {
            say("error");
        }
    }

    void tx(Database.Work<String> work) {
        try {
            say(db.tx(work));
        } catch (Database.DatabaseException e) {
            Throwable t = e;
            while (t.getCause() != null && !(t instanceof java.sql.SQLException)) {
                t = t.getCause();
            }
            say("error " + (t instanceof java.sql.SQLException s ? s.getSQLState() : "-"));
        }
    }

    static String hex(byte[] b) {
        return HexFormat.of().formatHex(b);
    }

    static String message(Message m) {
        return "message " + m.from() + " " + m.instance() + " " + m.to() + " " + m.kind() + " " + hex(m.body());
    }

    static String held(IpSanctionList.Held h) {
        StringBuilder b = new StringBuilder("held " + h.version() + " [");
        h.held().forEach((k, v) -> b.append(b.charAt(b.length() - 1) == '[' ? "" : ",").append(k).append('=').append(v));
        return b.append("] [").append(String.join(",", h.list())).append(']').toString();
    }

    static String held(Map<String, Long> m) {
        StringBuilder b = new StringBuilder("[");
        m.forEach((k, v) -> b.append(b.length() == 1 ? "" : ",").append(k).append('=').append(v));
        return b.append(']').toString();
    }

    static String sanctioned(StaffOrder.IpSanctioned o) {
        return "sanctioned " + o.mute() + " " + o.host() + " " + o.until() + " " + o.list() + " " + o.version() + " " + o.world();
    }

    static String stored(WordFilter.Stored s) {
        return "words " + s.version() + " [" + String.join("|", s.words()) + "]";
    }

    void arrived(Endpoint reader) {
        for (Endpoint.Delivery d : reader.arrived()) {
            if (d instanceof Endpoint.Delivery.Received r) {
                say("got " + message(r.message()).substring("message ".length()));
            } else {
                say("got " + d);
            }
        }
    }

    static StaffOrder.IpSanctioned ban(boolean mute, String host, long until, Listed list) {
        return new StaffOrder.IpSanctioned(mute, host, until, list, 0, 0);
    }

    static final LoginHistory.Client CLIENT = new LoginHistory.Client("::ffff:10.1.2.3", 50_123, true, true, "Mozilla/5.0",
            "https://example.org", "203.0.113.9", "custom", 10010, true, 42L, "maphash");
    static final LoginHistory.Client BARE = new LoginHistory.Client("not an address", 1, false, null, null, null, null, null, 177,
            false, null, null);
    static final LoginHistory.Client SIX = new LoginHistory.Client("[2001:db8::7]", 443, true, false, "agent\0nul", null, null,
            "authentic", 235, false, null, null);

    static LoginHistory.Snapshot at(int x) {
        return new LoginHistory.Snapshot(x, 648, 3, 27, 100L, 5_000L, 90_000L);
    }

    void run(Path root) throws Exception {
        exec(Files.readString(Path.of(System.getProperty("setup"))));
        PgBus pg = new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofSeconds(1));
        Endpoint pgEnd = pg.join(WORLD, INSTANCE);

        // ---- IpSanctions on Postgres's bus ----
        try (IpSanctions ips = new IpSanctions(db, pgEnd, WORLD)) {
            say(held(ips.held(false, NOW)));
            done(ips.change(ban(false, "10.0.0.2", -1, Listed.ADDED)));
            done(ips.change(ban(false, "10.0.0.1", -1, Listed.ADDED)));
            done(ips.change(ban(true, "10.0.0.1", -1, Listed.ADDED)));
            done(ips.change(ban(false, "10.0.0.9", -1, Listed.ADDED)));
            done(ips.change(ban(false, "10.0.0.9", 0, Listed.REMOVED)));
            done(ips.change(ban(false, "10.0.0.3", NOW + 60_000, Listed.UNTOUCHED)));
            done(ips.change(ban(false, "10.0.0.4", NOW + 60_000, Listed.UNTOUCHED)));
            done(ips.change(ban(false, "10.0.0.4", -1, Listed.UNTOUCHED)));
            done(ips.change(ban(false, "10.0.0.8", NOW + 5_000, Listed.ADDED)));
            say(held(ips.held(false, NOW)));
            say(held(ips.held(true, NOW)));
            for (String host : List.of("10.0.0.2", "10.0.0.3", "10.0.0.9", "10.0.0.8")) {
                say("stored " + ips.stored(false, host).join());
            }
            say("stored " + ips.stored(true, "10.0.0.1").join());
            say(held(ips.held(false, NOW + 60_001)));
            done(ips.cleared(false));
            say(held(ips.held(false, NOW)));
            done(ips.change(ban(false, "10.0.0.5", NOW + 30_000, Listed.UNTOUCHED)));
            done(ips.change(ban(false, "10.0.0.1", NOW + 30_000, Listed.UNTOUCHED)));
            done(ips.reloaded(false));
            say(held(ips.held(false, NOW)));
            done(ips.reloaded(true));
            done(ips.cleared(true));
            say(held(ips.held(true, NOW)));

            tx(c -> sanctioned(IpSanctions.set(c, false, "10.0.0.6", -1, 0)));
            tx(c -> sanctioned(IpSanctions.set(c, false, "10.0.0.6", -1, 0)));
            tx(c -> sanctioned(IpSanctions.set(c, false, "10.0.0.6", 0, 0)));
            tx(c -> sanctioned(IpSanctions.set(c, true, "10.0.0.7", NOW + 1, 3)));
            tx(c -> sanctioned(IpSanctions.set(c, false, "10.0.0.5", -1, 0)));
            tx(c -> sanctioned(IpSanctions.set(c, false, "10.0.0.5", 0, 0)));
            tx(c -> sanctioned(IpSanctions.set(c, false, "10.0.0.11", 0, 0)));
            tx(c -> held(IpSanctions.holding(c, false, NOW)) + " " + held(IpSanctions.holding(c, false, NOW + 30_001)));
            tx(c -> String.join(",", IpSanctions.list(c, true)) + " " + IpSanctions.add(c, true, "x") + " " + IpSanctions.add(c, true, "x")
                    + " " + IpSanctions.remove(c, true, "x") + " " + IpSanctions.remove(c, true, "x"));
            tx(c -> {
                IpSanctions.hold(c, true, "y", NOW);
                IpSanctions.hold(c, true, "y", -1);
                String a = held(IpSanctions.held(c, true, NOW));
                IpSanctions.hold(c, true, "y", 0);
                return a + " " + held(IpSanctions.held(c, true, NOW));
            });
            say(message(IpSanctions.order(new StaffOrder.IpSanctionsCleared(true, 5))));
            say(message(IpSanctions.order(ban(false, "2001:db8::1", NOW, Listed.REMOVED))));

            List<String> lines = new ArrayList<>();
            ips.importFiles(root.resolve("empty"), lines::add);
            ips.importFiles(root, lines::add);
            ips.importFiles(root, lines::add);
            lines.forEach(l -> say("log " + l));
            say(held(ips.held(false, NOW)));
            say(held(ips.held(true, NOW)));
        }

        // ---- IpSanctions on the memory bus ----
        MemoryBus memory = new MemoryBus(Endpoint.Mode.LIVE);
        Endpoint reader = memory.join(2, 1);
        try (IpSanctions ips = new IpSanctions(db, memory.join(WORLD, INSTANCE), WORLD)) {
            done(ips.change(ban(true, "10.1.1.1", -1, Listed.ADDED)));
            done(ips.cleared(true));
            done(ips.reloaded(true));
            done(ips.change(ban(false, "10.1.1.2", NOW + 1, Listed.UNTOUCHED)));
            arrived(reader);
            exec("CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused at commit'; END $$");
            exec("CREATE CONSTRAINT TRIGGER refuse AFTER INSERT OR UPDATE ON ip_sanctions DEFERRABLE INITIALLY DEFERRED"
                    + " FOR EACH ROW EXECUTE FUNCTION refuse()");
            done(ips.change(ban(false, "10.1.1.3", -1, Listed.ADDED)));
            exec("DROP TRIGGER refuse ON ip_sanctions");
            arrived(reader);
            say(held(ips.held(false, NOW)));
        }

        // ---- WordLists on Postgres's bus ----
        try (WordLists words = new WordLists(db, pgEnd, WORLD)) {
            say(stored(words.held(Kind.BAD)));
            done(words.change(Kind.BAD, List.of(), List.of("foo"), "mod one"));
            done(words.change(Kind.BAD, List.of(), List.of("bar", "foo"), "mod one"));
            done(words.change(Kind.BAD, List.of("foo"), List.of(), "mod one"));
            done(words.change(Kind.BAD, List.of("nope"), List.of(), "mod one"));
            done(words.change(Kind.ALERT, List.of(), List.of("\"ex\\act\"", "tab\there\u0001"), null));
            done(words.change(Kind.GOOD, List.of(), List.of("Mod One"), "Mod One"));
            for (Kind k : Kind.values()) {
                say(stored(words.held(k)));
            }
            long modOne = one("SELECT id FROM accounts WHERE username = 'Mod One'");
            long modUser = one("SELECT user_id FROM accounts WHERE username = 'Mod One'");
            tx(c -> {
                WordLists.change(c, 0, Kind.GOOD, List.of("Mod One"), List.of("x1"), "op", modOne, Map.of("session", "s1", "address", "10.0.0.1"));
                WordLists.change(c, 0, Kind.GOOD, List.of(), List.of("x2"), "op", null, Map.of());
                WordLists.change(c, 0, Kind.GOOD, List.of(), List.of("x3"), "web", null, modUser, Map.of("session", "abc"));
                return String.join("|", WordLists.words(c, Kind.GOOD)) + " " + WordLists.bump(c, Kind.GOOD);
            });
            say(message(WordLists.order(new StaffOrder.FilterWordsChanged(Kind.BAD, List.of("a"), List.of("b", "c"), 9, 2))));

            List<String> lines = new ArrayList<>();
            words.importFiles(root.resolve("empty"), lines::add);
            words.importFiles(root, lines::add);
            words.importFiles(root, lines::add);
            lines.forEach(l -> say("log " + l));
            for (Kind k : Kind.values()) {
                WordFilter.Stored s = words.held(k);
                say(stored(new WordFilter.Stored(s.words().size() > 20 ? s.words().subList(0, 20) : s.words(), s.version())) + " " + s.words().size());
            }
        }

        // ---- WordLists on the memory bus ----
        try (WordLists words = new WordLists(db, memory.join(WORLD, INSTANCE), WORLD)) {
            done(words.change(Kind.GOOD, List.of("x2"), List.of("y"), "mod one"));
            done(words.change(Kind.GOOD, List.of(), List.of(), null));
            arrived(reader);
        }

        // ---- LoginHistoryRows ----
        short realm = (short) one("SELECT id FROM realms WHERE name = 'radium'");
        long alice = one("SELECT id FROM characters WHERE account_id = (SELECT id FROM accounts WHERE username = 'Alice')");
        LoginHistory.Session s1 = new LoginHistory.Session(1, 1_000_000);
        LoginHistory.Session s2 = new LoginHistory.Session(2, 2_000_000);
        LoginHistory.Session s3 = new LoginHistory.Session(3, 3_000_000);
        write(realm, List.of(new LoginHistory.OpenRow(s1, alice, "Alice", CLIENT, false, 64, at(120)),
                new LoginHistory.CloseRow(s1, 1_060_000, LoginHistory.End.LOGOUT, null, at(121)),
                new LoginHistory.OpenRow(s2, alice, "Alice", CLIENT, true, 64, at(121)),
                new LoginHistory.RefusedRow(1_500_000, "ALICE", alice, CLIENT, false, 3),
                new LoginHistory.RefusedRow(1_600_000, "nobody\0", 0, BARE, false, 7),
                new LoginHistory.RefusedRow(1_700_000, "mod one", 0, SIX, true, 99)));
        write(realm, List.of(new LoginHistory.OpenRow(s1, alice, "Alice", CLIENT, false, 64, at(120))));
        write(realm, List.of(new LoginHistory.CloseRow(s2, 1_999_000, LoginHistory.End.CONNECTION_LOST, "detail\0", null),
                new LoginHistory.CloseRow(new LoginHistory.Session(9, 9), 10, LoginHistory.End.KICKED, null, at(1))));
        write(realm, List.of(new LoginHistory.OpenRow(new LoginHistory.Session(4, 4_000_000), 999_999, "Gone", BARE, false, 64, null)));
        write(realm, List.of(new LoginHistory.CloseRow(s3, 3_500_000, LoginHistory.End.IDLE, "early", null),
                new LoginHistory.OpenRow(s3, alice, "First", CLIENT, false, 64, null),
                new LoginHistory.RefusedRow(3_100_000, "a", 0, SIX, false, 0),
                new LoginHistory.OpenRow(s3, alice, "Second", SIX, true, 25, at(5)),
                new LoginHistory.CloseRow(s3, 2_900_000, LoginHistory.End.SERVER_STOP, null, at(6)),
                new LoginHistory.RefusedRow(3_200_000, "b", alice, BARE, false, 24),
                new LoginHistory.CloseRow(s3, 3_600_000, LoginHistory.End.ERROR, "last", at(7)),
                new LoginHistory.RefusedRow(3_300_000, "c", 0, CLIENT, true, 14)));
        write(realm, List.of(new LoginHistory.RefusedRow(4_000_000, "no ip", 0, new LoginHistory.Client(null, 1, false, null, null, null,
                null, null, 1, false, null, null), false, 3)));
        for (String ip : Arrays.asList("::ffff:10.1.2.3", "2001:db8::1", "fe80::1%eth0", "[2001:db8::1]", "localhost", "", null,
                "1.2.3", "16909060", "010.1.2.3", "1.2.3.4.5", "256.1.1.1", "1.2.65535", "::1.2.3.4", "::ffff:1.2.3", "[[::1]]",
                "1:2:3:4:5:6:7:8:9", "::", "1::", "1:::2", "0x7f.0.0.1", "\uff11.2.3.4", "1.2.3.4%x", "[", "[]", "::ffff:0a01:0203",
                "1:2:3:4:5:6:1.2.3.4", "1:2:3:4:5:6:7:1.2.3.4", ":1::2", "1::2:", "00001::", "ABCD::EF", "%eth0", "1.2.3.4]")) {
            say("net " + ip + " " + LoginHistoryRows.net(ip));
        }
    }

    void write(short realm, List<LoginHistory.Row> rows) {
        tx(c -> {
            LoginHistoryRows.write(c, WORLD, realm, INSTANCE, rows);
            return "ok";
        });
    }
}
