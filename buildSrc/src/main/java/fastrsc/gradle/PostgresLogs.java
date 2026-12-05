package fastrsc.gradle;

import java.io.File;
import java.util.List;
import org.gradle.api.Action;
import org.gradle.api.Task;
import org.gradle.api.tasks.OutputDirectory;
import org.gradle.api.tasks.testing.Test;
import org.gradle.process.CommandLineArgumentProvider;

/**
 * Where a test task's embedded Postgres servers write their logs, {@code -Dfastrsc.postgresLogs}
 * ({@code PostgresPort.start}): {@code build/reports/postgres/<task>}, one file per server, which a check's runner sends
 * back with the other reports. An earlier run's logs are gone before the tests run again.
 */
public final class PostgresLogs implements CommandLineArgumentProvider {

    private final File dir;

    private PostgresLogs(File dir) {
        this.dir = dir;
    }

    public static void declare(Test test) {
        File dir = test.getProject().getLayout().getBuildDirectory().dir("reports/postgres/" + test.getName()).get().getAsFile();
        test.getJvmArgumentProviders().add(new PostgresLogs(dir));
        test.doFirst(new Clear(dir));
    }

    @OutputDirectory
    public File getDir() {
        return dir;
    }

    @Override
    public Iterable<String> asArguments() {
        return List.of("-Dfastrsc.postgresLogs=" + dir.getAbsolutePath());
    }

    private static final class Clear implements Action<Task> {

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
