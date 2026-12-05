package fastrsc.testing;

import static org.junit.jupiter.api.Assertions.assertEquals;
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
    void inThePublicModeAMissingInputSkipsTheTest(@TempDir Path dir) {
        System.setProperty("fastrsc.public", "true");
        System.setProperty(KEY, dir.resolve("gone").toString());
        MissingInput e = assertThrows(MissingInput.class, () -> TestInputs.dir(KEY));
        assertEquals(KEY, e.input());
        MissingInput tool = assertThrows(MissingInput.class, () -> TestInputs.require("gpg", false, "install GnuPG"));
        assertEquals("gpg", tool.input());
        TestInputs.require("gpg", true, "install GnuPG");
    }
}
