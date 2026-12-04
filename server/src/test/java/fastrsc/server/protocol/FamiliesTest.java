package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.net.FrameReader;
import org.junit.jupiter.api.Test;

/** The launcher's {@link Families} against the server's own {@link Codecs} and {@link ClientProfile.Family#of}. */
class FamiliesTest {

    @Test
    void every_version_frames_as_its_family_does() {
        for (int v = -1; v <= 70000; v++) {
            ClientProfile.Family f = ClientProfile.Family.of(v);
            FrameReader.Framing expected = f == null ? null : FrameReader.Framing.valueOf(Codecs.framing(f).name());
            assertEquals(expected, Families.framing(v), "version " + v);
        }
    }

    @Test
    void every_isaac_familys_check_is_the_servers() {
        for (int v = 0; v <= 300; v++) {
            ClientProfile.Family f = ClientProfile.Family.of(v);
            Codecs.OpcodeCheck server = f == null ? null : Codecs.opcodeCheck(f);
            FrameReader.OpcodeCheck shared = Families.check(v);
            if (server == null) {
                assertNull(shared, "version " + v);
                continue;
            }
            for (int op = 0; op < 256; op++) {
                for (int length = 1; length < 160; length++) {
                    assertEquals(server.possiblyValid(op, length), shared.possiblyValid(op, length),
                            "version " + v + ", opcode " + op + ", length " + length);
                }
            }
        }
    }
}
