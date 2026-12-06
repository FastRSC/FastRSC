package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.IntSupplier;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The realms' characters' folders watched as the window watches them: Set all over many characters and the launcher's own
 * writes reload nothing, while a burst of changes from anything else, in any realm's folder, reloads once.
 */
class WatchCharactersTest {

    static final int MANY = 500;
    /** Longer than a burst can last, so a reload due has run. */
    static final long SETTLED_MS = Characters.LONGEST_MS + 500;

    @TempDir
    Path dir;

    Characters characters;
    List<String> names = new ArrayList<>();
    List<String> realms = new CopyOnWriteArrayList<>(List.of("kimchi", "radium"));
    AtomicInteger reloads = new AtomicInteger();
    Thread watcher;

    @BeforeEach
    void watching() throws Exception {
        for (int i = 0; i < MANY; i++) {
            names.add(i < 10 ? "Stress" + i : "Testcopy" + i);
        }
        characters = new Characters(dir);
        characters.ensure("kimchi", names);
        characters.ensure("radium", names);
        watcher = new Thread(() -> {
            try {
                characters.watch(() -> realms, reloads::incrementAndGet);
            } catch (Exception e) {
                // interrupted at the end
            }
        });
        watcher.setDaemon(true);
        watcher.start();
        // Watching once a change from outside is seen.
        long end = System.nanoTime() + 10_000_000_000L;
        while (reloads.get() == 0 && System.nanoTime() < end) {
            Files.writeString(dir.resolve("Kimchi/characters/Outside.properties"), "world=1\n");
            Thread.sleep(50);
        }
        assertTrue(reloads.get() > 0, "the watcher saw a change from outside");
        settle();
        reloads.set(0);
    }

    @AfterEach
    void stop() throws InterruptedException {
        watcher.interrupt();
        watcher.join(5000);
    }

    @Test
    void set_all_over_500_characters_reloads_nothing() throws Exception {
        assertEquals(Map.of(), characters.writeEach(names, "kimchi", "2"));
        assertEquals(Map.of(), characters.writeEach(names, "radium", "3"));
        settle();
        assertEquals(0, reloads.get(), "the launcher's own writes show already: no reload");
        for (String n : names) {
            assertEquals("2", characters.world(n, "kimchi"), n);
            assertEquals("3", characters.world(n, "radium"), n);
        }
    }

    @Test
    void a_burst_of_changes_from_outside_reloads_a_few_times_not_once_a_file() throws Exception {
        characters.writeEach(names, "kimchi", "2");
        for (int i = 1; i <= 100; i++) {
            Files.writeString(characters.folder(i % 2 == 0 ? "kimchi" : "radium").resolve("Stress" + i + ".properties"),
                    "world=3\n");
        }
        Files.delete(characters.folder("kimchi").resolve("Testcopy10.properties"));
        settle();
        int n = reloads.get();
        assertTrue(n >= 1 && n <= 5, "101 changes from outside, in both realms' folders, reloaded " + n + " times");
    }

    @Test
    void a_file_the_launcher_wrote_then_changed_from_outside_reloads() throws Exception {
        characters.writeEach(List.of("Stress1"), "kimchi", "2");
        settle();
        assertEquals(0, reloads.get());
        Files.writeString(characters.file("Stress1", "kimchi"), "world=3\n");
        settle();
        assertEquals(1, reloads.get(), "changed from outside");
        characters.writeEach(List.of("Stress1"), "kimchi", "2");
        settle();
        assertEquals(1, reloads.get(), "written again by the launcher");
    }

    @Test
    void an_edit_in_each_realms_folder_reloads_and_changes_only_that_realm() throws Exception {
        Files.writeString(characters.file("Stress2", "radium"), "world=4\n");
        settle();
        assertEquals(1, reloads.get(), "an edit in radium's folder");
        assertEquals("4", characters.world("Stress2", "radium"));
        assertEquals(Characters.DEFAULT, characters.world("Stress2", "kimchi"), "kimchi's file of the same name untouched");
        Files.writeString(characters.file("Stress2", "kimchi"), "world=5\n");
        settle();
        assertEquals(2, reloads.get(), "an edit in kimchi's folder");
        assertEquals("5", characters.world("Stress2", "kimchi"));
        assertEquals("4", characters.world("Stress2", "radium"));
    }

    @Test
    void a_realm_named_later_is_watched_too() throws Exception {
        realms.add("coleslaw");
        Path f = characters.folder("coleslaw").resolve("Stress1.properties");
        long end = System.nanoTime() + 10_000_000_000L;
        for (int i = 2; reloads.get() == 0 && System.nanoTime() < end; i++) {
            if (Files.isDirectory(f.getParent())) {
                Files.writeString(f, "world=" + i + "\n");
            }
            Thread.sleep(50);
        }
        assertTrue(reloads.get() > 0, "an edit in the new realm's folder reloads");
        assertTrue(Characters.number(characters.world("Stress1", "coleslaw")));
    }

    /** Until the watcher has had time for any burst under way, and the reloads it ran have stopped. */
    private void settle() throws InterruptedException {
        waitStill(reloads::get);
    }

    private static void waitStill(IntSupplier count) throws InterruptedException {
        int was;
        do {
            was = count.getAsInt();
            Thread.sleep(SETTLED_MS);
        } while (count.getAsInt() != was);
    }
}
