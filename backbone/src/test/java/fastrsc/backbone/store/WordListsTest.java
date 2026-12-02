package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Outage;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.social.Wire;
import fastrsc.server.player.WordFilter;
import fastrsc.server.player.WordFilter.Kind;
import fastrsc.server.social.StaffOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The deployment's chat filter lists in its store, where upstream keeps a world's in its memory and three files of its
 * working directory (MessageFilter.java:27-126, :406-431): a deliberate deviation (design §2, D-filter-words-shared).
 * Each list in its order, a word taken off the first of it, each change a staff row and an order to every world with the
 * list's version, and each word of a data root's files taken into it once, the files left as they are.
 */
class WordListsTest {

    private static final int WORLD = 1;

    private static List<StaffOrder> sent(Endpoint reader) {
        List<StaffOrder> out = new ArrayList<>();
        for (Endpoint.Delivery d : reader.arrived()) {
            if (d instanceof Endpoint.Delivery.Received r && r.message().kind() == Wire.STAFF) {
                out.add(Wire.staff(r.message().body()).order());
            }
        }
        return out;
    }

    private static List<String> rows(Database db, String sql) {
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

    private static StaffOrder.FilterWordsChanged order(Kind kind, List<String> removed, List<String> added, long version) {
        return new StaffOrder.FilterWordsChanged(kind, removed, added, version, WORLD);
    }

    @Test
    void each_list_in_its_order_and_every_change_a_staff_row_and_an_order_to_every_world() throws Exception {
        MemoryBus bus = new MemoryBus(Endpoint.Mode.LIVE);
        Endpoint reader = bus.join(2, 1);
        String url = Pg.fresh();
        try (Database db = Pg.open(url, "word lists"); WordLists store = new WordLists(db, bus.join(WORLD, 1), WORLD)) {
            Pg.exec(url, "WITH u AS (INSERT INTO users (label, rank, password, created_ms) VALUES ('Mod One', 3, 'x', 0) RETURNING id)"
                    + " INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT 'Mod One', 1, id, 0, '127.0.0.1' FROM u");
            assertEquals(new WordFilter.Stored(List.of(), 0), store.held(Kind.BAD));
            store.change(Kind.BAD, List.of(), List.of("foo"), "mod one");
            store.change(Kind.BAD, List.of(), List.of("bar", "foo"), "mod one");
            store.change(Kind.BAD, List.of("foo"), List.of(), "mod one");
            store.change(Kind.BAD, List.of("nope"), List.of(), "mod one");
            store.change(Kind.ALERT, List.of(), List.of("\"ex\\act\""), null).join();
            assertEquals(new WordFilter.Stored(List.of("bar", "foo"), 4), store.held(Kind.BAD), "the first foo taken off, a word the list lacks none");
            assertEquals(new WordFilter.Stored(List.of("\"ex\\act\""), 1), store.held(Kind.ALERT), "the lists count apart");
            assertEquals(new WordFilter.Stored(List.of(), 0), store.held(Kind.GOOD));
            assertEquals(List.of(order(Kind.BAD, List.of(), List.of("foo"), 1), order(Kind.BAD, List.of(), List.of("bar", "foo"), 2),
                    order(Kind.BAD, List.of("foo"), List.of(), 3), order(Kind.BAD, List.of("nope"), List.of(), 4),
                    order(Kind.ALERT, List.of(), List.of("\"ex\\act\""), 1)), sent(reader), "each change to every world, with its version");

            assertEquals(List.of("1 mod one 1 filter_words", "1 mod one 1 filter_words", "1 mod one 1 filter_words", "1 mod one 1 filter_words",
                    "1 - - filter_words"), rows(db, "SELECT world || ' ' || coalesce(issuer, '-') || ' ' || coalesce(issuer_id::text, '-') || ' '"
                    + " || action FROM staff_actions ORDER BY id"), "a staff row a change, by the staff member's account");
            assertEquals(List.of("true"), rows(db, "SELECT (detail = '{\"list\": \"bad\", \"removed\": [], \"added\": [\"bar\", \"foo\"]}'::jsonb)::text"
                    + " FROM staff_actions ORDER BY id OFFSET 1 LIMIT 1"));
            assertEquals(List.of("\"ex\\act\""), rows(db, "SELECT detail -> 'added' ->> 0 FROM staff_actions WHERE detail ->> 'list' = 'alert'"));
        }
    }

    /** A change whose commit fails reaches no world, as an IP sanction's ({@code IpSanctionsTest}). */
    @Test
    void a_change_whose_commit_fails_reaches_no_world() throws Exception {
        MemoryBus bus = new MemoryBus(Endpoint.Mode.LIVE);
        Endpoint reader = bus.join(2, 1);
        String url = Pg.fresh();
        try (Database db = Pg.open(url, "word lists failing"); WordLists store = new WordLists(db, bus.join(WORLD, 1), WORLD)) {
            Pg.exec(url, "CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused at commit'; END $$");
            Pg.exec(url, "CREATE CONSTRAINT TRIGGER refuse AFTER INSERT ON filter_words DEFERRABLE INITIALLY DEFERRED"
                    + " FOR EACH ROW EXECUTE FUNCTION refuse()");
            assertThrows(java.util.concurrent.CompletionException.class, store.change(Kind.BAD, List.of(), List.of("foo"), null)::join);
            assertEquals(new WordFilter.Stored(List.of(), 0), store.held(Kind.BAD));
            assertEquals(List.of(), sent(reader), "no world told");
        }
    }

    @Test
    void each_word_of_a_data_roots_files_is_taken_once_and_the_files_are_left(@TempDir Path root) throws Exception {
        MemoryBus bus = new MemoryBus(Endpoint.Mode.LIVE);
        Endpoint reader = bus.join(2, 1);
        try (Database db = Pg.open(Pg.fresh(), "word lists"); WordLists store = new WordLists(db, bus.join(WORLD, 1), WORLD)) {
            store.change(Kind.BAD, List.of(), List.of("bar"), null).join();
            sent(reader);

            // No file, or one with no word upstream's load keeps: nothing taken, nothing said, nothing made.
            List<String> lines = new ArrayList<>();
            store.importFiles(root, lines::add);
            Files.writeString(root.resolve("goodwords.txt"), "ab\n");
            store.importFiles(root, lines::add);
            assertEquals(List.of(), lines);
            assertEquals(List.of("goodwords.txt"), Files.list(root).map(p -> p.getFileName().toString()).toList());

            // Each line as upstream's load keeps it: lower-cased, three characters or more (MessageFilter.java:40-92).
            String file = "Foo\nab\nbar\nfoo\nQux\n";
            Files.writeString(root.resolve("badwords.txt"), file);
            Files.writeString(root.resolve("alertwords.txt"), "\"exact\"\n");
            store.importFiles(root, lines::add);
            assertEquals(new WordFilter.Stored(List.of("bar", "foo", "foo", "qux"), 2), store.held(Kind.BAD),
                    "a word as many times as the file holds it, less those the list holds");
            assertEquals(List.of("\"exact\""), store.held(Kind.ALERT).words());
            assertEquals(2, lines.size(), lines.toString());
            assertTrue(lines.get(0).startsWith("Took the 3 badwords of " + root.toAbsolutePath().resolve("badwords.txt")) && lines.get(0)
                    .endsWith(" not taken before into the deployment's store, putting 3 lines on its list; the file is left as it is"), lines.get(0));
            assertTrue(lines.get(1).startsWith("Took the 1 alertword of "), lines.get(1));
            assertEquals(List.of(order(Kind.BAD, List.of(), List.of("foo", "foo", "qux"), 2), order(Kind.ALERT, List.of(), List.of("\"exact\""), 1)),
                    sent(reader), "what every world is told, as changes of the lists");
            assertEquals(file, Files.readString(root.resolve("badwords.txt")), "the operator's file is not rewritten");
            assertEquals(List.of("bad " + root.toAbsolutePath().resolve("badwords.txt")),
                    rows(db, "SELECT detail ->> 'list' || ' ' || (detail ->> 'file') FROM staff_actions WHERE detail ? 'file' AND detail ->> 'list' = 'bad'"));

            // A word taken off since stays off at the next boot; a word new to the file is taken.
            store.change(Kind.BAD, List.of("foo"), List.of(), "mod").join();
            sent(reader);
            store.importFiles(root, lines::add);
            assertEquals(List.of("bar", "foo", "qux"), store.held(Kind.BAD).words());
            assertEquals(2, lines.size(), lines.toString());
            assertEquals(List.of(), sent(reader), "a boot that takes nothing tells no world");
            Files.writeString(root.resolve("badwords.txt"), file + "newword\n");
            store.importFiles(root, lines::add);
            assertEquals(List.of("bar", "foo", "qux", "newword"), store.held(Kind.BAD).words());
            assertTrue(lines.getLast().startsWith("Took the 1 badword of "), lines.toString());
            assertEquals(List.of(order(Kind.BAD, List.of(), List.of("newword"), 4)), sent(reader));
            assertEquals(List.of(), store.held(Kind.GOOD).words());
        }
    }

    /**
     * The store out of reach as a world boots fails the boot, as the IP sanctions' does: the import and the load of either
     * throw the database out of reach, before the world takes a player.
     */
    @Test
    void the_store_out_of_reach_at_a_boot_fails_it_as_the_ip_sanctions_do(@TempDir Path root) throws Exception {
        MemoryBus bus = new MemoryBus(Endpoint.Mode.LIVE);
        Database db = Pg.open(Pg.fresh(), "word lists closed");
        Files.writeString(root.resolve("badwords.txt"), "foo\n");
        Files.writeString(root.resolve("ipbans.txt"), "10.0.0.1\n");
        try (WordLists words = new WordLists(db, bus.join(WORLD, 1), WORLD); IpSanctions ips = new IpSanctions(db, bus.join(WORLD, 1), WORLD)) {
            db.close();
            for (org.junit.jupiter.api.function.Executable boot : List.<org.junit.jupiter.api.function.Executable>of(
                    () -> words.importFiles(root, line -> {}), () -> words.held(Kind.BAD),
                    () -> ips.importFiles(root, line -> {}), () -> ips.held(false, 0))) {
                RuntimeException e = assertThrows(RuntimeException.class, boot);
                assertTrue(Outage.outOfReach(e), e.toString());
            }
        }
    }
}
