package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.IntSupplier;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The characters' folder watched as the window watches it: Set all over many characters is quick, and the launcher's own
 * writes reload nothing, while a burst of changes from anything else reloads once.
 */
class WatchCharactersTest {

    static final int MANY = 500;
    /** Longer than a burst can last, so a reload due has run. */
    static final long SETTLED_MS = Characters.LONGEST_MS + 500;

    @TempDir
    Path dir;

    Characters characters;
    List<String> names = new ArrayList<>();
    AtomicInteger reloads = new AtomicInteger();
    Thread watcher;

    @BeforeEach
    void watching() throws Exception {
        for (int i = 0; i < MANY; i++) {
            names.add(i < 10 ? "Stress" + i : "Testcopy" + i);
        }
        characters = new Characters(dir.resolve("characters"));
        characters.ensure(names, List.of("kimchi", "radium"));
        watcher = new Thread(() -> {
            try {
                characters.watch(reloads::incrementAndGet);
            } catch (Exception e) {
                // interrupted at the end
            }
        });
        watcher.setDaemon(true);
        watcher.start();
        // Watching once a change from outside is seen.
        long end = System.nanoTime() + 10_000_000_000L;
        while (reloads.get() == 0 && System.nanoTime() < end) {
            Files.writeString(dir.resolve("characters").resolve("Outside.properties"), "kimchi.world=1\n");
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
    void set_all_over_500_characters_is_quick_and_reloads_nothing() throws Exception {
        assertEquals(Map.of(), characters.writeEach(names, "kimchi", "1"), "a first run, warming up");
        long start = System.nanoTime();
        assertEquals(Map.of(), characters.writeEach(names, "kimchi", "2"));
        long ms = (System.nanoTime() - start) / 1_000_000;
        assertTrue(ms < 300, MANY + " characters' worlds written in " + ms + " ms");
        settle();
        assertEquals(0, reloads.get(), "the launcher's own writes show already: no reload");
        for (String n : names) {
            assertEquals("2", characters.world(n, "kimchi"), n);
        }
    }

    @Test
    void a_burst_of_changes_from_outside_reloads_once() throws Exception {
        characters.writeEach(names, "kimchi", "2");
        Path folder = dir.resolve("characters");
        Files.writeString(folder.resolve("Stress1.properties"), "kimchi.world=3\n");
        Files.writeString(folder.resolve("Stress2.properties"), "kimchi.world=3\n");
        Files.delete(folder.resolve("Stress3.properties"));
        settle();
        assertEquals(1, reloads.get(), "one reload for the burst");
    }

    @Test
    void a_file_the_launcher_wrote_then_changed_from_outside_reloads() throws Exception {
        characters.writeEach(List.of("Stress1"), "kimchi", "2");
        settle();
        assertEquals(0, reloads.get());
        Files.writeString(characters.file("Stress1"), "kimchi.world=3\n");
        settle();
        assertEquals(1, reloads.get(), "changed from outside");
        characters.writeEach(List.of("Stress1"), "kimchi", "2");
        settle();
        assertEquals(1, reloads.get(), "written again by the launcher");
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
