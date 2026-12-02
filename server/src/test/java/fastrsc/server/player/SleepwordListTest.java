package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * An operator's sleep word list and the {@code sleepword_} keys, each checked at the boot. A list of the operator's is
 * a deliberate deviation (design §2, D-sleepword-words).
 */
class SleepwordListTest {

    private static Path write(Path dir, String text) throws IOException {
        Path f = dir.resolve("words.txt");
        Files.writeString(f, text, StandardCharsets.UTF_8);
        return f;
    }

    private static String refusal(Path dir, String text) throws IOException {
        Path f = write(dir, text);
        return assertThrows(ConfigException.class, () -> SleepwordList.read(f)).getMessage();
    }

    @Test
    void aListIsItsWordsInLowerCaseInItsOrder(@TempDir Path dir) throws IOException {
        assertEquals(List.of("salmon", "cargo", "lad"), SleepwordList.read(write(dir, "salmon\r\nCargo\nLAD\n")));
        assertEquals(List.of("abcdefghijkl"), SleepwordList.read(write(dir, "abcdefghijkl")));
    }

    @Test
    void whatIsNotAWordListIsRefusedNamingItsLine(@TempDir Path dir) throws IOException {
        assertTrue(refusal(dir, "").contains("no words"));
        assertTrue(refusal(dir, "\n").contains("line 1 is blank"));
        assertTrue(refusal(dir, "apple\n\npear\n").contains("line 2 is blank"));
        assertTrue(refusal(dir, "apple\nno way\n").contains("line 2 is \"no way\""));
        assertTrue(refusal(dir, "apple\nsleep_x\n").contains("line 2"));
        assertTrue(refusal(dir, "café\n").contains("line 1"));
        assertTrue(refusal(dir, "ab\n").contains("3 to 12 letters"));
        assertTrue(refusal(dir, "abcdefghijklm\n").contains("line 1"));
        assertTrue(refusal(dir, "apple\npear\nApple\n").contains("line 3 repeats \"apple\" of line 1"));
        assertTrue(refusal(dir, "tab\there\n").contains("\\x09"));
        Path bytes = dir.resolve("latin1.txt");
        Files.write(bytes, new byte[] {'a', 'b', (byte) 0xe9, '\n'});
        assertTrue(assertThrows(ConfigException.class, () -> SleepwordList.read(bytes)).getMessage().contains("not UTF-8"));
        assertTrue(assertThrows(ConfigException.class, () -> SleepwordList.read(dir.resolve("none"))).getMessage().contains("not a file"));
        StringBuilder many = new StringBuilder();
        for (int i = 0; i <= SleepwordList.MOST; i++) {
            many.append(word(i)).append('\n');
        }
        assertTrue(refusal(dir, many.toString()).contains("more than"));
    }

    /** Upstream's own list passes, so an operator may name it. */
    @Test
    void upstreamsWordsListIsAWordList() {
        Path list = Path.of(System.getProperty("user.home"), "projects", "openrsc", "openrsc-upstream", "server", "conf", "server", "words.list");
        Assumptions.assumeTrue(Files.isRegularFile(list), "no upstream checkout");
        assertEquals(6562, SleepwordList.read(list).size(), "6,562 words, the last line without a newline");
    }

    @Test
    void theKeysUnsetAreUpstreams() {
        assertEquals(SleepwordSettings.UPSTREAM, SleepwordSettings.read(ConfSettings.empty()));
        assertEquals(SleepwordSettings.UPSTREAM, SleepwordSettings.read(ConfSettings.empty().override(Map.of("sleepword_strategy", "Colourful",
                "sleepword_authentic_strategy", "asleep"))));
    }

    @Test
    void theKeysAreReadAndABadOneRefused(@TempDir Path root) throws IOException {
        SleepwordSettings s = SleepwordSettings.read(ConfSettings.empty().override(Map.of("sleepword_strategy", "noisy",
                "sleepword_authentic_strategy", "PLAIN", "sleepword_words", "lists/w.txt", "sleepword_check_generated", "true",
                "sleepword_cache", "/var/cache/sleep", "sleepword_cache_variants", "3", "sleepword_cache_files", "500")));
        assertEquals(new SleepwordSettings(Optional.of("noisy"), Optional.of("plain"), Optional.of("lists/w.txt"), true,
                Optional.of("/var/cache/sleep"), 3, 500, SleepwordSettings.INTERVAL_TICKS), s);
        assertEquals(root.resolve("lists/w.txt"), s.wordsFile(root));
        assertEquals(Path.of("/var/cache/sleep"), s.cacheDir(root));
        assertEquals(root.resolve("conf/server/words.list"), SleepwordSettings.UPSTREAM.wordsFile(root));

        for (Map<String, String> bad : List.of(Map.of("sleepword_strategy", "asleep"), Map.of("sleepword_authentic_strategy", "colourful"),
                Map.of("sleepword_authentic_strategy", "wavy"), Map.of("sleepword_cache_variants", "0"),
                Map.of("sleepword_cache_variants", "65"), Map.of("sleepword_cache_files", "0"), Map.of("sleepword_cache_files", "many"),
                Map.of("sleepword_check_generated", "yes"), Map.of("sleepword_interval_ticks", "-1"))) {
            assertThrows(ConfigException.class, () -> SleepwordSettings.read(ConfSettings.empty().override(bad)), bad.toString());
        }
        assertTrue(assertThrows(ConfigException.class, () -> SleepwordSettings.read(ConfSettings.empty().override(Map.of(
                "sleepword_authentic_strategy", "colourful")))).getMessage().contains("white letters"));
    }

    /**
     * What the live check and the boot refuse, the first exiting 2 (backbone Main): a list that is not one, a cache the
     * manifest would list, one that cannot be made, one on a world with the test capability.
     */
    @Test
    void theCheckReadsTheListAndKeepsTheCacheOutOfConf(@TempDir Path root) throws IOException {
        Files.createDirectories(root.resolve("conf/server"));
        Files.writeString(root.resolve("w.txt"), "salmon\nsalmon\n");
        SleepwordSettings repeated = SleepwordSettings.read(ConfSettings.empty().override(Map.of("sleepword_words", "w.txt")));
        assertThrows(ConfigException.class, () -> repeated.check(root, false));
        Files.writeString(root.resolve("w.txt"), "salmon\ncargo\n");
        repeated.check(root, false);
        SleepwordSettings inConf = SleepwordSettings.read(ConfSettings.empty().override(Map.of("sleepword_cache", "conf/server/data/cache")));
        assertTrue(assertThrows(ConfigException.class, () -> inConf.check(root, false)).getMessage().contains("manifest"));
        SleepwordSettings elsewhere = SleepwordSettings.read(ConfSettings.empty().override(Map.of("sleepword_cache", "sleepword-cache")));
        elsewhere.check(root, false);
        assertTrue(assertThrows(ConfigException.class, () -> elsewhere.check(root, true)).getMessage().contains("test_capability"));
        Files.writeString(root.resolve("a-file"), "x");
        SleepwordSettings underAFile = SleepwordSettings.read(ConfSettings.empty().override(Map.of("sleepword_cache", "a-file/cache")));
        assertThrows(ConfigException.class, () -> underAFile.check(root, false));
        // Upstream's list is never read by the check: a missing words.list is upstream's empty list.
        SleepwordSettings.UPSTREAM.check(root, true);
    }

    private static String word(int i) {
        StringBuilder b = new StringBuilder();
        for (int n = i + 26 * 26; n > 0; n /= 26) {
            b.append((char) ('a' + n % 26));
        }
        return b.toString();
    }
}
