package fastrsc.server;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileVisitOption;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.SortedMap;
import java.util.TreeMap;
import java.util.stream.Stream;

/**
 * The manifest {@link DataRootTool} writes into the data root it assembles, {@value #FILE}: the reference commit and
 * embedded jar the reference's files came from, and each file's path and SHA-256. A live boot checks the data root
 * against it ({@link LiveCheck#dataRoot}).
 *
 * <p>Its lines are tab-separated: {@code source <commit>}, {@code jar <sha256>}, then {@code file <sha256> <path>} for
 * each file in path order, the path relative to the data root with {@code /} between names. A line starting {@code #} is
 * a comment.
 */
public record DataRootManifest(String source, String jar, SortedMap<String, String> files) {

    public static final String FILE = "fastrsc-data-root.manifest";

    /** The reference commit the corpora were recorded on (docs/upstream-tracking.md §3.2). */
    public static final String SOURCE = "b62470c935c6b81cbc29c6248a42463ac88f528a";

    /** The SHA-256 of that commit's embedded jar, {@code fastrsc-corpus/jars/b62470c93.jar}, as a recording's META names it. */
    public static final String JAR = "893dc55e5383f21b46abb885824ab965ea61f514b9a82b45590502cf86fbe5d4";

    /**
     * The directory every file of which the manifest lists: the world lists directories under it and reads what it finds
     * (the sleep words, CaptchaGenerator.java:95-96, :148). Elsewhere the world reads files by name.
     */
    public static final String LISTED = "conf/";

    public DataRootManifest {
        files = Collections.unmodifiableSortedMap(new TreeMap<>(files));
        for (String path : files.keySet()) {
            checkPath(path);
        }
    }

    /** The data root's manifest; null when it has none. */
    public static DataRootManifest read(Path root) throws IOException {
        Path file = root.resolve(FILE);
        if (!Files.exists(file)) {
            return null;
        }
        String source = null;
        String jar = null;
        TreeMap<String, String> files = new TreeMap<>();
        List<String> lines = Files.readAllLines(file, StandardCharsets.UTF_8);
        for (int i = 0; i < lines.size(); i++) {
            String line = lines.get(i);
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            String[] f = line.split("\t", -1);
            try {
                switch (f[0]) {
                    case "source" -> source = field(f, 2, 1);
                    case "jar" -> jar = field(f, 2, 1);
                    case "file" -> {
                        String sha = field(f, 3, 1);
                        if (!sha.matches("[0-9a-f]{64}")) {
                            throw new IllegalArgumentException("not a SHA-256: " + sha);
                        }
                        String path = checkPath(field(f, 3, 2));
                        if (files.put(path, sha) != null) {
                            throw new IllegalArgumentException("listed twice: " + path);
                        }
                    }
                    default -> throw new IllegalArgumentException("unknown line");
                }
            } catch (IllegalArgumentException e) {
                throw new IllegalArgumentException("line " + (i + 1) + ": " + e.getMessage());
            }
        }
        if (source == null || jar == null) {
            throw new IllegalArgumentException("names no " + (source == null ? "source" : "jar"));
        }
        return new DataRootManifest(source, jar, files);
    }

    /** Writes the manifest into {@code root}, which must not hold one. */
    public void write(Path root) throws IOException {
        List<String> lines = new ArrayList<>();
        lines.add("# The data root fastrsc.server.DataRootTool assembled. A live boot refuses it when a file listed here is"
                + " missing or changed,");
        lines.add("# or a file under " + LISTED + " is not listed (docs/deploy.md, The data root).");
        lines.add("source\t" + source);
        lines.add("jar\t" + jar);
        for (Map.Entry<String, String> e : files.entrySet()) {
            lines.add("file\t" + e.getValue() + "\t" + e.getKey());
        }
        Files.write(root.resolve(FILE), lines, StandardCharsets.UTF_8, StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE);
    }

    /**
     * What differs between the data root and this manifest, in path order: {@code missing <path>} and {@code changed
     * <path>} for a file listed, {@code not listed <path>} for a file under {@value #LISTED} it does not list. Links are
     * followed, as the world follows them.
     */
    public List<String> differences(Path root) throws IOException {
        TreeMap<String, String> found = new TreeMap<>();
        for (Map.Entry<String, String> e : files.entrySet()) {
            Path f = root.resolve(e.getKey());
            if (!Files.isRegularFile(f)) {
                found.put(e.getKey(), "missing " + e.getKey());
            } else if (!sha256(f).equals(e.getValue())) {
                found.put(e.getKey(), "changed " + e.getKey());
            }
        }
        Path listed = root.resolve(LISTED);
        if (Files.isDirectory(listed)) {
            try (Stream<Path> walk = Files.walk(listed, FileVisitOption.FOLLOW_LINKS)) {
                for (Path f : walk.filter(Files::isRegularFile).toList()) {
                    String path = root.relativize(f).toString().replace(f.getFileSystem().getSeparator(), "/");
                    if (!files.containsKey(path)) {
                        found.put(path, "not listed " + path);
                    }
                }
            }
        }
        return List.copyOf(found.values());
    }

    public static String sha256(Path file) {
        try (InputStream in = Files.newInputStream(file)) {
            MessageDigest md = newDigest();
            byte[] buf = new byte[1 << 16];
            for (int n; (n = in.read(buf)) > 0; ) {
                md.update(buf, 0, n);
            }
            return HexFormat.of().formatHex(md.digest());
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    static MessageDigest newDigest() {
        try {
            return MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** A path relative to the data root, names joined by {@code /}, none of them empty, {@code .} or {@code ..}. */
    static String checkPath(String path) {
        if (path.isEmpty() || path.contains("\\") || path.contains("\t") || path.contains("\n") || path.contains("\r")) {
            throw new IllegalArgumentException("not a data root path: " + path);
        }
        for (String name : path.split("/", -1)) {
            if (name.isEmpty() || name.equals(".") || name.equals("..")) {
                throw new IllegalArgumentException("not a data root path: " + path);
            }
        }
        return path;
    }

    private static String field(String[] f, int count, int index) {
        if (f.length != count || f[index].isEmpty()) {
            throw new IllegalArgumentException("expected " + count + " fields");
        }
        return f[index];
    }
}
