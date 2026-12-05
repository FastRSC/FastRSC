package fastrsc.tools.authentic;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * Where in the archives one finding was seen: how often, in how many recordings, and the first
 * examples in archive order. An example names the recording by its ID ({@link Recordings}), never by
 * its path, and the packet by its time and its index in the recording's decoded server stream (the
 * login response is packet 0; {@code dump} prints the index). Recordings whose path holds no '@'
 * are preferred as examples.
 */
final class Proof {

    static final int EXAMPLES = 3;

    /** One sighting: the recording's ID, its session (0 unless it reconnected), the server packet's index and frame. */
    record At(String id, int session, int packet, int frame) {

        String cite() {
            return Proof.cite(id, session, packet, frame);
        }
    }

    /** A packet of a recording as the docs cite it: the ID, the time, the server packet's index and a reconnect's session. */
    static String cite(String id, int session, int packet, int frame) {
        return id + " at " + time(frame) + ", server packet " + packet + (session > 0 ? " (session " + session + ")" : "");
    }

    int count;
    final Set<String> recordings = new HashSet<>();
    private final List<At> clean = new ArrayList<>(EXAMPLES);
    private final List<At> other = new ArrayList<>(EXAMPLES);

    void add(Archive.Entry entry, int packet, Packet p) {
        count++;
        boolean first = recordings.add(entry.id());
        At at = new At(entry.id(), p.session(), packet, p.frame());
        List<At> list = entry.relative().contains("@") ? other : clean;
        if (first && list.size() < EXAMPLES) {
            list.add(at);
        }
    }

    /** At most three examples, each from another recording. */
    List<At> examples() {
        List<At> out = new ArrayList<>(clean);
        for (At a : other) {
            if (out.size() < EXAMPLES) {
                out.add(a);
            }
        }
        return out;
    }

    String cites() {
        return String.join(" | ", examples().stream().map(At::cite).toList());
    }

    /** rscplus's frames (50 a second) as h:mm:ss.cc. */
    static String time(int frame) {
        int cs = frame * 2;
        int s = cs / 100;
        return String.format(Locale.ROOT, "%d:%02d:%02d.%02d", s / 3600, s / 60 % 60, s % 60, cs % 100);
    }
}
