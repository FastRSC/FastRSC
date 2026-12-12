package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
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

/** Sleep words with no picture painted make {@link Captcha}'s every draw. Needs {@code -Dfastrsc.dataRoot}. */
class UnpaintedSleepWordsTest {

    private static final Map<String, String> NO_PRERENDERED = Map.of("load_prerendered_sleepwords", "false",
            "load_special_prerendered_sleepwords", "false");

    private static Player player(GameWorld world, String name, int pid, int version) {
        Player p = TestWorld.player(world, name, pid, 120, 648);
        p.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        return p;
    }

    /** Words for sleepers of both clients, across a key change: the same words, draws and next draw as Captcha's. */
    @Test
    void everyDrawIsCaptchas() throws IOException {
        GameWorld painted = TestWorld.of("uranium.conf", NO_PRERENDERED);
        GameWorld unpainted = TestWorld.of("uranium.conf", NO_PRERENDERED);
        Captcha captcha = new Captcha(painted, TestWorld.dataRoot(), SleepwordSettings.UPSTREAM);
        captcha.renderOn(Runnable::run);
        SleepWords blank = new UnpaintedSleepWords(unpainted, TestWorld.dataRoot(), SleepwordSettings.UPSTREAM);
        int[] versions = {10009, 235, 10009, 10009, 235, 10009};
        for (int n = 0; n < versions.length; n++) {
            if (n == 3) {
                painted.streams.seed(77);
                unpainted.streams.seed(77);
            }
            Player a = player(painted, "sleeper" + n, n + 1, versions[n]);
            Player b = player(unpainted, "sleeper" + n, n + 1, versions[n]);
            byte[] picture = captcha.generate(a);
            byte[] none = blank.generate(b);
            assertEquals(a.sleepword, b.sleepword, "sleeper " + n);
            assertEquals(painted.streams.draws(), unpainted.streams.draws(), "sleeper " + n);
            if (versions[n] == 235) {
                assertArrayEquals(picture, none);
            } else {
                BufferedImage image = ImageIO.read(new ByteArrayInputStream(none));
                assertEquals(245, image.getWidth());
                assertEquals(40, image.getHeight());
            }
        }
        assertEquals(painted.streams.stream("sleepword", 99).nextInt(), unpainted.streams.stream("sleepword", 99).nextInt());
        assertEquals(painted.streams.once("captcha-font", 0).nextInt(), unpainted.streams.once("captcha-font", 0).nextInt());
        assertEquals(List.of(), blank.prerendered());
    }

    /** What only a painting platform makes is refused as the world boots. */
    @Test
    void picturesAreRefused(@TempDir Path root) throws IOException {
        GameWorld world = TestWorld.of("uranium.conf", NO_PRERENDERED);
        for (String key : List.of("sleepword_strategy=plain", "sleepword_authentic_strategy=noisy", "sleepword_cache=cache")) {
            String[] kv = key.split("=");
            SleepwordSettings s = SleepwordSettings.read(ConfSettings.empty().override(Map.of(kv[0], kv[1])));
            assertThrows(ConfigException.class, () -> new UnpaintedSleepWords(world, TestWorld.dataRoot(), s), key);
        }
        Path images = Files.createDirectories(root.resolve("conf/server/data/sleepwords"));
        Files.write(images.resolve("word.png"), new byte[1]);
        GameWorld loads = TestWorld.of("uranium.conf", Map.of("load_prerendered_sleepwords", "true"));
        assertThrows(ConfigException.class, () -> new UnpaintedSleepWords(loads, root, SleepwordSettings.UPSTREAM));
        new UnpaintedSleepWords(world, root, SleepwordSettings.UPSTREAM);
    }
}
