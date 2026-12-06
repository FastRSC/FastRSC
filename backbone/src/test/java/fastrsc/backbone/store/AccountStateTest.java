package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The account's state (its rank, ban and its user's mutes) is the user row's, in every realm, written by an account change
 * and never by a character's save: a deliberate deviation (design §2, D-account-state).
 */
class AccountStateTest {

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private WorldNode two;
    private PgCharacterStore a;
    private PgCharacterStore b;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "account state test", Endpoint.Mode.STEPPED);
        one = deployment.register(1, "One", Fixtures.RADIUM, false);
        two = deployment.register(2, "Two", Fixtures.KIMCHI, false);
        a = new PgCharacterStore(one, Fixtures.defaults(), 2);
        b = new PgCharacterStore(two, Fixtures.defaults(), 2);
    }

    @AfterEach
    void down() {
        a.close();
        b.close();
        one.close();
        two.close();
        deployment.close();
    }

    private static CharacterRow withCacheAndGroup(CharacterRow r, Map<String, Object> cache, int group) {
        return new CharacterRow(r.id(), r.username(), r.password(), group, r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                cache, r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                r.presets(), r.expCaps(), r.accountVersion(), r.accountBanned());
    }

    /**
     * A holding world whose player's cache holds keys named as the user's mutes when another world's change of the account
     * reaches it saves them with it: the save leaves the user's mutes, its rank and its ban as the change wrote them,
     * writes no such key into the character's row, and the next load takes the mutes from the user.
     */
    @Test
    void a_holding_worlds_save_never_writes_over_an_account_change() {
        CharacterRow held = a.claim(a.create(Fixtures.registration("Alice", "pw")).join()).join().orElseThrow();
        CharacterRow played = Fixtures.played(held, 1);
        a.save(played).join();

        CharacterStore.AccountState changed = b.changeAccount(new CharacterStore.AccountChange("alice", 4, 5_000L,
                List.of(new CharacterStore.FlagChange(CharacterStore.Flag.MUTE_EXPIRES, -1L, CharacterStore.FlagMode.SET),
                        new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, -1L, CharacterStore.FlagMode.SET)),
                false, "Mod", "mute", null, null), null).join().made().orElseThrow();
        assertEquals(new CharacterStore.UserFlags(-1L, -1L, null, false), changed.flags());

        Map<String, Object> own = new TreeMap<>(played.cache());
        own.put("mute_expires", 12_345L);
        own.put("shadow_mute", true);
        a.saveAndRelease(withCacheAndGroup(Fixtures.played(held, 2), own, 10)).join();

        CharacterRow loaded = a.load("Alice").join().orElseThrow();
        assertEquals(4, loaded.groupId());
        assertEquals(new CharacterStore.UserFlags(-1L, -1L, null, false), loaded.userFlags());
        assertNull(loaded.cache().get("mute_expires"), "no cache key of a user's flag");
        assertNull(loaded.cache().get("shadow_mute"), "a key the account does not hold is not the save's to add");
        assertEquals(changed.version(), loaded.accountVersion());
        assertEquals(5_000L, Pg.one(url, "SELECT u.banned_until_ms FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Alice'"));
        assertEquals(0L, Pg.one(url, "SELECT count(*) FROM characters c, unnest(c.cache_key) k (id) JOIN cache_keys n ON n.id = k.id"
                + " WHERE n.name IN ('mute_expires', 'global_mute', 'shadow_mute', 'map_hidden')"), "no character row holds a user's flag");
        // Every other part of the save is written: the character's own keys and the rest of its row.
        assertEquals(Fixtures.played(held, 2).x(), loaded.x());
        assertEquals("x1", loaded.cache().get("death_location"));
        CharacterRow elsewhere = b.load("Alice").join().orElseThrow();
        assertEquals(4, elsewhere.groupId(), "another realm's load");
        assertEquals(-1L, elsewhere.userFlags().muteExpires());
        assertNull(elsewhere.userFlags().shadowMute());
    }

    /** The account's state is the same in a realm the change was not made in: rank, ban and mutes have no realm. */
    @Test
    void the_accounts_state_is_every_realms() {
        CharacterRow made = a.create(Fixtures.registration("Bob", "pw")).join();
        a.changeAccount(new CharacterStore.AccountChange("Bob", 2, -1L,
                List.of(new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, 600_000L, CharacterStore.FlagMode.SET)), false, "Admin", "ban",
                null, null), null).join();
        CharacterRow there = b.claim(b.load("Bob").join().orElseThrow()).join().orElseThrow();
        assertEquals(2, there.groupId());
        assertEquals(600_000L, there.userFlags().globalMute());
        CharacterRow here = a.load("Bob").join().orElseThrow();
        assertEquals(2, here.groupId());
        assertEquals(made.id(), here.id());
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Bob' AND u.banned_until_ms = -1"));
    }

    /**
     * The first time a skill reached the experience cap is stored with the character, by a save, and a save that holds
     * none keeps it: a deliberate deviation (design §2, D-cap-stamp-saved).
     */
    @Test
    void the_experience_caps_first_times_are_stored() {
        CharacterRow held = a.claim(a.create(Fixtures.registration("Carol", "pw")).join()).join().orElseThrow();
        long[] caps = new long[held.level().length];
        caps[3] = 1_700_000_000_123L;
        caps[17] = 42L;
        CharacterRow capped = withCaps(Fixtures.played(held, 1), caps);
        a.save(capped).join();
        assertEquals(java.util.Arrays.toString(caps), java.util.Arrays.toString(a.load("Carol").join().orElseThrow().expCaps()));
        a.saveAndRelease(withCaps(Fixtures.played(held, 2), null)).join();
        assertEquals(java.util.Arrays.toString(caps), java.util.Arrays.toString(a.load("Carol").join().orElseThrow().expCaps()),
                "a save without the stamps leaves them");
    }

    private static CharacterRow withCaps(CharacterRow r, long[] caps) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                r.presets(), caps, r.accountVersion(), r.accountBanned());
    }

    private CharacterStore.AccountChange rank(String name, int rank) {
        return new CharacterStore.AccountChange(name, rank, null, List.of(), false, null, "in play", null, null);
    }

    /**
     * An account change asked again after a commit of it landed whose answer was lost (an outage at the commit) writes
     * nothing again, so a later change from another world stands; an attempt that did not land is written.
     */
    @Test
    void a_change_asked_again_after_its_commit_landed_writes_nothing_again() {
        a.create(Fixtures.registration("Dana", "pw")).join();
        CharacterStore.AccountState first = deployment.db().tx(c -> AccountRows.change(c, rank("Dana", 3), 1, m -> {}, null))
                .made().orElseThrow();
        b.changeAccount(rank("Dana", 5), null).join();
        CharacterStore.AccountState again = deployment.db().tx(c -> AccountRows.change(c, rank("Dana", 3), 1, m -> {},
                first.version())).made().orElseThrow();
        assertEquals(5, again.rank(), "the later change stands");
        assertEquals(first.version() + 1, again.version(), "and nothing was written");
        assertEquals(5L, Pg.one(url, "SELECT u.rank FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Dana'"));
        assertEquals(2L, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE account_id = " + again.id()));
        // An attempt whose commit did not land: the version it would have written is not this world's.
        CharacterStore.AccountState written = deployment.db().tx(c -> AccountRows.change(c, rank("Dana", 2), 1, m -> {},
                again.version() + 1)).made().orElseThrow();
        assertEquals(2, written.rank());
        assertEquals(again.version() + 1, written.version());
    }

    /**
     * An account change waiting out an outage does not hold up the store's close: once the close comes, its next failed
     * attempt gives it up, logged, as a stop's final saves give up (docs/item-integrity.md §12, F8), and the close
     * returns. A change given up is not made.
     */
    @Test
    void a_close_gives_up_an_account_change_and_a_rename_waiting_out_an_outage() throws Exception {
        a.create(Fixtures.registration("Gwen", "pw")).join();
        CharacterRow hal = a.create(Fixtures.registration("Hal", "pw")).join();
        try (fastrsc.backbone.TcpProxy proxy = new fastrsc.backbone.TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), url.substring(url.lastIndexOf('/') + 1)), "far", Endpoint.Mode.STEPPED)) {
            WorldNode three = far.register(3, "Three", Fixtures.RADIUM, false);
            List<String> logged = new java.util.concurrent.CopyOnWriteArrayList<>();
            three.log(logged::add);
            PgCharacterStore store = new PgCharacterStore(three, Fixtures.defaults(), 1);
            proxy.partition();
            java.util.concurrent.CountDownLatch waits = new java.util.concurrent.CountDownLatch(1);
            java.util.concurrent.CompletableFuture<CharacterStore.ChangeOutcome> change = store.changeAccount(rank("Gwen", 4), waits::countDown);
            // Behind the change on the account lane, which keeps one account's changes in order.
            java.util.concurrent.CompletableFuture<CharacterStore.Renamed> rename = store.rename(new CharacterStore.Rename(hal.id(), "Hal",
                    "Halden", "Hal", fastrsc.server.login.Logins.usernameToHash("Hal"), 0, 0, "staff", ""),
                    CharacterStore.Renaming.offline(), null);
            assertTrue(waits.await(20, java.util.concurrent.TimeUnit.SECONDS), "the change waits out the outage");
            Thread closing = Thread.ofPlatform().start(store::close);
            closing.join(15_000);
            boolean closed = !closing.isAlive();
            proxy.heal();
            closing.join();
            assertTrue(closed, "the store closed within 15 s, its account change and rename waiting out an outage");
            for (java.util.concurrent.CompletableFuture<?> f : List.of(change, rename)) {
                assertTrue(fastrsc.backbone.Outage.outOfReach(org.junit.jupiter.api.Assertions.assertThrows(
                        java.util.concurrent.CompletionException.class, f::join)), "given up as out of reach");
            }
            assertTrue(logged.stream().anyMatch(l -> l.contains("ALERT") && l.contains("Gwen")), logged.toString());
            assertTrue(logged.stream().anyMatch(l -> l.contains("ALERT") && l.contains("Halden")), logged.toString());
            assertEquals(10L, Pg.one(url, "SELECT u.rank FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Gwen'"));
            assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Hal'"));
            three.close();
        }
    }

    /**
     * An IP's lift, made on what a world last knew of the account's mute, leaves a mute another world made since: each
     * key is set only where it still holds the value the lift was made on.
     */
    @Test
    void a_conditional_key_change_leaves_a_later_value() {
        a.create(Fixtures.registration("Erin", "pw")).join();
        a.changeAccount(new CharacterStore.AccountChange("Erin", null, null, List.of(
                new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, -1L, CharacterStore.FlagMode.SET)), false, "Mod", "mute", null, null), null).join();
        b.changeAccount(new CharacterStore.AccountChange("Erin", null, null, List.of(
                new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, 99_000L, CharacterStore.FlagMode.SET)), false, "Mod", "mute", null, null), null).join();
        CharacterStore.AccountState lifted = a.changeAccount(new CharacterStore.AccountChange("Erin", null, null, List.of(
                new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, 0L, CharacterStore.FlagMode.SET_IF, -1L)), false, null, "ip unmute", null, null), null)
                .join().made().orElseThrow();
        assertEquals(99_000L, lifted.flags().globalMute(), "the later mute stands");
        CharacterStore.AccountState again = a.changeAccount(new CharacterStore.AccountChange("Erin", null, null, List.of(
                new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, 0L, CharacterStore.FlagMode.SET_IF, 99_000L)), false, null, "ip unmute", null, null), null)
                .join().made().orElseThrow();
        assertEquals(0L, again.flags().globalMute(), "one made on the value stored is written");
    }

    /**
     * A ban that held the session while a claim waited for it is in the claimed row, though the claim's statement began
     * before it committed, so the login refuses it as it refuses the ban its read saw.
     */
    @Test
    void a_ban_committed_while_a_claim_waits_is_in_the_claimed_row() throws Exception {
        CharacterRow made = a.create(Fixtures.registration("Fern", "pw")).join();
        CharacterRow read = a.loadForLogin("Fern").join().orElseThrow().row();
        java.util.Properties props = new java.util.Properties();
        props.setProperty("user", "postgres");
        try (java.sql.Connection ban = new org.postgresql.Driver().connect(url, props)) {
            ban.setAutoCommit(false);
            try (java.sql.Statement s = ban.createStatement()) {
                // An account change's kick, in its lock order: the sessions made where missing and shared, then the user, then
                // the account.
                s.execute("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id ="
                        + " (SELECT id FROM accounts WHERE username = 'Fern') ON CONFLICT DO NOTHING");
                s.execute("SELECT 1 FROM game_sessions WHERE account_id = (SELECT id FROM accounts WHERE username = 'Fern') FOR SHARE");
                s.execute("UPDATE users SET banned_until_ms = -1 WHERE id = (SELECT user_id FROM accounts WHERE username = 'Fern')");
                s.execute("UPDATE accounts SET version = version + 1 WHERE username = 'Fern'");
            }
            java.util.concurrent.CompletableFuture<java.util.Optional<CharacterRow>> claim = a.claim(read);
            long deadline = System.nanoTime() + 10_000_000_000L;
            while (Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'") == 0) {
                assertTrue(System.nanoTime() < deadline, "the claim waits on the session");
                Thread.sleep(20);
            }
            ban.commit();
            CharacterRow claimed = claim.join().orElseThrow();
            assertEquals(-1L, claimed.accountBanned());
            assertEquals(made.id(), claimed.id());
        }
    }

    /**
     * A character's save whose save sequence moved, after a rename of its account on the account lane, reads the
     * character again by its id and is written, not taken for a session lost.
     */
    @Test
    void a_save_read_again_after_a_rename_is_written() {
        CharacterRow held = a.claim(a.create(Fixtures.registration("Gail", "pw")).join()).join().orElseThrow();
        a.save(Fixtures.played(held, 1)).join();
        long gail = fastrsc.server.login.Logins.usernameToHash("Gail");
        assertEquals(CharacterStore.Renamed.MADE, a.rename(new CharacterStore.Rename(held.id(), "Gail", "Gale", "Gail", gail, 1, 0,
                "staff", ""), CharacterStore.Renaming.atLogout(a.epochOf(gail)), null).join(), "this world's player logging out");
        // A commit of the character the store did not know the outcome of.
        Pg.exec(url, "UPDATE characters SET save_seq = save_seq + 1 WHERE id = " + held.id());
        a.saveAndRelease(Fixtures.played(held, 2)).join();
        assertEquals(Fixtures.played(held, 2).x(), Pg.one(url, "SELECT x FROM characters WHERE id = " + held.id()));
        assertEquals(0L, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL AND account_id = (SELECT account_id"
                + " FROM characters WHERE id = " + held.id() + ")"), "released");
    }

    /** An offline move of a character a login has read moves its save sequence on, so the claim reads the new tile. */
    @Test
    void a_claim_after_an_offline_move_reads_the_new_tile() {
        CharacterRow made = a.create(Fixtures.registration("Hal", "pw")).join();
        CharacterRow read = a.loadForLogin("Hal").join().orElseThrow().row();
        a.moveCharacter("Hal", made.id(), 300, 400).join();
        CharacterRow claimed = a.claim(read).join().orElseThrow();
        assertEquals(300, claimed.x());
        assertEquals(400, claimed.y());
    }

    /** A staff command's change of an account another world holds (docs/account-changes.md §4.9). */
    private static CharacterStore.AccountChange command(String name, Integer rank, boolean kick, Integer issuerGroup, boolean heldOnly,
            List<String> lines) {
        return new CharacterStore.AccountChange(name, rank, null, List.of(), kick, "Staff", "command", null,
                new CharacterStore.Command(issuerGroup, heldOnly, lines));
    }

    /**
     * A staff command's change tests upstream's rank rule on the account's stored rank and writes nothing when it refuses;
     * one made only where held is refused while no world holds the session; one made while a world holds it names that
     * world and the character it holds, and its notification carries the session and the target's lines for that world alone. A deliberate deviation (design §2, D-account-target-elsewhere).
     */
    @Test
    void a_commands_change_is_tested_on_the_stored_rank_and_reaches_the_world_holding_the_target() {
        a.create(Fixtures.registration("Hal", "pw")).join();
        a.changeAccount(rank("Hal", 2), null).join();
        long version = Pg.one(url, "SELECT version FROM accounts WHERE username = 'Hal'");
        CharacterStore.ChangeOutcome refused = b.changeAccount(command("Hal", 4, false, 3, false, List.of("told")), null).join();
        assertEquals(CharacterStore.Changed.REFUSED, refused.changed());
        assertEquals(2, refused.before().rank());
        assertEquals(version, Pg.one(url, "SELECT version FROM accounts WHERE username = 'Hal'"), "nothing written");
        assertEquals(2L, Pg.one(url, "SELECT u.rank FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Hal'"));

        CharacterStore.ChangeOutcome nobody = b.changeAccount(command("Hal", null, true, 1, true, List.of()), null).join();
        assertEquals(CharacterStore.Changed.NOT_HELD, nobody.changed());
        assertEquals(0, nobody.heldCharacter());
        assertEquals(version, Pg.one(url, "SELECT version FROM accounts WHERE username = 'Hal'"), "a kick of nobody writes nothing");

        CharacterRow held = a.claim(a.load("Hal").join().orElseThrow()).join().orElseThrow();
        long epoch = Pg.one(url, "SELECT epoch FROM game_sessions s JOIN accounts i ON i.id = s.account_id WHERE i.username = 'Hal'"
                + " AND s.world IS NOT NULL");
        CharacterStore.ChangeOutcome made = b.changeAccount(command("Hal", 4, false, 1, false, List.of("told")), null).join();
        assertEquals(CharacterStore.Changed.MADE, made.changed());
        assertEquals(1, made.heldBy());
        assertEquals(held.id(), made.heldCharacter(), "the character world 1 holds");
        assertEquals(2, made.before().rank());
        assertEquals(4, made.state().rank());
        byte[] body = deployment.db().idempotent(c -> {
            try (java.sql.Statement st = c.createStatement();
                    java.sql.ResultSet rs = st.executeQuery("SELECT body FROM bus_messages WHERE from_world = 2 ORDER BY id DESC LIMIT 1")) {
                rs.next();
                return rs.getBytes(1);
            }
        });
        fastrsc.server.social.StaffOrder.AccountChanged told = (fastrsc.server.social.StaffOrder.AccountChanged)
                fastrsc.backbone.social.Wire.staff(body).order();
        assertEquals(1, told.heldWorld());
        assertEquals(epoch, told.heldEpoch());
        assertFalse(told.kick());
        assertEquals(List.of("told"), told.lines());
        assertEquals(2, told.world());
        assertEquals(4, told.state().rank());
        assertEquals(held.id(), a.load("Hal").join().orElseThrow().id());
    }

    /**
     * A rename of an account another world holds is parked with that world, nothing renamed; once no other world holds
     * the session it is made at once. A deliberate deviation (design §2, D-account-target-elsewhere).
     */
    @Test
    void a_rename_of_an_account_another_world_holds_is_parked_there() {
        CharacterRow held = b.claim(b.create(Fixtures.registration("Ida", "pw")).join()).join().orElseThrow();
        CharacterStore.Rename r = new CharacterStore.Rename(held.id(), "Ida", "Idalia", "Ida", fastrsc.server.login.Logins.usernameToHash("Ida"),
                0, 0, "staff", "");
        assertEquals(CharacterStore.Renamed.PARKED, a.rename(r, CharacterStore.Renaming.park(List.of("told"), ""), null).join(), "parked with world 2");
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Ida'"));
        assertEquals(0L, Pg.one(url, "SELECT count(*) FROM account_former_names"));
        b.saveAndRelease(held).join();
        assertEquals(CharacterStore.Renamed.MADE, a.rename(r, CharacterStore.Renaming.park(List.of(), ""), null).join(), "made once no world holds it");
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Idalia'"));
    }

    private static long hash(String name) {
        return fastrsc.server.login.Logins.usernameToHash(name);
    }

    /** The last staff order world {@code from} posted. */
    private fastrsc.server.social.StaffOrder lastOrder(int from) {
        byte[] body = deployment.db().idempotent(c -> {
            try (java.sql.Statement st = c.createStatement();
                    java.sql.ResultSet rs = st.executeQuery("SELECT body FROM bus_messages WHERE from_world = " + from + " AND kind = "
                            + fastrsc.backbone.social.Wire.STAFF + " ORDER BY id DESC LIMIT 1")) {
                rs.next();
                return rs.getBytes(1);
            }
        });
        return fastrsc.backbone.social.Wire.staff(body).order();
    }

    /**
     * A rename never lands on a player in play: one of a session this world holds, by a claim not yet joined or a player
     * in play, is parked here at that epoch, as one of another world's session is parked there; upstream's rename of a
     * player not online makes nothing while any world holds it; the rename of this world's player logging out is made
     * under the epoch that player held and no other, so a relog's or a hop's session gets it parked where it is now. A
     * deliberate deviation (design §2, D-account-target-elsewhere).
     */
    @Test
    void a_rename_is_made_under_a_held_session_only_for_its_player_logging_out() {
        CharacterRow held = a.claim(a.create(Fixtures.registration("Jo", "pw")).join()).join().orElseThrow();
        long epoch = a.epochOf(hash("Jo"));
        CharacterStore.Rename r = new CharacterStore.Rename(held.id(), "Jo", "Joan", "Jo", hash("Jo"), 0, 0, "staff", "");
        String named = "SELECT count(*) FROM accounts WHERE username = 'Jo'";

        assertEquals(CharacterStore.Renamed.PARKED, a.rename(r, CharacterStore.Renaming.park(List.of("told"), ""), null).join());
        fastrsc.server.social.StaffOrder.RenameParked here = (fastrsc.server.social.StaffOrder.RenameParked) lastOrder(1);
        assertEquals(1, here.heldWorld());
        assertEquals(epoch, here.heldEpoch());
        assertEquals(List.of("told"), here.lines());
        assertEquals(CharacterStore.Renamed.HELD, a.rename(r, CharacterStore.Renaming.offline(), null).join());
        assertEquals(CharacterStore.Renamed.PARKED, a.rename(r, CharacterStore.Renaming.atLogout(epoch + 1), null).join(),
                "another epoch than its player's");
        assertEquals(1L, Pg.one(url, named), "not renamed under its player");

        a.saveAndRelease(held).join();
        b.claim(b.load("Jo").join().orElseThrow()).join().orElseThrow();
        assertEquals(CharacterStore.Renamed.PARKED, a.rename(r, CharacterStore.Renaming.atLogout(epoch), null).join(),
                "the player hopped before its logout's rename");
        fastrsc.server.social.StaffOrder.RenameParked there = (fastrsc.server.social.StaffOrder.RenameParked) lastOrder(1);
        assertEquals(2, there.heldWorld());
        assertEquals(b.epochOf(hash("Jo")), there.heldEpoch());
        assertEquals(1L, Pg.one(url, named), "not renamed under its player on world 2");
        assertEquals(CharacterStore.Renamed.MADE, b.rename(r, CharacterStore.Renaming.atLogout(b.epochOf(hash("Jo"))), null).join(),
                "world 2's player logging out");
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Joan'"));
    }

    /**
     * A rename is made only while the account has the old name and no other account the new one. Asked again, it finds
     * the account renamed and writes nothing, its version, former names and the old name's entries, now another
     * account's, left as they are; to a name another account took meanwhile, it writes nothing.
     */
    @Test
    void a_rename_is_made_once_and_never_onto_a_taken_name() {
        CharacterRow kai = a.create(Fixtures.registration("Kai", "pw")).join();
        CharacterStore.Rename r = new CharacterStore.Rename(kai.id(), "Kai", "Kain", "Kai", hash("Kai"), 0, 0, "staff", "");
        assertEquals(CharacterStore.Renamed.MADE, a.rename(r, CharacterStore.Renaming.offline(), null).join());
        long version = Pg.one(url, "SELECT version FROM accounts WHERE username = 'Kain'");
        a.create(Fixtures.registration("Kai", "pw")).join();
        a.create(Fixtures.registration("Lou", "pw")).join();
        Pg.exec(url, "INSERT INTO account_friends (account_id, hash, ord, name, former_name) SELECT id, " + hash("Kai") + ", 0, 'Kai', ''"
                + " FROM accounts WHERE username = 'Lou'");

        assertEquals(CharacterStore.Renamed.GONE, a.rename(r, CharacterStore.Renaming.offline(), null).join(), "asked again");
        assertEquals(version, Pg.one(url, "SELECT version FROM accounts WHERE username = 'Kain'"));
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM account_former_names"));
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM account_friends WHERE name = 'Kai'"), "the new Kai's lister untouched");

        CharacterRow mae = a.create(Fixtures.registration("Mae", "pw")).join();
        assertEquals(CharacterStore.Renamed.TAKEN, a.rename(new CharacterStore.Rename(mae.id(), "Mae", "kain", "Mae", hash("Mae"), 0, 0,
                "staff", ""), CharacterStore.Renaming.offline(), null).join());
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Mae'"));
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM account_former_names"));
    }

    /** A rename of a player whose world is down or stale is not parked there, where nothing would make it. */
    @Test
    void a_rename_held_by_a_stale_world_is_not_parked() {
        CharacterRow held = b.claim(b.create(Fixtures.registration("Ned", "pw")).join()).join().orElseThrow();
        Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 2");
        long messages = Pg.one(url, "SELECT count(*) FROM bus_messages");
        assertEquals(CharacterStore.Renamed.STALE, a.rename(new CharacterStore.Rename(held.id(), "Ned", "Nedda", "Ned", hash("Ned"), 0, 0,
                "staff", ""), CharacterStore.Renaming.park(List.of("told"), ""), null).join());
        assertEquals(messages, Pg.one(url, "SELECT count(*) FROM bus_messages"), "nothing parked");
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Ned'"));
    }

    /** {@code ::copypassword}'s write is an account change: the password and salt copied, with a version and a staff row. */
    @Test
    void a_copied_password_is_an_account_change() {
        a.create(Fixtures.registration("Jan", "pw1")).join();
        a.create(Fixtures.registration("Kim", "pw2")).join();
        long version = Pg.one(url, "SELECT version FROM accounts WHERE username = 'Kim'");
        a.copyPassword("jan", "kim").join();
        assertEquals(version, Pg.one(url, "SELECT version FROM accounts WHERE username = 'Kim'"), "named exactly, as the reference does");
        a.copyPassword("jan", "Kim").join();
        assertEquals(version + 1, Pg.one(url, "SELECT version FROM accounts WHERE username = 'Kim'"));
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts j JOIN users ju ON ju.id = j.user_id, accounts k JOIN users ku ON ku.id = k.user_id"
                + " WHERE j.username = 'Jan' AND k.username = 'Kim' AND ju.password = ku.password AND ju.id <> ku.id"));
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action = 'copy password'"));
    }

    /**
     * A copied password revokes the user's tokens, as every write of it does, and logs out what they logged in first, by a
     * logout request and the connection closed, never a kick. A deliberate deviation (design §2, D-self-service-logout).
     */
    @Test
    void a_copied_password_logs_out_what_the_users_tokens_logged_in() {
        a.create(Fixtures.registration("Jan", "pw1")).join();
        b.claim(b.create(Fixtures.registration("Kim", "pw2")).join()).join().orElseThrow();
        Pg.exec(url, "INSERT INTO session_tokens (token_hash, kind, user_id, created_ms, last_used_ms, expires_ms, idle_ms, label)"
                + " SELECT '\\x01'::bytea, 'launcher', user_id, 0, 0, 9000000000000, 86400000, 'box' FROM accounts WHERE username = 'Kim'");
        Pg.exec(url, "UPDATE game_sessions s SET token_hash = '\\x01'::bytea FROM accounts x WHERE x.id = s.account_id AND x.username = 'Kim'");
        a.copyPassword("jan", "Kim").join();
        assertEquals(0L, Pg.one(url, "SELECT count(*) FROM session_tokens"), "revoked");
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM staff_actions s JOIN accounts x ON x.id = s.account_id WHERE x.username = 'Kim'"
                + " AND s.action = 'logout'"), "and the character it logged in logged out");
    }
}
