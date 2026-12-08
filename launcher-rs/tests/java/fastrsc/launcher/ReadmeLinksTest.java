package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;

/**
 * The public README's download links: each a {@code releases/latest/download/<asset>} link to an asset the release
 * workflow builds ({@code .github/release-assets.txt}'s {@code build} and {@code launcher} rows), and every launcher
 * package and fastrsc-cli archive among them but a macOS app's zip, the update beside its disk image; and the Flatpak's
 * {@code .flatpakref} on the Flatpak repository's site ({@code tools/launcher/flatpak-repo}).
 */
class ReadmeLinksTest {

    private static final Pattern LINK = Pattern.compile("https://github\\.com/FastRSC/FastRSC/releases/([^)\\s]*)");
    private static final String LATEST = "latest/download/";
    private static final String FLATPAKREF = "https://fastrsc.github.io/flatpak/io.github.fastrsc.Launcher.flatpakref";

    @Test
    void the_readme_links_each_launcher_package_of_the_latest_release() throws Exception {
        Set<String> built = new TreeSet<>();
        Set<String> launchers = new TreeSet<>();
        for (String line : Files.readAllLines(Path.of(System.getProperty("fastrsc.releaseAssets")), StandardCharsets.UTF_8)) {
            String[] f = line.strip().split("\\s+");
            if (line.isBlank() || line.startsWith("#") || f.length < 4) {
                continue;
            }
            if (f[3].equals("build") || f[3].equals("launcher")) {
                built.add(f[0]);
            }
            if (f[3].equals("launcher") && (f[0].startsWith("fastrsc-launcher") || f[0].startsWith("fastrsc-cli"))) {
                launchers.add(f[0]);
            }
        }
        assertTrue(launchers.containsAll(Set.of("fastrsc-launcher-linux-x64.tar.gz", "fastrsc-cli-linux-x64.tar.gz")),
                "the asset list is read: " + launchers);
        // A macOS app's zip is its update; its disk image beside it is the download.
        assertTrue(launchers.contains("fastrsc-launcher-macos-arm64.dmg"), "the macOS disk image is listed: " + launchers);
        launchers.removeIf(a -> a.endsWith(".zip") && launchers.contains(a.replaceFirst("\\.zip$", ".dmg")));

        String readme = Files.readString(Path.of(System.getProperty("fastrsc.readme")), StandardCharsets.UTF_8);
        Set<String> linked = new TreeSet<>();
        Matcher m = LINK.matcher(readme);
        while (m.find()) {
            String path = m.group(1);
            if (path.isEmpty() || path.equals("latest")) {
                continue;
            }
            assertTrue(path.startsWith(LATEST), "a download link names the latest release's asset: " + m.group());
            String asset = path.substring(LATEST.length());
            assertTrue(built.contains(asset), "a linked asset the release workflow builds: " + asset);
            linked.add(asset);
        }
        assertEquals(launchers, linked, "the README links every launcher package and fastrsc-cli archive, and nothing else");
        assertTrue(readme.contains("[Flatpak](" + FLATPAKREF + ")"), "the README links the Flatpak's .flatpakref");
    }
}
