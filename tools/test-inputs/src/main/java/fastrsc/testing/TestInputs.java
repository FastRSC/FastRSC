package fastrsc.testing;

import java.nio.file.Files;
import java.nio.file.Path;
import org.opentest4j.AssertionFailedError;

/**
 * The files and directories outside the checkout that a test reads, each named by a key the build hands the test JVM as
 * {@code -D<key>=<path>}: the path given with {@code -P<key>}, else the input's default (buildSrc's TestInputs, README.md
 * "Building"). One that is missing fails the test, naming it; with {@code -Pfastrsc.public} (GitHub's CI, a clone without
 * the lab's data) it skips the test instead, and the build lists it at its end ({@link MissingInputsListener}).
 */
public final class TestInputs {

    private TestInputs() {}

    /** The data root the world-booting suites read. */
    public static Path dataRoot() {
        return dir("fastrsc.dataRoot");
    }

    /** The directory {@code key} names. */
    public static Path dir(String key) {
        Path p = path(key);
        if (!Files.isDirectory(p)) {
            missing(key, Files.exists(p) ? p + " is not a directory" : "nothing at " + p);
        }
        return p;
    }

    /** The file {@code key} names. */
    public static Path file(String key) {
        Path p = path(key);
        if (!Files.isRegularFile(p)) {
            missing(key, Files.exists(p) ? p + " is not a file" : "nothing at " + p);
        }
        return p;
    }

    /** {@code within}, under the directory {@code key} names: a file there that the test needs. */
    public static Path file(String key, String within) {
        Path dir = dir(key);
        Path p = dir.resolve(within);
        if (!Files.isRegularFile(p)) {
            missing(key, "no " + within + " in " + dir);
        }
        return p;
    }

    /** {@code within}, under the directory {@code key} names: a directory there that the test needs. */
    public static Path dir(String key, String within) {
        Path dir = dir(key);
        Path p = dir.resolve(within);
        if (!Files.isDirectory(p)) {
            missing(key, "no " + within + "/ in " + dir);
        }
        return p;
    }

    /**
     * An input that is not a path the build names, such as a program on the {@code PATH}: {@code present}, or the test
     * fails (or skips, in the public mode) with {@code what} and {@code how} to provide it.
     */
    public static void require(String what, boolean present, String how) {
        if (!present) {
            fail(what, how);
        }
    }

    /** Whether the build runs in the public mode, {@code -Pfastrsc.public}. */
    public static boolean publicMode() {
        return Boolean.getBoolean("fastrsc.public");
    }

    private static Path path(String key) {
        String p = System.getProperty(key);
        if (p == null || p.isEmpty()) {
            fail(key, "the build passes -D" + key + " to the tests it runs; run them through Gradle");
        }
        return Path.of(p);
    }

    private static void missing(String key, String detail) {
        fail(key, detail + ": give -P" + key + "=<path> (README.md, \"Building\")");
    }

    private static void fail(String input, String detail) {
        String message = "missing input " + input + ": " + detail;
        if (publicMode()) {
            throw new MissingInput(input, message);
        }
        throw new AssertionFailedError(message + ", or -Pfastrsc.public to skip what needs it");
    }
}
