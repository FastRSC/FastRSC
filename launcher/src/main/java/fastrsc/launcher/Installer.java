package fastrsc.launcher;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.DigestInputStream;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.stream.Stream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * A client's artifact installed from the release (docs/launcher.md §6): downloaded to a temporary file, its size and
 * SHA-256 checked against the signed manifest, then unpacked (a zip) or kept (any other file) into {@code
 * clients/<id>/<version>/}, which a marker holding the SHA-256 closes. An install whose marker matches is used as it is;
 * a half-made one is made again.
 */
final class Installer {

    static final String MARKER = ".installed";

    /**
     * How far an install is: {@code fraction} (0 to 1) of {@code artifact}'s download, check and unpacking together,
     * each its share of the time they are expected to take ({@link #DOWNLOAD}, {@link #CHECK}, the rest unpacking).
     */
    interface Progress {
        Progress NONE = (artifact, fraction) -> {};

        void at(Release.Artifact artifact, double fraction);
    }

    /** The download's share of an install, then the SHA-256 check's; unpacking takes the rest. */
    static final double DOWNLOAD = 0.9;
    static final double CHECK = 0.02;

    /**
     * The installs of {@code planned} as one measure, each its size's share of the whole, reported to {@code fraction}; an
     * artifact not planned is not counted.
     */
    static Progress across(java.util.List<Release.Artifact> planned, java.util.function.DoubleConsumer fraction) {
        double total = planned.stream().mapToDouble(a -> Math.max(1, a.size())).sum();
        java.util.Map<Release.Artifact, Double> at = new java.util.concurrent.ConcurrentHashMap<>();
        return (artifact, f) -> {
            if (!planned.contains(artifact)) {
                return;
            }
            at.put(artifact, f);
            double done = 0;
            for (var e : at.entrySet()) {
                done += Math.max(1, e.getKey().size()) * e.getValue();
            }
            fraction.accept(done / total);
        };
    }

    private final SiteApi site;
    private final Path clients;
    private final Progress progress;

    Installer(SiteApi site, Path clients) {
        this(site, clients, Progress.NONE);
    }

    Installer(SiteApi site, Path clients, Progress progress) {
        this.site = site;
        this.clients = clients;
        this.progress = progress;
    }

    /**
     * Where {@code client}'s {@code artifact} is installed, installed first if it is not; the client's other versions
     * removed ({@link OldInstalls}).
     */
    Path install(Release.Client client, Release.Artifact artifact) throws IOException {
        Path dir = install(clientDir(client), client.main(), artifact);
        removeOthers(dir, name -> true);
        return dir;
    }

    /** Whether {@code client}'s {@code artifact} is installed: {@link #install(Release.Client, Release.Artifact)} downloads nothing. */
    boolean installed(Release.Client client, Release.Artifact artifact) {
        return installed(clientDir(client), artifact);
    }

    /** Whether {@code runtime} is installed under {@code runtimes}: {@link #installRuntime} downloads nothing. */
    boolean installed(Release.Runtime runtime, Path runtimes) {
        return installed(runtimeDir(runtime, runtimes), runtime.artifact());
    }

    private Path clientDir(Release.Client client) {
        return clients.resolve(client.id()).resolve(client.version());
    }

    static Path runtimeDir(Release.Runtime runtime, Path runtimes) {
        return runtimes.resolve(runtime.id() + "-" + runtime.artifact().sha256().substring(0, 12));
    }

    static Path nativeDir(Release.Artifact cli, Path natives) {
        return natives.resolve(cli.sha256().substring(0, 12));
    }

    /**
     * The native fastrsc-cli {@code cli} installed under {@code natives} (once per content, by its SHA-256) as {@code
     * name}, executable: its program. Its other builds there are removed ({@link OldInstalls}).
     */
    Path installNative(Release.Artifact cli, Path natives, String name) throws IOException {
        Path dir = install(nativeDir(cli, natives), name, cli);
        removeOthers(dir, n -> n.matches("[0-9a-f]{12}"));
        return dir.resolve(name);
    }

    /**
     * The runtime {@code runtime} installed under {@code runtimes} (once per content, by its SHA-256), its programs made
     * executable; its {@code java}. The runtime's other builds there are removed ({@link OldInstalls}).
     */
    Path installRuntime(Release.Runtime runtime, Path runtimes) throws IOException {
        Path dir = install(runtimeDir(runtime, runtimes), null, runtime.artifact());
        String build = java.util.regex.Pattern.quote(runtime.id()) + "-[0-9a-f]{12}";
        removeOthers(dir, name -> name.matches(build));
        for (String sub : java.util.List.of("bin", "lib")) {
            Path d = dir.resolve(sub);
            if (Files.isDirectory(d) && java.nio.file.FileSystems.getDefault().supportedFileAttributeViews().contains("posix")) {
                try (Stream<Path> s = Files.list(d)) {
                    for (Path f : (Iterable<Path>) s::iterator) {
                        String n = f.getFileName().toString();
                        if (Files.isRegularFile(f) && (sub.equals("bin") || n.equals("jspawnhelper") || n.equals("jexec"))) {
                            Files.setPosixFilePermissions(f, java.nio.file.attribute.PosixFilePermissions.fromString("rwxr-xr-x"));
                        }
                    }
                }
            }
        }
        Path java = dir.resolve(runtime.java()).normalize();
        if (!java.startsWith(dir) || !Files.isRegularFile(java)) {
            throw new IOException("the runtime " + runtime.id() + " has no " + runtime.java());
        }
        return java;
    }

    /**
     * {@code artifact} installed into {@code dir}: a zip unpacked, any other file kept as {@code file}; used as it is when
     * its marker names its SHA-256.
     */
    Path install(Path dir, String file, Release.Artifact artifact) throws IOException {
        if (installed(dir, artifact)) {
            return dir;
        }
        Files.createDirectories(dir.getParent());
        Path tmp = Files.createTempFile(dir.getParent(), ".download", ".tmp");
        Path staging = null;
        try {
            site.downloadTo(artifact, tmp, (done, total) -> progress.at(artifact, DOWNLOAD * done / Math.max(1, total)));
            check(tmp, artifact, f -> progress.at(artifact, DOWNLOAD + CHECK * f));
            staging = Files.createTempDirectory(dir.getParent(), ".install");
            if (artifact.asset().endsWith(".zip")) {
                unzip(tmp, staging, f -> progress.at(artifact, DOWNLOAD + CHECK + (1 - DOWNLOAD - CHECK) * f));
            } else {
                Files.copy(tmp, staging.resolve(file == null ? "artifact" : file));
            }
            Path main = file == null ? null : staging.resolve(file).normalize();
            if (main != null && main.startsWith(staging) && Files.isRegularFile(main) && !file.endsWith(".jar")
                    && java.nio.file.FileSystems.getDefault().supportedFileAttributeViews().contains("posix")) {
                Files.setPosixFilePermissions(main, java.nio.file.attribute.PosixFilePermissions.fromString("rwxr-xr-x"));
            }
            Files.writeString(staging.resolve(MARKER), artifact.sha256() + "\n", StandardCharsets.US_ASCII);
            if (Files.exists(dir)) {
                delete(dir);
            }
            Files.createDirectories(dir.getParent());
            Files.move(staging, dir, StandardCopyOption.ATOMIC_MOVE);
            staging = null;
            progress.at(artifact, 1);
            return dir;
        } finally {
            Files.deleteIfExists(tmp);
            if (staging != null) {
                delete(staging);
            }
        }
    }

    static boolean installed(Path dir, Release.Artifact artifact) {
        Path marker = dir.resolve(MARKER);
        try {
            return Files.isRegularFile(marker) && Files.readString(marker, StandardCharsets.US_ASCII).strip().equals(artifact.sha256());
        } catch (IOException e) {
            return false;
        }
    }

    /** The installs beside {@code dir} that {@code ours} names removed ({@link OldInstalls}); what fails, the next tries again. */
    private static void removeOthers(Path dir, java.util.function.Predicate<String> ours) {
        try {
            OldInstalls.remove(dir, ours, new OldInstalls.Running());
        } catch (IOException e) {
            // the next install tries again
        }
    }

    /** {@code file} is {@code artifact}: its size and SHA-256 as the signed manifest says. */
    static void check(Path file, Release.Artifact artifact) throws IOException {
        check(file, artifact, f -> {});
    }

    /** {@link #check(Path, Release.Artifact)}, the share of the file read so far told to {@code read}. */
    static void check(Path file, Release.Artifact artifact, java.util.function.DoubleConsumer read) throws IOException {
        if (Files.size(file) != artifact.size()) {
            throw new IOException(artifact.asset() + " is " + Files.size(file) + " bytes, not the release's " + artifact.size());
        }
        String sha = sha256(file, read);
        if (!sha.equals(artifact.sha256())) {
            throw new IOException(artifact.asset() + " is not the file the release signed");
        }
    }

    static String sha256(Path file) throws IOException {
        return sha256(file, f -> {});
    }

    private static String sha256(Path file, java.util.function.DoubleConsumer read) throws IOException {
        MessageDigest d;
        try {
            d = MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
        try (InputStream in = new DigestInputStream(new Counted(Files.newInputStream(file), Files.size(file), read), d)) {
            in.transferTo(java.io.OutputStream.nullOutputStream());
        }
        return HexFormat.of().formatHex(d.digest());
    }

    /** {@code zip} unpacked into {@code into}; an entry that would land outside it is refused. */
    static void unzip(Path zip, Path into) throws IOException {
        unzip(zip, into, f -> {});
    }

    /** {@link #unzip(Path, Path)}, the share of the zip read so far told to {@code read}. */
    static void unzip(Path zip, Path into, java.util.function.DoubleConsumer read) throws IOException {
        Path root = into.toAbsolutePath().normalize();
        try (ZipInputStream in = new ZipInputStream(new java.io.BufferedInputStream(
                new Counted(Files.newInputStream(zip), Files.size(zip), read), 64 * 1024))) {
            for (ZipEntry e = in.getNextEntry(); e != null; e = in.getNextEntry()) {
                Path to = root.resolve(e.getName()).normalize();
                if (!to.startsWith(root) || to.equals(root)) {
                    throw new IOException("the archive's entry " + e.getName() + " lands outside its folder");
                }
                if (e.isDirectory()) {
                    Files.createDirectories(to);
                } else {
                    Files.createDirectories(to.getParent());
                    Files.copy(in, to, StandardCopyOption.REPLACE_EXISTING);
                }
            }
        }
    }

    /** A stream that tells {@code read} the share of its {@code size} bytes read so far, at each read. */
    private static final class Counted extends java.io.FilterInputStream {
        private final double size;
        private final java.util.function.DoubleConsumer read;
        private long count;

        Counted(InputStream in, long size, java.util.function.DoubleConsumer read) {
            super(in);
            this.size = Math.max(1, size);
            this.read = read;
        }

        @Override
        public int read() throws IOException {
            int b = super.read();
            if (b >= 0) {
                read.accept(++count / size);
            }
            return b;
        }

        @Override
        public int read(byte[] b, int off, int len) throws IOException {
            int n = super.read(b, off, len);
            if (n > 0) {
                count += n;
                read.accept(count / size);
            }
            return n;
        }
    }

    static void delete(Path dir) throws IOException {
        if (!Files.exists(dir)) {
            return;
        }
        try (Stream<Path> s = Files.walk(dir)) {
            for (Path p : (Iterable<Path>) s.sorted(Comparator.reverseOrder())::iterator) {
                Files.delete(p);
            }
        }
    }
}
