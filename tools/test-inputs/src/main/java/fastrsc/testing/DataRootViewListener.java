package fastrsc.testing;

import org.junit.platform.engine.TestExecutionResult;
import org.junit.platform.launcher.TestExecutionListener;
import org.junit.platform.launcher.TestIdentifier;

/**
 * After each test and each test class, the world files of this JVM's data roots deleted ({@link TestInputs#clearedAfterEachTest}).
 * The JUnit Platform finds it through {@code META-INF/services}.
 */
public final class DataRootViewListener implements TestExecutionListener {

    @Override
    public void executionFinished(TestIdentifier test, TestExecutionResult result) {
        TestInputs.clearWorldFiles();
    }
}
