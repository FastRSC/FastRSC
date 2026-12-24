import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.IpBans;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import java.lang.reflect.Constructor;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The Java side of rust/admin/tests/ip_bans_parity.rs, run on the deployment's jar against the Postgres the test
 * started: {@code seed <host:port> <user> <out>} makes a scratch database, opens a deployment on it (Postgres's bus,
 * stepped, both realms, radium's new characters' defaults set) and {@code Accounts} on the script's clock, and runs
 * the script of IpBans' calls on it, each answer a line of {@code <out>/java.answers}: a record as its {@code
 * toString}, a refusal as {@code refused <kind> <message>}, any other exception as {@code thrown <class> <message>}.
 * What the script sets up outside the classes (an address, a session held) goes on a connection of its own, named
 * {@code fastrsc test}, whose statements the comparison leaves out.
 */
public final class IpBansParity {

    static final long NOW = 2_000_000_000_000L;
    static final long STEP_UP_MS = 10 * 60_000L;
    static final long FOR_GOOD_PAST = 10L * 365 * 1440;
    static final int OWNER = 0;
    static final int ADMIN = 1;
    static final int SUPER_MOD = 2;
    static final int MOD = 3;

    final List<String> answers = new ArrayList<>();
    final AtomicLong now = new AtomicLong(NOW);
    Accounts accounts;
    Connection test;

    public static void main(String[] args) throws Exception {
        if (!args[0].equals("seed")) {
            throw new IllegalArgumentException(args[0]);
        }
        Database.Config scratch = Database.scratch(config(args[1], "postgres", args[2], "fastrsc ip bans parity"), "jipb");
        String database = scratch.url().substring(scratch.url().lastIndexOf('/') + 1);
        IpBansParity p = new IpBansParity();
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
        Properties props = new Properties();
        props.setProperty("user", args[2]);
        props.setProperty("ApplicationName", "fastrsc test");
        try (Connection c = DriverManager.getConnection("jdbc:postgresql://" + args[1] + "/" + database, props)) {
            c.setAutoCommit(true);
            p.test = c;
            p.run();
        }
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
            answer = String.valueOf(call.run());
        } catch (Accounts.Refused r) {
            answer = "refused " + r.kind() + " " + r.getMessage();
        } catch (Exception e) {
            answer = "thrown " + e.getClass().getSimpleName() + " " + e.getMessage();
        }
        answers.add(what + ": " + answer);
    }

    void sql(String statement) throws Exception {
        try (Statement s = test.createStatement()) {
            s.execute(statement);
        }
    }

    static StaffActor actor(long user, String name, int group, long signedInMs) throws Exception {
        Constructor<StaffActor> make = StaffActor.class.getDeclaredConstructor(long.class, String.class, int.class, String.class,
                String.class, String.class, long.class);
        make.setAccessible(true);
        return make.newInstance(user, name, group, "s-" + name, "10.0.0.1", "discord", signedInMs);
    }

    StaffActor staff(String name, int group) throws Exception {
        accounts.create(name, "hunter22", "0.0.0.0");
        accounts.setGroup(name, Integer.toString(group), group == OWNER);
        return actor(accounts.lookup(name).userId(), name, group, NOW);
    }

    void ip(String account, String login, String creation) throws Exception {
        sql("UPDATE characters c SET last_ip = '" + login + "' FROM accounts a WHERE a.id = c.account_id AND a.username = '"
                + account + "'");
        sql("UPDATE accounts SET creation_ip = '" + creation + "' WHERE username = '" + account + "'");
    }

    /** {@code name} held on world 1 of radium, its character's login IP {@code ip}. */
    void online(String name, String ip) throws Exception {
        sql("INSERT INTO game_sessions (account_id, realm, world, instance) SELECT ch.account_id, ch.realm, 1, 1 FROM characters ch"
                + " JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm WHERE a.username = '" + name
                + "' AND r.name = 'radium'");
        ip(name, ip, "10.9.9.9");
    }

    void run() throws Exception {
        sql("UPDATE realms SET new_x = 216, new_y = 451, new_level = '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}',"
                + " new_xp = '{0,0,0,4000,0,0,0,0,0,0,0,0,0,0,0,0,0,0}' WHERE name = 'radium'");
        sql("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, 'World 1', 1, true,"
                + " now() + interval '1 day', now() FROM realms WHERE name = 'radium'");
        IpBans ips = accounts.ipBans();
        StaffActor mod = staff("Heron", MOD);
        StaffActor smod = staff("Kestrel", SUPER_MOD);
        StaffActor admin = staff("Owl", ADMIN);

        // The commands' rules.
        say("set mod", () -> ips.set(mod, false, "10.1.1.1", 60, ""));
        say("lists mod", () -> ips.lists(mod));
        say("set unban smod", () -> ips.set(smod, false, "10.1.1.1", 0, ""));
        say("set permanent mute smod", () -> ips.set(smod, true, "10.1.1.1", -1, ""));
        say("set past a day smod", () -> ips.set(smod, false, "10.1.1.1", 1441, ""));
        say("set localhost", () -> ips.set(smod, false, "127.0.0.1", 60, ""));
        say("set blank", () -> ips.set(admin, false, "  ", 60, ""));
        say("set null", () -> ips.set(admin, true, null, 60, ""));
        say("set below -1", () -> ips.set(admin, false, "10.1.1.1", -2, ""));
        say("set long reason", () -> ips.set(admin, false, "10.1.1.1", 60, "x".repeat(129)));
        say("set ban smod", () -> ips.set(smod, false, "10.1.1.1", 60, "spam"));
        say("set ban for good", () -> ips.set(admin, false, "10.2.2.2", -1, ""));
        say("set mute smod", () -> ips.set(smod, true, "10.4.4.4", 10, " why "));
        say("lists admin", () -> ips.lists(admin));
        say("lists smod", () -> ips.lists(smod));
        say("set lift", () -> ips.set(admin, false, "10.2.2.2", 0, ""));
        say("set ban for good again", () -> ips.set(admin, false, "10.1.1.1", -1, ""));

        // An account's name.
        for (String n : new String[] {"Rex", "Wolf", "Far", "Boss", "Kite"}) {
            accounts.create(n, "hunter22", "0.0.0.0");
        }
        accounts.setGroup("Boss", Integer.toString(SUPER_MOD), false);
        accounts.setGroup("Kite", Integer.toString(SUPER_MOD), false);
        online("Rex", "10.20.2.2");
        online("Boss", "10.5.5.5");
        ip("Wolf", "0.0.0.0", "10.3.3.3");
        ip("Far", "0.0.0.0", "127.0.0.1");
        ip("Kite", "10.6.6.6", "10.6.6.6");
        say("set by name", () -> ips.set(smod, false, "rex", 60, ""));
        say("set by creation ip", () -> ips.set(smod, true, "Wolf", 60, ""));
        say("set webclient-only", () -> ips.set(smod, false, "Far", 60, ""));
        say("set nobody", () -> ips.set(smod, false, "Nobody", 60, ""));
        say("set staff online", () -> ips.set(smod, false, "Boss", 60, ""));
        say("set staff offline", () -> ips.set(smod, true, "Kite", 60, ""));
        say("set staff admin", () -> ips.set(admin, true, "Kite", 60, ""));
        say("set dotted name", () -> ips.set(admin, true, "Kite.", 60, ""));
        say("mute Rex", () -> accounts.mute("Rex", 60, false));
        say("set lift mute", () -> ips.set(admin, true, "10.20.2.2", 0, ""));

        // Reach and step-up.
        StaffActor stale = actor(admin.userId(), "Owl", ADMIN, NOW - STEP_UP_MS - 1);
        say("set stale ban for good", () -> ips.set(stale, false, "10.7.7.7", -1, ""));
        say("set stale mute for good", () -> ips.set(stale, true, "10.7.7.7", Long.MAX_VALUE, ""));
        say("set stale past ten years", () -> ips.set(stale, false, "10.7.7.7", FOR_GOOD_PAST + 1, ""));
        say("set admin ban for good", () -> ips.set(admin, false, "10.7.7.7", -1, ""));
        say("set smod shorter ban", () -> ips.set(smod, false, "10.7.7.7", 1, ""));
        say("set smod shorter mute", () -> ips.set(smod, true, "10.7.7.7", 1, ""));
        say("set admin 3000", () -> ips.set(admin, false, "10.8.8.8", 3000, ""));
        say("set smod a day", () -> ips.set(smod, false, "10.8.8.8", 1440, ""));
        say("set admin 600", () -> ips.set(admin, false, "10.8.8.8", 600, ""));
        say("set smod 60", () -> ips.set(smod, false, "10.8.8.8", 60, ""));
        say("set admin 1", () -> ips.set(admin, false, "10.8.8.8", 1, ""));
        say("set smod hidden reach", () -> ips.set(smod, false, "Wolf", 1, ""));

        // Hosts by their keys.
        say("set ipv6", () -> ips.set(admin, false, "2a01:4f8:1:2a17::99", 60, ""));
        say("set ipv6 /64", () -> ips.set(admin, false, "2a01:04f8:0001:2a42::/64", 60, ""));
        say("set ipv6 /56", () -> ips.set(admin, false, "2a01:4f8:1:2a00::/56", 60, ""));
        say("set ipv6 port", () -> ips.set(admin, false, "[2a01:4f8:1:2a00::1]:443", 60, ""));
        say("set ipv6 /48", () -> ips.set(admin, false, "2a01:4f8:1::/48", 60, ""));
        say("set ipv6 /x", () -> ips.set(admin, false, "2a01:4f8:1::/x", 60, ""));
        say("set ipv4 /24", () -> ips.set(admin, false, "10.0.0.0/24", 60, ""));
        say("set unreadable", () -> ips.set(admin, false, "2a01:zz::1", 60, ""));
        say("set no host", () -> ips.set(admin, false, "0.0.0.0", 60, ""));
        say("set no host v6", () -> ips.set(admin, true, "::", 60, ""));
        accounts.create("Rex Six", "hunter22", "0.0.0.0");
        online("Rex Six", "2a01:4f8:1:2aff:0:0:0:0");
        say("mute Rex Six", () -> accounts.mute("Rex Six", 60, false));
        say("set lift /56", () -> ips.set(admin, true, "2a01:4f8:1:2a00::", 0, ""));
        say("set private", () -> ips.set(admin, false, "10.1.1.3", 60, ""));
        accounts.publicClientsOnly();
        say("set private public only", () -> ips.set(admin, false, "10.1.1.2", 60, ""));
        ip("Rex", "10.7.7.7", "0.0.0.0");
        say("set name no public address", () -> ips.set(admin, false, "Rex", 60, ""));
        say("set public", () -> ips.set(admin, false, "5.6.7.9", 60, ""));
        now.addAndGet(2 * 60 * 60_000L);
        say("lists later", () -> ips.lists(admin));
    }
}
