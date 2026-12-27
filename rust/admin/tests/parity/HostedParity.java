import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.HostedBots;
import fastrsc.backbone.admin.HostedRefused;
import fastrsc.backbone.admin.ScriptFiles;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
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
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The Java side of rust/admin/tests/hosted_parity.rs, run on the deployment's jar against the Postgres the test
 * started: {@code seed <host:port> <user> <out>} makes a scratch database, opens a deployment on it (Postgres's bus,
 * stepped, both realms, radium's new characters' defaults set, a world of each realm) and {@code Accounts} on the
 * script's clock, and runs the script of ScriptFiles' and HostedBots' calls on it, each answer a line of {@code
 * <out>/java.answers}: a record as its {@code toString}, a {@code HostedRefused} as {@code hosted <status> <error>
 * <message> <details in key order>}, any other exception as {@code thrown <class> <message>}. What the script sets up
 * outside the classes goes on a connection of its own, named {@code fastrsc test}, whose statements the comparison
 * leaves out.
 */
public final class HostedParity {

    static final long NOW = 2_000_000_000_000L;

    final List<String> answers = new ArrayList<>();
    final AtomicLong now = new AtomicLong(NOW);
    Accounts accounts;
    Database db;
    Connection test;

    public static void main(String[] args) throws Exception {
        if (!args[0].equals("seed")) {
            throw new IllegalArgumentException(args[0]);
        }
        Database.Config scratch = Database.scratch(config(args[1], "postgres", args[2], "fastrsc hosted parity"), "jhost");
        String database = scratch.url().substring(scratch.url().lastIndexOf('/') + 1);
        HostedParity p = new HostedParity();
        Database db = Database.open(scratch);
        p.db = db;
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
        } catch (HostedRefused h) {
            answer = "hosted " + h.status() + " " + h.error() + " " + h.getMessage() + " " + new TreeMap<>(h.details());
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

    static byte[] sha(int from) {
        byte[] b = new byte[32];
        for (int i = 0; i < 32; i++) {
            b[i] = (byte) (from + i * 7);
        }
        return b;
    }

    void run() throws Exception {
        sql("UPDATE realms SET new_x = 216, new_y = 451, new_level = '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}',"
                + " new_xp = '{0,0,0,4000,0,0,0,0,0,0,0,0,0,0,0,0,0,0}' WHERE name = 'radium'");
        sql("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, 'World 1', 1, true,"
                + " now() + interval '1 day', now() FROM realms WHERE name = 'radium'");
        sql("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 2, id, 'World 2', 2, true,"
                + " now() + interval '1 day', now() FROM realms WHERE name = 'kimchi'");
        ScriptFiles f = accounts.scripts();
        HostedBots h = accounts.hosted();
        accounts.create("Hoster", "hunter22", "10.0.0.1");
        accounts.create("Other", "hunter22", "10.0.0.2");
        long user = accounts.lookup("Hoster").userId();
        long other = accounts.lookup("Other").userId();
        accounts.createFor(user, "Hoster Two", "10.0.0.1", false);
        accounts.createFor(user, "Hoster Six", "10.0.0.1", false);

        // Script files.
        say("list empty", () -> f.list(user));
        say("write new", () -> f.write(user, "scripts/main.ts", "main()", 0, 9));
        say("write stale new", () -> f.write(user, "scripts/main.ts", "main(2)", 0, 9));
        say("write stale", () -> f.write(user, "scripts/main.ts", "main(2)", 7, 9));
        say("write", () -> f.write(user, "scripts/main.ts", "main(2)", 1, 9));
        say("write lib", () -> f.write(user, "lib/util.ts", "util()", 0, 8));
        say("write other user", () -> f.write(other, "scripts/main.ts", "theirs", 0, 9));
        say("write no user", () -> f.write(9999, "scripts/main.ts", "nobody", 0, 9));
        say("write bad path", () -> f.write(user, "a//b", "x", 0, 9));
        say("write nul", () -> f.write(user, "a", "x\0y", 0, 9));
        say("write api", () -> f.write(user, "a", "x", 0, 10));
        say("write too big", () -> f.write(user, "big", "x".repeat(128 * 1024 + 1), 0, 9));
        say("list", () -> f.list(user));
        say("read", () -> f.read(user, "scripts/main.ts"));
        say("read missing", () -> f.read(user, "scripts/none.ts"));
        say("read bad path", () -> f.read(user, null));
        say("all", () -> f.all(user));
        say("all no user", () -> f.all(9999));
        say("rename onto a file", () -> f.rename(user, "lib/util.ts", "scripts/main.ts", 3));
        say("rename stale", () -> f.rename(user, "lib/util.ts", "lib/u.ts", 1));
        say("rename missing", () -> f.rename(user, "lib/none.ts", "lib/u.ts", 0));
        say("rename same", () -> f.rename(user, "lib/util.ts", "lib/util.ts", 3));
        say("rename", () -> f.rename(user, "lib/util.ts", "lib/u.ts", 3));
        say("delete stale", () -> {
            f.delete(user, "lib/u.ts", 3);
            return "ok";
        });
        say("delete missing", () -> {
            f.delete(user, "lib/none.ts", 0);
            return "ok";
        });
        say("write lib again", () -> f.write(user, "lib/x.ts", "x()", 0, 7));
        say("behind", () -> f.behind());
        ScriptFiles.Text x = f.read(user, "lib/x.ts");
        ScriptFiles.Text u = f.read(user, "lib/u.ts");
        say("migrated unchanged", () -> {
            f.migrated(user, x, null);
            return "ok";
        });
        say("migrated", () -> {
            f.migrated(user, u, "util(9)");
            return "ok";
        });
        say("migrated stale", () -> {
            f.migrated(user, u, "util(10)");
            return "ok";
        });
        say("write lib old", () -> f.write(user, "lib/old.ts", "old()", 0, 3));
        ScriptFiles.Text old = f.read(user, "lib/old.ts");
        say("stuck", () -> {
            f.stuck(user, old, "no rule for it");
            return "ok";
        });
        say("all after", () -> f.all(user));
        say("behind after", () -> f.behind());
        say("delete", () -> {
            f.delete(user, "lib/old.ts", old.version());
            return "ok";
        });
        for (int i = 0; i < 16; i++) {
            int n = i;
            say("write big " + n, () -> f.write(user, "big/" + n, "y".repeat(128 * 1024), 0, 9));
        }
        say("list bytes", () -> f.list(user).size());

        // Hosted bots.
        HostedBots.Compiled one = new HostedBots.Compiled("ir one", sha(1), 3, Map.of("scripts/main.ts", 2L),
                Map.of("scripts/main.ts", "main(2)"));
        HostedBots.Compiled two = new HostedBots.Compiled("ir two", sha(2), 5, Map.of("lib/u.ts", 4L), Map.of("lib/u.ts", "util(9)"));
        say("compiled short sha", () -> new HostedBots.Compiled("ir", new byte[31], 0, Map.of(), Map.of()));
        say("running", () -> h.running(user));
        say("running no user", () -> h.running(9999));
        say("list empty", () -> h.list(user));
        say("check", () -> {
            h.check(user, "radium", "hoster", 1);
            return "ok";
        });
        say("check other realm's world", () -> {
            h.check(user, "radium", "Hoster", 2);
            return "ok";
        });
        say("check no character", () -> {
            h.check(user, "radium", "Other", 1);
            return "ok";
        });
        say("check no realm's character", () -> {
            h.check(user, "kimchi", "Hoster", 2);
            return "ok";
        });
        say("get none", () -> h.get(user, "radium", "Hoster"));
        say("assign", () -> h.assign(user, "radium", "Hoster", 1, "scripts/main.ts", one, "10.0.0.1"));
        say("assign same", () -> h.assign(user, "radium", "Hoster", 1, "scripts/main.ts", one, "10.0.0.1"));
        say("assign new program", () -> h.assign(user, "radium", "hoster", 1, "lib/u.ts", two, "10.0.0.1"));
        say("assign no user", () -> h.assign(9999, "radium", "Hoster", 1, "scripts/main.ts", one, "10.0.0.1"));
        say("assign no world", () -> h.assign(user, "radium", "Hoster", 3, "scripts/main.ts", one, "10.0.0.1"));
        say("assign two", () -> h.assign(user, "radium", "Hoster Two", 1, "scripts/main.ts", one, "10.0.0.1"));
        say("get", () -> h.get(user, "radium", "HOSTER"));
        say("list", () -> h.list(user));
        say("start", () -> h.start(user, "radium", "Hoster", "10.0.0.1"));
        say("start again", () -> h.start(user, "radium", "Hoster", "10.0.0.1"));
        say("start none", () -> h.start(user, "radium", "Nobody", "10.0.0.1"));
        say("running after", () -> h.running(user));
        sql("UPDATE users SET online_limit = 1 WHERE id = " + user);
        say("start past the limit", () -> h.start(user, "radium", "Hoster Two", "10.0.0.1"));
        sql("UPDATE users SET rank = 1 WHERE id = " + user);
        say("start staff", () -> h.start(user, "radium", "Hoster Two", "10.0.0.1"));
        sql("UPDATE users SET rank = 10, online_limit = 2 WHERE id = " + user);
        say("stop", () -> h.stop(user, "radium", "Hoster Two"));
        say("stop again", () -> h.stop(user, "radium", "Hoster Two"));
        say("stop none", () -> h.stop(user, "radium", "Hoster Six"));
        say("stop no character", () -> h.stop(user, "radium", "Other"));
        say("stale", () -> h.stale());
        sql("UPDATE hosted_bots SET api = 8");
        say("stale old", () -> h.stale());
        say("assigned", () -> h.assigned(user));
        say("assigned other", () -> h.assigned(other));
        List<HostedBots.Behind> behind = h.assigned(user).stream().map(HostedBots.Assigned::behind).toList();
        HostedBots.Compiled three = new HostedBots.Compiled("ir three", sha(3), 7, Map.of("lib/u.ts", 4L), Map.of("lib/u.ts", "util(10)"));
        say("migrated", () -> {
            h.migrated(behind.getFirst(), three);
            return "ok";
        });
        say("migrated again", () -> {
            h.migrated(behind.getFirst(), three);
            return "ok";
        });
        say("stuck", () -> {
            h.stuck(behind.getLast(), "cannot rewrite it");
            return "ok";
        });
        say("stuck again", () -> {
            h.stuck(behind.getLast(), "cannot rewrite it");
            return "ok";
        });
        List<HostedBots.Assigned> read = h.assigned(user);
        HostedBots.Compiled four = new HostedBots.Compiled("ir four", sha(4), 9, Map.of("lib/u.ts", 5L), Map.of("lib/u.ts", "util(11)"));
        say("notUpdated", () -> {
            h.notUpdated(read.getFirst(), "does not compile", 9);
            return "ok";
        });
        say("assigned tried", () -> h.assigned(user));
        say("updated", () -> {
            h.updated(read.getFirst(), four);
            return "ok";
        });
        say("updated stale", () -> {
            h.updated(read.getFirst(), three);
            return "ok";
        });
        say("notUpdated stale", () -> {
            h.notUpdated(read.getFirst(), "stale", 10);
            return "ok";
        });
        say("stale after", () -> h.stale());
        say("list after", () -> h.list(user));
        sql("INSERT INTO hosted_user_memory (user_id, version, memory, kept) VALUES (" + user + ", 1, '\\x0102', 12)");
        sql("INSERT INTO hosted_world_memory (user_id, world, base, log, kept) VALUES (" + user + ", 1, '\\x01', '\\x0203', 140)");
        sql("INSERT INTO hosted_memory (character_id, base, log, kept) SELECT ch.id, '\\x01', '', 0 FROM characters ch JOIN accounts a"
                + " ON a.id = ch.account_id WHERE a.username = 'Hoster Six'");
        say("memory", () -> h.memory(user, "radium").stream().map(s -> s.kind() + " " + s.world() + " " + s.character() + " "
                + s.kept() + " " + (s.savedMs() == null ? "null" : "saved")).toList());
        say("memory other", () -> h.memory(other, "radium"));
        say("memory no realm", () -> h.memory(user, "nowhere"));
        say("characterId", () -> h.characterId(user, "radium", "hoster two"));
        say("characterId none", () -> h.characterId(user, "radium", "Other"));
        say("worldOf", () -> h.worldOf("radium", 1));
        say("worldOf other", () -> h.worldOf("radium", 2));
        say("worldOf no realm", () -> h.worldOf("nowhere", 1));
        say("remove", () -> {
            h.remove(user, "radium", "Hoster");
            return "ok";
        });
        say("remove again", () -> {
            h.remove(user, "radium", "Hoster");
            return "ok";
        });
        say("remove no character", () -> {
            h.remove(user, "radium", "Other");
            return "ok";
        });
        say("list end", () -> h.list(user));

        // The bot's seat's address, a bot behind its owner's files, and the reads a realm's JVM makes for the owner's pages.
        short radium;
        try (Statement st = test.createStatement(); java.sql.ResultSet r = st.executeQuery("SELECT id FROM realms WHERE name = 'radium'")) {
            r.next();
            radium = r.getShort(1);
        }
        say("assign addressed", () -> h.assign(user, "radium", "Hoster Six", 1, "scripts/main.ts", one, "2001:db8::6"));
        say("start addressed", () -> h.start(user, "radium", "Hoster Six", "10.0.0.66"));
        say("assign readdressed", () -> h.assign(user, "radium", "Hoster Six", 1, "scripts/main.ts", one, "10.0.0.67"));
        say("write behind", () -> f.write(user, "scripts/main.ts", "main(3)", f.read(user, "scripts/main.ts").version(), 10));
        say("get behind", () -> h.get(user, "radium", "Hoster Six"));
        say("static list", () -> db.snapshot(c -> HostedBots.list(c, user, radium, Set.of("hoster six", "hoster two", "nobody"))));
        say("static list by lowercase names", () -> db.snapshot(c -> HostedBots.list(c, user, radium, Set.of("Hoster Six"))));
        say("static list other realm", () -> db.snapshot(c -> HostedBots.list(c, user, (short) (radium + 1), Set.of("hoster six"))));
        say("static running", () -> db.snapshot(c -> HostedBots.running(c, user)));
        say("static running no user", () -> db.snapshot(c -> HostedBots.running(c, 9999)));
    }
}
