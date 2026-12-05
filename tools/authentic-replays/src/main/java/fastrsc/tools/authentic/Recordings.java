package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * A recording's ID, the only name the docs cite it by: {@code R-} and the first eight hex digits of the SHA-256 of
 * its {@code keys.bin}. The keys are four random ints per login, so equal files mean one recording, and every copy of
 * it (the supplemental archive's re-exports, its bundled copies, converted twins) has the same ID. A path is never
 * cited: the archives' directory names hold account names and e-mail addresses. Over both archives the 10,034
 * recordings have 10,034 IDs; {@link #index} fails if two ever share one.
 *
 * <p>Run locally only: it reads the archives and prints their paths to the terminal, never to a file.
 * <ul>
 *   <li>{@code Recordings <archive root> find <ID>...}: the directories holding each recording, the kept copy
 *       first;</li>
 *   <li>{@code Recordings <archive root> rewrite <in> <out>}: each citation by path in a text, {@code <repository>
 *       `<path>`}, as the ID; one that names no recording is left as it is, and counted.</li>
 * </ul>
 */
public final class Recordings {

    /** {@code R-} and eight lower-case hex digits. */
    public static final Pattern ID = Pattern.compile("R-[0-9a-f]{8}");

    /** A citation by path: the repository's name, then the path below it in backticks. */
    private static final Pattern CITED = Pattern.compile("(Open-RSC/rscplus-replays|RSCPlus/rscplus-supplemental-replays) `");

    private Recordings() {}

    /** The ID of the recording whose {@code keys.bin} holds {@code keys}. */
    public static String id(byte[] keys) {
        try {
            byte[] hash = MessageDigest.getInstance("SHA-256").digest(keys);
            return "R-" + HexFormat.of().formatHex(hash, 0, 4);
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** The ID of the replay directory {@code dir}. */
    public static String id(Path dir) {
        try {
            return id(Files.readAllBytes(dir.resolve("keys.bin")));
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    /** Every replay directory by ID, each ID's copies in {@link Archive#unique}'s order of preference, the kept one first. */
    public static Map<String, List<Archive.Entry>> index(List<Archive.Entry> entries) {
        Map<String, List<Archive.Entry>> byId = new HashMap<>();
        Map<String, String> keysById = new HashMap<>();
        for (Archive.Entry e : entries) {
            String keys;
            try {
                keys = HexFormat.of().formatHex(Files.readAllBytes(e.dir().resolve("keys.bin")));
            } catch (IOException ex) {
                throw new UncheckedIOException(ex);
            }
            String other = keysById.putIfAbsent(e.id(), keys);
            if (other != null && !other.equals(keys)) {
                throw new IllegalStateException("two recordings share the ID " + e.id() + ": lengthen it");
            }
            byId.computeIfAbsent(e.id(), k -> new java.util.ArrayList<>()).add(e);
        }
        try {
            for (Archive.Entry kept : Archive.unique(entries)) {
                List<Archive.Entry> copies = byId.get(kept.id());
                copies.remove(kept);
                copies.addFirst(kept);
            }
        } catch (IOException ex) {
            throw new UncheckedIOException(ex);
        }
        return byId;
    }

    /** The kept copy of the recording {@code id} under {@code root}. */
    public static Path resolve(Path root, String id) throws IOException {
        List<Archive.Entry> copies = index(Archive.entries(root)).get(id);
        if (copies == null) {
            throw new IOException("no recording " + id + " under " + root);
        }
        return copies.getFirst().dir();
    }

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Map<String, List<Archive.Entry>> byId = index(Archive.entries(root));
        switch (args[1]) {
            case "find" -> {
                for (int i = 2; i < args.length; i++) {
                    List<Archive.Entry> copies = byId.get(args[i]);
                    if (copies == null) {
                        System.out.println(args[i] + "\tno such recording");
                        continue;
                    }
                    for (Archive.Entry e : copies) {
                        System.out.println(args[i] + "\t" + e.dir());
                    }
                }
            }
            case "rewrite" -> {
                Map<String, String> byPath = new HashMap<>();
                byId.values().forEach(copies -> copies.forEach(e -> byPath.put(e.archive() + "/" + e.relative(), e.id())));
                String text = Files.readString(Path.of(args[2]), StandardCharsets.UTF_8);
                Matcher m = CITED.matcher(text);
                StringBuilder out = new StringBuilder();
                int rewritten = 0;
                int left = 0;
                int from = 0;
                while (m.find(from)) {
                    String archive = m.group(1).endsWith("supplemental-replays") ? Archive.ARCHIVES.get(1) : Archive.ARCHIVES.get(0);
                    int open = m.end();
                    int lineEnd = text.indexOf('\n', open);
                    lineEnd = lineEnd < 0 ? text.length() : lineEnd;
                    String id = null;
                    int close = -1;
                    // A directory name can hold backticks itself: the longest path up to a backtick that names a recording.
                    for (int b = text.indexOf('`', open); b >= 0 && b < lineEnd; b = text.indexOf('`', b + 1)) {
                        String found = byPath.get(archive + "/" + text.substring(open, b));
                        if (found != null) {
                            id = found;
                            close = b;
                        }
                    }
                    out.append(text, from, m.start());
                    if (id == null) {
                        left++;
                        out.append(m.group());
                        from = m.end();
                    } else {
                        rewritten++;
                        out.append(id);
                        from = close + 1;
                    }
                }
                out.append(text, from, text.length());
                Files.writeString(Path.of(args[3]), out, StandardCharsets.UTF_8);
                System.out.println(rewritten + " citations rewritten, " + left + " naming no recording left as they were");
            }
            default -> throw new IllegalArgumentException("find <ID>... | rewrite <in> <out>");
        }
    }
}
