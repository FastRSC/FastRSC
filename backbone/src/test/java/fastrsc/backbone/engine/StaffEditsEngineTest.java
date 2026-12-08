package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.StaffEdits;
import fastrsc.backbone.admin.TestActors;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.server.GameServer;
import fastrsc.server.GameServers;
import fastrsc.backbone.Fixtures;
import fastrsc.server.login.Logins;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.StaffEdit;
import fastrsc.server.staff.StaffRules;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.function.Function;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Staff edits of characters from the website (docs/staff-edits.md) on a running world over real sockets and Postgres:
 * each made once wherever the character is, an edit asked again by its id answered as before, an order the world sees
 * twice made once, one whose epoch has ended picked again and made once, an edit racing a login made once on whichever
 * side wins, and one whose world died before its save made once on the stored row. Each item op conserves the item's
 * count: what it reads and leaves differ by exactly what it makes or takes. Needs {@code -Dfastrsc.dataRoot}.
 * Website edits are a deliberate deviation (design §2, D-staff-edits).
 */
class StaffEditsEngineTest {

    private static final int COINS = 10;
    private static final int BRONZE_AXE = 87;
    private static final int COOKING = 7;
    private static final int ADMIN = StaffRules.ADMIN;
    private static final int MOD = StaffRules.MOD;
    private static final Duration WAIT = Duration.ofSeconds(20);

    private record Deployment(String url, Worlds worlds, Operator op, Database db, RsaKeys keys) implements AutoCloseable {

        GameServer server() {
            return worlds.worlds().getFirst().server();
        }

        StaffEdits edits() {
            return op.staffEdits();
        }

        @Override
        public void close() {
            db.close();
            op.close();
            worlds.close();
        }
    }

    private static Deployment boot(Path dir, String... names) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, names);
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment");
        }
        Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1));
        return new Deployment(url, worlds, Operator.open(config, dir), Database.open(Deployed.database(url)), RsaKeys.load(root));
    }

    /** As {@link #boot}, the world one of {@code realm} on {@code conf} with the conf settings {@code more}, the website's rules read alike. */
    private static Deployment bootOn(Path dir, String conf, String realm, java.util.Map<String, String> more, String... names) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accountsOf(url, root, conf, realm, names);
        java.util.Properties props = Deployed.propertiesOf(url, root, dir, 1, conf, realm);
        java.util.Map<String, String> overrides = new java.util.LinkedHashMap<>();
        overrides.put("server_name", Deployed.name(1));
        overrides.put("server_port", "0");
        overrides.put("session_id_sender_timer", "0");
        overrides.putAll(more);
        StringBuilder line = new StringBuilder(props.getProperty("world.1.overrides"));
        more.forEach((k, v) -> line.append(", ").append(k).append('=').append(v));
        props.setProperty("world.1.overrides", line.toString());
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            props.store(w, "the deployment");
        }
        fastrsc.backbone.DeploymentConfig dc = new fastrsc.backbone.DeploymentConfig(Deployed.database(url), false, Fixtures.EXPIRY,
                Duration.ofSeconds(2), Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(Fixtures.RADIUM, Fixtures.KIMCHI),
                List.of(new fastrsc.backbone.DeploymentConfig.World(1, Deployed.name(1), realm, root, conf, overrides, false, 4, dir, true)),
                java.util.Map.of(), "off");
        Worlds worlds = Worlds.boot(dc);
        return new Deployment(url, worlds, Operator.open(config, dir), Database.open(Deployed.database(url)), RsaKeys.load(root));
    }

    /** The character's stored row, as a login reads it. */
    private static fastrsc.server.persist.CharacterRow row(Database db, String name) {
        long character = Long.parseLong(query(db, "SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                + " WHERE a.username = '" + name + "'").getFirst());
        fastrsc.backbone.store.CacheKeys keys = new fastrsc.backbone.store.CacheKeys(db);
        return db.snapshot(c -> fastrsc.backbone.store.PgCharacterStore.readStored(c, character, keys)).row();
    }

    private static List<String> query(Database db, String sql) {
        return db.idempotent(c -> {
            List<String> out = new ArrayList<>();
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery(sql)) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
            return out;
        });
    }

    private static void update(Database db, String sql) {
        db.tx(c -> {
            try (Statement st = c.createStatement()) {
                st.executeUpdate(sql);
            }
            return null;
        });
    }

    /** The user of the account {@code name} made staff of {@code group}, as its website session names it. */
    private static StaffActor staff(Database db, String name, int group) {
        update(db, "UPDATE users SET rank = " + group + " WHERE id = (SELECT user_id FROM accounts WHERE username = '" + name + "')");
        long user = Long.parseLong(query(db, "SELECT user_id FROM accounts WHERE username = '" + name + "'").getFirst());
        return TestActors.of(user, name, group);
    }

    /** The stored count of {@code item} in the character's inventory, bank and equipment, in that order, as a login reads it. */
    private static List<Integer> stored(Database db, String name, int item) {
        long character = Long.parseLong(query(db, "SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                + " WHERE a.username = '" + name + "'").getFirst());
        fastrsc.backbone.store.CacheKeys keys = new fastrsc.backbone.store.CacheKeys(db);
        fastrsc.server.persist.CharacterRow r = db.snapshot(c -> fastrsc.backbone.store.PgCharacterStore.readStored(c, character, keys)).row();
        return List.of(slots(r.inventory(), item), slots(r.bank(), item), slots(r.equipment(), item));
    }

    private static int slots(List<fastrsc.server.persist.CharacterRow.Slot> l, int item) {
        int n = 0;
        for (fastrsc.server.persist.CharacterRow.Slot s : l) {
            if (s.id() == item) {
                n += s.amount();
            }
        }
        return n;
    }

    private static <T> T of(GameServer server, String name, Function<Player, T> read) throws Exception {
        return server.call(() -> {
            Player p = GameServers.world(server).onlinePlayer.apply(Logins.usernameToHash(name));
            return p == null || !p.loggedIn ? null : read.apply(p);
        }, 10_000);
    }

    /** The player's count of {@code item} in play: inventory, bank, in that order. */
    private static List<Integer> held(GameServer server, String name, int item) throws Exception {
        return of(server, name, p -> List.of(count(p.inventory, item), count(p.bank, item)));
    }

    /** A stored skill's current level, maximum and quarter points. */
    private static List<Object> skill(fastrsc.server.persist.CharacterRow r, int skill) {
        return List.of(r.level()[skill], r.maxLevel()[skill], r.xp()[skill]);
    }

    private static int count(fastrsc.server.model.player.ItemList l, int item) {
        int n = 0;
        for (int i = 0; i < l.size(); i++) {
            if (l.get(i).id == item) {
                n += l.get(i).amount;
            }
        }
        return n;
    }

    private static int slotOf(GameServer server, String name, int item) throws Exception {
        return of(server, name, p -> {
            for (int i = 0; i < p.inventory.size(); i++) {
                if (p.inventory.get(i).id == item) {
                    return i;
                }
            }
            return -1;
        });
    }

    /** The edit's outcome once made or refused, the client kept alive meanwhile. */
    private static StaffEdits.Outcome settled(Deployment d, StaffActor a, String id, Client keep) throws Exception {
        long deadline = System.nanoTime() + WAIT.toNanos();
        while (true) {
            StaffEdits.Outcome o = d.edits().outcome(a, id);
            if (o.done()) {
                return o;
            }
            if (System.nanoTime() > deadline) {
                throw new AssertionError("edit " + id + " still " + o.status());
            }
            if (keep != null) {
                keep.heartbeat();
            }
            d.edits().sweep(null);
            Thread.sleep(100);
        }
    }

    private static Client logIn(Deployment d, String name) throws Exception {
        Client c = Client.connect(d.server().port(), name);
        c.sendLogin(Deployed.PASSWORD, d.keys());
        assertEquals(0x40, c.answer() & 0x40, name + " logs in");
        waitFor(() -> of(d.server(), name, p -> p) != null, c, name + " in the world");
        return c;
    }

    private interface Check {
        boolean ok() throws Exception;
    }

    private static void waitFor(Check check, Client keep, String what) throws Exception {
        long deadline = System.nanoTime() + WAIT.toNanos();
        while (!check.ok()) {
            if (System.nanoTime() > deadline) {
                throw new AssertionError("never " + what);
            }
            if (keep != null) {
                keep.heartbeat();
            }
            Thread.sleep(100);
        }
    }

    /** A skill's {current, max, xp} as read back from its JSON, whatever its keys' order. */
    private static List<Long> levels(Object skill) {
        java.util.Map<?, ?> m = (java.util.Map<?, ?>) skill;
        return List.of(((Number) m.get("current")).longValue(), ((Number) m.get("max")).longValue(), ((Number) m.get("xp")).longValue());
    }

    /** The sum of an item op's counts (inventory, bank, equipment) as its outcome read them, before or after. */
    private static long total(Object counts) {
        long n = 0;
        for (Object v : ((java.util.Map<?, ?>) counts).values()) {
            n += ((Number) v).longValue();
        }
        return n;
    }

    private static String id() {
        return UUID.randomUUID().toString();
    }

    /**
     * Offline: a spawn written to the stored row at once, once, its staff row with it; asked again by its id, the same
     * outcome and nothing more; a move from the inventory to the bank, a set amount and a remove, each conserving the count;
     * a remove of a slot that no longer holds what the page saw refused whole. Refused below the capability, and of a
     * staff member of the issuer's rank, but not of the issuer's own character. Then online: a spawn made by the world
     * once, in play and in the save it rides, a repost of its order made nothing more; an order of an ended epoch missed by
     * the world and made once at the epoch picked again; the world's own copy of the rules refusing what the database's
     * let through; an open trade declined and an open bank closed before an item edit, each named in its line; a staked
     * item refused during a duel's fight.
     */
    @Test
    void editsAreMadeOnceWhereverTheCharacterIs(@TempDir Path dir) throws Exception {
        try (Deployment d = boot(dir, "Heron", "Wren", "Kestrel", "Raven", "Owl")) {
            StaffActor admin = staff(d.db(), "Heron", ADMIN);
            StaffActor mod = staff(d.db(), "Kestrel", MOD);
            staff(d.db(), "Raven", ADMIN);

            // Offline.
            String spawn = id();
            StaffEdits.Outcome o = d.edits().submit(admin, spawn, "wren", "radium", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 500));
            assertEquals("applied", o.status(), o.line());
            assertEquals(null, o.world(), "made on the stored row");
            assertEquals(List.of(500, 0, 0), stored(d.db(), "Wren", COINS));
            assertEquals(500, total(o.afterObject()) - total(o.beforeObject()), "a spawn makes its amount");
            StaffEdits.Outcome again = d.edits().submit(admin, spawn, "wren", "radium", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 500));
            assertEquals(o, again, "asked again by its id, the outcome it had");
            assertEquals(List.of(500, 0, 0), stored(d.db(), "Wren", COINS), "and nothing made twice");
            assertEquals(List.of("1"), query(d.db(), "SELECT count(*) FROM staff_actions WHERE action = 'staff_edit' AND detail->>'request' = '" + spawn + "'"));

            int slot = 0;
            o = d.edits().submit(admin, id(), "wren", "radium", new StaffEdit.Move(StaffEdit.Box.INVENTORY, slot, COINS, false, 500, 200,
                    StaffEdit.Box.BANK));
            assertEquals("applied", o.status(), o.line());
            assertEquals(0, total(o.afterObject()) - total(o.beforeObject()), "a move conserves the count");
            assertEquals(List.of(300, 200, 0), stored(d.db(), "Wren", COINS));
            o = d.edits().submit(admin, id(), "wren", "radium", new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 500, 1));
            assertEquals("refused", o.status(), "the slot no longer holds what the page saw");
            assertEquals(List.of(300, 200, 0), stored(d.db(), "Wren", COINS));
            o = d.edits().submit(admin, id(), "wren", "radium", new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 300, 100));
            assertEquals(-100, total(o.afterObject()) - total(o.beforeObject()), "a remove takes its amount");
            assertEquals(List.of(200, 200, 0), stored(d.db(), "Wren", COINS));
            o = d.edits().submit(admin, id(), "wren", "radium", new StaffEdit.Drop(slot, COINS, false, 200, 1));
            assertEquals("refused", o.status(), "a drop is made only at an online player's feet");

            Accounts.Refused below = assertThrows(Accounts.Refused.class, () -> d.edits().submit(mod, id(), "wren", "radium",
                    new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 1)));
            assertEquals(Accounts.Refusal.FORBIDDEN, below.kind(), "a Moderator spawns nothing");
            Accounts.Refused rank = assertThrows(Accounts.Refused.class, () -> d.edits().submit(admin, id(), "raven", "radium",
                    new StaffEdit.Fatigue(10)));
            assertEquals(Accounts.Refusal.FORBIDDEN, rank.kind(), "an Admin edits no Admin");
            assertEquals("applied", d.edits().submit(admin, id(), "heron", "radium", new StaffEdit.Fatigue(10)).status(), "but their own character");
            assertEquals("applied", d.edits().submit(mod, id(), "wren", "radium", new StaffEdit.Fatigue(20)).status(), "a Moderator sets fatigue");
            o = d.edits().submit(admin, id(), "wren", "radium", new StaffEdit.Experience(COOKING, 13_034_431));
            assertEquals("applied", o.status(), o.line());
            assertEquals(List.of(99L, 99L, 52_137_724L), levels(o.afterObject()), "whole experience stored as quarter points, the levels its");
            assertEquals(List.of(99, 99, 52_137_724L), skill(row(d.db(), "Wren"), COOKING));

            // Online.
            try (Client wren = logIn(d, "Wren"); Client owl = logIn(d, "Owl")) {
                GameServer w = d.server();
                assertEquals(List.of(200, 200), held(w, "Wren", COINS), "the stored edits in play");
                String online = id();
                o = d.edits().submit(admin, online, "wren", "radium", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 50));
                o = o.done() ? o : settled(d, admin, online, wren);
                assertEquals("applied", o.status(), o.line());
                assertEquals(1, (int) o.world(), "made by the world holding it");
                assertEquals(List.of(250, 200), held(w, "Wren", COINS));
                assertEquals(List.of(250, 200, 0), stored(d.db(), "Wren", COINS), "marked made in the save that stored it");

                // The same order again, as a lost post sent twice: the world made it once.
                long epoch = Long.parseLong(query(d.db(), "SELECT s.epoch FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE a.username = 'Wren'").getFirst());
                long character = Long.parseLong(query(d.db(), "SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren'").getFirst());
                StaffOrder.CharacterEdit twice = new StaffOrder.CharacterEdit(online, 1, 1, epoch, character, "Wren", "Heron", ADMIN, false,
                        new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 50));
                d.op().deployment().bus().announce(Message.of(1, Wire.STAFF, Wire.staff(new Wire.Staff("", twice))));
                Thread.sleep(1_500);
                assertEquals(List.of(250, 200), held(w, "Wren", COINS), "a repeated order makes nothing");

                // An order of an epoch that has ended: the world misses it, and it is made once at the epoch picked again.
                String stale = id();
                update(d.db(), "INSERT INTO staff_edits (request_id, character_id, account_id, issuer_user, issuer_name, issuer_group, op, status, world, epoch)"
                        + " SELECT '" + stale + "'::uuid, " + character + ", ch.account_id, " + admin.userId() + ", 'Heron', " + ADMIN
                        + ", '" + new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 7).json() + "'::jsonb, 'pending', 1, " + (epoch - 1)
                        + " FROM characters ch WHERE ch.id = " + character);
                StaffOrder.CharacterEdit old = new StaffOrder.CharacterEdit(stale, 0, 1, epoch - 1, character, "Wren", "Heron", ADMIN, false,
                        new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 7));
                d.op().deployment().bus().announce(Message.of(1, Wire.STAFF, Wire.staff(new Wire.Staff("", old))));
                o = settled(d, admin, stale, wren);
                assertEquals("applied", o.status(), o.line());
                assertEquals(List.of(257, 200), held(w, "Wren", COINS), "made once, at the live epoch");
                assertEquals(List.of("1"), query(d.db(), "SELECT attempt FROM staff_edits WHERE request_id = '" + stale + "'"));

                // The world's rules refuse what the database's let through: it read its rules at its boot.
                update(d.db(), "INSERT INTO staff_rules (capability, min_group) VALUES ('edit_items', " + MOD + ")"
                        + " ON CONFLICT (capability) DO UPDATE SET min_group = excluded.min_group");
                String rules = id();
                slot = slotOf(w, "Wren", COINS);
                o = d.edits().submit(mod, rules, "wren", "radium", new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 257, 1));
                o = o.done() ? o : settled(d, mod, rules, wren);
                assertEquals("refused", o.status(), "the world's rules: " + o.line());
                assertTrue(o.line().contains("may not edit_items"), o.line());
                assertEquals(List.of(257, 200), held(w, "Wren", COINS));
                update(d.db(), "DELETE FROM staff_rules WHERE capability = 'edit_items'");

                // An open trade's offer screen and an open bank closed as their own clicks close them, then the edit.
                w.call(() -> {
                    Player p = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                    Player q = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Owl"));
                    p.trade.recipient = q;
                    p.trade.active = true;
                    q.trade.recipient = p;
                    q.trade.active = true;
                    p.accessingBank = true;
                    return null;
                }, 10_000);
                String closes = id();
                o = d.edits().submit(admin, closes, "wren", "radium", new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 257, 7));
                o = o.done() ? o : settled(d, admin, closes, wren);
                assertEquals("applied", o.status(), o.line());
                assertTrue(o.line().contains("declined the trade") && o.line().contains("closed the bank"), o.line());
                assertEquals(List.of(false, false, false), w.call(() -> {
                    Player p = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                    Player q = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Owl"));
                    return List.of(p.trade.active, q.trade.active, p.accessingBank);
                }, 10_000));
                assertEquals(List.of(250, 200), held(w, "Wren", COINS));

                // A duel being fought: a staked item is not taken, another is.
                w.call(() -> {
                    Player p = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                    Player q = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Owl"));
                    p.duel.recipient = q;
                    p.duel.active = true;
                    p.duel.confirmAccepted = true;
                    p.duel.offer.add(new Item(COINS, 100, false, false));
                    q.duel.recipient = p;
                    q.duel.active = true;
                    q.duel.confirmAccepted = true;
                    return null;
                }, 10_000);
                String staked = id();
                o = d.edits().submit(admin, staked, "wren", "radium", new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 250, 1));
                o = o.done() ? o : settled(d, admin, staked, wren);
                assertEquals("refused", o.status(), o.line());
                assertTrue(o.line().contains("staked"), o.line());
                String bank = id();
                int bankSlot = of(w, "Wren", p -> {
                    for (int i = 0; i < p.bank.size(); i++) {
                        if (p.bank.get(i).id == COINS) {
                            return i;
                        }
                    }
                    return -1;
                });
                o = d.edits().submit(admin, bank, "wren", "radium", new StaffEdit.Remove(StaffEdit.Box.BANK, bankSlot, COINS, false, 200, 1));
                o = o.done() ? o : settled(d, admin, bank, wren);
                assertEquals("applied", o.status(), "the bank is no stake: " + o.line());
                assertEquals(List.of(250, 199), held(w, "Wren", COINS));
                w.call(() -> {
                    Player p = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                    Player q = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Owl"));
                    p.duel.resetAll();
                    q.duel.resetAll();
                    return null;
                }, 10_000);

                // A drop at the player's feet: out of its containers, onto the ground.
                String drop = id();
                o = d.edits().submit(admin, drop, "wren", "radium", new StaffEdit.Drop(slot, COINS, false, 250, 10));
                o = o.done() ? o : settled(d, admin, drop, wren);
                assertEquals("applied", o.status(), o.line());
                assertEquals(0, total(o.afterObject()) - total(o.beforeObject()), "a drop conserves the count, the ground's included");
                assertEquals(List.of(240, 199), held(w, "Wren", COINS));
                assertTrue(w.call(() -> {
                    Player p = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                    return GameServers.world(w).ground.at(p.x, p.y).stream().anyMatch(g -> g.id == COINS && g.amount == 10);
                }, 10_000), "on the ground at the player's feet");

                // Experience: the levels move by what the maximum moves, the drained current level keeping its distance.
                // A world without content has no equipment check for a level changed; Wren wears nothing.
                w.call(() -> GameServers.world(w).checkEquipment = _ -> {}, 10_000);
                String drain = id();
                o = d.edits().submit(admin, drain, "wren", "radium", new StaffEdit.Stat(COOKING, 90, 99));
                assertEquals("applied", (o.done() ? o : settled(d, admin, drain, wren)).status());
                String xp = id();
                o = d.edits().submit(admin, xp, "wren", "radium", new StaffEdit.Experience(COOKING, 101_333));
                o = o.done() ? o : settled(d, admin, xp, wren);
                assertEquals("applied", o.status(), o.line());
                assertEquals(List.of(41L, 50L, 405_332L), levels(o.afterObject()), o.after());
                assertEquals(List.of(41, 50, 405_332L), of(w, "Wren", p -> List.<Object>of(p.level[COOKING], p.maxLevel[COOKING], p.xp[COOKING])));

                assertTrue(wren.logOut(WAIT));
                waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                        + " WHERE a.username = 'Wren' AND s.world IS NULL").size() == 1, owl, "Wren's final save");
                assertEquals(List.of(240, 199, 0), stored(d.db(), "Wren", COINS), "every edit stored once");
                assertEquals(List.of(41, 50, 405_332L), skill(row(d.db(), "Wren"), COOKING), "the experience stored with its levels");
                assertEquals(List.of("0"), query(d.db(), "SELECT count(*) FROM staff_edits WHERE status IN ('pending', 'missed')"));
            }
        }
    }

    /** Waits until at least {@code n} lock requests wait in the database: each waiter on the held session row adds one. */
    private static void waiters(Deployment d, int n, String what) throws Exception {
        waitFor(() -> Pg.one(d.url(), "SELECT count(*) FROM pg_locks WHERE NOT granted") >= n, null, what);
    }

    /** Wren's login sent, then waited for until its claim is the {@code n}th waiter on the held session row. */
    private static Client loginWaiting(Deployment d, int n) throws Exception {
        Client wren = Client.connect(d.server().port(), "Wren");
        wren.sendLogin(Deployed.PASSWORD, d.keys());
        waiters(d, n, "the login's claim waiting on the session");
        return wren;
    }

    /**
     * An edit racing a login: the session's lock held while the login's claim and the edit both wait on it, then let go.
     * Whichever takes it first, the item is made once: written to the stored row the login then reads, or posted to the
     * world that claimed it. Three rounds, the character logged out between them.
     */
    @Test
    void anEditRacingALoginIsMadeOnce(@TempDir Path dir) throws Exception {
        try (Deployment d = boot(dir, "Heron", "Wren")) {
            StaffActor admin = staff(d.db(), "Heron", ADMIN);
            update(d.db(), "INSERT INTO game_sessions (account_id, realm) SELECT ch.account_id, ch.realm FROM characters ch"
                    + " JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren' ON CONFLICT DO NOTHING");
            int expected = 0;
            for (int round = 0; round < 3; round++) {
                Client wren;
                CompletableFuture<StaffEdits.Outcome> edit;
                String request = id();
                try (Connection hold = DriverManager.getConnection(d.url(), "postgres", null)) {
                    hold.setAutoCommit(false);
                    try (PreparedStatement p = hold.prepareStatement("SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                            + " WHERE a.username = 'Wren' FOR UPDATE")) {
                        p.executeQuery().close();
                    }
                    wren = Client.connect(d.server().port(), "Wren");
                    wren.sendLogin(Deployed.PASSWORD, d.keys());
                    edit = CompletableFuture.supplyAsync(() -> d.edits().submit(admin, request, "wren", "radium",
                            new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, BRONZE_AXE, false, 1)));
                    waitFor(() -> Pg.one(d.url(), "SELECT count(*) FROM pg_locks WHERE NOT granted") >= 1, null, "a waiter on the session");
                    Thread.sleep(100 * round);
                    hold.commit();
                }
                assertEquals(0x40, wren.answer() & 0x40, "the login made");
                expected++;
                try (Client c = wren) {
                    StaffEdits.Outcome o = edit.get();
                    o = o.done() ? o : settled(d, admin, request, c);
                    assertEquals("applied", o.status(), o.line());
                    int want = expected;
                    waitFor(() -> of(d.server(), "Wren", p -> p) != null, c, "Wren in the world");
                    assertEquals(List.of(want, 0), held(d.server(), "Wren", BRONZE_AXE), "round " + round + ": made once, " + o.world());
                    assertTrue(c.logOut(WAIT));
                }
                waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                        + " WHERE a.username = 'Wren' AND s.world IS NULL").size() == 1, null, "Wren's final save");
                assertEquals(List.of(expected, 0, 0), stored(d.db(), "Wren", BRONZE_AXE));
            }
        }
    }

    /**
     * A world that dies holding the character, an edit posted to it and unanswered: the session's epoch ends with the
     * world's reap, and the sweep makes the edit once on the stored row, at a new attempt. The dead world's answer to the
     * old attempt, had it come, marks nothing, and its save is refused by the row's holder; so the edit is never made twice.
     */
    @Test
    void anEditWhoseWorldDiedIsMadeOnceOnTheStoredRow(@TempDir Path dir) throws Exception {
        try (Deployment d = boot(dir, "Heron", "Wren")) {
            StaffActor admin = staff(d.db(), "Heron", ADMIN);
            long character = Long.parseLong(query(d.db(), "SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren'").getFirst());
            // A world 7 of the realm, up, that took the session and will never answer: its heartbeat stops.
            try (fastrsc.backbone.Deployment dead = Fixtures.pg(d.url(), "dead", fastrsc.backbone.bus.Endpoint.Mode.STEPPED);
                    fastrsc.backbone.WorldNode node = dead.register(7, "Dead", Fixtures.RADIUM, false)) {
                update(d.db(), "UPDATE worlds SET staff_edits = instance WHERE number = 7");
                update(d.db(), "INSERT INTO game_sessions (account_id, realm) SELECT ch.account_id, ch.realm FROM characters ch"
                    + " JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren' ON CONFLICT DO NOTHING");
                update(d.db(), "UPDATE game_sessions SET world = 7, instance = " + node.instance() + ", epoch = epoch + 1"
                        + " WHERE (account_id, realm) = (SELECT account_id, realm FROM characters WHERE id = " + character + ")");
                update(d.db(), "UPDATE characters SET holder = (SELECT epoch FROM game_sessions WHERE account_id = characters.account_id"
                        + " AND realm = characters.realm)"
                        + " WHERE id = " + character);
                String request = id();
                StaffEdits.Outcome o = d.edits().submit(admin, request, "wren", "radium", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 40));
                assertEquals("pending", o.status());
                assertEquals(7, (int) o.world(), "posted to the world holding it");
                d.edits().sweep(null);
                assertEquals("pending", d.edits().outcome(admin, request).status(), "still the live epoch's to answer");
                assertEquals(List.of(0, 0, 0), stored(d.db(), "Wren", COINS));

                assertTrue(dead.reapStale(7, node.instance()) || reaped(d.db(), node), "the dead world reaped");
                d.edits().sweep(null);
                o = d.edits().outcome(admin, request);
                assertEquals("applied", o.status(), o.line());
                assertEquals(null, o.world(), "made on the stored row");
                assertEquals(List.of(40, 0, 0), stored(d.db(), "Wren", COINS));
                assertEquals(List.of("2"), query(d.db(), "SELECT attempt FROM staff_edits WHERE request_id = '" + request + "'"),
                        "a new attempt: the dead world's was the first");

                // The dead world's answer to its attempt: nothing more is marked, and the sweep makes nothing more.
                assertTrue(!d.db().tx(c -> fastrsc.backbone.store.StaffEditRows.made(c, 7, request, "{}", "{}", "late")));
                d.edits().sweep(null);
                assertEquals(List.of(40, 0, 0), stored(d.db(), "Wren", COINS));
                assertEquals(List.of("1"), query(d.db(), "SELECT count(*) FROM staff_actions WHERE action = 'staff_edit' AND detail->>'request' = '" + request + "'"));
            }
            try (Client _ = logIn(d, "Wren")) {
                assertEquals(List.of(40, 0), held(d.server(), "Wren", COINS), "the login reads the edit made once");
            }
        }
    }

    /** The world's row taken down as a reap takes it, when its heartbeat is not yet old enough for {@code reapStale}. */
    private static boolean reaped(Database db, fastrsc.backbone.WorldNode node) {
        update(db, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 7");
        return node.deployment().reapStale(7, node.instance());
    }

    /**
     * A batch, the page's draft saved: its edits made in order, each on what the ones before it left, all of them or none.
     * Offline in one transaction on the stored row, online by the world in one go; one staff row for it, each edit's before
     * and after in order. Refused whole, naming the edit, where any edit is refused: by its capability, by a slot that no
     * longer holds what the page saw because an earlier edit of the batch changed it, or because the player changed it
     * since the page read it.
     * Website edits are a deliberate deviation (design §2, D-staff-edits).
     */
    static class Batch {

        private static StaffEdits.Outcome make(Deployment d, StaffActor a, List<StaffEdit> edits, Client keep) throws Exception {
            String request = id();
            StaffEdits.Outcome o = d.edits().submit(a, request, "wren", "radium", new StaffEdit.Batch(edits));
            return o.done() ? o : settled(d, a, request, keep);
        }

        private static int fatigue(Database db) {
            return Integer.parseInt(query(db, "SELECT ch.fatigue FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                    + " WHERE a.username = 'Wren'").getFirst());
        }

        @Test
        void aBatchIsMadeWholeOrNotAtAll(@TempDir Path dir) throws Exception {
            try (Deployment d = boot(dir, "Heron", "Wren", "Kestrel", "Owl")) {
                StaffActor admin = staff(d.db(), "Heron", ADMIN);
                StaffActor mod = staff(d.db(), "Kestrel", MOD);

                // Offline: the move reads the stack the spawn made; one staff row, each edit's before and after.
                StaffEdits.Outcome o = make(d, admin, List.of(new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 500),
                        new StaffEdit.Move(StaffEdit.Box.INVENTORY, 0, COINS, false, 500, 200, StaffEdit.Box.BANK),
                        new StaffEdit.Experience(COOKING, 13_034_431), new StaffEdit.Fatigue(10)), null);
                assertEquals("applied", o.status(), o.line());
                assertEquals(null, o.world(), "made on the stored row");
                assertEquals(List.of(300, 200, 0), stored(d.db(), "Wren", COINS));
                assertEquals(List.of(99, 99, 52_137_724L), skill(row(d.db(), "Wren"), COOKING));
                assertEquals(15_000, fatigue(d.db()));
                assertEquals(4, ((List<?>) o.afterObject()).size(), "each edit's after, in order");
                assertEquals(List.of(99L, 99L, 52_137_724L), levels(((List<?>) o.afterObject()).get(2)));
                assertEquals(List.of("1"), query(d.db(), "SELECT count(*) FROM staff_actions WHERE action = 'staff_edit'"
                        + " AND detail->>'request' = '" + o.requestId() + "' AND jsonb_array_length(detail->'before') = 4"));

                // One refused: none made, the refused one named.
                o = make(d, admin, List.of(new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 1), new StaffEdit.Fatigue(50),
                        new StaffEdit.Remove(StaffEdit.Box.INVENTORY, 0, COINS, false, 999, 1)), null);
                assertEquals("refused", o.status());
                assertTrue(o.line().startsWith("edit 3: the inventory slot no longer holds"), o.line());
                assertEquals(List.of(300, 200, 0), stored(d.db(), "Wren", COINS), "the spawn before it not made");
                assertEquals(15_000, fatigue(d.db()));

                // The first edit takes the whole stack: the second's slot no longer holds what the page saw.
                o = make(d, admin, List.of(new StaffEdit.Remove(StaffEdit.Box.INVENTORY, 0, COINS, false, 300, 300),
                        new StaffEdit.Remove(StaffEdit.Box.INVENTORY, 0, COINS, false, 300, 1)), null);
                assertEquals("refused", o.status());
                assertTrue(o.line().startsWith("edit 2: "), o.line());
                assertEquals(List.of(300, 200, 0), stored(d.db(), "Wren", COINS));

                // Each edit's own capability: a Moderator's fatigue with a spawn it may not make.
                Accounts.Refused below = assertThrows(Accounts.Refused.class, () -> make(d, mod,
                        List.of(new StaffEdit.Fatigue(30), new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 1)), null));
                assertEquals(Accounts.Refusal.FORBIDDEN, below.kind());
                assertTrue(below.getMessage().contains("edit 2: "), below.getMessage());
                assertEquals(15_000, fatigue(d.db()));

                // Online: in one go by the world, the edits after the first on what it left.
                try (Client wren = logIn(d, "Wren"); Client owl = logIn(d, "Owl")) {
                    GameServer w = d.server();
                    // A world without content has no equipment check for a level changed; Wren wears nothing.
                    w.call(() -> GameServers.world(w).checkEquipment = _ -> {}, 10_000);
                    int slot = slotOf(w, "Wren", COINS);
                    o = make(d, admin, List.of(new StaffEdit.Move(StaffEdit.Box.INVENTORY, slot, COINS, false, 300, 100, StaffEdit.Box.BANK),
                            new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 200, 50), new StaffEdit.Stat(COOKING, 90, 99),
                            new StaffEdit.Experience(COOKING, 101_333)), wren);
                    assertEquals("applied", o.status(), o.line());
                    assertEquals(1, (int) o.world(), "made by the world holding it");
                    assertEquals(List.of(150, 300), held(w, "Wren", COINS));
                    assertEquals(List.of(41, 50, 405_332L), of(w, "Wren", p -> List.<Object>of(p.level[COOKING], p.maxLevel[COOKING], p.xp[COOKING])),
                            "the experience on the drained level the stat left");

                    // One refused: none made.
                    o = make(d, admin, List.of(new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 5), new StaffEdit.Fatigue(50),
                            new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 999, 1)), wren);
                    assertEquals("refused", o.status());
                    assertTrue(o.line().startsWith("edit 3: "), o.line());
                    assertEquals(List.of(150, 300), held(w, "Wren", COINS), "the spawn before it not made");
                    assertEquals(15_000, (int) of(w, "Wren", p -> p.fatigue));

                    // The first edit takes the whole stack: the second's slot no longer holds what the page saw.
                    o = make(d, admin, List.of(new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 150, 150),
                            new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 150, 1)), wren);
                    assertEquals("refused", o.status());
                    assertTrue(o.line().startsWith("edit 2: "), o.line());
                    assertEquals(List.of(150, 300), held(w, "Wren", COINS));

                    // The player picks coins up after the page read the stack: the batch made on what the page saw is refused.
                    w.call(() -> {
                        Player p = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                        p.inventory.get(slot).amount += 5;
                        return null;
                    }, 10_000);
                    o = make(d, admin, List.of(new StaffEdit.Fatigue(40), new StaffEdit.Remove(StaffEdit.Box.INVENTORY, slot, COINS, false, 150, 10)),
                            wren);
                    assertEquals("refused", o.status());
                    assertTrue(o.line().startsWith("edit 2: "), o.line());
                    assertEquals(List.of(155, 300), held(w, "Wren", COINS));
                    assertEquals(15_000, (int) of(w, "Wren", p -> p.fatigue), "the fatigue before it not set");

                    assertTrue(wren.logOut(WAIT));
                    waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                            + " WHERE a.username = 'Wren' AND s.world IS NULL").size() == 1, owl, "Wren's final save");
                    assertEquals(List.of(155, 300, 0), stored(d.db(), "Wren", COINS), "the batch stored once");
                    assertEquals(List.of(41, 50, 405_332L), skill(row(d.db(), "Wren"), COOKING));
                }
            }
        }
    }

    /**
     * Equip: an inventory item put on through the game's own wield, offline on the stored row and online by the world, on a
     * realm without the equipment tab (wielded in place) and one with it (moved into its slot), each conserving the count.
     * What it takes off comes off as the game's does, a two-hander's shield among them; the game's refusals refuse it whole
     * with the game's lines: a level never forced, a quest passed by {@code force_equip} alone, an item of members only on a
     * free world, a full inventory for what comes off; a staked item is not put on during a duel's fight. The forced flag is
     * in the staff row. An equip racing a login is made once.
     * Website edits are a deliberate deviation (design §2, D-staff-edits).
     */
    static class Equip {

        private static final int WOODEN_SHIELD = 4;
        private static final int IRON_2H = 77;
        private static final int RUNE_BODY = 401;
        private static final int DEFENSE = 1;
        private static final int CHAIN_TOP = 1530;
        private static final int CHAIN_BODY = 113;
        private static final int DRAGON_SQUARE = 1278;
        private static final int BATTLESTAFF = 614;
        /** Worn in the head's slot; a shield's slot holding one is a row no game path writes. */
        private static final int MEDIUM_HELMET = 104;
        private static final int ATTACK = 0;
        private static final int MAGIC = 6;
        private static final int AGILITY = 16;
        /** An id past the realm's last item definition. */
        private static final int UNDEFINED = 5000;

        private static StaffEdits.Outcome make(Deployment d, StaffActor a, String name, String realm, StaffEdit e, Client keep) throws Exception {
            String request = id();
            StaffEdits.Outcome o = d.edits().submit(a, request, name, realm, e);
            return o.done() ? o : settled(d, a, request, keep);
        }

        private static StaffEdit.Equip equip(int slot, int item, boolean force) {
            return new StaffEdit.Equip(slot, item, false, 1, force);
        }

        private static StaffEdit.Spawn spawn(int item, int amount) {
            return new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, item, false, amount);
        }

        /** The stored inventory in slot order: each item's id, amount and whether it is worn. */
        private static List<String> inventory(fastrsc.server.persist.CharacterRow r) {
            return r.inventory().stream().sorted(java.util.Comparator.comparingInt(fastrsc.server.persist.CharacterRow.Slot::slot))
                    .map(s -> s.id() + "x" + s.amount() + (s.wielded() ? " worn" : "")).toList();
        }

        /** The stored equipment tab in slot order: each slot, its item's id and amount. */
        private static List<String> equipment(fastrsc.server.persist.CharacterRow r) {
            return r.equipment().stream().sorted(java.util.Comparator.comparingInt(fastrsc.server.persist.CharacterRow.Slot::slot))
                    .map(s -> s.slot() + ":" + s.id() + "x" + s.amount()).toList();
        }

        /** Applied, and each item it moved, by the id it started as, held in the same amount before and after. */
        private static void conserved(StaffEdits.Outcome o) {
            assertEquals("applied", o.status(), o.line());
            assertEquals(byItem(o.beforeObject()), byItem(o.afterObject()), "each item moved is conserved: " + o.line());
            assertTrue(total(o.beforeObject()) > 0, o.before());
        }

        private static java.util.Map<String, Long> byItem(Object counts) {
            java.util.Map<String, Long> out = new java.util.TreeMap<>();
            for (var e : ((java.util.Map<?, ?>) counts).entrySet()) {
                out.merge(String.valueOf(e.getKey()).split(" ")[0], ((Number) e.getValue()).longValue(), Long::sum);
            }
            return out;
        }

        /** What the outcome counts of the item, by the id it started as, in the container. */
        private static long held(Object counts, int item, String box) {
            return ((Number) ((java.util.Map<?, ?>) counts).get(item + " " + box)).longValue();
        }

        private static int appearance(GameServer w, int item) {
            return GameServers.world(w).image.definitions().item(item).appearanceId();
        }

        @Test
        void withoutTheTabAnEquipWieldsInPlace(@TempDir Path dir) throws Exception {
            try (Deployment d = boot(dir, "Heron", "Wren", "Kestrel", "Owl")) {
                String realm = Fixtures.RADIUM;
                StaffActor admin = staff(d.db(), "Heron", ADMIN);
                StaffActor mod = staff(d.db(), "Kestrel", MOD);
                for (int item : List.of(WOODEN_SHIELD, IRON_2H, RUNE_BODY)) {
                    assertEquals("applied", make(d, admin, "wren", realm, spawn(item, 1), null).status());
                }

                // Offline: the shield wielded, then the two-hander, which takes the shield off.
                StaffEdits.Outcome o = make(d, admin, "wren", realm, equip(0, WOODEN_SHIELD, false), null);
                conserved(o);
                assertEquals(null, o.world(), "made on the stored row");
                assertEquals(1L, held(o.afterObject(), WOODEN_SHIELD, "worn"), o.after());
                assertEquals(List.of("4x1 worn", "77x1", "401x1"), inventory(row(d.db(), "Wren")));
                conserved(make(d, admin, "wren", realm, equip(1, IRON_2H, false), null));
                assertEquals(List.of("4x1", "77x1 worn", "401x1"), inventory(row(d.db(), "Wren")), "the two-hander takes the shield off");
                o = make(d, admin, "wren", realm, equip(1, IRON_2H, false), null);
                assertEquals("refused", o.status(), o.line());
                assertTrue(o.line().contains("already worn"), o.line());

                // The requirements: a level is never forced; a quest is, under force_equip alone.
                o = make(d, admin, "wren", realm, equip(2, RUNE_BODY, false), null);
                assertEquals("refused", o.status(), o.line());
                assertTrue(o.line().contains("You are not a high enough level to use this item"), o.line());
                o = make(d, admin, "wren", realm, equip(2, RUNE_BODY, true), null);
                assertEquals("refused", o.status(), "force passes no level: " + o.line());
                assertTrue(o.line().contains("You are not a high enough level to use this item"), o.line());
                assertEquals("applied", make(d, admin, "wren", realm, new StaffEdit.Stat(DEFENSE, 40, 40), null).status());
                o = make(d, admin, "wren", realm, equip(2, RUNE_BODY, false), null);
                assertEquals("refused", o.status(), o.line());
                assertTrue(o.line().contains("you need to complete the dragon slayer quest"), o.line());
                update(d.db(), "INSERT INTO staff_rules (capability, min_group) VALUES ('force_equip', " + StaffRules.OWNER + ")");
                Accounts.Refused unforced = assertThrows(Accounts.Refused.class,
                        () -> d.edits().submit(admin, id(), "wren", realm, equip(2, RUNE_BODY, true)));
                assertEquals(Accounts.Refusal.FORBIDDEN, unforced.kind());
                assertTrue(unforced.getMessage().contains("may not force_equip"), unforced.getMessage());
                update(d.db(), "DELETE FROM staff_rules WHERE capability = 'force_equip'");
                Accounts.Refused below = assertThrows(Accounts.Refused.class,
                        () -> d.edits().submit(mod, id(), "wren", realm, equip(0, WOODEN_SHIELD, false)));
                assertEquals(Accounts.Refusal.FORBIDDEN, below.kind(), "a Moderator equips nothing");
                String forced = id();
                o = d.edits().submit(admin, forced, "wren", realm, equip(2, RUNE_BODY, true));
                conserved(o);
                assertTrue(o.line().contains("forced"), o.line());
                assertEquals(List.of("true"), query(d.db(), "SELECT detail->'op'->>'force' FROM staff_actions WHERE detail->>'request' = '" + forced + "'"));
                assertEquals(List.of("4x1", "77x1 worn", "401x1 worn"), inventory(row(d.db(), "Wren")));

                // Online: the forced body still worn after the login's check, which reads levels alone.
                try (Client wren = logIn(d, "Wren"); Client owl = logIn(d, "Owl")) {
                    GameServer w = d.server();
                    java.util.function.Function<Player, List<Boolean>> wielded = p -> {
                        List<Boolean> out = new ArrayList<>();
                        for (int i = 0; i < p.inventory.size(); i++) {
                            out.add(p.inventory.get(i).wielded);
                        }
                        return out;
                    };
                    assertEquals(List.of(false, true, true), of(w, "Wren", wielded));
                    assertEquals("applied", make(d, admin, "wren", realm, spawn(BRONZE_AXE, 1), wren).status());
                    o = make(d, admin, "wren", realm, equip(3, BRONZE_AXE, false), wren);
                    conserved(o);
                    assertEquals(1, (int) o.world(), "made by the world holding it");
                    assertEquals(List.of(false, false, true, true), of(w, "Wren", wielded), "the axe takes the two-hander off");
                    int weapon = GameServers.world(w).image.definitions().item(BRONZE_AXE).wornItemIndex();
                    assertEquals(appearance(w, BRONZE_AXE), (int) of(w, "Wren", p -> p.wornItems[weapon]), "the axe shown");

                    // A duel being fought: a staked item is not put on.
                    w.call(() -> {
                        Player p = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                        Player q = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Owl"));
                        p.duel.recipient = q;
                        p.duel.active = true;
                        p.duel.confirmAccepted = true;
                        p.duel.offer.add(new Item(WOODEN_SHIELD, 1, false, false));
                        q.duel.recipient = p;
                        q.duel.active = true;
                        q.duel.confirmAccepted = true;
                        return null;
                    }, 10_000);
                    o = make(d, admin, "wren", realm, equip(0, WOODEN_SHIELD, false), wren);
                    assertEquals("refused", o.status(), o.line());
                    assertTrue(o.line().contains("staked"), o.line());
                    w.call(() -> {
                        GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren")).duel.resetAll();
                        GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Owl")).duel.resetAll();
                        return null;
                    }, 10_000);

                    assertTrue(wren.logOut(WAIT));
                    waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                            + " WHERE a.username = 'Wren' AND s.world IS NULL").size() == 1, owl, "Wren's final save");
                }
                assertEquals(List.of("4x1", "77x1", "401x1 worn", "87x1 worn"), inventory(row(d.db(), "Wren")), "stored as worn in play");
            }
        }

        @Test
        void withTheTabAnEquipMovesItIntoItsSlot(@TempDir Path dir) throws Exception {
            try (Deployment d = bootOn(dir, "rsccoleslaw.conf", Fixtures.KIMCHI, java.util.Map.of("member_world", "false"), "Heron", "Wren",
                    "Robin", "Finch")) {
                String realm = Fixtures.KIMCHI;
                StaffActor admin = staff(d.db(), "Heron", ADMIN);
                assertTrue(row(d.db(), "Wren").appearance().male(), "a man");
                for (int item : List.of(WOODEN_SHIELD, IRON_2H, CHAIN_TOP, DRAGON_SQUARE)) {
                    assertEquals("applied", make(d, admin, "wren", realm, spawn(item, 1), null).status());
                }

                // Offline: into the slot, what it takes off back into the inventory after it, a man's chain top worn as its body.
                conserved(make(d, admin, "wren", realm, equip(0, WOODEN_SHIELD, false), null));
                assertEquals(List.of("77x1", "1530x1", "1278x1"), inventory(row(d.db(), "Wren")));
                assertEquals(List.of("3:4x1"), equipment(row(d.db(), "Wren")));
                long wrenUser = Long.parseLong(query(d.db(), "SELECT user_id FROM accounts WHERE username = 'Wren'").getFirst());
                assertEquals(List.of(new fastrsc.backbone.admin.Users.Stack(WOODEN_SHIELD, 1, false, true)),
                        d.op().accounts().users().character(wrenUser, realm, "Wren").worn(), "worn, as the player's own page lists it");
                conserved(make(d, admin, "wren", realm, equip(0, IRON_2H, false), null));
                assertEquals(List.of("1530x1", "1278x1", "4x1"), inventory(row(d.db(), "Wren")), "the two-hander takes the shield off");
                assertEquals(List.of("4:77x1"), equipment(row(d.db(), "Wren")));
                conserved(make(d, admin, "wren", realm, equip(0, CHAIN_TOP, false), null));
                assertEquals(List.of("1278x1", "4x1"), inventory(row(d.db(), "Wren")));
                assertEquals(List.of("4:77x1", "6:" + CHAIN_BODY + "x1"), equipment(row(d.db(), "Wren")));
                StaffEdits.Outcome o = make(d, admin, "wren", realm, equip(0, DRAGON_SQUARE, true), null);
                assertEquals("refused", o.status(), o.line());
                assertEquals(fastrsc.server.player.Wield.MEMBERS, o.line(), "an item of members only on a free world, forced or not");

                // A full inventory: a two-hander over an axe and a shield has room for one of the two.
                for (String name : List.of("finch", "robin")) {
                    for (int item : List.of(BRONZE_AXE, WOODEN_SHIELD, IRON_2H)) {
                        assertEquals("applied", make(d, admin, name, realm, spawn(item, 1), null).status());
                    }
                    conserved(make(d, admin, name, realm, equip(0, BRONZE_AXE, false), null));
                    conserved(make(d, admin, name, realm, equip(0, WOODEN_SHIELD, false), null));
                    assertEquals("applied", make(d, admin, name, realm, spawn(BRONZE_AXE, 29), null).status());
                    o = make(d, admin, name, realm, equip(0, IRON_2H, false), null);
                    assertEquals("refused", o.status(), o.line());
                    assertEquals(fastrsc.server.player.Wield.NO_INVENTORY_ROOM, o.line());
                    o = make(d, admin, name, realm, new StaffEdit.Unequip(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, false, 1), null);
                    assertEquals("refused", o.status(), o.line());
                    assertEquals(fastrsc.server.player.Wield.NO_UNEQUIP_ROOM, o.line(), "an unequip into a full inventory");
                    assertEquals(List.of("3:4x1", "4:87x1"), equipment(row(d.db(), name.substring(0, 1).toUpperCase() + name.substring(1))));
                }
                assertEquals("applied", make(d, admin, "robin", realm, new StaffEdit.Remove(StaffEdit.Box.INVENTORY, 1, BRONZE_AXE, false, 1, 1), null).status());
                conserved(make(d, admin, "robin", realm, equip(0, IRON_2H, false), null));

                // Online, the same edits: the world leaves what the stored row's equip left.
                try (Client finch = logIn(d, "Finch")) {
                    GameServer w = d.server();
                    assertEquals("applied", make(d, admin, "finch", realm, new StaffEdit.Remove(StaffEdit.Box.INVENTORY, 1, BRONZE_AXE, false, 1, 1),
                            finch).status());
                    o = make(d, admin, "finch", realm, equip(0, IRON_2H, false), finch);
                    conserved(o);
                    assertEquals(1, (int) o.world(), "made by the world holding it");
                    assertEquals(List.of(-1, IRON_2H), of(w, "Finch", p -> List.of(p.equipment[3] == null ? -1 : p.equipment[3].id,
                            p.equipment[4] == null ? -1 : p.equipment[4].id)));
                    assertEquals(appearance(w, IRON_2H), (int) of(w, "Finch", p -> p.wornItems[4]), "the two-hander shown");
                    assertTrue(finch.logOut(WAIT));
                }
                waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                        + " WHERE a.username = 'Finch' AND s.world IS NULL").size() == 1, null, "Finch's final save");
                fastrsc.server.persist.CharacterRow finch = row(d.db(), "Finch");
                fastrsc.server.persist.CharacterRow robin = row(d.db(), "Robin");
                assertEquals(inventory(robin), inventory(finch), "the live equip's inventory, the stored one's");
                assertEquals(equipment(robin), equipment(finch), "the live equip's equipment, the stored one's");
                assertEquals(List.of("4:77x1"), equipment(finch));
            }
        }

        /**
         * On a realm with the equipment tab the login's level check reads a battlestaff's second level on agility: an equip
         * it would take off again is refused, forced or not, and one passing both stays worn through a login. An item of no
         * definition is refused for good, put on or taken off.
         */
        @Test
        void anEquipTheLoginWouldTakeOffIsRefused(@TempDir Path dir) throws Exception {
            try (Deployment d = bootOn(dir, "rsccoleslaw.conf", Fixtures.KIMCHI, java.util.Map.of(), "Heron", "Wren", "Owl")) {
                String realm = Fixtures.KIMCHI;
                StaffActor admin = staff(d.db(), "Heron", ADMIN);
                for (int skill : List.of(ATTACK, MAGIC)) {
                    assertEquals("applied", make(d, admin, "wren", realm, new StaffEdit.Stat(skill, 30, 30), null).status());
                }
                assertEquals("applied", make(d, admin, "wren", realm, spawn(BATTLESTAFF, 1), null).status());
                for (boolean force : List.of(false, true)) {
                    StaffEdits.Outcome o = make(d, admin, "wren", realm, equip(0, BATTLESTAFF, force), null);
                    assertEquals("refused", o.status(), o.line());
                    assertEquals("the login's level check would take it off again: a spear, throwing knife or staff also needs its level in Agility",
                            o.line(), "forced " + force);
                }
                assertEquals("applied", make(d, admin, "wren", realm, new StaffEdit.Stat(AGILITY, 30, 30), null).status());
                conserved(make(d, admin, "wren", realm, equip(0, BATTLESTAFF, false), null));
                assertEquals(List.of("4:" + BATTLESTAFF + "x1"), equipment(row(d.db(), "Wren")));
                try (Client wren = logIn(d, "Wren"); Client owl = logIn(d, "Owl")) {
                    assertEquals(BATTLESTAFF, (int) of(d.server(), "Wren", p -> p.equipment[4] == null ? -1 : p.equipment[4].id),
                            "still worn after the login's check");
                    assertTrue(wren.logOut(WAIT));
                    waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                            + " WHERE a.username = 'Wren' AND s.world IS NULL").size() == 1, owl, "Wren's final save");
                }
                assertEquals(List.of("4:" + BATTLESTAFF + "x1"), equipment(row(d.db(), "Wren")));

                // Rows no game path writes, refused alike on both paths by the shared rules: a slot holding more than one of an
                // item that does not stack, and a slot holding an item that putting another on would not take off.
                String owl = "WHERE account_id = (SELECT id FROM accounts WHERE username = 'Owl')";
                waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                        + " WHERE a.username = 'Owl' AND s.world IS NULL").size() == 1, null, "Owl's final save");
                assertEquals("applied", make(d, admin, "owl", realm, spawn(WOODEN_SHIELD, 2), null).status());
                conserved(make(d, admin, "owl", realm, equip(0, WOODEN_SHIELD, false), null));
                update(d.db(), "UPDATE characters SET eq_amount[1] = 2 " + owl);
                StaffEdits.Outcome bad = make(d, admin, "owl", realm, new StaffEdit.Unequip(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, false, 2), null);
                assertEquals(fastrsc.server.player.Wield.MISCOUNTED, bad.line(), bad.status());
                update(d.db(), "UPDATE characters SET eq_amount[1] = 1, inv_amount[1] = 2 " + owl);
                bad = make(d, admin, "owl", realm, new StaffEdit.Equip(0, WOODEN_SHIELD, false, 2, false), null);
                assertEquals(fastrsc.server.player.Wield.MISCOUNTED, bad.line(), bad.status());
                update(d.db(), "UPDATE characters SET inv_amount[1] = 1, eq_item[1] = " + MEDIUM_HELMET + " " + owl);
                bad = make(d, admin, "owl", realm, equip(0, WOODEN_SHIELD, false), null);
                assertEquals(fastrsc.server.player.Wield.SLOT_FILLED, bad.line(), bad.status());

                // An item of no definition on the stored row.
                assertEquals("applied", make(d, admin, "wren", realm, spawn(WOODEN_SHIELD, 1), null).status());
                update(d.db(), "UPDATE characters SET inv_item[1] = " + UNDEFINED + ", eq_item[1] = " + UNDEFINED
                        + " WHERE account_id = (SELECT id FROM accounts WHERE username = 'Wren')");
                StaffEdits.Outcome o = make(d, admin, "wren", realm, new StaffEdit.Equip(0, UNDEFINED, false, 1, false), null);
                assertEquals("refused", o.status(), o.line());
                assertEquals(fastrsc.server.player.Wield.UNKNOWN_ITEM, o.line());
                o = make(d, admin, "wren", realm, new StaffEdit.Unequip(StaffEdit.Box.EQUIPMENT, 4, UNDEFINED, false, 1), null);
                assertEquals("refused", o.status(), o.line());
                assertEquals(fastrsc.server.player.Wield.UNKNOWN_ITEM, o.line());
            }
        }

        /**
         * An equip racing a login, as {@code anEditRacingALoginIsMadeOnce}, the order forced by which waits on the session
         * first: the edit, made on the stored row the login then reads; then the login, its world making the edit. Once each.
         */
        @Test
        void anEquipRacingALoginIsMadeOnce(@TempDir Path dir) throws Exception {
            try (Deployment d = bootOn(dir, "rsccoleslaw.conf", Fixtures.KIMCHI, java.util.Map.of(), "Heron", "Wren")) {
                String realm = Fixtures.KIMCHI;
                StaffActor admin = staff(d.db(), "Heron", ADMIN);
                update(d.db(), "INSERT INTO game_sessions (account_id, realm) SELECT ch.account_id, ch.realm FROM characters ch"
                    + " JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren' ON CONFLICT DO NOTHING");
                for (int round = 0; round < 2; round++) {
                    assertEquals("applied", make(d, admin, "wren", realm, spawn(WOODEN_SHIELD, 1), null).status());
                    Client wren;
                    CompletableFuture<StaffEdits.Outcome> edit;
                    String request = id();
                    try (Connection hold = DriverManager.getConnection(d.url(), "postgres", null)) {
                        hold.setAutoCommit(false);
                        try (PreparedStatement p = hold.prepareStatement("SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                                + " WHERE a.username = 'Wren' FOR UPDATE OF s")) {
                            p.executeQuery().close();
                        }
                        java.util.function.Supplier<CompletableFuture<StaffEdits.Outcome>> submit = () -> CompletableFuture.supplyAsync(
                                () -> d.edits().submit(admin, request, "wren", realm, equip(0, WOODEN_SHIELD, false)));
                        if (round == 0) {
                            edit = submit.get();
                            waiters(d, 1, "the edit waiting on the session");
                            wren = loginWaiting(d, 2);
                        } else {
                            wren = loginWaiting(d, 1);
                            edit = submit.get();
                            waiters(d, 2, "the edit waiting on the session after the login");
                        }
                        hold.commit();
                    }
                    assertEquals(0x40, wren.answer() & 0x40, "the login made");
                    int r = round;
                    try (Client c = wren) {
                        StaffEdits.Outcome o = edit.get();
                        o = o.done() ? o : settled(d, admin, request, c);
                        conserved(o);
                        assertEquals(r == 0 ? null : 1, o.world(), r == 0 ? "the edit first: made on the stored row" : "the login first: made by its world");
                        waitFor(() -> of(d.server(), "Wren", p -> p) != null, c, "Wren in the world");
                        assertEquals(List.of(r, WOODEN_SHIELD), of(d.server(), "Wren", p -> List.of(count(p.inventory, WOODEN_SHIELD),
                                p.equipment[3] == null ? -1 : p.equipment[3].id)), "round " + round + ": made once, " + o.world());
                        assertTrue(c.logOut(WAIT));
                    }
                    waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                            + " WHERE a.username = 'Wren' AND s.world IS NULL").size() == 1, null, "Wren's final save");
                    assertEquals(List.of(round, 0, 1), stored(d.db(), "Wren", WOODEN_SHIELD));
                }
            }
        }
    }

    /**
     * Unequip: a worn item taken off through the game's own unwield, offline on the stored row and online by the world, on a
     * realm without the equipment tab (unwielded in place) and one with it (out of its slot into the inventory, whole), each
     * conserving the count. A woman's chain top comes off as its body; a worn stack comes off whole; a full inventory
     * refuses it with the game's line; a staked item is not taken off during a duel's fight; the live and stored unequips
     * leave twin characters alike; one racing a login is made once.
     * Website edits are a deliberate deviation (design §2, D-staff-edits).
     */
    static class Unequip {

        private static final int WOODEN_SHIELD = 4;
        private static final int IRON_2H = 77;
        private static final int CHAIN_TOP = 1530;
        private static final int CHAIN_BODY = 113;
        private static final int BRONZE_DART = 1013;

        private static StaffEdit.Unequip off(StaffEdit.Box from, int slot, int item, int amount) {
            return new StaffEdit.Unequip(from, slot, item, false, amount);
        }

        @Test
        void withoutTheTabAnUnequipUnwieldsInPlace(@TempDir Path dir) throws Exception {
            try (Deployment d = boot(dir, "Heron", "Wren", "Kestrel", "Owl")) {
                String realm = Fixtures.RADIUM;
                StaffActor admin = staff(d.db(), "Heron", ADMIN);
                StaffActor mod = staff(d.db(), "Kestrel", MOD);
                assertEquals("applied", Equip.make(d, admin, "wren", realm, Equip.spawn(WOODEN_SHIELD, 1), null).status());
                assertEquals("applied", Equip.make(d, admin, "wren", realm, Equip.spawn(BRONZE_DART, 50), null).status());
                Equip.conserved(Equip.make(d, admin, "wren", realm, Equip.equip(0, WOODEN_SHIELD, false), null));
                Equip.conserved(Equip.make(d, admin, "wren", realm, new StaffEdit.Equip(1, BRONZE_DART, false, 50, false), null));
                assertEquals(List.of("4x1 worn", "1013x50 worn"), Equip.inventory(row(d.db(), "Wren")));

                // Offline: unwielded in place, a stack whole; again, refused.
                StaffEdits.Outcome o = Equip.make(d, admin, "wren", realm, off(StaffEdit.Box.INVENTORY, 0, WOODEN_SHIELD, 1), null);
                Equip.conserved(o);
                assertEquals(null, o.world(), "made on the stored row");
                Equip.conserved(Equip.make(d, admin, "wren", realm, off(StaffEdit.Box.INVENTORY, 1, BRONZE_DART, 50), null));
                assertEquals(List.of("4x1", "1013x50"), Equip.inventory(row(d.db(), "Wren")));
                o = Equip.make(d, admin, "wren", realm, off(StaffEdit.Box.INVENTORY, 0, WOODEN_SHIELD, 1), null);
                assertEquals("refused", o.status(), o.line());
                assertTrue(o.line().contains("not worn"), o.line());
                o = Equip.make(d, admin, "wren", realm, off(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, 1), null);
                assertEquals("refused", o.status(), "no equipment tab: " + o.line());
                Accounts.Refused below = assertThrows(Accounts.Refused.class,
                        () -> d.edits().submit(mod, id(), "wren", realm, off(StaffEdit.Box.INVENTORY, 0, WOODEN_SHIELD, 1)));
                assertEquals(Accounts.Refusal.FORBIDDEN, below.kind(), "a Moderator unequips nothing");

                // Online.
                Equip.conserved(Equip.make(d, admin, "wren", realm, Equip.equip(0, WOODEN_SHIELD, false), null));
                try (Client wren = logIn(d, "Wren"); Client owl = logIn(d, "Owl")) {
                    GameServer w = d.server();
                    int shieldSlot = GameServers.world(w).image.definitions().item(WOODEN_SHIELD).wornItemIndex();
                    assertEquals(Equip.appearance(w, WOODEN_SHIELD), (int) of(w, "Wren", p -> p.wornItems[shieldSlot]), "the shield shown");

                    // A duel being fought: a staked item is not taken off.
                    w.call(() -> {
                        Player p = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                        Player q = GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Owl"));
                        p.duel.recipient = q;
                        p.duel.active = true;
                        p.duel.confirmAccepted = true;
                        p.duel.offer.add(new Item(WOODEN_SHIELD, 1, false, false));
                        q.duel.recipient = p;
                        q.duel.active = true;
                        q.duel.confirmAccepted = true;
                        return null;
                    }, 10_000);
                    o = Equip.make(d, admin, "wren", realm, off(StaffEdit.Box.INVENTORY, 0, WOODEN_SHIELD, 1), wren);
                    assertEquals("refused", o.status(), o.line());
                    assertTrue(o.line().contains("staked"), o.line());
                    w.call(() -> {
                        GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Wren")).duel.resetAll();
                        GameServers.world(w).onlinePlayer.apply(Logins.usernameToHash("Owl")).duel.resetAll();
                        return null;
                    }, 10_000);

                    o = Equip.make(d, admin, "wren", realm, off(StaffEdit.Box.INVENTORY, 0, WOODEN_SHIELD, 1), wren);
                    Equip.conserved(o);
                    assertEquals(1, (int) o.world(), "made by the world holding it");
                    assertEquals(false, of(w, "Wren", p -> p.inventory.get(0).wielded));
                    assertEquals(0, (int) of(w, "Wren", p -> p.wornItems[shieldSlot]), "the shield no longer shown");
                    assertTrue(wren.logOut(WAIT));
                    waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                            + " WHERE a.username = 'Wren' AND s.world IS NULL").size() == 1, owl, "Wren's final save");
                }
                assertEquals(List.of("4x1", "1013x50"), Equip.inventory(row(d.db(), "Wren")));
            }
        }

        @Test
        void withTheTabAnUnequipTakesItOutOfItsSlot(@TempDir Path dir) throws Exception {
            try (Deployment d = bootOn(dir, "rsccoleslaw.conf", Fixtures.KIMCHI, java.util.Map.of(), "Heron", "Wren", "Robin", "Finch", "Lark")) {
                String realm = Fixtures.KIMCHI;
                StaffActor admin = staff(d.db(), "Heron", ADMIN);
                update(d.db(), "UPDATE characters SET male = false WHERE account_id = (SELECT id FROM accounts WHERE username = 'Robin')");

                // Offline: the shield and a stack of darts out of their slots, whole, into the inventory.
                for (int[] it : new int[][] {{WOODEN_SHIELD, 1}, {BRONZE_DART, 50}}) {
                    assertEquals("applied", Equip.make(d, admin, "wren", realm, Equip.spawn(it[0], it[1]), null).status());
                }
                Equip.conserved(Equip.make(d, admin, "wren", realm, Equip.equip(0, WOODEN_SHIELD, false), null));
                Equip.conserved(Equip.make(d, admin, "wren", realm, new StaffEdit.Equip(0, BRONZE_DART, false, 50, false), null));
                assertEquals(List.of("3:4x1", "4:1013x50"), Equip.equipment(row(d.db(), "Wren")));
                StaffEdits.Outcome o = Equip.make(d, admin, "wren", realm, off(StaffEdit.Box.EQUIPMENT, 4, BRONZE_DART, 50), null);
                Equip.conserved(o);
                assertEquals(null, o.world(), "made on the stored row");
                Equip.conserved(Equip.make(d, admin, "wren", realm, off(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, 1), null));
                assertEquals(List.of("1013x50", "4x1"), Equip.inventory(row(d.db(), "Wren")));
                assertEquals(List.of(), Equip.equipment(row(d.db(), "Wren")));
                o = Equip.make(d, admin, "wren", realm, off(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, 1), null);
                assertEquals("refused", o.status(), "the slot is empty: " + o.line());
                Accounts.Refused move = assertThrows(Accounts.Refused.class, () -> StaffEdits.edit(
                        "{\"kind\": \"move\", \"from\": \"equipment\", \"slot\": 3, \"item\": 4, \"expected\": 1, \"amount\": 1, \"to\": \"inventory\"}"));
                assertEquals(Accounts.Refusal.RULES, move.kind(), "a worn item leaves its slot only by an unequip");

                // A woman's chain body is worn as its top, and comes off as the body.
                assertEquals("applied", Equip.make(d, admin, "robin", realm, Equip.spawn(CHAIN_BODY, 1), null).status());
                Equip.conserved(Equip.make(d, admin, "robin", realm, Equip.equip(0, CHAIN_BODY, false), null));
                assertEquals(List.of("6:" + CHAIN_TOP + "x1"), Equip.equipment(row(d.db(), "Robin")));
                Equip.conserved(Equip.make(d, admin, "robin", realm, off(StaffEdit.Box.EQUIPMENT, 6, CHAIN_TOP, 1), null));
                assertEquals(List.of(CHAIN_BODY + "x1"), Equip.inventory(row(d.db(), "Robin")));
                assertEquals(List.of(), Equip.equipment(row(d.db(), "Robin")));

                // A full inventory refuses it with the game's line; twins, one offline and one online, then left alike.
                for (String name : List.of("finch", "lark")) {
                    for (int item : List.of(BRONZE_AXE, WOODEN_SHIELD, IRON_2H)) {
                        assertEquals("applied", Equip.make(d, admin, name, realm, Equip.spawn(item, 1), null).status());
                    }
                    Equip.conserved(Equip.make(d, admin, name, realm, Equip.equip(0, BRONZE_AXE, false), null));
                    Equip.conserved(Equip.make(d, admin, name, realm, Equip.equip(0, WOODEN_SHIELD, false), null));
                    assertEquals("applied", Equip.make(d, admin, name, realm, Equip.spawn(BRONZE_AXE, 29), null).status());
                    o = Equip.make(d, admin, name, realm, off(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, 1), null);
                    assertEquals(fastrsc.server.player.Wield.NO_UNEQUIP_ROOM, o.line());
                    assertEquals("applied", Equip.make(d, admin, name, realm, new StaffEdit.Remove(StaffEdit.Box.INVENTORY, 1, BRONZE_AXE, false, 1, 1),
                            null).status());
                }
                Equip.conserved(Equip.make(d, admin, "lark", realm, off(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, 1), null));
                try (Client finch = logIn(d, "Finch")) {
                    GameServer w = d.server();
                    assertEquals("applied", Equip.make(d, admin, "finch", realm, Equip.spawn(WOODEN_SHIELD, 1), finch).status());
                    o = Equip.make(d, admin, "finch", realm, off(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, 1), finch);
                    assertEquals(fastrsc.server.player.Wield.NO_UNEQUIP_ROOM, o.line(), "online too");
                    int last = of(w, "Finch", p -> p.inventory.size() - 1);
                    assertEquals("applied", Equip.make(d, admin, "finch", realm, new StaffEdit.Remove(StaffEdit.Box.INVENTORY, last, WOODEN_SHIELD, false,
                            1, 1), finch).status());
                    o = Equip.make(d, admin, "finch", realm, off(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, 1), finch);
                    Equip.conserved(o);
                    assertEquals(1, (int) o.world(), "made by the world holding it");
                    assertEquals(List.of(-1, BRONZE_AXE), of(w, "Finch", p -> List.of(p.equipment[3] == null ? -1 : p.equipment[3].id,
                            p.equipment[4] == null ? -1 : p.equipment[4].id)));
                    int shieldSprite = GameServers.world(w).image.definitions().item(WOODEN_SHIELD).wornItemIndex();
                    assertEquals(0, (int) of(w, "Finch", p -> p.wornItems[shieldSprite]), "the shield no longer shown");
                    assertTrue(finch.logOut(WAIT));
                }
                waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                        + " WHERE a.username = 'Finch' AND s.world IS NULL").size() == 1, null, "Finch's final save");
                assertEquals(Equip.inventory(row(d.db(), "Lark")), Equip.inventory(row(d.db(), "Finch")), "the live unequip's inventory, the stored one's");
                assertEquals(Equip.equipment(row(d.db(), "Lark")), Equip.equipment(row(d.db(), "Finch")), "the live unequip's equipment, the stored one's");
                assertEquals(List.of("4:87x1"), Equip.equipment(row(d.db(), "Finch")));
            }
        }

        /**
         * An unequip racing a login, the order forced as {@code anEquipRacingALoginIsMadeOnce}'s: the edit first, then the
         * login. Once each.
         */
        @Test
        void anUnequipRacingALoginIsMadeOnce(@TempDir Path dir) throws Exception {
            try (Deployment d = bootOn(dir, "rsccoleslaw.conf", Fixtures.KIMCHI, java.util.Map.of(), "Heron", "Wren")) {
                String realm = Fixtures.KIMCHI;
                StaffActor admin = staff(d.db(), "Heron", ADMIN);
                update(d.db(), "INSERT INTO game_sessions (account_id, realm) SELECT ch.account_id, ch.realm FROM characters ch"
                    + " JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren' ON CONFLICT DO NOTHING");
                for (int round = 0; round < 2; round++) {
                    assertEquals("applied", Equip.make(d, admin, "wren", realm, Equip.spawn(WOODEN_SHIELD, 1), null).status());
                    int last = round;
                    Equip.conserved(Equip.make(d, admin, "wren", realm, Equip.equip(last, WOODEN_SHIELD, false), null));
                    Client wren;
                    CompletableFuture<StaffEdits.Outcome> edit;
                    String request = id();
                    try (Connection hold = DriverManager.getConnection(d.url(), "postgres", null)) {
                        hold.setAutoCommit(false);
                        try (PreparedStatement p = hold.prepareStatement("SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                                + " WHERE a.username = 'Wren' FOR UPDATE OF s")) {
                            p.executeQuery().close();
                        }
                        java.util.function.Supplier<CompletableFuture<StaffEdits.Outcome>> submit = () -> CompletableFuture.supplyAsync(
                                () -> d.edits().submit(admin, request, "wren", realm, off(StaffEdit.Box.EQUIPMENT, 3, WOODEN_SHIELD, 1)));
                        if (round == 0) {
                            edit = submit.get();
                            waiters(d, 1, "the edit waiting on the session");
                            wren = loginWaiting(d, 2);
                        } else {
                            wren = loginWaiting(d, 1);
                            edit = submit.get();
                            waiters(d, 2, "the edit waiting on the session after the login");
                        }
                        hold.commit();
                    }
                    assertEquals(0x40, wren.answer() & 0x40, "the login made");
                    int r = round;
                    try (Client c = wren) {
                        StaffEdits.Outcome o = edit.get();
                        o = o.done() ? o : settled(d, admin, request, c);
                        Equip.conserved(o);
                        assertEquals(r == 0 ? null : 1, o.world(), r == 0 ? "the edit first: made on the stored row" : "the login first: made by its world");
                        waitFor(() -> of(d.server(), "Wren", p -> p) != null, c, "Wren in the world");
                        assertEquals(List.of(r + 1, -1), of(d.server(), "Wren", p -> List.of(count(p.inventory, WOODEN_SHIELD),
                                p.equipment[3] == null ? -1 : p.equipment[3].id)), "round " + round + ": made once, " + o.world());
                        assertTrue(c.logOut(WAIT));
                    }
                    waitFor(() -> query(d.db(), "SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                            + " WHERE a.username = 'Wren' AND s.world IS NULL").size() == 1, null, "Wren's final save");
                    assertEquals(List.of(round + 1, 0, 0), stored(d.db(), "Wren", WOODEN_SHIELD));
                }
            }
        }
    }
}
