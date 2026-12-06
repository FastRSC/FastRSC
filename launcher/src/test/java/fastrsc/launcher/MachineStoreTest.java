package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.List;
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
        MachineStore.Machine m = new MachineStore.Machine("https://fastrsc.example", "t".repeat(43), "box");
        store.save(m);
        assertEquals("rw-------", PosixFilePermissions.toString(Files.getPosixFilePermissions(file)));
        assertEquals("rwx------", PosixFilePermissions.toString(Files.getPosixFilePermissions(file.getParent())));
        assertEquals(m, store.load("https://fastrsc.example"));
        assertNull(store.load("http://127.0.0.1:43620"), "another site's sign-in is none");
        store.save(new MachineStore.Machine("https://fastrsc.example", "u".repeat(43), "box"));
        assertEquals("u".repeat(43), store.load("https://fastrsc.example").token());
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
    void each_realm_has_a_folder_of_a_name_every_system_takes() {
        Places p = Places.of(Map.of(), "Linux", "amd64", "/h/u", null);
        assertEquals(Path.of("/h/u/FastRSC/Kimchi"), p.folders("kimchi"));
        assertEquals(Path.of("/h/u/FastRSC/Radium"), p.folders("radium"));
        assertEquals("My realm-2", Places.realmFolder("my realm-2"));
        assertEquals("A_b_c_d", Places.realmFolder("a/b\\c:d"));
        assertEquals("X_y", Places.realmFolder("x*y. "), "no trailing dot or space, which Windows drops");
        assertEquals("Token", Places.realmFolder("..token"), "no hidden folder");
        assertEquals("_Con", Places.realmFolder("con"));
        assertEquals("_Com1.x", Places.realmFolder("com1.x"));
        assertEquals("_", Places.realmFolder(".."));
        assertEquals("_", Places.realmFolder(""));
    }

    @Test
    void two_realms_clients_share_no_path_and_a_regenerate_leaves_a_folder_of_no_realm_alone() throws Exception {
        Path folders = dir.resolve("FastRSC");
        Places places = Places.of(Map.of(), "Linux", "amd64", dir.toString(), null);
        assertEquals(folders, places.folders());
        Release.Client idle = new Release.Client("idlersc", "IdleRSC", "v3", "jdk-27", "IdleRSC.jar", java.util.List.of(),
                java.util.List.of(), Release.Client.ACCOUNT, "IdleRSC", false, null, "scripts", "idlersc");
        Release.Client client = new Release.Client("java", "Java client", "v3", "jdk-27", "Open_RSC_Client.jar",
                java.util.List.of(), java.util.List.of(), Release.Client.INSTALL, "Java", false, null, null, "java");
        Path idleInstall = Files.createDirectories(dir.resolve("clients/idlersc/v3/Cache"));
        Path clientInstall = Files.createDirectories(dir.resolve("clients/java/v3/Cache"));
        Files.writeString(idleInstall.resolve("config.txt"), "stock\n");
        Files.writeString(clientInstall.resolve("config.txt"), "stock\n");
        Path old = Files.createDirectories(folders.resolve("IdleRSC/accounts")).resolve("Wren.properties");
        Files.writeString(old, "account-name=Wren\naccount-password=old\n");

        java.util.Map<Path, String> written = new java.util.HashMap<>();
        java.util.List<Path> made = new java.util.ArrayList<>();
        int port = 43595;
        for (String realm : java.util.List.of("kimchi", "radium")) {
            ClientConfigs.Setup s = new ClientConfigs.Setup("abcdefghij0123456789", port++, java.util.List.of("Wren"), "Wren",
                    java.math.BigInteger.valueOf(65537), java.math.BigInteger.valueOf(1234567));
            made.add(Launch.folder(idle, idleInstall.getParent(), Path.of("/j/java"), places.folders(realm), s, false));
            made.add(Launch.folder(client, clientInstall.getParent(), Path.of("/j/java"), places.folders(realm), s, false));
        }
        assertEquals(java.util.List.of(folders.resolve("Kimchi/IdleRSC"), folders.resolve("Kimchi/Java"),
                folders.resolve("Radium/IdleRSC"), folders.resolve("Radium/Java")), made);
        for (Path f : made) {
            try (var s = Files.walk(f)) {
                for (Path file : (Iterable<Path>) s.filter(Files::isRegularFile)::iterator) {
                    for (Path other : made) {
                        assertEquals(other.equals(f), file.startsWith(other), file + " is " + f + "'s alone");
                    }
                    written.put(file, Files.readString(file));
                }
            }
        }
        assertEquals("43595\n", written.get(folders.resolve("Kimchi/Java/Cache/port.txt")));
        assertEquals("43596\n", written.get(folders.resolve("Radium/Java/Cache/port.txt")));
        assertEquals("43595\n", written.get(folders.resolve("Kimchi/IdleRSC/Cache/port.txt")));
        assertEquals(true, written.get(folders.resolve("Radium/IdleRSC/accounts/Wren.properties"))
                .contains("account-server-custom-port=43596\n"));

        Release release = new Release(1, 1, "v3", null, java.util.List.of(), java.util.List.of(idle, client));
        ClientConfigs.tokenEverywhere(release, folders, "bcdefghij0123456789a");
        for (String realm : java.util.List.of("Kimchi", "Radium")) {
            assertEquals(true, Files.readString(folders.resolve(realm + "/IdleRSC/accounts/Wren.properties"))
                    .contains("account-password=bcdefghij0123456789a\n"), realm);
        }
        assertEquals("account-name=Wren\naccount-password=old\n", Files.readString(old), "a client's folder of no realm is left alone");
    }

    @Test
    void a_client_is_started_with_no_secret_in_its_arguments() {
        Release.Client c = new Release.Client("java", "Java client", "1", null, "Open_RSC_Client.jar", java.util.List.of(),
                java.util.List.of(), Release.Client.INSTALL, null, false, null, null, null);
        var cmd = Launch.command(c, Path.of("/i"), Path.of("/j/java"));
        assertEquals(java.util.List.of("/j/java", "-jar", "/i/Open_RSC_Client.jar"), cmd);
    }

    @Test
    void a_native_client_is_its_program_or_its_windows_build() throws Exception {
        Release.Client c = new Release.Client("plutonium", "Plutonium", "1", null, "plutonium", java.util.List.of(),
                java.util.List.of(), Release.Client.INSTALL, null, false, null, null, null);
        Path unix = Files.createDirectories(dir.resolve("unix"));
        Files.writeString(unix.resolve("plutonium"), "");
        assertEquals(java.util.List.of(unix.resolve("plutonium").toString()), Launch.command(c, unix, null));
        Path windows = Files.createDirectories(dir.resolve("windows"));
        Files.writeString(windows.resolve("plutonium.exe"), "");
        assertEquals(java.util.List.of(windows.resolve("plutonium.exe").toString()), Launch.command(c, windows, null));
    }

    private static ClientConfigs.Setup setup(String token, String played, String... names) {
        return new ClientConfigs.Setup(token, 43595, java.util.List.of(names), played, java.math.BigInteger.valueOf(65537),
                java.math.BigInteger.valueOf(1234567));
    }

    @Test
    void a_client_the_user_runs_by_hand_gets_its_folder_with_the_token_and_nothing_else_of_theirs_touched() throws Exception {
        Release.Client c = new Release.Client("plutonium", "Plutonium", "v3", null, "plutonium", java.util.List.of(),
                java.util.List.of(), Release.Client.ACCOUNT, "Plutonium", true, "scripts", "scripts", "plutonium");
        Path install = Files.createDirectories(dir.resolve("clients/plutonium/v3"));
        Files.writeString(install.resolve("plutonium"), "");
        Files.createDirectories(install.resolve("data"));
        Files.writeString(install.resolve("settings.toml"), "[server]\naddress = \"game.example:43235\"\n\n[data]\ndirectory = \"data\"\n");
        Path folders = dir.resolve("FastRSC");
        Path mine = Files.createDirectories(folders.resolve("Plutonium/scripts")).resolve("mine.py");
        Files.writeString(mine, "print('mine')\n");
        Path f = Launch.folder(c, install, null, folders, setup("abcdefghij0123456789", "Wren", "Wren", "Robin"), false);
        Path wren = f.resolve("accounts/Wren.toml");
        String wrenText = Files.readString(wren);
        assertEquals(true, wrenText.contains("pass = \"abcdefghij0123456789\"\nautologin = true\nenabled = true\n"), wrenText);
        assertEquals(true, wrenText.contains("[account]\n") && wrenText.contains("pass = \"abcdefghij0123456789\"\n"), wrenText);
        assertEquals(true, wrenText.contains("user = \"Wren\"\npass = \"abcdefghij0123456789\"\n"),
                "the password under the name, not in [script]: " + wrenText);
        assertEquals(true, wrenText.endsWith("\n[script]\nname = \"skip_tutorial.py\"\n"), "a stock script of no settings: " + wrenText);
        assertEquals(true, Files.readString(f.resolve("accounts/Robin.toml")).contains("enabled = false\n"));
        Files.writeString(wren, "[account]\nuser = \"Wren\"\npass = \"old\"\nenabled = false\n\n[script]\nname = \"x.py\"\n");
        Files.writeString(f.resolve("accounts/Mine.toml"), "[account]\nuser = \"Mine\"\n");
        Launch.folder(c, install, null, folders, setup("bcdefghij0123456789a", null, "Wren", "Robin"), false);
        assertEquals("[account]\nuser = \"Wren\"\npass = \"bcdefghij0123456789a\"\nenabled = false\n\n[script]\nname = \"x.py\"\n",
                Files.readString(wren), "only the password's line is the launcher's");
        assertEquals("[account]\nuser = \"Mine\"\npass = \"bcdefghij0123456789a\"\n", Files.readString(f.resolve("accounts/Mine.toml")),
                "an account the user added gets the token too");
        assertEquals("[server]\naddress = \"127.0.0.1:43595\"\n\n[data]\ndirectory = \"data\"\n", Files.readString(f.resolve("settings.toml")));
        assertEquals("{\"Exponent\":\"65537\",\"Modulus\":\"1234567\"}\n", Files.readString(install.resolve("data/RSA.json")));
        assertEquals(folders.resolve("Plutonium"), f);
        assertEquals(false, Files.exists(f.resolve("fastrsc-login.txt")));
        assertEquals(true, Files.isDirectory(f.resolve("scripts")));
        assertEquals("print('mine')\n", Files.readString(mine));
        if (Files.getFileStore(f).supportsFileAttributeView("posix")) {
            assertEquals("rw-------", java.nio.file.attribute.PosixFilePermissions.toString(Files.getPosixFilePermissions(wren)));
        }
        String run = Files.readString(f.resolve("run-plutonium.sh"));
        assertEquals(true, run.endsWith("cd \"$dir\" && exec '" + install.resolve("plutonium") + "' \"$@\"\n"), run);
    }

    @Test
    void play_enables_the_played_characters_plutonium_file_and_leaves_the_rest_of_its_bytes_and_the_others() throws Exception {
        Path install = Files.createDirectories(dir.resolve("clients/plutonium/v3"));
        Path f = Files.createDirectories(dir.resolve("FastRSC/Kimchi/Plutonium/accounts"));
        String wren = "# mine\r\n[account]\r\nuser = \"Wren\"\r\npass = \"old\"\r\nenabled = false  # off for now\r\n\r\n"
                + "[script]\r\nname = \"mine.py\"\r\nenabled = false";
        String robin = "[account]\nuser = \"Robin\"\npass = \"old\"\nenabled = false\n";
        String ash = "[account]\nuser = \"Ash\"\npass = \"old\"\nenabled = true\n";
        Files.writeString(f.resolve("Wren.toml"), wren);
        Files.writeString(f.resolve("Robin.toml"), robin);
        Files.writeString(f.resolve("Ash.toml"), ash);
        ClientConfigs.write("plutonium", f.getParent(), install, setup("abcdefghij0123456789", "wren", "Wren", "Robin", "Ash"));
        assertEquals(wren.replace("pass = \"old\"", "pass = \"abcdefghij0123456789\"").replace("enabled = false  # off for now",
                "enabled = true"), Files.readString(f.resolve("Wren.toml")), "the [account] line alone, the file's line breaks kept");
        assertEquals(robin.replace("old", "abcdefghij0123456789"), Files.readString(f.resolve("Robin.toml")), "still off");
        assertEquals(ash.replace("old", "abcdefghij0123456789"), Files.readString(f.resolve("Ash.toml")), "still on");

        Path none = f.resolveSibling("x").resolve("accounts");
        Files.createDirectories(none);
        Files.writeString(none.resolve("Wren.toml"), "[account]\nuser = \"Wren\"\n\n[script]\nname = \"mine.py\"\n");
        ClientConfigs.write("plutonium", none.getParent(), install, setup("abcdefghij0123456789", "Wren", "Wren"));
        assertEquals("[account]\nuser = \"Wren\"\npass = \"abcdefghij0123456789\"\nenabled = true\n\n[script]\nname = \"mine.py\"\n",
                Files.readString(none.resolve("Wren.toml")), "a file of no enabled line gets one in [account]");
    }

    @Test
    void each_realms_client_folder_holds_that_realms_characters_alone() throws Exception {
        Directory d = new Directory(List.of(), List.of(), new SiteApi.Me("user", "box", List.of(
                new SiteApi.Character("Wren", "kimchi", 3, 32, null), new SiteApi.Character("Robin", "kimchi", 3, 32, null),
                new SiteApi.Character("Wren", "radium", 3, 32, 2), new SiteApi.Character("Ash", "radium", 3, 32, null)),
                List.of()));
        Release.Client c = new Release.Client("plutonium", "Plutonium", "v3", null, "plutonium", List.of(), List.of(),
                Release.Client.ACCOUNT, "Plutonium", true, "scripts", "scripts", "plutonium");
        Path install = Files.createDirectories(dir.resolve("clients/plutonium/v3"));
        Places places = Places.of(Map.of(), "Linux", "amd64", "/h/u", dir.resolve("home"));
        java.math.BigInteger e = java.math.BigInteger.valueOf(65537);
        java.math.BigInteger m = java.math.BigInteger.valueOf(1234567);
        Path kimchi = Launch.folder(c, install, null, places.folders("kimchi"),
                ClientConfigs.Setup.of(d, "kimchi", "abcdefghij0123456789", 43595, "Robin", e, m), false);
        Path radium = Launch.folder(c, install, null, places.folders("radium"),
                ClientConfigs.Setup.of(d, "radium", "abcdefghij0123456789", 43596, "Ash", e, m), false);
        assertEquals(List.of("Robin.toml", "Wren.toml"), accounts(kimchi));
        assertEquals(List.of("Ash.toml", "Wren.toml"), accounts(radium));
        assertEquals(true, Files.readString(kimchi.resolve("accounts/Robin.toml")).contains("enabled = true\n"));
        assertEquals(true, Files.readString(kimchi.resolve("accounts/Wren.toml")).contains("enabled = false\n"));
        assertEquals(true, Files.readString(radium.resolve("accounts/Wren.toml")).contains("enabled = false\n"),
                "playing Ash in radium enables nothing in kimchi, and Robin's kimchi Play nothing here");
        assertEquals(true, Files.readString(kimchi.resolve("settings.toml")).contains("address = \"127.0.0.1:43595\"\n"));
        assertEquals(true, Files.readString(radium.resolve("settings.toml")).contains("address = \"127.0.0.1:43596\"\n"));

        Release release = new Release(1, 1, "v3", null, List.of(), List.of(c));
        ClientConfigs.tokenEverywhere(release, places.folders(), "bcdefghij0123456789a");
        for (Path f : List.of(kimchi.resolve("accounts/Wren.toml"), kimchi.resolve("accounts/Robin.toml"),
                radium.resolve("accounts/Wren.toml"), radium.resolve("accounts/Ash.toml"))) {
            assertEquals(true, Files.readString(f).contains("pass = \"bcdefghij0123456789a\"\n"), f.toString());
        }
        assertEquals(List.of("Robin.toml", "Wren.toml"), accounts(kimchi), "a Regenerate adds no realm's accounts to another's");
    }

    private static List<String> accounts(Path folder) throws java.io.IOException {
        try (var s = Files.list(folder.resolve("accounts"))) {
            return s.map(p -> p.getFileName().toString()).sorted().toList();
        }
    }

    @Test
    void each_client_is_pointed_at_the_realms_port() throws Exception {
        Path folders = dir.resolve("FastRSC");
        Path install = Files.createDirectories(dir.resolve("i"));
        Path java = folders.resolve("Java");
        ClientConfigs.write("java", java, install, setup("abcdefghij0123456789", "Wren", "Wren"));
        assertEquals("127.0.0.1\n", Files.readString(java.resolve("Cache/ip.txt")));
        assertEquals("43595\n", Files.readString(java.resolve("Cache/port.txt")));
        Path idle = folders.resolve("IdleRSC");
        ClientConfigs.write("idlersc", idle, install, setup("abcdefghij0123456789", "Wren", "Wren"));
        assertEquals("43595\n", Files.readString(idle.resolve("Cache/port.txt")));
        String account = Files.readString(idle.resolve("accounts/Wren.properties"));
        assertEquals(true, account.contains("account-name=Wren\n") && account.contains("account-password=abcdefghij0123456789\n")
                && account.contains("account-server-custom-port=43595\n"), account);
        Path apos = folders.resolve("APOS");
        Files.createDirectories(apos);
        Files.writeString(apos.resolve("bot.properties"), "font=x\nhost=game.example\n");
        ClientConfigs.write("apos", apos, install, setup("abcdefghij0123456789", "Wren", "Wren"));
        assertEquals("font=x\nhost=127.0.0.1\nport=43595\n", Files.readString(apos.resolve("bot.properties")));
        assertEquals(true, Files.readString(apos.resolve("accounts/Wren.properties")).endsWith("username=Wren\npassword=abcdefghij0123456789\n"));
        Path rsc = folders.resolve("rsc-c");
        ClientConfigs.write("rsc-c", rsc, install, setup("abcdefghij0123456789", "Wren", "Wren"));
        assertEquals("FastRSC 127.0.0.1 43595 00010001 0012d687\n", Files.readString(rsc.resolve("worlds.cfg")),
                "whole 32-bit words, as rsc-c's rsa_init takes them");
        String options = Files.readString(rsc.resolve("options.ini"));
        assertEquals(true, options.contains("password = abcdefghij0123456789\n") && options.contains("username = Wren\n"), options);
    }

    @Test
    void a_java_client_with_a_folder_is_told_it_and_its_accounts_made() throws Exception {
        Release.Client c = new Release.Client("apos", "APOS", "v3", "jdk-27", "bot.jar", java.util.List.of(),
                java.util.List.of(), Release.Client.ACCOUNT, "APOS", false, null, "script", "apos");
        Path install = dir.resolve("clients/apos/v3");
        Path folders = dir.resolve("FastRSC");
        Path f = Launch.folder(c, install, Path.of("/j/java"), folders, null, false);
        assertEquals(false, Files.exists(f.resolve("accounts")), "signed out: no accounts");
        assertEquals(true, Files.isDirectory(f.resolve("script")));
        Launch.folder(c, install, Path.of("/j/java"), folders, setup("abcdefghij0123456789", null, "Mr Wren", "../x"), false);
        assertEquals(true, Files.readString(f.resolve("accounts/Mr Wren.properties")).endsWith("username=Mr Wren\npassword=abcdefghij0123456789\n"));
        assertEquals(false, Files.exists(f.resolve("x.properties")), "a name that is not one is skipped");
        String run = Files.readString(f.resolve("run-apos.sh"));
        assertEquals(true, run.endsWith("cd \"$dir\" && exec '/j/java' \"-Dfastrsc.folder=$dir\" '-jar' '" + install.resolve("bot.jar") + "' \"$@\"\n"), run);
        String cmd = Files.readString(f.resolve(Launch.runScript(c, true)).getParent().resolve("run-apos.sh"));
        Launch.folder(c, install, Path.of("C:/j/javaw.exe"), folders, null, true);
        String windows = Files.readString(f.resolve("run-apos.cmd"));
        assertEquals(true, windows.contains("\"-Dfastrsc.folder=%~dp0.\" \"-jar\""), windows);
        assertEquals(java.util.List.of("/j/java", "-Dfastrsc.folder=" + f, "-jar", install.resolve("bot.jar").toString()),
                Launch.command(c, install, Path.of("/j/java"), f));
        assertEquals(true, cmd.equals(run));
    }

    @Test
    void a_bot_is_started_past_its_account_selector_for_the_character_played() throws Exception {
        Path folders = dir.resolve("FastRSC");
        Release.Client idle = new Release.Client("idlersc", "IdleRSC", "v3", "jdk-27", "IdleRSC.jar", java.util.List.of(),
                java.util.List.of(), Release.Client.ACCOUNT, "IdleRSC", false, null, "scripts", "idlersc");
        Path idleFolder = Launch.folder(idle, dir.resolve("clients/idlersc/v3"), Path.of("/j/java"), folders,
                setup("abcdefghij0123456789", "Mr Wren", "Mr Wren", "Robin"), false);
        assertEquals(java.util.List.of("--auto-start", "--account", "Mr Wren"), Launch.played(idle, idleFolder, "Mr Wren"));
        assertEquals(java.util.List.of("--auto-start", "--account", "Mr Wren"), Launch.played(idle, idleFolder, "mr wren"),
                "the account file as the folder names it");
        assertEquals(java.util.List.of(), Launch.played(idle, idleFolder, "Nobody"), "no file: the selector, as by hand");
        assertEquals(java.util.List.of(), Launch.played(idle, idleFolder, null));

        Release.Client apos = new Release.Client("apos", "APOS", "v3", "jdk-27", "bot.jar", java.util.List.of(),
                java.util.List.of(), Release.Client.ACCOUNT, "APOS", false, null, "script", "apos");
        Path aposFolder = Launch.folder(apos, dir.resolve("clients/apos/v3"), Path.of("/j/java"), folders,
                setup("abcdefghij0123456789", "Wren", "Wren"), false);
        assertEquals(java.util.List.of("--username=Wren"), Launch.played(apos, aposFolder, "Wren"));
        assertEquals(java.util.List.of(), Launch.played(apos, aposFolder, "Robin"), "APOS stops on a --username of no file");

        Release.Client client = new Release.Client("java", "Java client", "v3", "jdk-27", "Open_RSC_Client.jar",
                java.util.List.of(), java.util.List.of(), Release.Client.INSTALL, "Java", false, null, null, "java");
        assertEquals(java.util.List.of(), Launch.played(client, folders.resolve("Java"), "Wren"));
    }

    @Test
    void a_started_idlersc_is_given_its_account_on_its_command_line() throws Exception {
        org.junit.jupiter.api.Assumptions.assumeTrue(Files.getFileStore(dir).supportsFileAttributeView("posix"));
        Path install = Files.createDirectories(dir.resolve("clients/idlersc/v3"));
        Path program = install.resolve("idlersc");
        Files.writeString(program, "#!/bin/sh\nprintf '%s\\n' \"$@\" > args.txt\nprintf '%s\\n' \"$FASTRSC_CHARACTER\" \"$FASTRSC_AUTOLOGIN\" >> args.txt\n");
        Files.setPosixFilePermissions(program, PosixFilePermissions.fromString("rwx------"));
        Release.Client c = new Release.Client("idlersc", "IdleRSC", "v3", null, "idlersc", java.util.List.of(),
                java.util.List.of(), Release.Client.ACCOUNT, "IdleRSC", false, null, "scripts", "idlersc");
        Path folder = Launch.folder(c, install, null, dir.resolve("FastRSC"),
                setup("abcdefghij0123456789", "Wren", "Wren"), false);
        Process p = Launch.start(c, install, folder, null, folder, dir.resolve("token"), "Wren", dir.resolve("logs/idlersc.log"));
        assertEquals(0, p.waitFor());
        assertEquals("--auto-start\n--account\nWren\nWren\n1\n", Files.readString(folder.resolve("args.txt")),
                "its account on its command line, the character and the launch's login in its environment");
        assertEquals(false, Files.readString(folder.resolve("run-idlersc.sh")).contains(Launch.AUTOLOGIN),
                "a start by hand logs in by hand");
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
