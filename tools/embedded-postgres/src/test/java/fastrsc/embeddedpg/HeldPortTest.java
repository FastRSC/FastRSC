package fastrsc.embeddedpg;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/** Ports taken at once by JVMs starting together are all different. */
class HeldPortTest {

    private static final int JVMS = 12;

    /** A child JVM: takes a port, prints it, and holds it until its input ends. */
    public static void main(String[] args) throws Exception {
        try (HeldPort port = HeldPort.take()) {
            System.out.println("port " + port.number());
            System.out.flush();
            System.in.read();
        }
    }

    @Test
    void jvms_taking_ports_at_once_take_different_ones() throws Exception {
        List<Process> children = new ArrayList<>();
        try (HeldPort mine = HeldPort.take(); HeldPort again = HeldPort.take()) {
            Set<Integer> ports = new HashSet<>(List.of(mine.number(), again.number()));
            assertEquals(2, ports.size(), "one JVM's two ports");
            for (int i = 0; i < JVMS; i++) {
                children.add(new ProcessBuilder(ProcessHandle.current().info().command().orElse("java"), "-Xmx64m", "-cp",
                        System.getProperty("java.class.path"), HeldPortTest.class.getName()).redirectErrorStream(true).start());
            }
            for (Process child : children) {
                String line = new BufferedReader(new InputStreamReader(child.getInputStream())).readLine();
                assertTrue(line != null && line.startsWith("port "), "a child's port: " + line);
                ports.add(Integer.parseInt(line.substring(5)));
            }
            assertEquals(JVMS + 2, ports.size(), "every JVM's port its own: " + ports);
        } finally {
            for (Process child : children) {
                child.getOutputStream().close();
                if (!child.waitFor(30, TimeUnit.SECONDS)) {
                    child.destroyForcibly();
                }
            }
        }
    }
}
