package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The machine token on disk (docs/launcher.md §5.1): its owner's alone, one site's, and where each system keeps it. */
class MachineStoreTest {

    @TempDir
    Path dir;

    @Test
    void the_token_is_kept_for_its_owner_and_its_site_alone() throws Exception {
        Path file = dir.resolve("config/fastrsc/launcher.properties");
        MachineStore store = new MachineStore(file);
        assertNull(store.load("https://fastrsc.example"));
        MachineStore.Machine m = new MachineStore.Machine("https://fastrsc.example", "t".repeat(43), 7, "box");
        store.save(m);
        assertEquals("rw-------", PosixFilePermissions.toString(Files.getPosixFilePermissions(file)));
        assertEquals("rwx------", PosixFilePermissions.toString(Files.getPosixFilePermissions(file.getParent())));
        assertEquals(m, store.load("https://fastrsc.example"));
        assertNull(store.load("http://127.0.0.1:43620"), "another site's sign-in is none");
        store.save(new MachineStore.Machine("https://fastrsc.example", "u".repeat(43), 8, "box"));
        assertEquals(8, store.load("https://fastrsc.example").id());
        try (var left = Files.list(file.getParent())) {
            assertEquals(1, left.count(), "no temporary file is left beside it");
        }
        store.clear();
        assertNull(store.load("https://fastrsc.example"));
    }

    @Test
    void each_system_keeps_it_where_its_users_settings_go() {
        Places linux = Places.of(Map.of(), "Linux", "amd64", "/h/u", null);
        assertEquals(Path.of("/h/u/.config/fastrsc/launcher.properties"), linux.machineFile());
        assertEquals(Path.of("/h/u/.local/share/fastrsc/clients"), linux.clients());
        assertEquals(Path.of("/x/fastrsc/launcher.properties"),
                Places.of(Map.of("XDG_CONFIG_HOME", "/x"), "Linux", "aarch64", "/h/u", null).machineFile());
        Places mac = Places.of(Map.of(), "Mac OS X", "aarch64", "/Users/u", null);
        assertEquals(Path.of("/Users/u/Library/Application Support/fastrsc/launcher.properties"), mac.machineFile());
        assertEquals("arm64", mac.arch());
        Places win = Places.of(Map.of("APPDATA", "/r", "LOCALAPPDATA", "/l"), "Windows 11", "amd64", "/u", null);
        assertEquals(Path.of("/r/fastrsc/launcher.properties"), win.machineFile());
        assertEquals(Path.of("/l/fastrsc/clients"), win.clients());
        assertEquals("windows", win.os());
    }

    @Test
    void a_client_gets_its_login_on_its_standard_input_alone() {
        SiteApi.Login login = new SiteApi.Login("Wren", "Abcdefghij0123456789", "wss://fastrsc.example/ws/1");
        assertEquals("address=wss://fastrsc.example/ws/1\naccount=Wren\ntoken=Abcdefghij0123456789\n", Launch.ticket(login));
        Release.Client c = new Release.Client("java", "Java client", "1", null, "Open_RSC_Client.jar", java.util.List.of(),
                java.util.List.of(), Release.Client.INSTALL, null, false, null, null, null);
        var cmd = Launch.command(c, Path.of("/i"), Path.of("/j/java"));
        assertEquals(java.util.List.of("/j/java", "-jar", "/i/Open_RSC_Client.jar", "--launcher"), cmd, "no secret in the arguments");
    }

    @Test
    void a_native_client_is_its_program_or_its_windows_build() throws Exception {
        Release.Client c = new Release.Client("plutonium", "Plutonium", "1", null, "plutonium", java.util.List.of(),
                java.util.List.of(), Release.Client.INSTALL, null, false, null, null, null);
        Path unix = Files.createDirectories(dir.resolve("unix"));
        Files.writeString(unix.resolve("plutonium"), "");
        assertEquals(java.util.List.of(unix.resolve("plutonium").toString(), "--launcher"), Launch.command(c, unix, null));
        Path windows = Files.createDirectories(dir.resolve("windows"));
        Files.writeString(windows.resolve("plutonium.exe"), "");
        assertEquals(java.util.List.of(windows.resolve("plutonium.exe").toString(), "--launcher"), Launch.command(c, windows, null));
    }

    @Test
    void a_client_the_user_runs_by_hand_gets_its_folder_with_the_login_and_nothing_of_theirs_touched() throws Exception {
        Release.Client c = new Release.Client("plutonium", "Plutonium", "v3", null, "plutonium", java.util.List.of(),
                java.util.List.of(), Release.Client.ACCOUNT, "Plutonium", true, "scripts", "scripts", "plutonium");
        Path install = Files.createDirectories(dir.resolve("clients/plutonium/v3"));
        Files.writeString(install.resolve("plutonium"), "");
        Path folders = dir.resolve("FastRSC");
        Path mine = Files.createDirectories(folders.resolve("Plutonium/scripts")).resolve("mine.py");
        Files.writeString(mine, "print('mine')\n");
        Path f = Launch.folder(c, install, null, folders, new Launch.Logins("Abcdefghij0123456789", "wss://a.example/ws/1",
                "Wren", java.util.List.of("Wren", "Robin")), false);
        Path wren = f.resolve("accounts/Wren.toml");
        String wrenText = Files.readString(wren);
        assertEquals(true, wrenText.contains("user = \"Wren\"\nautologin = true\nenabled = true\n"), wrenText);
        assertEquals(false, wrenText.contains("pass ="), "no password: the token is the bot's to read");
        assertEquals(true, Files.readString(f.resolve("accounts/Robin.toml")).contains("enabled = false\n"));
        Files.writeString(wren, "[account]\nuser = \"Wren\"\nenabled = false\n");
        Launch.folder(c, install, null, folders, new Launch.Logins("Bcdefghij0123456789A", null, null,
                java.util.List.of("Wren", "Robin")), false);
        assertEquals("[account]\nuser = \"Wren\"\nenabled = false\n", Files.readString(wren), "an account file there is the user's");
        assertEquals(folders.resolve("Plutonium"), f);
        String login = Files.readString(f.resolve(Launch.LOGIN_FILE));
        assertEquals(true, login.endsWith("address=wss://a.example/ws/1\ntoken-file=" + folders.resolve(Launch.TOKEN_FILE).toAbsolutePath() + "\n"), login);
        assertEquals(false, login.contains("Abcdefghij0123456789") || login.contains("Bcdefghij0123456789A"), "no secret in the login file");
        assertEquals("Bcdefghij0123456789A\n", Files.readString(folders.resolve(Launch.TOKEN_FILE)), "the token is the latest");
        assertEquals(true, Files.isDirectory(f.resolve("scripts")));
        assertEquals("print('mine')\n", Files.readString(mine));
        if (Files.getFileStore(f).supportsFileAttributeView("posix")) {
            assertEquals("rw-------", java.nio.file.attribute.PosixFilePermissions.toString(
                    Files.getPosixFilePermissions(folders.resolve(Launch.TOKEN_FILE))));
        }
        String run = Files.readString(f.resolve("run-plutonium.sh"));
        assertEquals(true, run.endsWith("cd \"$dir\" && exec '" + install.resolve("plutonium") + "' \"$@\"\n"), run);
    }

    @Test
    void a_java_client_with_a_folder_is_told_it_and_its_accounts_made() throws Exception {
        Release.Client c = new Release.Client("apos", "APOS", "v3", "jdk-27", "bot.jar", java.util.List.of(),
                java.util.List.of(), Release.Client.ACCOUNT, "APOS", false, null, "script/src/main/java", "apos");
        Path install = dir.resolve("clients/apos/v3");
        Path folders = dir.resolve("FastRSC");
        Path f = Launch.folder(c, install, Path.of("/j/java"), folders, null, false);
        assertEquals(false, Files.exists(f.resolve(Launch.LOGIN_FILE)), "signed out: no login file");
        assertEquals(true, Files.isDirectory(f.resolve("script/src/main/java")));
        Launch.folder(c, install, Path.of("/j/java"), folders, new Launch.Logins("Abcdefghij0123456789", null, null,
                java.util.List.of("Mr Wren", "../x")), false);
        assertEquals(true, Files.readString(f.resolve("accounts/Mr Wren.properties")).endsWith("username=Mr Wren\n"));
        assertEquals(false, Files.exists(f.resolve("x.properties")), "a name that is not one is skipped");
        String run = Files.readString(f.resolve("run-apos.sh"));
        assertEquals(true, run.endsWith("cd \"$dir\" && exec '/j/java' \"-Dfastrsc.folder=$dir\" '-jar' '" + install.resolve("bot.jar") + "' \"$@\"\n"), run);
        String cmd = Files.readString(f.resolve(Launch.runScript(c, true)).getParent().resolve("run-apos.sh"));
        Launch.folder(c, install, Path.of("C:/j/javaw.exe"), folders, null, true);
        String windows = Files.readString(f.resolve("run-apos.cmd"));
        assertEquals(true, windows.contains("\"-Dfastrsc.folder=%~dp0.\" \"-jar\""), windows);
        assertEquals(java.util.List.of("/j/java", "-Dfastrsc.folder=" + f, "-jar", install.resolve("bot.jar").toString(), "--launcher"),
                Launch.command(c, install, Path.of("/j/java"), f));
        assertEquals(true, cmd.equals(run));
    }

    @Test
    void the_stock_scripts_sources_are_laid_out_and_updated_without_undoing_the_users_work() throws Exception {
        Path v1 = dir.resolve("v1/scripts");
        Files.createDirectories(v1.resolve("sub"));
        Files.writeString(v1.resolve("a.py"), "a1");
        Files.writeString(v1.resolve("b.py"), "b1");
        Files.writeString(v1.resolve("sub/c.py"), "c1");
        Path ex = dir.resolve("FastRSC/Plutonium/examples");
        Launch.examples(v1, ex);
        assertEquals("a1", Files.readString(ex.resolve("a.py")));
        assertEquals("c1", Files.readString(ex.resolve("sub/c.py")));
        Files.writeString(ex.resolve("b.py"), "b mine");
        Files.writeString(ex.resolve("mine.py"), "mine");
        Path v2 = Files.createDirectories(dir.resolve("v2/scripts"));
        Files.writeString(v2.resolve("a.py"), "a2");
        Files.writeString(v2.resolve("b.py"), "b2");
        Launch.examples(v2, ex);
        assertEquals("a2", Files.readString(ex.resolve("a.py")), "an untouched file is the release's");
        assertEquals("b mine", Files.readString(ex.resolve("b.py")), "an edited file is kept");
        assertEquals("mine", Files.readString(ex.resolve("mine.py")), "an added file is kept");
        assertEquals(false, Files.exists(ex.resolve("sub/c.py")), "a dropped file the user left alone goes");
        Files.writeString(v2.resolve("b.py"), "b3");
        Launch.examples(v2, ex);
        assertEquals("b mine", Files.readString(ex.resolve("b.py")), "still the user's");
    }

    @Test
    void a_client_runs_in_its_install_or_in_a_folder_of_the_accounts_own() throws Exception {
        Path install = dir.resolve("clients/idlersc/v3");
        Release.Client shared = new Release.Client("java", "Java client", "v3", null, "Open_RSC_Client.jar",
                java.util.List.of(), java.util.List.of(), Release.Client.INSTALL, null, false, null, null, null);
        assertEquals(install, Launch.workdir(shared, install, dir.resolve("instances"), "Wren"));
        Release.Client own = new Release.Client("idlersc", "IdleRSC", "v3", null, "IdleRSC.jar", java.util.List.of(),
                java.util.List.of(), Release.Client.ACCOUNT, null, false, null, null, null);
        Path w = Launch.workdir(own, install, dir.resolve("instances"), "Mr Wren");
        assertEquals(dir.resolve("instances/idlersc/mr_wren"), w);
        assertEquals(true, Files.isDirectory(w));
    }
}
