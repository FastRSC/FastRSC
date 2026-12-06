package fastrsc.server.protocol;

import fastrsc.server.net.ChannelFrames;
import fastrsc.server.net.FrameReader;
import java.nio.charset.StandardCharsets;

/**
 * A command a player types ({@code ::world 3}) as its family's parser reads it off the frame the client sends, and a
 * game message as its family's generator writes it on a channel: for a reader that has no family's parsers or
 * generators, the launcher's. The server's own are each family's {@code Parser} and {@code Generator}, which
 * {@code ClientCommandTest} holds these to.
 */
public final class ClientCommand {

    private ClientCommand() {}

    /**
     * The command line a frame of a client of {@code version} carries after its login, without its {@code ::}, as the
     * family's parser reads it into an {@code Inbound.Command}: the custom family's and 115 to 203's a string to a newline,
     * 233 to 235's a zero, then a string to a zero, 38 to 69's a chat line starting with {@code /} or {@code ::}. Null for
     * any other frame, and for a version of no family.
     */
    public static String command(int version, int opcode, byte[] payload) {
        int[] ops = opcodes(version);
        if (ops == null) {
            return null;
        }
        if (version == 38 || version == 39 || version == 40 || version == 69) {
            if (opcode != ops[0]) {
                return null;
            }
            String line = toNewline(payload, 0);
            if (line.startsWith("/")) {
                return line.substring(1);
            }
            return line.startsWith("::") ? line.substring(2) : null;
        }
        if (opcode != ops[0]) {
            return null;
        }
        if (version >= 233 && version <= 235) {
            if (payload.length == 0) {
                // The parser's read throws, and the world drops the frame: no command.
                return null;
            }
            if (payload[0] != 0) {
                return "";
            }
            StringBuilder s = new StringBuilder();
            for (int i = 1; i < payload.length && payload[i] != 0; i++) {
                s.append((char) payload[i]);
            }
            return s.toString();
        }
        return toNewline(payload, 0);
    }

    /**
     * SEND_SERVER_MESSAGE of {@code text} as a game message (type 0, no icon, no sender), the whole frame as the world
     * writes it on a channel to a client of {@code version}: in the family's framing, an ISAAC family's opcode in the
     * clear, as a channel carries it. The custom family's an int icon, the type, the sender flag and the text to a
     * newline; 233 to 235's the type, the flag and the text between zeros; the rest the text alone.
     *
     * @throws IllegalArgumentException for a version of no family
     */
    public static byte[] serverMessage(int version, String text) {
        int[] ops = opcodes(version);
        if (ops == null) {
            throw new IllegalArgumentException("no family's version: " + version);
        }
        byte[] t = text.getBytes(StandardCharsets.UTF_8);
        FrameReader.Framing framing = Families.framing(version);
        if (framing == FrameReader.Framing.CUSTOM) {
            byte[] f = new byte[3 + 6 + t.length + 1];
            int n = f.length;
            f[0] = (byte) (n >> 8);
            f[1] = (byte) n;
            f[2] = (byte) ops[1];
            System.arraycopy(t, 0, f, 9, t.length);
            f[n - 1] = '\n';
            return f;
        }
        byte[] payload;
        if (version >= 233 && version <= 235) {
            payload = new byte[2 + 1 + t.length + 1];
            System.arraycopy(t, 0, payload, 3, t.length);
        } else {
            payload = t;
        }
        FrameReader.Head head = framing == FrameReader.Framing.U16 ? FrameReader.Head.U16
                : payload.length + 1 < 160 ? FrameReader.Head.ONE : FrameReader.Head.TWO;
        return ChannelFrames.encode(ops[1], payload, head);
    }

    /** The family's COMMAND opcode (38 to 69: CHAT_MESSAGE's) and SEND_SERVER_MESSAGE's; null for no family. */
    private static int[] opcodes(int version) {
        if (version > 10000 && version < 20000) {
            return new int[] {38, 131};
        }
        return switch (version) {
            case 38, 39, 40, 69 -> new int[] {3, 8};
            case 115, 140, 177 -> new int[] {7, 8};
            case 196 -> new int[] {171, 53};
            case 197, 198 -> new int[] {195, 202};
            case 199 -> new int[] {6, 3};
            case 200, 201 -> new int[] {32, 168};
            case 202 -> new int[] {90, 48};
            case 203 -> new int[] {38, 131};
            case 233, 234, 235 -> new int[] {38, 131};
            default -> null;
        };
    }

    /** {@code PacketReader.readString}: each byte a char, to a newline or the end. */
    private static String toNewline(byte[] b, int at) {
        StringBuilder s = new StringBuilder();
        for (int i = at; i < b.length && b[i] != 10; i++) {
            s.append((char) b[i]);
        }
        return s.toString();
    }
}
