package fastrsc.content.api.util.rsc;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

/** {@code hashToUsername} (DataConversions.java:432-451), as {@code ::unhash} and the ban commands read a hash back. */
class DataConversionsTest {

    @Test
    void a_hash_reads_back_capitalised_at_the_start_and_after_a_space() {
        assertEquals("Explorer1", DataConversions.hashToUsername(DataConversions.usernameToHash("explorer1")));
        assertEquals("Mod Bob", DataConversions.hashToUsername(DataConversions.usernameToHash("mod bob")));
        assertEquals("", DataConversions.hashToUsername(0L));
        assertEquals("invalid_name", DataConversions.hashToUsername(-1L));
    }
}
