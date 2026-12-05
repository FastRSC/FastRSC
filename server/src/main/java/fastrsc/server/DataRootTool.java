package fastrsc.server;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.DigestOutputStream;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Enumeration;
import java.util.HexFormat;
import java.util.List;
import java.util.Properties;
import java.util.TreeMap;
import java.util.stream.Stream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * Assembles a data root into an empty directory and writes its manifest ({@link DataRootManifest}), which a live boot
 * checks it against ({@link LiveCheck#dataRoot}):
 *
 * <pre>
 * java -cp fastrsc-deployment.jar fastrsc.server.DataRootTool assemble &lt;target&gt; --reference &lt;embedded jar&gt; --rsa &lt;dir&gt;
 *     [--words &lt;dir&gt;] [--sleepwords &lt;dir&gt;] [--special-sleepwords &lt;dir&gt;]
 * </pre>
 *
 * <ul>
 *   <li>{@code --reference}: the embedded jar of the reference commit the corpora were recorded on, refused unless its
 *   SHA-256 is {@link DataRootManifest#JAR}. Its {@code data/conf/server/}, {@code data/connections.conf},
 *   {@code data/globalrules.txt} and {@code data/plugins.jar} are copied, and nothing else of it: its realm confs,
 *   database scripts and committed login pair are not the deployment's.</li>
 *   <li>{@code --rsa}: the directory holding the login pair, {@code client.pem} and {@code server.pem}
 *   ({@code RsaKeyTool generate}); {@code server.pem} is made readable by its owner only.</li>
 *   <li>{@code --words}: the directory holding the chat filter's word files ({@code badwords.txt}, {@code goodwords.txt},
 *   {@code alertwords.txt}), those it holds copied. Staff's word commands rewrite them in place, so the manifest does not
 *   list them.</li>
 *   <li>{@code --sleepwords}, {@code --special-sleepwords}: directories of pictures ({@code :sleepwords} writes the
 *   first), copied into {@code conf/server/data/sleepwords/} and {@code specialsleepwords/}.</li>
 * </ul>
 *
 * Every file is written new and the manifest last, so a run that fails leaves a data root without one, which a live
 * boot refuses. A refusal prints why and exits 1; a usage error exits 2.
 */
public final class DataRootTool {

    /** The reference's files beside its {@code conf/server/}, in its jar's {@code data/}. */
    static final List<String> REFERENCE_FILES = List.of("connections.conf", "globalrules.txt", "plugins.jar");

    static final String REFERENCE_DIR = "conf/server/";

    /**
     * The chat filter's lists, read at boot and written by staff's word commands (MessageFilter.java:40-92, :404-426); a
     * deployment takes them into its store at a boot and writes none.
     */
    static final List<String> WORD_FILES = List.of("badwords.txt", "goodwords.txt", "alertwords.txt");

    /** What a data root is assembled from; the optional ones null. */
    public record Sources(Path reference, Path rsa, Path words, Path sleepwords, Path specialSleepwords) {}

    /** A data root that is not assembled, and why. */
    public static final class Refused extends Exception {
        private static final long serialVersionUID = 1L;

        Refused(String message) {
            super(message);
        }
    }

    private DataRootTool() {}

    public static void main(String[] args) throws Exception {
        int code = run(args, System.out, System.err);
        if (code != 0) {
            System.exit(code);
        }
    }

    /** The command's exit code: 0 assembled, 1 refused, 2 a usage error. */
    public static int run(String[] args, PrintStream out, PrintStream err) throws IOException {
        if (args.length < 2 || !args[0].equals("assemble") || args[1].startsWith("--")) {
            usage(err);
            return 2;
        }
        Path reference = null;
        Path rsa = null;
        Path words = null;
        Path sleepwords = null;
        Path special = null;
        for (int i = 2; i < args.length; i += 2) {
            if (i + 1 >= args.length) {
                usage(err);
                return 2;
            }
            Path value = Path.of(args[i + 1]);
            switch (args[i]) {
                case "--reference" -> reference = value;
                case "--rsa" -> rsa = value;
                case "--words" -> words = value;
                case "--sleepwords" -> sleepwords = value;
                case "--special-sleepwords" -> special = value;
                default -> {
                    usage(err);
                    return 2;
                }
            }
        }
        if (reference == null || rsa == null) {
            usage(err);
            return 2;
        }
        Path target = Path.of(args[1]);
        DataRootManifest m;
        try {
            m = assemble(target, new Sources(reference, rsa, words, sleepwords, special));
        } catch (Refused e) {
            err.println(e.getMessage());
            return 1;
        }
        long pictures = m.files().keySet().stream().filter(p -> p.startsWith(REFERENCE_DIR + "data/sleepwords/")
                || p.startsWith(REFERENCE_DIR + "data/specialsleepwords/")).count();
        out.println("assembled " + target + " from the reference at " + m.source() + ": " + m.files().size() + " files listed in "
                + DataRootManifest.FILE + " (" + pictures + " sleep words)" + (words == null ? "" : ", the word files beside them"));
        return 0;
    }

    private static void usage(PrintStream err) {
        err.println("usage: DataRootTool assemble <target> --reference <embedded jar> --rsa <dir> [--words <dir>] [--sleepwords <dir>]"
                + " [--special-sleepwords <dir>]");
    }

    /**
     * Assembles a data root into {@code target}, an empty directory or none, and returns the manifest written into it.
     *
     * @throws Refused for a target that is not empty, a jar other than the corpora's, or a source that is missing or holds
     *     something other than files
     */
    public static DataRootManifest assemble(Path target, Sources from) throws IOException, Refused {
        if (Files.exists(target, LinkOption.NOFOLLOW_LINKS)) {
            if (!Files.isDirectory(target, LinkOption.NOFOLLOW_LINKS)) {
                throw new Refused(target + " is not a directory");
            }
            try (Stream<Path> s = Files.list(target)) {
                if (s.findAny().isPresent()) {
                    throw new Refused(target + " is not empty: a data root is assembled into an empty directory");
                }
            }
        }
        if (!Files.isRegularFile(from.reference())) {
            throw new Refused(from.reference() + " is not a file");
        }
        String jar = DataRootManifest.sha256(from.reference());
        if (!jar.equals(DataRootManifest.JAR)) {
            throw new Refused(from.reference() + " has SHA-256 " + jar + ", not " + DataRootManifest.JAR + ", the embedded jar of "
                    + DataRootManifest.SOURCE + " the corpora were recorded with (fastrsc-corpus/jars, docs/upstream-tracking.md §3.2)");
        }
        List<Path> pair = files(from.rsa(), List.of("client.pem", "server.pem"), true);
        List<Path> words = from.words() == null ? List.of() : files(from.words(), WORD_FILES, false);
        if (from.words() != null && words.isEmpty()) {
            throw new Refused(from.words() + " holds none of " + String.join(", ", WORD_FILES));
        }
        List<Path> sleepwords = pictures(from.sleepwords());
        List<Path> special = pictures(from.specialSleepwords());

        Files.createDirectories(target);
        TreeMap<String, String> listed = new TreeMap<>();
        String source;
        try (ZipFile z = new ZipFile(from.reference().toFile())) {
            source = commit(z);
            if (!source.equals(DataRootManifest.SOURCE)) {
                throw new Refused(from.reference() + " names commit " + source + ", not " + DataRootManifest.SOURCE);
            }
            for (Enumeration<? extends ZipEntry> en = z.entries(); en.hasMoreElements(); ) {
                ZipEntry e = en.nextElement();
                if (e.isDirectory() || !e.getName().startsWith("data/")) {
                    continue;
                }
                String path = e.getName().substring("data/".length());
                if (path.startsWith(REFERENCE_DIR) || REFERENCE_FILES.contains(path)) {
                    try (InputStream in = z.getInputStream(e)) {
                        listed.put(path, write(in, target, path, false));
                    }
                }
            }
        }
        for (String f : REFERENCE_FILES) {
            if (!listed.containsKey(f)) {
                throw new Refused(from.reference() + " holds no data/" + f);
            }
        }
        for (Path f : pair) {
            String path = f.getFileName().toString();
            listed.put(path, copy(f, target, path, path.equals("server.pem")));
        }
        for (Path f : sleepwords) {
            String path = REFERENCE_DIR + "data/sleepwords/" + f.getFileName();
            listed.put(path, copy(f, target, path, false));
        }
        for (Path f : special) {
            String path = REFERENCE_DIR + "data/specialsleepwords/" + f.getFileName();
            listed.put(path, copy(f, target, path, false));
        }
        for (Path f : words) {
            copy(f, target, f.getFileName().toString(), false);
        }
        DataRootManifest m = new DataRootManifest(source, jar, listed);
        m.write(target);
        return m;
    }

    /** The named files of {@code dir} that are there, each a regular file; with {@code all}, every one of them. */
    private static List<Path> files(Path dir, List<String> names, boolean all) throws Refused {
        List<Path> found = new ArrayList<>();
        for (String n : names) {
            Path f = dir.resolve(n);
            if (Files.isRegularFile(f, LinkOption.NOFOLLOW_LINKS)) {
                found.add(f);
            } else if (all || Files.exists(f, LinkOption.NOFOLLOW_LINKS)) {
                throw new Refused(f + " is not a file");
            }
        }
        return found;
    }

    /** The pictures of a sleep word directory, in name order: regular files only, at least one. */
    private static List<Path> pictures(Path dir) throws IOException, Refused {
        if (dir == null) {
            return List.of();
        }
        if (!Files.isDirectory(dir, LinkOption.NOFOLLOW_LINKS)) {
            throw new Refused(dir + " is not a directory");
        }
        List<Path> files;
        try (Stream<Path> s = Files.list(dir)) {
            files = s.sorted().toList();
        }
        for (Path f : files) {
            if (!Files.isRegularFile(f, LinkOption.NOFOLLOW_LINKS)) {
                throw new Refused(f + " is not a file: a sleep word directory holds pictures only");
            }
        }
        if (files.isEmpty()) {
            throw new Refused(dir + " holds no pictures");
        }
        return files;
    }

    private static String copy(Path f, Path target, String path, boolean ownerOnly) throws IOException, Refused {
        try (InputStream in = Files.newInputStream(f, LinkOption.NOFOLLOW_LINKS)) {
            return write(in, target, path, ownerOnly);
        }
    }

    /** Writes {@code in} to the new file {@code path} under {@code target} and returns its SHA-256. */
    private static String write(InputStream in, Path target, String path, boolean ownerOnly) throws IOException, Refused {
        try {
            DataRootManifest.checkPath(path);
        } catch (IllegalArgumentException e) {
            throw new Refused(e.getMessage());
        }
        Path out = target.resolve(path);
        Files.createDirectories(out.getParent());
        if (ownerOnly) {
            try {
                Files.createFile(out, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")));
            } catch (UnsupportedOperationException e) {
                Files.createFile(out);
            }
        }
        MessageDigest md = DataRootManifest.newDigest();
        try (OutputStream o = new DigestOutputStream(Files.newOutputStream(out, ownerOnly
                ? new StandardOpenOption[] {StandardOpenOption.WRITE, StandardOpenOption.TRUNCATE_EXISTING}
                : new StandardOpenOption[] {StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE}), md)) {
            in.transferTo(o);
        }
        return HexFormat.of().formatHex(md.digest());
    }

    /** The commit the embedded jar was built from, its {@code openrsc-reference.properties} {@code git}. */
    private static String commit(ZipFile z) throws IOException, Refused {
        ZipEntry e = z.getEntry("openrsc-reference.properties");
        if (e == null) {
            throw new Refused(z.getName() + " holds no openrsc-reference.properties");
        }
        Properties p = new Properties();
        try (InputStream in = z.getInputStream(e)) {
            p.load(new java.io.InputStreamReader(in, StandardCharsets.UTF_8));
        }
        return p.getProperty("git", "");
    }
}
