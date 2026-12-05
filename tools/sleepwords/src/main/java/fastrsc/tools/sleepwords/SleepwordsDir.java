package fastrsc.tools.sleepwords;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.stream.Stream;

/**
 * The directory the tools write a set of prerendered sleep words into: a data root's {@code conf/server/data/sleepwords/}
 * (CaptchaGenerator.java:95), from which {@code DataRootTool --sleepwords} takes them.
 */
final class SleepwordsDir {

    private SleepwordsDir() {}

    /** {@code dataRoot}'s sleep word directory, where it is once its links are followed, whether or not it exists yet. */
    static Path of(Path dataRoot) throws IOException {
        return real(dataRoot.resolve("conf").resolve("server").resolve("data").resolve("sleepwords"));
    }

    /** Makes {@code dir} if it is missing; refuses one that holds anything. */
    static void makeEmpty(Path dir) throws IOException {
        Files.createDirectories(dir);
        try (Stream<Path> existing = Files.list(dir)) {
            if (existing.findAny().isPresent()) {
                throw new IllegalArgumentException(dir + " is not empty");
            }
        }
    }

    /** Where {@code path} is once its links are followed, whether or not all of it exists yet. */
    static Path real(Path path) throws IOException {
        Path absolute = path.toAbsolutePath().normalize();
        Path existing = absolute;
        while (!Files.exists(existing)) {
            existing = existing.getParent();
        }
        return existing.toRealPath().resolve(existing.relativize(absolute));
    }
}
