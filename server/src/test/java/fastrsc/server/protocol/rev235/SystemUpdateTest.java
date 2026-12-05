package fastrsc.server.protocol.rev235;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import fastrsc.server.protocol.Isaac;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import org.junit.jupiter.api.Test;

/**
 * The system-update countdown, a deliberate deviation (design §2, U46) for a client of 196 to 235, catalogue P7: the ticks
 * left, as Jagex's servers sent them, falling by exactly ten a send; upstream's truncated seconds converted would drift
 * (300, 289, 279, 268; Payload235Generator.java:161, Payload203Generator.java:160-163). The custom client keeps
 * upstream's conversion (PayloadCustomGenerator.java:203-206).
 */
class SystemUpdateTest {

    /** A shutdown of 192 s at 640 ms: 300 ticks, a send every ten, the seconds left as {@code getTimeLeftMillis} truncates them. */
    @Test
    void a235ClientIsSentTheTicksLeft() {
        int[] seconds = {192, 185, 179, 172};
        int[] ticks = {300, 290, 280, 270};
        for (int i = 0; i < ticks.length; i++) {
            byte[] payload = payload235(new Outbound.SystemUpdate(seconds[i], ticks[i]));
            assertArrayEquals(new byte[] {(byte) (ticks[i] >> 8), (byte) ticks[i]}, payload);
        }
    }

    @Test
    void aClientOf196To203IsSentTheTicksLeft() {
        int[] seconds = {192, 185, 179, 172};
        int[] ticks = {300, 290, 280, 270};
        for (fastrsc.server.protocol.rev203.Revision r : fastrsc.server.protocol.rev203.Revision.values()) {
            for (int i = 0; i < ticks.length; i++) {
                Outbox o = new Outbox();
                fastrsc.server.protocol.rev203.Generator.of(r).write(new Outbound.SystemUpdate(seconds[i], ticks[i]), o);
                assertArrayEquals(new byte[] {(byte) (ticks[i] >> 8), (byte) ticks[i]}, o.take(), r + " at " + seconds[i] + " s");
            }
        }
    }

    @Test
    void theCustomClientIsSentTheSecondsConverted() {
        int[] seconds = {192, 185, 179, 172};
        int[] sent = {300, 289, 279, 268};
        for (int i = 0; i < seconds.length; i++) {
            Outbox o = new Outbox();
            fastrsc.server.protocol.custom.Generator.INSTANCE.write(new Outbound.SystemUpdate(seconds[i], 300 - 10 * i), o);
            assertArrayEquals(new byte[] {(byte) (sent[i] >> 8), (byte) sent[i]}, o.take());
        }
    }

    /** The frame a 235 client is sent, unciphered: length, opcode 52, the payload's first byte, its last byte before it. */
    private static byte[] payload235(Outbound p) {
        Outbox o = new Outbox();
        o.authentic(new Isaac(new int[] {0, 0, 0, 0}), fastrsc.server.protocol.ClientProfile.Family.R235);
        o.send(p);
        byte[] frame = o.take();
        // Below 160 the payload's last byte goes between the length and the opcode (RSCProtocolEncoderMain.java:47-100).
        byte[] payload = new byte[frame[0] - 1];
        System.arraycopy(frame, 3, payload, 0, payload.length - 1);
        payload[payload.length - 1] = frame[1];
        return payload;
    }
}
