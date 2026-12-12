package fastrsc.sandbox;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The class library gives what the JDK gives: the conformance program prints the same on the JVM and in WebAssembly. */
class ConformanceTest {

    @Test
    void theClassLibraryAnswersAsTheJdk(@TempDir Path dir) throws Exception {
        List<String> jvm = fastrsc.sandbox.conformance.Conformance.run();
        Path log = dir.resolve("out");
        Process p = new ProcessBuilder(property("sandbox.node"), property("sandbox.mainJs"),
                property("sandbox.runtime"), property("sandbox.conformance"))
                .redirectErrorStream(true).redirectOutput(log.toFile()).start();
        if (!p.waitFor(5, TimeUnit.MINUTES)) {
            p.destroyForcibly();
            throw new IllegalStateException("the conformance program did not end in 5 minutes");
        }
        List<String> wasm = Files.readAllLines(log, StandardCharsets.UTF_8);
        assertEquals(0, p.exitValue(), String.join("\n", wasm));
        StringBuilder differ = new StringBuilder();
        for (int i = 0; i < Math.max(jvm.size(), wasm.size()); i++) {
            String j = i < jvm.size() ? jvm.get(i) : "(nothing)";
            String w = i < wasm.size() ? wasm.get(i) : "(nothing)";
            if (!j.equals(w)) {
                differ.append("\nJVM:  ").append(j).append("\nwasm: ").append(w);
            }
        }
        assertEquals("", differ.toString());
    }

    static String property(String key) {
        String v = System.getProperty(key);
        if (v == null || v.isBlank()) {
            throw new IllegalStateException("-D" + key + " is not set: run the sandbox's tests through Gradle");
        }
        return v;
    }
}
