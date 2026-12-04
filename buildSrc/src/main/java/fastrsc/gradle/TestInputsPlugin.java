package fastrsc.gradle;

import java.io.File;
import java.util.List;
import javax.inject.Inject;
import org.gradle.api.Action;
import org.gradle.api.Plugin;
import org.gradle.api.Project;
import org.gradle.api.Task;
import org.gradle.api.provider.Provider;
import org.gradle.api.tasks.OutputDirectory;
import org.gradle.api.tasks.testing.Test;
import org.gradle.build.event.BuildEventsListenerRegistry;
import org.gradle.process.CommandLineArgumentProvider;

/**
 * The mode the tests take a missing input in (buildSrc's TestInputs), on every test task of the build. Strict by default:
 * the test that needs it fails. {@code -Pfastrsc.public}, for GitHub's CI and a clone without the lab's data, skips it
 * instead, and the build ends with the list of what was skipped for what ({@link MissingInputsReport}).
 *
 * <p>Each test JVM writes the tests it skipped under {@code build/missing-inputs/<task>}, the task's output, so a result
 * the build cache restores lists them too.
 */
public abstract class TestInputsPlugin implements Plugin<Project> {

    @Inject
    protected abstract BuildEventsListenerRegistry getEventsListenerRegistry();

    @Override
    public void apply(Project root) {
        Provider<String> mode = root.getProviders().gradleProperty("fastrsc.public");
        boolean publicMode = mode.isPresent() && !mode.get().equals("false");
        if (publicMode) {
            Provider<MissingInputsReport> report = root.getGradle().getSharedServices().registerIfAbsent("missingInputs",
                    MissingInputsReport.class, spec -> {
                        for (Project p : root.getAllprojects()) {
                            spec.getParameters().getBuildDirs().put(p.getPath(), p.getLayout().getBuildDirectory().getAsFile());
                        }
                    });
            getEventsListenerRegistry().onTaskCompletion(report);
        }
        root.allprojects(p -> p.getTasks().withType(Test.class).configureEach(test -> {
            test.systemProperty("fastrsc.public", String.valueOf(publicMode));
            File dir = p.getLayout().getBuildDirectory().dir("missing-inputs/" + test.getName()).get().getAsFile();
            test.getJvmArgumentProviders().add(new Records(dir));
            test.doFirst(new Clear(dir));
        }));
    }

    /** Where a test JVM writes the tests it skipped, {@code -Dfastrsc.missingInputs}. */
    static final class Records implements CommandLineArgumentProvider {

        private final File dir;

        Records(File dir) {
            this.dir = dir;
        }

        @OutputDirectory
        public File getDir() {
            return dir;
        }

        @Override
        public Iterable<String> asArguments() {
            return List.of("-Dfastrsc.missingInputs=" + dir.getAbsolutePath());
        }
    }

    /** An earlier run's list, gone before the tests run again. */
    static final class Clear implements Action<Task> {

        private final File dir;

        Clear(File dir) {
            this.dir = dir;
        }

        @Override
        public void execute(Task task) {
            File[] files = dir.listFiles();
            if (files != null) {
                for (File f : files) {
                    if (!f.delete()) {
                        throw new IllegalStateException("could not delete " + f);
                    }
                }
            }
        }
    }
}
