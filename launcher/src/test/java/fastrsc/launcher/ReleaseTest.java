package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A release made and signed by {@link ReleaseTool} and read by the launcher (docs/launcher.md §6): taken only signed by a
 * trusted key, over its exact bytes, never older than one seen; its files named by their release's assets and checked by
 * their SHA-256.
 */
class ReleaseTest {

    @TempDir
    Path dir;

    private Path key;
    private byte[] pub;

    private Path zip(String name, String entry, String text) throws IOException {
        Path z = dir.resolve(name);
        try (ZipOutputStream out = new ZipOutputStream(Files.newOutputStream(z))) {
            out.putNextEntry(new ZipEntry(entry));
            out.write(text.getBytes(StandardCharsets.UTF_8));
            out.closeEntry();
        }
        return z;
    }

    private Path spec() throws IOException {
        zip("client.zip", "Open_RSC_Client.jar", "a jar");
        Path spec = dir.resolve("spec.json");
        Files.writeString(spec, "{\"tag\": \"v1\", \"clients\": [{\"id\": \"java\", \"name\": \"Java client\", \"version\": \"1\", \"runtime\": null,"
                + " \"main\": \"Open_RSC_Client.jar\", \"realms\": [\"authentic\"], \"artifacts\": [{\"file\": \"client.zip\"}]}]}");
        return spec;
    }

    private void keys() throws Exception {
        key = dir.resolve("secrets/release.ed25519");
        pub = ReleaseTool.keygen(key);
    }

    private Release read(Path downloads, List<byte[]> trusted, long lowest) throws Exception {
        return Release.verify(Files.readAllBytes(downloads.resolve(Release.FILE)),
                Files.readString(downloads.resolve(Release.SIGNATURE)), trusted, new Release.Seen(lowest, ""));
    }

    @Test
    void a_published_release_is_read_back_with_its_files() throws Exception {
        keys();
        assertEquals("rw-------", PosixFilePermissions.toString(Files.getPosixFilePermissions(key)), "the private key is the owner's alone");
        assertArrayEquals(pub, ReleaseTool.publicKey(key), "the public half is derived from the private key");
        Path downloads = dir.resolve("downloads");
        ReleaseTool.publish(key, spec(), downloads, 1);
        Release r = read(downloads, List.of(pub), 0);
        assertEquals(1, r.serial());
        Release.Client c = r.clients().get(0);
        assertEquals("java", c.id());
        Release.Artifact a = c.artifact("linux", "x64");
        assertEquals("client.zip", a.asset());
        Installer.check(downloads.resolve(a.asset()), a);
        assertEquals("https://github.com/FastRSC/FastRSC/releases/download/v1/client.zip",
                new SiteApi(URI.create("https://example.com"), URI.create(Main.RELEASE)).file(a).toString(),
                "read from the latest release, a file of the manifest's own tag");
        assertEquals("http://127.0.0.1:8080/downloads/client.zip",
                new SiteApi(URI.create("https://example.com"), URI.create("http://127.0.0.1:8080/downloads/")).file(a).toString(),
                "read from a folder, a file beside the manifest");

        ReleaseTool.publish(key, spec(), downloads, ReleaseTool.after(downloads.resolve(Release.FILE)));
        assertEquals(2, read(downloads, List.of(pub), 2).serial());
    }

    @Test
    void a_manifest_made_elsewhere_is_signed_as_it_is_and_read_back() throws Exception {
        keys();
        Path manifest = Files.createDirectories(dir.resolve("made")).resolve(Release.FILE);
        String text = "{\"format\":1,\"serial\":7,\"tag\":\"v7\",\"runtimes\":[],\"clients\":[{\"id\":\"java\","
                + "\"name\":\"Java client\",\"version\":\"1\",\"runtime\":null,\"main\":\"c.jar\",\"realms\":[\"kimchi\"],"
                + "\"artifacts\":[{\"os\":\"any\",\"arch\":\"any\",\"asset\":\"client-java.zip\",\"sha256\":\""
                + "0".repeat(64) + "\",\"size\":1}]}]}\n";
        Files.writeString(manifest, text);
        assertEquals(7, ReleaseTool.sign(key, manifest));
        assertEquals(text, Files.readString(manifest), "signed byte for byte as made");
        assertEquals(7, read(manifest.getParent(), List.of(pub), 0).serial());
        for (String elsewhere : List.of("https://example.com/client-java.zip", "../client-java.zip", "a/client-java.zip")) {
            Files.writeString(manifest, text.replace("\"client-java.zip\"", "\"" + elsewhere + "\""));
            assertThrows(IllegalArgumentException.class, () -> ReleaseTool.sign(key, manifest), "not an asset's name: " + elsewhere);
        }
        Files.writeString(manifest, text.replace("\"v7\"", "\"v7/../v6\""));
        assertThrows(IllegalArgumentException.class, () -> ReleaseTool.sign(key, manifest), "not a tag");
    }

    @Test
    void a_release_tampered_with_unsigned_or_older_is_refused() throws Exception {
        keys();
        Path downloads = dir.resolve("downloads");
        ReleaseTool.publish(key, spec(), downloads, 2);
        assertThrows(Release.Refused.class, () -> read(downloads, List.of(pub), 3), "older than one seen");

        byte[] other = ReleaseTool.keygen(dir.resolve("other.ed25519"));
        assertThrows(Release.Refused.class, () -> read(downloads, List.of(other), 0), "not a trusted key");

        Path manifest = downloads.resolve(Release.FILE);
        String text = Files.readString(manifest);
        Files.writeString(manifest, text.replace("Java client", "Java cliEnt"));
        assertThrows(Release.Refused.class, () -> read(downloads, List.of(pub), 0), "a byte changed");
        Files.writeString(manifest, text);
        assertEquals(2, read(downloads, List.of(pub), 0).serial());

        Files.writeString(downloads.resolve(Release.SIGNATURE), "fastrsc-release 1\nkey 00\nAAAA\n");
        assertThrows(Release.Refused.class, () -> read(downloads, List.of(pub), 0), "not its signature");
    }

    @Test
    void a_release_under_the_serial_taken_is_that_release_byte_for_byte_and_the_record_of_it_fails_loudly() throws Exception {
        keys();
        Path downloads = dir.resolve("downloads");
        ReleaseTool.publish(key, spec(), downloads, 5);
        byte[] taken = Files.readAllBytes(downloads.resolve(Release.FILE));
        Path record = dir.resolve("data/release.seen");
        assertEquals(Release.Seen.NONE, Release.Seen.read(record), "none before the first");
        Release r = Release.verify(taken, Files.readString(downloads.resolve(Release.SIGNATURE)), List.of(pub), Release.Seen.NONE);
        Release.Seen.of(r, taken).write(record);
        Release.Seen seen = Release.Seen.read(record);
        assertEquals(5, seen.serial());
        assertEquals(5, read5(downloads, seen).serial(), "the one taken, again");
        new Release.Seen(4, "0".repeat(64)).write(record);
        assertEquals(seen, Release.Seen.read(record), "the record never goes down, a slower launcher's write too");

        Path other = dir.resolve("other");
        Files.writeString(dir.resolve("spec.json"), Files.readString(dir.resolve("spec.json")).replace("Java client", "Another"));
        ReleaseTool.publish(key, dir.resolve("spec.json"), other, 5);
        assertThrows(Release.Refused.class, () -> read5(other, seen), "another release under the serial taken");
        ReleaseTool.publish(key, dir.resolve("spec.json"), other, 4);
        assertThrows(Release.Refused.class, () -> read5(other, seen), "an older one");
        ReleaseTool.publish(key, dir.resolve("spec.json"), other, 6);
        assertEquals(6, read5(other, seen).serial(), "a newer one");
        assertThrows(IllegalArgumentException.class, () -> ReleaseTool.publish(key, spec(), other, 0), "a serial is given, 1 or more");

        Files.writeString(record, "serial 5\nsha256 not-one\n");
        IOException unreadable = assertThrows(IOException.class, () -> Release.Seen.read(record), "never taken as none");
        assertTrue(unreadable.getMessage().contains("no update is taken"), unreadable.getMessage());
        Files.delete(record);
        Files.createDirectories(record);
        assertThrows(IOException.class, () -> Release.Seen.read(record), "a folder in its place is unreadable");
        assertThrows(IOException.class, () -> seen.write(record), "a write that fails says so");
    }

    private Release read5(Path downloads, Release.Seen seen) throws Exception {
        return Release.verify(Files.readAllBytes(downloads.resolve(Release.FILE)), Files.readString(downloads.resolve(Release.SIGNATURE)),
                List.of(pub), seen);
    }

    @Test
    void a_client_or_runtime_naming_a_path_out_of_its_folder_is_refused() throws Exception {
        keys();
        String good = "{\"format\":1,\"serial\":1,\"tag\":\"v1\",\"runtimes\":[{\"id\":\"jdk-27\",\"os\":\"linux\",\"arch\":\"x64\","
                + "\"asset\":\"r.zip\",\"sha256\":\"" + "0".repeat(64) + "\",\"size\":1,\"java\":\"bin/java\"}],\"clients\":[{\"id\":"
                + "\"java\",\"name\":\"J\",\"version\":\"1\",\"runtime\":\"jdk-27\",\"main\":\"Open_RSC_Client.jar\",\"realms\":[],"
                + "\"artifacts\":[]}]}";
        assertEquals(Release.Client.INSTALL, Release.parse(Json.object(good)).clients().get(0).workdir());
        assertEquals(Release.Client.ACCOUNT, Release.parse(Json.object(good.replace("\"artifacts\":[]",
                "\"workdir\":\"account\",\"artifacts\":[]"))).clients().get(0).workdir());
        assertThrows(IllegalArgumentException.class, () -> Release.parse(Json.object(good.replace("\"artifacts\":[]",
                "\"workdir\":\"..\",\"artifacts\":[]"))), "a workdir is install or account");
        for (String[] bad : List.of(new String[] {"Open_RSC_Client.jar", "../x.jar"}, new String[] {"Open_RSC_Client.jar", "/etc/x"},
                new String[] {"Open_RSC_Client.jar", "C:\\\\x.exe"}, new String[] {"Open_RSC_Client.jar", "a/../../x"},
                new String[] {"\"id\":\"jdk-27\"", "\"id\":\"../jdk\""}, new String[] {"bin/java", "../../bin/sh"},
                new String[] {"\"runtime\":\"jdk-27\"", "\"runtime\":\"..\""})) {
            assertThrows(IllegalArgumentException.class, () -> Release.parse(Json.object(good.replace(bad[0], bad[1]))), bad[1]);
        }
    }

    @Test
    void a_file_not_the_one_signed_and_an_archive_reaching_out_are_refused() throws Exception {
        keys();
        Path downloads = dir.resolve("downloads");
        ReleaseTool.publish(key, spec(), downloads, 1);
        Release.Artifact a = read(downloads, List.of(pub), 0).clients().get(0).artifacts().get(0);
        Path swapped = dir.resolve("swapped.zip");
        Files.copy(downloads.resolve(a.asset()), swapped);
        byte[] b = Files.readAllBytes(swapped);
        b[b.length - 1] ^= 1;
        Files.write(swapped, b);
        assertThrows(IOException.class, () -> Installer.check(swapped, a), "a byte changed");

        Path evil = zip("evil.zip", "../outside.txt", "out");
        Path into = Files.createDirectories(dir.resolve("into"));
        assertThrows(IOException.class, () -> Installer.unzip(evil, into));
        assertTrue(Files.notExists(dir.resolve("outside.txt")));
    }

    /** {@code .github/release-assets.txt}'s shape: a name, its os, its arch, where it comes from, what it is. */
    private static final String ASSETS = """
            # name os arch from contents
            fastrsc-launcher.jar                 any      any    launcher  the launcher's jar
            fastrsc-launcher-linux-x64.tar.gz    linux    x64    launcher  the launcher app
            fastrsc-launcher-windows-x64.exe     windows  x64    launcher  the installer
            fastrsc-launcher-macos-arm64.zip     macos    arm64  launcher  the app
            fastrsc-launcher-macos-x64.zip       macos    x64    launcher  the app
            fastrsc-cli-linux-x64                linux    x64    launcher  fastrsc-cli
            fastrsc-cli-linux-arm64              linux    arm64  launcher  fastrsc-cli
            fastrsc-cli-macos-arm64              macos    arm64  launcher  fastrsc-cli
            fastrsc-cli-macos-x64                macos    x64    launcher  fastrsc-cli
            fastrsc-cli-windows-x64.exe          windows  x64    launcher  fastrsc-cli
            fastrsc-cli-windows-arm64.exe        windows  arm64  launcher  fastrsc-cli
            runtime-linux-x64.zip                linux    x64    launcher  the clients' Java runtime
            runtime-windows-x64.zip              windows  x64    launcher  the clients' Java runtime
            runtime-macos-arm64.zip              macos    arm64  launcher  the clients' Java runtime
            runtime-macos-x64.zip                macos    x64    launcher  the clients' Java runtime
            client-java.zip                      any      any    build     OpenRSC's desktop client
            client-apos.zip                      any      any    build     APOS
            client-idlersc.zip                   any      any    build     IdleRSC
            plutonium-linux-x64.zip              linux    x64    build     Plutonium
            plutonium-windows-x64.zip            windows  x64    build     Plutonium
            plutonium-macos-arm64.zip            macos    arm64  build     Plutonium
            plutonium-macos-x64.zip              macos    x64    build     Plutonium
            rsc-c-linux-x64.zip                  linux    x64    build     rsc-c
            rsc-c-windows-x64.zip                windows  x64    build     rsc-c
            rsc-c-macos-arm64.zip                macos    arm64  build     rsc-c
            rsc-c-macos-x64.zip                  macos    x64    build     rsc-c
            SHA256SUMS                           any      any    build     every file's SHA-256
            """;

    @Test
    void a_releases_spec_comes_from_its_asset_list_and_its_files() throws Exception {
        keys();
        Path list = dir.resolve("release-assets.txt");
        Files.writeString(list, ASSETS);
        Path assets = Files.createDirectories(dir.resolve("draft"));
        var manifest = new java.util.jar.Manifest();
        manifest.getMainAttributes().put(java.util.jar.Attributes.Name.MANIFEST_VERSION, "1.0");
        manifest.getMainAttributes().put(java.util.jar.Attributes.Name.IMPLEMENTATION_VERSION, "1.2.3");
        try (var jar = new java.util.jar.JarOutputStream(Files.newOutputStream(assets.resolve("fastrsc-launcher.jar")), manifest)) {
            jar.putNextEntry(new ZipEntry("x"));
        }
        for (String name : List.of("runtime-linux-x64.zip", "runtime-windows-x64.zip", "runtime-macos-arm64.zip",
                "runtime-macos-x64.zip", "client-java.zip", "client-apos.zip", "client-idlersc.zip",
                "plutonium-linux-x64.zip", "plutonium-windows-x64.zip", "plutonium-macos-arm64.zip",
                "plutonium-macos-x64.zip", "rsc-c-linux-x64.zip", "rsc-c-windows-x64.zip", "rsc-c-macos-arm64.zip",
                "rsc-c-macos-x64.zip", "SHA256SUMS", "fastrsc-cli-linux-x64", "fastrsc-cli-linux-arm64",
                "fastrsc-cli-macos-arm64", "fastrsc-cli-macos-x64", "fastrsc-cli-windows-x64.exe",
                "fastrsc-cli-windows-arm64.exe", "fastrsc-launcher-windows-x64.exe", "fastrsc-launcher-macos-arm64.zip",
                "fastrsc-launcher-macos-x64.zip")) {
            Files.writeString(assets.resolve(name), name);
        }

        Path spec = assets.resolve(".release-spec.json");
        Files.writeString(spec, Json.write(ReleaseTool.spec(list, assets, "v4")));
        Path out = Files.createDirectories(dir.resolve("out"));
        ReleaseTool.publish(key, spec, out, 1);
        Release r = read(out, List.of(pub), 0);
        assertEquals("v4", r.tag());
        assertEquals("1.2.3", r.launcher().version(), "the version its jar names");
        assertEquals("fastrsc-launcher.jar", r.launcher().artifact().asset());
        assertEquals("jdk-27", r.launcher().runtime());
        assertEquals(List.of("linux-x64", "linux-arm64", "macos-arm64", "macos-x64", "windows-x64", "windows-arm64"),
                r.launcher().natives().stream().map(n -> n.os() + "-" + n.arch()).toList(), "a native fastrsc-cli a system");
        assertEquals(List.of("macos-app macos-arm64", "macos-app macos-x64", "windows-installer windows-x64"),
                r.launcher().packages().stream().map(p -> p.kind() + " " + p.artifact().os() + "-" + p.artifact().arch()).toList(),
                "the macOS apps and the Windows installer update whole");
        assertEquals("bin/javaw.exe", r.runtime("jdk-27", "windows", "x64").java());
        assertEquals("runtime-macos-x64.zip", r.runtime("jdk-27", "macos", "x64").artifact().asset());
        assertEquals(List.of("idlersc", "apos", "plutonium", "java", "rsc-c"),
                r.clients().stream().map(Release.Client::id).toList(), "the order the picker offers them in");
        Release.Client c = r.clients().get(3);
        assertEquals("java", c.id());
        assertEquals("v4", c.version(), "a client's version is its release's tag");
        Release.Artifact a = c.artifact("windows", "x64");
        assertEquals("client-java.zip", a.asset());
        Installer.check(assets.resolve(a.asset()), a);
        assertEquals(Release.Client.INSTALL, c.workdir());
        Release.Client rscC = r.clients().get(4);
        assertNull(rscC.runtime(), "a native build");
        assertEquals(List.of("authentic"), rscC.realms(), "the authentic protocol alone");
        assertEquals("rsc-c-windows-x64.zip", rscC.artifact("windows", "x64").asset());
        Release.Client idlersc = r.clients().get(0);
        assertEquals("jdk-27", idlersc.runtime());
        assertEquals(Release.Client.ACCOUNT, idlersc.workdir(), "a folder of its own per account");
        Release.Client apos = r.clients().get(1);
        assertEquals("jdk-27", apos.runtime());
        assertEquals(List.of("authentic"), apos.realms());
        assertEquals(Release.Client.ACCOUNT, apos.workdir(), "its settings and screenshots kept across versions");
        Release.Client plutonium = r.clients().get(2);
        assertNull(plutonium.runtime(), "a native build");
        assertEquals(Release.Client.ACCOUNT, plutonium.workdir());
        assertEquals("plutonium-macos-arm64.zip", plutonium.artifact("macos", "arm64").asset());
        assertEquals("plutonium-windows-x64.zip", plutonium.artifact("windows", "x64").asset());

        Files.delete(assets.resolve("runtime-macos-x64.zip"));
        assertThrows(IllegalArgumentException.class, () -> ReleaseTool.spec(list, assets, "v4"), "a file the catalog names is missing");
        Files.writeString(assets.resolve("runtime-macos-x64.zip"), "back");
        Files.writeString(list, ASSETS.replace("client-java.zip", "client-jav.zip"));
        assertThrows(IllegalArgumentException.class, () -> ReleaseTool.spec(list, assets, "v4"), "a file the asset list does not name");
    }

    @Test
    void the_native_fastrsc_cli_builds_are_the_launchers_natives_one_per_system() throws Exception {
        keys();
        Path list = dir.resolve("release-assets.txt");
        Files.writeString(list, """
                fastrsc-launcher.jar             any      any    launcher  the launcher's jar
                fastrsc-cli-linux-x64            linux    x64    launcher  fastrsc-cli
                fastrsc-cli-linux-arm64          linux    arm64  launcher  fastrsc-cli
                fastrsc-cli-windows-x64.exe      windows  x64    launcher  fastrsc-cli
                """);
        Path assets = Files.createDirectories(dir.resolve("draft"));
        var manifest = new java.util.jar.Manifest();
        manifest.getMainAttributes().put(java.util.jar.Attributes.Name.MANIFEST_VERSION, "1.0");
        manifest.getMainAttributes().put(java.util.jar.Attributes.Name.IMPLEMENTATION_VERSION, "1.2.3");
        try (var jar = new java.util.jar.JarOutputStream(Files.newOutputStream(assets.resolve("fastrsc-launcher.jar")), manifest)) {
            jar.putNextEntry(new ZipEntry("x"));
        }
        for (String name : List.of("fastrsc-cli-linux-x64", "fastrsc-cli-linux-arm64", "fastrsc-cli-windows-x64.exe")) {
            Files.writeString(assets.resolve(name), name);
        }
        var catalog = Json.object("{\"launcher\": {\"asset\": \"fastrsc-launcher.jar\", \"runtime\": null, \"natives\":"
                + " [\"fastrsc-cli-linux-x64\", \"fastrsc-cli-linux-arm64\", \"fastrsc-cli-windows-x64.exe\"]}}");
        Path spec = assets.resolve(".release-spec.json");
        Files.writeString(spec, Json.write(ReleaseTool.spec(list, assets, "v4", catalog)));
        Path out = Files.createDirectories(dir.resolve("out"));
        ReleaseTool.publish(key, spec, out, 1);
        Release r = read(out, List.of(pub), 0);
        assertEquals(List.of("linux-x64 fastrsc-cli-linux-x64", "linux-arm64 fastrsc-cli-linux-arm64",
                "windows-x64 fastrsc-cli-windows-x64.exe"),
                r.launcher().natives().stream().map(a -> a.os() + "-" + a.arch() + " " + a.asset()).toList());
        for (Release.Artifact a : r.launcher().natives()) {
            Installer.check(out.resolve(a.asset()), a);
        }

        String text = Files.readString(out.resolve(Release.FILE));
        String linux = "\"os\":\"linux\",\"arch\":\"x64\"";
        assertTrue(text.contains(linux), text);
        assertThrows(IllegalArgumentException.class, () -> Release.parse(Json.object(text.replace(
                "\"os\":\"linux\",\"arch\":\"arm64\"", linux))), "two for one system");
        assertThrows(IllegalArgumentException.class, () -> Release.parse(Json.object(text.replace(linux,
                "\"os\":\"any\",\"arch\":\"x64\""))), "a native build is for one system");
        Files.delete(assets.resolve("fastrsc-cli-linux-arm64"));
        assertThrows(IllegalArgumentException.class, () -> ReleaseTool.spec(list, assets, "v4", catalog), "a native the catalog names is missing");
    }

    @Test
    void the_packages_that_update_whole_are_the_launchers_packages_one_per_kind_and_system() throws Exception {
        keys();
        Path list = dir.resolve("release-assets.txt");
        Files.writeString(list, """
                fastrsc-launcher.jar               any      any    launcher  the launcher's jar
                fastrsc-launcher-macos-arm64.zip   macos    arm64  launcher  the app
                fastrsc-launcher-macos-x64.zip     macos    x64    launcher  the app
                fastrsc-launcher-windows-x64.exe   windows  x64    launcher  the installer
                """);
        Path assets = Files.createDirectories(dir.resolve("draft"));
        var manifest = new java.util.jar.Manifest();
        manifest.getMainAttributes().put(java.util.jar.Attributes.Name.MANIFEST_VERSION, "1.0");
        manifest.getMainAttributes().put(java.util.jar.Attributes.Name.IMPLEMENTATION_VERSION, "1.2.3");
        try (var jar = new java.util.jar.JarOutputStream(Files.newOutputStream(assets.resolve("fastrsc-launcher.jar")), manifest)) {
            jar.putNextEntry(new ZipEntry("x"));
        }
        for (String name : List.of("fastrsc-launcher-macos-arm64.zip", "fastrsc-launcher-macos-x64.zip", "fastrsc-launcher-windows-x64.exe")) {
            Files.writeString(assets.resolve(name), name);
        }
        var catalog = Json.object("{\"launcher\": {\"asset\": \"fastrsc-launcher.jar\", \"runtime\": null, \"packages\": ["
                + "{\"kind\": \"macos-app\", \"asset\": \"fastrsc-launcher-macos-arm64.zip\"},"
                + "{\"kind\": \"macos-app\", \"asset\": \"fastrsc-launcher-macos-x64.zip\"},"
                + "{\"kind\": \"windows-installer\", \"asset\": \"fastrsc-launcher-windows-x64.exe\"}]}}");
        Path spec = assets.resolve(".release-spec.json");
        Files.writeString(spec, Json.write(ReleaseTool.spec(list, assets, "v4", catalog)));
        Path out = Files.createDirectories(dir.resolve("out"));
        ReleaseTool.publish(key, spec, out, 1);
        Release.Launcher l = read(out, List.of(pub), 0).launcher();
        assertEquals(List.of("macos-app macos-arm64 fastrsc-launcher-macos-arm64.zip", "macos-app macos-x64 fastrsc-launcher-macos-x64.zip",
                "windows-installer windows-x64 fastrsc-launcher-windows-x64.exe"),
                l.packages().stream().map(p -> p.kind() + " " + p.artifact().os() + "-" + p.artifact().arch() + " " + p.artifact().asset()).toList());
        assertEquals("fastrsc-launcher-macos-x64.zip", l.packageFor(Release.Package.MACOS_APP, "macos", "x64").artifact().asset());
        assertEquals(null, l.packageFor(Release.Package.WINDOWS_INSTALLER, "windows", "arm64"));
        for (Release.Package p : l.packages()) {
            Installer.check(out.resolve(p.artifact().asset()), p.artifact());
        }

        String text = Files.readString(out.resolve(Release.FILE));
        assertThrows(IllegalArgumentException.class, () -> Release.parse(Json.object(text.replace(
                "\"os\":\"macos\",\"arch\":\"x64\"", "\"os\":\"macos\",\"arch\":\"arm64\""))), "two of a kind for one system");
        assertThrows(IllegalArgumentException.class, () -> Release.parse(Json.object(text.replace(
                "\"os\":\"windows\",\"arch\":\"x64\"", "\"os\":\"any\",\"arch\":\"x64\""))), "a package is for one system");
        assertEquals(List.of(), Release.parse(Json.object(text.replaceAll(",\"packages\":\\[[^]]*]", ""))).launcher().packages(),
                "a manifest with no packages");
    }

    @Test
    void the_launcher_trusts_one_more_key_only_for_a_release_on_this_machine() {
        String k = java.util.Base64.getEncoder().encodeToString(new byte[32]);
        assertEquals(ReleaseKeys.TRUSTED.size() + 1, Main.options(new String[] {"--release", "http://127.0.0.1:8080/downloads",
                "--trust-key", k}).trusted().size());
        assertEquals("http://127.0.0.1:8080/downloads/release.json", Main.options(new String[] {"--release",
                "http://127.0.0.1:8080/downloads"}).release().resolve(Release.FILE).toString());
        assertThrows(IllegalArgumentException.class, () -> Main.options(new String[] {"--site", "http://127.0.0.1:8080", "--trust-key", k}),
                "the release is GitHub's");
        assertThrows(IllegalArgumentException.class, () -> Main.options(new String[] {"--release", "http://example.com/r/"}),
                "a release elsewhere is reached over https");
        assertEquals(Main.RELEASE + Release.FILE, Main.options(new String[0]).release().resolve(Release.FILE).toString());
        assertThrows(IllegalArgumentException.class, () -> Main.options(new String[] {"--site", "http://example.com"}),
                "a site elsewhere is reached over https");
        assertEquals(ReleaseKeys.TRUSTED.size(), Main.options(new String[0]).trusted().size());
    }
}
