import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.Partitions;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.bus.PgBus;
import java.nio.charset.StandardCharsets;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.OptionalInt;
import java.util.function.Consumer;

/**
 * The Java side of rust/backbone/tests/bus_parity.rs, run on the server's jar against the Postgres the test started:
 * {@code BusParity.java <host:port> <user>} makes a scratch database, runs the script below on it through the Java
 * deployment, its bus in the database stepped, and prints {@code database <name>} and then a line for each answer. The
 * Rust test runs the same script through the Rust deployment, compares the answers, and compares each database's
 * statements. What the test itself changes runs on a connection named {@code fastrsc test}, which neither compares.
 */
public class BusParity {

    static final long DAY = 86_400;
    /** 2026-11-18 (UTC), as the game clock's seconds count days. */
    static final long D = 20_775;

    static final List<String> out = new ArrayList<>();

    public static void main(String[] args) throws Exception {
        String host = args[0];
        String user = args[1];
        Database.Config scratch = Database.scratch(
                Database.Config.of("jdbc:postgresql://" + host + "/postgres", user, null, "fastrsc parity").withPool(4), "jbus");
        String url = scratch.url();
        System.out.println("database " + url.substring(url.lastIndexOf('/') + 1));
        Database db = Database.open(scratch);
        try (Connection test = DriverManager.getConnection(url + "?ApplicationName=fastrsc%20test", user, null)) {
            test.setAutoCommit(true);
            script(db, sql -> {
                try (Statement s = test.createStatement()) {
                    s.execute(sql);
                } catch (java.sql.SQLException e) {
                    throw new IllegalStateException(sql, e);
                }
            });
        }
        for (String line : out) {
            System.out.println(line);
        }
    }

    static Message text(int to, String s) {
        return Message.of(to, 7, s.getBytes(StandardCharsets.UTF_8));
    }

    static String body(Message m) {
        return new String(m.body(), StandardCharsets.UTF_8);
    }

    static String message(Message m) {
        String key = m.key() == null ? "-" : m.key().key() + "/" + m.key().scope() + "@" + m.key().epoch() + (m.key().retire() ? " retire" : "");
        return m.id() + " " + m.from() + "/" + m.instance() + ">" + m.to() + " kind " + m.kind() + " " + key + " [" + body(m) + "]";
    }

    static String state(Endpoint.Snapshot s) {
        List<String> kept = new ArrayList<>();
        for (Message m : s.state()) {
            kept.add(message(m));
        }
        return "head " + s.head() + " " + kept;
    }

    static void arrived(String name, WorldNode w) {
        List<String> got = new ArrayList<>();
        for (Endpoint.Delivery d : w.endpoint().arrived()) {
            got.add(switch (d) {
                case Endpoint.Delivery.Received r -> message(r.message());
                case Endpoint.Delivery.WorldDown down -> "down " + down.world() + "/" + down.instance();
                case Endpoint.Delivery.Resync r -> "resync " + state(r.snapshot());
            });
        }
        out.add("arrived " + name + " " + got + " through " + w.endpoint().readThrough());
    }

    static void step(WorldNode... worlds) {
        for (WorldNode w : worlds) {
            w.endpoint().flush().join();
        }
        for (WorldNode w : worlds) {
            w.endpoint().catchUp().join();
        }
    }

    static String pass(Partitions.Pass p) {
        return "pass ran " + p.ran() + " made " + p.made() + " indexed " + p.indexed() + " dropped " + p.dropped() + " closed " + p.closed();
    }

    static void script(Database db, Consumer<String> exec) throws Exception {
        PgBus bus = new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200));
        Deployment d = new Deployment(db, bus, Duration.ofSeconds(30), Duration.ofMinutes(10));
        d.defineRealm("radium");
        d.defineRealm("kimchi");
        WorldNode one = d.register(1, "One", "radium", false);
        WorldNode two = d.register(2, "Two", "radium", false);
        WorldNode three = d.register(3, "Three", "kimchi", false);
        out.add("instances " + one.instance() + " " + two.instance() + " " + three.instance() + " realms " + one.realmId() + " "
                + three.realmId());
        out.add("joined three " + state(three.endpoint().joined()));

        one.endpoint().post(text(Message.EVERY_WORLD, "a1"));
        two.endpoint().post(text(1, "b1 to one"));
        one.endpoint().post(text(Message.EVERY_WORLD, "k5 epoch 2").keyed(5, 0, 2, false));
        two.endpoint().post(text(Message.EVERY_WORLD, "k5 epoch 1").keyed(5, 0, 1, false));
        two.endpoint().post(text(Message.EVERY_WORLD, "k7").keyed(7, 0, 1, false));
        two.endpoint().post(text(Message.EVERY_WORLD, "k7 retired").keyed(7, 0, 1, true));
        one.endpoint().post(text(Message.EVERY_WORLD, "k5 scope 2").keyed(5, 2, 1, false));
        three.endpoint().post(text(2, "c1 to two"));
        step(one, two, three);
        arrived("one", one);
        arrived("two", two);
        arrived("three", three);

        out.add("announced within " + db.tx(c -> bus.announceWithin(c, text(Message.EVERY_WORLD, "imported"))));
        out.add("posted within " + db.tx(c -> three.endpoint().postWithin(c, text(Message.EVERY_WORLD, "c2 within").keyed(9, 0, 1, false))));
        step(one, two, three);
        arrived("one", one);
        arrived("two", two);
        arrived("three", three);

        d.link(1, one.instance(), "link one");
        d.link(2, one.instance(), "not two's instance");
        out.add("links " + d.links());
        Deployment.MapTokenKey key = d.mapTokenKey();
        out.add("map key " + key.id() + " of " + key.secret().length + " bytes");
        out.add("map secret " + Arrays.equals(d.mapTokenSecret(key.id()), key.secret()) + " none " + (d.mapTokenSecret(key.id() + 1) == null));
        Deployment.MapTokenKey again = d.mapTokenKey();
        out.add("map key again " + again.id() + " " + Arrays.equals(again.secret(), key.secret()));

        exec.accept("UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 1");
        out.add("two reaped " + two.heartbeat());
        one.endpoint().post(text(Message.EVERY_WORLD, "from the grave"));
        step(one, two, three);
        out.add("one fenced " + one.endpoint().fenced() + " " + one.heartbeat() + " " + one.fenced());
        arrived("two", two);
        arrived("three", three);
        out.add("three reaped " + three.heartbeat());

        WorldNode four = d.register(4, "Four", "radium", false);
        out.add("joined four " + state(four.endpoint().joined()));
        try {
            d.register(2, "Two", "radium", false);
            out.add("two registered again");
        } catch (RuntimeException e) {
            out.add("two refused");
        }
        WorldNode twoAgain = d.register(2, "Two again", "radium", true);
        out.add("two taken over " + (twoAgain.instance() != two.instance()) + " joined " + state(twoAgain.endpoint().joined()));
        out.add("old two beat " + two.heartbeat() + " fenced " + two.fenced());
        twoAgain.endpoint().post(text(Message.EVERY_WORLD, "two again"));
        step(twoAgain, three, four);
        arrived("two again", twoAgain);
        arrived("three", three);
        arrived("four", four);

        // Four is left behind the pruning.
        twoAgain.endpoint().post(text(Message.EVERY_WORLD, "before the pruning"));
        twoAgain.endpoint().post(text(Message.EVERY_WORLD, "k11").keyed(11, 0, 1, false));
        twoAgain.endpoint().flush().join();
        three.endpoint().catchUp().join();
        arrived("three", three);
        exec.accept("UPDATE bus_messages SET posted_at = now() - interval '1 hour'");
        try (Connection c = db.connection()) {
            out.add("pruned " + PgBus.prune(c, Duration.ofMinutes(10)));
            c.commit();
        }
        three.endpoint().post(text(Message.EVERY_WORLD, "after the pruning"));
        three.endpoint().flush().join();
        four.endpoint().catchUp().join();
        arrived("four", four);
        twoAgain.endpoint().catchUp().join();
        arrived("two again", twoAgain);
        out.add("four fenced " + four.endpoint().fenced());

        List<String> logged = new ArrayList<>();
        for (long day : new long[] {D - 1, D, D + 3}) {
            out.add(pass(Partitions.upkeep(db, day * DAY + DAY / 2, OptionalInt.of(2), OptionalInt.of(200), logged::add)));
        }
        out.add(pass(Partitions.upkeep(db, null, OptionalInt.empty(), OptionalInt.empty(), logged::add)));
        out.add("partitions logged " + logged);

        four.close();
        twoAgain.close();
        two.close();
        three.close();
        one.close();
        out.add("links " + d.links());
        d.close();
    }
}
