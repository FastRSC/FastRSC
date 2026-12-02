package fastrsc.tools.rerecord;

import fastrsc.harness.recording.ConnLog;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import fastrsc.harness.wire.Opcodes;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * What a rerecorded file must show for its translation to have landed as meant: every kept connection
 * logged in as its version with the keys it was given (none from 115 to 177), joined before its first coded packet was delivered,
 * where its source joined; its inbound stream decodes to the opcodes sent, in order; and its outbound
 * stream frames to its end under the same keys, every opcode one its version's family has, with a tick end
 * where the family's 79 is the NPC update the reference counts as a tick's bundle (reference Player.java:2596-2612).
 */
final class Check {

    private Check() {}

    static List<String> run(Translation t, Path out) throws IOException {
        List<String> problems = new ArrayList<>();
        Recording r = Recording.load(out);
        int kept = 0;
        for (Translation.Conn c : t.conns.values()) {
            if (!c.kept()) {
                continue;
            }
            kept++;
            ConnLog log = r.conns().get(c.ordinal);
            String who = "conn " + c.source + " (" + t.version + " #" + c.ordinal + ")";
            if (log == null) {
                problems.add(who + ": not in the recording");
                continue;
            }
            if (c.loginEnd < 0) {
                continue;
            }
            Rec.Login login = log.login();
            if (login == null) {
                problems.add(who + ": no LOGIN");
                continue;
            }
            if (login.clientVersion() != t.version || !Arrays.equals(login.keys(), c.keys)) {
                problems.add(who + ": LOGIN " + login);
            }
            if (c.joinTick != Rec.NO_TICK && log.join() == null) {
                problems.add(who + ": the source joined at tick " + c.joinTick + ", this did not (response " + login.response() + ")");
            }
            if (log.join() != null && c.loginEnd >= 0) {
                for (Translation.Delivery d : c.deliveries) {
                    if (d.offset() > c.loginEnd) {
                        if (d.tick() <= log.join().tick()) {
                            problems.add(who + ": coded packets delivered before tick " + d.tick() + ", joined at " + log.join().tick());
                        }
                        break;
                    }
                }
            }
            List<Frame> in = FrameIndex.decodeIn(log.in(0, log.inSize()), (int) log.inSize(), c.keys, t.version);
            List<Integer> got = in.stream().map(f -> f.opcode).toList();
            List<Integer> sent = c.sent.stream().map(Translation.Sent::opcode).limit(got.size()).toList();
            if (!got.equals(sent) || in.stream().anyMatch(f -> f.kind != Frame.Kind.FRAME)) {
                problems.add(who + ": inbound decodes to " + abbreviate(got) + ", sent " + abbreviate(sent));
            }
            List<Frame> outFrames = FrameIndex.decodeOut(log.out().copy(0, log.outSize()), (int) log.outSize(), log.outInfo());
            int frames = 0;
            int ends = 0;
            for (Frame f : outFrames) {
                if (f.kind == Frame.Kind.FRAME) {
                    frames++;
                    ends += f.opcode == 248 ? 1 : 0;
                    if (Opcodes.out(true, t.version, f.opcode) == null) {
                        problems.add(who + ": outbound opcode " + f.opcode + " at " + f.start + " is none of " + t.version + "'s");
                        break;
                    }
                } else if (f.kind != Frame.Kind.SESSION_ID && f.kind != Frame.Kind.LOGIN_RESPONSE) {
                    problems.add(who + ": outbound " + f + " after " + frames + " frames");
                    break;
                }
            }
            if (log.join() != null && ends == 0 && "SEND_NPC_COORDS".equals(Opcodes.out(true, t.version, 79))) {
                problems.add(who + ": no tick-end frame in " + frames + " frames");
            }
        }
        if (r.conns().size() != kept) {
            problems.add(r.conns().size() + " connections recorded, " + kept + " driven");
        }
        if (r.asyncCount() > 0) {
            problems.add(r.asyncCount() + " ASYNC records");
        }
        return problems;
    }

    private static String abbreviate(List<Integer> l) {
        return l.size() <= 12 ? l.toString() : l.subList(0, 12) + "… (" + l.size() + ")";
    }
}
