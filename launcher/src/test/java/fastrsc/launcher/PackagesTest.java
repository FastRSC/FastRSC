package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class PackagesTest {

    @TempDir
    Path dir;

    @Test
    void a_launcher_knows_its_package_by_its_program() {
        assertEquals(new Packages.Package(Release.Package.MACOS_APP, Path.of("/Applications/FastRSC.app")),
                Packages.of("/Applications/FastRSC.app/Contents/MacOS/FastRSC", "macos", false, null));
        assertEquals(new Packages.Package(Release.Package.MACOS_APP, Path.of("/Users/a/Apps/My FastRSC.app")),
                Packages.of("/Users/a/Apps/My FastRSC.app/Contents/MacOS/FastRSC", "macos", false, null), "an app renamed");
        assertEquals(Packages.NONE, Packages.of("/Users/a/fastrsc-launcher/FastRSC", "macos", false, null).kind());
        assertEquals(new Packages.Package(Release.Package.WINDOWS_INSTALLER, Path.of("C:\\Users\\a\\AppData\\Local\\fastrsc-launcher")),
                Packages.of("C:\\Users\\a\\AppData\\Local\\fastrsc-launcher\\FastRSC.exe", "windows", false,
                        "C:\\Users\\A\\AppData\\Local\\"));
        assertEquals(Packages.NONE, Packages.of("C:\\Users\\a\\Downloads\\fastrsc-launcher\\FastRSC.exe", "windows", false,
                "C:\\Users\\a\\AppData\\Local").kind(), "the zip, unpacked anywhere else");
        assertEquals(Packages.FLATPAK, Packages.of("/app/bin/FastRSC", "linux", true, null).kind());
        assertEquals(Packages.NONE, Packages.of("/opt/fastrsc-launcher/bin/FastRSC", "linux", false, null).kind());
        assertEquals(Packages.NONE, Packages.of(null, "macos", false, null).kind(), "the jar");
    }

    @Test
    void the_flatpak_says_how_to_update_it_and_the_others_update_themselves() {
        assertEquals("FastRSC 1.2.3 is out. Update it with: flatpak update io.github.fastrsc.Launcher",
                Packages.advice(new Packages.Package(Packages.FLATPAK, null), "1.2.3"));
        assertNull(Packages.advice(new Packages.Package(Release.Package.MACOS_APP, Path.of("/x.app")), "1.2.3"));
        assertNull(Packages.advice(new Packages.Package(Release.Package.WINDOWS_INSTALLER, Path.of("C:\\x")), "1.2.3"));
    }

    @Test
    void the_release_names_the_file_of_each_package() {
        var mac = new Release.Artifact("macos", "arm64", "v2", "fastrsc-launcher-macos-arm64.zip", "a".repeat(64), 5);
        var win = new Release.Artifact("windows", "x64", "v2", "fastrsc-launcher-windows-x64.exe", "b".repeat(64), 5);
        var jar = new Release.Artifact("any", "any", "v2", "fastrsc-launcher.jar", "c".repeat(64), 5);
        Release r = new Release(1, 2, "v2", new Release.Launcher("2.0.0", jar, null, List.of(),
                List.of(new Release.Package(Release.Package.MACOS_APP, mac), new Release.Package(Release.Package.WINDOWS_INSTALLER, win))),
                List.of(), List.of());
        assertEquals(mac, Packages.file(r, new Packages.Package(Release.Package.MACOS_APP, Path.of("/a.app")), "macos", "arm64"));
        assertNull(Packages.file(r, new Packages.Package(Release.Package.MACOS_APP, Path.of("/a.app")), "macos", "x64"));
        assertEquals(win, Packages.file(r, new Packages.Package(Release.Package.WINDOWS_INSTALLER, Path.of("C:\\x")), "windows", "x64"));
    }

    @Test
    void two_folders_swap_places() throws Exception {
        Path a = Files.createDirectories(dir.resolve("x/FastRSC.app"));
        Path b = Files.createDirectories(dir.resolve("FastRSC.app"));
        Files.writeString(a.resolve("v"), "new");
        Files.writeString(b.resolve("v"), "old");
        Packages.swap(a, b);
        assertEquals("new", Files.readString(b.resolve("v")));
        assertEquals("old", Files.readString(a.resolve("v")));
        assertTrue(Files.list(dir).noneMatch(p -> p.getFileName().toString().endsWith(".old")));
    }

    @Test
    void a_package_restarts_through_its_own_program() {
        assertEquals(List.of("/Applications/FastRSC.app/Contents/MacOS/FastRSC", "--home", "/h"),
                Packages.appCommand(Path.of("/Applications/FastRSC.app"), new String[] {"--home", "/h"}));
        assertEquals(List.of("C:\\d\\FastRSC-abc.exe", "/passive", "/norestart", "/L*v", "C:\\d\\install.log"),
                Packages.installerCommand(Path.of("C:\\d\\FastRSC-abc.exe"), Path.of("C:\\d\\install.log")));
    }
}
