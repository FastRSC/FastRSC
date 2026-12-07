package fastrsc.launcher;

import java.net.URI;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The launcher (docs/launcher.md): double-clicked, it opens its window ({@link Window}). For a test:
 *
 * <pre>
 * java -jar fastrsc-launcher.jar [--site &lt;url&gt;] [--release &lt;url&gt;] [--trust-key &lt;base64 Ed25519 public key&gt;]
 *     [--home &lt;dir&gt;] [--client-java &lt;java&gt;]
 * </pre>
 *
 * {@code --site} the website (the live one by default); {@code --release} the folder the release's manifest is read from
 * (the latest GitHub release's by default); {@code --trust-key} one more release key, taken only for a release on
 * loopback; {@code --home} one folder for the token, the settings and the clients in place of the system's; {@code
 * --client-java} the Java the clients run on in place of the release's runtime or the launcher's own. The tunnel is the
 * native fastrsc-cli's, the window's child ({@link CliTunnel}), given the website and the home folder.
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

    /** fastrsc-cli's address for the realms' ports, which the window's child is not given: its ports are on 127.0.0.1. */
    static final String BIND_ENV = "FASTRSC_BIND";
    /** Set to anything, fastrsc-cli never updates itself: the window's child, which the window's update updates. */
    static final String NO_UPDATE_ENV = "FASTRSC_NO_UPDATE";

    /** The command line's options. */
    record Options(URI site, URI release, List<byte[]> trusted, Path home, Path clientJava) {}

    private Main() {}

    public static void main(String[] args) {
        Options o;
        try {
            o = options(args);
        } catch (IllegalArgumentException e) {
            System.err.println(e.getMessage());
            System.exit(2);
            return;
        }
        Places places = Places.current(o.home());
        if (Instance.holdWindow(places.data(), Updater.predecessor(), Window::raise)) {
            return;
        }
        MachineToken token;
        try {
            token = MachineToken.load(MachineToken.file(System.getenv(), places.folders()));
        } catch (java.io.IOException e) {
            System.err.println("The machine token cannot be read or written: " + e.getMessage());
            System.exit(1);
            return;
        }
        List<String> newer = Updater.handOver(places, VERSION, o.trusted(), Launch.ownJava(), args);
        if (newer != null && Updater.start(newer, VERSION, Map.of()) != null) {
            return;
        }
        List<String> cli = new ArrayList<>(List.of("--site", o.site().toString()));
        if (o.home() != null) {
            cli.addAll(List.of("--home", o.home().toAbsolutePath().toString()));
        }
        Window.open(new SiteApi(o.site(), o.release()), places, o.trusted(), o.clientJava(), cli, token,
                env -> Updater.restart(places, VERSION, o.trusted(), Launch.ownJava(), args, env),
                () -> Updater.relaunch(Launch.ownJava(), args), args);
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
                        "usage: [--site <url>] [--release <url>] [--trust-key <key>] [--home <dir>] [--client-java <java>]");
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
