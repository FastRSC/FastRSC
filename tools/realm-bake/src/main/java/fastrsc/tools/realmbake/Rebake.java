package fastrsc.tools.realmbake;

import java.io.IOException;
import java.io.OutputStream;
import java.io.UncheckedIOException;
import java.nio.file.FileSystemException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import java.util.stream.Stream;
import java.util.zip.GZIPOutputStream;
import openrsc.mapbake.BakedTree;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Files added to a bake after map-bake made it. A bake's folder is named by the hash of its files, which a host checks
 * ({@link BakedTree#open}), so the files go into a copy of the bake, the copy is named by its own hash, and
 * {@code bake.json} moves to it last, as map-bake moves it ({@code WorldBake.bake}).
 */
public final class Rebake {

    /** The smallest JSON file given a gzipped copy, as map-bake gives its own ({@code WorldBake.GZIP_MIN}). */
    private static final int GZIP_MIN = 1024;

    /**
     * The files given a gzipped copy at that size or more: JSON, the walker's files (a realm's is 28 MB, 0.9 MB gzipped,
     * sent as {@code application/octet-stream}, which Cloudflare does not compress; the hosted planner's labels 11 MB,
     * 1.9 MB gzipped, and its cut 3.8 MB, 9 KB gzipped), and the lab's (its world's bundle,
     * module and runtime).
     */
    private static final List<String> GZIPPED = List.of(".json", ".walk", ".lbl", ".cut", ".edges", ".paid", ".sites", ".sitelist");
    private static final String LAB = "api/lab/";

    private static final ObjectMapper JSON = JsonMapper.builder().build();

    private Rebake() {}

    /**
     * Puts each of {@code files}, by its path under the bake's files ({@code api/…}), into the bake {@code bakeDir}'s
     * {@code bake.json} names, in place of any file there at that path, a JSON or walker file or one of the lab's with a gzipped copy
     * beside it. The folder the bake had is deleted unless it is {@code keep}, a bake a host may still be serving.
     *
     * @return what {@code bake.json} says now: its info as it was, but for the hash
     */
    public static BakedTree.Info add(Path bakeDir, Map<String, Path> files, String keep, Consumer<String> log)
            throws IOException {
        BakedTree.Info info = BakedTree.info(bakeDir);
        if (info == null) {
            throw new IOException(bakeDir + " holds no bake");
        }
        Path from = bakeDir.resolve(info.hash());
        Path staging = bakeDir.resolve(".baking-" + ProcessHandle.current().pid() + "-" + System.nanoTime());
        try {
            linkTree(from, staging);
            for (Map.Entry<String, Path> f : files.entrySet()) {
                Path to = staging.resolve(f.getKey()).normalize();
                if (!to.startsWith(staging) || !f.getKey().startsWith("api/")) {
                    throw new IllegalArgumentException("not a path of a bake's files: " + f.getKey());
                }
                Files.createDirectories(to.getParent());
                Files.deleteIfExists(to);
                Path gz = to.resolveSibling(to.getFileName() + ".gz");
                Files.deleteIfExists(gz);
                Files.copy(f.getValue(), to);
                if ((GZIPPED.stream().anyMatch(f.getKey()::endsWith) || f.getKey().startsWith(LAB)) && Files.size(to) >= GZIP_MIN) {
                    try (OutputStream out = new GZIPOutputStream(Files.newOutputStream(gz))) {
                        Files.copy(to, out);
                    }
                }
            }
            String hash = BakedTree.hash(staging);
            if (hash.equals(info.hash())) {
                log.accept(bakeDir + "/" + hash + " holds these files already");
                return info;
            }
            Path into = bakeDir.resolve(hash);
            if (!Files.isDirectory(into)) {
                Files.move(staging, into, StandardCopyOption.ATOMIC_MOVE);
            }
            BakedTree.Info next = new BakedTree.Info(
                    info.format(),
                    hash,
                    info.key(),
                    info.world(),
                    info.conf(),
                    info.inputs(),
                    info.has3d(),
                    info.baked());
            Path tmp = bakeDir.resolve(".bake.json-" + ProcessHandle.current().pid());
            Files.write(tmp, JSON.writerWithDefaultPrettyPrinter().writeValueAsBytes(next));
            Files.move(tmp, bakeDir.resolve(BakedTree.INFO), StandardCopyOption.ATOMIC_MOVE);
            if (!info.hash().equals(keep)) {
                deleteTree(from);
            }
            log.accept("added " + String.join(", ", files.keySet()) + ": " + bakeDir + "/" + hash);
            return next;
        } finally {
            if (Files.exists(staging)) {
                deleteTree(staging);
            }
        }
    }

    /** {@code from}'s files under {@code to}, each a hard link to its own where the file system makes one. */
    private static void linkTree(Path from, Path to) throws IOException {
        List<Path> all;
        try (Stream<Path> walk = Files.walk(from)) {
            all = walk.toList();
        }
        for (Path p : all) {
            Path q = to.resolve(from.relativize(p).toString());
            if (Files.isDirectory(p)) {
                Files.createDirectories(q);
                continue;
            }
            try {
                Files.createLink(q, p);
            } catch (FileSystemException | UnsupportedOperationException e) {
                Files.copy(p, q);
            }
        }
    }

    private static void deleteTree(Path dir) throws IOException {
        try (Stream<Path> walk = Files.walk(dir)) {
            for (Path p : walk.sorted(Comparator.reverseOrder()).toList()) {
                Files.delete(p);
            }
        } catch (UncheckedIOException e) {
            throw e.getCause();
        }
    }
}
