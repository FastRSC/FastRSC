package fastrsc.launcher;

import java.net.URI;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.OptionalInt;
import java.util.function.Supplier;

/**
 * The launcher (docs/launcher.md): double-clicked, it opens its window ({@link Window}). For a test:
 *
 * <pre>
 * java -jar fastrsc-launcher.jar [&lt;command&gt;] [--site &lt;url&gt;] [--release &lt;url&gt;] [--trust-key &lt;base64 Ed25519 public key&gt;]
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

    /** The version of a launcher built from source: a jar built with no release's version, or classes not from a jar. */
    static final String SOURCE = "source";

    /** This launcher's version, its jar's {@code Implementation-Version}; {@link #SOURCE} for classes not from a jar. */
    static final String VERSION = java.util.Objects.requireNonNullElse(Main.class.getPackage().getImplementationVersion(), SOURCE);

    /** Whether this launcher is built from source ({@link #isSourceBuild(String)}). */
    static boolean isSourceBuild() {
        return isSourceBuild(VERSION);
    }

    /**
     * Whether a launcher of version {@code version} is built from source: any version that is not a release's dotted
     * numbers. It runs its own classes always: it never hands over to an installed launcher and never updates itself.
     */
    static boolean isSourceBuild(String version) {
        return !Updater.isRelease(version);
    }

    /** The options that take a value; after a command, every other word is the command's own. */
    static final List<String> VALUED = List.of("--site", "--release", "--trust-key", "--home", "--client-java");

    /** The command line's options. */
    record Options(URI site, URI release, List<byte[]> trusted, Path home, Path clientJava) {}

    private Main() {}

    public static void main(String[] args) {
        Line line = line(args);
        String command = line.command();
        List<String> words = line.words();
        args = line.options();
        if (command != null) {
            System.setProperty("java.awt.headless", "true");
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
        if (newer != null && Updater.start(newer, VERSION, Map.of()) != null) {
            return;
        }
        // Swing is reached through Window alone, so the headless commands' classes load none of it.
        String label = MachineLabel.of(false);
        Window.open(new SiteApi(o.site(), o.release(), label), places, o.trusted(), o.clientJava(), label, token,
                env -> Updater.restart(places, VERSION, o.trusted(), Launch.ownJava(), given, env),
                () -> Updater.relaunch(Launch.ownJava(), given));
    }

    /**
     * A command with no window: run by the newer launcher installed, when there is one, as a child this one waits for,
     * so a service manager keeps one process to stop; else here, where {@code tunnel} updates the same way.
     */
    private static int headless(String command, List<String> words, Options o, Places places, MachineToken token,
            String[] options) {
        List<String> all = new ArrayList<>(List.of(command));
        all.addAll(words);
        all.addAll(List.of(options));
        String[] given = all.toArray(new String[0]);
        List<String> newer = Updater.handOver(places, VERSION, o.trusted(), Launch.ownJava(), given);
        Process next = newer == null ? null : Updater.start(newer, VERSION, Map.of());
        if (next != null) {
            return Updater.follow(next);
        }
        Updater.endWithParent();
        Supplier<OptionalInt> successor = () -> {
            Process p = Updater.restart(places, VERSION, o.trusted(), Launch.ownJava(), given, Map.of());
            return p == null ? OptionalInt.empty() : OptionalInt.of(Updater.follow(p));
        };
        String label = MachineLabel.of(true);
        return new Headless(new SiteApi(o.site(), o.release(), label), places, o.trusted(), token, label, VERSION, successor)
                .run(command, words);
    }

    /** A command line: its headless command or null, the command's own words, and the options. */
    record Line(String command, List<String> words, String[] options) {}

    static Line line(String[] args) {
        if (args.length == 0 || !Headless.COMMANDS.contains(args[0])) {
            return new Line(null, List.of(), args);
        }
        List<String> words = new ArrayList<>();
        List<String> options = new ArrayList<>();
        for (int i = 1; i < args.length; i++) {
            if (VALUED.contains(args[i])) {
                options.add(args[i]);
                if (i + 1 < args.length) {
                    options.add(args[++i]);
                }
            } else {
                words.add(args[i]);
            }
        }
        return new Line(args[0], List.copyOf(words), options.toArray(new String[0]));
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
}
