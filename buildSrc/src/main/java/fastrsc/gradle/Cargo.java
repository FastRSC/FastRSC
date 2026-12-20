package fastrsc.gradle;

import java.io.File;
import java.io.IOException;
import java.io.OutputStream;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import org.gradle.api.GradleException;
import org.gradle.api.Task;
import org.gradle.api.file.RegularFile;
import org.gradle.api.provider.Provider;
import org.gradle.api.tasks.Exec;
import org.gradle.api.tasks.PathSensitivity;

/** The repository's one cargo workspace (Cargo.toml at the root), as the inputs of a task that runs cargo in it. */
public final class Cargo {

    private Cargo() {}

    /** The workspace's manifest, its lock, its Rust and its cargo settings: what every crate's build reads. */
    public static void workspace(Task task) {
        File root = task.getProject().getRootDir();
        task.getInputs()
                .files(new File(root, "Cargo.toml"), new File(root, "Cargo.lock"), new File(root, "rust-toolchain.toml"),
                        new File(root, ".cargo/config.toml"))
                .withPropertyName("cargoWorkspace")
                .withPathSensitivity(PathSensitivity.RELATIVE);
    }

    /**
     * A cargo test run whose passing result the build cache keeps, as a Java test task's is: its output, printed and
     * kept in build/cargo-test/&lt;task&gt;.log, is the task's output. The task's inputs must hold everything its tests
     * read (the crates' sources, their path dependencies', the files they open, the workspace's): a result the cache
     * holds never outlives a change to one of them. A failed run is never cached. No {@code upToDateWhen { false }}
     * beside it: Gradle loads no cached result for a task that says so.
     */
    public static void cachedTest(Exec task) {
        Provider<RegularFile> log = task.getProject().getLayout().getBuildDirectory()
                .file("cargo-test/" + task.getName() + ".log");
        task.getOutputs().file(log).withPropertyName("cargoTestLog");
        task.getOutputs().cacheIf("a cargo test's inputs are declared", t -> true);
        task.setIgnoreExitValue(true);
        task.doFirst(t -> {
            File f = log.get().getAsFile();
            try {
                Files.createDirectories(f.getParentFile().toPath());
                OutputStream tee = new Tee(Files.newOutputStream(f.toPath()), System.out);
                ((Exec) t).setStandardOutput(tee);
                ((Exec) t).setErrorOutput(tee);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        });
        task.doLast(t -> {
            Exec exec = (Exec) t;
            try {
                exec.getStandardOutput().close();
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
            int exit = exec.getExecutionResult().get().getExitValue();
            if (exit != 0) {
                log.get().getAsFile().delete();
                throw new GradleException(String.join(" ", exec.getCommandLine()) + " failed with exit " + exit
                        + " (its output above)");
            }
        });
    }

    private static final class Tee extends OutputStream {

        private final OutputStream a;
        private final OutputStream b;

        Tee(OutputStream a, OutputStream b) {
            this.a = a;
            this.b = b;
        }

        @Override
        public synchronized void write(int c) throws IOException {
            a.write(c);
            b.write(c);
        }

        @Override
        public synchronized void write(byte[] buf, int off, int len) throws IOException {
            a.write(buf, off, len);
            b.write(buf, off, len);
        }

        @Override
        public synchronized void flush() throws IOException {
            a.flush();
            b.flush();
        }

        @Override
        public void close() throws IOException {
            a.close();
            b.flush();
        }
    }
}
