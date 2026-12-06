package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.net.Frame;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The launcher's {@link ClientCommand} against each family's own parser and generator: the command a frame carries, and
 * a game message's frame as the world writes it on a channel.
 */
class ClientCommandTest {

    private static final ParseContext CONTEXT = new ParseContext() {
        public boolean loggedIn() {
            return true;
        }

        public boolean duelDeclinable() {
            return false;
        }

        public boolean wantBankNotes() {
            return false;
        }

        public boolean wantDropX() {
            return false;
        }

        public boolean wantEquipmentTab() {
            return false;
        }

        public byte[] decryptRsa(byte[] block) {
            return block;
        }
    };

    /** Every version of a family: 0 to 300 and the custom client's range, sampled. */
    private static List<Integer> versions() {
        List<Integer> out = new ArrayList<>();
        for (int v = 0; v <= 300; v++) {
            if (ClientProfile.Family.of(v) != null) {
                out.add(v);
            }
        }
        out.addAll(List.of(10001, 10010, 19999));
        return out;
    }

    /** A family's generator on a channel; a 69 client's its own, as at login. */
    private static Generator generator(ClientProfile.Family family) {
        return family == ClientProfile.Family.R69 ? new fastrsc.server.protocol.rev69.Generator(id -> false, id -> false)
                : Codecs.generator(family, null);
    }

    @Test
    void a_game_message_is_the_frame_the_world_writes_on_a_channel() {
        List<String> texts = new ArrayList<>(List.of("", "Log out and back in to switch to world 3", "é and ü"));
        for (int n : new int[] {1, 150, 154, 155, 156, 157, 158, 159, 160, 161, 300}) {
            texts.add("m".repeat(n));
        }
        for (int v : versions()) {
            ClientProfile.Family family = ClientProfile.Family.of(v);
            for (String text : texts) {
                Outbox o = new Outbox();
                Codecs.Framing framing = Codecs.channelFraming(family);
                if (framing != Codecs.Framing.CUSTOM) {
                    o.plain(framing, generator(family));
                }
                o.send(new Outbound.ServerMessage(0, 0, text));
                assertArrayEquals(o.take(), ClientCommand.serverMessage(v, text), "version " + v + ", \"" + text + "\"");
            }
        }
    }

    @Test
    void a_frames_command_is_the_one_the_familys_parser_reads() {
        List<byte[]> payloads = new ArrayList<>();
        for (String s : new String[] {"world 3\n", "world\n", "::world 3\n", "/world default\n", ":world\n", "hello\n",
            "\u0000world 3\u0000", "\u0000world\u0000", "\u0001world 3\u0000", "\u0000", "world 3", "x"}) {
            payloads.add(s.getBytes(StandardCharsets.ISO_8859_1));
        }
        for (int v : versions()) {
            ClientProfile.Family family = ClientProfile.Family.of(v);
            Decoder decoder = Codecs.decoder(family);
            boolean authentic = Codecs.framing(family) == Codecs.Framing.ISAAC || Codecs.framing(family) == Codecs.Framing.CLEAR;
            boolean seen = false;
            for (int op = 0; op < 256; op++) {
                for (byte[] p : payloads) {
                    // An authentic frame's Packet.getLength counts the opcode's byte under a one-byte length.
                    Frame f = new Frame(op, p, p.length + 3, true, authentic ? p.length + 1 : p.length);
                    String server;
                    try {
                        server = decoder.decode(f, CONTEXT) instanceof Inbound.Command c ? c.command() : null;
                    } catch (RuntimeException e) {
                        server = null;
                    }
                    String shared = ClientCommand.command(v, op, p);
                    if (server != null) {
                        assertEquals(server, shared, "version " + v + ", opcode " + op + ", " + new String(p, StandardCharsets.ISO_8859_1));
                        seen = true;
                    } else if (shared != null) {
                        assertEquals(false, shared.toLowerCase(java.util.Locale.ROOT).startsWith("world"),
                                "a frame the world reads as no command is no ::world: version " + v + ", opcode " + op + ", "
                                        + new String(p, StandardCharsets.ISO_8859_1));
                    }
                }
            }
            assertEquals(true, seen, "version " + v + " sends commands");
        }
    }
}
