package fastrsc.testing;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.UUID;
import org.junit.platform.engine.TestExecutionResult;
import org.junit.platform.engine.TestSource;
import org.junit.platform.engine.support.descriptor.ClassSource;
import org.junit.platform.engine.support.descriptor.MethodSource;
import org.junit.platform.launcher.TestExecutionListener;
import org.junit.platform.launcher.TestIdentifier;

/**
 * Each test or class skipped for a {@link MissingInput}, a line {@code <input> TAB <class>[#<method>]} in a file of this
 * JVM's own under {@code -Dfastrsc.missingInputs}, which the build lists at its end (buildSrc's MissingInputsReport). The
 * JUnit Platform finds it through {@code META-INF/services}.
 */
public final class MissingInputsListener implements TestExecutionListener {

    private final Path file;

    public MissingInputsListener() {
        String dir = System.getProperty("fastrsc.missingInputs");
        file = dir == null ? null : Path.of(dir, UUID.randomUUID() + ".tsv");
    }

    @Override
    public void executionFinished(TestIdentifier test, TestExecutionResult result) {
        if (file == null || result.getStatus() != TestExecutionResult.Status.ABORTED
                || !(result.getThrowable().orElse(null) instanceof MissingInput missing)) {
            return;
        }
        String line = missing.input() + "\t" + name(test) + "\n";
        synchronized (this) {
            try {
                Files.createDirectories(file.getParent());
                Files.writeString(file, line, StandardCharsets.UTF_8, StandardOpenOption.CREATE, StandardOpenOption.APPEND);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
    }

    private static String name(TestIdentifier test) {
        TestSource source = test.getSource().orElse(null);
        if (source instanceof MethodSource m) {
            return m.getClassName() + "#" + m.getMethodName();
        }
        if (source instanceof ClassSource c) {
            return c.getClassName();
        }
        return test.getDisplayName();
    }
}
