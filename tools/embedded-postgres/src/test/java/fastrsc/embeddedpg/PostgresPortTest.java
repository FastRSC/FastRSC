package fastrsc.embeddedpg;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Ports taken at once by JVMs starting together are all different, and a server that answers on a port from another
 * data directory than the one started there is refused.
 */
class PostgresPortTest {

    private static final int JVMS = 12;

    /** A child JVM: takes a port, prints it, and holds it until its input ends. */
    public static void main(String[] args) throws Exception {
        try (PostgresPort port = PostgresPort.take()) {
            System.out.println("port " + port.number());
            System.out.flush();
            System.in.read();
        }
    }

    @Test
    void jvms_taking_ports_at_once_take_different_ones() throws Exception {
        List<Process> children = new ArrayList<>();
        try (PostgresPort mine = PostgresPort.take(); PostgresPort again = PostgresPort.take()) {
            Set<Integer> ports = new HashSet<>(List.of(mine.number(), again.number()));
            assertEquals(2, ports.size(), "one JVM's two ports");
            for (int i = 0; i < JVMS; i++) {
                children.add(new ProcessBuilder(ProcessHandle.current().info().command().orElse("java"), "-Xmx64m", "-cp",
                        System.getProperty("java.class.path"), PostgresPortTest.class.getName()).redirectErrorStream(true).start());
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

    @Test
    void a_server_answering_from_another_data_directory_is_refused(@TempDir Path dir) throws Exception {
        try (PostgresPort port = PostgresPort.take();
                EmbeddedPostgres first = port.start(EmbeddedPostgres.builder(), dir.resolve("first"), "first")) {
            // As two JVMs given one port were: the second's server cannot bind it, and the first's answers.
            IllegalStateException refused = assertThrows(IllegalStateException.class,
                    () -> port.start(EmbeddedPostgres.builder(), dir.resolve("second"), "second"));
            assertTrue(refused.getMessage().contains("another server holds the port"), refused.getMessage());
            assertEquals(port.number(), first.getPort());
        }
    }
}
