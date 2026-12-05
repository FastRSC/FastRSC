package fastrsc.gradle;

import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import org.gradle.api.logging.Logger;
import org.gradle.api.logging.Logging;
import org.gradle.api.provider.MapProperty;
import org.gradle.api.services.BuildService;
import org.gradle.api.services.BuildServiceParameters;
import org.gradle.tooling.events.FinishEvent;
import org.gradle.tooling.events.OperationCompletionListener;
import org.gradle.tooling.events.task.TaskFinishEvent;

/**
 * The tests a public-mode build skipped for want of an input, listed as the build ends: per input, each test task and
 * the classes and tests it skipped. Every test task of the build is counted, the ones the build cache restored or found up
 * to date among them.
 */
public abstract class MissingInputsReport implements BuildService<MissingInputsReport.Params>, OperationCompletionListener,
        AutoCloseable {

    public interface Params extends BuildServiceParameters {
        /** Each project's build directory, by project path. */
        MapProperty<String, File> getBuildDirs();
    }

    private static final Logger LOG = Logging.getLogger(MissingInputsReport.class);

    private final Set<String> tasks = new TreeSet<>();

    @Override
    public synchronized void onFinish(FinishEvent event) {
        if (event instanceof TaskFinishEvent t) {
            tasks.add(t.getDescriptor().getTaskPath());
        }
    }

    @Override
    public synchronized void close() {
        Map<String, File> dirs = getParameters().getBuildDirs().get();
        // input -> task -> tests
        Map<String, Map<String, Set<String>>> skipped = new TreeMap<>();
        for (String task : tasks) {
            int colon = task.lastIndexOf(':');
            File buildDir = dirs.get(colon == 0 ? ":" : task.substring(0, colon));
            File[] files = buildDir == null ? null : new File(buildDir, "missing-inputs/" + task.substring(colon + 1)).listFiles();
            if (files == null) {
                continue;
            }
            for (File f : files) {
                try {
                    for (String line : Files.readAllLines(f.toPath(), StandardCharsets.UTF_8)) {
                        String[] cols = line.split("\t", 2);
                        if (cols.length == 2) {
                            skipped.computeIfAbsent(cols[0], k -> new TreeMap<>()).computeIfAbsent(task, k -> new TreeSet<>()).add(cols[1]);
                        }
                    }
                } catch (IOException e) {
                    throw new UncheckedIOException(e);
                }
            }
        }
        if (skipped.isEmpty()) {
            LOG.lifecycle("-Pfastrsc.public: no test was skipped for a missing input.");
            return;
        }
        List<String> out = new ArrayList<>();
        out.add("-Pfastrsc.public: tests skipped for a missing input (README.md, \"Building\"):");
        skipped.forEach((input, byTask) -> {
            int n = byTask.values().stream().mapToInt(Set::size).sum();
            out.add("  " + input + ": " + n + (n == 1 ? " test or class" : " tests or classes"));
            byTask.forEach((task, tests) -> {
                Map<String, List<String>> byClass = new TreeMap<>();
                for (String t : tests) {
                    int hash = t.indexOf('#');
                    byClass.computeIfAbsent(hash < 0 ? t : t.substring(0, hash), k -> new ArrayList<>())
                            .add(hash < 0 ? null : t.substring(hash + 1));
                }
                byClass.forEach((cls, methods) -> out.add("    " + task + " " + cls
                        + (methods.contains(null) ? "" : " (" + String.join(", ", methods) + ")")));
            });
        });
        LOG.lifecycle(String.join("\n", out));
    }
}
