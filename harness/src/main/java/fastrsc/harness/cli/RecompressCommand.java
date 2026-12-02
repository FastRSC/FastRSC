package fastrsc.harness.cli;

import fastrsc.harness.recording.Meta;
import fastrsc.harness.replay.DataRoots;
import fastrsc.harness.rrec.Recompress;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * {@code rrec recompress}: every chunk to zstd at a high level; records read back before a file is
 * replaced. A directory keeps its layout under {@code --out}, and each {@code index.jsonl} in it (the
 * IT harness's, §10.9) is rewritten beside the files it lists: a recording's {@code sha256},
 * {@code bytes} and {@code file} become the new file's, and the first {@code sha256} and
 * {@code bytes} stay as {@code rawSha256} and {@code rawBytes}. With {@code --rng-groups} a file is also written in
 * format 3 with each TICK_END's RNG rows summarised per purpose ({@link Recompress}), and read back against its
 * source's records summarised the same way.
 */
final class RecompressCommand {

    static final String INDEX = "index.jsonl";

    private RecompressCommand() {}

    /** A file rewritten: its hashes and sizes before and after, and where it went. */
    private record Rewritten(Path dest, String sha256Before, long bytesBefore, String sha256After, long bytesAfter) {}

    static int run(List<String> argv, PrintStream out) throws IOException {
        Args args = new Args(argv, Set.of("level", "out"), Set.of("rng-groups"));
        int level = (int) args.number("level", 19);
        boolean groupRng = args.flag("rng-groups");
        Path outDir = args.path("out");
        if (outDir != null) {
            Files.createDirectories(outDir);
        }
        int failed = 0;
        Map<Path, Rewritten> done = new HashMap<>();
        long before = 0;
        long after = 0;
        for (String name : args.positionals()) {
            Path root = Path.of(name);
            boolean dir = Files.isDirectory(root);
            for (Path file : Rrec.recordings(List.of(name))) {
                Path dest = outDir == null ? file : outDir.resolve(dir ? root.relativize(file) : file.getFileName());
                Files.createDirectories(dest.toAbsolutePath().getParent());
                Path tmp = dest.resolveSibling(dest.getFileName() + ".tmp-" + ProcessHandle.current().pid());
                try {
                    String shaBefore = DataRoots.sha256(file);
                    Recompress.Result r = Recompress.run(file, tmp, level, groupRng);
                    String problem = Recompress.sameRecords(file, tmp, groupRng);
                    if (problem != null) {
                        out.printf("FAILED   %s: the rewrite reads back different (%s)%n", file, problem);
                        failed++;
                        continue;
                    }
                    Files.move(tmp, dest, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
                    done.put(file.toAbsolutePath().normalize(), new Rewritten(dest.toAbsolutePath().normalize(), shaBefore,
                            r.bytesBefore(), DataRoots.sha256(dest), r.bytesAfter()));
                    before += r.bytesBefore();
                    after += r.bytesAfter();
                    out.printf("%s: %d chunks, %,d B → %,d B (%.1f%%)%s%n", dest, r.chunks(), r.bytesBefore(), r.bytesAfter(),
                            100.0 * r.bytesAfter() / Math.max(1, r.bytesBefore()), r.finished() ? "" : ", no END: footer-less");
                } finally {
                    Files.deleteIfExists(tmp);
                }
            }
            if (dir) {
                failed += indexes(root, outDir == null ? root : outDir, done, out);
            }
        }
        out.printf("total: %d file(s), %,d B → %,d B (%.1f%%)%s%n", done.size(), before, after,
                100.0 * after / Math.max(1, before), failed == 0 ? "" : ", " + failed + " failed");
        return failed == 0 ? 0 : 1;
    }

    /** Rewrites every index under {@code root} to the same place under {@code destRoot}; returns how many lines failed. */
    private static int indexes(Path root, Path destRoot, Map<Path, Rewritten> done, PrintStream out) throws IOException {
        List<Path> found;
        try (Stream<Path> walk = Files.walk(root)) {
            found = walk.filter(p -> p.getFileName().toString().equals(INDEX) && Files.isRegularFile(p)).sorted().toList();
        }
        int failed = 0;
        for (Path index : found) {
            Path dest = destRoot.resolve(root.relativize(index));
            List<String> lines = new ArrayList<>();
            int rewritten = 0;
            for (String line : Files.readAllLines(index, StandardCharsets.UTF_8)) {
                String problem = null;
                String next = line;
                JsonNode node = line.isBlank() ? null : Meta.JSON.readTree(line);
                if (node != null && node.get("recording") instanceof ObjectNode rec && rec.hasNonNull("file")) {
                    Path listed = index.getParent().resolve(Path.of(rec.get("file").asString()).getFileName()).toAbsolutePath().normalize();
                    Rewritten w = done.get(listed);
                    String rawSha = rec.hasNonNull("rawSha256") ? rec.get("rawSha256").asString() : null;
                    String sha = rec.hasNonNull("sha256") ? rec.get("sha256").asString() : null;
                    if (w == null) {
                        problem = listed + " was not rewritten";
                    } else if (sha != null && !sha.equals(w.sha256Before())) {
                        problem = listed + " has sha256 " + w.sha256Before() + ", its line says " + sha;
                    } else {
                        if (rawSha == null) {
                            rec.put("rawSha256", w.sha256Before());
                            rec.put("rawBytes", w.bytesBefore());
                        }
                        rec.put("sha256", w.sha256After());
                        rec.put("bytes", w.bytesAfter());
                        rec.put("file", w.dest().toString());
                        next = Meta.JSON.writeValueAsString(node);
                        rewritten++;
                    }
                }
                if (problem != null) {
                    out.printf("FAILED   %s: %s%n", index, problem);
                    failed++;
                }
                lines.add(next);
            }
            Files.createDirectories(dest.toAbsolutePath().getParent());
            Path tmp = dest.resolveSibling(INDEX + ".tmp-" + ProcessHandle.current().pid());
            Files.write(tmp, lines, StandardCharsets.UTF_8);
            Files.move(tmp, dest, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            out.printf("%s: %d recording(s) rewritten of %d line(s)%n", dest, rewritten, lines.size());
        }
        return failed;
    }
}
