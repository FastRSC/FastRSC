package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.List;

/**
 * Prints one replay: its header, then every packet of both streams in frame order, server before
 * client within a frame. Each line is the frame, the time, the direction and the packet's index in
 * its own stream (the login is 0), the session, the opcode and its name, the payload length, and
 * the fields upstream's 235 layout reads from it (or the payload in hex where no layout is known or
 * it does not fit).
 *
 * <p>Usage: {@code Dump <replay dir or ID> [<output file> | -] [<upstream checkout>]}; an ID is looked up
 * under the archive root, the system property {@code replays.root}. The checkout's item definitions say
 * which inventory entries carry an amount. The header names the recording by its ID, not its path.
 */
public final class Dump {

    private Dump() {}

    public static void main(String[] args) throws IOException {
        Path upstream = Path.of(Dirs.of(args.length > 2 ? args[2] : null, "OPENRSC_UPSTREAM", "upstream's checkout as the third argument"));
        Defs defs = Defs.read(upstream);
        Layouts.stackable(defs::isStackable);
        Path dir = Recordings.ID.matcher(args[0]).matches()
            ? Recordings.resolve(Archive.root(System.getProperty("replays.root")), args[0])
            : Path.of(args[0]);
        Replay r = Replay.read(dir);
        boolean toFile = args.length > 1 && !args[1].equals("-");
        try (PrintStream out = toFile ? new PrintStream(Files.newOutputStream(Path.of(args[1])), false, "UTF-8") : System.out) {
            print(r, out);
        }
    }

    static void print(Replay r, PrintStream out) {
        out.printf("# %s%n", Recordings.id(r.dir));
        out.printf("# format %d, revision %d, %d keys%n", r.format, r.revision, r.keys.size());
        if (r.metadata != null) {
            out.printf("# metadata: %d frames, saved %s, conversion %d, user %08x%s%n", r.metadata.lengthFrames(),
                java.time.Instant.ofEpochMilli(r.metadata.savedMillis()), r.metadata.conversion(), r.metadata.userField(),
                r.metadata.extension().isEmpty() ? "" : ", extension " + r.metadata.extension());
        }
        out.printf("# in:  %s%n# out: %s%n", r.in, r.out);
        record Indexed(Packet p, int index) {}
        List<Indexed> all = new ArrayList<>(r.server.size() + r.client.size());
        for (int i = 0; i < r.server.size(); i++) {
            all.add(new Indexed(r.server.get(i), i));
        }
        for (int i = 0; i < r.client.size(); i++) {
            all.add(new Indexed(r.client.get(i), i));
        }
        all.sort(Comparator.comparingInt((Indexed x) -> x.p().frame()).thenComparing(x -> !x.p().fromServer()));
        HexFormat hex = HexFormat.of();
        for (Indexed x : all) {
            Packet p = x.p();
            String fields = Layouts.describe(p);
            if (fields == null) {
                fields = p.payload().length == 0 ? "" : hex.formatHex(p.payload(), 0, Math.min(p.payload().length, 64))
                    + (p.payload().length > 64 ? "..." : "");
            }
            out.printf("%8d %9.2f %s%-7d %d %3s %-34s %5d %s%n", p.frame(), p.seconds(), p.fromServer() ? "S" : "C", x.index(), p.session(),
                p.connect() ? "-" : Integer.toString(p.opcode()), p.name(), p.payload().length, fields);
        }
    }
}
