package fastrsc.testing;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.opentest4j.AssertionFailedError;

class TestInputsTest {

    private static final String KEY = "fastrsc.testInputsTest";

    private final String mode = System.getProperty("fastrsc.public");

    @AfterEach
    void restore() {
        System.clearProperty(KEY);
        System.clearProperty(KEY + ".inCheckout");
        if (mode == null) {
            System.clearProperty("fastrsc.public");
        } else {
            System.setProperty("fastrsc.public", mode);
        }
    }

    @Test
    void anInputThatIsThereIsItsPath(@TempDir Path dir) throws Exception {
        System.setProperty(KEY, dir.toString());
        assertEquals(dir, TestInputs.dir(KEY));
        Files.writeString(dir.resolve("a.txt"), "a");
        assertEquals(dir.resolve("a.txt"), TestInputs.file(KEY, "a.txt"));
    }

    @Test
    void aMissingInputFailsTheTestNamingItAndHowToGiveIt(@TempDir Path dir) {
        System.setProperty("fastrsc.public", "false");
        System.setProperty(KEY, dir.resolve("gone").toString());
        AssertionFailedError e = assertThrows(AssertionFailedError.class, () -> TestInputs.dir(KEY));
        assertTrue(e.getMessage().startsWith("missing input " + KEY + ": nothing at " + dir.resolve("gone")), e.getMessage());
        assertTrue(e.getMessage().contains("-P" + KEY + "=<path>"), e.getMessage());
        System.setProperty(KEY, dir.toString());
        e = assertThrows(AssertionFailedError.class, () -> TestInputs.file(KEY));
        assertTrue(e.getMessage().contains("is not a file"), e.getMessage());
        e = assertThrows(AssertionFailedError.class, () -> TestInputs.dir(KEY, "sub"));
        assertTrue(e.getMessage().contains("no sub/ in " + dir), e.getMessage());
    }

    @Test
    void anUnsetInputFailsTooAsOnlyAGradleRunSetsIt() {
        System.setProperty("fastrsc.public", "false");
        AssertionFailedError e = assertThrows(AssertionFailedError.class, () -> TestInputs.dir(KEY));
        assertTrue(e.getMessage().contains("run them through Gradle"), e.getMessage());
    }

    @Test
    void anInputWithNoPathGivenFailsAskingForOne() {
        System.setProperty("fastrsc.public", "false");
        System.setProperty(KEY, "");
        AssertionFailedError e = assertThrows(AssertionFailedError.class, () -> TestInputs.dir(KEY));
        assertTrue(e.getMessage().startsWith("missing input " + KEY + ": no path given: give -P" + KEY + "=<path>"),
                e.getMessage());
    }

    @Test
    void anInputWithinTheCheckoutIsJudgedByTheFilesReadInIt(@TempDir Path dir) throws Exception {
        System.setProperty(KEY, dir.toString());
        System.setProperty(KEY + ".inCheckout", "true");
        Files.writeString(dir.resolve("README.md"), "a stand-in");
        IllegalStateException refused = assertThrows(IllegalStateException.class, () -> TestInputs.dir(KEY));
        assertTrue(refused.getMessage().contains("TestInputs.file(key, within)"), refused.getMessage());
        System.setProperty("fastrsc.public", "true");
        MissingInput skipped = assertThrows(MissingInput.class, () -> TestInputs.file(KEY, "register.tsv"));
        assertEquals(KEY, skipped.input());
        System.setProperty("fastrsc.public", "false");
        AssertionFailedError failed = assertThrows(AssertionFailedError.class, () -> TestInputs.file(KEY, "register.tsv"));
        assertTrue(failed.getMessage().contains("no register.tsv in " + dir), failed.getMessage());
        Files.writeString(dir.resolve("register.tsv"), "a");
        assertEquals(dir.resolve("register.tsv"), TestInputs.file(KEY, "register.tsv"));
    }

    @Test
    void inThePublicModeAMissingInputSkipsTheTest(@TempDir Path dir) {
        System.setProperty("fastrsc.public", "true");
        System.setProperty(KEY, dir.resolve("gone").toString());
        MissingInput e = assertThrows(MissingInput.class, () -> TestInputs.dir(KEY));
        assertEquals(KEY, e.input());
        MissingInput tool = assertThrows(MissingInput.class, () -> TestInputs.require("gpg", false, "install GnuPG"));
        assertEquals("gpg", tool.input());
        TestInputs.require("gpg", true, "install GnuPG");
    }

    @Test
    void theDataRootIsAViewWhoseWorldFilesAreItsOwnAndClearedAfterEachTest(@TempDir Path dir) throws Exception {
        String given = System.getProperty("fastrsc.dataRoot");
        try {
            Path shared = Files.createDirectories(dir.resolve("shared"));
            Files.writeString(shared.resolve("uranium.conf"), "conf");
            Files.writeString(shared.resolve("ipbans.txt"), "10.0.0.1\n");
            System.setProperty("fastrsc.dataRoot", shared.toString());
            Path view = TestInputs.dataRoot();
            assertEquals(view, TestInputs.dataRoot(), "one view a JVM");
            assertEquals("conf", Files.readString(view.resolve("uranium.conf")));
            assertFalse(Files.exists(view.resolve("ipbans.txt")), "the data root's world files are not the view's");
            Files.writeString(view.resolve("ipbans.txt"), "10.0.0.2\n");
            Files.writeString(view.resolve("badwords.txt"), "zork\n");
            assertEquals("10.0.0.1\n", Files.readString(shared.resolve("ipbans.txt")), "a world's write stays in the view");
            assertFalse(Files.exists(shared.resolve("badwords.txt")));
            TestInputs.clearWorldFiles();
            assertFalse(Files.exists(view.resolve("ipbans.txt")));
            assertFalse(Files.exists(view.resolve("badwords.txt")));
            assertTrue(Files.exists(view.resolve("uranium.conf")));
        } finally {
            if (given == null) {
                System.clearProperty("fastrsc.dataRoot");
            } else {
                System.setProperty("fastrsc.dataRoot", given);
            }
        }
    }
}
