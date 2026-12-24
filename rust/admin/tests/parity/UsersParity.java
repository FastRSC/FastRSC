import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.Users;
import fastrsc.backbone.admin.Users.By;
import fastrsc.backbone.admin.Users.HiscoreTable;
import fastrsc.backbone.admin.Users.Proved;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The Java side of rust/admin/tests/users_parity.rs, run on the deployment's jar against the Postgres the test started:
 * {@code seed <host:port> <user> <setup.sql> <out>} makes a scratch database, opens a deployment on it (Postgres's bus,
 * stepped, both realms) and {@code Accounts} on a clock the script moves, and runs the script of {@code Users}' calls on
 * it, each answer a line of {@code <out>/java.answers}: a record as its {@code toString}, a refusal as
 * {@code refused <kind> <message>}, any other exception as {@code thrown <class> <message>}. The Rust test runs the
 * same script and compares the answers, every table's rows and the statements each sent, the random values masked
 * alike.
 */
public final class UsersParity {

    static final long NOW = 2_000_000_000_000L;
    static final long MINUTE = 60_000L;
    static final Accounts.MapPolicy STAFF = Accounts.MapPolicy.of(false);

    final List<String> answers = new ArrayList<>();
    final AtomicLong now = new AtomicLong(NOW);
    Accounts accounts;
    String url;
    String user;
    String setup;
    String session;

    public static void main(String[] args) throws Exception {
        if (!args[0].equals("seed")) {
            throw new IllegalArgumentException(args[0]);
        }
        Database.Config scratch = Database.scratch(config(args[1], "postgres", args[2], "fastrsc users parity"), "jusers");
        String database = scratch.url().substring(scratch.url().lastIndexOf('/') + 1);
        UsersParity p = new UsersParity();
        p.url = "jdbc:postgresql://" + args[1] + "/" + database;
        p.user = args[2];
        p.setup = Files.readString(Path.of(args[3]));
        Database db = Database.open(scratch);
        Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200)), Duration.ofSeconds(30),
                Duration.ofMinutes(10));
        d.defineRealm("radium");
        d.defineRealm("kimchi");
        Files.createDirectories(Path.of(args[4]));
        p.accounts = new Accounts(d, Map.of("radium", Accounts.RealmRules.DEFAULT, "kimchi", Accounts.RealmRules.DEFAULT),
                () -> {
                    throw new IllegalStateException("no importer in this proof");
                }, id -> null, Path.of(args[4]), p.now::get);
        p.run();
        d.close();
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
        String answer;
        try {
            answer = text(call.run());
        } catch (Accounts.Refused r) {
            answer = "refused " + r.kind() + " " + r.getMessage();
        } catch (Exception e) {
            answer = "thrown " + e.getClass().getSimpleName() + " " + e.getMessage();
        }
        answers.add(what + ": " + answer);
    }

    /** A record as its toString; a staff actor and a character's arrays spelled out. */
    static String text(Object o) {
        if (o instanceof StaffActor a) {
            return "StaffActor[userId=" + a.userId() + ", name=" + a.name() + ", group=" + a.group() + ", session="
                    + a.session() + ", peer=" + a.peer() + ", provider=" + a.provider() + ", signedInMs=" + a.signedInMs()
                    + "]";
        }
        if (o instanceof Users.CharacterDetail d) {
            return "CharacterDetail[account=" + d.account() + ", realm=" + d.realm() + ", skillCur="
                    + Arrays.toString(d.skillCur()) + ", skillMax=" + Arrays.toString(d.skillMax()) + ", skillXp="
                    + Arrays.toString(d.skillXp()) + ", combatLevel=" + d.combatLevel() + ", questPoints=" + d.questPoints()
                    + ", fatigue=" + d.fatigue() + ", inventory=" + d.inventory() + ", bank=" + d.bank() + ", worn="
                    + d.worn() + ", x=" + d.x() + ", y=" + d.y() + "]";
        }
        return String.valueOf(o);
    }

    /**
     * A map session of the user's login, and its staff actor, which the answers show; the session before it logged
     * out, so that no two are rescoped at once (in the order of their random ids).
     */
    StaffActor actor(String what, Users.SignedIn in) {
        if (session != null) {
            accounts.mapLogout(session, "logout");
        }
        Accounts.MapSession ms = accounts.userLogin(in.user(), in.login(), "10.0.0.7", "Mozilla/5.0 test", STAFF);
        StaffActor staff = accounts.staffActor(ms.token(), "10.0.0.7", STAFF);
        answers.add(what + ": " + ms.token() + " " + text(staff));
        session = ms.id();
        return staff;
    }

    long userOf(String account) {
        return accounts.lookup(account).userId();
    }

    void run() throws Exception {
        Accounts a = accounts;
        Users u = a.users();

        // Accounts, and a user who signs in with a provider.
        for (String[] n : new String[][] {{"Kestrel", "10.0.0.5"}, {"Plain Joe", "10.0.0.5"}, {"Rex", "10.0.0.6"},
            {"Owl", "0.0.0.0"}, {"Boss", "10.0.0.7"}}) {
            a.create(n[0], "hunter22", n[1]);
        }
        exec(setup);
        long kes = userOf("Kestrel");
        long joe = userOf("Plain Joe");
        long rex = userOf("Rex");
        long owl = userOf("Owl");
        say("signIn made", () -> u.signIn(new Proved("discord", "999", "boss", "The Boss", "https://cdn.test/a.png")));
        say("signIn again", () -> u.signIn(new Proved("discord", "999", "boss2", "Boss Two", null)));
        say("signIn not made", () -> u.signIn(new Proved("discord", "222", "nobody", "Nobody", null), false));
        say("signIn no subject", () -> u.signIn(new Proved("discord", "", "x", "X", null)));
        say("signIn long name", () -> u.signIn(new Proved("discord", "223", "x".repeat(200), "X", null)));
        Users.SignedIn boss = u.signIn(new Proved("discord", "999", "boss", "The Boss", null));
        say("give Boss", () -> {
            u.give("Boss", boss.user());
            return "ok";
        });
        say("setRank Moderator", () -> u.setRank(boss.user(), "Moderator", false));
        say("setRank Wizard", () -> u.setRank(boss.user(), "Wizard", false));
        StaffActor staff = actor("staff", boss);

        // A user's page, and staff finding users.
        say("user boss", () -> u.user(boss.user()));
        say("user Kestrel", () -> u.user(kes));
        say("user nobody", () -> u.user(9999));
        say("find login bo", () -> u.find(staff, By.LOGIN, "bo"));
        say("find login empty", () -> u.find(staff, By.LOGIN, " "));
        say("find account", () -> u.find(staff, By.ACCOUNT, "plain joe"));
        say("find subject", () -> u.find(staff, By.SUBJECT, "999"));
        say("find handle", () -> u.find(staff, By.HANDLE, u.user(kes).handle()));
        say("look Joe", () -> u.look(staff, joe));
        say("look nobody", () -> u.look(staff, 9999));

        // Limits and the sign-up policy.
        say("setOnlineLimit 3", () -> {
            u.setOnlineLimit(staff, joe, 3);
            return u.user(joe).onlineLimit();
        });
        say("setOnlineLimit null", () -> {
            u.setOnlineLimit(staff, joe, null);
            return u.user(joe).onlineLimit();
        });
        say("setOnlineLimit -1", () -> {
            u.setOnlineLimit(staff, joe, -1);
            return "ok";
        });
        say("policy", () -> u.policy());
        say("setPolicy", () -> u.setPolicy(4, true, 2, 60));
        say("setPolicy partly", () -> u.setPolicy(null, false, null, null));
        say("setPolicy bad", () -> u.setPolicy(-1, null, null, null));

        // Names and accounts made on the website.
        for (String n : new String[] {"Zezima", "Kestrel", "kestrel", "Mod Steve", "", "x!"}) {
            say("nameCheck " + n, () -> u.nameCheck(n));
        }
        say("nameCheck null", () -> u.nameCheck(null));
        say("createAccount", () -> u.createAccount(boss.user(), "Boss Two", "10.0.0.7"));
        say("createAccount again", () -> u.createAccount(boss.user(), "Boss Three", "10.0.0.7"));
        say("createAccount too soon", () -> u.createAccount(boss.user(), "Boss Four", "10.0.0.7"));
        now.addAndGet(2 * MINUTE);
        say("createAccount taken", () -> u.createAccount(boss.user(), "Kestrel", "10.0.0.7"));
        say("createAccount null", () -> u.createAccount(boss.user(), null, "10.0.0.7"));
        say("createAccount later", () -> u.createAccount(boss.user(), "Boss Four", "10.0.0.7"));
        say("user boss after", () -> u.user(boss.user()));

        // Characters, the hiscores and the realms' figures.
        say("history", () -> u.history(kes, Long.MAX_VALUE, 10));
        say("character", () -> u.character(kes, "radium", "Kestrel"));
        say("character other realm", () -> u.character(kes, "kimchi", "Kestrel"));
        say("character not theirs", () -> u.character(kes, "radium", "Plain Joe"));
        for (Object[] t : new Object[][] {{"overall", new HiscoreTable.Overall()}, {"skill 3", new HiscoreTable.Skill(3)},
            {"skill 2", new HiscoreTable.Skill(2)}, {"npc 3", new HiscoreTable.Npc(3)}, {"npcs", new HiscoreTable.NpcOverall()}}) {
            HiscoreTable table = (HiscoreTable) t[1];
            say("hiscores " + t[0], () -> u.hiscores("radium", table, 0, 1, 21, null));
            say("hiscores " + t[0] + " Plain Joe", () -> u.hiscores("radium", table, 0, 1, 1, "Plain Joe"));
        }
        say("hiscores page 9", () -> u.hiscores("radium", new HiscoreTable.Overall(), 0, 9, 21, null));
        say("hiscores mode 1", () -> u.hiscores("radium", new HiscoreTable.Overall(), 1, 1, 21, null));
        say("hiscores nowhere", () -> u.hiscores("nowhere", new HiscoreTable.Overall(), 0, 1, 21, null));
        say("hiscoreCharacter", () -> u.hiscoreCharacter("radium", "Kestrel"));
        say("hiscoreCharacter kimchi", () -> u.hiscoreCharacter("kimchi", "Rex"));
        say("hiscoreCharacter nobody", () -> u.hiscoreCharacter("radium", "Nobody"));
        say("realmStats", () -> u.realmStats(3_600_000));
        say("playToken no world", () -> u.playToken(boss.user(), staff.session(), "Boss", 1, MINUTE, MINUTE));
        say("playToken not theirs", () -> u.playToken(boss.user(), staff.session(), "Kestrel", 1, MINUTE, MINUTE));

        // Logins linked and unlinked by staff.
        Users.SignedIn pat = u.signIn(new Proved("discord", "333", "pat", "Pat", null));
        say("link", () -> {
            u.link(staff, joe, "discord", "555", false);
            return u.user(joe).logins();
        });
        say("link taken", () -> {
            u.link(staff, joe, "discord", "333", false);
            return "ok";
        });
        say("link moved", () -> {
            u.link(staff, kes, "discord", "333", true);
            return u.user(kes).logins();
        });
        say("user Pat after", () -> u.user(pat.user()));
        say("unlink", () -> {
            u.unlink(staff, joe, "discord");
            return u.user(joe).logins();
        });
        say("unlink none", () -> {
            u.unlink(staff, joe, "discord");
            return "ok";
        });

        // Ranks, bans, mutes and kicks.
        say("setRank by staff above", () -> u.setRank(staff, joe, 2));
        say("setRank by staff", () -> u.setRank(staff, joe, 8));
        say("setRank by staff back", () -> u.setRank(staff, joe, 10));
        say("ban", () -> u.ban(staff, joe, 60, "spam"));
        say("ban for good", () -> u.ban(staff, joe, -1, "botting"));
        say("ban for good no reason", () -> u.ban(staff, joe, -1, " "));
        say("ban lift", () -> u.ban(staff, joe, 0, ""));
        say("ban self", () -> u.ban(staff, boss.user(), 60, ""));
        say("ban nobody", () -> u.ban(staff, 9999, 60, ""));
        say("ban -2", () -> u.ban(staff, joe, -2, ""));
        say("mute", () -> u.mute(staff, joe, 30, false, false, "caps", false));
        say("mute shorter", () -> u.mute(staff, joe, 10, false, false, "", false));
        say("mute forced", () -> u.mute(staff, joe, 10, false, false, "", true));
        say("mute global shadow", () -> u.mute(staff, joe, 20, true, true, "", true));
        say("mute lift", () -> u.mute(staff, joe, 0, false, false, "", false));
        say("kick", () -> u.kick(staff, joe));
        say("user Joe sanctioned", () -> u.user(joe));

        // Bans and mutes of the users related by address.
        say("banRelated by a Moderator", () -> u.banRelated(staff, kes, 60, "", true, null));
        say("muteRelated preview", () -> u.muteRelated(staff, kes, 30, false, "spam", false, true, null));
        Users.Related muted = u.muteRelated(staff, kes, 30, false, "spam", false, true, null);
        say("muteRelated", () -> u.muteRelated(staff, kes, 30, false, "spam", false, false, muted.users()));
        say("muteRelated lift", () -> u.muteRelated(staff, kes, 0, false, "", false, false, muted.users()));
        say("muteRelated webclient only", () -> u.muteRelated(staff, owl, 30, false, "", false, true, null));
        say("setRank Super Moderator", () -> u.setRank(boss.user(), "Super Moderator", false));
        StaffActor smod = actor("smod", boss);
        say("banRelated preview", () -> u.banRelated(smod, joe, 60, "spam", true, null));
        Users.Related banned = u.banRelated(smod, joe, 60, "spam", true, null);
        say("banRelated", () -> u.banRelated(smod, joe, 60, "spam", false, banned.users()));
        say("banRelated a handle unknown", () -> u.banRelated(smod, joe, 0, "", false, List.of("nobody00")));
        say("banRelated lift", () -> u.banRelated(smod, joe, 0, "", false, banned.users()));

        // Test logins, users made and deleted, and references.
        say("createTest by a Super Moderator", () -> u.createTest(smod, "Tester"));
        say("setRank Admin", () -> u.setRank(boss.user(), "Admin", false));
        StaffActor admin = actor("admin", boss);
        String tester = u.createTest(admin, "Tester");
        answers.add("createTest: " + tester);
        say("createTest no label", () -> u.createTest(admin, " "));
        say("find test", () -> u.find(admin, By.LOGIN, "Test"));
        say("deleteTest not a test", () -> {
            u.deleteTest(admin, joe);
            return "ok";
        });
        say("deleteTest", () -> {
            u.deleteTest(admin, u.resolve("handle:" + tester));
            return u.resolve("handle:" + tester);
        });
        say("create", () -> u.create("  Someone  "));
        say("create blank", () -> u.create(" "));
        long someone = u.resolve("label:Someone");
        answers.add("handle: " + u.user(someone).handle());
        say("hasAccount", () -> u.hasAccount(someone) + " " + u.hasAccount(joe));
        for (String ref : new String[] {"#" + joe, "#9999", "#x", "account:Rex", "account:Nobody", "label:Someone",
            "label:Nobody", "discord:999", "discord:000", "Rex", "Someone", "Nobody", "", "handle:" + u.user(rex).handle(),
            "handle:nobody00"}) {
            say("resolve " + ref, () -> u.resolve(ref));
        }
        say("resolve null", () -> u.resolve(null));
        say("give Rex", () -> {
            u.give("Rex", someone);
            return u.hasAccount(someone);
        });
        say("give nobody", () -> {
            u.give("Nobody", someone);
            return "ok";
        });
        say("delete with an account", () -> {
            u.delete(someone);
            return "ok";
        });
        say("give Rex last", () -> {
            u.give("Rex", owl, true);
            return u.hasAccount(someone);
        });
        say("delete", () -> {
            u.delete(someone);
            return u.resolve("#" + someone);
        });
        say("delete nobody", () -> {
            u.delete(9999);
            return "ok";
        });
        say("user Owl", () -> u.user(owl));
        say("realmStats after", () -> u.realmStats(60_000));
        say("create test", () -> u.user(u.create("  Probe  ", true)));
        say("create not test", () -> u.user(u.create("Plain", false)).test());

        // The pure figures: combat levels, lengths and ends, the addresses a character relates by.
        Method combatLevel = Users.class.getDeclaredMethod("combatLevel", int[].class, int.class);
        Method plus = Users.class.getDeclaredMethod("plus", long.class, long.class);
        Method addresses = Users.class.getDeclaredMethod("addresses", String.class, String.class, boolean.class);
        for (Method m : new Method[] {combatLevel, plus, addresses}) {
            m.setAccessible(true);
        }
        int[][] levels = {{1, 1, 1, 10, 1, 1, 1}, {99, 99, 99, 99, 99, 99, 99}, {40, 40, 45, 3, 40, 1, 1}, {1, 1, 1},
            {60, 1, 1, 50, 1, 70, 1, 1}, {1, 99, 1, 99, 99, 1, 1}};
        for (int[] max : levels) {
            for (int mask : new int[] {-1, 0, 1, 2, 3, 7}) {
                say("combatLevel " + Arrays.toString(max) + " " + mask, () -> invoke(combatLevel, max, mask));
            }
        }
        for (long asked : new long[] {-3, -2, -1, 0, 1, 10_080, 5_256_000, 5_256_001, Long.MAX_VALUE}) {
            say("length " + asked, () -> Users.length(asked, "ban"));
        }
        for (long minutes : new long[] {-1, 0, 1, 153_722_867_280_912L, 153_722_867_280_913L, Long.MAX_VALUE, Long.MIN_VALUE}) {
            say("plus " + minutes, () -> invoke(plus, NOW, minutes));
        }
        String[] ips = {"10.0.0.5", "0.0.0.0", "127.0.0.1", "8.8.8.8", "::1", "2a01:4f8:1:2:0:0:0:0", "::ffff:8.8.4.4", "", "x"};
        for (String login : ips) {
            for (String creation : new String[] {"10.0.0.5", "0.0.0.0", "8.8.8.8"}) {
                for (boolean publicOnly : new boolean[] {false, true}) {
                    say("addresses " + login + " " + creation + " " + publicOnly, () -> invoke(addresses, login, creation, publicOnly));
                }
            }
        }
    }

    /** A package-private method's answer, what it threw thrown as itself. */
    static Object invoke(Method m, Object... args) throws Exception {
        try {
            return m.invoke(null, args);
        } catch (InvocationTargetException e) {
            if (e.getCause() instanceof RuntimeException r) {
                throw r;
            }
            throw e;
        }
    }
}
