package fastrsc.server.protocol.rev235;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.Reference;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/** The chat cipher's code lengths are the reference's {@code StringEncryption.init}, byte for byte. */
@Tag("differential")
class ChatCipherDifferentialTest {

    @Test
    void the_code_lengths_are_the_references() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        try (Reference ref = new Reference(Reference.jar())) {
            byte[] theirs = (byte[]) Reference.field(ref.type("com.openrsc.server.util.rsc.StringEncryption"), "init").get(null);
            byte[] ours = (byte[]) Reference.field(ChatCipher.class, "INIT").get(null);
            assertArrayEquals(theirs, ours);
        }
    }
}
