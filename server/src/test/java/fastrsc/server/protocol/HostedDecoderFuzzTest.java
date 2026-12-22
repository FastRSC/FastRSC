package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import fastrsc.server.net.Frame;
import fastrsc.server.protocol.HostedCommandSamples.State;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/**
 * The hosted decoder fuzzed: commands an engine could send, whole or mangled (bits flipped, bytes cut, put in or
 * overwritten, kinds swapped), and bytes at random. Each reads into a record of an op the custom client sends, or
 * nothing where the parse state makes nothing of it, or throws {@link MalformedPacket}, which ends the seat's packets
 * as a client's: never another throw. {@code -Dfastrsc.hostedFuzz=N} runs N inputs, from a seed of
 * {@code -Dfastrsc.hostedFuzzSeed}. A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedDecoderFuzzTest {

    private static final List<State> STATES = State.all();

    @Test
    void any_bytes_read_into_a_clients_record_or_are_malformed() {
        int inputs = Integer.getInteger("fastrsc.hostedFuzz", 300_000);
        long seed = Long.getLong("fastrsc.hostedFuzzSeed", 17);
        SplittableRandom r = new SplittableRandom(seed);
        int read = 0;
        int malformed = 0;
        for (int i = 0; i < inputs; i++) {
            int kind;
            byte[] b;
            if (r.nextInt(8) == 0) {
                kind = r.nextInt(HostedDecoder.LAST + 3);
                b = new byte[r.nextInt(24)];
                r.nextBytes(b);
            } else {
                var s = HostedCommandSamples.sample(1 + r.nextInt(HostedDecoder.LAST), r);
                kind = r.nextInt(16) == 0 ? 1 + r.nextInt(HostedDecoder.LAST) : s.kind();
                b = mangle(s.fields(), r);
            }
            State c = STATES.get(r.nextInt(STATES.size()));
            try {
                Inbound in = HostedDecoder.INSTANCE.decode(new Frame(kind, b, b.length + 1, true, b.length, null, false, true), c);
                if (in != null && !Codecs.sends(ClientProfile.Family.CUSTOM, in.op())) {
                    fail("command " + kind + " " + HexFormat.of().formatHex(b) + " made " + in.op() + ", which no custom client sends");
                }
                read++;
            } catch (MalformedPacket e) {
                malformed++;
            } catch (RuntimeException e) {
                throw new AssertionError("command " + kind + " " + HexFormat.of().formatHex(b) + " in " + c + " (seed " + seed + ", input " + i
                        + ")", e);
            }
        }
        System.out.println("HostedDecoderFuzzTest: " + inputs + " inputs, " + read + " read, " + malformed + " malformed");
        assertTrue(read > inputs / 10 && malformed > inputs / 10, "both outcomes reached: " + read + " read, " + malformed + " malformed");
    }

    /** Whole a quarter of the time, else changed one to three times. */
    private static byte[] mangle(byte[] b, SplittableRandom r) {
        if (r.nextInt(4) == 0) {
            return b;
        }
        byte[] out = b;
        for (int k = 1 + r.nextInt(3); k > 0; k--) {
            switch (r.nextInt(5)) {
                case 0 -> {
                    if (out.length > 0) {
                        out = out.clone();
                        out[r.nextInt(out.length)] ^= (byte) (1 << r.nextInt(8));
                    }
                }
                case 1 -> out = Arrays.copyOf(out, r.nextInt(out.length + 1));
                case 2 -> {
                    int at = r.nextInt(out.length + 1);
                    byte[] x = new byte[out.length + 1 + r.nextInt(3)];
                    System.arraycopy(out, 0, x, 0, at);
                    for (int j = at; j < at + x.length - out.length; j++) {
                        x[j] = (byte) r.nextInt(256);
                    }
                    System.arraycopy(out, at, x, at + x.length - out.length, out.length - at);
                    out = x;
                }
                case 3 -> {
                    if (out.length > 0) {
                        out = out.clone();
                        out[r.nextInt(out.length)] = (byte) (r.nextBoolean() ? 0xFF : r.nextBoolean() ? 0x80 : 10);
                    }
                }
                default -> {
                    if (out.length >= 2) {
                        // A string's or a count's length set large.
                        out = out.clone();
                        int at = r.nextInt(out.length - 1);
                        out[at] = (byte) r.nextInt(256);
                        out[at + 1] = (byte) r.nextInt(256);
                    }
                }
            }
        }
        return out;
    }
}
