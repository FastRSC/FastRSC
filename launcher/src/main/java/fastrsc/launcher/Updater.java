package fastrsc.launcher;

import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;

/**
 * The launcher updating itself and its runtime (docs/launcher.md §6.5). A release naming a newer launcher has its jar,
 * and the runtime it names, installed into the data folder, and {@code launcher/next.properties} written last. At the
 * next start the launcher that was double-clicked (the bootstrap) hands over to it: the newer jar on its runtime, in a
 * process of its own, once the release saved beside it checks against the bootstrap's own keys again and still names
 * that jar's SHA-256. The file the user started is never written.
 */
final class Updater {

    /** Set in the environment of a launcher handed over to, so it never hands over again. */
    static final String HANDED_OVER = "FASTRSC_LAUNCHER_HANDED_OVER";

    /** Set in the environment of a launcher handed over to: the file its splash goes on from ({@link Splash#handOver}). */
    static final String SPLASH = "FASTRSC_LAUNCHER_SPLASH";

    private Updater() {}

    /**
     * The JVM options of every launcher, the window's and the headless commands', as the packages' programs have them
     * ({@code tools/launcher/package}'s {@code JVM_OPTIONS}, docs/launcher.md §7), with native access for zstd-jni, which
     * a jar on the class path is not given by its manifest: the serial collector with a young generation of at most 16
     * MiB, so the heap's own overhead stays small however many clients are carried, and heap free ratios that give the
     * heap back after a full collection. No maximum heap: it grows with the clients carried.
     */
    static final List<String> JVM_OPTIONS = List.of("-XX:+UseSerialGC", "-XX:MaxNewSize=16m", "-XX:MinHeapFreeRatio=10",
            "-XX:MaxHeapFreeRatio=30", "-XX:+UseCompactObjectHeaders", "--enable-native-access=ALL-UNNAMED");

    /** Whether dotted version {@code a} is newer than {@code b}; a version that is not one is never newer. */
    static boolean newer(String a, String b) {
        int[] x = parse(a);
        int[] y = parse(b);
        if (x == null) {
            return false;
        }
        if (y == null) {
            return true;
        }
        for (int i = 0; i < Math.max(x.length, y.length); i++) {
            int p = i < x.length ? x[i] : 0;
            int q = i < y.length ? y[i] : 0;
            if (p != q) {
                return p > q;
            }
        }
        return false;
    }

    /** Whether {@code v} is a release's version: dotted numbers. */
    static boolean isRelease(String v) {
        return parse(v) != null;
    }

    private static int[] parse(String v) {
        if (v == null || !v.matches("[0-9]+(\\.[0-9]+){0,3}")) {
            return null;
        }
        String[] parts = v.split("\\.");
        int[] out = new int[parts.length];
        for (int i = 0; i < parts.length; i++) {
            out[i] = Integer.parseInt(parts[i]);
        }
        return out;
    }

    /**
     * The version of {@code release}'s launcher that a launcher of version {@code own} updates to before its window
     * opens: a newer one built for {@code os} and {@code arch}; null for none. A source build ({@link Main#isSourceBuild})
     * never updates, nor does a build numbered above every release.
     */
    static String updateAtStart(Release release, String own, String os, String arch) {
        if (Main.isSourceBuild(own)) {
            return null;
        }
        Release.Launcher l = release.launcher();
        return l != null && newer(l.version(), own) && l.artifact().fits(os, arch) ? l.version() : null;
    }

    /**
     * Whether a window open on release {@code shown} offers to restart for {@code latest}, a later release. An open
     * window never restarts by itself: its restart is the user's, and the start it makes updates.
     */
    static boolean offersRestart(Release shown, Release latest) {
        return shown != null && latest != null && latest.serial() > shown.serial();
    }

    /**
     * The latest release fetched and checked against {@code trusted} and the newest taken before ({@link Release.Seen});
     * neither recorded nor saved.
     */
    static Release fetch(SiteApi api, List<byte[]> trusted, Places places) throws IOException, Release.Refused {
        return fetched(api, trusted, places).release();
    }

    /**
     * The latest release fetched and checked as {@link #fetch} does, then taken: recorded as the newest seen before it is
     * used, and saved with its signature in the data folder.
     */
    static Release take(SiteApi api, List<byte[]> trusted, Places places) throws IOException, Release.Refused {
        Fetched f = fetched(api, trusted, places);
        Release r = f.release();
        try {
            Release.Seen.of(r, f.manifest()).write(places.seenFile());
        } catch (IOException e) {
            throw new IOException("The release " + r.serial() + " is not taken: its record could not be written (" + places.seenFile()
                    + "): " + e.getMessage(), e);
        }
        Files.createDirectories(places.data());
        Files.write(places.releaseFile(), f.manifest());
        Files.writeString(places.data().resolve(Release.SIGNATURE), f.signature(), StandardCharsets.US_ASCII);
        return r;
    }

    private record Fetched(Release release, byte[] manifest, String signature) {}

    private static Fetched fetched(SiteApi api, List<byte[]> trusted, Places places) throws IOException, Release.Refused {
        Release.Seen seen = Release.Seen.read(places.seenFile());
        byte[] manifest = api.download(Release.FILE, Release.MAX_BYTES);
        String sig = new String(api.download(Release.SIGNATURE, 4096), StandardCharsets.US_ASCII);
        return new Fetched(Release.verify(manifest, sig, trusted, seen), manifest, sig);
    }

    /** What {@link #install} downloads: the newer launcher's jar and its runtime, each unless installed. */
    static List<Release.Artifact> downloads(Release release, String own, Places places) {
        List<Release.Artifact> out = new ArrayList<>();
        Release.Launcher l = release.launcher();
        if (updateAtStart(release, own, places.os(), places.arch()) == null) {
            return out;
        }
        if (!Installer.installed(launcherDir(places, l), l.artifact())) {
            out.add(l.artifact());
        }
        Release.Runtime rt = l.runtime() == null ? null : release.runtime(l.runtime(), places.os(), places.arch());
        if (rt != null && !Installer.installed(Installer.runtimeDir(rt, places.data().resolve("runtimes")), rt.artifact())) {
            out.add(rt.artifact());
        }
        return out;
    }

    private static Path launcherDir(Places places, Release.Launcher l) {
        return places.data().resolve("launcher").resolve(l.version());
    }

    /**
     * {@code release}'s launcher installed when it is newer than {@code own}: its jar, and its runtime for this system;
     * true when one is ready for the next start.
     */
    static boolean install(Release release, String own, Places places, Installer installer) throws IOException {
        Release.Launcher l = release.launcher();
        if (updateAtStart(release, own, places.os(), places.arch()) == null) {
            return false;
        }
        Path dir = installer.install(launcherDir(places, l), "fastrsc-launcher.jar", l.artifact());
        Path java = null;
        if (l.runtime() != null) {
            Release.Runtime rt = release.runtime(l.runtime(), places.os(), places.arch());
            if (rt == null) {
                return false;
            }
            java = installer.installRuntime(rt, places.data().resolve("runtimes"));
        }
        Properties p = new Properties();
        p.setProperty("version", l.version());
        p.setProperty("jar", dir.resolve("fastrsc-launcher.jar").toString());
        p.setProperty("sha256", l.artifact().sha256());
        if (java != null) {
            p.setProperty("java", java.toString());
        }
        Path next = places.data().resolve("launcher/next.properties");
        Path tmp = Files.createTempFile(next.getParent(), ".next", ".tmp");
        try (Writer w = Files.newBufferedWriter(tmp, StandardCharsets.UTF_8)) {
            p.store(w, "fastrsc launcher: the newer launcher the next start hands over to");
        }
        Files.move(tmp, next, StandardCopyOption.REPLACE_EXISTING);
        return true;
    }

    /**
     * The command the bootstrap hands over with, or null to run on: a newer launcher installed, its jar's SHA-256 the one
     * the saved release names, that release signed by one of {@code trusted}.
     */
    static List<String> handOver(Places places, String own, List<byte[]> trusted, Path ownJava, String[] args) {
        return System.getenv(HANDED_OVER) != null ? null : newerLauncher(places, own, trusted, ownJava, args);
    }

    /**
     * A running launcher's restart into the newer one it has just installed: started, with this launcher's arguments, as
     * a handed-over launcher, {@code env} added to its environment; its process when it started, and this launcher should
     * end, else null. Its clients run on: each is a process of its own, its login written and its input closed at its
     * start, its output in a file (Launch.start).
     */
    static Process restart(Places places, String own, List<byte[]> trusted, Path ownJava, String[] args, java.util.Map<String, String> env) {
        List<String> cmd = newerLauncher(places, own, trusted, ownJava, args);
        return cmd == null ? null : start(cmd, own, env);
    }

    /**
     * {@code cmd}, a newer launcher's ({@link #handOver}, {@link #restart}), started as a launcher handed over to by
     * version {@code own}, {@code env} added to its environment; null when it did not start.
     */
    static Process start(List<String> cmd, String own, java.util.Map<String, String> env) {
        try {
            ProcessBuilder b = new ProcessBuilder(cmd).inheritIO();
            b.environment().remove(SPLASH);
            b.environment().put(HANDED_OVER, own);
            b.environment().putAll(env);
            return b.start();
        } catch (IOException e) {
            return null;
        }
    }

    /**
     * A headless launcher's wait for the launcher it handed over to, so a service manager keeps watching one process:
     * {@code successor}'s exit status. Stopped, this launcher stops {@code successor} and ends with its status.
     */
    static int follow(Process successor) {
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            successor.destroy();
            try {
                Runtime.getRuntime().halt(successor.waitFor());
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }, "successor"));
        try {
            return successor.waitFor();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return 1;
        }
    }

    /**
     * A headless launcher handed over to ends when the launcher that started it ends, however that one ended, so no
     * tunnel is left holding the ports.
     */
    static void endWithParent() {
        if (System.getenv(HANDED_OVER) != null) {
            ProcessHandle.current().parent().ifPresent(p -> p.onExit().thenRun(() -> System.exit(1)));
        }
    }

    /**
     * This launcher started again, as a fresh start, with {@code args}: its package's program when it has one ({@code
     * jpackage.app-path}), so the start updates the package as a whole (§6.9); else its classes on {@code ownJava}. True
     * when it started, and this one should end.
     */
    static boolean relaunch(Path ownJava, String[] args) {
        String app = System.getProperty("jpackage.app-path");
        List<String> cmd = new ArrayList<>();
        if (app != null) {
            cmd.add(app);
            cmd.addAll(List.of(args));
        } else {
            cmd.addAll(again(ownJava, System.getProperty("java.class.path"), args));
        }
        try {
            ProcessBuilder b = new ProcessBuilder(cmd).inheritIO();
            b.environment().remove(HANDED_OVER);
            b.environment().remove(SPLASH);
            b.start();
            return true;
        } catch (IOException e) {
            return false;
        }
    }

    /** The command that starts the launcher on {@code java} from {@code classPath} with {@code args}. */
    static List<String> again(Path java, String classPath, String[] args) {
        List<String> cmd = new ArrayList<>(List.of(java.toString()));
        cmd.addAll(JVM_OPTIONS);
        cmd.addAll(List.of("-cp", classPath, Main.class.getName()));
        cmd.addAll(List.of(args));
        return cmd;
    }

    /** What a source build says of {@code latest} in place of updating to it. */
    static String sourceBuildLine(Release latest) {
        return "Source build; the latest release is " + (latest.launcher() == null ? latest.tag() : latest.launcher().version()) + ".";
    }

    /**
     * The command that runs the newer launcher installed and checked, as {@link #handOver} describes; null for none, and
     * for a source build ({@link Main#isSourceBuild}), which runs itself.
     */
    private static List<String> newerLauncher(Places places, String own, List<byte[]> trusted, Path ownJava, String[] args) {
        if (Main.isSourceBuild(own)) {
            return null;
        }
        try {
            Path next = places.data().resolve("launcher/next.properties");
            if (!Files.isRegularFile(next)) {
                return null;
            }
            Properties p = new Properties();
            try (Reader r = Files.newBufferedReader(next, StandardCharsets.UTF_8)) {
                p.load(r);
            }
            String version = p.getProperty("version");
            if (!newer(version, own)) {
                return null;
            }
            Release release = Release.verify(Files.readAllBytes(places.releaseFile()),
                    Files.readString(places.data().resolve(Release.SIGNATURE), StandardCharsets.US_ASCII), trusted,
                    Release.Seen.read(places.seenFile()));
            Release.Launcher l = release.launcher();
            Path jar = Path.of(p.getProperty("jar", ""));
            if (l == null || !l.version().equals(version) || !l.artifact().sha256().equals(p.getProperty("sha256"))
                    || !Files.isRegularFile(jar) || !Installer.sha256(jar).equals(l.artifact().sha256())) {
                return null;
            }
            String java = p.getProperty("java");
            List<String> cmd = new ArrayList<>();
            cmd.add(java != null && Files.isRegularFile(Path.of(java)) ? java : ownJava.toString());
            cmd.addAll(JVM_OPTIONS);
            cmd.add("-cp");
            cmd.add(jar.toString());
            cmd.add(Main.class.getName());
            cmd.addAll(List.of(args));
            return cmd;
        } catch (IOException | Release.Refused | RuntimeException e) {
            return null;
        }
    }
}
