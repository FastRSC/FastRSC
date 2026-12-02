package fastrsc.backbone.social;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.social.ClanBook;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.ClanState;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;
import org.junit.jupiter.api.Test;

/**
 * The deployment's clans across clan worlds in lockstep, without engines (design §8): every op in one order on every
 * world, a race refused and settled, ops after a clan made in a race named by the record's id, a world booting
 * mid-way passing over what its load already held, and the record equal to what every world holds.
 */
class ClanBookTest {

    /** A clan world as the host steps it: its backbone, and what its book told it. */
    private static final class ClanWorld implements Lockstep.World, ClanBook.Listener {
        final int number;
        final SharedBackbone backbone;
        final List<String> heard = new ArrayList<>();
        final List<Runnable> actions = new ArrayList<>();

        ClanWorld(WorldNode node) {
            this.number = node.number();
            this.backbone = new SharedBackbone(node, List.of(), h -> null, List::of, h -> 0, true);
            backbone.clans().listener(this);
        }

        ClanBook book() {
            return backbone.clans();
        }

        void later(Runnable r) {
            actions.add(r);
        }

        @Override
        public void boundary() {
            backbone.tickBoundary();
        }

        @Override
        public void tick() {
            List<Runnable> now = List.copyOf(actions);
            actions.clear();
            now.forEach(Runnable::run);
        }

        @Override
        public void flush() {
            backbone.flush().join();
        }

        @Override
        public void catchUp() {
            backbone.catchUp().join();
        }

        @Override
        public void arrived(ClanState.Effect e) {
            heard.add("arrived " + e.op() + (e.leaderLeft() ? " leader left" : "") + (e.deleted() ? " deleted" : ""));
        }

        @Override
        public void reconciled(List<ClanBook.Refused> refused) {
            if (!refused.isEmpty()) {
                heard.add("refused " + refused.stream().map(ClanBook.Refused::op).toList());
            }
        }

        @Override
        public void elsewhere(String username, boolean online) {}

        @Override
        public void invited(String inviter, int inviterGroup, String invited) {}

        @Override
        public void noted(String to, ClanBook.Note line) {}
    }

    /** Every clan, in order: id, name, tag, leader, members with ranks, settings, version. */
    static String describe(ClanState s) {
        StringBuilder b = new StringBuilder();
        for (ClanState.Clan c : s.clans()) {
            b.append(c.id).append(' ').append(c.name).append(' ').append(c.tag).append(" led by ").append(c.leader.username).append(" [");
            for (ClanState.Member m : c.members) {
                b.append(m.username).append(':').append(m.rank).append(' ');
            }
            b.append("] ").append(c.settings[0]).append(c.settings[1]).append(c.settings[2]).append(" v").append(c.version).append('\n');
        }
        return b.toString();
    }

    private static String scenario(Function<String, Deployment> deploy) throws Exception {
        String url = Pg.fresh();
        try (Deployment d = deploy.apply(url)) {
            WorldNode n1 = d.register(1, "One", Fixtures.CABBAGE, false);
            WorldNode n2 = d.register(2, "Two", Fixtures.AUTHENTIC, false);
            try (PgCharacterStore store = new PgCharacterStore(n1, Fixtures.defaults(), 1)) {
                for (String name : List.of("Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Gina", "Hank")) {
                    store.create(Fixtures.registration(name, "pw")).join();
                }
            }
            ClanWorld one = new ClanWorld(n1);
            ClanWorld two = new ClanWorld(n2);
            Lockstep lockstep = new Lockstep(List.of(one, two));
            StringBuilder log = new StringBuilder();

            one.later(() -> one.book().submit(new ClanOp.Create(one.book().state().nextId(), "Greens", "GRN", "Alice")));
            lockstep.steps(2);
            // The same name made on both worlds in one tick: the bus's order gives it to One, and Two's is refused.
            one.later(() -> one.book().submit(new ClanOp.Create(one.book().state().nextId(), "Reds", "RED", "Bob")));
            two.later(() -> two.book().submit(new ClanOp.Create(two.book().state().nextId(), "REDS", "RD", "Carol")));
            lockstep.steps(2);
            assertEquals(describe(one.book().state()), describe(two.book().state()));
            // Until the record numbers it, a clan is known on its own world by a negative id.
            assertTrue(two.heard.contains("refused [Create[clan=-1, name=REDS, tag=RD, leader=Carol]]"), two.heard.toString());
            // Two joins in one tick: One's first on every world.
            one.later(() -> one.book().submit(new ClanOp.Join(1, "Dave", 10, -1)));
            two.later(() -> two.book().submit(new ClanOp.Join(1, "Erin", 10, -1)));
            lockstep.steps(2);
            // The leader leaves: the first member left leads, on every world.
            one.later(() -> one.book().submit(new ClanOp.Leave(1, "alice")));
            lockstep.steps(2);
            // Two clans made in one tick get 3 and 4; Two's settings change, made under the id it knew its own clan by, reaches 4.
            one.later(() -> one.book().submit(new ClanOp.Create(one.book().state().nextId(), "Golds", "GLD", "Hank")));
            two.later(() -> {
                int mine = two.book().submit(new ClanOp.Create(two.book().state().nextId(), "Blues", "BLU", "Gina")).clan().id;
                two.book().submit(new ClanOp.Settings(mine, "Gina", 0, 2));
            });
            lockstep.steps(2);
            two.later(() -> two.book().submit(new ClanOp.Chat(1, "Erin", 10, -1, "hello")));
            lockstep.steps(2);
            assertEquals(describe(one.book().state()), describe(two.book().state()));
            log.append(describe(one.book().state()));

            // A world boots mid-way: it joins the bus, an op is written, then it loads; reading the op again changes nothing.
            WorldNode n3 = d.register(3, "Three", Fixtures.CABBAGE, false);
            one.book().submit(new ClanOp.Join(2, "Frank", 10, -1));
            one.flush();
            ClanWorld three = new ClanWorld(n3);
            lockstep = new Lockstep(List.of(one, two, three));
            two.catchUp();
            three.catchUp();
            lockstep.steps(2);
            assertEquals(describe(one.book().state()), describe(three.book().state()));
            assertEquals(describe(one.book().state()), describe(two.book().state()));
            assertEquals(describe(one.book().state()), describe(ClanStore.load(d.db())));
            log.append(describe(three.book().state()));
            for (ClanWorld w : List.of(one, two, three)) {
                log.append("w").append(w.number).append(' ').append(w.heard).append('\n');
            }
            log.append(rows(d));
            n1.close();
            n2.close();
            n3.close();
            return log.toString();
        }
    }

    /**
     * Live: a clan made on a world whose record transaction lands while its answer is lost (the writer's link cut as the
     * commit is held at its end) is applied once. The writer, told the database is out of reach, asks again and finds the
     * op recorded: its maker is shown no refusal, the settings change it made on the new clan before the echo came is the
     * clan's, and every world and the record hold the clan once.
     */
    @Test
    void a_clan_op_whose_commit_answer_was_lost_is_applied_once() throws Exception {
        String url = Pg.fresh();
        try (fastrsc.backbone.TcpProxy proxy = new fastrsc.backbone.TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), url.substring(url.lastIndexOf('/') + 1)), "clans far", Endpoint.Mode.LIVE);
                Deployment near = Fixtures.pg(url, "clans near", Endpoint.Mode.LIVE)) {
            WorldNode n1 = far.register(1, "One", Fixtures.CABBAGE, false);
            WorldNode n2 = near.register(2, "Two", Fixtures.AUTHENTIC, false);
            try (PgCharacterStore store = new PgCharacterStore(n2, Fixtures.defaults(), 1)) {
                store.create(Fixtures.registration("Alice", "pw")).join();
            }
            ClanWorld one = new ClanWorld(n1);
            ClanWorld two = new ClanWorld(n2);
            // The first transaction that makes a clan sleeps at its commit.
            Pg.exec(url, "CREATE SEQUENCE stalls");
            Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " IF nextval('stalls') = 1 THEN PERFORM pg_sleep(2); END IF; RETURN NULL; END $$");
            Pg.exec(url, "CREATE CONSTRAINT TRIGGER stall AFTER INSERT ON clans DEFERRABLE INITIALLY DEFERRED"
                    + " FOR EACH ROW EXECUTE FUNCTION stall()");
            int mine = one.book().submit(new ClanOp.Create(one.book().state().nextId(), "Greens", "GRN", "Alice")).clan().id;
            one.book().submit(new ClanOp.Settings(mine, "Alice", 0, 2));
            String sleeping = "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()";
            live(List.of(one, two), () -> Pg.one(url, sleeping) > 0, "the clan's commit sleeps");
            proxy.partition();
            live(List.of(one, two), () -> Pg.one(url, sleeping) == 0, "the clan's commit lands");
            proxy.heal();
            live(List.of(one, two), () -> Pg.one(url, "SELECT count(*) FROM clans WHERE kick_setting = 2") == 1
                    && describe(one.book().state()).equals(describe(two.book().state())), "the settings change written and read on both");
            live(List.of(one, two), () -> false, null);
            assertEquals(List.of(), one.heard, "what the maker was shown");
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM clans"));
            String held = describe(one.book().state());
            assertEquals("1 Greens GRN led by Alice [Alice:1 ] 211 v2\n", held);
            assertEquals(held, describe(two.book().state()));
            assertEquals(held, describe(ClanStore.load(near.db())));
            n1.close();
            n2.close();
        }
    }

    private interface Check {
        boolean holds() throws Exception;
    }

    /**
     * Live worlds' tick boundaries every 100 ms until {@code done} holds, within 20 s; with no {@code what}, for 2 s
     * whatever holds.
     */
    private static void live(List<ClanWorld> worlds, Check done, String what) throws Exception {
        long deadline = System.nanoTime() + (what == null ? 2_000_000_000L : 20_000_000_000L);
        while (System.nanoTime() < deadline) {
            for (ClanWorld w : worlds) {
                w.boundary();
            }
            if (what != null && done.holds()) {
                return;
            }
            Thread.sleep(100);
        }
        assertTrue(what == null, "not within 20 s: " + what);
    }

    private static String rows(Deployment d) throws Exception {
        StringBuilder b = new StringBuilder();
        try (Connection c = d.db().connection(); Statement s = c.createStatement()) {
            try (ResultSet rs = s.executeQuery("SELECT id, name, leader, kick_setting, version, deleted FROM clans ORDER BY id")) {
                while (rs.next()) {
                    b.append(rs.getInt(1)).append(' ').append(rs.getString(2)).append(' ').append(rs.getString(3)).append(' ')
                            .append(rs.getInt(4)).append(" v").append(rs.getInt(5)).append(rs.getBoolean(6) ? " deleted" : "").append('\n');
                }
            }
            try (ResultSet rs = s.executeQuery("SELECT m.clan_id, m.ord, m.username, m.rank, i.username FROM clan_members m"
                    + " JOIN accounts i ON i.id = m.account_id ORDER BY 1, 2")) {
                while (rs.next()) {
                    b.append(rs.getInt(1)).append('.').append(rs.getInt(2)).append(' ').append(rs.getString(3)).append(':')
                            .append(rs.getInt(4)).append(" (").append(rs.getString(5)).append(")\n");
                }
            }
            c.commit();
        }
        return b.toString();
    }

    @Test
    void one_order_on_every_clan_world() throws Exception {
        String log = scenario(url -> Fixtures.pg(url, "clans", Endpoint.Mode.STEPPED));
        String clans = String.join("\n",
                "1 Greens GRN led by Dave [Dave:1 Erin:0 ] 111 v4",
                "2 Reds RED led by Bob [Bob:1 ] 111 v1",
                "3 Golds GLD led by Hank [Hank:1 ] 111 v1",
                "4 Blues BLU led by Gina [Gina:1 ] 211 v2",
                "");
        assertTrue(log.startsWith(clans), log);
        assertTrue(log.contains("2 Reds RED led by Bob [Bob:1 Frank:0 ] 111 v2"), log);
        assertTrue(log.contains("w1 [arrived Join[clan=1, username=Erin, group=10, preferredIcon=-1]"), log);
        assertTrue(log.contains("arrived Leave[clan=1, username=alice] leader left"), log);
        assertTrue(log.contains("arrived Chat[clan=1, from=Erin, fromGroup=10, fromPreferredIcon=-1, text=hello]"), log);
        assertTrue(log.contains("1.0 Dave:1 (Dave)"), log);
    }

    /**
     * A world's create read back before its next op on that clan, as a live reader can: the op still shows, under the id
     * the record gave the clan, and nobody is told otherwise.
     */
    @Test
    void an_op_on_its_way_follows_its_clan_to_the_record_id() throws Exception {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "clans split", Endpoint.Mode.STEPPED)) {
            WorldNode n1 = d.register(1, "One", Fixtures.CABBAGE, false);
            try (PgCharacterStore store = new PgCharacterStore(n1, Fixtures.defaults(), 1)) {
                store.create(Fixtures.registration("Gina", "pw")).join();
            }
            ClanWorld one = new ClanWorld(n1);
            int mine = one.book().submit(new ClanOp.Create(one.book().state().nextId(), "Blues", "BLU", "Gina")).clan().id;
            one.flush();
            one.catchUp();
            one.book().submit(new ClanOp.Settings(mine, "Gina", 0, 2));
            one.boundary();
            assertEquals("1 Blues BLU led by Gina [Gina:1 ] 211 v2\n", describe(one.book().state()));
            assertEquals(List.of(), one.heard);
            one.flush();
            one.catchUp();
            one.boundary();
            assertEquals("1 Blues BLU led by Gina [Gina:1 ] 211 v2\n", describe(one.book().state()));
            assertEquals(describe(one.book().state()), describe(ClanStore.load(d.db())));
            n1.close();
        }
    }

    private static void identities(WorldNode node, String... names) {
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            for (String name : names) {
                store.create(Fixtures.registration(name, "pw")).join();
            }
        }
    }

    private static final String GHOST_FAILED = "clans of world 1: the record failed on op Join[clan=1, username=Ghost, group=10, preferredIcon=-1], refused: ";

    /**
     * An op the record fails on, a join of a name that is no identity of the deployment ({@link ClanStore#apply}), goes on
     * the bus refused: the failure is logged once, the world that made it settles its view, the other passes over it, and
     * the op after it is written.
     */
    @Test
    void an_op_the_record_fails_on_is_refused_and_the_writer_goes_on() throws Exception {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "clans failing", Endpoint.Mode.STEPPED)) {
            WorldNode n1 = d.register(1, "One", Fixtures.CABBAGE, false);
            WorldNode n2 = d.register(2, "Two", Fixtures.AUTHENTIC, false);
            identities(n1, "Alice", "Bob");
            ClanWorld one = new ClanWorld(n1);
            ClanWorld two = new ClanWorld(n2);
            List<String> logged = new ArrayList<>();
            one.backbone.log(logged::add);
            Lockstep lockstep = new Lockstep(List.of(one, two));
            one.later(() -> one.book().submit(new ClanOp.Create(one.book().state().nextId(), "Greens", "GRN", "Alice")));
            lockstep.steps(2);
            one.later(() -> {
                one.book().submit(new ClanOp.Join(1, "Ghost", 10, -1));
                one.book().submit(new ClanOp.Join(1, "Bob", 10, -1));
            });
            lockstep.steps(2);
            assertTrue(one.heard.contains("refused [Join[clan=1, username=Ghost, group=10, preferredIcon=-1]]"), one.heard.toString());
            assertEquals("1 Greens GRN led by Alice [Alice:1 Bob:0 ] 111 v2\n", describe(one.book().state()));
            assertEquals(describe(one.book().state()), describe(two.book().state()));
            assertEquals(describe(one.book().state()), describe(ClanStore.load(d.db())));
            assertEquals(1, logged.size(), logged.toString());
            assertTrue(logged.get(0).startsWith(GHOST_FAILED), logged.get(0));
            n1.close();
            n2.close();
        }
    }

    /**
     * As {@link #an_op_the_record_fails_on_is_refused_and_the_writer_goes_on}, on a live world's writer thread, Bob's
     * commit slow: the world shows his join at once, so it has settled only once the record holds it too.
     */
    @Test
    void a_live_writer_refuses_an_op_the_record_fails_on_and_goes_on() throws Exception {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "clans failing live", Endpoint.Mode.LIVE)) {
            WorldNode n1 = d.register(1, "One", Fixtures.CABBAGE, false);
            identities(n1, "Alice", "Bob");
            ClanWorld one = new ClanWorld(n1);
            List<String> logged = new java.util.concurrent.CopyOnWriteArrayList<>();
            one.backbone.log(logged::add);
            Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_sleep(2); RETURN NULL; END $$");
            Pg.exec(url, "CREATE CONSTRAINT TRIGGER stall AFTER INSERT ON clan_members DEFERRABLE INITIALLY DEFERRED"
                    + " FOR EACH ROW WHEN (NEW.username = 'Bob') EXECUTE FUNCTION stall()");
            int mine = one.book().submit(new ClanOp.Create(one.book().state().nextId(), "Greens", "GRN", "Alice")).clan().id;
            one.book().submit(new ClanOp.Join(mine, "Ghost", 10, -1));
            one.book().submit(new ClanOp.Join(mine, "Bob", 10, -1));
            String settled = "1 Greens GRN led by Alice [Alice:1 Bob:0 ] 111 v2\n";
            long deadline = System.nanoTime() + 20_000_000_000L;
            while (System.nanoTime() < deadline && !(describe(one.book().state()).equals(settled) && one.heard.stream().anyMatch(h -> h.startsWith("refused"))
                    && describe(ClanStore.load(d.db())).equals(settled))) {
                Thread.sleep(20);
                one.boundary();
            }
            assertEquals(settled, describe(one.book().state()));
            assertTrue(one.heard.contains("refused [Join[clan=1, username=Ghost, group=10, preferredIcon=-1]]"), one.heard.toString());
            assertEquals(settled, describe(ClanStore.load(d.db())));
            assertEquals(1, logged.size(), logged.toString());
            assertTrue(logged.get(0).startsWith(GHOST_FAILED), logged.get(0));
            n1.close();
        }
    }

    /**
     * An op the live writer gives up, its refusal unwritable too, posts no echo: here a chat line past {@code writeUTF}'s
     * 65,535 bytes. The world's next echo is its next op's own, so no op of the world stays pending. Bob leaves after it,
     * and another world takes him back in: this world shows him in, as the record holds him.
     */
    @Test
    void an_op_given_up_leaves_none_of_its_worlds_ops_pending() throws Exception {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "clans given up", Endpoint.Mode.LIVE)) {
            WorldNode n1 = d.register(1, "One", Fixtures.CABBAGE, false);
            WorldNode n2 = d.register(2, "Two", Fixtures.AUTHENTIC, false);
            identities(n1, "Alice", "Bob");
            ClanWorld one = new ClanWorld(n1);
            ClanWorld two = new ClanWorld(n2);
            List<String> logged = new java.util.concurrent.CopyOnWriteArrayList<>();
            one.backbone.log(logged::add);
            int mine = one.book().submit(new ClanOp.Create(one.book().state().nextId(), "Greens", "GRN", "Alice")).clan().id;
            one.book().submit(new ClanOp.Join(mine, "Bob", 10, -1));
            live(List.of(one, two), () -> describe(two.book().state()).contains("Bob:"), "Bob in, on world two");

            one.book().submit(new ClanOp.Chat(1, "Alice", 10, -1, "x".repeat(70_000)));
            one.book().submit(new ClanOp.Leave(1, "Bob"));
            live(List.of(one, two), () -> !describe(two.book().state()).contains("Bob:"), "Bob out, on world two");
            two.book().submit(new ClanOp.Join(1, "Bob", 10, -1));
            live(List.of(one, two), () -> describe(ClanStore.load(d.db())).contains("Bob:")
                    && describe(two.book().state()).equals(describe(ClanStore.load(d.db()))), "Bob back in, on world two");
            live(List.of(one, two), () -> false, null);

            assertTrue(logged.stream().anyMatch(l -> l.contains("given up")), logged.toString());
            assertEquals(describe(ClanStore.load(d.db())), describe(one.book().state()), "world one shows the record");
            n1.close();
            n2.close();
        }
    }

    /** The same ops give the same clans, lines and rows on every run and on either transport. */
    @Test
    void deterministic_on_either_transport() throws Exception {
        String pg = scenario(url -> Fixtures.pg(url, "clans pg", Endpoint.Mode.STEPPED));
        assertEquals(pg, scenario(url -> Fixtures.pg(url, "clans pg again", Endpoint.Mode.STEPPED)));
        assertEquals(pg, scenario(url -> Fixtures.memory(url, "clans memory", new MemoryBus(Endpoint.Mode.STEPPED))));
    }
}
