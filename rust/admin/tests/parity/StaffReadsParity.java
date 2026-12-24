import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.LogQuery;
import fastrsc.backbone.admin.LoginHistoryReads;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.StaffReads;
import fastrsc.backbone.admin.Users;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StaffRules.Capability;
import java.lang.reflect.RecordComponent;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Function;

/**
 * The Java side of rust/admin/tests/staff_reads_parity.rs, run on the deployment's jar against the Postgres the test
 * started: {@code seed <host:port> <user> <setup.sql> <out>} makes a scratch database, opens a deployment on it
 * (Postgres's bus, stepped, both realms), {@code Accounts} on a fixed clock and {@code StaffReads} on it, makes the
 * script's accounts and staff members, writes {@code setup.sql}'s rows, and runs the script of the reads, each answer
 * a line of {@code <out>/java.answers}: a value in the neutral form {@link #canon} writes, a refusal as
 * {@code refused <kind> <message>}, any other exception as {@code thrown <class> <message>}.
 */
public final class StaffReadsParity {

    static final long D = 23_148;
    static final long DAY = 86_400;
    static final long T = D * DAY + DAY / 2;
    static final long NOW = (T + 3600) * 1000;
    static final String PEER = "192.168.7.9";
    static final int[] GROUPS = {0, 1, 2, 3, 5, 8, 10};
    static final Accounts.MapPolicy EVERYONE = Accounts.MapPolicy.of(true);

    final List<String> answers = new ArrayList<>();
    final AtomicLong now = new AtomicLong(NOW);
    Deployment deployment;
    Database db;
    Accounts accounts;
    StaffReads reads;
    String url;
    String user;
    String setup;

    public static void main(String[] args) throws Exception {
        if (!args[0].equals("seed")) {
            throw new IllegalArgumentException(args[0]);
        }
        Database.Config scratch = Database.scratch(config(args[1], "postgres", args[2], "fastrsc staff reads parity"), "jreads");
        String database = scratch.url().substring(scratch.url().lastIndexOf('/') + 1);
        StaffReadsParity p = new StaffReadsParity();
        p.url = "jdbc:postgresql://" + args[1] + "/" + database;
        p.user = args[2];
        p.setup = Files.readString(Path.of(args[3]));
        p.db = Database.open(scratch);
        p.deployment = new Deployment(p.db, new PgBus(p.db, Endpoint.Mode.STEPPED, Duration.ofMillis(200)), Duration.ofSeconds(30),
                Duration.ofMinutes(10));
        p.deployment.defineRealm("radium");
        p.deployment.defineRealm("kimchi");
        Files.createDirectories(Path.of(args[4]));
        p.accounts = new Accounts(p.deployment, Map.of("radium", Accounts.RealmRules.DEFAULT, "kimchi", Accounts.RealmRules.DEFAULT),
                () -> {
                    throw new IllegalStateException("no importer in this proof");
                }, id -> null, Path.of(args[4]), p.now::get);
        p.reads = new StaffReads(p.deployment, p.accounts, p.db, Duration.ofSeconds(30), p.now::get);
        p.run();
        p.deployment.close();
        Files.write(Path.of(args[4]).resolve("java.answers"), p.answers, StandardCharsets.UTF_8);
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

    interface Call {
        Object run() throws Exception;
    }

    void say(String what, Call call) {
        answers.add(what + ": " + answer(call));
    }

    static String answer(Call call) {
        try {
            return canon(call.run());
        } catch (Accounts.Refused r) {
            return "refused " + key(r.kind().name()) + " " + r.getMessage();
        } catch (Exception e) {
            return "thrown " + e.getClass().getSimpleName() + " " + e.getMessage();
        }
    }

    // ---- the neutral form ----

    /** An enum's name as the Rust side's variant: lower case, no underscores. */
    static String key(String name) {
        return name.replace("_", "").toLowerCase(java.util.Locale.ROOT);
    }

    static String snake(String camel) {
        StringBuilder b = new StringBuilder();
        for (char ch : camel.toCharArray()) {
            if (Character.isUpperCase(ch)) {
                b.append('_').append(Character.toLowerCase(ch));
            } else {
                b.append(ch);
            }
        }
        return b.toString();
    }

    static String quote(String s) {
        StringBuilder b = new StringBuilder("\"");
        for (char ch : s.toCharArray()) {
            if (ch == '"' || ch == '\\') {
                b.append('\\').append(ch);
            } else if (ch < 0x20) {
                b.append(String.format("\\u%04x", (int) ch));
            } else {
                b.append(ch);
            }
        }
        return b.append('"').toString();
    }

    /**
     * {@code o} as both sides write it: null, a number or a boolean as Java prints it, a string quoted, an enum as
     * {@link #key}, a record or a map as its entries sorted by key ({@code {k: v, …}}, a record's components by their
     * snake-case names), a list as {@code [a, b]}.
     */
    static String canon(Object o) throws Exception {
        if (o == null) {
            return "null";
        }
        if (o instanceof String s) {
            return quote(s);
        }
        if (o instanceof Number || o instanceof Boolean) {
            return o.toString();
        }
        if (o instanceof Enum<?> e) {
            return key(e.name());
        }
        if (o instanceof StaffActor a) {
            return "{group: " + a.group() + ", name: " + quote(a.name()) + ", peer: " + quote(a.peer()) + ", provider: "
                    + quote(a.provider()) + ", session: " + quote(a.session()) + ", signed_in_ms: " + a.signedInMs()
                    + ", user_id: " + a.userId() + "}";
        }
        if (o instanceof StaffRules r) {
            StringBuilder b = new StringBuilder("[");
            for (Capability c : Capability.values()) {
                b.append(b.length() > 1 ? ", " : "").append(c.key()).append(' ').append(r.minGroup(c));
            }
            return b.append(']').toString();
        }
        TreeMap<String, String> m = new TreeMap<>();
        if (o instanceof Record) {
            for (RecordComponent rc : o.getClass().getRecordComponents()) {
                rc.getAccessor().setAccessible(true);
                m.put(snake(rc.getName()), canon(rc.getAccessor().invoke(o)));
            }
        } else if (o instanceof Map<?, ?> map) {
            for (Map.Entry<?, ?> e : map.entrySet()) {
                m.put(String.valueOf(e.getKey()), canon(e.getValue()));
            }
        } else if (o instanceof Collection<?> c) {
            List<String> items = new ArrayList<>();
            for (Object x : c) {
                items.add(canon(x));
            }
            return "[" + String.join(", ", items) + "]";
        } else {
            throw new IllegalArgumentException("no neutral form of " + o.getClass());
        }
        List<String> entries = new ArrayList<>();
        m.forEach((k, v) -> entries.add(k + ": " + v));
        return "{" + String.join(", ", entries) + "}";
    }

    // ---- the staff members ----

    /** {@code SignIns.of}: the account's user's website session, its Discord login linked by the operator first. */
    StaffActor actor(int group) {
        String name = "Grp" + group;
        Users users = accounts.users();
        long u = users.resolve("account:" + name);
        String subject = users.user(u).logins().stream().filter(l -> l.provider().equals("discord")).map(Users.Login::subject)
                .findFirst().orElse(null);
        if (subject == null) {
            subject = "account-" + name.toLowerCase(java.util.Locale.ROOT);
            users.link(null, u, "discord", subject, false);
        }
        Users.SignedIn in = users.signIn(new Users.Proved("discord", subject, name, name, ""), false);
        Accounts.MapSession s = accounts.userLogin(in.user(), in.login(), PEER, "test", EVERYONE);
        StaffActor a = accounts.staffActor(s.token(), PEER, EVERYONE);
        answers.add("actor " + group + ": " + answer(() -> a));
        return a;
    }

    // ---- the script ----

    interface Paged {
        Object page(String cursor) throws Exception;
    }

    /** Pages of a list read from its start, {@code most} at most, each an answer; the next page's cursor its last. */
    void walk(String what, Paged read, Function<Object, String> next, int most) {
        String cursor = null;
        for (int i = 0; i < most; i++) {
            String c = cursor;
            Object[] page = new Object[1];
            say(what + " page " + i, () -> page[0] = read.page(c));
            if (page[0] == null || (cursor = next.apply(page[0])) == null) {
                return;
            }
        }
    }

    static String next(Object page) {
        return page instanceof StaffReads.Page<?> p ? p.next() : ((LoginHistoryReads.Page) page).next();
    }

    /** A log search: each day and line its sink was given, then its result; {@code stopAt} lines at most taken. */
    void logs(String what, StaffActor a, LogQuery q, int stopAt) {
        List<String> seen = new ArrayList<>();
        String r = answer(() -> reads.logs(a, q, new StaffReads.LogSink() {
            @Override
            public void day(long dayWs) {
                seen.add("day " + dayWs);
            }

            @Override
            public boolean line(StaffReads.LogLine line) {
                seen.add(answer(() -> line));
                return seen.stream().filter(s -> !s.startsWith("day ")).count() < stopAt;
            }
        }));
        answers.add(what + ": " + String.join(" | ", seen) + " => " + r);
    }

    static LogQuery query(long from, long to, String actor, String target, String party, Set<String> kinds, Set<Integer> worlds,
            String realm, String text, String cursor, int limit) {
        return new LogQuery(from, to, actor, target, party, kinds, worlds, realm, text, cursor, limit);
    }

    void run() throws Exception {
        Accounts a = accounts;
        say("create Victim", () -> a.create("Victim", "hunter22", "10.1.1.1").username());
        say("create Other", () -> a.create("Other", "hunter22", "10.2.2.2").username());
        for (int g : GROUPS) {
            String name = "Grp" + g;
            say("create " + name, () -> a.create(name, "hunter22", "10.0.0." + (g + 1)).username());
            if (g != 10) {
                say("group " + name, () -> a.setGroup(name, Integer.toString(g), g == 0));
            }
        }
        exec(setup);
        say("ban Victim", () -> a.ban("Victim", 60, "operator"));
        Map<Integer, StaffActor> actors = new TreeMap<>();
        for (int g : GROUPS) {
            actors.put(g, actor(g));
        }
        String handle = a.users().user(a.users().resolve("account:Victim")).handle();
        say("rules", () -> reads.rules());

        // Every read by every group, as its defaults ask.
        for (int g : GROUPS) {
            StaffActor s = actors.get(g);
            String p = "group " + g + " ";
            say(p + "player", () -> reads.player(s, "victim", null));
            say(p + "player by handle", () -> reads.player(s, null, handle));
            say(p + "activity", () -> reads.activity(s, handle, null, null, null, 10));
            say(p + "user sessions", () -> reads.userSessions(s, handle, null, null, null, 10));
            say(p + "account", () -> reads.account(s, "Victim"));
            say(p + "character", () -> reads.character(s, "Victim", "radium"));
            say(p + "character page", () -> reads.characterPage(s, "Victim", "radium"));
            say(p + "handovers", () -> reads.handovers(s, "Victim", "radium", null, null, null, 10));
            say(p + "character sessions", () -> reads.characterSessions(s, "Victim", "radium", null, null, null, 10));
            say(p + "character log", () -> reads.characterLog(s, "Victim", "radium", Set.of(), null, 10, T + 1000));
            say(p + "character online", () -> reads.characterOnline(s, "Victim", "radium"));
            say(p + "history", () -> reads.history(s, "Victim", null, null, null, 10));
            say(p + "actions", () -> reads.actions(s, null, null, null, false, null, null, null, null, null, 10));
            say(p + "actions routine", () -> reads.actions(s, null, null, null, true, null, null, null, null, null, 10));
            say(p + "action kinds", () -> reads.actionKinds(s));
            say(p + "characters", () -> reads.characters(s, "radium", null, false, null, null, null, 10));
            say(p + "characters online", () -> reads.characters(s, "radium", null, true, null, null, null, 10));
            say(p + "characters by address", () -> reads.characters(s, "kimchi", "10.9.9.9", false, null, null, null, 10));
            say(p + "user logins", () -> reads.userLogins(s, null, null, null, null, 10));
            say(p + "reports", () -> reads.reports(s, null, 10));
            say(p + "report", () -> reads.report(s, 1));
            say(p + "filter words", () -> reads.filterWords(s));
            say(p + "ip sanctions", () -> reads.ipSanctions(s, NOW));
            say(p + "sessions", () -> reads.sessions(s, "Victim", null, 10));
            say(p + "logins", () -> reads.logins(s, new LoginHistoryReads.Filter(null, null, LoginHistoryReads.Range.of("10.9.9.0/24"), null,
                    null, null, null), null, 10));
            say(p + "online", () -> reads.online(s, T * 1000, null, null, 10));
            say(p + "login refusals", () -> reads.loginRefusals(s, null, null, null, null, null, 10));
            say(p + "addresses of", () -> reads.addressesOf(s, "Victim", null, null, 10));
            say(p + "accounts on", () -> reads.accountsOn(s, LoginHistoryReads.Range.of("10.9.9.9"), null, null, 10));
            for (Capability c : Capability.values()) {
                say(p + "require " + c.key(), () -> {
                    reads.require(s, c);
                    return "allowed";
                });
            }
            logs(p + "logs", s, query((D - 2) * DAY, (D + 1) * DAY, null, null, null, Set.of(), Set.of(), null, null, null, 100), 1000);
            logs(p + "logs private", s, query((D - 2) * DAY, (D + 1) * DAY, null, null, null, Set.of("private"), Set.of(), null, null, null, 100),
                    1000);
            logs(p + "logs trade", s, query((D - 2) * DAY, (D + 1) * DAY, null, null, null, Set.of("trade"), Set.of(), null, null, null, 100),
                    1000);
        }

        // What is not there, and what is malformed.
        StaffActor admin = actors.get(1);
        StaffActor mod = actors.get(3);
        for (StaffActor s : List.of(admin, mod)) {
            String p = "group " + s.group() + " ";
            say(p + "account nobody", () -> reads.account(s, "Nobody"));
            say(p + "account null", () -> reads.account(s, null));
            say(p + "account padded", () -> reads.account(s, "  victim "));
            say(p + "player nobody", () -> reads.player(s, "Nobody", null));
            say(p + "player no handle", () -> reads.player(s, null, "zzzzzzzz"));
            say(p + "player neither", () -> reads.player(s, null, null));
            say(p + "character other kimchi", () -> reads.character(s, "Other", "kimchi"));
            say(p + "character no realm", () -> reads.character(s, "Victim", "nowhere"));
            say(p + "character null realm", () -> reads.character(s, "Victim", null));
            say(p + "character page other", () -> reads.characterPage(s, "Other", "radium"));
            say(p + "character page nobody", () -> reads.characterPage(s, "Nobody", "radium"));
            say(p + "character online other", () -> reads.characterOnline(s, "Other", "radium"));
            say(p + "character online nobody", () -> reads.characterOnline(s, "Nobody", "radium"));
            say(p + "handovers other", () -> reads.handovers(s, "Other", "radium", null, null, null, 10));
            say(p + "handovers nobody", () -> reads.handovers(s, "Nobody", "radium", null, null, null, 10));
            say(p + "history nobody", () -> reads.history(s, "Nobody", null, null, null, 10));
            say(p + "activity nobody", () -> reads.activity(s, "zzzzzzzz", null, null, null, 10));
            say(p + "report 999", () -> reads.report(s, 999));
            say(p + "report 2", () -> reads.report(s, 2));
            say(p + "sessions nobody", () -> reads.sessions(s, "Nobody", null, 10));
            say(p + "addresses of nobody", () -> reads.addressesOf(s, "Nobody", null, null, 10));
            say(p + "characters unknown realm", () -> reads.characters(s, "nowhere", null, false, null, null, null, 10));
            say(p + "characters null realm", () -> reads.characters(s, null, null, false, null, null, null, 10));
            say(p + "characters name", () -> reads.characters(s, "radium", "vic", false, null, null, null, 10));
            say(p + "characters former name", () -> reads.characters(s, "radium", "VICT", false, null, null, null, 10));
            say(p + "characters address form", () -> reads.characters(s, "radium", " /10.9.9.9:43594 ", false, null, null, null, 10));
            say(p + "characters creation address", () -> reads.characters(s, "radium", "10.1.1.1", false, null, null, null, 10));
            say(p + "user logins name", () -> reads.userLogins(s, "grp", null, null, null, 10));
            say(p + "actions by issuer", () -> reads.actions(s, "Grp1", null, null, true, null, null, null, null, null, 10));
            say(p + "actions by own name", () -> reads.actions(s, " grp" + s.group() + " ", null, null, true, null, null, null, null, null, 10));
            say(p + "actions by account", () -> reads.actions(s, null, "Other", null, false, null, null, null, null, null, 10));
            say(p + "actions by unknown issuer", () -> reads.actions(s, "Nobody", null, null, false, null, null, null, null, null, 10));
            say(p + "actions picked", () -> reads.actions(s, null, null, List.of("kick", "staff_log ipmute"), false, null, null, null, null, null, 10));
            List<String> many = new ArrayList<>();
            for (int i = 0; i <= 100; i++) {
                many.add("a" + i);
            }
            say(p + "actions too many", () -> reads.actions(s, null, null, many, false, null, null, null, null, null, 10));
            say(p + "actions span", () -> reads.actions(s, null, null, null, true, 0L, NOW, null, null, null, 10));
            say(p + "actions empty span", () -> reads.actions(s, null, null, null, true, NOW, 0L, null, null, null, 10));
            for (String bad : new String[] {"x", "{}", "{\"sort\":\"when\",\"desc\":true,\"after\":[1]}"}) {
                say(p + "history cursor " + bad, () -> reads.history(s, "Victim", null, null, bad, 10));
                say(p + "characters cursor " + bad, () -> reads.characters(s, "radium", null, false, null, null, bad, 10));
                say(p + "handovers cursor " + bad, () -> reads.handovers(s, "Victim", "radium", null, null, bad, 10));
                say(p + "reports cursor " + bad, () -> reads.reports(s, bad, 10));
                say(p + "user logins cursor " + bad, () -> reads.userLogins(s, null, null, null, bad, 10));
                say(p + "character log cursor " + bad, () -> reads.characterLog(s, "Victim", "radium", Set.of(), bad, 10, T + 1000));
            }
            for (int limit : new int[] {0, -1, 1, 501, 100_000}) {
                say(p + "history limit " + limit, () -> reads.history(s, "Victim", null, null, null, limit));
                say(p + "characters limit " + limit, () -> reads.characters(s, "radium", null, false, null, null, null, limit));
                say(p + "reports limit " + limit, () -> reads.reports(s, null, limit));
            }
            say(p + "history sort nope", () -> reads.history(s, "Victim", "nope", null, null, 10));
            say(p + "character log kinds", () -> reads.characterLog(s, "Victim", "radium", Set.of("chat"), null, 10, T + 1000));
            say(p + "character log nobody", () -> reads.characterLog(s, "Nobody", "radium", Set.of(), null, 10, T + 1000));
            say(p + "character log bad kind", () -> reads.characterLog(s, "Victim", "radium", Set.of("nope"), null, 10, T + 1000));
        }

        // Every order of every list, each direction, a page of two at a time.
        for (StaffActor s : List.of(admin, mod)) {
            String p = "group " + s.group() + " ";
            for (Boolean desc : new Boolean[] {null, true, false}) {
                for (String sort : new String[] {"when", "action", "by", "account", "world"}) {
                    walk(p + "history " + sort + " " + desc, c -> reads.history(s, "Victim", sort, desc, c, 2), StaffReadsParity::next, 3);
                    walk(p + "activity " + sort + " " + desc, c -> reads.activity(s, handle, sort, desc, c, 2), StaffReadsParity::next, 3);
                    walk(p + "actions " + sort + " " + desc, c -> reads.actions(s, null, null, null, true, null, null, sort, desc, c, 2),
                            StaffReadsParity::next, 3);
                }
                for (String sort : new String[] {"account", "user", "rank", "combat", "created", "login", "world", "ip"}) {
                    walk(p + "characters " + sort + " " + desc, c -> reads.characters(s, "radium", null, false, sort, desc, c, 2),
                            StaffReadsParity::next, 3);
                    walk(p + "characters online " + sort + " " + desc, c -> reads.characters(s, "radium", null, true, sort, desc, c, 2),
                            StaffReadsParity::next, 3);
                    walk(p + "characters grp " + sort + " " + desc, c -> reads.characters(s, "radium", "grp", false, sort, desc, c, 2),
                            StaffReadsParity::next, 3);
                }
                for (String sort : new String[] {"provider", "login", "user", "created", "used"}) {
                    walk(p + "user logins " + sort + " " + desc, c -> reads.userLogins(s, null, sort, desc, c, 2), StaffReadsParity::next, 3);
                }
                for (String sort : new String[] {"when", "gave", "with", "item", "amount", "cause", "world"}) {
                    walk(p + "handovers " + sort + " " + desc, c -> reads.handovers(s, "Victim", "radium", sort, desc, c, 2),
                            StaffReadsParity::next, 3);
                }
                for (String sort : new String[] {"login", "account", "world", "lasted", "end", "client", "ip"}) {
                    walk(p + "user sessions " + sort + " " + desc, c -> reads.userSessions(s, handle, sort, desc, c, 1),
                            StaffReadsParity::next, 3);
                    walk(p + "character sessions " + sort + " " + desc, c -> reads.characterSessions(s, "Victim", "radium", sort, desc, c, 1),
                            StaffReadsParity::next, 3);
                }
            }
            walk(p + "reports", c -> reads.reports(s, c, 1), StaffReadsParity::next, 3);
            walk(p + "character log", c -> reads.characterLog(s, "Victim", "radium", Set.of(), c, 2, T + 1000), StaffReadsParity::next, 4);
            walk(p + "sessions", c -> reads.sessions(s, "Victim", c, 1), StaffReadsParity::next, 3);
            walk(p + "login refusals", c -> reads.loginRefusals(s, null, null, null, null, c, 1), StaffReadsParity::next, 3);
        }

        // The log searches.
        long from = (D - 2) * DAY;
        long to = (D + 1) * DAY;
        logs("logs victim", admin, query(from, to, "Victim", null, null, Set.of(), Set.of(), null, null, null, 100), 1000);
        logs("logs victim by mod", mod, query(from, to, "Victim", null, null, Set.of(), Set.of(), null, null, null, 100), 1000);
        logs("logs page 3", admin, query(from, to, "Victim", null, null, Set.of(), Set.of(), null, null, null, 3), 1000);
        logs("logs cancelled at 2", admin, query(from, to, "Victim", null, null, Set.of(), Set.of(), null, null, null, 100), 2);
        logs("logs text", admin, query(from, to, null, null, null, Set.of(), Set.of(), null, "HELL", null, 100), 1000);
        logs("logs target", admin, query(from, to, null, "Other", null, Set.of(), Set.of(), null, null, null, 100), 1000);
        logs("logs party", admin, query(from, to, null, null, "Other", Set.of(), Set.of(), null, null, null, 20), 1000);
        logs("logs kimchi", admin, query(from, to, "Victim", null, null, Set.of(), Set.of(), "kimchi", null, null, 100), 1000);
        logs("logs world 3", admin, query(from, to, null, null, null, Set.of("chat", "trade"), Set.of(3), null, null, null, 5), 1000);
        logs("logs world 9", admin, query(from, to, null, null, null, Set.of(), Set.of(9), null, null, null, 5), 1000);
        logs("logs world 3 kimchi", admin, query(from, to, null, null, null, Set.of(), Set.of(3), "kimchi", null, null, 5), 1000);
        logs("logs global", mod, query(from, to, null, null, null, Set.of("global"), Set.of(), null, null, null, 100), 1000);
        logs("logs global and private", admin, query(from, to, null, null, null, Set.of("global", "private"), Set.of(), null, null, null, 100), 1000);
        logs("logs nobody", admin, query(from, to, "Nobody", null, null, Set.of(), Set.of(), null, null, null, 100), 1000);
        logs("logs drop generic", admin, query(from, to, null, null, null, Set.of("drop", "generic"), Set.of(), null, null, null, 100), 1000);
        logs("logs by pmod", actors.get(8), query(from, to, null, null, null, Set.of(), Set.of(), null, null, null, 100), 1000);
        logs("logs trade by pmod", actors.get(8), query(from, to, null, null, null, Set.of("trade"), Set.of(), null, null, null, 100), 1000);
        // The day of 300 chunks, past a fetch, whole and a page at a time with its cursor.
        logs("logs day of 300", admin, query((D - 1) * DAY, D * DAY, "Other", null, null, Set.of("chat"), Set.of(), null, null, null, 1000), 1000);
        String cursor = null;
        for (int i = 0; i < 4; i++) {
            List<String> got = new ArrayList<>();
            LogQuery q = query((D - 1) * DAY, D * DAY, "Other", null, null, Set.of("chat"), Set.of(), null, null, cursor, 130);
            String[] next = new String[1];
            String r = answer(() -> {
                StaffReads.LogResult res = reads.logs(admin, q, line -> got.add(line.cursor()));
                next[0] = res.cursor();
                return res;
            });
            answers.add("logs day of 300 page " + i + ": " + got.size() + " " + (got.isEmpty() ? "" : got.getFirst() + " " + got.getLast())
                    + " => " + r);
            if ((cursor = next[0]) == null) {
                break;
            }
        }
        for (String bad : new String[] {"x", "1:2", "1:2:x", "2000030400:1:1:1"}) {
            logs("logs cursor " + bad, admin, query(from, to, null, null, null, Set.of(), Set.of(), null, null, bad, 10), 1000);
        }

        // A search past its timeout, over a chunk of 100,000 lines.
        exec("INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) SELECT " + (T - 5000) + ", " + (T - 4000)
                + ", 3, 'chat', array_agg(" + (T - 5000) + " + g % 1000), array_agg(g::bigint), array_agg(md5(g::text)) FROM generate_series(1, 100000) g");
        StaffReads slow = new StaffReads(deployment, accounts, db, Duration.ofMillis(1), now::get);
        List<String> none = new ArrayList<>();
        answers.add("logs timed out: " + answer(() -> slow.logs(admin, query(from, to, null, null, null, Set.of(), Set.of(), null, "no such text",
                null, 100), line -> none.add("x"))) + " " + none.size());
    }
}
