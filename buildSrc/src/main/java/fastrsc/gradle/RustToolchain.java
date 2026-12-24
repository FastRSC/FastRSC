package fastrsc.gradle;

import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.gradle.api.DefaultTask;
import org.gradle.api.GradleException;
import org.gradle.api.file.RegularFileProperty;
import org.gradle.api.provider.ListProperty;
import org.gradle.api.tasks.Input;
import org.gradle.api.tasks.InputFile;
import org.gradle.api.tasks.PathSensitive;
import org.gradle.api.tasks.PathSensitivity;
import org.gradle.api.tasks.TaskAction;
import org.gradle.work.DisableCachingByDefault;

/**
 * The Rust of rust-toolchain.toml, and the targets and components named, installed by rustup where they are missing. What is there is
 * read from rustup's own lists, which need no network; an install runs at most {@link #TRIES} times, each stopped after
 * {@link #LIMIT_SECONDS}, since a download from rustup's servers can stall for good. A check's runner has them already
 * (the workflow's Rust step, .github/workflows/checks.yml), so there this does nothing.
 */
@DisableCachingByDefault(because = "installs into the machine's rustup")
public abstract class RustToolchain extends DefaultTask {

    static final int TRIES = 3;
    static final long LIMIT_SECONDS = 240;
    private static final Pattern CHANNEL = Pattern.compile("(?m)^\\s*channel\\s*=\\s*\"([^\"]+)\"");

    /** The workspace's rust-toolchain.toml. */
    @InputFile
    @PathSensitive(PathSensitivity.NONE)
    public abstract RegularFileProperty getToolchainFile();

    /** The targets beside the machine's own (wasm32-unknown-unknown). */
    @Input
    public abstract ListProperty<String> getTargets();

    /** The components beside the toolchain's profile's (clippy, rustfmt). */
    @Input
    public abstract ListProperty<String> getComponents();

    public RustToolchain() {
        getOutputs().upToDateWhen(t -> false);
        getTargets().convention(List.of());
        getComponents().convention(List.of());
    }

    @TaskAction
    public void install() {
        File toml = getToolchainFile().get().getAsFile();
        String channel;
        try {
            Matcher m = CHANNEL.matcher(Files.readString(toml.toPath(), StandardCharsets.UTF_8));
            if (!m.find()) {
                throw new GradleException(toml + " names no channel");
            }
            channel = m.group(1);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        File dir = toml.getParentFile();
        if (!hasToolchain(dir, channel)) {
            run(dir, List.of("rustup", "toolchain", "install"), "the Rust of rust-toolchain.toml");
        }
        for (String target : getTargets().get()) {
            if (!run(dir, List.of("rustup", "target", "list", "--installed", "--toolchain", channel), null)
                    .lines().anyMatch(target::equals)) {
                run(dir, List.of("rustup", "target", "add", "--toolchain", channel, target), "Rust's target " + target);
            }
        }
        for (String component : getComponents().get()) {
            if (!run(dir, List.of("rustup", "component", "list", "--installed", "--toolchain", channel), null)
                    .lines().anyMatch(l -> l.equals(component) || l.startsWith(component + "-"))) {
                run(dir, List.of("rustup", "component", "add", "--toolchain", channel, component), "Rust's " + component);
            }
        }
    }

    private boolean hasToolchain(File dir, String channel) {
        return run(dir, List.of("rustup", "toolchain", "list"), null).lines()
                .anyMatch(l -> l.equals(channel) || l.startsWith(channel + "-") || l.startsWith(channel + " "));
    }

    /**
     * {@code command}'s output. With {@code what}, an install: tried again when it fails or outlasts the limit, else
     * a query, which needs no network and is run once.
     */
    private String run(File dir, List<String> command, String what) {
        int tries = what == null ? 1 : TRIES;
        List<String> failures = new ArrayList<>();
        for (int i = 1; i <= tries; i++) {
            Process p;
            File out;
            try {
                out = File.createTempFile("rustup", ".log", getTemporaryDir());
                p = new ProcessBuilder(command).directory(dir).redirectErrorStream(true)
                        .redirectOutput(out).start();
            } catch (IOException e) {
                throw new GradleException("no rustup on the PATH: the cargo builds need it (rustup.rs)", e);
            }
            try {
                boolean ended = p.waitFor(what == null ? 60 : LIMIT_SECONDS, TimeUnit.SECONDS);
                if (!ended) {
                    p.descendants().forEach(ProcessHandle::destroyForcibly);
                    p.destroyForcibly();
                    p.waitFor(10, TimeUnit.SECONDS);
                }
                String text = Files.readString(out.toPath(), StandardCharsets.UTF_8);
                if (ended && p.exitValue() == 0) {
                    if (what != null) {
                        getLogger().lifecycle("{} installed{}", what, i > 1 ? " at try " + i : "");
                    }
                    return text;
                }
                String last = text.strip().lines().reduce((a, b) -> b).orElse("");
                failures.add((ended ? "exit " + p.exitValue() : "stopped after " + (what == null ? 60 : LIMIT_SECONDS) + " s")
                        + (last.isEmpty() ? "" : ": " + last));
                getLogger().warn("{} (try {} of {}): {}", String.join(" ", command), i, tries, failures.getLast());
            } catch (InterruptedException e) {
                p.descendants().forEach(ProcessHandle::destroyForcibly);
                p.destroyForcibly();
                Thread.currentThread().interrupt();
                throw new GradleException(String.join(" ", command) + " interrupted", e);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
        throw new GradleException(String.join(" ", command) + " failed " + tries + " time(s): " + String.join("; ", failures));
    }
}
