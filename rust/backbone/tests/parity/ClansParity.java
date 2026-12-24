package fastrsc.backbone.social;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.bus.NoBus;
import fastrsc.backbone.bus.PgBus;
import fastrsc.server.social.ClanBook;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.ClanState;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Function;

/**
 * The Java side of rust/backbone/tests/clans_parity.rs, compiled beside the server's jar into this package (the record
 * and the book are package-private) and run against the Postgres the test started: {@code <host:port> <user>}. Each
 * section makes a scratch database ({@code database <section> <name>}), and prints what the record and the books made of
 * a script, a line each; the Rust side runs the same script and prints the same lines, and the statements each sent
 * its databases are compared.
 *
 * <ul>
 *   <li>{@code store}: {@link ClanStore#apply} of every kind of op, its refusals, a failure of the record's own and
 *       the clans as {@link ClanStore#load} reads them;
 *   <li>{@code nobus}, {@code memory}, {@code pg}: {@link SharedClans} stepped as a lockstep host steps it, over each bus:
 *       one world on its own's, two worlds racing on one bus and a third booting mid-way.
 * </ul>
 */
public final class ClansParity {
    static final String[] NAMES = {"Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Gina", "Hank", "Ivy"};

    final String host;
    final String user;

    ClansParity(String host, String user) {
        this.host = host;
        this.user = user;
    }

    public static void main(String[] args) throws Exception {
        ClansParity p = new ClansParity(args[0], args[1]);
        p.store();
        p.books("nobus", db -> new NoBus(Endpoint.Mode.STEPPED), false);
        p.books("memory", db -> new MemoryBus(Endpoint.Mode.STEPPED), true);
        p.books("pg", db -> new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200)), true);
        System.out.flush();
    }

    static void line(String s) {
        System.out.println(s);
    }

    Database scratch(String section) {
        Database.Config server = Database.Config.of("jdbc:postgresql://" + host + "/postgres", user, null, "clans parity").withPool(4);
        Database.Config scratch = Database.scratch(server, "jclans");
        line("database " + section + " " + scratch.url().substring(scratch.url().lastIndexOf('/') + 1));
        return Database.open(scratch);
    }

    static void sql(Database db, String... statements) {
        db.tx(c -> {
            try (Statement s = c.createStatement()) {
                for (String q : statements) {
                    s.execute(q);
                }
            }
            return null;
        });
    }

    static void accounts(Database db) {
        StringBuilder names = new StringBuilder();
        for (String n : NAMES) {
            names.append(names.isEmpty() ? "" : ", ").append('\'').append(n).append('\'');
        }
        sql(db, "INSERT INTO users (label, password, created_ms) SELECT n, 'x', 0 FROM unnest(ARRAY[" + names + "]) n",
                "INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT u.label, -u.id, u.id, 0,"
                        + " '0.0.0.0' FROM users u ORDER BY u.id");
    }

    /** Every clan, in order: id, name, tag, leader, members with ranks and scores, settings, points, version; then the next id. */
    static String describe(ClanState s) {
        StringBuilder b = new StringBuilder();
        for (ClanState.Clan c : s.clans()) {
            b.append(c.id).append(' ').append(c.name).append(' ').append(c.tag).append(" led by ")
                    .append(c.leader == null ? "-" : c.leader.username).append(" [");
            for (ClanState.Member m : c.members) {
                b.append(m.username).append(':').append(m.rank).append(':').append(m.kills).append(':').append(m.deaths).append(' ');
            }
            b.append("] ").append(c.settings[0]).append(c.settings[1]).append(c.settings[2]).append(" p").append(c.points)
                    .append(" v").append(c.version).append(" | ");
        }
        return b.append("next ").append(s.nextId()).toString();
    }

    /** The queries whose rows {@link #rows} prints, each row one text. */
    static final String[] ROWS = {
        "SELECT concat_ws(' ', 'clan', id, name, tag, coalesce(leader, '-'), kick_setting, invite_setting, allow_search_join,"
                + " clan_points, version, deleted, name_key, tag_key) FROM clans ORDER BY id",
        "SELECT concat_ws(' ', 'member', m.clan_id, m.ord, m.username, m.rank, m.kills, m.deaths, m.username_key, a.username)"
                + " FROM clan_members m JOIN accounts a ON a.id = m.account_id ORDER BY m.clan_id, m.ord",
        "SELECT concat_ws(' ', 'next', next_id) FROM clan_book",
        "SELECT concat_ws(' ', 'world', number, clan_item) FROM worlds ORDER BY number",
    };

    static String rows(Database db) {
        return db.tx(c -> {
            StringBuilder b = new StringBuilder();
            try (Statement s = c.createStatement()) {
                for (String q : ROWS) {
                    try (ResultSet rs = s.executeQuery(q)) {
                        while (rs.next()) {
                            b.append(rs.getString(1)).append(" | ");
                        }
                    }
                }
            }
            return b.toString();
        });
    }

    // ---- the record ----

    static String verdict(ClanStore.Verdict v) {
        return (v.accepted() ? "accepted" : "refused") + " " + v.clan() + " v" + v.version() + " " + v.refusal();
    }

    void apply(Database db, ClanOp op) {
        String got;
        try {
            got = verdict(db.tx(c -> ClanStore.apply(c, op)));
        } catch (RuntimeException e) {
            got = "error";
        }
        line("apply " + op + " => " + got);
    }

    void store() {
        Database db = scratch("store");
        accounts(db);
        line("load " + describe(ClanStore.load(db)));
        apply(db, new ClanOp.Create(0, "Greens", "GRN", "Alice"));
        apply(db, new ClanOp.Create(0, "greens", "X", "Bob"));
        apply(db, new ClanOp.Create(0, "Other", "grn", "Bob"));
        apply(db, new ClanOp.Create(0, "Reds", "RED", "alice"));
        apply(db, new ClanOp.Create(-3, "Reds", "RED", "Bob"));
        apply(db, new ClanOp.Join(1, "Carol", 10, -1));
        apply(db, new ClanOp.Join(1, "CAROL", 10, 4));
        apply(db, new ClanOp.Join(2, "Carol", 10, -1));
        apply(db, new ClanOp.Join(9, "Dave", 10, -1));
        apply(db, new ClanOp.Join(1, "Dave", 4, 2));
        apply(db, new ClanOp.Rank(1, "Alice", "Carol", 2));
        apply(db, new ClanOp.Rank(1, "Carol", "Dave", 2));
        apply(db, new ClanOp.Rank(1, "Alice", "ALICE", 0));
        apply(db, new ClanOp.Rank(1, "Alice", "Erin", 0));
        apply(db, new ClanOp.Rank(1, "alice", "carol", 2));
        apply(db, new ClanOp.Rank(9, "Alice", "Carol", 0));
        apply(db, new ClanOp.Settings(1, "Alice", 0, 2));
        apply(db, new ClanOp.Settings(1, "Carol", 1, 0));
        apply(db, new ClanOp.Settings(1, "alice", 2, 0));
        apply(db, new ClanOp.Settings(1, "Alice", 3, 1));
        apply(db, new ClanOp.Chat(1, "Carol", 10, -1, "hello"));
        apply(db, new ClanOp.Chat(9, "Carol", 10, -1, "nobody"));
        apply(db, new ClanOp.Leave(1, "Erin"));
        apply(db, new ClanOp.Join(1, "Ghost", 10, -1));
        apply(db, new ClanOp.Rank(1, "Alice", "carol", 1));
        apply(db, new ClanOp.Leave(1, "CAROL"));
        apply(db, new ClanOp.Create(0, "\u212Aelvin \u0130", "\u00c5ng", "Erin"));
        apply(db, new ClanOp.Create(0, "kelvin i\u0307", "T2", "Frank"));
        apply(db, new ClanOp.Create(0, "Kelvin", "\u00e5NG", "Frank"));
        apply(db, new ClanOp.Create(0, "\u03a3\u03b9\u03b3\u03bc\u03b1", "\u03c2", "Frank"));
        apply(db, new ClanOp.Create(0, "Stra\u00dfe", "\u03c3", "Gina"));
        line("load " + describe(ClanStore.load(db)));
        line("rows " + rows(db));
        apply(db, new ClanOp.Leave(4, "frank"));
        apply(db, new ClanOp.Leave(4, "Frank"));
        apply(db, new ClanOp.Join(4, "Gina", 10, -1));
        // Rows that rank no member leader, as upstream's boot loads them: its changes refused, a leave thrown.
        sql(db, "UPDATE clan_members SET rank = 0 WHERE clan_id = 1");
        line("load " + describe(ClanStore.load(db)));
        apply(db, new ClanOp.Rank(1, "Dave", "Alice", 2));
        apply(db, new ClanOp.Settings(1, "Dave", 0, 0));
        apply(db, new ClanOp.Join(1, "Hank", 10, -1));
        apply(db, new ClanOp.Leave(1, "Hank"));
        apply(db, new ClanOp.Leave(3, "Erin"));
        apply(db, new ClanOp.Leave(1, "Dave"));
        apply(db, new ClanOp.Leave(1, "Alice"));
        line("load " + describe(ClanStore.load(db)));
        line("rows " + rows(db));
        db.close();
    }

    // ---- the books ----

    /** A clan world as the lockstep host steps it, a line for each thing its book tells it. */
    static final class World implements ClanBook.Listener {
        final int number;
        final Endpoint endpoint;
        final SharedClans clans;
        final List<Runnable> actions = new ArrayList<>();

        World(WorldNode node, Database db, Map<String, Integer> elsewhere) {
            this.number = node.number();
            this.endpoint = node.endpoint();
            this.clans = new SharedClans(endpoint, db, n -> elsewhere.containsKey(n), n -> elsewhere.getOrDefault(n, 0));
            clans.listener(this);
            clans.log(l -> line("w" + number + " log " + l.substring(0, l.indexOf(": ", l.indexOf(": ") + 2))));
        }

        void boundary() {
            clans.begin();
            for (Endpoint.Delivery d : endpoint.arrived()) {
                if (d instanceof Endpoint.Delivery.Received r) {
                    Message m = r.message();
                    if (m.kind() == Wire.CLAN || m.kind() == Wire.CLAN_INVITE || m.kind() == Wire.CLAN_NOTE) {
                        clans.received(m);
                    }
                }
            }
            clans.settle();
        }

        void tick() {
            List<Runnable> now = List.copyOf(actions);
            actions.clear();
            now.forEach(Runnable::run);
        }

        void flush() {
            endpoint.flush().join();
            clans.drain();
            endpoint.flush().join();
        }

        void catchUp() {
            endpoint.catchUp().join();
        }

        void submit(ClanOp op) {
            ClanState.Effect e = clans.submit(op);
            line("w" + number + " submit " + op + " => " + effect(e));
        }

        @Override
        public void arrived(ClanState.Effect e) {
            line("w" + number + " arrived " + effect(e));
        }

        @Override
        public void reconciled(List<ClanBook.Refused> refused) {
            StringBuilder b = new StringBuilder();
            for (ClanBook.Refused r : refused) {
                b.append(' ').append(r.op()).append(' ').append(r.reason());
            }
            line("w" + number + " reconciled" + b);
        }

        @Override
        public void elsewhere(String username, boolean online) {}

        @Override
        public void invited(String inviter, int inviterGroup, String invited) {
            line("w" + number + " invited " + inviter + " " + inviterGroup + " " + invited);
        }

        @Override
        public void noted(String to, ClanBook.Note line) {
            line("w" + number + " noted " + to + " " + line.kind() + " " + line.text());
        }

        void state() {
            line("w" + number + " state " + describe(clans.state()));
        }
    }

    static String effect(ClanState.Effect e) {
        return e.op() + " " + e.clan().id + " v" + e.clan().version + " members " + e.clan().members.size()
                + (e.removed() == null ? "" : " removed " + e.removed().username) + (e.leaderLeft() ? " leader left" : "")
                + (e.deleted() ? " deleted" : "");
    }

    static void step(List<World> worlds) {
        worlds.forEach(World::boundary);
        worlds.forEach(World::tick);
        worlds.forEach(World::flush);
        worlds.forEach(World::catchUp);
    }

    static void steps(List<World> worlds, int n) {
        for (int i = 0; i < n; i++) {
            step(worlds);
        }
        worlds.forEach(World::state);
    }

    void books(String section, Function<Database, Endpoint.Bus> bus, boolean shared) {
        Database db = scratch(section);
        accounts(db);
        Deployment d = new Deployment(db, bus.apply(db), Duration.ofDays(1), Duration.ofDays(1));
        d.defineRealm("world");
        WorldNode n1 = d.register(1, "One", "world", true);
        World one = new World(n1, db, Map.of("Erin", 2, "Frank", 2));
        if (!shared) {
            List<World> alone = List.of(one);
            one.actions.add(() -> one.submit(new ClanOp.Create(one.clans.state().nextId(), "Greens", "GRN", "Alice")));
            steps(alone, 2);
            one.actions.add(() -> {
                one.submit(new ClanOp.Join(-1, "Bob", 10, -1));
                one.submit(new ClanOp.Settings(-1, "Alice", 0, 2));
                one.submit(new ClanOp.Chat(-1, "Bob", 10, -1, "hi"));
                line("w1 invite " + one.clans.invite("Alice", 10, "Erin") + " " + one.clans.invite("Alice", 10, "Hank"));
                one.clans.note("Frank", new ClanBook.Note(ClanBook.Note.BOX, "boxed"));
                one.clans.note("Hank", new ClanBook.Note(ClanBook.Note.MESSAGE, "nobody"));
            });
            steps(alone, 2);
            one.actions.add(() -> one.submit(new ClanOp.Join(-1, "Ghost", 10, -1)));
            steps(alone, 2);
            line("load " + describe(ClanStore.load(db)));
            line("rows " + rows(db));
            db.close();
            return;
        }
        WorldNode n2 = d.register(2, "Two", "world", true);
        World two = new World(n2, db, Map.of("Alice", 1, "Dave", 1));
        List<World> both = List.of(one, two);

        one.actions.add(() -> one.submit(new ClanOp.Create(one.clans.state().nextId(), "Greens", "GRN", "Alice")));
        steps(both, 2);
        // The same name made on both worlds in one tick: the bus's order gives it to One, and Two's is refused.
        one.actions.add(() -> one.submit(new ClanOp.Create(one.clans.state().nextId(), "Reds", "RED", "Bob")));
        two.actions.add(() -> two.submit(new ClanOp.Create(two.clans.state().nextId(), "REDS", "RD", "Carol")));
        steps(both, 2);
        // Two joins in one tick: One's first on every world.
        one.actions.add(() -> one.submit(new ClanOp.Join(1, "Dave", 10, -1)));
        two.actions.add(() -> two.submit(new ClanOp.Join(1, "Erin", 10, 3)));
        steps(both, 2);
        // The leader leaves: the first member left leads, on every world.
        one.actions.add(() -> one.submit(new ClanOp.Leave(1, "alice")));
        steps(both, 2);
        // Two clans made in one tick; Two's settings change, made under the id it knew its own clan by, follows it.
        one.actions.add(() -> one.submit(new ClanOp.Create(one.clans.state().nextId(), "Golds", "GLD", "Hank")));
        two.actions.add(() -> {
            int mine = two.clans.submit(new ClanOp.Create(two.clans.state().nextId(), "Blues", "BLU", "Gina")).clan().id;
            two.submit(new ClanOp.Settings(mine, "Gina", 0, 2));
            two.submit(new ClanOp.Rank(mine, "Gina", "Gina", 2));
        });
        steps(both, 2);
        two.actions.add(() -> two.submit(new ClanOp.Chat(1, "Erin", 10, 3, "hello")));
        one.actions.add(() -> {
            line("w1 invite " + one.clans.invite("Dave", 10, "Erin") + " " + one.clans.invite("Dave", 10, "Ivy"));
            one.clans.note("Erin", new ClanBook.Note(ClanBook.Note.BIG_BOX, "big"));
            line("w1 elsewhere " + one.clans.onlineElsewhere("Frank") + " " + one.clans.onlineElsewhere("Ivy"));
        });
        two.actions.add(() -> two.clans.note("Dave", new ClanBook.Note(ClanBook.Note.MESSAGE, "plain")));
        steps(both, 2);
        // A join the record fails on (no identity of that name), and the op after it written.
        one.actions.add(() -> {
            one.submit(new ClanOp.Join(1, "Ghost", 10, -1));
            one.submit(new ClanOp.Join(2, "Frank", 10, -1));
        });
        steps(both, 2);

        // A world boots mid-way: it joins the bus, an op is written, then it loads; reading the op again changes nothing.
        WorldNode n3 = d.register(3, "Three", "world", true);
        one.submit(new ClanOp.Leave(2, "Frank"));
        one.flush();
        World three = new World(n3, db, Map.of());
        List<World> all = List.of(one, two, three);
        two.catchUp();
        three.catchUp();
        steps(all, 2);

        // A create read back before the next op on its clan: the op shows under the record's id, nobody told otherwise.
        int mine = one.clans.submit(new ClanOp.Create(one.clans.state().nextId(), "Teals", "TEL", "Ivy")).clan().id;
        one.flush();
        one.catchUp();
        one.submit(new ClanOp.Settings(mine, "Ivy", 1, 0));
        one.boundary();
        one.state();
        steps(all, 2);
        line("load " + describe(ClanStore.load(db)));
        line("rows " + rows(db));
        db.close();
    }
}
