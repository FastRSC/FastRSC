package fastrsc.launcher;

import java.nio.file.Path;
import java.util.Locale;
import java.util.Map;

/**
 * Where the launcher keeps things on this machine (docs/launcher.md §5.1), and which system and processor it is on.
 * {@code config} holds the machine token and the settings; {@code data} the installed clients, the last verified release
 * and the logs; {@code folders}, {@code ~/FastRSC}, the machine token's file, the launcher's readme and the values it
 * refers to ({@link #README_FILE}, {@link #LAUNCHER_FILE}), and a folder a realm ({@link #folders(String)}), which holds
 * its characters' files ({@link Characters}) and a folder for each client the user runs and edits the files of ({@link
 * Release.Client#folder}). A home given on the command line holds all three, for a test.
 */
record Places(Path config, Path data, Path folders, String os, String arch) {

    static Places of(Map<String, String> env, String osName, String osArch, String userHome, Path home) {
        String os = os(osName);
        String arch = arch(osArch);
        if (home != null) {
            return new Places(home.resolve("config"), home.resolve("data"), home.resolve("FastRSC"), os, arch);
        }
        Path h = Path.of(userHome);
        Path folders = h.resolve("FastRSC");
        switch (os) {
            case "windows": {
                Path roaming = env.containsKey("APPDATA") ? Path.of(env.get("APPDATA")) : h.resolve("AppData/Roaming");
                Path local = env.containsKey("LOCALAPPDATA") ? Path.of(env.get("LOCALAPPDATA")) : h.resolve("AppData/Local");
                return new Places(roaming.resolve("fastrsc"), local.resolve("fastrsc"), folders, os, arch);
            }
            case "macos": {
                Path support = h.resolve("Library/Application Support/fastrsc");
                return new Places(support, support, folders, os, arch);
            }
            default: {
                String config = env.get("XDG_CONFIG_HOME");
                String data = env.get("XDG_DATA_HOME");
                return new Places((config == null || config.isBlank() ? h.resolve(".config") : Path.of(config)).resolve("fastrsc"),
                        (data == null || data.isBlank() ? h.resolve(".local/share") : Path.of(data)).resolve("fastrsc"), folders, os,
                        arch);
            }
        }
    }

    static Places current(Path home) {
        return of(System.getenv(), System.getProperty("os.name", ""), System.getProperty("os.arch", ""),
                System.getProperty("user.home", "."), home);
    }

    /** The manifest's name of a system: {@code windows}, {@code macos} or {@code linux} (any other Unix too). */
    static String os(String osName) {
        String n = osName.toLowerCase(Locale.ROOT);
        if (n.startsWith("windows")) {
            return "windows";
        }
        if (n.startsWith("mac") || n.startsWith("darwin")) {
            return "macos";
        }
        return "linux";
    }

    /** The manifest's name of a processor: {@code arm64} or {@code x64}. */
    static String arch(String osArch) {
        String a = osArch.toLowerCase(Locale.ROOT);
        return a.equals("aarch64") || a.equals("arm64") ? "arm64" : "x64";
    }

    Path machineFile() {
        return config.resolve("launcher.properties");
    }

    Path settingsFile() {
        return config.resolve("settings.properties");
    }

    Path clients() {
        return data.resolve("clients");
    }

    /** The folders of the clients that run in one of their own per account. */
    Path instances() {
        return data.resolve("instances");
    }

    /**
     * The folder of {@code realm}'s clients' folders: {@code ~/FastRSC/<Realm>}, the realm's key as the launcher shows
     * it ({@link #realmFolder}).
     */
    Path folders(String realm) {
        return folders.resolve(realmFolder(realm));
    }

    /** How a client uses the launcher, for a person or a coding agent, in {@code ~/FastRSC} ({@link FolderFiles}). */
    static final String README_FILE = "README.md";
    /** This machine's values the readme refers to, in {@code ~/FastRSC} ({@link FolderFiles}). */
    static final String LAUNCHER_FILE = "launcher.json";

    private static final java.util.regex.Pattern RESERVED = java.util.regex.Pattern.compile(
            "(?i)(con|prn|aux|nul|com[0-9]|lpt[0-9])(\\..*)?|" + java.util.regex.Pattern.quote(README_FILE) + "|"
                    + java.util.regex.Pattern.quote(LAUNCHER_FILE));

    /**
     * The name of {@code realm}'s folder, the same on every system: its key with its first letter capital, as the
     * launcher's tabs show it ({@code Kimchi}). So that Windows, macOS and Linux all take it, each character but a
     * letter, a digit, a space, {@code .}, {@code _} or {@code -} is made {@code _} and the dots and spaces it starts or
     * ends with dropped first, and {@code _} is put before a name left empty, one Windows keeps for a device ({@code
     * Con}, {@code Com1}), or one of the launcher's own files beside the realms' folders ({@link #README_FILE}, {@link
     * #LAUNCHER_FILE}, any case).
     */
    static String realmFolder(String realm) {
        String name = realm.replaceAll("[^A-Za-z0-9 ._-]", "_").replaceAll("^[. ]+|[. ]+$", "");
        name = name.isEmpty() ? name : name.substring(0, 1).toUpperCase(Locale.ROOT) + name.substring(1);
        return name.isEmpty() || RESERVED.matcher(name).matches() ? "_" + name : name;
    }

    Path logs() {
        return data.resolve("logs");
    }

    Path releaseFile() {
        return data.resolve("release.json");
    }

    /** The record of the newest release taken (docs/launcher.md §6.2), its serial and its manifest's SHA-256. */
    Path seenFile() {
        return data.resolve("release.seen");
    }
}
