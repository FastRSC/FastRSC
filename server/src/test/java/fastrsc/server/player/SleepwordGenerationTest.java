package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.world.config.ConfSettings;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A world's generated sleep words under the {@code sleepword_} keys, with no prerendered word loaded. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class SleepwordGenerationTest {

    private static final Map<String, String> NO_PRERENDERED = Map.of("load_prerendered_sleepwords", "false",
            "load_special_prerendered_sleepwords", "false");

    private static GameWorld world() throws IOException {
        return TestWorld.of("uranium.conf", NO_PRERENDERED);
    }

    private static Sleep sleep(GameWorld world, Map<String, String> keys) {
        Sleep s = new Sleep(world, TestWorld.dataRoot(), List.of(), SleepwordSettings.read(ConfSettings.empty().override(keys)));
        s.captcha().renderOn(Runnable::run);
        return s;
    }

    private static int next = 1;

    private static Player player(GameWorld world, String name, int version) {
        Player p = TestWorld.player(world, name, next++, 120, 648);
        p.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        return p;
    }

    /** With every key unset a world is upstream's: an authentic client's fixed "asleep", nothing drawn. */
    @Test
    void unsetTheAuthenticClientIsSentUpstreamsAsleep() throws IOException {
        GameWorld world = world();
        Player p = player(world, "sleeper", 235);
        long before = world.streams.draws();
        assertArrayEquals(Captcha.ASLEEP, sleep(world, Map.of()).captcha().generate(p));
        assertEquals("asleep", p.sleepword);
        assertEquals(before, world.streams.draws());
    }

    /**
     * An authentic client is shown a word drawn by the strategy, a deliberate deviation (design §2, D-sleepword-strategies);
     * its image is the run-length one of the picture the custom client would be sent.
     */
    @Test
    void anAuthenticClientIsShownAWordOfTheStrategy() throws IOException {
        List<String> upstream = Files.readAllLines(TestWorld.dataRoot().resolve("conf/server/words.list"));
        for (String strategy : List.of("plain", "noisy")) {
            GameWorld world = world();
            Player p = player(world, "sleeper", 235);
            byte[] rle = sleep(world, Map.of("sleepword_authentic_strategy", strategy)).captcha().generate(p);
            assertTrue(upstream.contains(p.sleepword), p.sleepword);
            assertEquals(rle.length, SleepImage.length(rle));
            int white = 0;
            for (boolean w : SleepImage.decode(rle)) {
                white += w ? 1 : 0;
            }
            assertTrue(white > 150, strategy + ": " + white + " white pixels");

            GameWorld same = world();
            Player custom = player(same, "sleeper", 10009);
            byte[] png = sleep(same, Map.of("sleepword_strategy", strategy)).captcha().generate(custom);
            assertEquals(p.sleepword, custom.sleepword, "the same draws");
            BufferedImage picture = ImageIO.read(new ByteArrayInputStream(png));
            assertEquals(255, picture.getWidth());
            assertArrayEquals(rle, SleepImage.runLength(picture));
        }
    }

    /** A word list of the operator's, a deliberate deviation (design §2, D-sleepword-words), for upstream's colourful picture too. */
    @Test
    void theWordsAreTheOperatorsList(@TempDir Path dir) throws IOException {
        Path list = dir.resolve("words.txt");
        Files.writeString(list, "Salmon\ncargo\ntrout\n");
        for (int n = 0; n < 6; n++) {
            GameWorld world = world();
            Player p = player(world, "sleeper" + n, 10009);
            byte[] png = sleep(world, Map.of("sleepword_words", list.toString())).captcha().generate(p);
            assertTrue(List.of("salmon", "cargo", "trout").contains(p.sleepword), p.sleepword);
            assertEquals(245, ImageIO.read(new ByteArrayInputStream(png)).getWidth(), "upstream's colourful picture");
        }
    }

    /**
     * A generated word's answer is checked with {@code sleepword_check_generated}, a deliberate deviation (design §2, D-sleepword-check);
     * unset, any answer wakes the player, as upstream's (SleepHandler.java:46-50, :64).
     */
    @Test
    void aGeneratedWordIsCheckedOnlyWhenTheKeySaysSo() throws IOException {
        GameWorld world = world();
        Sleep checked = sleep(world, Map.of("sleepword_check_generated", "true", "sleepword_strategy", "plain"));
        Player p = player(world, "sleeper", 10009);
        checked.enterSleep(p);
        String word = p.sleepword;
        checked.sleepWord(p, "notit");
        assertTrue(p.sleeping, "a wrong answer leaves the player asleep");
        checked.sleepWord(p, word.toUpperCase());
        assertFalse(p.sleeping, "the word, in any case, wakes the player");

        Player q = player(world, "other", 235);
        checked.enterSleep(q);
        assertEquals("asleep", q.sleepword);
        checked.sleepWord(q, "notit");
        assertTrue(q.sleeping, "an authentic client's \"asleep\" is checked too");
        checked.sleepWord(q, "asleep");
        assertFalse(q.sleeping);

        Sleep unchecked = sleep(world, Map.of("sleepword_strategy", "plain"));
        Player r = player(world, "third", 10009);
        unchecked.enterSleep(r);
        unchecked.sleepWord(r, "notit");
        assertFalse(r.sleeping, "upstream's: any answer");
    }

    /** The cache keeps each word's pictures, a deliberate deviation (design §2, D-sleepword-cache), upstream's colourful ones too. */
    @Test
    void theCacheKeepsUpstreamsColourfulPictures(@TempDir Path dir) throws IOException {
        Path list = dir.resolve("words.txt");
        Files.writeString(list, "salmon\n");
        Map<String, String> keys = Map.of("sleepword_words", list.toString(), "sleepword_cache", dir.resolve("cache").toString(),
                "sleepword_cache_variants", "2");
        GameWorld world = world();
        Sleep sleep = sleep(world, keys);
        for (int n = 0; n < 5; n++) {
            sleep.captcha().generate(player(world, "sleeper" + n, 10009));
        }
        try (var files = Files.list(dir.resolve("cache").resolve("colourful"))) {
            assertEquals(List.of("sleep_salmon_0.png", "sleep_salmon_1.png"), files.map(f -> f.getFileName().toString()).sorted().toList());
        }
        // An authentic client keeps upstream's "asleep", which nothing caches.
        assertArrayEquals(Captcha.ASLEEP, sleep.captcha().generate(player(world, "authentic", 235)));
    }

    /** A picture the cache paints is upstream's own: the same word and the same bytes as with every key unset. */
    @Test
    void aPicturePaintedForTheCacheIsUpstreamsPicture(@TempDir Path dir) throws IOException {
        GameWorld plain = world();
        Player p = player(plain, "sleeper", 10009);
        byte[] upstream = sleep(plain, Map.of()).captcha().generate(p);
        GameWorld cached = world();
        Player q = player(cached, "sleeper", 10009);
        byte[] painted = sleep(cached, Map.of("sleepword_cache", dir.resolve("cache").toString())).captcha().generate(q);
        assertEquals(p.sleepword, q.sleepword);
        assertArrayEquals(upstream, painted);
    }
}
