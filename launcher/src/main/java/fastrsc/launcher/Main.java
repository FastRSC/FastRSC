package fastrsc.launcher;

import java.net.InetAddress;
import java.net.URI;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.Locale;
import javax.swing.SwingUtilities;
import javax.swing.UIManager;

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
        Options o;
        try {
            o = options(args);
        } catch (IllegalArgumentException e) {
            System.err.println(e.getMessage());
            System.exit(2);
            return;
        }
        Places places = Places.current(o.home());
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
        SwingUtilities.invokeLater(() -> {
            if (!Theme.install()) {
                try {
                    UIManager.setLookAndFeel(UIManager.getSystemLookAndFeelClassName());
                } catch (ReflectiveOperationException | javax.swing.UnsupportedLookAndFeelException e) {
                    // the default look stays
                }
            }
            new Window(new SiteApi(o.site(), o.release()), places, o.trusted(), o.clientJava(), machineLabel(),
                    () -> Updater.restart(places, VERSION, o.trusted(), Launch.ownJava(), args)).show();
        });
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

    /** What this machine is called in the user's list: its host name, at most 64 characters. */
    static String machineLabel() {
        String name = System.getenv("COMPUTERNAME");
        if (name == null || name.isBlank()) {
            try {
                name = InetAddress.getLocalHost().getHostName();
            } catch (java.io.IOException e) {
                name = null;
            }
        }
        if (name == null || name.isBlank()) {
            name = "this computer";
        }
        name = name.strip().replaceAll("\\p{Cntrl}", "");
        return name.length() > 64 ? name.substring(0, 64) : name;
    }
}
