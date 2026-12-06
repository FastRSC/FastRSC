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
import fastrsc.backbone.admin.StaffEditBell;
import fastrsc.backbone.admin.StaffEdits;
import fastrsc.backbone.admin.TestActors;
import fastrsc.backbone.admin.Users;
import fastrsc.server.GameServer;
import fastrsc.server.GameServers;
import fastrsc.server.login.Logins;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.model.player.Player;
import fastrsc.server.staff.StaffEdit;
import fastrsc.server.staff.StaffRules;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The staff edits' guards on a running world over real sockets and Postgres (docs/staff-edits.md): a banned staff member
 * edits nothing; an item made is one the realm has, live and stored, in the inventory and the bank; an edit failing on
 * its data is refused and one failing otherwise waits, neither holding up the rest or the staff channel's lines; an edit
 * picked again is checked again against its issuer's rank and ban; a stored write needs its row unheld and moves its
 * session on; a user who made edits can be deleted, the edits keeping their name. Needs {@code -Dfastrsc.dataRoot}.
 * Website edits are a deliberate deviation (design §2, D-staff-edits).
 */
class StaffEditsReviewTest {

    private static final int COINS = 10;
    /** One past the realm's {@code restrict_item_id} (uranium.conf), and defined. */
    private static final int RESTRICTED = 1290;
    private static final Duration WAIT = Duration.ofSeconds(20);

    private record Dep(String url, Worlds worlds, Operator op, Database db, RsaKeys keys) implements AutoCloseable {
        @Override
        public void close() {
            db.close();
            op.close();
            worlds.close();
        }
    }

    private static Dep boot(Path dir, String... names) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, names);
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment");
        }
        Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1));
        return new Dep(url, worlds, Operator.open(config, dir), Database.open(Deployed.database(url)), RsaKeys.load(root));
    }

    private static void update(Database db, String sql) {
        db.tx(c -> {
            try (Statement st = c.createStatement()) {
                st.executeUpdate(sql);
            }
            return null;
        });
    }

    private static List<String> query(Database db, String sql) {
        return db.idempotent(c -> {
            List<String> out = new ArrayList<>();
            try (Statement st = c.createStatement(); var rs = st.executeQuery(sql)) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
            return out;
        });
    }

    /** The user of the account {@code name} made staff of {@code group}, as its website session names it. */
    private static StaffActor staff(Database db, String name, int group) {
        update(db, "UPDATE users SET rank = " + group + " WHERE id = (SELECT user_id FROM accounts WHERE username = '" + name + "')");
        long user = Long.parseLong(query(db, "SELECT user_id FROM accounts WHERE username = '" + name + "'").getFirst());
        return TestActors.of(user, name, group);
    }

    /** The stored amount of {@code item} in the character's inventory and bank, in that order, as a login reads it. */
    private static List<Integer> stored(Database db, String name, int item) {
        long character = Long.parseLong(query(db, "SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                + " WHERE a.username = '" + name + "'").getFirst());
        fastrsc.backbone.store.CacheKeys keys = new fastrsc.backbone.store.CacheKeys(db);
        fastrsc.server.persist.CharacterRow r = db.snapshot(c -> fastrsc.backbone.store.PgCharacterStore.readStored(c, character, keys)).row();
        return List.of(r.inventory().stream().filter(x -> x.id() == item).mapToInt(x -> x.amount()).sum(),
                r.bank().stream().filter(x -> x.id() == item).mapToInt(x -> x.amount()).sum());
    }

    /** An open edit of {@code name}'s character by the user {@code issuer}, as a world's miss leaves one: to be picked again. */
    private static String missed(Database db, long issuer, String issuerName, int group, String name, StaffEdit e) {
        String id = UUID.randomUUID().toString();
        update(db, "INSERT INTO staff_edits (request_id, character_id, account_id, issuer_user, issuer_name, issuer_group, op, status)"
                + " SELECT '" + id + "'::uuid, ch.id, ch.account_id, " + issuer + ", '" + issuerName + "', " + group + ", '" + e.json()
                + "'::jsonb, 'missed' FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = '" + name + "'");
        return id;
    }

    private interface Check {
        boolean ok() throws Exception;
    }

    private static void waitFor(Check check, String what) throws Exception {
        long deadline = System.nanoTime() + WAIT.toNanos();
        while (!check.ok()) {
            if (System.nanoTime() > deadline) {
                throw new AssertionError("never " + what);
            }
            Thread.sleep(100);
        }
    }

    /**
     * A banned staff member's website session is kept, but its actor is a player's (Accounts.staffActor): an edit is checked
     * on the stricter of that group and the stored rank, a player's while banned, and refused.
     */
    @Test
    void aBannedAdminSpawnsNothing(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Wren")) {
            Accounts accounts = d.op().accounts();
            Users.SignedIn in = accounts.users().signIn(new Users.Proved("discord", "987654321", "rogue", "Rogue", ""));
            update(d.db(), "UPDATE users SET rank = " + StaffRules.ADMIN + ", banned_until_ms = -1 WHERE id = " + in.user());
            Accounts.MapSession site = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            StaffActor banned = accounts.staffActor(site.token(), "10.0.0.1", Accounts.MapPolicy.of(true));
            assertEquals(StaffRules.USER, banned.group(), "the site's actor of a banned Admin is a player's");
            Accounts.Refused r = assertThrows(Accounts.Refused.class, () -> d.op().staffEdits().submit(banned, UUID.randomUUID().toString(),
                    "wren", "radium", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 1_000_000)),
                    "a banned Admin's spawn is refused");
            assertEquals(Accounts.Refusal.FORBIDDEN, r.kind());
        }
    }

    /** A spawn into the bank is of an item the realm has, stored and live alike: an undefined id is refused. */
    @Test
    void aLiveBankSpawnOfAnUndefinedItemIsRefused(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Heron", "Wren")) {
            update(d.db(), "UPDATE users SET rank = " + StaffRules.ADMIN + " WHERE id = (SELECT user_id FROM accounts WHERE username = 'Heron')");
            long user = d.db().snapshot(c -> {
                try (var p = c.prepareStatement("SELECT user_id FROM accounts WHERE username = 'Heron'"); var rs = p.executeQuery()) {
                    rs.next();
                    return rs.getLong(1);
                }
            });
            StaffActor admin = TestActors.of(user, "Heron", StaffRules.ADMIN);
            int undefined = 50_000;
            StaffEdits.Outcome off = d.op().staffEdits().submit(admin, UUID.randomUUID().toString(), "wren", "radium",
                    new StaffEdit.Spawn(StaffEdit.Box.BANK, undefined, false, 5));
            assertEquals("refused", off.status(), "stored path: " + off.line());

            GameServer server = d.worlds().worlds().getFirst().server();
            try (Client wren = Client.connect(server.port(), "Wren")) {
                wren.sendLogin(Deployed.PASSWORD, d.keys());
                assertEquals(0x40, wren.answer() & 0x40);
                long deadline = System.nanoTime() + WAIT.toNanos();
                while (server.call(() -> {
                    Player p = GameServers.world(server).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                    return p != null && p.loggedIn;
                }, 10_000) != Boolean.TRUE) {
                    if (System.nanoTime() > deadline) {
                        throw new AssertionError("Wren never in the world");
                    }
                    wren.heartbeat();
                    Thread.sleep(100);
                }
                String id = UUID.randomUUID().toString();
                StaffEdits.Outcome on = d.op().staffEdits().submit(admin, id, "wren", "radium",
                        new StaffEdit.Spawn(StaffEdit.Box.BANK, undefined, false, 5));
                while (!on.done()) {
                    if (System.nanoTime() > deadline) {
                        throw new AssertionError("never settled");
                    }
                    wren.heartbeat();
                    d.op().staffEdits().sweep(null);
                    Thread.sleep(100);
                    on = d.op().staffEdits().outcome(admin, id);
                }
                assertEquals("refused", on.status(), "live path: " + on.line());
            }
        }
    }

    /**
     * An item past the realm's {@code restrict_item_id}, and an undefined one, is made in neither container, stored or live;
     * each container still takes one the realm has.
     */
    @Test
    void anItemTheRealmLacksIsMadeNowhere(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Heron", "Wren")) {
            StaffActor admin = staff(d.db(), "Heron", StaffRules.ADMIN);
            GameServer server = d.worlds().worlds().getFirst().server();
            assertTrue(server.call(() -> GameServers.world(server).image.definitions().item(RESTRICTED) != null, 10_000),
                    "the restricted item is defined");
            for (StaffEdit.Box box : List.of(StaffEdit.Box.INVENTORY, StaffEdit.Box.BANK)) {
                for (int item : List.of(RESTRICTED, 50_000)) {
                    StaffEdits.Outcome o = d.op().staffEdits().submit(admin, UUID.randomUUID().toString(), "wren", "radium",
                            new StaffEdit.Spawn(box, item, false, 1));
                    assertEquals("refused", o.status(), "stored, " + box + ", item " + item + ": " + o.line());
                }
            }
            assertEquals("applied", d.op().staffEdits().submit(admin, UUID.randomUUID().toString(), "wren", "radium",
                    new StaffEdit.Spawn(StaffEdit.Box.BANK, COINS, false, 3)).status());

            try (Client wren = Client.connect(server.port(), "Wren")) {
                wren.sendLogin(Deployed.PASSWORD, d.keys());
                assertEquals(0x40, wren.answer() & 0x40);
                waitFor(() -> {
                    wren.heartbeat();
                    return server.call(() -> {
                        Player p = GameServers.world(server).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                        return p != null && p.loggedIn;
                    }, 10_000) == Boolean.TRUE;
                }, "Wren in the world");
                for (StaffEdit.Box box : List.of(StaffEdit.Box.INVENTORY, StaffEdit.Box.BANK)) {
                    for (int item : List.of(RESTRICTED, 50_000, COINS)) {
                        String id = UUID.randomUUID().toString();
                        d.op().staffEdits().submit(admin, id, "wren", "radium", new StaffEdit.Spawn(box, item, false, 2));
                        waitFor(() -> {
                            wren.heartbeat();
                            d.op().staffEdits().sweep(null);
                            return d.op().staffEdits().outcome(admin, id).done();
                        }, "the live edit settled");
                        StaffEdits.Outcome o = d.op().staffEdits().outcome(admin, id);
                        assertEquals(item == COINS ? "applied" : "refused", o.status(), "live, " + box + ", item " + item + ": " + o.line());
                    }
                }
                assertEquals(List.of(2, 5), server.call(() -> {
                    Player p = GameServers.world(server).onlinePlayer.apply(Logins.usernameToHash("Wren"));
                    int inventory = 0;
                    int bank = 0;
                    for (int i = 0; i < p.inventory.size(); i++) {
                        inventory += p.inventory.get(i).id == COINS ? p.inventory.get(i).amount : 0;
                    }
                    for (int i = 0; i < p.bank.size(); i++) {
                        bank += p.bank.get(i).id == COINS ? p.bank.get(i).amount : 0;
                        assertTrue(p.bank.get(i).id <= 1289, "nothing past restrict_item_id in the bank");
                    }
                    return List.of(inventory, bank);
                }, 10_000));
            }
        }
    }

    /**
     * The sweep looks at each open edit on its own: one whose data no look can make is refused with its reason, one that
     * fails otherwise waits longer each time, and a newer edit behind both is made; the staff channel gets its line all the
     * same. The second is made once whatever failed is mended.
     */
    @Test
    void aFailingEditHoldsUpNoOther(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Heron", "Wren")) {
            StaffActor admin = staff(d.db(), "Heron", StaffRules.ADMIN);
            String poisoned = UUID.randomUUID().toString();
            update(d.db(), "INSERT INTO staff_edits (request_id, character_id, account_id, issuer_user, issuer_name, issuer_group, op, status, created_at)"
                    + " SELECT '" + poisoned + "'::uuid, ch.id, ch.account_id, " + admin.userId() + ", 'Heron', " + StaffRules.ADMIN
                    + ", '{\"kind\": \"melt\"}'::jsonb, 'missed', now() - interval '1 hour' FROM characters ch JOIN accounts a"
                    + " ON a.id = ch.account_id WHERE a.username = 'Wren'");
            String failing = missed(d.db(), admin.userId(), "Heron", StaffRules.ADMIN, "Wren", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 7));
            update(d.db(), "UPDATE staff_edits SET created_at = now() - interval '30 minutes' WHERE request_id = '" + failing + "'");
            // A failure that is not the edit's data: the write of its attempt refused by the database, until mended.
            update(d.db(), "CREATE FUNCTION review_refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " RAISE EXCEPTION 'the disk is full'; END $$");
            update(d.db(), "CREATE TRIGGER review_refuse BEFORE UPDATE OF attempt ON staff_edits FOR EACH ROW"
                    + " WHEN (NEW.request_id = '" + failing + "'::uuid AND NEW.attempt <> OLD.attempt) EXECUTE FUNCTION review_refuse()");
            String good = missed(d.db(), admin.userId(), "Heron", StaffRules.ADMIN, "Wren", new StaffEdit.Spawn(StaffEdit.Box.BANK, COINS, false, 5));

            List<StaffEdits.Posted> posted = new CopyOnWriteArrayList<>();
            List<String> log = new CopyOnWriteArrayList<>();
            try (StaffEditBell _ = new StaffEditBell(d.op().staffEdits(), d.op().staffAuctions(), posted::add, log::add).start()) {
                waitFor(() -> posted.stream().anyMatch(p -> p.text().contains("made 5")), "the newer edit made and posted: " + log);
                assertEquals("applied", d.op().staffEdits().outcome(admin, good).status());
                StaffEdits.Outcome bad = d.op().staffEdits().outcome(admin, poisoned);
                assertEquals("refused", bad.status());
                assertTrue(bad.line().startsWith("not made: "), bad.line());
                waitFor(() -> !query(d.db(), "SELECT 1 FROM staff_edits WHERE request_id = '" + failing + "' AND failures > 0"
                        + " AND retry_at > now()").isEmpty(), "the failing edit waiting");
                assertEquals("pending", d.op().staffEdits().outcome(admin, failing).status(), "a failure not of its data refuses nothing");
                assertEquals(List.of(0, 5), stored(d.db(), "Wren", COINS));

                update(d.db(), "DROP TRIGGER review_refuse ON staff_edits");
                waitFor(() -> d.op().staffEdits().outcome(admin, failing).done(), "the mended edit made");
                assertEquals("applied", d.op().staffEdits().outcome(admin, failing).status());
                assertEquals(List.of(7, 5), stored(d.db(), "Wren", COINS));
                waitFor(() -> posted.stream().anyMatch(p -> p.text().contains("made 7")), "its line posted");
            }
        }
    }

    /**
     * A move out of the equipment, which no edit reads any more, left pending to a world whose session has ended: refused
     * for good at the sweep's first look, with its reason, and nothing made.
     */
    @Test
    void aMoveOutOfTheEquipmentLeftPendingIsRefusedForGood(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Heron", "Wren")) {
            StaffActor admin = staff(d.db(), "Heron", StaffRules.ADMIN);
            String old = UUID.randomUUID().toString();
            update(d.db(), "INSERT INTO staff_edits (request_id, character_id, account_id, issuer_user, issuer_name, issuer_group, op, status,"
                    + " world, epoch, updated_at) SELECT '" + old + "'::uuid, ch.id, ch.account_id, " + admin.userId() + ", 'Heron', "
                    + StaffRules.ADMIN + ", '{\"kind\": \"move\", \"from\": \"equipment\", \"slot\": 3, \"item\": 10, \"noted\": false,"
                    + " \"expected\": 1, \"amount\": 1, \"to\": \"inventory\"}'::jsonb, 'pending', 1, 7, now() - interval '1 hour'"
                    + " FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren'");
            d.op().staffEdits().sweep(null);
            StaffEdits.Outcome o = d.op().staffEdits().outcome(admin, old);
            assertEquals("refused", o.status(), o.line());
            assertEquals("not made: an item moves between the inventory and the bank", o.line());
            assertEquals(List.of("0"), query(d.db(), "SELECT failures FROM staff_edits WHERE request_id = '" + old + "'"), "refused at the first look");
            assertEquals(List.of(0, 0), stored(d.db(), "Wren", COINS));
        }
    }

    /**
     * An edit picked again is checked again against its issuer's rank and ban as they stand: an Admin banned since, or
     * demoted below the capability, makes nothing.
     */
    @Test
    void anEditPickedAgainIsCheckedAgain(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Heron", "Kestrel", "Wren")) {
            StaffActor heron = staff(d.db(), "Heron", StaffRules.ADMIN);
            StaffActor kestrel = staff(d.db(), "Kestrel", StaffRules.ADMIN);
            String banned = missed(d.db(), heron.userId(), "Heron", StaffRules.ADMIN, "Wren", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 9));
            String demoted = missed(d.db(), kestrel.userId(), "Kestrel", StaffRules.ADMIN, "Wren", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 9));
            update(d.db(), "UPDATE users SET banned_until_ms = -1 WHERE id = " + heron.userId());
            update(d.db(), "UPDATE users SET rank = " + StaffRules.MOD + " WHERE id = " + kestrel.userId());
            d.op().staffEdits().sweep(null);
            StaffEdits.Outcome b = d.op().staffEdits().outcome(heron, banned);
            assertEquals("refused", b.status(), b.line());
            StaffEdits.Outcome m = d.op().staffEdits().outcome(kestrel, demoted);
            assertEquals("refused", m.status(), m.line());
            assertTrue(m.line().contains("may not spawn_items"), m.line());
            assertEquals(List.of(0, 0), stored(d.db(), "Wren", COINS));
        }
    }

    /**
     * A forced equip picked again is checked again against {@code force_equip} as it stands: one withdrawn since is refused,
     * and the same equip unforced is not; an equip, its flag with it, and an unequip read back from their JSON and the bus as
     * they were written.
     */
    @Test
    void aForcedEquipPickedAgainIsCheckedAgainstForce(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Heron", "Wren")) {
            StaffActor heron = staff(d.db(), "Heron", StaffRules.ADMIN);
            StaffEdit.Equip forced = new StaffEdit.Equip(0, COINS, false, 1, true);
            assertEquals(forced, StaffEdits.edit(forced.json()), "the JSON's round trip");
            java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
            forced.write(new java.io.DataOutputStream(bytes));
            assertEquals(forced, StaffEdit.read(new java.io.DataInputStream(new java.io.ByteArrayInputStream(bytes.toByteArray()))), "the bus's");
            for (StaffEdit.Unequip off : List.of(new StaffEdit.Unequip(StaffEdit.Box.EQUIPMENT, 4, COINS, false, 50),
                    new StaffEdit.Unequip(StaffEdit.Box.INVENTORY, 2, COINS, false, 1))) {
                assertEquals(off, StaffEdits.edit(off.json()), "an unequip's JSON round trip");
                java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
                off.write(new java.io.DataOutputStream(out));
                assertEquals(off, StaffEdit.read(new java.io.DataInputStream(new java.io.ByteArrayInputStream(out.toByteArray()))), "and the bus's");
            }
            assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> StaffEdits.edit(
                    "{\"kind\": \"unequip\", \"from\": \"bank\", \"slot\": 0, \"item\": 10, \"expected\": 1}")).kind(), "nothing is worn in the bank");
            String withdrawn = missed(d.db(), heron.userId(), "Heron", StaffRules.ADMIN, "Wren", forced);
            String plain = missed(d.db(), heron.userId(), "Heron", StaffRules.ADMIN, "Wren", new StaffEdit.Equip(0, COINS, false, 1, false));
            update(d.db(), "INSERT INTO staff_rules (capability, min_group) VALUES ('force_equip', " + StaffRules.OWNER + ")");
            d.op().staffEdits().sweep(null);
            StaffEdits.Outcome f = d.op().staffEdits().outcome(heron, withdrawn);
            assertEquals("refused", f.status(), f.line());
            assertTrue(f.line().contains("may not force_equip"), f.line());
            StaffEdits.Outcome p = d.op().staffEdits().outcome(heron, plain);
            assertEquals("refused", p.status(), "the slot holds nothing, but force is no reason: " + p.line());
            assertTrue(p.line().contains("no longer holds"), p.line());
        }
    }

    /**
     * A stored write needs the character's row held by no session; made, it moves the session's epoch on and drops its
     * resume token, as a stored item's change outside a save does.
     */
    @Test
    void aStoredWriteNeedsAnUnheldRowAndMovesTheSessionOn(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Heron", "Wren")) {
            StaffActor admin = staff(d.db(), "Heron", StaffRules.ADMIN);
            update(d.db(), "INSERT INTO game_sessions (account_id, realm) SELECT ch.account_id, ch.realm FROM characters ch"
                    + " JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren' ON CONFLICT DO NOTHING");
            update(d.db(), "UPDATE characters SET holder = 99 WHERE account_id = (SELECT id FROM accounts WHERE username = 'Wren')");
            StaffEdits.Outcome o = d.op().staffEdits().submit(admin, UUID.randomUUID().toString(), "wren", "radium",
                    new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 4));
            assertEquals("refused", o.status(), o.line());
            assertEquals(List.of(0, 0), stored(d.db(), "Wren", COINS));

            update(d.db(), "UPDATE characters SET holder = 0 WHERE account_id = (SELECT id FROM accounts WHERE username = 'Wren')");
            String session = "SELECT s.epoch || ':' || (s.token_hash IS NULL) FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                    + " WHERE a.username = 'Wren'";
            update(d.db(), "UPDATE game_sessions SET token_hash = '\\x01'::bytea WHERE account_id = (SELECT id FROM accounts WHERE username = 'Wren')");
            long epoch = Long.parseLong(query(d.db(), session).getFirst().split(":")[0]);
            o = d.op().staffEdits().submit(admin, UUID.randomUUID().toString(), "wren", "radium", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 4));
            assertEquals("applied", o.status(), o.line());
            assertEquals(List.of(4, 0), stored(d.db(), "Wren", COINS));
            assertEquals((epoch + 1) + ":true", query(d.db(), session).getFirst(), "the epoch moved on, the token dropped");
        }
    }

    /**
     * What the website refuses before an edit is stored: a cache string past what the bus carries, a realm no world of the
     * deployment plays.
     */
    @Test
    void anEditNoLookCouldMakeIsNeverStored(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Heron", "Wren")) {
            StaffActor admin = staff(d.db(), "Heron", StaffRules.ADMIN);
            Accounts.Refused cache = assertThrows(Accounts.Refused.class, () -> StaffEdits.edit("{\"kind\": \"cache\", \"key\": \"k\","
                    + " \"type\": \"string\", \"value\": \"" + "\u20ac".repeat(30_000) + "\"}"));
            assertEquals(Accounts.Refusal.RULES, cache.kind());
            Accounts.Refused realm = assertThrows(Accounts.Refused.class, () -> d.op().staffEdits().submit(admin, UUID.randomUUID().toString(),
                    "wren", "atlantis", new StaffEdit.Fatigue(5)));
            assertEquals(Accounts.Refusal.NOT_FOUND, realm.kind());
            assertEquals(List.of("0"), query(d.db(), "SELECT count(*) FROM staff_edits"));
        }
    }

    /**
     * A user who made edits can be deleted: each edit keeps its issuer's name, its staff row stays, and one still open is
     * refused when next picked, its issuer gone.
     */
    @Test
    void aUserWhoMadeEditsCanBeDeleted(@TempDir Path dir) throws Exception {
        try (Dep d = boot(dir, "Heron", "Wren")) {
            staff(d.db(), "Heron", StaffRules.OWNER);
            Accounts accounts = d.op().accounts();
            Users.SignedIn in = accounts.users().signIn(new Users.Proved("discord", "123123123", "gone", "Gone", ""));
            update(d.db(), "UPDATE users SET rank = " + StaffRules.ADMIN + " WHERE id = " + in.user());
            StaffActor gone = TestActors.of(in.user(), "Gone", StaffRules.ADMIN);
            String made = UUID.randomUUID().toString();
            assertEquals("applied", d.op().staffEdits().submit(gone, made, "wren", "radium",
                    new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 3)).status());
            String open = missed(d.db(), in.user(), "Gone", StaffRules.ADMIN, "Wren", new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, COINS, false, 3));

            accounts.users().delete(in.user());
            assertEquals(List.of("Gone:true", "Gone:true"), query(d.db(), "SELECT issuer_name || ':' || (issuer_user IS NULL) FROM staff_edits"
                    + " ORDER BY created_at"));
            assertEquals(List.of("Gone"), query(d.db(), "SELECT issuer FROM staff_actions WHERE action = 'staff_edit' AND detail->>'request' = '" + made + "'"));
            d.op().staffEdits().sweep(null);
            assertEquals(List.of("refused"), query(d.db(), "SELECT status FROM staff_edits WHERE request_id = '" + open + "'"));
            assertEquals(List.of(3, 0), stored(d.db(), "Wren", COINS));
        }
    }
}
