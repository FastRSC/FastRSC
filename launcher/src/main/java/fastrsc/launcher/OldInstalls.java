package fastrsc.launcher;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Predicate;
import java.util.stream.Stream;

/**
 * The installs beside the one a release names removed (docs/launcher.md §6.6): a client's other versions in {@code
 * clients/<id>/}, a runtime's other builds in {@code runtimes/}. Only a folder the {@link Installer} finished (its marker
 * in it) is removed, and none that a running program was started from; anything else there is left as it is.
 */
final class OldInstalls {

    /** The name an install is given while it is being removed; one left by a removal that failed goes at the next. */
    static final String REMOVING = ".removing-";

    private OldInstalls() {}

    /**
     * The installs beside {@code current} whose names {@code ours} accepts removed, but for those {@code inUse} holds:
     * each renamed first, so one whose files are open (which Windows refuses to rename) stays whole. A name starting with
     * a dot (an install being made) is never one. The ones removed.
     */
    static List<Path> remove(Path current, Predicate<String> ours, Predicate<Path> inUse) throws IOException {
        Path parent = current.toAbsolutePath().normalize().getParent();
        List<Path> removed = new ArrayList<>();
        List<Path> entries;
        try (Stream<Path> s = Files.list(parent)) {
            entries = s.sorted().toList();
        }
        for (Path p : entries) {
            String name = p.getFileName().toString();
            if (name.startsWith(REMOVING) && Files.isDirectory(p, LinkOption.NOFOLLOW_LINKS)) {
                deleteQuietly(p);
                continue;
            }
            if (name.startsWith(".") || p.equals(current.toAbsolutePath().normalize()) || !ours.test(name) || !Files.isDirectory(p, LinkOption.NOFOLLOW_LINKS)
                    || !Files.isRegularFile(p.resolve(Installer.MARKER), LinkOption.NOFOLLOW_LINKS) || inUse.test(p)) {
                continue;
            }
            Path doomed = parent.resolve(REMOVING + name);
            try {
                Files.move(p, doomed, StandardCopyOption.ATOMIC_MOVE);
            } catch (IOException e) {
                continue;
            }
            deleteQuietly(doomed);
            removed.add(p);
        }
        return removed;
    }

    private static void deleteQuietly(Path dir) {
        try {
            Installer.delete(dir);
        } catch (IOException e) {
            // what is left keeps its name, and the next removal tries again
        }
    }

    /**
     * Whether a process this one can see, itself among them, was started from a folder: its program or one of its
     * arguments (a jar's path, a {@code -D} naming a folder) lies inside it. The processes are read once, at the first
     * question.
     */
    static final class Running implements Predicate<Path> {

        private List<String> seen;

        @Override
        public boolean test(Path dir) {
            if (seen == null) {
                seen = read();
            }
            List<String> forms = new ArrayList<>(List.of(dir.toAbsolutePath().normalize().toString()));
            try {
                forms.add(dir.toRealPath().toString());
            } catch (IOException e) {
                // the absolute form alone
            }
            for (String s : seen) {
                for (String f : forms) {
                    if (inside(s, f)) {
                        return true;
                    }
                }
            }
            return false;
        }

        private static List<String> read() {
            List<String> out = new ArrayList<>();
            Stream.concat(Stream.of(ProcessHandle.current()), ProcessHandle.allProcesses()).forEach(p -> {
                ProcessHandle.Info i = p.info();
                i.command().ifPresent(out::add);
                i.arguments().ifPresent(a -> out.addAll(List.of(a)));
            });
            return out;
        }

        /** Whether {@code text} names {@code dir} or a path inside it. */
        static boolean inside(String text, String dir) {
            for (int i = text.indexOf(dir); i >= 0; i = text.indexOf(dir, i + 1)) {
                int end = i + dir.length();
                if (end == text.length() || text.charAt(end) == '/' || text.charAt(end) == '\\') {
                    return true;
                }
            }
            return false;
        }
    }
}
