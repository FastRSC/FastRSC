package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/**
 * A message whose payload is copied from what another outbox's generator wrote ({@link Outbox#send(Outbound.ServerMessage,
 * Outbox.Kept)}) is the frame {@link Outbox#send} writes, in every family's framing: around the one-byte length's 160,
 * with characters past ASCII, between other frames, an ISAAC family's opcode encoded in its turn.
 */
class OutboxKeptTest {

    private static final int[] VERSIONS = {10010, 38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235};

    /** A client's generator; a 69 client's its own, as at login. */
    private static Generator generator(ClientProfile.Family family) {
        return family == ClientProfile.Family.R69 ? new fastrsc.server.protocol.rev69.Generator(id -> false, id -> false)
                : Codecs.generator(family, null);
    }

    private static Outbox outbox(int version, int seed, Generator g) {
        ClientProfile.Family family = ClientProfile.Family.of(version);
        Outbox o = new Outbox();
        switch (Codecs.framing(family)) {
            case CUSTOM -> {}
            case ISAAC -> o.authentic(new Isaac(new int[] {seed, 3, 5, 9}), family);
            default -> o.plain(Codecs.framing(family), g);
        }
        return o;
    }

    @Test
    void a_kept_payload_is_the_frame_the_generator_writes() {
        SplittableRandom r = new SplittableRandom(12);
        List<Outbound.ServerMessage> messages = new java.util.ArrayList<>();
        for (int n : new int[] {0, 1, 2, 150, 154, 155, 156, 157, 158, 159, 160, 161, 300}) {
            for (int type : new int[] {0, 3}) {
                messages.add(new Outbound.ServerMessage(0, type, "m".repeat(n)));
                messages.add(new Outbound.ServerMessage(type, type, "é".repeat(n / 2)));
            }
        }
        for (int round = 0; round < 20; round++) {
            Outbox.Kept kept = new Outbox.Kept();
            Set<String> written = new HashSet<>();
            int readers = 60;
            Outbox[] plain = new Outbox[readers];
            Outbox[] copied = new Outbox[readers];
            int[] versions = new int[readers];
            Generator[] generators = new Generator[readers];
            for (int i = 0; i < readers; i++) {
                versions[i] = VERSIONS[r.nextInt(VERSIONS.length)];
                generators[i] = generator(ClientProfile.Family.of(versions[i]));
                plain[i] = outbox(versions[i], i, generators[i]);
                copied[i] = outbox(versions[i], i, generator(ClientProfile.Family.of(versions[i])));
            }
            for (int step = 0; step < 40; step++) {
                Outbound.ServerMessage m = messages.get(r.nextInt(messages.size()));
                // An equal message, not the same one, reads the kept payload too.
                Outbound.ServerMessage equal = new Outbound.ServerMessage(m.icon(), m.type(), new String(m.message()));
                for (int i = 0; i < readers; i++) {
                    if (r.nextInt(4) == 0) {
                        Outbound other = r.nextBoolean() ? new Outbound.LogoutConfirm() : new Outbound.Built(48, new byte[r.nextInt(200)]);
                        plain[i].send(other);
                        copied[i].send(other);
                    }
                    plain[i].send(m);
                    copied[i].send(r.nextBoolean() ? m : equal, kept);
                    if (generators[i].opcode(m) >= 0) {
                        written.add(System.identityHashCode(generators[i].messageWriter()) + " " + m);
                    }
                }
            }
            for (int i = 0; i < readers; i++) {
                assertArrayEquals(plain[i].take(), copied[i].take(), "round " + round + ", reader " + i + " on " + versions[i]);
            }
            // A payload written once a message for every client of a family, 69's each with its own generator too.
            assertEquals(written.size(), kept.size(), "payloads kept");
        }
    }
}
