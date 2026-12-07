package fastrsc.launcher;

import java.io.IOException;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.VarHandle;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.TimeUnit;
import java.util.stream.Stream;

/**
 * The package the launcher runs from, and its update as a whole (docs/launcher.md §6.9): a macOS app swapped for the
 * release's, the Windows installer's install upgraded by the release's installer, and the Flatpak left to {@code flatpak
 * update}. A launcher of none (the jar, the Linux tar.gz, the Windows zip) hands over to a newer jar ({@link Updater}).
 */
final class Packages {

    /** The Flatpak's id, as {@code flatpak update} names it. */
    static final String FLATPAK_ID = "io.github.fastrsc.Launcher";

    /** The folder the Windows installer installs in, under {@code %LOCALAPPDATA%} ({@code tools/launcher/windows-installer}). */
    static final String WINDOWS_INSTALL_DIR = "fastrsc-launcher";

    /** The leftovers of an update beside the app: this prefix and a random number. */
    static final String UPDATE_PREFIX = ".fastrsc-update-";

    private Packages() {}

    /** A package: its {@code kind} ({@link Release.Package}'s, {@link #FLATPAK} or {@link #NONE}) and its folder. */
    record Package(String kind, Path path) {}

    static final String FLATPAK = "flatpak";
    static final String NONE = "none";

    /**
     * The package this launcher runs from: the program its jpackage launcher names ({@code jpackage.app-path}); for a
     * launcher handed over to by an older one (§6.5), its parent's program while it runs, so a package an older launcher
     * left updates as a whole. Inside the Flatpak, a launcher handed over to stays one of none: a bundle installed with no
     * remote has no {@code flatpak update}.
     */
    static Package current() {
        String app = System.getProperty("jpackage.app-path");
        boolean handedOver = System.getenv(Updater.HANDED_OVER) != null;
        if (app == null && handedOver) {
            app = ProcessHandle.current().parent().flatMap(p -> p.info().command()).orElse(null);
        }
        return of(app, Places.os(System.getProperty("os.name", "")), !handedOver && Files.exists(Path.of("/.flatpak-info")),
                System.getenv("LOCALAPPDATA"));
    }

    /**
     * The package of the program {@code app} (null for none) on {@code os}: inside the Flatpak when {@code flatpak}; a
     * macOS app when it is {@code <name>.app/Contents/MacOS/<program>}; the Windows installer's install when its folder is
     * {@code <localAppData>\fastrsc-launcher}.
     */
    static Package of(String app, String os, boolean flatpak, String localAppData) {
        if (flatpak && os.equals("linux")) {
            return new Package(FLATPAK, null);
        }
        if (app == null) {
            return new Package(NONE, null);
        }
        if (os.equals("macos")) {
            Path bundle = appOf(Path.of(app));
            if (bundle != null) {
                return new Package(Release.Package.MACOS_APP, bundle);
            }
        }
        if (os.equals("windows") && localAppData != null) {
            String dir = app.replace('/', '\\');
            int cut = dir.lastIndexOf('\\');
            String installs = (localAppData.replace('/', '\\').replaceAll("\\\\+$", "") + "\\" + WINDOWS_INSTALL_DIR);
            if (cut > 0 && dir.substring(0, cut).toLowerCase(Locale.ROOT).equals(installs.toLowerCase(Locale.ROOT))) {
                return new Package(Release.Package.WINDOWS_INSTALLER, Path.of(dir.substring(0, cut)));
            }
        }
        return new Package(NONE, null);
    }

    /** The bundle of a program at {@code <name>.app/Contents/MacOS/<program>}; null for none. */
    static Path appOf(Path program) {
        Path macos = program.getParent();
        Path contents = macos == null ? null : macos.getParent();
        Path app = contents == null ? null : contents.getParent();
        if (app == null || app.getFileName() == null || !macos.getFileName().toString().equals("MacOS")
                || !contents.getFileName().toString().equals("Contents")
                || !app.getFileName().toString().toLowerCase(Locale.ROOT).endsWith(".app")) {
            return null;
        }
        return app;
    }

    /** What a launcher in package {@code p} says when it cannot update itself to {@code newer}; null when it can. */
    static String advice(Package p, String newer) {
        return p.kind().equals(FLATPAK) ? "FastRSC " + newer + " is out. Update it with: flatpak update " + FLATPAK_ID : null;
    }

    /** The release's file for package {@code p} on {@code os} and {@code arch}; null for none. */
    static Release.Artifact file(Release r, Package p, String os, String arch) {
        Release.Package f = r.launcher() == null ? null : r.launcher().packageFor(p.kind(), os, arch);
        return f == null ? null : f.artifact();
    }

    // ---- macOS ----

    /**
     * The release's app {@code a} (a zip of {@code fastrsc-launcher/<name>.app}) in place of {@code app}: downloaded beside
     * it and checked, unpacked by {@code ditto} into a new folder there, swapped with it in one step ({@link #swap}), the
     * old one left in that folder ({@link #deleteLeftover}). The app's name stays the user's.
     *
     * @return the folder holding the old app, to delete once the new one runs
     */
    static Path updateApp(SiteApi site, Release.Artifact a, Path app, Installer.Progress progress) throws IOException {
        Path dir = app.toAbsolutePath().getParent();
        deleteLeftovers(dir);
        Path work = Files.createTempDirectory(dir, UPDATE_PREFIX);
        try {
            Path zip = work.resolve("app.zip");
            site.downloadTo(a, zip, (done, total) -> progress.at(a, Installer.DOWNLOAD * done / Math.max(1, total)));
            Installer.check(zip, a, f -> progress.at(a, Installer.DOWNLOAD + Installer.CHECK * f));
            Path out = work.resolve("x");
            run(List.of("/usr/bin/ditto", "-x", "-k", zip.toString(), out.toString()), "ditto could not unpack the app");
            List<Path> apps;
            try (Stream<Path> s = Files.list(out.resolve("fastrsc-launcher"))) {
                apps = s.filter(p -> p.getFileName().toString().endsWith(".app") && Files.isDirectory(p)).toList();
            }
            if (apps.size() != 1) {
                throw new IOException("the release's zip holds " + apps.size() + " apps in fastrsc-launcher/, not one");
            }
            swap(apps.getFirst(), app);
            progress.at(a, 1);
            return work;
        } catch (IOException | RuntimeException e) {
            deleteLeftover(work);
            throw e;
        }
    }

    /** The command that starts {@code app}'s own program with {@code args}. */
    static List<String> appCommand(Path app, String[] args) {
        List<String> cmd = new ArrayList<>(List.of(app.resolve("Contents/MacOS/FastRSC").toString()));
        cmd.addAll(List.of(args));
        return cmd;
    }

    /** An update's folder deleted, the old app in it; what cannot be deleted is left to a later update. */
    static void deleteLeftover(Path work) {
        try {
            Installer.delete(work);
        } catch (IOException e) {
            // the next update deletes it
        }
    }

    /** The folders an update that ended part way left beside the app, an hour old or more (a younger one may be under way). */
    private static void deleteLeftovers(Path dir) {
        try (Stream<Path> s = Files.list(dir)) {
            long hourAgo = System.currentTimeMillis() - TimeUnit.HOURS.toMillis(1);
            for (Path p : s.filter(p -> p.getFileName().toString().startsWith(UPDATE_PREFIX)).toList()) {
                if (Files.getLastModifiedTime(p).toMillis() < hourAgo) {
                    deleteLeftover(p);
                }
            }
        } catch (IOException e) {
            // none read, none deleted
        }
    }

    /**
     * {@code a} and {@code b} swapped in one step where the file system can ({@code renameatx_np}'s {@code RENAME_SWAP}:
     * APFS, HFS+), else {@code b} moved aside and {@code a} into its place, the first move undone if the second fails.
     */
    static void swap(Path a, Path b) throws IOException {
        if (renameSwap(a, b)) {
            return;
        }
        Path aside = a.resolveSibling(a.getFileName() + ".old");
        Files.move(b, aside);
        try {
            Files.move(a, b);
        } catch (IOException e) {
            Files.move(aside, b);
            throw e;
        }
        Files.move(aside, a);
    }

    private static final int RENAME_SWAP = 0x2;
    private static final int AT_FDCWD = -2;
    private static final int ENOTSUP = 45;
    private static final int EINVAL = 22;

    /** macOS's {@code renameatx_np(RENAME_SWAP)}: true when swapped; false where it is not supported. */
    @SuppressWarnings("restricted")
    private static boolean renameSwap(Path a, Path b) throws IOException {
        if (!Places.os(System.getProperty("os.name", "")).equals("macos")) {
            return false;
        }
        Linker linker = Linker.nativeLinker();
        var call = linker.defaultLookup().find("renameatx_np");
        if (call.isEmpty()) {
            return false;
        }
        var errno = Linker.Option.captureCallState("errno");
        MethodHandle h = linker.downcallHandle(call.get(), FunctionDescriptor.of(ValueLayout.JAVA_INT, ValueLayout.JAVA_INT,
                ValueLayout.ADDRESS, ValueLayout.JAVA_INT, ValueLayout.ADDRESS, ValueLayout.JAVA_INT), errno);
        VarHandle err = Linker.Option.captureStateLayout().varHandle(java.lang.foreign.MemoryLayout.PathElement.groupElement("errno"));
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment state = arena.allocate(Linker.Option.captureStateLayout());
            int r = (int) h.invokeExact(state, AT_FDCWD, arena.allocateFrom(a.toString()), AT_FDCWD,
                    arena.allocateFrom(b.toString()), RENAME_SWAP);
            if (r == 0) {
                return true;
            }
            int e = (int) err.get(state, 0L);
            if (e == ENOTSUP || e == EINVAL) {
                return false;
            }
            throw new IOException(b + ": the swap failed (errno " + e + ")");
        } catch (IOException | RuntimeException e) {
            throw e;
        } catch (Throwable t) {
            throw new IOException(b + ": the swap failed: " + t, t);
        }
    }

    // ---- Windows ----

    /**
     * The release's installer {@code a}, downloaded into {@code dir} of the data folder and checked: its path. A file
     * already there with its SHA-256 is used as it is.
     */
    static Path installer(SiteApi site, Release.Artifact a, Path dir, Installer.Progress progress) throws IOException {
        Files.createDirectories(dir);
        Path exe = dir.resolve("FastRSC-" + a.sha256().substring(0, 12) + ".exe");
        if (Files.isRegularFile(exe)) {
            try {
                Installer.check(exe, a);
                progress.at(a, 1);
                return exe;
            } catch (IOException e) {
                Files.delete(exe);
            }
        }
        try (Stream<Path> s = Files.list(dir)) {
            for (Path p : s.toList()) {
                Files.deleteIfExists(p);
            }
        }
        Path tmp = Files.createTempFile(dir, ".download", ".tmp");
        try {
            site.downloadTo(a, tmp, (done, total) -> progress.at(a, Installer.DOWNLOAD * done / Math.max(1, total)));
            Installer.check(tmp, a, f -> progress.at(a, Installer.DOWNLOAD + Installer.CHECK * f));
            Files.move(tmp, exe);
        } finally {
            Files.deleteIfExists(tmp);
        }
        progress.at(a, 1);
        return exe;
    }

    /**
     * The command that upgrades the install with {@code exe}: Windows Installer's progress shown, nothing asked
     * ({@code /passive}), no restart. The installer ends every FastRSC and fastrsc-cli first and starts FastRSC once done
     * ({@code tools/launcher/wix/main.wxs}).
     */
    static List<String> installerCommand(Path exe, Path log) {
        return List.of(exe.toString(), "/passive", "/norestart", "/L*v", log.toString());
    }

    private static void run(List<String> cmd, String failed) throws IOException {
        Process p = new ProcessBuilder(cmd).redirectErrorStream(true).redirectOutput(ProcessBuilder.Redirect.DISCARD).start();
        try {
            if (!p.waitFor(5, TimeUnit.MINUTES)) {
                p.destroyForcibly();
                throw new IOException(failed + " within 5 minutes");
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IOException(failed + ": interrupted", e);
        }
        if (p.exitValue() != 0) {
            throw new IOException(failed + " (exit " + p.exitValue() + ")");
        }
    }
}
