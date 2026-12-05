package fastrsc.gradle;

import java.io.File;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.gradle.api.Action;
import org.gradle.api.InvalidUserDataException;
import org.gradle.api.Task;
import org.gradle.api.tasks.TaskInputFilePropertyBuilder;
import org.gradle.process.CommandLineArgumentProvider;
import org.gradle.process.JavaForkOptions;

/**
 * What the tests read from outside the checkout (README.md, "Building"): each a file or directory a Gradle property names
 * ({@code -P<key>=<path>}), else its default under the home directory, the lab's own place for it, which a check's runner
 * gets as tools/checks/inputs.tsv says (docs/checks.md). The JVM gets it as {@code -D<key>=<absolute path>}, and the test reads it through the
 * test-inputs module's {@code TestInputs}, which fails the test when there is nothing there, or with {@code -Pfastrsc.public}
 * skips it and has the build list it at its end ({@link TestInputsPlugin}).
 *
 * <p>Its contents are the task's input and its path is not, so a different file is a build cache miss and a copy
 * elsewhere with the same contents a hit.
 */
public final class TestInputs implements CommandLineArgumentProvider {

    /** Each input's default, relative to the home directory. */
    public static final Map<String, String> DEFAULTS = defaults();

    private static Map<String, String> defaults() {
        Map<String, String> d = new LinkedHashMap<>();
        // The data root the world-booting suites of server, content-api, harness and backbone boot (the root build).
        d.put("fastrsc.dataRoot", "projects/openrsc/fastrsc-data/scratch/dataroot/root");
        // Upstream 273e630b6 with the harness's patches, all off live: the corpora's embedded jar.
        d.put("server.referenceJar", "projects/openrsc/fastrsc-corpus/jars/b62470c93.jar");
        d.put("world.referenceJar", "projects/openrsc/fastrsc-corpus/jars/b62470c93.jar");
        // The reference jar whose data root the content's command-order table was made on (PluginOrderTest).
        d.put("content.referenceJar", "projects/openrsc/fastrsc-corpus/jars/6698c15ee.jar");
        // Upstream's server directory (its conf/server: fonts, word lists, the world confs), at 273e630b6.
        d.put("server.upstreamServer", "projects/openrsc/openrsc-upstream/server");
        d.put("world.upstreamServer", "projects/openrsc/openrsc-upstream/server");
        d.put("sleepwords.upstreamServer", "projects/openrsc/openrsc-upstream/server");
        // The reference's database schema, as it creates it at boot.
        d.put("backbone.upstreamDatabase", "projects/openrsc/fastrsc-reference/server/database");
        // The rscplus archives, the authentic-behaviour oracle (docs/authentic-replays.md).
        d.put("replays.root", "projects/openrsc/authentic-replays");
        // The archived sleep words of the original servers (rsc-captcha-archives).
        d.put("server.sleepwords", "projects/openrsc/rsc-captcha-archives/rscplus-replay-sleepwords");
        d.put("sleepwords.archive", "projects/openrsc/rsc-captcha-archives/rscplus-replay-sleepwords");
        // The bot's bundled dictionary of the archive's sleep words (headless-bot-java).
        d.put("sleepwords.botDictionary", "projects/openrsc/headless-bot-java/core/src/main/resources/sleep/words.json");
        return Map.copyOf(d);
    }

    private final String key;
    private final File path;

    private TestInputs(String key, File path) {
        this.key = key;
        this.path = path;
    }

    /** Declares on {@code task} the input {@code key}, at the path its property names, else its default (DEFAULTS). */
    public static <T extends Task & JavaForkOptions> void declare(T task, String key, Action<TaskInputFilePropertyBuilder> normalize) {
        String home = System.getProperty("user.home");
        String fallback = DEFAULTS.get(key);
        if (fallback == null) {
            throw new InvalidUserDataException("no default for the test input " + key + " (buildSrc's TestInputs)");
        }
        declare(task, key, new File(home, fallback), normalize);
    }

    /**
     * Declares on {@code task}, under {@code key}, the path the property names, else {@code fallback}, normalized by
     * {@code normalize}. A named path where there is nothing fails the task as it starts, so after the tasks it depends on
     * or runs after, which may make it: in both modes, since whoever named it meant it. A fallback that is missing fails
     * (or, in the public mode, skips) only the tests that read it.
     */
    public static <T extends Task & JavaForkOptions> void declare(T task, String key, File fallback,
            Action<TaskInputFilePropertyBuilder> normalize) {
        String named = task.getProject().getProviders().gradleProperty(key).getOrNull();
        File path = named != null ? task.getProject().file(named) : fallback;
        normalize.execute(task.getInputs().files(path).withPropertyName(key));
        task.getJvmArgumentProviders().add(new TestInputs(key, path));
        if (named != null) {
            task.doFirst(new MustExist(key, path));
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
                        + " (a check's runner has a path outside the checkout only at an input's default, tools/checks/inputs.tsv)");
            }
        }
    }
}
