import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Launchers;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The Java side of rust/admin/tests/accounts_parity.rs, run on the server's jar against the Postgres the test started:
 * {@code seed <host:port> <user> <out>} makes a scratch database, opens a deployment on it (Postgres's bus, stepped,
 * both realms) and {@code Accounts} on a clock the script moves, and runs the script of Accounts' and Launchers'
 * calls on it, each answer a line of {@code <out>/java.answers}: a record as its {@code toString}, a refusal as
 * {@code refused <kind> <message>}, any other exception as {@code thrown <class> <message>}. The Rust test runs the
 * same script and compares the answers, every table's rows and the statements each sent, the random values (tokens,
 * session ids, codes, bcrypt hashes) masked alike.
 */
public final class AccountsParity {

    static final long NOW = 2_000_000_000_000L;
    static final long MINUTE = 60_000L;
    static final long DAY = 86_400_000L;
    static final Accounts.MapPolicy STAFF = Accounts.MapPolicy.of(false).withOperatorSessions(true);
    static final Accounts.MapPolicy EVERYONE = Accounts.MapPolicy.of(true).withOperatorSessions(true);
    static final Accounts.MapPolicy OPERATOR_OFF = Accounts.MapPolicy.of(true);

    final List<String> answers = new ArrayList<>();
    final AtomicLong now = new AtomicLong(NOW);
    Accounts accounts;

    public static void main(String[] args) throws Exception {
        if (!args[0].equals("seed")) {
            throw new IllegalArgumentException(args[0]);
        }
        Database.Config scratch = Database.scratch(config(args[1], "postgres", args[2], "fastrsc accounts parity"), "jacct");
        String database = scratch.url().substring(scratch.url().lastIndexOf('/') + 1);
        AccountsParity p = new AccountsParity();
        Database db = Database.open(scratch);
        Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200)), Duration.ofSeconds(30),
                Duration.ofMinutes(10));
        d.defineRealm("radium");
        d.defineRealm("kimchi");
        Files.createDirectories(Path.of(args[3]));
        p.accounts = new Accounts(d, Map.of("radium", Accounts.RealmRules.DEFAULT, "kimchi", Accounts.RealmRules.DEFAULT),
                () -> {
                    throw new IllegalStateException("no importer in this proof");
                }, id -> null, Path.of(args[3]), p.now::get);
        p.run();
        d.close();
        Files.write(Path.of(args[3]).resolve("java.answers"), p.answers, StandardCharsets.UTF_8);
        System.out.println("database " + database);
    }

    static Database.Config config(String host, String database, String user, String name) {
        return Database.Config.of("jdbc:postgresql://" + host + "/" + database, user, null, name).withPool(4);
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

    /** A record as its toString; a map session with its capabilities' keys sorted, and a staff actor, spelled out. */
    static String text(Object o) {
        if (o instanceof Accounts.MapSession s) {
            List<String> caps = s.capabilities().stream().map(c -> c.key()).sorted().toList();
            return "MapSession[id=" + s.id() + ", token=" + s.token() + ", expiresMs=" + s.expiresMs() + ", username="
                    + s.username() + ", group=" + s.group() + ", groupName=" + s.groupName() + ", staff=" + s.staff()
                    + ", characters=" + s.characters() + ", capabilities=" + caps + ", userId=" + s.userId() + ", via="
                    + s.via() + ", banned=" + s.banned() + "]";
        }
        if (o instanceof StaffActor a) {
            return "StaffActor[userId=" + a.userId() + ", name=" + a.name() + ", group=" + a.group() + ", session="
                    + a.session() + ", peer=" + a.peer() + ", provider=" + a.provider() + ", signedInMs=" + a.signedInMs()
                    + "]";
        }
        return String.valueOf(o);
    }

    void run() throws Exception {
        Accounts a = accounts;
        Launchers l = a.launchers();

        // Names and their rules.
        for (String n : new String[] {"Zezima", "Mod Steve", "a", "", "abcdefghijklm", "ab_cd", "Admin", "  Pad ", "x y",
            "Kestrel"}) {
            say("nameRule " + n, () -> a.nameRule(n));
            say("nameRuleCode " + n, () -> a.nameRuleCode(n, false) + " " + a.nameRuleCode(n, true));
            say("nameCheck " + n, () -> a.nameCheck(n));
            say("nameCheck admin " + n, () -> a.nameCheck(n, true));
        }
        say("passwordRule", () -> Accounts.passwordRule(null) + " | " + Accounts.passwordRule("short") + " | "
                + Accounts.passwordRule("hunter22") + " | " + Accounts.passwordRule("x".repeat(21)) + " | "
                + Accounts.passwordRule("pass word"));
        say("bannedAt", () -> Accounts.bannedAt(0, NOW) + " " + Accounts.bannedAt(-1, NOW) + " " + Accounts.bannedAt(NOW, NOW)
                + " " + Accounts.bannedAt(NOW + 1, NOW));

        // Accounts made.
        say("create Kestrel", () -> a.create("Kestrel", "hunter22", "10.0.0.1"));
        say("create kestrel again", () -> a.create("kestrel", "hunter22", "10.0.0.1"));
        say("create short password", () -> a.create("Shorty", "abc", "10.0.0.1"));
        say("create bad name", () -> a.create("x!", "hunter22", "10.0.0.1"));
        say("create Plain Joe", () -> a.create("Plain Joe", "hunter22", "0.0.0.0"));
        say("create Mod Bob", () -> a.create("Mod Bob", "hunter22", "10.0.0.2"));
        say("create Mod Bob admin", () -> a.create("Mod Bob", "hunter22", "10.0.0.2", true));
        say("nameCheck Kestrel", () -> a.nameCheck("Kestrel"));
        long kestrel = a.lookup("Kestrel").userId();
        long joe = a.lookup("Plain Joe").userId();
        say("createFor Kestrel Two", () -> a.createFor(kestrel, "Kestrel Two", "10.0.0.3", false));
        say("createFor taken", () -> a.createFor(kestrel, "Plain Joe", "10.0.0.3", false));
        say("createFor no user", () -> a.createFor(9999, "Nobody Here", "10.0.0.3", false));
        say("lookup Kestrel", () -> a.lookup("Kestrel"));
        say("lookup nobody", () -> a.lookup("Nobody"));

        // Passwords, groups, bans and mutes.
        say("setPassword", () -> {
            a.setPassword("Kestrel", "newpass1");
            return "ok";
        });
        say("setPassword short", () -> {
            a.setPassword("Kestrel", "ab");
            return "ok";
        });
        say("setPassword nobody", () -> {
            a.setPassword("Nobody", "newpass1");
            return "ok";
        });
        say("setGroup Moderator", () -> a.setGroup("Kestrel", "Moderator", false));
        say("setGroup 8", () -> a.setGroup("Plain Joe", "8", false));
        say("setGroup Admin", () -> a.setGroup("Plain Joe", "Admin", false));
        say("setGroup Admin owner", () -> a.setGroup("Plain Joe", "admin", true));
        say("setGroup Wizard", () -> a.setGroup("Plain Joe", "Wizard", false));
        say("setGroup 10", () -> a.setGroup("Plain Joe", "10", false));
        say("setGroup nobody", () -> a.setGroup("Nobody", "10", false));
        say("ban 5", () -> a.ban("Plain Joe", 5, "op"));
        say("lookup banned", () -> a.lookup("Plain Joe"));
        say("ban for good", () -> a.ban("Plain Joe", -1, null));
        say("ban 0", () -> a.ban("Plain Joe", 0, "op"));
        say("unban", () -> a.unban("Plain Joe"));
        say("unban again", () -> a.unban("Plain Joe"));
        say("unban nobody", () -> a.unban("Nobody"));
        say("mute 10", () -> a.mute("Plain Joe", 10, false));
        say("mute global for good", () -> a.mute("Plain Joe", -1, true));
        say("mute lift", () -> a.mute("Plain Joe", 0, false));
        say("mute -5", () -> a.mute("Plain Joe", -5, false));
        say("lookup muted", () -> a.lookup("Plain Joe"));

        // Renames.
        say("rename voluntary", () -> a.rename("Kestrel Two", "Kestrel Three", false, null, "op"));
        say("rename inappropriate", () -> a.rename("Kestrel Three", "Kes Four", true, "offensive", "op"));
        say("rename taken", () -> a.rename("Kes Four", "Plain Joe", false, null, "op"));
        say("rename case", () -> a.rename("Kes Four", "kes four", false, null, "op"));
        say("rename admin-only", () -> a.rename("kes four", "Mod Kes", false, null, "op"));
        say("rename admin-only given", () -> a.rename("kes four", "Mod Kes", false, null, "op", true));
        say("rename nobody", () -> a.rename("Nobody", "Someone", false, null, "op"));
        say("rename bad", () -> a.rename("Mod Kes", "x!", false, null, "op"));
        say("lookup renamed", () -> a.lookup("Mod Kes"));

        // The world map's sessions.
        say("operatorSession too long", () -> a.operatorSession(kestrel, Duration.ofDays(30).plusHours(1), "check", EVERYONE));
        say("operatorSession zero", () -> a.operatorSession(kestrel, Duration.ZERO, "check", EVERYONE));
        say("operatorSession nobody", () -> a.operatorSession(9999, Duration.ofHours(1), "check", EVERYONE));
        say("operatorSession off", () -> a.operatorSession(kestrel, Duration.ofHours(1), "check", OPERATOR_OFF));
        say("operatorSession part of an hour", () -> a.operatorSession(kestrel, Duration.ofMinutes(90), "check", EVERYONE));
        say("operatorSession no label", () -> a.operatorSession(kestrel, Duration.ofHours(1), null, EVERYONE));
        say("operatorSession blank label", () -> a.operatorSession(kestrel, Duration.ofHours(1), " \t ", EVERYONE));
        say("operatorSession long label", () -> a.operatorSession(kestrel, Duration.ofHours(1), "x".repeat(41), EVERYONE));
        say("operatorSession control label", () -> a.operatorSession(kestrel, Duration.ofHours(1), "a\u0085b", EVERYONE));
        Accounts.MapSession mod = a.operatorSession(kestrel, Duration.ofHours(2), "check", EVERYONE);
        answers.add("operatorSession Kestrel: " + text(mod));
        Accounts.MapSession player = a.operatorSession(joe, Duration.ofHours(1), "check", EVERYONE);
        answers.add("operatorSession Joe: " + text(player));
        say("mapResolve", () -> a.mapResolve(mod.token(), STAFF));
        say("mapResolve player staff", () -> a.mapResolve(player.token(), STAFF));
        say("mapResolve player everyone", () -> a.mapResolve(player.token(), EVERYONE));
        say("mapResolve null", () -> a.mapResolve(null, STAFF));
        say("mapResolve garbage", () -> a.mapResolve("not a token", STAFF));
        say("mapResolve unknown", () -> a.mapResolve("A".repeat(43), STAFF));
        say("mapSession", () -> a.mapSession(mod.id(), STAFF));
        say("mapSession unknown", () -> a.mapSession("0".repeat(32), STAFF));
        say("staffActor", () -> a.staffActor(mod.token(), "10.0.0.7", STAFF));
        say("staffActor player", () -> a.staffActor(player.token(), "10.0.0.7", EVERYONE));
        say("staffActor garbage", () -> a.staffActor("garbage", "10.0.0.7", STAFF));
        say("sessionsOf", () -> a.sessionsOf(kestrel, STAFF));
        now.addAndGet(30 * MINUTE);
        say("mapResolve later", () -> a.mapResolve(mod.token(), STAFF));
        StaffActor staff = a.staffActor(mod.token(), "10.0.0.7", STAFF);
        say("viewAs Joe staff only", () -> a.viewAs(staff, joe, "Mozilla/5.0 test", STAFF));
        say("viewAs Joe", () -> a.viewAs(staff, joe, "Mozilla/5.0 test", EVERYONE));
        say("viewAs self", () -> a.viewAs(staff, kestrel, "Mozilla/5.0 test", EVERYONE));
        say("viewAs nobody", () -> a.viewAs(staff, 9999, "Mozilla/5.0 test", EVERYONE));
        say("sessionsOf Joe", () -> a.sessionsOf(joe, EVERYONE));
        say("mapSessionRescoped", () -> {
            a.mapSessionRescoped(mod.id(), now.get());
            return "ok";
        });
        say("endSessionOf other", () -> a.endSessionOf(joe, mod.id(), "logout"));
        say("endSessionOf", () -> a.endSessionOf(joe, player.id(), "logout"));
        say("mapLogout gone", () -> {
            a.mapLogout(player.id(), "logout");
            return "ok";
        });
        Accounts.MapSession second = a.operatorSession(kestrel, Duration.ofHours(1), "check", EVERYONE);
        say("mapLogoutByToken", () -> a.mapLogoutByToken(second.token(), "logout"));
        say("mapLogoutByToken again", () -> a.mapLogoutByToken(second.token(), "logout"));
        say("mapLogoutByToken garbage", () -> a.mapLogoutByToken("garbage", "logout"));
        say("logoutUser Joe", () -> a.logoutUser(joe, "revoked"));
        say("ban Kestrel", () -> a.ban("Kestrel", 5, "op"));
        say("mapResolve banned", () -> a.mapResolve(mod.token(), STAFF));
        say("unban Kestrel", () -> a.unban("Kestrel"));
        say("setGroup demoted", () -> a.setGroup("Kestrel", "10", false));
        say("mapResolve demoted", () -> a.mapResolve(mod.token(), EVERYONE));
        say("setGroup promoted", () -> a.setGroup("Kestrel", "Moderator", false));
        now.addAndGet(3 * 60 * MINUTE);
        Accounts.MapSession third = a.operatorSession(kestrel, Duration.ofHours(1), "check", EVERYONE);
        answers.add("operatorSession third: " + text(third));
        say("logoutUser Kestrel", () -> a.logoutUser(kestrel, "revoked"));

        // Operator sessions: a label, the operator's end, and the policy turned off.
        Accounts.MapSession labelled = a.operatorSession(joe, Duration.ofDays(30), "  Claude test \u00e9\uD83D\uDE00  ", EVERYONE);
        answers.add("operatorSession labelled: " + text(labelled));
        say("sessionsOf labelled", () -> a.sessionsOf(joe, EVERYONE));
        say("endOperatorSession other user's", () -> a.endOperatorSession(kestrel, labelled.id()));
        say("endOperatorSession unknown", () -> a.endOperatorSession(joe, "0".repeat(32)));
        say("endOperatorSession", () -> a.endOperatorSession(joe, labelled.id()));
        say("endOperatorSession again", () -> a.endOperatorSession(joe, labelled.id()));
        Accounts.MapSession lapsing = a.operatorSession(joe, Duration.ofHours(1), "off soon", EVERYONE);
        say("sessionsOf operator sessions off", () -> a.sessionsOf(joe, OPERATOR_OFF));
        say("mapSession operator sessions off", () -> a.mapSession(lapsing.id(), OPERATOR_OFF));
        say("mapResolve operator sessions off", () -> a.mapResolve(lapsing.token(), OPERATOR_OFF));
        say("mapResolve operator sessions on again", () -> a.mapResolve(lapsing.token(), EVERYONE));
        say("sessionsOf after", () -> a.sessionsOf(joe, EVERYONE));

        // Login tokens, kicks and logouts.
        say("mintLoginTokens", () -> a.mintLoginTokens(List.of("Kestrel", "Mod Kes"), 30 * DAY));
        say("mintLoginTokens nobody", () -> a.mintLoginTokens(List.of("Kestrel", "Nobody"), 30 * DAY));
        say("kick", () -> a.kick("Kestrel", "op"));
        say("kick nobody", () -> a.kick("Nobody", "op"));
        say("logOut", () -> a.logOut("Kestrel", "op"));
        say("logOut nobody", () -> a.logOut("Nobody", "op"));

        // Launchers.
        say("device bad label", () -> l.device("launcher", "a\u202Eb", "10.0.0.9", 10 * MINUTE));
        Launchers.Device dev = l.device("launcher", "  Home PC ", "10.0.0.9", 10 * MINUTE);
        answers.add("device: " + text(dev));
        say("poll pending", () -> l.poll(dev.deviceCode(), "10.0.0.9", 5_000, 60_000));
        say("poll slow", () -> l.poll(dev.deviceCode(), "10.0.0.9", 5_000, 60_000));
        say("poll unknown", () -> l.poll("B".repeat(43), "10.0.0.9", 5_000, 60_000));
        say("poll garbage", () -> l.poll("garbage", "10.0.0.9", 5_000, 60_000));
        say("link wrong", () -> l.link(kestrel, "BBBB-BBBB", true));
        say("link look", () -> l.link(kestrel, dev.userCode().toLowerCase(java.util.Locale.ROOT), false));
        now.addAndGet(10_000);
        say("link approve", () -> l.link(kestrel, dev.userCode().substring(0, 4) + "-" + dev.userCode().substring(4), true));
        now.addAndGet(10_000);
        Launchers.Poll polled = l.poll(dev.deviceCode(), "10.0.0.9", 5_000, 60_000);
        answers.add("poll approved: " + text(polled));
        say("poll after", () -> l.poll(dev.deviceCode(), "10.0.0.9", 5_000, 60_000));
        if (polled instanceof Launchers.Poll.Approved ok) {
            Launchers.SignedIn in = ok.session();
            say("resolve", () -> l.resolve(in.token(), "10.0.0.10"));
            say("resolve garbage", () -> l.resolve("garbage", "10.0.0.10"));
            say("relabel", () -> l.relabel(kestrel, in.handle(), "Laptop"));
            say("relabel other", () -> l.relabel(joe, in.handle(), "Laptop"));
            say("relabel bad", () -> l.relabel(kestrel, in.handle(), "  "));
            say("sessions", () -> l.sessions(kestrel));
            say("sessions Joe", () -> l.sessions(joe));
            say("revoke other", () -> l.revoke(joe, in.handle()));
            say("revoke", () -> l.revoke(kestrel, in.handle()));
            say("revoke again", () -> l.revoke(kestrel, in.handle()));
            say("resolve revoked", () -> l.resolve(in.token(), "10.0.0.10"));
        }
        Launchers.Device denied = l.device("runner", "Box", "10.0.0.11", 10 * MINUTE);
        say("deny wrong", () -> {
            l.deny(joe, "CCCC-CCCC");
            return "ok";
        });
        say("deny", () -> {
            l.deny(joe, denied.userCode());
            return "ok";
        });
        say("poll denied", () -> l.poll(denied.deviceCode(), "10.0.0.11", 5_000, 60_000));
        Launchers.Device lapsed = l.device("runner", "Box", "10.0.0.11", MINUTE);
        now.addAndGet(2 * MINUTE);
        say("link lapsed", () -> l.link(joe, lapsed.userCode(), true));
        say("poll lapsed", () -> l.poll(lapsed.deviceCode(), "10.0.0.11", 5_000, 60_000));
        for (int i = 0; i < 11; i++) {
            int n = i;
            say("link miss " + n, () -> l.link(joe, "DDDD-DDD" + (char) ('B' + n), true));
        }
        now.addAndGet(11 * MINUTE);
        say("link after the window", () -> l.link(joe, "DDDD-DDDB", true));

        // An export that is not one.
        say("importExport garbage", () -> a.importExport("not a zip".getBytes(StandardCharsets.UTF_8), null));
        say("importExport empty", () -> a.importExport(new byte[0], "Someone"));
    }
}
