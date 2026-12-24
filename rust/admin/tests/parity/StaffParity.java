import fastrsc.backbone.Database;
import fastrsc.backbone.admin.LoginHistoryReads;
import fastrsc.backbone.admin.LoginHistoryReads.Filter;
import fastrsc.backbone.admin.LoginHistoryReads.Range;
import fastrsc.backbone.admin.Order;
import fastrsc.backbone.admin.StaffRuleRows;
import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StaffRules.Capability;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.Callable;

/**
 * The Java side of rust/admin/tests/staff_parity.rs, run on the server's jar against the Postgres the test started:
 * {@code seed <host:port> <user> <setup.sql> <out>} makes a scratch database, migrates it, fills it with
 * {@code staff_setup.sql} on a connection of the test's own, and runs the script of {@code StaffRuleRows}' and
 * {@code LoginHistoryReads}' calls on it, each answer a line of {@code <out>/java.answers}; the Rust test runs the same
 * script and compares the answers, every table's rows and the statements each sent.
 */
public final class StaffParity {

    final List<String> answers = new ArrayList<>();
    final String url;
    final String user;
    Database db;
    Method write;

    StaffParity(String url, String user) {
        this.url = url;
        this.user = user;
    }

    public static void main(String[] args) throws Exception {
        if (!args[0].equals("seed")) {
            throw new IllegalArgumentException(args[0]);
        }
        Database.Config scratch = Database.scratch(config(args[1], "postgres", args[2], "fastrsc staff parity"), "jstaff");
        String database = scratch.url().substring(scratch.url().lastIndexOf('/') + 1);
        StaffParity p = new StaffParity("jdbc:postgresql://" + args[1] + "/" + database, args[2]);
        p.db = Database.open(scratch);
        p.exec(Files.readString(Path.of(args[3])));
        p.run();
        p.db.close();
        Files.createDirectories(Path.of(args[4]));
        Files.write(Path.of(args[4]).resolve("java.answers"), p.answers);
        System.out.println("database " + database);
    }

    static Database.Config config(String host, String database, String user, String name) {
        return Database.Config.of("jdbc:postgresql://" + host + "/" + database, user, null, name).withPool(4);
    }

    /** {@code sql} on a connection of the test's own, whose statements are not compared. */
    void exec(String sql) throws Exception {
        Properties p = new Properties();
        p.setProperty("user", user);
        p.setProperty("ApplicationName", "fastrsc test");
        try (Connection c = DriverManager.getConnection(url, p); Statement s = c.createStatement()) {
            s.execute(sql);
        }
    }

    String json(Object o) throws Exception {
        return (String) write.invoke(null, o);
    }

    /** One answer: what {@code call} gave, or what it threw. */
    void say(String what, Callable<String> call) {
        String out;
        try {
            out = call.call();
        } catch (Throwable t) {
            Throwable e = t instanceof InvocationTargetException i ? i.getCause() : t;
            out = "! " + e.getClass().getSimpleName() + ": " + e.getMessage();
        }
        answers.add(what + " " + out);
    }

    String page(LoginHistoryReads.Page p) throws Exception {
        Map<String, Object> m = new LinkedHashMap<>();
        m.put("items", p.items());
        m.put("next", p.next());
        return json(m);
    }

    static String rules(StaffRules r) {
        StringBuilder b = new StringBuilder();
        for (Capability c : Capability.values()) {
            b.append(c.key()).append('=').append(r.minGroup(c)).append(' ');
        }
        return b.toString().strip();
    }

    void run() throws Exception {
        Class<?> json = Class.forName("fastrsc.backbone.admin.Json");
        write = json.getDeclaredMethod("write", Object.class);
        write.setAccessible(true);

        // ---- StaffRuleRows ----
        say("rules", () -> rules(StaffRuleRows.read(db)));
        say("set see_private 2", () -> {
            StaffRuleRows.set(db, Capability.SEE_PRIVATE, StaffRules.SUPER_MOD);
            return rules(StaffRuleRows.read(db));
        });
        say("set see_private 5", () -> {
            StaffRuleRows.set(db, Capability.SEE_PRIVATE, StaffRules.DEV);
            return "set";
        });
        say("set audit_all 1", () -> {
            StaffRuleRows.set(db, Capability.AUDIT_ALL, StaffRules.ADMIN);
            return rules(StaffRuleRows.read(db));
        });
        say("set see_private 1", () -> {
            StaffRuleRows.set(db, Capability.SEE_PRIVATE, StaffRules.ADMIN);
            return rules(StaffRuleRows.read(db));
        });
        exec("INSERT INTO staff_rules VALUES ('see_ips', 2)");
        say("rules with an unknown capability", () -> rules(StaffRuleRows.read(db)));
        exec("DELETE FROM staff_rules WHERE capability = 'see_ips'; UPDATE staff_rules SET min_group = 3 WHERE capability = 'audit_all'");
        say("rules with a row written by hand", () -> rules(StaffRuleRows.read(db)));
        exec("DELETE FROM staff_rules");
        say("rules", () -> rules(StaffRuleRows.read(db)));

        // ---- LoginHistoryReads ----
        LoginHistoryReads h = new LoginHistoryReads(db);
        Method sessions = method("sessions", Filter.class, String.class, int.class, boolean.class);
        Method userSessions = method("userSessions", long.class, Order.Sorted.class, String.class, int.class, boolean.class);
        Method characterSessions = method("characterSessions", long.class, Order.Sorted.class, String.class, int.class, boolean.class);
        Method online = method("online", long.class, Integer.class, String.class, int.class, boolean.class);
        Method refusals = method("refusals", String.class, Range.class, Long.class, Long.class, String.class, int.class, boolean.class);
        Method addressesOf = method("addressesOf", String.class, Long.class, Long.class, int.class);
        Method accountsOn = method("accountsOn", Range.class, Long.class, Long.class, int.class);
        long pat = userOf("Pat");
        long zed = userOf("Zed");

        List<Object[]> filters = List.of(
                new Object[] {"none", new Filter(null, null, null, null, null, null, null)},
                new Object[] {"account Pat", new Filter(null, "Pat", null, null, null, null, null)},
                new Object[] {"account PAT", new Filter(null, "PAT", null, null, null, null, null)},
                new Object[] {"account nobody", new Filter(null, "nobody", null, null, null, null, null)},
                new Object[] {"character 12", new Filter(12L, null, null, null, null, null, null)},
                new Object[] {"user Zed", new Filter(null, null, null, null, null, null, zed)},
                new Object[] {"ip 10.0.0.5", new Filter(null, null, Range.of("10.0.0.5"), null, null, null, null)},
                new Object[] {"ip 10.0.0.50", new Filter(null, null, Range.of("10.0.0.50"), null, null, null, null)},
                new Object[] {"ip 10.0.0.0/24", new Filter(null, null, Range.of("10.0.0.0/24"), null, null, null, null)},
                new Object[] {"ip 10.0.0.99/24", new Filter(null, null, Range.of("10.0.0.99/24"), null, null, null, null)},
                new Object[] {"ip 2001:db8:1:2::/64", new Filter(null, null, Range.of("2001:db8:1:2::/64"), null, null, null, null)},
                new Object[] {"ip 2001:db8:1::/48", new Filter(null, null, Range.of("2001:db8:1::/48"), null, null, null, null)},
                new Object[] {"ip ::ffff:10.0.0.9", new Filter(null, null, Range.of("::ffff:10.0.0.9"), null, null, null, null)},
                new Object[] {"account Pat world 2", new Filter(null, "Pat", null, 2, null, null, null)},
                new Object[] {"account Pat 2000 to 7000", new Filter(null, "Pat", null, null, 2000L, 7000L, null)},
                new Object[] {"every filter", new Filter(11L, "pat", Range.of("10.0.0.0/8"), 2, 0L, 10_000L, pat)});
        for (Object[] f : filters) {
            for (boolean admin : new boolean[] {true, false}) {
                say("sessions " + f[0] + " " + admin, () -> page((LoginHistoryReads.Page) sessions.invoke(h, f[1], null, 50, admin)));
            }
        }
        Filter all = new Filter(null, null, null, null, null, null, null);
        // Every page of every session, two a page, by the cursor each gives.
        String next = null;
        do {
            String before = next;
            LoginHistoryReads.Page p = (LoginHistoryReads.Page) sessions.invoke(h, all, before, 2, true);
            answers.add("sessions page " + before + " " + page(p));
            next = p.next();
        } while (next != null);
        for (String bad : new String[] {"x", "1:2", "1:2:3:4", "1:2:x", "", ":::", "1:2:3 ", "+1:-2:3", "99999999999999999999:1:1"}) {
            say("sessions before " + bad, () -> page((LoginHistoryReads.Page) sessions.invoke(h, all, bad, 2, true)));
        }
        for (int limit : new int[] {1, 7, 8, 9}) {
            say("sessions limit " + limit, () -> page((LoginHistoryReads.Page) sessions.invoke(h, all, null, limit, false)));
        }

        for (long at : new long[] {0, 1000, 3000, 3500, 4000, 7000, 9000, 20_000}) {
            for (Integer world : new Integer[] {null, 1, 2}) {
                say("online " + at + " " + world, () -> page((LoginHistoryReads.Page) online.invoke(h, at, world, null, 50, false)));
            }
        }
        next = null;
        do {
            String before = next;
            LoginHistoryReads.Page p = (LoginHistoryReads.Page) online.invoke(h, 3000L, null, before, 1, true);
            answers.add("online page " + before + " " + page(p));
            next = p.next();
        } while (next != null);
        say("online before x", () -> page((LoginHistoryReads.Page) online.invoke(h, 3000L, null, "x", 1, true)));

        Object[][] refused = {
            {"all", null, null, null, null},
            {"name pat", "pat", null, null, null},
            {"name PAT", "PAT", null, null, null},
            {"name nobody", "nobody", null, null, null},
            {"ip 10.9.9.10", null, Range.of("10.9.9.10"), null, null},
            {"ip 10.9.9.0/24", null, Range.of("10.9.9.0/24"), null, null},
            {"ip 2001:db8::/32", null, Range.of("2001:db8::/32"), null, null},
            {"from 8500", null, null, 8500L, null},
            {"to 8500", null, null, null, 8500L},
            {"everything", "pat", Range.of("::/16"), 0L, 100_000L}};
        for (Object[] r : refused) {
            for (boolean admin : new boolean[] {true, false}) {
                say("refusals " + r[0] + " " + admin,
                        () -> page((LoginHistoryReads.Page) refusals.invoke(h, r[1], r[2], r[3], r[4], null, 50, admin)));
            }
        }
        next = null;
        do {
            String before = next;
            LoginHistoryReads.Page p = (LoginHistoryReads.Page) refusals.invoke(h, null, null, null, null, before, 1, true);
            answers.add("refusals page " + before + " " + page(p));
            next = p.next();
        } while (next != null);
        for (String bad : new String[] {"x", "1:2:3", "8500", "8500:x"}) {
            say("refusals before " + bad, () -> page((LoginHistoryReads.Page) refusals.invoke(h, null, null, null, null, bad, 1, true)));
        }

        for (Object[] a : new Object[][] {{"Pat", null, null, 50}, {"pat", 2000L, 7000L, 50}, {"Pat", null, null, 1}, {"Mo", null, null, 50},
                {"Ada", null, null, 50}, {"nobody", null, null, 50}}) {
            say("addresses " + a[0] + " " + a[1] + " " + a[2] + " " + a[3], () -> json(addressesOf.invoke(h, a[0], a[1], a[2], a[3])));
        }
        for (Object[] a : new Object[][] {{"10.0.0.0/24", null, null, 50}, {"10.0.0.0/24", 1000L, 2000L, 50}, {"10.0.0.0/24", null, null, 1},
                {"2001:db8::/32", null, null, 50}, {"10.0.0.5", null, null, 50}, {"::ffff:10.0.0.9", null, null, 50},
                {"::/16", null, null, 50}}) {
            say("accounts on " + a[0] + " " + a[1] + " " + a[2] + " " + a[3],
                    () -> json(accountsOn.invoke(h, Range.of((String) a[0]), a[1], a[2], a[3])));
        }

        // Every order of a user's and of a character's sessions, each way, every page of two.
        List<String> names = new ArrayList<>(LoginHistoryReads.USER_SESSIONS.names());
        names.sort(null);
        names.add(0, null);
        for (String name : names) {
            for (Boolean desc : new Boolean[] {null, true, false}) {
                Order.Sorted sort = LoginHistoryReads.USER_SESSIONS.pick(name, desc);
                for (Object[] of : new Object[][] {{"user", userSessions, pat}, {"user", userSessions, zed}, {"character", characterSessions, 11L},
                        {"character", characterSessions, 13L}}) {
                    for (boolean admin : new boolean[] {true, false}) {
                        String c = null;
                        do {
                            String cursor = c;
                            LoginHistoryReads.Page p = (LoginHistoryReads.Page) ((Method) of[1]).invoke(h, of[2], sort, cursor, 2, admin);
                            answers.add(of[0] + " sessions " + of[2] + " " + name + " " + desc + " " + admin + " " + cursor + " " + page(p));
                            c = p.next();
                        } while (c != null);
                    }
                }
            }
        }
        Order.Sorted login = LoginHistoryReads.USER_SESSIONS.pick(null, null);
        for (String bad : new String[] {"x", "{}", "{\"sort\":\"world\",\"desc\":true,\"after\":[1,2,3,4]}",
                "{\"sort\":\"login\",\"desc\":true,\"after\":[1,2]}"}) {
            say("user sessions cursor " + bad, () -> page((LoginHistoryReads.Page) userSessions.invoke(h, pat, login, bad, 2, true)));
        }
    }

    static Method method(String name, Class<?>... types) throws Exception {
        Method m = LoginHistoryReads.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m;
    }

    long userOf(String account) {
        return db.snapshot(c -> {
            try (var p = c.prepareStatement("SELECT user_id FROM accounts WHERE username = ?")) {
                p.setString(1, account);
                try (var rs = p.executeQuery()) {
                    rs.next();
                    return rs.getLong(1);
                }
            }
        });
    }
}
