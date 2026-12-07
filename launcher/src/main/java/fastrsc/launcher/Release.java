package fastrsc.launcher;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.security.PublicKey;
import java.security.Signature;
import java.security.spec.X509EncodedKeySpec;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;

/**
 * The signed release manifest (docs/launcher.md §6.2, §6.3): {@code release.json}, and {@code release.json.sig} holding
 * an Ed25519 signature of its exact bytes by a key the launcher trusts. Only a manifest whose signature checks is read.
 */
record Release(int format, long serial, String tag, Launcher launcher, List<Runtime> runtimes, List<Client> clients) {

    static final String FILE = "release.json";
    static final String SIGNATURE = "release.json.sig";
    static final String SIGNATURE_HEAD = "fastrsc-release 1";
    /** The largest manifest read. */
    static final long MAX_BYTES = 1 << 20;

    /**
     * A file of the release: its asset's name in the release {@code tag} (docs/launcher.md §6.1), its SHA-256 and size, and
     * the system it is for.
     */
    record Artifact(String os, String arch, String tag, String asset, String sha256, long size) {

        boolean fits(String os, String arch) {
            return (this.os.equals("any") || this.os.equals(os)) && (this.arch.equals("any") || this.arch.equals(arch));
        }
    }

    /**
     * A Java runtime (a jlinked JDK, docs/launcher.md §7): its zip per system, and its {@code java} inside. The clients
     * that need one run on it, and so does the launcher once it has updated itself.
     */
    record Runtime(String id, Artifact artifact, String java) {}

    /**
     * A package of the launcher that updates whole (docs/launcher.md §6.9): {@link #MACOS_APP}, a zip of {@code
     * fastrsc-launcher/FastRSC.app}, or {@link #WINDOWS_INSTALLER}, the installer.
     */
    record Package(String kind, Artifact artifact) {

        static final String MACOS_APP = "macos-app";
        static final String WINDOWS_INSTALLER = "windows-installer";
    }

    /**
     * The launcher's own build: its version, its jar, the runtime it runs on (null for the one it has), the native
     * {@code fastrsc-cli} builds of that version, one per system that has one ({@code natives}; docs/launcher.md §6.8),
     * which this launcher reads but never runs, and the packages that update whole ({@code packages}, one per kind and
     * system; §6.9).
     */
    record Launcher(String version, Artifact artifact, String runtime, List<Artifact> natives, List<Package> packages) {

        Launcher(String version, Artifact artifact, String runtime) {
            this(version, artifact, runtime, List.of(), List.of());
        }

        /** The package of {@code kind} for {@code os} and {@code arch}; null for none. */
        Package packageFor(String kind, String os, String arch) {
            return packages.stream().filter(p -> p.kind().equals(kind) && p.artifact().fits(os, arch)).findFirst().orElse(null);
        }
    }

    /**
     * A client: its id, name, version, the runtime it runs on (null for a native build), its jar or executable ({@code
     * main}), the realms it plays, its artifacts, and the folder it runs in ({@code workdir}): {@link #INSTALL}, its
     * install's, or {@link #ACCOUNT}, one of its own for each account, kept from version to version. A client with a
     * {@code folder} (null for none) keeps its user's own files in that folder of {@link Places#folders}, which the
     * launcher never changes but for the script that runs it there and, for one the user runs by hand ({@code byHand}),
     * its login file; a launcher that knows neither key runs it in its {@code workdir} as ever, so they are apart.
     * {@code examples} (null for none) is the folder of the install that holds its stock scripts' sources, which the
     * launcher lays out in the user's folder as {@code examples/}; {@code scripts} (null for none), the folder of the
     * user's folder the client reads the user's own scripts from, which the launcher makes when it is missing; {@code
     * accounts} (null for none), the form of the client's own account files, one for each of the user's characters,
     * their passwords the launcher's token ({@link Launch#accounts}).
     */
    record Client(String id, String name, String version, String runtime, String main, List<String> realms, List<Artifact> artifacts,
            String workdir, String folder, boolean byHand, String examples, String scripts, String accounts) {

        static final String INSTALL = "install";
        static final String ACCOUNT = "account";

        Artifact artifact(String os, String arch) {
            for (Artifact a : artifacts) {
                if (a.fits(os, arch)) {
                    return a;
                }
            }
            return null;
        }
    }

    /**
     * The newest release this launcher has taken: its serial and its manifest's SHA-256, kept in a file of its own
     * ({@link Places#seenFile}), so a release older than it, or another under its serial, is refused (docs/launcher.md
     * §6.2). {@link #NONE} before the first.
     */
    record Seen(long serial, String sha256) {

        static final Seen NONE = new Seen(0, "");

        /** The record at {@code file}; {@link #NONE} where there is none, refused where there is one that does not read. */
        static Seen read(Path file) throws IOException {
            if (!Files.exists(file)) {
                return NONE;
            }
            try {
                String[] lines = Files.readString(file, StandardCharsets.US_ASCII).strip().split("\\R");
                if (lines.length == 2 && lines[0].startsWith("serial ") && lines[1].startsWith("sha256 ")) {
                    long serial = Long.parseLong(lines[0].substring(7).strip());
                    String sha = lines[1].substring(7).strip();
                    if (serial >= 0 && sha.matches("[0-9a-f]{64}")) {
                        return new Seen(serial, sha);
                    }
                }
            } catch (IOException | NumberFormatException e) {
                throw new IOException(unreadable(file) + ": " + e.getMessage(), e);
            }
            throw new IOException(unreadable(file));
        }

        private static String unreadable(Path file) {
            return "The record of the newest release taken (" + file + ") cannot be read, so no update is taken";
        }

        /** The record of {@code manifest}, release {@code r}. */
        static Seen of(Release r, byte[] manifest) {
            return new Seen(r.serial(), HexFormat.of().formatHex(Release.sha256(manifest)));
        }

        /**
         * This record written to {@code file} whole or not at all and synced to the disk, unless the record there, read
         * under a lock another launcher's write also takes, is of a higher serial: the record never goes down. A failure
         * is thrown, not passed over.
         */
        void write(Path file) throws IOException {
            Path dir = file.toAbsolutePath().getParent();
            Files.createDirectories(dir);
            try (FileChannel lockFile = FileChannel.open(dir.resolve(file.getFileName() + ".lock"), StandardOpenOption.CREATE,
                    StandardOpenOption.WRITE)) {
                FileLock held = lockFile.lock();
                try {
                    writeLocked(file, dir);
                } finally {
                    held.release();
                }
            }
        }

        private void writeLocked(Path file, Path dir) throws IOException {
            if (read(file).serial() > serial) {
                return;
            }
            Path tmp = Files.createTempFile(dir, ".seen", ".tmp");
            try {
                try (FileChannel out = FileChannel.open(tmp, StandardOpenOption.WRITE, StandardOpenOption.TRUNCATE_EXISTING)) {
                    out.write(java.nio.ByteBuffer.wrap(("serial " + serial + "\nsha256 " + sha256 + "\n")
                            .getBytes(StandardCharsets.US_ASCII)));
                    out.force(true);
                }
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } finally {
                Files.deleteIfExists(tmp);
            }
            syncDirectory(dir);
        }

        /** The directory's entries synced, so the move survives a crash; Windows opens no directory, and needs none. */
        private static void syncDirectory(Path dir) throws IOException {
            if (System.getProperty("os.name", "").toLowerCase(java.util.Locale.ROOT).startsWith("windows")) {
                return;
            }
            try (FileChannel d = FileChannel.open(dir, StandardOpenOption.READ)) {
                d.force(true);
            }
        }
    }

    /** A manifest refused: its signature, its shape, or its serial. */
    static final class Refused extends Exception {
        Refused(String message) {
            super(message);
        }
    }

    /**
     * {@code manifest} read once {@code signature} proves it signed by one of {@code trusted} (raw 32-byte Ed25519 public
     * keys); refused otherwise, for a serial under {@code seen}'s, and for one equal to it but not that manifest, byte for
     * byte.
     */
    static Release verify(byte[] manifest, String signature, List<byte[]> trusted, Seen seen) throws Refused {
        String[] lines = signature.strip().split("\\R");
        if (lines.length != 3 || !lines[0].equals(SIGNATURE_HEAD) || !lines[1].startsWith("key ")) {
            throw new Refused("the release's signature is not one");
        }
        String keyId = lines[1].substring(4).strip();
        byte[] sig;
        try {
            sig = Base64.getDecoder().decode(lines[2].strip());
        } catch (IllegalArgumentException e) {
            throw new Refused("the release's signature is not one");
        }
        boolean good = false;
        for (byte[] k : trusted) {
            if (keyId(k).equals(keyId) && verify(k, manifest, sig)) {
                good = true;
                break;
            }
        }
        if (!good) {
            throw new Refused("the release is not signed by a key this launcher trusts");
        }
        Release r;
        try {
            r = parse(Json.object(new String(manifest, StandardCharsets.UTF_8)));
        } catch (IllegalArgumentException e) {
            throw new Refused("the release is signed but unreadable: " + e.getMessage());
        }
        if (r.format() != 1) {
            throw new Refused("the release is of format " + r.format() + ": this launcher reads 1; download it again");
        }
        if (r.serial() < seen.serial()) {
            throw new Refused("the release is older (" + r.serial() + ") than one seen before (" + seen.serial() + ")");
        }
        if (r.serial() == seen.serial() && !seen.sha256().isEmpty()
                && !HexFormat.of().formatHex(sha256(manifest)).equals(seen.sha256())) {
            throw new Refused("the release " + r.serial() + " is not the one of that serial seen before");
        }
        return r;
    }

    static Release parse(Map<String, Object> o) {
        String tag = Json.string(o, "tag");
        if (!NAME.matcher(tag).matches()) {
            throw new IllegalArgumentException("the release's tag is not a plain name: " + tag);
        }
        List<Runtime> runtimes = new ArrayList<>();
        for (Map<String, Object> r : Json.maps(o, "runtimes")) {
            runtimes.add(new Runtime(name(Json.string(r, "id"), "a runtime's id"), artifact(r, tag), relative(Json.string(r, "java"))));
        }
        List<Client> clients = new ArrayList<>();
        for (Map<String, Object> c : Json.maps(o, "clients")) {
            List<Artifact> artifacts = new ArrayList<>();
            for (Map<String, Object> a : Json.maps(c, "artifacts")) {
                artifacts.add(artifact(a, tag));
            }
            String id = Json.string(c, "id");
            String version = Json.string(c, "version");
            if (!id.matches("[a-z0-9][a-z0-9-]{0,31}") || !version.matches("[A-Za-z0-9][A-Za-z0-9._+-]{0,63}")) {
                throw new IllegalArgumentException("a client's id or version is not a plain name: " + id + " " + version);
            }
            String runtime = Json.stringOr(c, "runtime", null);
            String workdir = Json.stringOr(c, "workdir", Client.INSTALL);
            if (!workdir.equals(Client.INSTALL) && !workdir.equals(Client.ACCOUNT)) {
                throw new IllegalArgumentException("a client's workdir is install or account: " + workdir);
            }
            String folder = Json.stringOr(c, "folder", null);
            clients.add(new Client(id, Json.string(c, "name"), version, runtime == null ? null : name(runtime, "a client's runtime"),
                    relative(Json.string(c, "main")), Json.strings(c, "realms"), List.copyOf(artifacts), workdir,
                    folder == null ? null : name(folder, "a client's folder"), folder != null && Boolean.TRUE.equals(c.get("byHand")),
                    folder == null || c.get("examples") == null ? null : relative(Json.string(c, "examples")),
                    folder == null || c.get("scripts") == null ? null : relative(Json.string(c, "scripts")),
                    folder == null ? null : Json.stringOr(c, "accounts", null)));
        }
        Launcher launcher = null;
        if (o.get("launcher") != null) {
            Map<String, Object> l = Json.map(o, "launcher");
            String version = Json.string(l, "version");
            if (!version.matches("[0-9]+(\\.[0-9]+){0,3}")) {
                throw new IllegalArgumentException("the launcher's version is not a dotted number: " + version);
            }
            String runtime = Json.stringOr(l, "runtime", null);
            List<Artifact> natives = new ArrayList<>();
            for (Map<String, Object> n : Json.maps(l, "natives")) {
                Artifact a = artifact(n, tag);
                if (a.os().equals("any") || a.arch().equals("any") || natives.stream().anyMatch(b -> b.fits(a.os(), a.arch()))) {
                    throw new IllegalArgumentException("a native launcher is one per system: " + a.asset());
                }
                natives.add(a);
            }
            List<Package> packages = new ArrayList<>();
            for (Map<String, Object> n : Json.maps(l, "packages")) {
                Package p = new Package(name(Json.string(n, "kind"), "a package's kind"), artifact(n, tag));
                if (p.artifact().os().equals("any") || p.artifact().arch().equals("any") || packages.stream().anyMatch(
                        q -> q.kind().equals(p.kind()) && q.artifact().fits(p.artifact().os(), p.artifact().arch()))) {
                    throw new IllegalArgumentException("a package is one per kind and system: " + p.artifact().asset());
                }
                packages.add(p);
            }
            launcher = new Launcher(version, artifact(l, tag), runtime == null ? null : name(runtime, "the launcher's runtime"),
                    List.copyOf(natives), List.copyOf(packages));
        }
        return new Release((int) Json.number(o, "format"), Json.number(o, "serial"), tag, launcher, List.copyOf(runtimes),
                List.copyOf(clients));
    }

    private static Artifact artifact(Map<String, Object> a, String tag) {
        String asset = Json.string(a, "asset");
        String sha = Json.string(a, "sha256");
        if (!sha.matches("[0-9a-f]{64}")) {
            throw new IllegalArgumentException("an artifact's sha256 is not one: " + sha);
        }
        if (!NAME.matcher(asset).matches()) {
            throw new IllegalArgumentException("an artifact's asset is not a file name: " + asset);
        }
        return new Artifact(Json.stringOr(a, "os", "any"), Json.stringOr(a, "arch", "any"), tag, asset, sha, Json.number(a, "size"));
    }

    /** {@code value}, refused unless it is a plain name ({@link #NAME}): {@code what} in the refusal. */
    private static String name(String value, String what) {
        if (!NAME.matcher(value).matches()) {
            throw new IllegalArgumentException(what + " is not a plain name: " + value);
        }
        return value;
    }

    /**
     * {@code path}, refused unless it is a path inside a folder: plain names ({@link #NAME}) joined by {@code /}, so no
     * {@code ..}, no root and no drive.
     */
    static String relative(String path) {
        for (String part : path.split("/", -1)) {
            if (!NAME.matcher(part).matches()) {
                throw new IllegalArgumentException("not a path inside the install's folder: " + path);
            }
        }
        return path;
    }

    /** A tag or an asset's name: one path segment, nothing to escape in a URL. */
    static final java.util.regex.Pattern NAME = java.util.regex.Pattern.compile("[A-Za-z0-9][A-Za-z0-9_.+-]{0,127}");

    Runtime runtime(String id, String os, String arch) {
        for (Runtime r : runtimes) {
            if (r.id().equals(id) && r.artifact().fits(os, arch)) {
                return r;
            }
        }
        return null;
    }

    /** The first 8 bytes of a raw public key's SHA-256, in hexadecimal. */
    static String keyId(byte[] raw) {
        return HexFormat.of().formatHex(sha256(raw), 0, 8);
    }

    static boolean verify(byte[] raw, byte[] message, byte[] sig) {
        try {
            Signature s = Signature.getInstance("Ed25519");
            s.initVerify(publicKey(raw));
            s.update(message);
            return s.verify(sig);
        } catch (GeneralSecurityException | IllegalArgumentException e) {
            return false;
        }
    }

    /** The X.509 prefix of an Ed25519 public key (RFC 8410): the raw 32 bytes follow it. */
    private static final byte[] X509_PREFIX = HexFormat.of().parseHex("302a300506032b6570032100");

    static PublicKey publicKey(byte[] raw) throws GeneralSecurityException {
        if (raw.length != 32) {
            throw new GeneralSecurityException("an Ed25519 public key is 32 bytes");
        }
        byte[] der = new byte[X509_PREFIX.length + 32];
        System.arraycopy(X509_PREFIX, 0, der, 0, X509_PREFIX.length);
        System.arraycopy(raw, 0, der, X509_PREFIX.length, 32);
        return KeyFactory.getInstance("Ed25519").generatePublic(new X509EncodedKeySpec(der));
    }

    /** The raw 32 bytes of an Ed25519 public key. */
    static byte[] raw(PublicKey key) {
        byte[] der = key.getEncoded();
        byte[] raw = new byte[32];
        System.arraycopy(der, der.length - 32, raw, 0, 32);
        return raw;
    }

    static byte[] sha256(byte[] b) {
        try {
            return MessageDigest.getInstance("SHA-256").digest(b);
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }
}
