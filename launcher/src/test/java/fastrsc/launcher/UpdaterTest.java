package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The launcher updating itself (docs/launcher.md §6.5): the bootstrap hands over only to a newer launcher installed from a
 * release its own keys trust, whose jar is still the one that release signed.
 */
class UpdaterTest {

    @TempDir
    Path dir;

    @Test
    void versions_compare_by_their_numbers() {
        assertTrue(Updater.newer("1.0.1", "1.0.0"));
        assertTrue(Updater.newer("1.10", "1.9.9"));
        assertTrue(Updater.newer("1.0.0", "0"), "a launcher run from its classes is older than any release");
        assertFalse(Updater.newer("1.0", "1.0.0"));
        assertFalse(Updater.newer("1.0.0", "1.0.1"));
        assertFalse(Updater.newer("1.0.0-beta", "0"), "not a version");
    }

    @Test
    void the_bootstrap_hands_over_to_a_newer_launcher_the_release_signed() throws Exception {
        Path key = dir.resolve("release.ed25519");
        byte[] pub = ReleaseTool.keygen(key);
        Path jarSource = dir.resolve("fastrsc-launcher.jar");
        Files.writeString(jarSource, "a newer launcher");
        Path spec = dir.resolve("spec.json");
        Files.writeString(spec, "{\"tag\": \"v2\", \"launcher\": {\"version\": \"2.0.0\", \"file\": \"fastrsc-launcher.jar\"}, \"clients\": []}");
        Path downloads = dir.resolve("downloads");
        ReleaseTool.publish(key, spec, downloads, 1);

        Places places = Places.of(java.util.Map.of(), "Linux", "amd64", "/h/u", dir.resolve("home"));
        Files.createDirectories(places.data().resolve("launcher/2.0.0"));
        Files.copy(downloads.resolve(Release.FILE), places.releaseFile());
        Files.copy(downloads.resolve(Release.SIGNATURE), places.data().resolve(Release.SIGNATURE));
        Path jar = places.data().resolve("launcher/2.0.0/fastrsc-launcher.jar");
        Files.copy(jarSource, jar);
        Release r = Release.verify(Files.readAllBytes(places.releaseFile()), Files.readString(places.data().resolve(Release.SIGNATURE)),
                List.of(pub), Release.Seen.NONE);
        assertEquals("2.0.0", r.launcher().version());
        Files.writeString(places.data().resolve("launcher/next.properties"), "version=2.0.0\njar=" + jar + "\nsha256="
                + r.launcher().artifact().sha256() + "\n");

        Path java = Path.of("/j/bin/java");
        List<String> cmd = Updater.handOver(places, "1.0.0", List.of(pub), java, new String[] {"--site", "x"});
        assertEquals(java("/j/bin/java", "-cp", jar.toString(), Main.class.getName(), "--site", "x"), cmd);
        assertNull(Updater.handOver(places, "2.0.0", List.of(pub), java, new String[0]), "not newer");
        assertNull(Updater.handOver(places, Main.SOURCE, List.of(pub), java, new String[0]), "a source build runs itself");
        assertNull(Updater.restart(places, Main.SOURCE, List.of(pub), java, new String[0], Map.of()), "and never restarts into it");
        assertNull(Updater.restart(places, "2.0.0", List.of(pub), java, new String[0], Map.of()), "nothing newer: no restart");
        assertNull(Updater.handOver(places, "1.0.0", List.of(ReleaseTool.keygen(dir.resolve("other.ed25519"))), java, new String[0]),
                "a release its keys do not trust");
        Files.writeString(jar, "a changed launcher");
        assertNull(Updater.handOver(places, "1.0.0", List.of(pub), java, new String[0]), "a jar not the one signed");
    }

    private static Release release(long serial, String launcherVersion, String os) {
        Release.Launcher l = launcherVersion == null ? null
                : new Release.Launcher(launcherVersion, new Release.Artifact(os, "any", "v" + serial, "fastrsc-launcher.jar", "ab", 1), null);
        return new Release(1, serial, "v" + serial, l, List.of(), List.of());
    }

    @Test
    void a_start_updates_to_a_newer_launcher_built_for_this_system_and_a_developers_build_never() {
        assertEquals("0.3.0", Updater.updateAtStart(release(5, "0.3.0", "any"), "0.2.0", "linux", "x64"));
        assertNull(Updater.updateAtStart(release(5, "0.2.0", "any"), "0.2.0", "linux", "x64"), "the latest already");
        assertNull(Updater.updateAtStart(release(5, "0.1.0", "any"), "0.2.0", "linux", "x64"), "older");
        assertNull(Updater.updateAtStart(release(5, "0.3.0", "windows"), "0.2.0", "linux", "x64"), "not for this system");
        assertNull(Updater.updateAtStart(release(5, null, "any"), "0.2.0", "linux", "x64"), "no launcher in the release");
        assertNull(Updater.updateAtStart(release(5, "0.3.0", "any"), "9999", "linux", "x64"), "numbered above every release");
        assertNull(Updater.updateAtStart(release(5, "0.3.0", "any"), Main.SOURCE, "linux", "x64"), "a source build");
    }

    @Test
    void a_source_build_is_any_version_that_is_not_a_releases() {
        assertTrue(Main.isSourceBuild(Main.SOURCE));
        assertTrue(Main.isSourceBuild("0-source+abc1234"));
        assertTrue(Main.isSourceBuild(null), "classes not from a jar");
        assertFalse(Main.isSourceBuild("0.2.6"));
        assertFalse(Main.isSourceBuild("0"));
        assertTrue(Main.isSourceBuild(), "the test's classes are not from a jar");
    }

    @Test
    void the_windows_start_never_updates_a_source_build() throws Exception {
        Places places = Places.of(Map.of(), "Linux", "amd64", "/h/u", dir.resolve("home"));
        Release r = release(5, "0.3.0", "any");
        assertEquals(List.of(), Updater.downloads(r, Main.SOURCE, places), "nothing downloaded");
        assertFalse(Updater.install(r, Main.SOURCE, places, null), "nothing installed, nothing handed over to");
        assertEquals("Source build; the latest release is 0.3.0.", Updater.sourceBuildLine(r));
        assertEquals("Source build; the latest release is v6.", Updater.sourceBuildLine(release(6, null, "any")));
        assertEquals(1, Updater.downloads(r, "0.2.0", places).size(), "a release's launcher downloads the newer jar");
    }

    @Test
    void an_open_window_offers_a_restart_for_a_later_release_and_never_restarts_by_itself() {
        Release shown = release(5, "0.2.0", "any");
        assertTrue(Updater.offersRestart(shown, release(6, "0.3.0", "any")), "a newer launcher");
        assertTrue(Updater.offersRestart(shown, release(6, "0.2.0", "any")), "the same launcher, newer clients or runtime");
        assertFalse(Updater.offersRestart(shown, release(5, "0.2.0", "any")), "the same release");
        assertFalse(Updater.offersRestart(shown, null), "none read");
    }

    @Test
    void a_relaunch_starts_the_same_classes_with_the_same_arguments() {
        assertEquals(java("/j/bin/java", "-cp", "/a/fastrsc-launcher.jar", Main.class.getName(), "--site", "x"),
                Updater.again(Path.of("/j/bin/java"), "/a/fastrsc-launcher.jar", new String[] {"--site", "x"}));
    }

    /** {@code java}, the launcher's JVM options, then {@code rest}. */
    private static List<String> java(String java, String... rest) {
        List<String> cmd = new java.util.ArrayList<>(List.of(java));
        cmd.addAll(Updater.JVM_OPTIONS);
        cmd.addAll(List.of(rest));
        return cmd;
    }

    @Test
    void the_packages_programs_run_with_the_options_a_hand_over_runs_with() throws Exception {
        String script = Files.readString(Path.of(System.getProperty("fastrsc.packageScript")));
        List<String> options = script.lines().filter(l -> l.startsWith("JVM_OPTIONS=")).findFirst()
                .map(l -> List.of(l.substring("JVM_OPTIONS=".length()).replace("\"", "").split(" ")))
                .orElseThrow(() -> new AssertionError("no JVM_OPTIONS in the package script"));
        assertEquals(Updater.JVM_OPTIONS, options);
        assertFalse(options.stream().anyMatch(o -> o.startsWith("-Xmx")), "no maximum heap: it grows with the clients carried");
    }
}
