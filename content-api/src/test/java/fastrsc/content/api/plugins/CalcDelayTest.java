package fastrsc.content.api.plugins;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.ChatCipher;
import org.junit.jupiter.api.Test;

/**
 * The wait after a line said, by {@code say} or {@code npcsay}: 4 ticks for a line whose 235 chat-cipher encoding is 39
 * bytes or more, 3 below, a deliberate deviation (design §2, U215). Upstream waits 4 for 65 characters or more
 * (Functions.java:1148-1150).
 */
class CalcDelayTest {

    /** 67 characters, 303 bits: 3 ticks in 9 of 9 recorded (R-2b433617, R-06abbc6b); upstream waits 4. */
    private static final String DELRITH = "and thrusting Silverlight into Delrith, while he was newly summoned";
    /** 58 characters, 305 bits: 4 ticks in 6 of 6 recorded (R-fd0253fd, R-5dc6b15f); upstream waits 3. */
    private static final String KELI = "EVERYONE knows of Lady Keli and her prowess with the sword";

    @Test
    void aLineOf305BitsOrMoreWaitsFour() {
        assertEquals(305, ChatCipher.bitLength(KELI));
        assertEquals(4, Functions.calcDelay(KELI));
    }

    @Test
    void aLongLineOfFewerBitsWaitsThree() {
        assertEquals(303, ChatCipher.bitLength(DELRITH));
        assertEquals(3, Functions.calcDelay(DELRITH));
        assertEquals(3, Functions.calcDelay("Our little village has been dreadfully ravaged by an evil vampire"));
    }

    @Test
    void shortLinesAndTheNullLineWaitThree() {
        assertEquals(3, Functions.calcDelay("Hello"));
        assertEquals(3, Functions.calcDelay("null"));
        assertEquals(3, Functions.calcDelay(""));
        assertEquals(3, Functions.calcDelay("\u00ff"));
    }

    @Test
    void theBitsAreTheEncodingsLength() {
        for (String line : new String[] {DELRITH, KELI, "Hello", "", "£$%^&*()", "\u00f6\u00f7\u00f8\u00f9\u00fa\u00fb\u00fc\u00fd\u00fe\u00ff"}) {
            byte[] encoded = ChatCipher.encode(line);
            int head = line.length() < 128 ? 1 : 2;
            assertEquals(encoded.length - head, (ChatCipher.bitLength(line) + 7) / 8, line);
        }
    }
}
