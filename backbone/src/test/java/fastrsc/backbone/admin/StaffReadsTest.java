package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Partitions;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StaffRules.Capability;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.OptionalInt;
import java.util.Set;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The staff reads: every read refused below its capability for every group, one staff row a call whatever its outcome,
 * addresses and private messages absent on every read path below the groups the rules give them to, the log searched a
 * day at a time newest first with a cursor, a cancel and a timeout, and a report's evidence.
 */
class StaffReadsTest {

    private static final Accounts.MapPolicy EVERYONE = Accounts.MapPolicy.of(true);
    private static final long D = java.time.LocalDate.of(2026, 11, 18).toEpochDay();
    private static final long DAY = 86_400;
    /** Noon of day D, the report's time. */
    private static final long T = D * DAY + DAY / 2;
    private static final String PEER = "192.168.7.9";
    private static final List<Integer> GROUPS = List.of(0, 1, 2, 3, 5, 7, 8, 9, 10);

    @TempDir
    Path dir;
    private String url;
    private Deployment deployment;
    private Accounts accounts;
    private StaffReads reads;
    private WorldNode world;
    private long victim;
    private long other;
    private long report;

    @BeforeEach
    void up() throws Exception {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "staff reads test", Endpoint.Mode.STEPPED);
        accounts = AccountsTest.accounts(deployment, null, dir, () -> (T + 3600) * 1000);
        reads = new StaffReads(deployment, accounts, deployment.db(), Duration.ofSeconds(30), () -> (T + 3600) * 1000);
        world = deployment.register(3, "Three", Fixtures.RADIUM, false);
        accounts.create("Victim", "hunter22", "10.1.1.1");
        accounts.create("Other", "hunter22", "10.2.2.2");
        victim = character("Victim", Fixtures.RADIUM, "10.9.9.9");
        character("Victim", Fixtures.KIMCHI, "10.9.9.8");
        other = character("Other", Fixtures.RADIUM, "10.8.8.8");
        Pg.exec(url, "INSERT INTO game_sessions (account_id, realm, world, instance) SELECT a.id, w.realm, 3, w.instance FROM accounts a,"
                + " worlds w WHERE a.username = 'Victim' AND w.number = 3 ON CONFLICT (account_id, realm) DO UPDATE SET world = excluded.world,"
                + " instance = excluded.instance");
        for (long d = D - 2; d <= D; d++) {
            Partitions.upkeep(deployment.db(), d * DAY + 60, OptionalInt.empty(), line -> {});
        }
        // Day D: chat, a private message, a global chat line, a trade with IPs; the two days before, a line each.
        line(T - 100, "chat", victim, null, "hello", null);
        line(T - 90, "private", victim, other, "secret", null);
        line(T - 80, "private", victim, null, "to all", "{\"receiver\": \"Global$\"}");
        line(T - 70, "trade", victim, other, null, "{\"player1_items\": \"10:5,546:2,\", \"player2_items\": \"\", \"player1_ip\": \"10.9.9.9\","
                + " \"player2_ip\": \"10.8.8.8\"}");
        line(T - 60, "generic", victim, null, "Victim dropped bones", null);
        line(T + 10, "chat", other, null, "reply", null);
        line(T + 900, "chat", other, null, "too late for the evidence", null);
        line(T - 2 * DAY, "chat", victim, null, "two days ago", null);
        line(T - DAY, "chat", victim, null, "yesterday", null);
        line(T - 3 * DAY / 2, "trade", other, victim, null, "{\"player1_items\": \"\", \"player2_items\": \"995:1000,\", \"player1_ip\": \"10.8.8.8\","
                + " \"player2_ip\": \"10.9.9.9\"}");
        Pg.exec(url, "INSERT INTO abuse_reports (at_ws, world, reporter, reporter_name, reported, reported_name, reason, chatlog, reporter_x,"
                + " reporter_y, reported_x, reported_y) VALUES (" + T + ", 3, " + other + ", 'Other', " + victim + ", 'Victim', 4, '[12:00] Victim: hello',"
                + " 120, 648, 121, 648)");
        report = Pg.one(url, "SELECT id FROM abuse_reports");
        accounts.ban("Victim", 60, "operator");
        Pg.exec(url, "INSERT INTO staff_actions (world, account_id, issuer, action, detail) SELECT 3, id, 'Grp1', 'staff_log ipmute',"
                + " '{\"staff_ip\": \"10.7.7.7\", \"extra\": \"Grp1 muted IP 10.9.9.9 for 60 minutes\"}' FROM accounts WHERE username = 'Victim'");
    }

    private long userOf(String account) {
        return Pg.one(url, "SELECT user_id FROM accounts WHERE username = '" + account + "'");
    }

    private String handleOf(String account) {
        return Pg.text(url, "SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = '" + account + "'");
    }

    @AfterEach
    void down() {
        world.close();
        deployment.close();
    }

    /** Every read, by every group: refused below its capability under the default rules, one staff row a call either way. */
    @Test
    void every_read_by_every_group() {
        for (int g : GROUPS) {
            StaffActor a = actor(g);
            Map<String, Capability> needs = new LinkedHashMap<>();
            Map<String, Runnable> calls = new LinkedHashMap<>();
            needs.put("characters", Capability.SEARCH);
            calls.put("characters", () -> reads.characters(a, Fixtures.RADIUM, null, false, null, null, null, 10));
            needs.put("user logins", Capability.SEARCH);
            calls.put("user logins", () -> reads.userLogins(a, null, null, null, null, 10));
            needs.put("account", Capability.ACCOUNT);
            calls.put("account", () -> reads.account(a, "Victim"));
            needs.put("player", Capability.ACCOUNT);
            calls.put("player", () -> reads.player(a, "Victim", null));
            needs.put("player activity", Capability.HISTORY);
            calls.put("player activity", () -> reads.activity(a, handleOf("Victim"), null, null, null, 10));
            needs.put("player sessions", Capability.SESSIONS);
            calls.put("player sessions", () -> reads.userSessions(a, handleOf("Victim"), null, null, null, 10));
            needs.put("character", Capability.CHARACTER);
            calls.put("character", () -> reads.character(a, "Victim", Fixtures.RADIUM));
            needs.put("history", Capability.HISTORY);
            calls.put("history", () -> reads.history(a, "Victim", null, null, null, 10));
            needs.put("actions", Capability.AUDIT_OWN);
            calls.put("actions", () -> reads.actions(a, null, null, null, false, null, null, null, null, null, 10));
            needs.put("action kinds", Capability.AUDIT_OWN);
            calls.put("action kinds", () -> reads.actionKinds(a));
            needs.put("reports", Capability.REPORTS);
            calls.put("reports", () -> reads.reports(a, null, 10));
            needs.put("report", Capability.REPORTS);
            calls.put("report", () -> reads.report(a, report));
            needs.put("logs chat", Capability.LOGS_CHAT);
            calls.put("logs chat", () -> reads.logs(a, query(Set.of("chat")), sink(new ArrayList<>())));
            needs.put("logs trade", Capability.LOGS_PLAY);
            calls.put("logs trade", () -> reads.logs(a, query(Set.of("trade")), sink(new ArrayList<>())));
            needs.put("logs private", Capability.SEE_PRIVATE);
            calls.put("logs private", () -> reads.logs(a, query(Set.of("private")), sink(new ArrayList<>())));
            needs.put("sessions", Capability.SESSIONS);
            calls.put("sessions", () -> reads.sessions(a, "Victim", null, 10));
            needs.put("logins online", Capability.SESSIONS);
            calls.put("logins online", () -> reads.online(a, T * 1000, null, null, 10));
            needs.put("login refusals", Capability.SESSIONS);
            calls.put("login refusals", () -> reads.loginRefusals(a, null, null, null, null, null, 10));
            needs.put("logins by address", Capability.SEE_PRIVATE);
            calls.put("logins by address", () -> reads.logins(a, new LoginHistoryReads.Filter(null, null, LoginHistoryReads.Range.of("10.9.9.0/24"),
                    null, null, null, null), null, 10));
            needs.put("login addresses", Capability.SEE_PRIVATE);
            calls.put("login addresses", () -> reads.addressesOf(a, "Victim", null, null, 10));
            needs.put("login accounts", Capability.SEE_PRIVATE);
            calls.put("login accounts", () -> reads.accountsOn(a, LoginHistoryReads.Range.of("10.9.9.9"), null, null, 10));
            for (Map.Entry<String, Runnable> e : calls.entrySet()) {
                boolean may = StaffRules.DEFAULT.allows(g, needs.get(e.getKey()));
                long before = readRows();
                Accounts.Refused refused = null;
                try {
                    e.getValue().run();
                } catch (Accounts.Refused r) {
                    refused = r;
                }
                assertEquals(may, refused == null, e.getKey() + " by group " + g + ": " + refused);
                if (refused != null) {
                    assertEquals(Accounts.Refusal.FORBIDDEN, refused.kind(), e.getKey() + " by group " + g);
                }
                assertEquals(before + 1, readRows(), e.getKey() + " by group " + g + " leaves one staff row");
            }
        }
    }

    /** The login history through the staff reads: addresses and devices for those who see addresses alone, each read recorded. */
    @Test
    void the_login_history_by_group() {
        Pg.exec(url, "INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, username, ip, net, port,"
                + " websocket, client_family, client_version, android, client_uid, reconnect, response, login_x) SELECT " + T * 1000 + ", 7, 1, 3, 1,"
                + " a.id, " + victim + ", 'Victim', '10.9.9.9', '10.9.9.9', 50001, false, 'custom', 10010, false, 99, false, 64, 120"
                + " FROM accounts a WHERE a.username = 'Victim'");
        StaffActor mod = actor(3);
        Map<String, Object> seen = reads.sessions(mod, "Victim", null, 10).items().getFirst();
        for (String field : LoginHistoryReads.ADMIN_FIELDS) {
            assertFalse(seen.containsKey(field), field + ": " + seen);
        }
        assertFalse(seen.toString().contains("10.9.9.9"), seen.toString());
        Map<String, Object> row = lastRead();
        assertEquals(mod.userId(), ((Number) row.get("issuer_user_id")).longValue());
        assertEquals(null, row.get("issuer_id"));
        assertEquals(accountId("Victim"), row.get("account_id"));
        @SuppressWarnings("unchecked")
        Map<String, Object> detail = (Map<String, Object>) row.get("detail");
        assertEquals("logins", detail.get("op"));
        assertEquals(1L, detail.get("rows"));
        Map<String, Object> asAdmin = reads.sessions(actor(1), "Victim", null, 10).items().getFirst();
        assertEquals("10.9.9.9", asAdmin.get("ip"));
        assertEquals(List.of("Victim"), reads.accountsOn(actor(1), LoginHistoryReads.Range.of("10.9.9.0/24"), null, null, 10).stream()
                .map(m -> m.get("account")).toList());
        StaffRuleRows.set(deployment.db(), Capability.SEE_PRIVATE, StaffRules.SUPER_MOD);
        assertEquals("10.9.9.9", reads.sessions(actor(2), "Victim", null, 10).items().getFirst().get("ip"), "the rules move it too");
    }

    /** A logs search by a group with no log capability at all is refused before it reads, and recorded. */
    @Test
    void a_group_without_any_log_capability_is_refused() {
        StaffActor dev = actor(5);
        assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class,
                () -> reads.logs(dev, query(Set.of()), sink(new ArrayList<>()))).kind());
        assertEquals("{\"op\": \"logs\", \"refused\": \"forbidden\"}", text("SELECT jsonb_build_object('op', detail -> 'op', 'refused',"
                + " detail -> 'refused')::text FROM staff_actions WHERE action = 'staff_read' ORDER BY id DESC LIMIT 1"));
    }

    /** A read's staff row: the issuer from the session, the account looked at, the read and its counts, the session and address. */
    @Test
    void a_read_leaves_its_staff_row() {
        StaffActor mod = actor(3);
        StaffReads.AccountView v = reads.account(mod, "victim");
        assertEquals("Victim", v.name());
        Map<String, Object> row = lastRead();
        assertEquals(mod.userId(), ((Number) row.get("issuer_user_id")).longValue());
        assertEquals(null, row.get("issuer_id"));
        assertEquals("Grp3", row.get("issuer"));
        assertEquals(accountId("Victim"), row.get("account_id"));
        assertEquals(0L, row.get("world"));
        @SuppressWarnings("unchecked")
        Map<String, Object> detail = (Map<String, Object>) row.get("detail");
        assertEquals("account", detail.get("op"));
        assertEquals(Map.of("name", "victim"), detail.get("args"));
        assertEquals(1L, detail.get("rows"));
        assertEquals(mod.session(), detail.get("session"));
        assertEquals(PEER, detail.get("peer"));

        assertEquals(Accounts.Refusal.NOT_FOUND, assertThrows(Accounts.Refused.class, () -> reads.account(mod, "Nobody")).kind());
        @SuppressWarnings("unchecked")
        Map<String, Object> missed = (Map<String, Object>) lastRead().get("detail");
        assertEquals("not_found", missed.get("error"));

        List<StaffReads.LogLine> lines = new ArrayList<>();
        StaffReads.LogResult r = reads.logs(mod, new LogQuery(T - 3 * DAY, T + DAY, "Victim", null, null, Set.of(), Set.of(), null, null, null, 100),
                sink(lines));
        row = lastRead();
        @SuppressWarnings("unchecked")
        Map<String, Object> logs = (Map<String, Object>) row.get("detail");
        assertEquals("logs", logs.get("op"));
        assertEquals((long) r.lines(), logs.get("rows"), "completed with its counts at its end");
        assertEquals((long) r.days(), logs.get("days"));
        assertEquals(false, logs.get("cancelled"));
        assertEquals(accountId("Victim"), row.get("account_id"));
        assertEquals(lines.size(), r.lines());
    }

    /**
     * A rank set on the website: by the rank capability alone, as {@code ::setgroup} sets one, below the staff member's
     * own and for a user below it (Event.java:1037-1042), never their own; written with its staff row by the staff
     * member's user.
     */
    @Test
    void a_rank_set_from_the_website() {
        StaffActor admin = SteppedUp.of(actor(1));
        StaffActor owner = SteppedUp.of(actor(0));
        StaffActor superMod = SteppedUp.of(actor(2));
        long user = userOf("Victim");
        Users users = accounts.users();
        StaffActor a = actor(1);
        StaffActor stale = new StaffActor(a.userId(), a.name(), a.group(), a.session(), a.peer(), a.provider(),
                a.signedInMs() - Users.STEP_UP_MS - 1);
        assertEquals(Accounts.Refusal.STEP_UP, assertThrows(Accounts.Refused.class, () -> users.setRank(stale, user, 3)).kind(),
                "a sign-in no longer fresh");
        assertEquals(new Users.RankChange(user, "Victim", 10, 3), users.setRank(admin, user, 3));
        assertEquals(3, Pg.one(url, "SELECT rank FROM users WHERE id = " + user));
        assertEquals(admin.userId(), Pg.one(url, "SELECT issuer_user_id FROM staff_actions WHERE action = 'setgroup' AND user_id = " + user));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action = 'setgroup' AND detail ->> 'from' = '10'"));
        assertEquals(List.of("setgroup"), reads.actions(owner, "Grp1", null, List.of("setgroup"), false, null, null, null, null, null, 10).rows().stream()
                .map(StaffReads.StaffRow::action).toList(), "the audit finds it by its issuer");

        for (Runnable refused : List.<Runnable>of(
                () -> users.setRank(admin, user, 1),
                () -> users.setRank(admin, user, 0),
                () -> users.setRank(admin, owner.userId(), 10),
                () -> users.setRank(admin, admin.userId(), 10),
                () -> users.setRank(superMod, user, 8),
                () -> users.setRank(actor(3), user, 8))) {
            assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class, refused::run).kind());
        }
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> users.setRank(admin, user, 4)).kind());
        assertEquals(3, Pg.one(url, "SELECT rank FROM users WHERE id = " + user), "no refusal changed it");
        assertEquals(new Users.RankChange(superMod.userId(), "Grp2", 2, 1), users.setRank(owner, superMod.userId(), 1));
    }

    /**
     * A player by an account's name or the user's handle: the user's rank and ban, its accounts and their characters, the
     * accounts' former names; its activity the staff rows about the user or any of its accounts but lookups; its
     * sessions every account's; each read's row naming the user looked at.
     */
    @Test
    void a_player_its_activity_and_its_sessions() {
        StaffActor mod = actor(3);
        long user = userOf("Victim");
        String handle = handleOf("Victim");
        Pg.exec(url, "INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason)"
                + " SELECT id, 0, 'Vic', 1, 1000, 'Grp1', '' FROM accounts WHERE username = 'Victim'");
        StaffReads.Player p = reads.player(mod, "victim", null);
        assertEquals(handle, p.handle());
        assertTrue(p.bannedUntil() > 0, "the ban is the user's: " + p);
        assertEquals(List.of("Victim"), p.accounts().stream().map(StaffReads.PlayerAccount::name).toList());
        StaffReads.PlayerAccount account = p.accounts().getFirst();
        assertEquals(List.of(new StaffReads.Former("Vic", 1_000_000, "Grp1", "")), account.formerNames());
        assertEquals(List.of(Fixtures.KIMCHI, Fixtures.RADIUM), account.characters().stream().map(StaffReads.PlayerCharacter::realm).toList());
        assertEquals(p, reads.player(mod, null, handle), "by the user's handle alike");
        Map<String, Object> row = lastRead();
        assertEquals(user, row.get("user_id"));
        assertEquals(Accounts.Refusal.NOT_FOUND, assertThrows(Accounts.Refused.class, () -> reads.player(mod, null, "zzzzzzzz")).kind());
        assertEquals("not_found", ((Map<?, ?>) lastRead().get("detail")).get("error"), "an unknown handle is a staff row too");

        reads.history(mod, "Victim", null, null, null, 10);
        List<String> actions = reads.activity(mod, handle, null, null, null, 50).rows().stream().map(StaffReads.StaffRow::action).toList();
        assertTrue(actions.contains("staff_log ipmute") && actions.contains("ban"), actions.toString());
        assertFalse(actions.contains(StaffReads.ACTION), "no lookups: " + actions);
        assertEquals(user, lastRead().get("user_id"));

        Pg.exec(url, "INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, username, ip, net, port,"
                + " websocket, client_family, client_version, android, client_uid, reconnect, response, login_x, user_id) SELECT " + T * 1000
                + ", 7, 1, 3, 1, a.id, " + victim + ", 'Victim', '10.9.9.9', '10.9.9.9', 50001, false, 'custom', 10010, false, 99, false, 64,"
                + " 120, a.user_id FROM accounts a WHERE a.username = 'Victim'");
        List<Map<String, Object>> sessions = reads.userSessions(mod, handle, null, null, null, 10).items();
        assertEquals(1, sessions.size());
        assertFalse(sessions.getFirst().containsKey("ip"), "a Moderator's: " + sessions);
        assertEquals("10.9.9.9", reads.userSessions(actor(1), handle, null, null, null, 10).items().getFirst().get("ip"));
    }

    /** Addresses and private messages are absent on every read path below Admin, present for Admins and Owners. */
    @Test
    void addresses_and_private_messages_by_group() {
        for (int g : List.of(0, 1, 2, 3, 8)) {
            StaffActor a = actor(g);
            boolean admin = g <= 1;
            check(a, admin, admin, "group " + g);
        }
    }

    /** The deployment's rules move the one threshold of addresses and private messages for every read at once. */
    @Test
    void the_rules_move_the_threshold() {
        StaffRuleRows.set(deployment.db(), Capability.SEE_PRIVATE, StaffRules.SUPER_MOD);
        check(actor(2), true, true, "a Super Moderator, both given to Super Moderators");
        check(actor(3), false, false, "a Moderator");
        StaffRuleRows.set(deployment.db(), Capability.SEE_PRIVATE, StaffRules.OWNER);
        check(actor(1), false, false, "an Admin, both kept for Owners");
        check(actor(0), true, true, "the Owner");
    }

    private void check(StaffActor a, boolean ips, boolean pms, String who) {
        StaffRules rules = reads.rules();
        StaffReads.AccountView v = reads.account(a, "Victim");
        assertEquals(ips ? "10.1.1.1" : null, v.creationIp(), who);
        for (StaffReads.CharacterView c : v.characters()) {
            assertEquals(ips, c.lastIp() != null, who + " " + c.realm());
        }
        assertEquals(List.of(new StaffReads.Online(3, "Three")), v.online());
        if (rules.allows(a.group(), Capability.CHARACTER)) {
            assertEquals(ips ? "10.9.9.9" : null, reads.character(a, "Victim", Fixtures.RADIUM).lastIp(), who);
        }
        List<String> byIp = reads.characters(a, Fixtures.KIMCHI, "10.9.9.9", false, null, null, null, 10).rows().stream().map(h -> h.account() + " " + h.lastIp())
                .toList();
        assertEquals(ips ? List.of("Victim 10.9.9.8") : List.of(), byIp, who + ": the account whose Radium character was last on it");
        assertEquals(byIp, reads.characters(a, Fixtures.KIMCHI, "/10.9.9.9:43594", false, null, null, null, 10).rows().stream()
                .map(h -> h.account() + " " + h.lastIp()).toList(), who + ": any form of the address finds it");
        assertEquals(ips ? List.of("Victim") : List.of(), reads.characters(a, Fixtures.RADIUM, "10.1.1.1", false, null, null, null, 10).rows().stream()
                .map(StaffReads.ListedCharacter::account).toList(), who + ": the account made from it");
        assertEquals(ips ? "10.9.9.9" : null, reads.characters(a, Fixtures.RADIUM, "Vic", false, null, null, null, 10).rows().getFirst().lastIp(), who);
        StaffReads.Player player = reads.player(a, "Victim", null);
        StaffReads.PlayerAccount mine = player.accounts().getFirst();
        assertEquals(ips ? "10.1.1.1" : null, mine.creationIp(), who);
        for (StaffReads.PlayerCharacter c : mine.characters()) {
            assertEquals(ips, c.lastIp() != null, who + " " + c.realm());
            assertEquals(rules.allows(a.group(), Capability.CHARACTER), c.x() != null, who + ": the tile is the stored character's");
        }
        String activity = reads.activity(a, handleOf("Victim"), null, null, null, 50).rows().toString();
        assertEquals(ips, activity.contains("10.9.9.9"), who + ": the address in a staff row's text: " + activity);

        String history = reads.history(a, "Victim", null, null, null, 50).rows().toString();
        assertEquals(ips, history.contains("10.7.7.7"), who + ": " + history);
        assertEquals(ips, history.contains("10.9.9.9"), who + ": the address in a staff row's text: " + history);
        if (!ips) {
            assertTrue(history.contains("muted IP [ip] for 60 minutes"), history);
        }
        String own = reads.actions(a, null, null, null, true, null, null, null, null, null, 50).rows().toString();
        assertFalse(own.isEmpty());
        assertEquals(ips, own.contains(PEER), who + ": the staff member's own rows' addresses: " + own);

        List<StaffReads.LogLine> lines = new ArrayList<>();
        reads.logs(a, query(Set.of()), sink(lines));
        List<String> kinds = lines.stream().map(StaffReads.LogLine::kind).toList();
        assertEquals(pms, kinds.contains("private"), who + " " + kinds);
        assertEquals(pms, lines.stream().anyMatch(l -> "secret".equals(l.message())), who);
        assertTrue(kinds.contains("global"), who + " sees global chat");
        assertTrue(kinds.contains("chat"), who);
        if (rules.allows(a.group(), Capability.LOGS_PLAY)) {
            StaffReads.LogLine trade = lines.stream().filter(l -> l.kind().equals("trade")).findFirst().orElseThrow();
            assertEquals(ips, trade.detail().containsKey("player1_ip"), who + " " + trade.detail());
            assertEquals(ips, trade.detail().containsKey("player2_ip"), who + " " + trade.detail());
            assertEquals(List.of(new StaffReads.TradeItem(10, 5, null), new StaffReads.TradeItem(546, 2, null)), trade.actorItems());
            assertEquals(List.of(), trade.targetItems());
            assertFalse(trade.detail().containsKey("player1_items"));
        }
        StaffReads.ReportView r = reads.report(a, report);
        assertEquals(pms, r.lines().stream().anyMatch(l -> "secret".equals(l.message())), who + " in a report's evidence");
        for (StaffReads.LogLine t : r.trades()) {
            assertEquals(ips, t.detail().containsKey("player1_ip"), who + " in a report's trades");
        }
        assertEquals(ips, r.sanctions().toString().contains("10.7.7.7"), who + " in a report's sanctions");
    }

    /** The log by day, newest first: a day line before each day's lines, a cursor that continues, a cancel, a timeout. */
    @Test
    void the_log_streams_newest_first_a_day_at_a_time() {
        StaffActor admin = actor(1);
        List<Long> days = new ArrayList<>();
        List<StaffReads.LogLine> all = new ArrayList<>();
        StaffReads.LogSink sink = new StaffReads.LogSink() {
            @Override
            public void day(long dayWs) {
                days.add(dayWs);
            }

            @Override
            public boolean line(StaffReads.LogLine line) {
                all.add(line);
                return true;
            }
        };
        LogQuery q = new LogQuery((D - 2) * DAY, (D + 1) * DAY, "Victim", null, null, Set.of(), Set.of(), null, null, null, 100);
        StaffReads.LogResult r = reads.logs(admin, q, sink);
        assertEquals(List.of(D * DAY, (D - 1) * DAY, (D - 2) * DAY), days);
        assertNull(r.cursor(), "it reached its start");
        List<Long> at = all.stream().map(StaffReads.LogLine::atWs).toList();
        assertEquals(List.of(T - 60, T - 70, T - 80, T - 90, T - 100, T - DAY, T - 2 * DAY), at);
        assertEquals("Victim", all.getFirst().actorName());
        assertEquals("Other", all.get(3).targetName());

        List<StaffReads.LogLine> page = new ArrayList<>();
        StaffReads.LogResult first = reads.logs(admin, withLimit(q, 3, null), sink(page));
        assertEquals(3, first.lines());
        assertNotNull(first.cursor());
        StaffReads.LogResult rest = reads.logs(admin, withLimit(q, 100, first.cursor()), sink(page));
        assertNull(rest.cursor());
        assertEquals(at, page.stream().map(StaffReads.LogLine::atWs).toList(), "the cursor continues with no line twice or missed");

        List<StaffReads.LogLine> two = new ArrayList<>();
        StaffReads.LogResult cancelled = reads.logs(admin, q, line -> two.add(line) && two.size() < 2);
        assertTrue(cancelled.cancelled());
        assertEquals(2, two.size());
        assertEquals(two.getLast().cursor(), cancelled.cursor());

        assertEquals(List.of("hello"), messages(admin, new LogQuery(q.fromWs(), q.toWs(), null, null, null, Set.of(), Set.of(),
                null, "HELL", null, 100)));
        assertEquals(List.of(T - 70, T - 90), atOf(admin, new LogQuery(q.fromWs(), q.toWs(), null, "Other", null, Set.of(), Set.of(),
                null, null, null, 100)), "by target");
        assertEquals(List.of(T + 900, T + 10, T - 70, T - 90, T - 3 * DAY / 2), atOf(admin, new LogQuery(q.fromWs(), q.toWs(), null, null,
                "Other", Set.of(), Set.of(), null, null, null, 100)), "by either party");
        assertEquals(List.of(), atOf(admin, new LogQuery(q.fromWs(), q.toWs(), "Victim", null, null, Set.of(), Set.of(),
                Fixtures.KIMCHI, null, null, 100)), "the realm's characters and worlds alone");

        Pg.exec(url, "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) SELECT " + (T - 5000) + ", " + (T - 4000)
                + ", 3, 'chat', array_agg(" + (T - 5000) + " + g % 1000), array_agg(g::bigint), array_agg(md5(g::text)) FROM generate_series(1, 400000) g");
        StaffReads slow = new StaffReads(deployment, accounts, deployment.db(), Duration.ofMillis(1), () -> T * 1000);
        StaffReads.LogResult timedOut = slow.logs(admin, new LogQuery(q.fromWs(), q.toWs(), null, null, null, Set.of(), Set.of(), null,
                "no such text", null, 100), sink(new ArrayList<>()));
        assertTrue(timedOut.timedOut(), String.valueOf(timedOut));
        @SuppressWarnings("unchecked")
        Map<String, Object> detail = (Map<String, Object>) lastRead().get("detail");
        assertEquals(true, detail.get("timed_out"));
    }

    /** A report with both characters' lines either side of it, their trades with each other, and the reported's staff rows. */
    @Test
    void a_report_has_its_evidence() {
        StaffActor admin = actor(1);
        StaffReads.ReportView r = reads.report(admin, report);
        assertEquals("Victim", r.report().reportedAccount());
        assertEquals("Other", r.report().reporterAccount());
        assertEquals("[12:00] Victim: hello", r.report().chatlog());
        assertEquals(List.of(T + 10, T - 60, T - 70, T - 80, T - 90, T - 100), r.lines().stream().map(StaffReads.LogLine::atWs).toList());
        assertEquals(List.of(T - 70, T - 3 * DAY / 2), r.trades().stream().map(StaffReads.LogLine::atWs).toList());
        assertTrue(r.sanctions().stream().anyMatch(s -> s.action().equals("ban")), String.valueOf(r.sanctions()));
        assertTrue(r.sanctions().stream().noneMatch(s -> s.action().equals(StaffReads.ACTION)));

        StaffActor pmod = actor(8);
        StaffReads.ReportView seen = reads.report(pmod, report);
        assertEquals(Set.of("chat", "global"), Set.copyOf(seen.lines().stream().map(StaffReads.LogLine::kind).toList()),
                "a Player Moderator's evidence is the public lines");
        assertEquals(List.of(), seen.trades());
        assertEquals(1, reads.reports(pmod, null, 10).rows().size());
    }

    /** Below Admin a staff member's audit is their own rows; naming another issuer is refused. An Admin's is everyone's. */
    @Test
    void the_audit_is_ones_own_below_admin() {
        StaffActor mod = actor(3);
        StaffActor admin = actor(1);
        reads.reports(mod, null, 1);
        reads.reports(admin, null, 1);
        List<StaffReads.StaffRow> own = reads.actions(mod, null, null, null, true, null, null, null, null, null, 100).rows();
        assertFalse(own.isEmpty());
        assertTrue(own.stream().allMatch(s -> s.issuerUserId() != null && s.issuerUserId() == mod.userId()), String.valueOf(own));
        assertTrue(own.stream().anyMatch(s -> s.action().equals("map_session")), "a map session's rows are its staff member's");
        assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class,
                () -> reads.actions(mod, "Grp1", null, null, true, null, null, null, null, null, 10)).kind());
        List<StaffReads.StaffRow> everyone = reads.actions(admin, null, null, List.of(StaffReads.ACTION), false, null, null, null, null, null, 100).rows();
        assertTrue(everyone.stream().anyMatch(s -> s.issuerUserId() == mod.userId()));
        assertTrue(everyone.stream().anyMatch(s -> s.issuerUserId() == admin.userId()));

        StaffReads.Page<StaffReads.StaffRow> first = reads.actions(admin, "Grp3", null, null, true, null, null, null, null, null, 2);
        StaffReads.Page<StaffReads.StaffRow> second = reads.actions(admin, "Grp3", null, null, true, null, null, null, null, first.next(), 100);
        List<Long> ids = new ArrayList<>(first.rows().stream().map(StaffReads.StaffRow::id).toList());
        ids.addAll(second.rows().stream().map(StaffReads.StaffRow::id).toList());
        List<Long> all = reads.actions(admin, "Grp3", null, null, true, null, null, null, null, null, 100).rows().stream().map(StaffReads.StaffRow::id).toList();
        assertEquals(all.subList(0, ids.size()), ids, "the cursor pages newest first");
    }

    /**
     * The audit by several actions: a row of any of them, newest first, paged by the cursor alike; more than the most
     * refused. The actions it holds, each once in order, everyone's for an Admin and a Moderator's own rows' below.
     */
    @Test
    void the_audit_by_several_actions_and_the_actions_it_holds() {
        StaffActor mod = actor(3);
        StaffActor admin = actor(1);
        reads.reports(mod, null, 1);
        reads.reports(admin, null, 1);
        Pg.exec(url, "INSERT INTO staff_actions (world, issuer, issuer_user_id, action, detail) SELECT 1, 'Grp1', " + admin.userId()
                + ", a, '{}'::jsonb FROM unnest(ARRAY['kick', 'mute', 'staff_log 3', 'kick', 'mute', 'kick']) a");
        List<String> picked = List.of("kick", "staff_log 3");
        List<Long> want = new ArrayList<>();
        List<Long> kicks = new ArrayList<>();
        deployment.db().snapshot(c -> {
            try (var s = c.createStatement(); var rs = s.executeQuery("SELECT id, action FROM staff_actions WHERE action IN ('kick', 'staff_log 3')"
                    + " ORDER BY at DESC, id DESC")) {
                while (rs.next()) {
                    want.add(rs.getLong(1));
                    if (rs.getString(2).equals("kick")) {
                        kicks.add(rs.getLong(1));
                    }
                }
            }
            return null;
        });
        assertEquals(4, want.size());
        List<Long> got = new ArrayList<>();
        String cursor = null;
        do {
            StaffReads.Page<StaffReads.StaffRow> page = reads.actions(admin, null, null, picked, false, null, null, null, null, cursor, 3);
            page.rows().forEach(r -> {
                assertTrue(picked.contains(r.action()), r.action());
                got.add(r.id());
            });
            cursor = page.next();
        } while (cursor != null);
        assertEquals(want, got, "the rows of either action, newest first, a page at a time");
        assertEquals(kicks, reads.actions(admin, null, null, List.of("kick"), false, null, null, null, null, null, 10).rows().stream()
                .map(StaffReads.StaffRow::id).toList(), "one action alone");
        assertEquals(List.of(), reads.actions(mod, null, null, picked, false, null, null, null, null, null, 10).rows(), "a Moderator's own alone");
        List<String> many = java.util.stream.IntStream.rangeClosed(0, StaffReads.MAX_ACTIONS).mapToObj(i -> "a" + i).toList();
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class,
                () -> reads.actions(admin, null, null, many, false, null, null, null, null, null, 10)).kind());

        List<String> held = new ArrayList<>();
        deployment.db().snapshot(c -> {
            try (var s = c.createStatement(); var rs = s.executeQuery("SELECT DISTINCT action FROM staff_actions ORDER BY action")) {
                while (rs.next()) {
                    held.add(rs.getString(1));
                }
            }
            return null;
        });
        assertTrue(held.containsAll(List.of("kick", "mute", "staff_log 3", StaffReads.ACTION)), String.valueOf(held));
        assertEquals(held, reads.actionKinds(admin), "every action the audit holds, each once, in order");
        List<String> own = reads.actionKinds(mod);
        assertTrue(own.contains(StaffReads.ACTION), String.valueOf(own));
        assertFalse(own.contains("kick"), "a Moderator's own rows' actions alone: " + own);
    }

    /**
     * Only a live session's token makes an actor: not a token no session has, nor the session's id, which staff rows name
     * and staff can read; a banned account's session stays, and its actor is a player's, with no staff capability.
     */
    @Test
    void only_a_live_sessions_token_is_an_actor() {
        StaffActor mod = actor(3);
        assertEquals(Accounts.Refusal.DENIED, assertThrows(Accounts.Refused.class, () -> accounts.staffActor("nope", PEER, EVERYONE)).kind());
        assertEquals(Accounts.Refusal.DENIED, assertThrows(Accounts.Refused.class,
                () -> accounts.staffActor(mod.session(), PEER, EVERYONE)).kind());
        assertEquals(mod.userId(), accounts.staffActor(tokens.get(mod.session()), PEER, EVERYONE).userId());
        accounts.ban("Grp3", 60, "operator");
        assertEquals(StaffRules.USER, accounts.staffActor(tokens.get(mod.session()), PEER, EVERYONE).group(),
                "banned: a player's actor");
    }

    /**
     * Under the staff-only policy every group the staff rules give a capability logs in as staff and makes an actor: a
     * Moderator, and a Player Moderator too; a player does not log in.
     */
    @Test
    void the_staff_only_map_policy_admits_every_staff_group() {
        Accounts.MapPolicy staff = Accounts.MapPolicy.of(false);
        actor(3);
        actor(8);
        actor(10);
        for (String name : List.of("Grp3", "Grp8")) {
            Accounts.MapSession s = SignIns.of(accounts, name, PEER, "test", staff);
            assertTrue(s.staff(), name);
            assertEquals(1, reads.reports(accounts.staffActor(s.token(), PEER, staff), null, 10).rows().size(), name);
        }
        assertEquals(Accounts.Refusal.DENIED, assertThrows(Accounts.Refused.class,
                () -> SignIns.of(accounts, "Grp10", PEER, "test", staff)).kind());
    }

    /** Addresses in a staff row's text are masked below the address capability: IPv4 and IPv6, at a sentence's end too. */
    @Test
    void addresses_in_text_are_masked() {
        StaffView mod = new StaffView(StaffRules.DEFAULT, actor(3));
        StaffView admin = new StaffView(StaffRules.DEFAULT, actor(1));
        Map<String, String> cases = new LinkedHashMap<>();
        cases.put("Grp1 muted IP 10.9.9.9 for 60 minutes", "Grp1 muted IP [ip] for 60 minutes");
        cases.put("alt of 10.9.9.9.", "alt of [ip].");
        cases.put("10.9.9.9...", "[ip]...");
        cases.put("from 2001:db8::1 and ::ffff:a09:909, x2001:db8:0:0:0:0:0:1", "from [ip] and [ip], x[ip]");
        cases.put("::1", "[ip]");
        cases.put("at 12:30:45 on 1.2.3 and v1.2.3.4.5", "at 12:30:45 on 1.2.3 and v1.2.3.4.5");
        for (Map.Entry<String, String> e : cases.entrySet()) {
            assertEquals(e.getValue(), mod.text(e.getKey()), e.getKey());
            assertEquals(e.getKey(), admin.text(e.getKey()));
        }
        Map<String, Object> detail = new LinkedHashMap<>();
        detail.put("peer", "1.2.3.4");
        detail.put("nested", Map.of("staff_ip", "1.2.3.4", "list", List.of("by 1.2.3.4", Map.of("ip", "x"))));
        Map<String, Object> seen = mod.detail(detail);
        assertEquals(Set.of("nested"), seen.keySet());
        assertEquals(Map.of("list", List.of("by [ip]", Map.of())), seen.get("nested"));
        assertEquals(detail, admin.detail(detail));
    }

    /**
     * A realm's characters, newest made first, a page at a time to the end with none twice, those made in one second by
     * row; each page read from the end of {@code accounts_created} with no sort, however many there are.
     */
    @Test
    void a_realms_characters_newest_first_from_the_index() throws Exception {
        bulk(3000);
        StaffActor mod = actor(3);
        List<String> want = new ArrayList<>();
        deployment.db().snapshot(c -> {
            try (var s = c.createStatement(); var rs = s.executeQuery("SELECT a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                    + " JOIN realms r ON r.id = ch.realm WHERE r.name = '" + Fixtures.RADIUM + "' ORDER BY a.created_ws DESC, a.id DESC")) {
                while (rs.next()) {
                    want.add(rs.getString(1));
                }
            }
            return null;
        });
        List<String> got = new ArrayList<>();
        String cursor = null;
        do {
            StaffReads.Page<StaffReads.ListedCharacter> page = reads.characters(mod, Fixtures.RADIUM, null, false, null, null, cursor, 500);
            page.rows().forEach(r -> got.add(r.account()));
            cursor = page.next();
        } while (cursor != null);
        assertEquals(3_002, want.size());
        assertEquals(want, got);
        assertEquals(want.stream().filter(n -> n.startsWith("Bulk1")).limit(3).toList(), reads.characters(mod, Fixtures.RADIUM, "bULK1", false, null, null, null, 3)
                .rows().stream().map(StaffReads.ListedCharacter::account).toList(), "the names starting so, newest first");

        String plan = deployment.db().snapshot(c -> {
            StringBuilder out = new StringBuilder();
            try (var p = c.prepareStatement("EXPLAIN " + StaffReads.characterPage(StaffReads.Match.ALL, false, false, StaffReads.characterColumns(7).pick(null, null), true))) {
                p.setDouble(1, 30);
                p.setShort(2, (short) Pg.one(url, "SELECT id FROM realms WHERE name = '" + Fixtures.RADIUM + "'"));
                p.setLong(3, 1800000500L);
                p.setLong(4, Long.MAX_VALUE);
                p.setInt(5, 101);
                try (var rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.append(rs.getString(1)).append('\n');
                    }
                }
            }
            return out.toString();
        });
        assertTrue(plan.contains("Index Scan Backward using accounts_created"), plan);
        assertFalse(plan.contains("Sort"), plan);
    }

    /**
     * {@code users} users with an account each, Bulk1 to Bulk{@code users}, three made a second, each with a character in
     * every realm made with it, from 0.0.0.0 and last on 10.5.5.5.
     */
    private void bulk(int users) {
        Pg.exec(url, "INSERT INTO users (label, created_ms) SELECT 'bulk' || g, 0 FROM generate_series(1, " + users + ") g");
        Pg.exec(url, "INSERT INTO accounts (username, username_hash, created_ws, creation_ip, user_id) SELECT 'Bulk' || substr(u.label, 5),"
                + " 900000000 + u.id, 1800000000 + u.id / 3, '0.0.0.0', u.id FROM users u WHERE u.label LIKE 'bulk%'");
        Pg.exec(url, "INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour,"
                + " top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, r.id, 0, '10.5.5.5', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{1,1,1,10,1,1,1}', '{1,1,1,10,1,1,1}', '{0,0,0,0,0,0,0}', 0, 0, 0, 0, 0, 0, 120, 648"
                + " FROM accounts a, realms r WHERE a.username LIKE 'Bulk%'");
        Pg.exec(url, "ANALYZE");
    }

    /**
     * The characters' filter: an account's name or a former name by its start, the former name that matched beside the
     * account, newest first a page at a time; for those who see addresses, an address an account was made from or one of
     * its characters last logged in from, in any form; below them an address is only a name. Over 30,000 characters the
     * pages are served by the indexes: a few accounts matched are taken by {@code characters (account_id, realm)}, many
     * by walking {@code accounts_created}; the name never reads every character.
     */
    @Test
    void the_characters_filter_by_former_name_and_address() throws Exception {
        bulk(15_000);
        Pg.exec(url, "INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason)"
                + " SELECT id, 0, 'Oldname' || substr(username, 5), 1, 1000, 'Grp1', '' FROM accounts WHERE username IN ('Bulk7', 'Bulk70')"
                + " UNION ALL SELECT id, 1, 'Bulkier', 1, 2000, 'Grp1', '' FROM accounts WHERE username = 'Bulk70'");
        Pg.exec(url, "UPDATE characters SET last_ip = '10.4.4.4' WHERE account_id = (SELECT id FROM accounts WHERE username = 'Bulk9')"
                + " AND realm = (SELECT id FROM realms WHERE name = '" + Fixtures.KIMCHI + "')");
        Pg.exec(url, "UPDATE accounts SET creation_ip = '10.3.3.3' WHERE username = 'Bulk11'");
        Pg.exec(url, "ANALYZE");
        StaffActor mod = actor(3);
        StaffActor admin = actor(1);

        assertTrue(names(reads.characters(mod, Fixtures.RADIUM, "bulk70", false, null, null, null, 500)).contains("Bulk70 null"),
                "matched by its own name, its former name Bulkier not shown");
        assertEquals(List.of("Bulk70 Oldname70", "Bulk7 Oldname7"), names(reads.characters(mod, Fixtures.RADIUM, "OLDNAME", false, null, null, null, 10)),
                "by a former name, newest first, that name beside the account");
        assertEquals(List.of("Bulk70 Bulkier"), names(reads.characters(mod, Fixtures.RADIUM, "bulki", false, null, null, null, 10)));
        List<String> paged = new ArrayList<>();
        String cursor = null;
        do {
            StaffReads.Page<StaffReads.ListedCharacter> page = reads.characters(mod, Fixtures.KIMCHI, "bulk12", false, null, null, cursor, 40);
            page.rows().forEach(r -> paged.add(r.account()));
            cursor = page.next();
        } while (cursor != null);
        List<String> want = new ArrayList<>();
        for (int i = 15_000; i >= 1; i--) {
            if (String.valueOf(i).startsWith("12")) {
                want.add("Bulk" + i);
            }
        }
        assertEquals(want, paged, "a filter's pages, newest first, none twice");

        assertEquals(List.of("Bulk9 10.4.4.4"), ips(reads.characters(admin, Fixtures.KIMCHI, "10.4.4.4", false, null, null, null, 10)), "by the last address");
        assertEquals(List.of("Bulk9 10.5.5.5"), ips(reads.characters(admin, Fixtures.RADIUM, " 10.4.4.4:43594 ", false, null, null, null, 10)),
                "the account's character in each realm, any form of the address");
        assertEquals(List.of("Bulk11 10.5.5.5"), ips(reads.characters(admin, Fixtures.RADIUM, "10.3.3.3", false, null, null, null, 10)), "by the creation address");
        assertEquals(List.of(), reads.characters(mod, Fixtures.KIMCHI, "10.4.4.4", false, null, null, null, 10).rows(), "no address below Admin");
        Map<String, Object> row = lastRead();
        assertEquals("10.4.4.4", ((Map<?, ?>) ((Map<?, ?>) row.get("detail")).get("args")).get("q"), "the read's row names the filter: " + row);

        short radium = (short) Pg.one(url, "SELECT id FROM realms WHERE name = '" + Fixtures.RADIUM + "'");
        String few = plan(StaffReads.Match.FEW, "bulk1499%", radium);
        assertTrue(few.contains("characters_account_id_realm_key"), few);
        assertFalse(few.contains("Seq Scan on characters"), few);
        String many = plan(StaffReads.Match.MANY, "bulk1%", radium);
        assertTrue(many.contains("Index Scan Backward using accounts_created"), many);
        assertFalse(many.contains("Seq Scan on characters"), many);
    }

    /**
     * The characters online alone: those whose account's session a live world of the realm holds with the realm's
     * character, every 20th of 3,000 accounts here; not one held by a world that is down, nor one whose session holds
     * another realm's character. Each row says it is online; the pages run to the end, none twice, in every order, alone
     * and with a name's start, whether few accounts or many match it. The first page is found from the live worlds'
     * sessions by {@code game_sessions_held}, not by reading every character.
     */
    @Test
    void the_characters_online_alone() throws Exception {
        bulk(3000);
        short radium = (short) Pg.one(url, "SELECT id FROM realms WHERE name = '" + Fixtures.RADIUM + "'");
        Pg.exec(url, "UPDATE worlds SET heartbeat = now() + interval '1 hour' WHERE number = 3");
        Pg.exec(url, "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) VALUES (4, " + radium
                + ", 'Four', 1, false, now(), now())");
        Pg.exec(url, "INSERT INTO game_sessions (account_id, realm, epoch) SELECT ch.account_id, ch.realm, 1 FROM characters ch"
                + " JOIN accounts a ON a.id = ch.account_id WHERE a.username LIKE 'Bulk%' AND ch.realm = " + radium);
        Pg.exec(url, "UPDATE game_sessions s SET world = 3, instance = w.instance FROM accounts a, worlds w WHERE a.id = s.account_id"
                + " AND w.number = 3 AND (substring(a.username FROM '^Bulk([0-9]+)$')::int % 20 = 0 OR a.username = 'Bulk11')");
        Pg.exec(url, "UPDATE game_sessions s SET world = 4, instance = 1 FROM accounts a WHERE a.id = s.account_id AND a.username = 'Bulk7'");
        Pg.exec(url, "UPDATE characters ch SET holder = 1 FROM accounts a WHERE a.id = ch.account_id AND ch.realm = " + radium
                + " AND (substring(a.username FROM '^Bulk([0-9]+)$')::int % 20 = 0 OR a.username = 'Bulk7')");
        Pg.exec(url, "ANALYZE");
        StaffActor mod = actor(3);

        List<String> all = new ArrayList<>();
        deployment.db().snapshot(c -> {
            try (var st = c.createStatement(); var rs = st.executeQuery("SELECT a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                    + " WHERE ch.realm = " + radium + " ORDER BY a.created_ws DESC, a.id DESC")) {
                while (rs.next()) {
                    all.add(rs.getString(1));
                }
            }
            return null;
        });
        List<String> online = all.stream().filter(n -> n.matches("Bulk[0-9]+") && Integer.parseInt(n.substring(4)) % 20 == 0).toList();
        assertEquals(150, online.size());
        assertEquals(online, pages(mod, null, null, null, 40), "newest first, a page at a time, none twice");
        assertEquals(online.stream().sorted(java.util.Comparator.comparing(String::toLowerCase)).toList(), pages(mod, null, "account", null, 40),
                "by name");
        assertEquals(online.stream().sorted(java.util.Comparator.comparing(String::toLowerCase)).toList(), pages(mod, null, "world", null, 40),
                "by world, all on Three");
        assertEquals(online.stream().filter(n -> n.startsWith("Bulk1")).toList(), pages(mod, "bulk1", null, null, 7), "with many names matched");
        assertEquals(online.stream().filter(n -> n.startsWith("Bulk29")).toList(), pages(mod, "bulk29", null, null, 2), "with a few matched");
        for (StaffReads.ListedCharacter r : reads.characters(mod, Fixtures.RADIUM, null, true, null, null, null, 500).rows()) {
            assertEquals(new StaffReads.Online(3, "Three"), r.online(), r.account());
        }
        assertEquals(List.of(), reads.characters(mod, Fixtures.KIMCHI, null, true, null, null, null, 10).rows(), "none online in Kimchi");
        assertEquals(Boolean.TRUE, ((Map<?, ?>) ((Map<?, ?>) lastRead().get("detail")).get("args")).get("online"), "the read's row names the filter");

        String plan = deployment.db().snapshot(c -> {
            StringBuilder text = new StringBuilder();
            try (var p = c.prepareStatement("EXPLAIN ANALYZE " + StaffReads.characterPage(StaffReads.Match.ALL, false, true,
                    StaffReads.characterColumns(7).pick(null, null), false))) {
                p.setDouble(1, 30);
                p.setShort(2, radium);
                p.setInt(3, 101);
                try (var rs = p.executeQuery()) {
                    while (rs.next()) {
                        text.append(rs.getString(1)).append('\n');
                    }
                }
            }
            return text.toString();
        });
        System.out.println(plan);
        assertTrue(plan.contains("game_sessions_held"), plan);
        assertFalse(plan.contains("Seq Scan on characters"), plan);
    }

    /** Every page of Radium's online characters in an order, {@code q} narrowing them, read {@code limit} at a time. */
    private List<String> pages(StaffActor a, String q, String sort, Boolean desc, int limit) {
        List<String> out = new ArrayList<>();
        String cursor = null;
        do {
            StaffReads.Page<StaffReads.ListedCharacter> page = reads.characters(a, Fixtures.RADIUM, q, true, sort, desc, cursor, limit);
            assertTrue(page.rows().size() <= limit);
            page.rows().forEach(r -> out.add(r.account()));
            cursor = page.next();
        } while (cursor != null);
        return out;
    }

    private static List<String> names(StaffReads.Page<StaffReads.ListedCharacter> page) {
        return page.rows().stream().map(r -> r.account() + " " + r.formerName()).toList();
    }

    private static List<String> ips(StaffReads.Page<StaffReads.ListedCharacter> page) {
        return page.rows().stream().map(r -> r.account() + " " + r.lastIp()).toList();
    }

    /**
     * {@code EXPLAIN ANALYZE} of a filtered first page of {@link StaffReads#characterPage} found by {@code match}, the
     * accounts' names matching {@code pattern}.
     */
    private String plan(StaffReads.Match match, String pattern, short realm) throws Exception {
        String out = deployment.db().snapshot(c -> {
            StringBuilder text = new StringBuilder();
            try (var p = c.prepareStatement("EXPLAIN ANALYZE " + StaffReads.characterPage(match, false, false, StaffReads.characterColumns(7).pick(null, null), false))) {
                int k = 1;
                p.setString(k++, pattern);
                p.setString(k++, pattern);
                if (match == StaffReads.Match.FEW) {
                    List<Long> ids = new ArrayList<>();
                    try (var q = c.prepareStatement("SELECT id FROM accounts WHERE lower(username) LIKE ?")) {
                        q.setString(1, pattern);
                        try (var rs = q.executeQuery()) {
                            while (rs.next()) {
                                ids.add(rs.getLong(1));
                            }
                        }
                    }
                    p.setArray(k++, c.createArrayOf("bigint", ids.toArray()));
                }
                p.setDouble(k++, 30);
                p.setShort(k++, realm);
                if (match == StaffReads.Match.MANY) {
                    p.setString(k++, pattern);
                    p.setString(k++, pattern);
                }
                p.setInt(k, 101);
                try (var rs = p.executeQuery()) {
                    while (rs.next()) {
                        text.append(rs.getString(1)).append('\n');
                    }
                }
            }
            return text.toString();
        });
        System.out.println(out);
        return out;
    }

    /** The stored character; its experience whole, the stored quarter points over 4 (397 stored is 99). */
    @Test
    void the_stored_character() {
        StaffActor mod = actor(3);
        StaffReads.StoredCharacter c = reads.character(mod, "Victim", Fixtures.RADIUM);
        assertEquals("Victim", c.account());
        assertEquals(List.of(new StaffReads.Slot(10, 5, false, false)), c.inventory());
        assertEquals(List.of(new StaffReads.Skill(7, 8, 99)), c.skills());
        assertEquals(List.of(new StaffReads.Skill(7, 8, 99)), reads.characterPage(mod, "Victim", Fixtures.RADIUM).state().skills());
        assertEquals(List.of(new StaffReads.Slot(995, 1234, true, null)), c.bank());
        assertEquals(120, c.x());
        assertEquals(Accounts.Refusal.NOT_FOUND, assertThrows(Accounts.Refused.class,
                () -> reads.character(mod, "Other", Fixtures.KIMCHI)).kind());
    }

    // ---- helpers ----

    private StaffActor actor(int group) {
        String name = "Grp" + group;
        if (Pg.one(url, "SELECT count(*) FROM accounts WHERE username = '" + name + "'") == 0) {
            accounts.create(name, "hunter22", "10.0.0." + (group + 1));
            if (group != 10) {
                accounts.setGroup(name, Integer.toString(group), group == 0);
            }
        }
        Accounts.MapSession s = SignIns.of(accounts, name, PEER, "test", EVERYONE);
        tokens.put(s.id(), s.token());
        return accounts.staffActor(s.token(), PEER, EVERYONE);
    }

    private final Map<String, String> tokens = new java.util.HashMap<>();

    private long character(String account, String realm, String ip) {
        Pg.exec(url, "INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour,"
                + " top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, r.id, " + T + ", '" + ip + "', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{10}', '{5}',"
                + " '{f}', '{f}', '{7}', '{8}', '{397}', 0, 0, 0, 0, 0, 0, 120, 648 FROM accounts a, realms r"
                + " WHERE a.username = '" + account + "' AND r.name = '" + realm + "'");
        long id = Pg.one(url, "SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm"
                + " WHERE a.username = '" + account + "' AND r.name = '" + realm + "'");
        Pg.exec(url, "INSERT INTO character_banks (character_id, item, amount, noted) VALUES (" + id + ", '{995}', '{1234}', '{t}')");
        return id;
    }

    private void line(long at, String kind, long actor, Long target, String message, String detail) {
        Pg.exec(url, "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, target, message, detail) VALUES (" + at + ", "
                + at + ", 3, '" + kind + "', ARRAY[" + at + "], ARRAY[" + actor + "]::bigint[], " + (target == null ? "NULL" : "ARRAY[" + target + "]::bigint[]")
                + ", " + (message == null ? "NULL" : "ARRAY['" + message + "']") + ", " + (detail == null ? "NULL" : "ARRAY['" + detail + "'::jsonb]") + ")");
    }

    private static LogQuery query(Set<String> kinds) {
        return new LogQuery((D - 2) * DAY, (D + 1) * DAY, null, null, null, kinds, Set.of(), null, null, null, 100);
    }

    private static LogQuery withLimit(LogQuery q, int limit, String cursor) {
        return new LogQuery(q.fromWs(), q.toWs(), q.actor(), q.target(), q.party(), q.kinds(), q.worlds(), q.realm(), q.text(), cursor, limit);
    }

    private static StaffReads.LogSink sink(List<StaffReads.LogLine> into) {
        return line -> into.add(line);
    }

    private List<StaffReads.LogLine> lines(StaffActor a, LogQuery q) {
        List<StaffReads.LogLine> out = new ArrayList<>();
        reads.logs(a, q, sink(out));
        return out;
    }

    private List<String> messages(StaffActor a, LogQuery q) {
        return lines(a, q).stream().map(StaffReads.LogLine::message).toList();
    }

    private List<Long> atOf(StaffActor a, LogQuery q) {
        return lines(a, q).stream().map(StaffReads.LogLine::atWs).toList();
    }

    private long readRows() {
        return Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action = 'staff_read'");
    }

    private long accountId(String name) {
        return Pg.one(url, "SELECT id FROM accounts WHERE username = '" + name + "'");
    }

    private String text(String sql) {
        return deployment.db().snapshot(c -> {
            try (var s = c.createStatement(); var rs = s.executeQuery(sql)) {
                return rs.next() ? rs.getString(1) : null;
            }
        });
    }

    @SuppressWarnings("unchecked")
    private Map<String, Object> lastRead() {
        return (Map<String, Object>) Json.read(text("SELECT jsonb_build_object('issuer', issuer, 'issuer_id', issuer_id, 'issuer_user_id', issuer_user_id,"
                + " 'account_id', account_id, 'user_id', user_id,"
                + " 'world', world, 'detail', detail)::text FROM staff_actions WHERE action = 'staff_read' ORDER BY id DESC LIMIT 1"));
    }
}
