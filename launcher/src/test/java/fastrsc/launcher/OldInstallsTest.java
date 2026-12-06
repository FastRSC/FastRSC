package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The installs a release no longer names removed (docs/launcher.md §6.6): only the Installer's finished installs of the
 * same client or runtime, never one a running program was started from, nothing else in the folder.
 */
class OldInstallsTest {

    @TempDir
    Path dir;

    private Path install(Path at) throws Exception {
        Files.createDirectories(at.resolve("bin"));
        Files.writeString(at.resolve("bin/java"), "a program");
        Files.writeString(at.resolve(Installer.MARKER), "ab\n");
        return at;
    }

    private List<String> names(Path folder) throws Exception {
        try (Stream<Path> s = Files.list(folder)) {
            return s.map(p -> p.getFileName().toString()).sorted().toList();
        }
    }

    @Test
    void a_runtimes_other_builds_go_and_everything_else_stays() throws Exception {
        Path runtimes = dir.resolve("runtimes");
        Path current = install(runtimes.resolve("jdk-27-452cf99722c5"));
        install(runtimes.resolve("jdk-27-f0677bf83569"));
        install(runtimes.resolve("jdk-27-eb9de85c5566"));
        Path running = install(runtimes.resolve("jdk-27-321984e16b69"));
        install(runtimes.resolve("jdk-28-0123456789ab"));
        install(runtimes.resolve(".install123"));
        Files.createDirectories(runtimes.resolve("jdk-27-aaaaaaaaaaaa"));
        Files.createDirectories(runtimes.resolve("notes"));
        Files.writeString(runtimes.resolve("jdk-27-bbbbbbbbbbbb"), "a file");
        Files.createDirectories(runtimes.resolve(OldInstalls.REMOVING + "jdk-27-cccccccccccc/lib"));

        List<Path> removed = OldInstalls.remove(current, n -> n.matches("jdk-27-[0-9a-f]{12}"), p -> p.equals(running));

        assertEquals(List.of(runtimes.resolve("jdk-27-eb9de85c5566"), runtimes.resolve("jdk-27-f0677bf83569")), removed);
        assertEquals(List.of(".install123", "jdk-27-321984e16b69", "jdk-27-452cf99722c5", "jdk-27-aaaaaaaaaaaa",
                "jdk-27-bbbbbbbbbbbb", "jdk-28-0123456789ab", "notes"), names(runtimes),
                "the current, the running one, another runtime's, one being made, one never finished, and what is not an"
                        + " install stay; a removal left half done goes");
        assertTrue(Files.isRegularFile(current.resolve("bin/java")));
    }

    @Test
    void a_clients_other_versions_go_but_not_another_clients() throws Exception {
        Path clients = dir.resolve("clients");
        Path current = install(clients.resolve("apos/v0.2.0"));
        install(clients.resolve("apos/v0.1.3"));
        install(clients.resolve("apos/v0.1.4"));
        install(clients.resolve("idlersc/v0.1.4"));

        OldInstalls.remove(current, n -> true, p -> false);

        assertEquals(List.of("v0.2.0"), names(clients.resolve("apos")));
        assertEquals(List.of("v0.1.4"), names(clients.resolve("idlersc")));
    }

    @Test
    void a_folder_a_running_program_was_started_from_is_in_use() throws Exception {
        Path used = install(dir.resolve("clients/java/v0.1.4"));
        Path unused = install(dir.resolve("clients/java/v0.1.3"));
        Path sibling = install(dir.resolve("clients/java/v0.1.4x"));
        String jar = used.resolve("Open_RSC_Client.jar").toString();
        Process p = new ProcessBuilder("sh", "-c", "sleep 60; exit 0", jar).start();
        try {
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
            while (!List.of(p.info().arguments().orElse(new String[0])).contains(jar) && System.nanoTime() < deadline) {
                Thread.onSpinWait();
            }
            OldInstalls.Running running = new OldInstalls.Running();
            assertTrue(running.test(used), "an argument inside it");
            assertFalse(running.test(unused));
            assertFalse(running.test(sibling), "a name it starts with is not a folder it is in");
            assertTrue(new OldInstalls.Running().test(Path.of(ProcessHandle.current().info().command().orElseThrow()).getParent()),
                    "this process's own program");
        } finally {
            p.destroy();
            p.waitFor(10, TimeUnit.SECONDS);
        }
    }

    @Test
    void a_path_is_inside_a_folder_only_at_a_separator() {
        assertTrue(OldInstalls.Running.inside("/d/runtimes/jdk-27-a/bin/java", "/d/runtimes/jdk-27-a"));
        assertTrue(OldInstalls.Running.inside("-Dx=C:\\d\\clients\\java\\v1\\a.jar", "C:\\d\\clients\\java\\v1"));
        assertTrue(OldInstalls.Running.inside("/d/clients/java/v1", "/d/clients/java/v1"));
        assertFalse(OldInstalls.Running.inside("/d/clients/java/v10/a.jar", "/d/clients/java/v1"));
    }
}
