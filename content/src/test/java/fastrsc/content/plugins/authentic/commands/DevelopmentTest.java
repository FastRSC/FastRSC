package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/**
 * {@code ::abort} stops a cycle of its own world only. Upstream's flag is a static of a plugin class each server loads
 * for itself (Development.java:44, :120-121, :603-606, :632-635, :643), so one per world; here one JVM holds several
 * worlds, each with its own instance of the class ({@code Registry.ordered}), and the flag is the instance's,
 * a deliberate deviation (design §2, D-plugin-statics-per-world).
 */
class DevelopmentTest {

    @Test
    void oneWorldsAbortLeavesAnothersCycle() {
        Development one = new Development();
        Development two = new Development();
        one.abortFlag = true;
        assertTrue(one.abortFlag);
        assertFalse(two.abortFlag, "the other world's cycle runs on");
    }
}
