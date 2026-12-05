package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.TestWorld;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A deployment's chat filter lists, where upstream's are one world's memory and three files (MessageFilter.java:27-126,
 * :406-431): a deliberate deviation (design §2, D-filter-words-shared). Within one world a deployment's lists are a
 * world on its own's, the store standing for the files, under the word commands' every step: their reload, add, removal
 * and sync. A change made elsewhere reaches the lists at a tick boundary; the world's own change comes back to it held.
 */
class WordFilterSharedTest {

    private static final String[] LINES = {"Foo", "barbaz", "ab", "qux", "foo", "hell", "class"};
    private static final List<String> SAID = List.of("foo bar", "FoO! barbaz", "f.o.o", "class hell", "qux@red@hell", "h3ll", "a \"quxx\"",
            "exact words", "Not exactly");

    /** The store as a deployment's holds each list: a word taken off is the first of it, one put on goes last. */
    private static final class Store implements WordFilter.Shared {
        final Map<WordFilter.Kind, List<String>> lists = new EnumMap<>(WordFilter.Kind.class);
        final List<String> issuers = new ArrayList<>();

        @Override
        public void synced(WordFilter.Kind kind, List<String> removed, List<String> added, String issuer) {
            List<String> l = lists.get(kind);
            removed.forEach(l::remove);
            l.addAll(added);
            issuers.add(issuer);
        }

        Map<WordFilter.Kind, WordFilter.Stored> held() {
            Map<WordFilter.Kind, WordFilter.Stored> out = new EnumMap<>(WordFilter.Kind.class);
            lists.forEach((k, v) -> out.put(k, new WordFilter.Stored(List.copyOf(v), 0)));
            return out;
        }
    }

    private interface Step {
        void run(WordFilter f);
    }

    private static void same(WordFilter files, WordFilter shared, Player p, String after) {
        for (WordFilter.Kind k : WordFilter.Kind.values()) {
            assertEquals(files.words(k), shared.words(k), k + " after " + after);
        }
        for (String line : SAID) {
            assertEquals(files.filter(p, line, "chat"), shared.filter(p, line, "chat"), line + " after " + after);
        }
    }

    @Test
    void within_one_world_a_deployments_lists_are_a_world_on_its_owns(@TempDir Path root) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("server_sided_word_filtering", "true"));
        Player p = TestWorld.player(world, "talker", 1, 120, 648);
        Files.write(root.resolve("badwords.txt"), List.of(LINES));
        Files.write(root.resolve("goodwords.txt"), List.of("barbazz", "hello"));
        Files.write(root.resolve("alertwords.txt"), List.of("\"exact\""));
        List<String> logFiles = new ArrayList<>();
        WordFilter files = new WordFilter(root, world.config, logFiles::add, fastrsc.server.ops.EventSink.NONE);
        Store store = new Store();
        for (WordFilter.Kind k : WordFilter.Kind.values()) {
            store.lists.put(k, new ArrayList<>(Files.readAllLines(root.resolve(k.file()))));
        }
        List<String> logShared = new ArrayList<>();
        WordFilter shared = new WordFilter(root.resolve("none"), world.config, logShared::add, fastrsc.server.ops.EventSink.NONE);

        assertArrayEquals(files.load(), shared.loadShared(store.held(), 1, () -> 0, store), "the counts a reload answers");
        assertEquals(logFiles, logShared, "the lines a load logs");
        same(files, shared, p, "the boot");

        // The word commands' steps (Moderator.java:226-404): reload, then add or remove, then sync; and the test
        // command's adds, which no sync follows (Development.java:143-168).
        List<Step> steps = List.of(
                f -> f.load(),
                // The file written as the list holds it: "Foo" lower-cased, "ab" gone, the rest sorted.
                f -> f.sync(WordFilter.Kind.BAD, "mod"),
                f -> f.sync(WordFilter.Kind.BAD, "mod"),
                f -> f.add(WordFilter.Kind.BAD, "QUX"),
                f -> f.sync(WordFilter.Kind.BAD, "mod"),
                f -> f.load(),
                f -> f.remove(WordFilter.Kind.BAD, "qux"),
                f -> f.sync(WordFilter.Kind.BAD, "mod"),
                f -> f.load(),
                f -> f.remove(WordFilter.Kind.BAD, "foo"),
                f -> f.sync(WordFilter.Kind.BAD, "mod"),
                f -> f.add(WordFilter.Kind.GOOD, "Hell"),
                f -> f.sync(WordFilter.Kind.GOOD, "mod"),
                f -> f.add(WordFilter.Kind.BAD, "ass"),
                f -> f.add(WordFilter.Kind.ALERT, "words"),
                f -> f.sync(WordFilter.Kind.ALERT, "mod"),
                f -> f.load(),
                f -> f.add(WordFilter.Kind.BAD, "exa"),
                f -> f.sync(WordFilter.Kind.BAD, "mod"));
        for (int i = 0; i < steps.size(); i++) {
            steps.get(i).run(files);
            steps.get(i).run(shared);
            same(files, shared, p, "step " + i);
            for (WordFilter.Kind k : WordFilter.Kind.values()) {
                assertEquals(Files.readAllLines(root.resolve(k.file())), shared.storedWords(k), "the world's copy of the store is the file");
            }
        }
        assertEquals(java.util.Collections.nCopies(7, "mod"), store.issuers, "a sync that changed nothing tells the store nothing");

        // A world that boots on the store reads what a world on its own reads from its files.
        WordFilter booted = new WordFilter(root.resolve("none"), world.config, line -> {}, fastrsc.server.ops.EventSink.NONE);
        WordFilter fromFiles = new WordFilter(root, world.config, line -> {}, fastrsc.server.ops.EventSink.NONE);
        assertArrayEquals(fromFiles.load(), booted.loadShared(store.held(), 2, () -> 0, new Store()));
        same(fromFiles, booted, p, "a boot");
    }

    @Test
    void another_worlds_change_reaches_the_lists_and_its_own_is_held_already() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("server_sided_word_filtering", "true"));
        Player p = TestWorld.player(world, "talker", 1, 120, 648);
        Store store = new Store();
        store.lists.put(WordFilter.Kind.BAD, new ArrayList<>(List.of("foo", "barbaz", "foo")));
        store.lists.put(WordFilter.Kind.GOOD, new ArrayList<>());
        store.lists.put(WordFilter.Kind.ALERT, new ArrayList<>());
        Map<WordFilter.Kind, WordFilter.Stored> held = store.held();
        held.put(WordFilter.Kind.BAD, new WordFilter.Stored(store.lists.get(WordFilter.Kind.BAD), 4));
        long[] now = {1_000};
        List<String> log = new ArrayList<>();
        WordFilter f = new WordFilter(Path.of("none"), world.config, log::add, fastrsc.server.ops.EventSink.NONE);
        f.loadShared(held, 1, () -> now[0], store);
        log.clear();
        assertEquals(List.of("barbaz", "foo", "foo"), f.words(WordFilter.Kind.BAD));

        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of(), List.of("zap"), 4, 2));
        assertEquals("zap", f.filter(p, "zap", "chat"), "a version the boot read is held already");
        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of("foo"), List.of("zap"), 5, 2));
        assertEquals(List.of("barbaz", "foo", "zap"), f.words(WordFilter.Kind.BAD), "the first foo taken off, zap put on the end");
        assertEquals(List.of("barbaz", "foo", "zap"), f.storedWords(WordFilter.Kind.BAD));
        assertEquals("***", f.filter(p, "zap", "chat"));

        f.add(WordFilter.Kind.BAD, "own");
        f.sync(WordFilter.Kind.BAD, "mod");
        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of(), List.of("own"), 6, 1));
        assertEquals(List.of("barbaz", "foo", "zap", "own"), f.words(WordFilter.Kind.BAD), "the world's own change, held once");
        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of("zap"), List.of(), 6, 2));
        assertEquals("***", f.filter(p, "zap", "chat"), "an order past which the world holds a later one changes nothing");

        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.ALERT, List.of(), List.of("\"alarm\""), 1, 0));
        assertEquals(List.of("\"alarm\""), f.words(WordFilter.Kind.ALERT), "the admin module's change, world 0's");
        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.GOOD, List.of(), List.of("zapper"), 1, 2));
        assertEquals("zapper", f.filter(p, "zapper", "chat"), "a good word from elsewhere holds its letters aside");
        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of("zap"), List.of(), 7, 0));
        assertEquals("zap", f.filter(p, "zap", "chat"), "taken off elsewhere");

        // A change that comes ahead of the one before it waits for it; one whose predecessor never comes is taken once the
        // gap has waited its while, the gap logged.
        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of(), List.of("ninth"), 9, 2));
        assertEquals(List.of("barbaz", "foo", "own"), f.words(WordFilter.Kind.BAD), "9 waits for 8");
        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of(), List.of("eighth"), 8, 2));
        assertEquals(List.of("barbaz", "foo", "own", "eighth", "ninth"), f.words(WordFilter.Kind.BAD), "8, then 9");
        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of(), List.of("eleventh"), 11, 2));
        now[0] += WordFilter.GAP_MS - 1;
        f.boundary();
        assertEquals(List.of(), log);
        now[0] += 1;
        f.boundary();
        assertEquals(List.of("barbaz", "foo", "own", "eighth", "ninth", "eleventh"), f.words(WordFilter.Kind.BAD));
        assertEquals(1, log.size(), log.toString());
        assertTrue(log.getFirst().startsWith("the bad words' changes 10 to 10 never came"), log.getFirst());
        f.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of(), List.of("tenth"), 10, 2));
        assertFalse(f.words(WordFilter.Kind.BAD).contains("tenth"), "passed over for good");

        // A sync the store could not take is written again by the next.
        List<String> sent = new ArrayList<>();
        WordFilter.Shared again = (kind, removed, added, issuer) -> sent.add(kind + " " + removed + " " + added);
        WordFilter g = new WordFilter(Path.of("none"), world.config, line -> {}, fastrsc.server.ops.EventSink.NONE);
        g.loadShared(store.held(), 1, () -> 0, again);
        g.add(WordFilter.Kind.GOOD, "lost");
        g.sync(WordFilter.Kind.GOOD, "mod");
        g.unsynced(WordFilter.Kind.GOOD, List.of(), List.of("lost"));
        g.sync(WordFilter.Kind.GOOD, "mod");
        assertEquals(List.of("GOOD [] [lost]", "GOOD [] [lost]"), sent);

        // A world on its own takes no order: its files are its lists.
        WordFilter own = new WordFilter(Path.of("none"), world.config, line -> {}, fastrsc.server.ops.EventSink.NONE);
        own.load();
        own.changedElsewhere(new StaffOrder.FilterWordsChanged(WordFilter.Kind.BAD, List.of(), List.of("zap"), 1, 2));
        assertEquals(List.of(), own.words(WordFilter.Kind.BAD));
    }
}
