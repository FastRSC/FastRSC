package fastrsc.launcher;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.TimeUnit;

/**
 * What this machine is called in its user's list of sessions (docs/launcher.md §4.4): its system and {@code launcher},
 * {@code (headless)} after it for the headless commands, then {@code on} and its host name, such as {@code Linux launcher
 * (headless) on nas}; with no host name to read, the label without it. The host name is the system's own, read with no
 * lookup on the network, which can hang ({@code InetAddress.getLocalHost}).
 */
final class MachineLabel {

    /** The most characters of a label the website keeps (Launchers.LABEL_MAX). */
    static final int MAX = 64;
    /** The names a machine has before anyone names it. */
    private static final Set<String> UNNAMED = Set.of("localhost", "localhost.localdomain", "(none)");

    private MachineLabel() {}

    /** This machine's label, {@code headless} for the headless commands. */
    static String of(boolean headless) {
        String os = System.getProperty("os.name", "");
        return of(os, hostName(os, System.getenv()), headless);
    }

    /** The label of a machine whose {@code os.name} is {@code osName} and whose host name is {@code host}, null for none. */
    static String of(String osName, String host, boolean headless) {
        String label = system(osName) + " launcher" + (headless ? " (headless)" : "");
        String name = clean(host, MAX - (label + " on ").length());
        return name == null ? label : label + " on " + name;
    }

    private static String system(String osName) {
        String name = osName.replaceAll("[^\\p{Alnum} ]", "").strip();
        String os = name.toLowerCase(Locale.ROOT);
        return os.startsWith("windows") ? "Windows" : os.startsWith("mac") ? "macOS" : os.startsWith("linux") ? "Linux"
                : name.isEmpty() ? "Java" : name.substring(0, Math.min(32, name.length())).strip();
    }

    /**
     * {@code raw} as a label shows it: its first line, only its printable characters, each run of spaces one, stripped,
     * at most {@code max} characters, a pair of surrogates never split; null for nothing left or a machine not named.
     */
    static String clean(String raw, int max) {
        if (raw == null) {
            return null;
        }
        StringBuilder b = new StringBuilder();
        raw.strip().lines().findFirst().orElse("").codePoints().forEach(cp -> {
            if (Character.isWhitespace(cp) || Character.isSpaceChar(cp)) {
                if (!b.isEmpty() && b.charAt(b.length() - 1) != ' ') {
                    b.append(' ');
                }
            } else if (printable(cp)) {
                b.appendCodePoint(cp);
            }
        });
        String s = b.toString().strip();
        if (s.length() > max) {
            int end = Character.isHighSurrogate(s.charAt(max - 1)) ? max - 1 : max;
            s = s.substring(0, end).strip();
        }
        return s.isEmpty() || UNNAMED.contains(s.toLowerCase(Locale.ROOT)) ? null : s;
    }

    private static boolean printable(int cp) {
        int type = Character.getType(cp);
        return !Character.isISOControl(cp) && type != Character.FORMAT && type != Character.LINE_SEPARATOR
                && type != Character.PARAGRAPH_SEPARATOR && type != Character.SURROGATE && type != Character.PRIVATE_USE
                && type != Character.UNASSIGNED;
    }

    /**
     * The host name the system gives, unclean, or null: Windows' {@code COMPUTERNAME}; macOS's computer name ({@code
     * scutil}), else {@code HOST}; elsewhere the kernel's ({@code /proc/sys/kernel/hostname}, which a Flatpak's sandbox
     * shows too), else {@code /etc/hostname}, else {@code HOSTNAME}.
     */
    static String hostName(String osName, Map<String, String> env) {
        String os = osName.toLowerCase(Locale.ROOT);
        if (os.startsWith("windows")) {
            return env.get("COMPUTERNAME");
        }
        if (os.startsWith("mac")) {
            String name = scutil("ComputerName");
            return name != null ? name : env.get("HOST");
        }
        for (String file : new String[] {"/proc/sys/kernel/hostname", "/etc/hostname"}) {
            String name = read(Path.of(file));
            if (name != null && !name.isBlank()) {
                return name;
            }
        }
        return env.get("HOSTNAME");
    }

    private static String read(Path file) {
        try {
            return Files.isRegularFile(file) ? new String(Files.readAllBytes(file), StandardCharsets.UTF_8) : null;
        } catch (IOException | SecurityException e) {
            return null;
        }
    }

    /** {@code scutil --get key}'s answer within a second; null for none. */
    private static String scutil(String key) {
        try {
            Process p = new ProcessBuilder("scutil", "--get", key).redirectError(ProcessBuilder.Redirect.DISCARD).start();
            if (!p.waitFor(1, TimeUnit.SECONDS)) {
                p.destroyForcibly();
                return null;
            }
            String out = new String(p.getInputStream().readNBytes(1024), StandardCharsets.UTF_8);
            return p.exitValue() == 0 ? out : null;
        } catch (IOException e) {
            return null;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return null;
        }
    }
}
