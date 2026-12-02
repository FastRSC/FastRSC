package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.social.Wire;
import fastrsc.server.player.WordFilter.Kind;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.StaffRules;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The admin module's reads and writes of the deployment's chat filter lists (D-filter-words-shared): a staff member's
 * session whose group holds {@code manage_filter}, Moderator and up unless the deployment's rules move it, others
 * forbidden; each read a staff read's row, each change a staff row by the staff member's account and an order every world
 * applies.
 */
class FilterWordsTest {

    private String url;
    private MemoryBus bus;
    private Endpoint reader;
    private Deployment deployment;
    private FilterWords words;
    private final java.util.Map<String, StaffActor> actors = new java.util.HashMap<>();

    @BeforeEach
    void up(@org.junit.jupiter.api.io.TempDir java.nio.file.Path dir) throws Exception {
        url = Pg.fresh();
        bus = new MemoryBus(Endpoint.Mode.LIVE);
        reader = bus.join(2, 1);
        deployment = Fixtures.memory(url, "filter words test", bus);
        Accounts accounts = AccountsTest.accounts(deployment, null, dir, System::currentTimeMillis);
        words = new FilterWords(deployment, accounts.staffReads());
        int hash = 1;
        for (Object[] a : new Object[][] {{"Mod", StaffRules.MOD}, {"Pmod", StaffRules.PLAYER_MOD}, {"Dev", StaffRules.DEV}, {"Admin", StaffRules.ADMIN}}) {
            Pg.exec(url, "WITH u AS (INSERT INTO users (label, rank, password, created_ms) VALUES ('" + a[0] + "', " + a[1] + ", 'x', 0)"
                    + " RETURNING id) INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT '" + a[0] + "', "
                    + hash++ + ", id, 0, '127.0.0.1' FROM u");
            long id = Pg.one(url, "SELECT id FROM accounts WHERE username = '" + a[0] + "'");
            long user = Pg.one(url, "SELECT user_id FROM accounts WHERE username = '" + a[0] + "'");
            actors.put(((String) a[0]).toLowerCase(java.util.Locale.ROOT),
                    new StaffActor(id, user, (String) a[0], (Integer) a[1], "s-" + a[0], "10.0.0.9"));
        }
    }

    /** The staff member's actor, as a live session of theirs makes it ({@link Accounts#staffActor}). */
    private StaffActor as(String name) {
        return actors.get(name);
    }

    @AfterEach
    void down() {
        deployment.close();
    }

    private List<StaffOrder> sent() {
        List<StaffOrder> out = new ArrayList<>();
        for (Endpoint.Delivery d : reader.arrived()) {
            if (d instanceof Endpoint.Delivery.Received r && r.message().kind() == Wire.STAFF) {
                out.add(Wire.staff(r.message().body()).order());
            }
        }
        return out;
    }

    private static Accounts.Refusal refusal(org.junit.jupiter.api.function.Executable e) {
        return assertThrows(Accounts.Refused.class, e).kind();
    }

    @Test
    void a_moderator_reads_and_changes_the_lists_and_every_world_is_told() {
        assertEquals(new FilterWords.Lists(List.of(), List.of(), List.of()), words.lists(as("mod")));
        assertEquals(List.of("foo bar"), words.add(as("mod"), Kind.BAD, " Foo Bar "));
        assertEquals(List.of("foo bar", "qux"), words.add(as("admin"), Kind.BAD, "qux"));
        assertEquals(List.of("hello"), words.add(as("mod"), Kind.GOOD, "Hello"));
        assertEquals(List.of("\"exact\""), words.add(as("mod"), Kind.ALERT, "\"exact\""));
        assertEquals(List.of("qux"), words.remove(as("mod"), Kind.BAD, "FOO BAR"));
        assertEquals(new FilterWords.Lists(List.of("qux"), List.of("hello"), List.of("\"exact\"")), words.lists(as("mod")));
        assertEquals(List.of(new StaffOrder.FilterWordsChanged(Kind.BAD, List.of(), List.of("foo bar"), 1, 0),
                new StaffOrder.FilterWordsChanged(Kind.BAD, List.of(), List.of("qux"), 2, 0),
                new StaffOrder.FilterWordsChanged(Kind.GOOD, List.of(), List.of("hello"), 1, 0),
                new StaffOrder.FilterWordsChanged(Kind.ALERT, List.of(), List.of("\"exact\""), 1, 0),
                new StaffOrder.FilterWordsChanged(Kind.BAD, List.of("foo bar"), List.of(), 3, 0)), sent());
        assertEquals(5, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action = 'filter_words' AND world = 0"
                + " AND detail ->> 'peer' = '10.0.0.9' AND detail ->> 'session' LIKE 's-%'"));
        assertEquals(2, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action = 'staff_read' AND detail ->> 'op' = 'filter_words'"),
                "each read a staff read's row");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions s JOIN accounts a ON a.id = s.issuer_id"
                + " WHERE a.username = 'Admin' AND s.issuer = 'Admin' AND s.detail ->> 'list' = 'bad'"));
    }

    /** The word commands' refusals (Moderator.java:231-404), and the rules' groups. */
    @Test
    void the_commands_refusals_and_the_staff_rules() {
        words.add(as("mod"), Kind.BAD, "foo");
        words.add(as("mod"), Kind.GOOD, "bar");
        sent();
        assertEquals(Accounts.Refusal.RULES, refusal(() -> words.add(as("mod"), Kind.BAD, "FOO")));
        assertEquals(Accounts.Refusal.RULES, refusal(() -> words.add(as("mod"), Kind.BAD, "bar")));
        assertEquals(Accounts.Refusal.RULES, refusal(() -> words.add(as("mod"), Kind.GOOD, "foo")));
        assertEquals(Accounts.Refusal.RULES, refusal(() -> words.add(as("mod"), Kind.ALERT, "foo")));
        assertEquals(List.of("bar"), words.add(as("mod"), Kind.ALERT, "bar"), "an alert word may be a good word");
        assertEquals(Accounts.Refusal.RULES, refusal(() -> words.add(as("mod"), Kind.BAD, "ab")));
        assertEquals(Accounts.Refusal.RULES, refusal(() -> words.add(as("mod"), Kind.BAD, "two\nlines")));
        assertEquals(Accounts.Refusal.NOT_FOUND, refusal(() -> words.remove(as("mod"), Kind.BAD, "nope")));
        for (String who : List.of("pmod", "dev")) {
            assertEquals(Accounts.Refusal.FORBIDDEN, refusal(() -> words.lists(as(who))), who);
            assertEquals(Accounts.Refusal.FORBIDDEN, refusal(() -> words.add(as(who), Kind.BAD, "zap")), who);
        }
        StaffRuleRows.set(deployment.db(), StaffRules.Capability.MANAGE_FILTER, StaffRules.PLAYER_MOD);
        assertEquals(List.of("foo", "zap"), words.add(as("pmod"), Kind.BAD, "zap"), "the deployment's rules move the least group");
        StaffRuleRows.set(deployment.db(), StaffRules.Capability.MANAGE_FILTER, StaffRules.ADMIN);
        assertEquals(Accounts.Refusal.FORBIDDEN, refusal(() -> words.lists(as("mod"))));
        assertEquals(List.of(new StaffOrder.FilterWordsChanged(Kind.ALERT, List.of(), List.of("bar"), 1, 0),
                new StaffOrder.FilterWordsChanged(Kind.BAD, List.of(), List.of("zap"), 2, 0)), sent(), "a refusal tells no world");
    }
}
