package fastrsc.gradle;

import java.io.File;
import java.util.List;
import org.gradle.api.Action;
import org.gradle.api.InvalidUserDataException;
import org.gradle.api.Task;
import org.gradle.api.tasks.TaskInputFilePropertyBuilder;
import org.gradle.process.CommandLineArgumentProvider;
import org.gradle.process.JavaForkOptions;

/**
 * A file or directory a JVM reads, named by a Gradle property and handed to the JVM as {@code -D<key>=<absolute path>}.
 * Its contents are the task's input and its path is not, so a different file is a build cache miss and a copy elsewhere
 * with the same contents a hit.
 */
public final class PathProperty implements CommandLineArgumentProvider {

    private final String key;
    private final File path;

    private PathProperty(String key, File path) {
        this.key = key;
        this.path = path;
    }

    /**
     * Declares on {@code task}, under {@code key}, the path the property names, else {@code fallback}, normalized by
     * {@code normalize}. A named path where there is nothing fails the task as it starts, so after the tasks it depends on
     * or runs after, which may make it: a data root a builder was not sent is an error, not a suite skipped. A fallback
     * may be absent, a missing file then the input, and the tests that need it skip; with neither, nothing is passed.
     */
    public static <T extends Task & JavaForkOptions> void declare(T task, String key, File named, File fallback,
            Action<TaskInputFilePropertyBuilder> normalize) {
        File path = named != null ? named : fallback;
        if (path == null) {
            return;
        }
        normalize.execute(task.getInputs().files(path).withPropertyName(key));
        task.getJvmArgumentProviders().add(new PathProperty(key, path));
        if (named != null) {
            task.doFirst(new MustExist(key, named));
        }
    }

    @Override
    public Iterable<String> asArguments() {
        return List.of("-D" + key + "=" + path.getAbsolutePath());
    }

    private static final class MustExist implements Action<Task> {

        private final String key;
        private final File path;

        MustExist(String key, File path) {
            this.key = key;
            this.path = path;
        }

        @Override
        public void execute(Task task) {
            if (!path.exists()) {
                throw new InvalidUserDataException("-P" + key + " names " + path.getAbsolutePath() + ", where there is nothing"
                        + " (a path outside the checkout reaches a build-pool builder only in BUILD_POOL_SHIP or .pool-ship)");
            }
        }
    }
}
