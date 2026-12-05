package fastrsc.testing;

import java.nio.file.Files;
import java.nio.file.Path;
import org.opentest4j.AssertionFailedError;

/**
 * The files and directories outside the checkout that a test reads, each named by a key the build hands the test JVM as
 * {@code -D<key>=<path>}: the path given with {@code -P<key>}, else the input's default (buildSrc's TestInputs, README.md
 * "Building"), else none ({@code -D<key>=}). One that is missing fails the test, naming it; with
 * {@code -Pfastrsc.public} (GitHub's CI, a clone without the lab's data) it skips the test instead, and the build lists
 * it at its end ({@link MissingInputsListener}).
 *
 * <p>An input within the checkout ({@code -D<key>.inCheckout=true}, the design notes) may be there in part, a published
 * snapshot holding a stand-in where the lab has the files: it is judged by the files the test reads in it
 * ({@link #file(String, String)}, {@link #dir(String, String)}), and {@link #dir(String)} refuses it.
 */
public final class TestInputs {

    private TestInputs() {}

    /** The data root the world-booting suites read. */
    public static Path dataRoot() {
        return dir("fastrsc.dataRoot");
    }

    /** The directory {@code key} names, read as a whole: not one within the checkout. */
    public static Path dir(String key) {
        if (Boolean.getBoolean(key + ".inCheckout")) {
            throw new IllegalStateException(key + " is within the checkout, where a published snapshot has it in part: read"
                    + " what the test needs in it with TestInputs.file(key, within) or dir(key, within)");
        }
        return directory(key);
    }

    private static Path directory(String key) {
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
        Path dir = directory(key);
        Path p = dir.resolve(within);
        if (!Files.isRegularFile(p)) {
            missing(key, "no " + within + " in " + dir);
        }
        return p;
    }

    /** {@code within}, under the directory {@code key} names: a directory there that the test needs. */
    public static Path dir(String key, String within) {
        Path dir = directory(key);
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
        if (p == null) {
            fail(key, "the build passes -D" + key + " to the tests it runs; run them through Gradle");
        }
        if (p.isEmpty()) {
            missing(key, "no path given");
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
