package fastrsc.launcher;

import java.net.URI;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.Locale;

/**
 * The launcher (docs/launcher.md): double-clicked, it opens its window ({@link Window}). For a test:
 *
 * <pre>
 * java -jar fastrsc-launcher.jar [ * java -jar fastrsc-launcher.jar [tunnel] [--sitelt;command * java -jar fastrsc-launcher.jar [tunnel] [--sitegt;] [--site &lt;url&gt;] [--release &lt;url&gt;] [--trust-key &lt;base64 Ed25519 public key&gt;]
 *     [--home &lt;dir&gt;] [--client-java &lt;java&gt;]
 * </pre>
 *
 * A first word of {@link Headless#COMMANDS} runs it with no window ({@link Headless}), loading no class of AWT or Swing:
 * {@code tunnel} signs in by a printed code and holds the realms' ports and the links until it is stopped.
 *
 * {@code --site} the website (the live one by default); {@code --release} the folder the release's manifest is read from
 * (the latest GitHub release's by default); {@code --trust-key} one more release key, taken only for a release on
 * loopback; {@code --home} one folder for the token, the settings and the clients in place of the system's; {@code
 * --client-java} the Java the clients run on in place of the release's runtime or the launcher's own.
 */
public final class Main {

    static final String SITE = "https://fastrsc.spud.best";

    /** The latest release's files (docs/launcher.md §6.1): GitHub answers each with the newest release's asset of that name. */
    static final String RELEASE = "https://github.com/FastRSC/FastRSC/releases/latest/download/";

    /** This launcher's version, its jar's {@code Implementation-Version}; 0 for classes not from the jar. */
    static final String VERSION = java.util.Objects.requireNonNullElse(Main.class.getPackage().getImplementationVersion(), "0");

    /** The command line's options. */
    record Options(URI site, URI release, List<byte[]> trusted, Path home, Path clientJava) {}

    private Main() {}

    public static void main(String[] args) {
        String command = args.length > 0 && Headless.COMMANDS.contains(args[0]) ? args[0] : null;
        List<String> words = new ArrayList<>();
        if (command != null) {
            System.setProperty("java.awt.headless", "true");
            List<String> options = new ArrayList<>();
            for (int i = 1; i < args.length; i++) {
                if (args[i].startsWith("--") && !args[i].equals("--update") && !args[i].equals("--regenerate")) {
                    options.add(args[i]);
                    if (i + 1 < args.length) {
                        options.add(args[++i]);
                    }
                } else {
                    words.add(args[i]);
                }
            }
            args = options.toArray(new String[0]);
        }
        Options o;
        try {
            o = options(args);
        } catch (IllegalArgumentException e) {
            System.err.println(e.getMessage());
            System.exit(2);
            return;
        }
        Places places = Places.current(o.home());
        MachineToken token;
        try {
            token = MachineToken.load(MachineToken.file(System.getenv(), places.folders()));
        } catch (java.io.IOException e) {
            System.err.println("The machine token cannot be read or written: " + e.getMessage());
            System.exit(1);
            return;
        }
        if (command != null) {
            System.exit(headless(command, words, o, places, token, args));
            return;
        }
        String[] given = args;
        List<String> newer = Updater.handOver(places, VERSION, o.trusted(), Launch.ownJava(), args);
        if (newer != null) {
            try {
                ProcessBuilder b = new ProcessBuilder(newer).inheritIO();
                b.environment().put(Updater.HANDED_OVER, VERSION);
                b.start();
                return;
            } catch (java.io.IOException e) {
                // this launcher runs on
            }
        }
        // Swing is reached through Window alone, so the headless commands' classes load none of it.
        Window.open(new SiteApi(o.site(), o.release()), places, o.trusted(), o.clientJava(), machineLabel(false), token,
                env -> Updater.restart(places, VERSION, o.trusted(), Launch.ownJava(), given, env),
                () -> Updater.relaunch(Launch.ownJava(), given));
    }

    /**
     * A command with no window: run by the newer launcher installed, when there is one, as a child this one waits for,
     * so a service manager keeps one process to stop; else here.
     */
    private static int headless(String command, List<String> words, Options o, Places places, MachineToken token,
            String[] options) {
        List<String> all = new ArrayList<>(List.of(command));
        all.addAll(words);
        all.addAll(List.of(options));
        List<String> newer = Updater.handOver(places, VERSION, o.trusted(), Launch.ownJava(), all.toArray(new String[0]));
        if (newer != null) {
            try {
                ProcessBuilder b = new ProcessBuilder(newer).inheritIO();
                b.environment().put(Updater.HANDED_OVER, VERSION);
                Process p = b.start();
                Runtime.getRuntime().addShutdownHook(new Thread(() -> {
                    p.destroy();
                    try {
                        p.waitFor();
                    } catch (InterruptedException e) {
                        Thread.currentThread().interrupt();
                    }
                }));
                return p.waitFor();
            } catch (java.io.IOException e) {
                // this launcher runs it
            } catch (InterruptedException e) {
                return 1;
            }
        }
        return new Headless(new SiteApi(o.site(), o.release()), places, o.trusted(), token, machineLabel(true)).run(command, words);
    }

    static Options options(String[] args) {
        URI site = URI.create(SITE);
        URI release = URI.create(RELEASE);
        List<byte[]> trusted = new ArrayList<>(ReleaseKeys.TRUSTED);
        byte[] extra = null;
        Path home = null;
        Path clientJava = null;
        for (int i = 0; i < args.length; i++) {
            String a = args[i];
            if (i + 1 >= args.length) {
                throw new IllegalArgumentException(
                        "usage: [<command>] [--site <url>] [--release <url>] [--trust-key <key>] [--home <dir>] [--client-java <java>]");
            }
            String v = args[++i];
            switch (a) {
                case "--site" -> site = URI.create(v);
                case "--release" -> release = URI.create(v.endsWith("/") ? v : v + "/");
                case "--trust-key" -> extra = Base64.getDecoder().decode(v);
                case "--home" -> home = Path.of(v);
                case "--client-java" -> clientJava = Path.of(v);
                default -> throw new IllegalArgumentException("unknown option " + a);
            }
        }
        if (!List.of("https", "http").contains(String.valueOf(site.getScheme())) || site.getHost() == null) {
            throw new IllegalArgumentException("--site is an http(s) URL: " + site);
        }
        if (site.getScheme().equals("http") && !loopback(site)) {
            throw new IllegalArgumentException("a site that is not on this machine is reached over https: " + site);
        }
        if (!List.of("https", "http").contains(String.valueOf(release.getScheme())) || release.getHost() == null
                || release.getScheme().equals("http") && !loopback(release)) {
            throw new IllegalArgumentException("--release is an https URL, or http on this machine: " + release);
        }
        if (extra != null) {
            if (!loopback(release)) {
                throw new IllegalArgumentException("--trust-key is taken only for a release on this machine");
            }
            if (extra.length != 32) {
                throw new IllegalArgumentException("--trust-key is a 32-byte Ed25519 public key in base64");
            }
            trusted.add(extra);
        }
        return new Options(site, release, List.copyOf(trusted), home, clientJava);
    }

    static boolean loopback(URI site) {
        String h = site.getHost().toLowerCase(Locale.ROOT);
        return h.equals("localhost") || h.equals("127.0.0.1") || h.equals("[::1]") || h.equals("::1");
    }

    /**
     * What this machine is called in the user's list: its system's name and {@code launcher}, {@code (headless)} after
     * it for the headless commands. Nothing of the machine's own, such as its host name, leaves it.
     */
    static String machineLabel(boolean headless) {
        String name = System.getProperty("os.name", "").replaceAll("[^\\p{Alnum} ]", "").strip();
        String os = name.toLowerCase(Locale.ROOT);
        String system = os.startsWith("windows") ? "Windows" : os.startsWith("mac") ? "macOS" : os.startsWith("linux") ? "Linux"
                : name.isEmpty() ? "Java" : name.substring(0, Math.min(32, name.length()));
        return system + " launcher" + (headless ? " (headless)" : "");
    }
}
