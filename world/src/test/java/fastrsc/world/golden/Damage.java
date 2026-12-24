package fastrsc.world.golden;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.stream.Stream;
import java.util.zip.GZIPOutputStream;

/**
 * The damaged data roots of {@code damage.tsv}: copies of a data root with files cut short, edited or missing, which
 * the loaders read as upstream's read them, a part of a file or a refusal to boot included.
 */
final class Damage {

    private Damage() {
    }

    /** A case: its name, which directory it copies, the conf it boots and its edits, each a line's fields. */
    record Case(String name, String source, String conf, List<String[]> edits) {

        /** Copies {@code from}'s confs, text files, definitions and data into {@code to}, then makes the edits there. */
        void apply(Path from, Path to) throws IOException {
            try (Stream<Path> top = Files.list(from)) {
                for (Path f : top.sorted().toList()) {
                    String n = f.getFileName().toString();
                    if (Files.isRegularFile(f) && (n.endsWith(".conf") || n.endsWith(".txt"))) {
                        Files.copy(f, to.resolve(n));
                    }
                }
            }
            for (String sub : List.of("conf/server/defs", "conf/server/data")) {
                try (Stream<Path> all = Files.walk(from.resolve(sub))) {
                    for (Path f : all.sorted().toList()) {
                        Path target = to.resolve(from.relativize(f).toString());
                        if (Files.isDirectory(f)) {
                            Files.createDirectories(target);
                        } else {
                            Files.copy(f, target);
                        }
                    }
                }
            }
            for (String[] e : edits) {
                Path file = to.resolve(e[1]);
                switch (e[0]) {
                    case "cut" -> Files.write(file, Arrays.copyOf(Files.readAllBytes(file), Integer.parseInt(e[2])));
                    case "replace" -> Files.write(file, replaced(e[1], Files.readAllBytes(file), Integer.parseInt(e[2]),
                            text(e[3]).getBytes(StandardCharsets.UTF_8), text(e.length > 4 ? e[4] : "").getBytes(StandardCharsets.UTF_8)));
                    case "write" -> Files.write(file, text(e.length > 2 ? e[2] : "").getBytes(StandardCharsets.UTF_8));
                    case "delete" -> Files.delete(file);
                    case "copy" -> Files.copy(file, to.resolve(e[2]));
                    case "zero" -> {
                        byte[] bytes = Files.readAllBytes(file);
                        int offset = Integer.parseInt(e[2]);
                        if (offset < 0) {
                            offset += bytes.length;
                        }
                        Arrays.fill(bytes, offset, offset + Integer.parseInt(e[3]), (byte) 0);
                        Files.write(file, bytes);
                    }
                    case "gzip" -> {
                        try (OutputStream out = new GZIPOutputStream(Files.newOutputStream(to.resolve(e[1] + ".gz")))) {
                            out.write(Files.readAllBytes(file));
                        }
                        Files.delete(file);
                    }
                    default -> throw new IllegalStateException("damage.tsv: no edit " + e[0]);
                }
            }
        }
    }

    static List<Case> cases() {
        String table;
        try (InputStream in = Damage.class.getResourceAsStream("damage.tsv")) {
            table = new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        List<Case> out = new ArrayList<>();
        for (String line : table.split("\n")) {
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            String[] f = line.split("\t", -1);
            if (f[0].equals("case")) {
                out.add(new Case("damaged-" + f[1], f[2], f[3], new ArrayList<>()));
            } else {
                out.getLast().edits().add(f);
            }
        }
        return out;
    }

    /** {@code bytes} with the {@code n}-th {@code from}, counted from 1, replaced by {@code to}. */
    private static byte[] replaced(String file, byte[] bytes, int n, byte[] from, byte[] to) {
        int found = 0;
        for (int i = 0; i + from.length <= bytes.length; i++) {
            if (Arrays.equals(bytes, i, i + from.length, from, 0, from.length) && ++found == n) {
                byte[] out = new byte[bytes.length - from.length + to.length];
                System.arraycopy(bytes, 0, out, 0, i);
                System.arraycopy(to, 0, out, i, to.length);
                System.arraycopy(bytes, i + from.length, out, i + to.length, bytes.length - i - from.length);
                return out;
            }
        }
        throw new IllegalStateException("damage.tsv: " + file + " has " + found + " of " + new String(from, StandardCharsets.UTF_8));
    }

    /** A text field: {@code \n} a line feed, {@code \r} a carriage return, {@code \t} a tab, {@code \\} a backslash. */
    private static String text(String field) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < field.length(); i++) {
            char c = field.charAt(i);
            if (c != '\\') {
                out.append(c);
                continue;
            }
            char escaped = field.charAt(++i);
            out.append(switch (escaped) {
                case 'n' -> '\n';
                case 'r' -> '\r';
                case 't' -> '\t';
                case '\\' -> '\\';
                default -> throw new IllegalStateException("damage.tsv: no escape \\" + escaped);
            });
        }
        return out.toString();
    }

    static void delete(Path dir) throws IOException {
        try (Stream<Path> all = Files.walk(dir)) {
            for (Path f : all.sorted(Comparator.reverseOrder()).toList()) {
                Files.delete(f);
            }
        }
    }
}
