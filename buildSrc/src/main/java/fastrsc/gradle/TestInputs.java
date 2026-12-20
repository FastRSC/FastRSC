package fastrsc.gradle;

import java.io.File;
import java.io.IOException;
import java.io.StringReader;
import java.io.UncheckedIOException;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.Set;
import org.gradle.api.Action;
import org.gradle.api.InvalidUserDataException;
import org.gradle.api.Project;
import org.gradle.api.Task;
import org.gradle.api.tasks.PathSensitivity;
import org.gradle.api.tasks.TaskInputFilePropertyBuilder;
import org.gradle.process.CommandLineArgumentProvider;
import org.gradle.process.JavaForkOptions;

/**
 * What the tests read from outside the checkout (BUILDING.md): each a file or directory a Gradle property names
 * ({@code -P<key>=<path>}), else the path {@value #DEFAULTS_FILE} gives it under the home directory, which only the
 * maintainers' repository has, and a check's runner gets as its inputs table says. With neither, the input is missing.
 * The JVM gets it as {@code -D<key>=<absolute path>} ({@code -D<key>=} for none), and the test reads it through the
 * test-inputs module's {@code TestInputs}, which fails the test when there is nothing there, or with {@code -Pfastrsc.public}
 * skips it and has the build list it at its end ({@link TestInputsPlugin}).
 *
 * <p>Its contents are the task's input and its path is not, so a different file is a build cache miss and a copy
 * elsewhere with the same contents a hit.
 *
 * <p>An input within the checkout (the design notes, {@code docs/}) may be there in part: a published snapshot leaves the
 * directory's files out and puts a stand-in in their place. The JVM gets {@code -D<key>.inCheckout=true} for it, and the
 * test-inputs module's {@code TestInputs} then judges it only by the files the test reads in it, never by the directory.
 */
public final class TestInputs implements CommandLineArgumentProvider {

    /** The maintainers' paths, by key, relative to the home directory: {@code key=path} lines. */
    public static final String DEFAULTS_FILE = "ops/test-inputs.properties";

    /** Each input the build declares. */
    public static final Set<String> KEYS = Set.of(
            // The data root the world-booting suites of server, content-api, harness and backbone boot (the root build).
            "fastrsc.dataRoot",
            // Upstream 273e630b6 with the harness's patches, all off live: the corpora's embedded jar.
            "server.referenceJar", "world.referenceJar",
            // The reference jar whose data root the content's command-order table was made on (PluginOrderTest).
            "content.referenceJar",
            // Upstream's server directory (its conf/server: fonts, word lists, the world confs), at 273e630b6.
            "server.upstreamServer", "world.upstreamServer", "sleepwords.upstreamServer",
            // The reference's database schema, as it creates it at boot.
            "backbone.upstreamDatabase",
            // The rscplus archives, the authentic-behaviour oracle.
            "replays.root",
            // The archived sleep words of the original servers (rsc-captcha-archives).
            "server.sleepwords", "sleepwords.archive",
            // The bot's bundled dictionary of the archive's sleep words (headless-bot-java).
            "sleepwords.botDictionary",
            // A deployment's own data root, its realm confs in it, which web's mapBake bakes the realms' maps from.
            "deploy.dataRoot",
            // Recordings and the data roots they were recorded on, which the WebAssembly world's determinism check plays.
            "sandbox.recordings");

    /** {@value #DEFAULTS_FILE} of {@code project}'s checkout: none where it has no such file. */
    public static Map<String, String> defaults(Project project) {
        String text = project.getProviders()
                .fileContents(project.getRootProject().getLayout().getProjectDirectory().file(DEFAULTS_FILE))
                .getAsText().getOrNull();
        if (text == null) {
            return Map.of();
        }
        Properties p = new Properties();
        try {
            p.load(new StringReader(text));
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        Map<String, String> out = new LinkedHashMap<>();
        for (String k : p.stringPropertyNames()) {
            if (!KEYS.contains(k)) {
                throw new InvalidUserDataException(DEFAULTS_FILE + " names " + k + ", no test input of buildSrc's TestInputs");
            }
            out.put(k, p.getProperty(k));
        }
        return out;
    }

    private final String key;
    private final File path;
    private final boolean inCheckout;

    private TestInputs(String key, File path, boolean inCheckout) {
        this.key = key;
        this.path = path;
        this.inCheckout = inCheckout;
    }

    /** Declares on {@code task} the input {@code key}, at the path its property names, else its default ({@link #defaults}). */
    public static <T extends Task & JavaForkOptions> void declare(T task, String key, Action<TaskInputFilePropertyBuilder> normalize) {
        declare(task, key, fallback(task.getProject(), key), normalize);
    }

    /** Whether the build takes a missing input in the public mode, {@code -Pfastrsc.public} ({@link TestInputsPlugin}). */
    public static boolean publicMode(Project project) {
        String mode = project.getProviders().gradleProperty("fastrsc.public").getOrNull();
        return mode != null && !mode.equals("false");
    }

    /** The path {@code declare} gives {@code key}: the one its property names, else its default; {@code null} for neither. */
    public static File path(Project project, String key) {
        String named = project.getProviders().gradleProperty(key).getOrNull();
        return named != null ? project.file(named) : fallback(project, key);
    }

    private static File fallback(Project project, String key) {
        if (!KEYS.contains(key)) {
            throw new InvalidUserDataException("no test input " + key + " (buildSrc's TestInputs)");
        }
        String fallback = defaults(project).get(key);
        return fallback == null ? null : new File(System.getProperty("user.home"), fallback);
    }

    /**
     * Declares on {@code task}, under {@code key}, the path the property names, else {@code fallback}, normalized by
     * {@code normalize}. A named path where there is nothing fails the task as it starts, so after the tasks it depends on
     * or runs after, which may make it: in both modes, since whoever named it meant it. A fallback that is missing, or
     * none ({@code null}), fails (or, in the public mode, skips) only the tests that read it.
     */
    public static <T extends Task & JavaForkOptions> void declare(T task, String key, File fallback,
            Action<TaskInputFilePropertyBuilder> normalize) {
        String named = task.getProject().getProviders().gradleProperty(key).getOrNull();
        File path = named != null ? task.getProject().file(named) : fallback;
        normalize.execute(task.getInputs().files(path == null ? List.of() : List.of(path)).withPropertyName(key));
        boolean inCheckout = path != null
                && path.toPath().toAbsolutePath().normalize().startsWith(task.getProject().getRootDir().toPath().toAbsolutePath());
        task.getJvmArgumentProviders().add(new TestInputs(key, path, inCheckout));
        if (named != null) {
            task.doFirst(new MustExist(key, path));
        }
    }

    /**
     * Gives {@code task}'s JVM {@code key}, a directory of the checkout, as {@code declare} does, without declaring the
     * directory an input: the files its tests read in it are named in gradle/test-reads.tsv, which the root build
     * declares on each of the project's test tasks. So a change to another file of the directory (a note of docs/)
     * neither misses the build cache nor reaches the project's tests (gh-check's selection, tools/checks/checks.py).
     * A directory the property names instead is declared whole, as {@code declare} declares it.
     */
    public static <T extends Task & JavaForkOptions> void within(T task, String key, File dir) {
        if (task.getProject().getProviders().gradleProperty(key).isPresent()) {
            declare(task, key, dir, n -> n.withPathSensitivity(PathSensitivity.RELATIVE));
        } else {
            task.getJvmArgumentProviders().add(new TestInputs(key, dir, true));
        }
    }

    @Override
    public Iterable<String> asArguments() {
        String at = "-D" + key + "=" + (path == null ? "" : path.getAbsolutePath());
        return inCheckout ? List.of(at, "-D" + key + ".inCheckout=true") : List.of(at);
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
                        + " (a check's runner has a path outside the checkout only at an input's default)");
            }
        }
    }
}
