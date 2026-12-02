package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.Reference;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * An authentic registration's answer against the reference's {@code RegisterLoginResponse.translateNewToOld(code,
 * version, true)} (RegisterLoginResponse.java:29-119), which {@code CharacterCreateRequest} sends a client of 204 or
 * below (CharacterCreateRequest.java:142-144): every code from -1 to 110 at each version either side of its branches.
 */
@Tag("differential")
class RegisterCodeDifferentialTest {

    @Test
    void every_code_is_translated_as_the_reference_translates_it() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        try (Reference ref = new Reference(Reference.jar())) {
            for (int version : new int[] {14, 38, 74, 92, 93, 127, 135, 177, 178, 203, 204}) {
                for (int code = -1; code <= 110; code++) {
                    Object theirs = ref.callStatic("com.openrsc.server.util.rsc.RegisterLoginResponse", "translateNewToOld", code,
                            version, true);
                    assertEquals(theirs, Logins.registerCode(code, version), "code " + code + " at " + version);
                }
            }
        }
    }
}
