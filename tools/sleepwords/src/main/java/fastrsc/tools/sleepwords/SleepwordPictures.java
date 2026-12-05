package fastrsc.tools.sleepwords;

import fastrsc.server.player.Captcha;
import fastrsc.server.player.SleepImage;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;
import javax.imageio.ImageIO;

/**
 * Fills a data root's {@code conf/server/data/sleepwords/} from the archive of the original game's sleep words that
 * upstream's loader names (CaptchaGenerator.java:114: {@code rsc-captcha-archives}' {@code rscplus-replay-sleepwords}).
 * The archive's pictures ({@code png/}) sit two rows higher than the images the original servers sent
 * ({@code RLE.packet.data/}), so each is written two rows lower, and kept only when it is proven: upstream's conversion
 * of the written picture ({@link Captcha#runLength}, CaptchaGenerator.java:209-329), read as the authentic client reads
 * it ({@link SleepImage#decode}), is pixel for pixel the image of an original the archive holds, the one of the
 * picture's own name or, for a picture with none, one of the same word. A picture that cannot be proven is not written
 * and is listed, with why. An original left without a picture, the archive's being damaged or missing, has one made
 * from the packet itself: the image the client decodes, under the original's name, kept only when upstream's
 * conversion of it is the packet byte for byte; else it is left out and listed.
 *
 * <p>With {@code --verbatim} the archive's pictures are copied as they are instead, byte for byte, as an upstream
 * server is given them (CaptchaGenerator.java:114): the custom client is sent the archive's own files, whose hashes the
 * bots' dictionary holds, and an authentic client upstream's conversion of them, two rows higher than the original
 * servers' packets, as upstream sends it ({@link #verbatim}).
 *
 * <p>The archive is data: its path is an argument, only regular files directly in its two directories are read, as
 * bytes and as pictures, nothing in it is written, and every output is one file in the one directory made under the
 * data root. Usage: {@code SleepwordPictures [--verbatim] <rscplus-replay-sleepwords directory> <data root>}.
 */
public final class SleepwordPictures {

    private static final int WIDTH = SleepImage.WIDTH;
    private static final int HEIGHT = SleepImage.HEIGHT;
    /** How many rows higher than the original the archive's pictures sit. */
    private static final int ROWS = 2;

    /** A picture that was not written, and why. */
    public record Unproven(String filename, String why) {}

    /**
     * What a run did.
     *
     * @param pictures the files of {@code png/}
     * @param written the pictures written, each proven
     * @param ownOriginal those proven against the original of their own name
     * @param otherOriginal those with no original of their own name, proven against one of the same word
     * @param sameBytes the written pictures whose conversion is, byte for byte, the original servers' packet; the rest
     *     are the same image in another encoding
     * @param unproven the archive's pictures not used
     * @param fromPacket the pictures made from an original packet, the archive's picture being damaged or missing, each
     *     converting back to the packet byte for byte
     * @param leftOut the originals with no picture written at all
     */
    public record Report(int pictures, int written, int ownOriginal, int otherOriginal, int sameBytes, List<Unproven> unproven,
            List<String> fromPacket, List<Unproven> leftOut) {

        public void print(PrintStream out) {
            out.printf("%d pictures in the archive; %d written, each pixel-identical to an original as the client decodes it%n", pictures,
                    written);
            out.printf("  %d against the original of their own name, %d against an original of the same word under another name%n",
                    ownOriginal, otherOriginal);
            out.printf("  %d convert to the original servers' bytes exactly, %d to another encoding of the same image%n", sameBytes,
                    written - sameBytes);
            out.printf("%d of the archive's pictures not used:%n", unproven.size());
            for (Unproven u : unproven) {
                out.printf("  %s: %s%n", u.filename(), u.why());
            }
            out.printf("%d pictures made from the original packet, the archive's picture being damaged or missing, each converting"
                    + " back to the packet's bytes exactly:%n", fromPacket.size());
            for (String name : fromPacket) {
                out.printf("  %s%n", name);
            }
            out.printf("%d originals left out, no picture written:%n", leftOut.size());
            for (Unproven u : leftOut) {
                out.printf("  %s: %s%n", u.filename(), u.why());
            }
            out.printf("%d files in the sleepwords directory%n", written + fromPacket.size());
        }
    }

    public static void main(String[] args) throws IOException {
        if (args.length == 3 && args[0].equals("--verbatim")) {
            int n = verbatim(Path.of(args[1]), Path.of(args[2]));
            System.out.printf("%d pictures copied byte for byte into the sleepwords directory%n", n);
            return;
        }
        if (args.length != 2) {
            System.err.println("usage: SleepwordPictures [--verbatim] <rscplus-replay-sleepwords directory> <data root>");
            System.exit(2);
        }
        run(Path.of(args[0]), Path.of(args[1])).print(System.out);
    }

    /**
     * Copies every picture of the archive's {@code png/} into {@code dataRoot}'s {@code conf/server/data/sleepwords}, which
     * must be new or empty, under its own name, byte for byte, and returns how many: upstream's prerendered words as a
     * server given the archive has them.
     */
    public static int verbatim(Path archive, Path dataRoot) throws IOException {
        Path pictures = archive.resolve("png").toRealPath();
        Path archiveRoot = archive.toRealPath();
        Path out = SleepwordsDir.of(dataRoot);
        if (out.startsWith(archiveRoot) || archiveRoot.startsWith(out)) {
            throw new IllegalArgumentException("the data root and the archive overlap");
        }
        SleepwordsDir.makeEmpty(out);
        List<String> names = names(pictures, ".png");
        for (String name : names) {
            Path target = out.resolve(name);
            if (!out.equals(target.getParent())) {
                throw new IllegalArgumentException(name + " is not a file name");
            }
            byte[] bytes = Files.readAllBytes(pictures.resolve(name));
            Files.write(target, bytes, java.nio.file.StandardOpenOption.CREATE_NEW, java.nio.file.StandardOpenOption.WRITE);
            if (!Arrays.equals(bytes, Files.readAllBytes(target))) {
                throw new IOException(target + " is not the archive's bytes");
            }
        }
        return names.size();
    }

    /** Writes the proven pictures into {@code dataRoot}'s {@code conf/server/data/sleepwords}, which must be new or empty. */
    public static Report run(Path archive, Path dataRoot) throws IOException {
        Path pictures = archive.resolve("png").toRealPath();
        Path originals = archive.resolve("RLE.packet.data").toRealPath();
        Path archiveRoot = archive.toRealPath();
        if (Path.of("").toRealPath().startsWith(archiveRoot)) {
            throw new IllegalArgumentException("run from outside the archive");
        }
        Path out = SleepwordsDir.of(dataRoot);
        if (out.startsWith(archiveRoot) || archiveRoot.startsWith(out)) {
            throw new IllegalArgumentException("the data root and the archive overlap");
        }
        SleepwordsDir.makeEmpty(out);

        // Every original by its bytes, for the pictures filed under another name than their original's.
        Map<ByteBuffer, String> byBytes = new HashMap<>();
        List<String> originalNames = names(originals, ".bin");
        for (String name : originalNames) {
            byBytes.put(ByteBuffer.wrap(Files.readAllBytes(originals.resolve(name))), name);
        }
        Set<String> originalSet = new HashSet<>(originalNames);
        Set<String> proven = new HashSet<>();
        List<String> names = names(pictures, ".png");
        List<Unproven> unproven = new ArrayList<>();
        int written = 0;
        int own = 0;
        int other = 0;
        int sameBytes = 0;
        for (String name : names) {
            BufferedImage lowered;
            try {
                lowered = lowered(pictures.resolve(name));
            } catch (IOException e) {
                unproven.add(new Unproven(name, e.getMessage()));
                continue;
            }
            Path target = out.resolve(name);
            if (!out.equals(target.getParent())) {
                unproven.add(new Unproven(name, "its name is not a file name"));
                continue;
            }
            if (!ImageIO.write(lowered, "png", target.toFile())) {
                throw new IOException("no PNG writer");
            }
            byte[] converted = Captcha.runLength(target.toFile());
            String ownName = name.substring(0, name.length() - ".png".length()) + ".bin";
            String match;
            boolean bytes;
            if (originalSet.contains(ownName)) {
                byte[] original = Files.readAllBytes(originals.resolve(ownName));
                bytes = Arrays.equals(original, converted);
                match = bytes || sameImage(original, converted) ? ownName : null;
                if (match == null) {
                    unproven.add(new Unproven(name, "moved two rows down it is not the image of its original"
                            + (byBytes.containsKey(ByteBuffer.wrap(converted)) ? "" : ", nor of any other in the archive")));
                } else {
                    own++;
                }
            } else {
                String found = byBytes.get(ByteBuffer.wrap(converted));
                bytes = found != null;
                match = found != null && word(found).equals(word(name)) ? found : null;
                if (match == null) {
                    unproven.add(new Unproven(name, "no original of its name, and none of its word with its image"));
                } else {
                    other++;
                }
            }
            if (match == null) {
                Files.delete(target);
                continue;
            }
            proven.add(match);
            written++;
            sameBytes += bytes ? 1 : 0;
        }
        List<String> fromPacket = new ArrayList<>();
        List<Unproven> leftOut = new ArrayList<>();
        for (String name : originalNames) {
            if (proven.contains(name)) {
                continue;
            }
            String pictureName = name.substring(0, name.length() - ".bin".length()) + ".png";
            Path target = out.resolve(pictureName);
            if (!out.equals(target.getParent()) || Files.exists(target, LinkOption.NOFOLLOW_LINKS)) {
                leftOut.add(new Unproven(name, "its picture's name is taken or is not a file name"));
                continue;
            }
            byte[] packet = Files.readAllBytes(originals.resolve(name));
            boolean[] pixels;
            try {
                pixels = SleepImage.decode(packet);
            } catch (IllegalArgumentException e) {
                leftOut.add(new Unproven(name, "the packet does not decode"));
                continue;
            }
            if (!ImageIO.write(SleepImage.picture(pixels), "png", target.toFile())) {
                throw new IOException("no PNG writer");
            }
            if (Arrays.equals(packet, Captcha.runLength(target.toFile()))) {
                fromPacket.add(pictureName);
            } else {
                Files.delete(target);
                leftOut.add(new Unproven(name, "upstream's conversion of its decoded image is not the packet's bytes"));
            }
        }
        return new Report(names.size(), written, own, other, sameBytes, unproven, fromPacket, leftOut);
    }

    /** The regular files directly in {@code dir} whose names end so, links not followed, sorted. */
    private static List<String> names(Path dir, String ending) throws IOException {
        try (Stream<Path> files = Files.list(dir)) {
            return files.filter(p -> Files.isRegularFile(p, LinkOption.NOFOLLOW_LINKS)).map(p -> p.getFileName().toString())
                    .filter(n -> n.endsWith(ending)).sorted().toList();
        }
    }

    /** The word a file's name gives, as upstream's loader reads it (CaptchaGenerator.java:101-118). */
    private static String word(String name) {
        int end = name.indexOf('_', 6);
        return end < 6 ? name : name.substring(6, end);
    }

    /**
     * The picture two rows lower, black and white, one bit a pixel: a pixel is white where upstream's conversion
     * reads it as set (its ARGB above -5000, CaptchaGenerator.java:235). Refused where the rows that fall off the
     * bottom hold anything, or the picture is not the archive's 255 or 256 by 40.
     */
    private static BufferedImage lowered(Path file) throws IOException {
        BufferedImage picture = ImageIO.read(file.toFile());
        if (picture == null) {
            throw new IOException("not a picture");
        }
        int width = picture.getWidth();
        if ((width != WIDTH && width != WIDTH + 1) || picture.getHeight() != HEIGHT) {
            throw new IOException("its size is " + width + " by " + picture.getHeight());
        }
        BufferedImage lowered = new BufferedImage(width, HEIGHT, BufferedImage.TYPE_BYTE_BINARY);
        for (int y = 0; y < HEIGHT; y++) {
            for (int x = 0; x < width; x++) {
                boolean white = picture.getRGB(x, y) > -5000;
                if (y >= HEIGHT - ROWS) {
                    if (white) {
                        throw new IOException("its last " + ROWS + " rows are not empty");
                    }
                } else if (white) {
                    lowered.setRGB(x, y + ROWS, 0xFFFFFFFF);
                }
            }
        }
        return lowered;
    }

    private static boolean sameImage(byte[] original, byte[] converted) {
        try {
            return Arrays.equals(SleepImage.decode(original), SleepImage.decode(converted));
        } catch (IllegalArgumentException e) {
            return false;
        }
    }
}
