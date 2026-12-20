package fastrsc.gradle;

import java.io.File;
import org.gradle.api.Task;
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
}
