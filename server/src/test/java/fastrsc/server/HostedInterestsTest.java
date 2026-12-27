package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.HostedCommandSamples.Sample;
import fastrsc.server.protocol.HostedCommandSamples.Two;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedGenerator;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.io.TempDir;

/**
 * A seat's interests (docs/hosted-engine.md §8): the records of an interest its bot has not are not written to it, and
 * nothing else changes, the world's digests and every socket's bytes the same whatever it cares about; an INTEREST widens
 * them from the next tick. A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedInterestsTest {

    private static final long SEED = 11;
    private static final int TICKS = 24;
    /** The ticks Pal and Sub message each other in, and the tick a widened run's INTEREST comes before. */
    private static final int FIRST = 6;
    private static final int SECOND = 16;
    private static final int WIDEN = 12;

    /** The kinds of the records an interest gates ({@link HostedGenerator#interestOf}). */
    private static final Set<Integer> GATED = Set.of(HostedGenerator.TRADE_OPEN, HostedGenerator.TRADE_OFFERS,
            HostedGenerator.TRADE_ACCEPTED, HostedGenerator.TRADE_CONFIRM, HostedGenerator.TRADE_CLOSE, HostedGenerator.DUEL_OPEN,
            HostedGenerator.DUEL_OFFER, HostedGenerator.DUEL_RULES, HostedGenerator.DUEL_ACCEPTED, HostedGenerator.DUEL_CONFIRM,
            HostedGenerator.DUEL_CLOSE, HostedGenerator.PRIVATE_MESSAGE, HostedGenerator.PRIVATE_MESSAGE_SENT, HostedGenerator.BUBBLE,
            HostedGenerator.KILL_FEED, HostedGenerator.PARTY, HostedGenerator.PARTY_LEAVE, HostedGenerator.PARTY_INVITE,
            HostedGenerator.PARTY_SETTINGS, HostedGenerator.PARTY_LIST, HostedGenerator.CLAN, HostedGenerator.CLAN_LEAVE,
            HostedGenerator.CLAN_INVITE, HostedGenerator.CLAN_SETTINGS, HostedGenerator.CLAN_LIST);

    record Run(List<SteppedWorld.Tick> ticks, Map<String, List<String>> bytes, List<byte[]> records) {}

    private static void send(SteppedWorld w, String who, Sample s) throws Exception {
        w.send(who, s.kind(), s.fields(), s.opcode(), s.payload());
    }

    private static Run run(Path dir, int interests, int widenTo, SteppedWorld.Carrier carrier) throws Exception {
        List<SteppedWorld.Character> chars = List.of(new SteppedWorld.Character("Sub", 120, 648),
                new SteppedWorld.Character("Pal", 122, 649), new SteppedWorld.Character("Kim", 118, 652));
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of(), chars, carrier)) {
            w.login("Sub", true, interests);
            w.login("Pal", false);
            w.login("Kim", false);
            w.loginAll(20);
            for (int t = 0; t < TICKS; t++) {
                if (t == WIDEN && widenTo >= 0) {
                    w.interests("Sub", widenTo);
                }
                if (t == FIRST - 2) {
                    send(w, "Pal", new Two().line("Sub").sample(HostedDecoder.FRIEND_ADD, 195));
                    send(w, "Sub", new Two().line("Pal").sample(HostedDecoder.FRIEND_ADD, 195));
                } else if (t == FIRST || t == SECOND) {
                    send(w, "Pal", new Two().line("Sub").cipher("hi Sub " + t).sample(HostedDecoder.PRIVATE_MESSAGE, 218));
                    send(w, "Sub", new Two().line("Pal").cipher("hi Pal " + t).sample(HostedDecoder.PRIVATE_MESSAGE, 218));
                } else if (t % 5 == 3) {
                    w.walk("Kim", 118 + t % 3, 652 - t % 2);
                    w.heartbeat("Sub");
                    w.heartbeat("Pal");
                } else {
                    for (String n : w.online().values()) {
                        w.heartbeat(n);
                    }
                }
                w.step();
            }
            Map<String, List<String>> bytes = new LinkedHashMap<>();
            for (SteppedWorld.SocketClient c : w.sockets()) {
                bytes.put(c.name, List.copyOf(c.segments));
            }
            return new Run(List.copyOf(w.ticks), bytes, List.copyOf(((SteppedWorld.Seat) w.client("Sub")).records));
        }
    }

    /** A tick's records, those of {@code drop}'s kinds left out. */
    private static byte[] without(byte[] records, Set<Integer> drop) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ByteBuffer b = ByteBuffer.wrap(records);
        while (b.hasRemaining()) {
            int at = b.position();
            int length = b.getShort() & 0xFFFF;
            int kind = b.get() & 0xFF;
            if (!drop.contains(kind)) {
                out.write(records, at, length);
            }
            b.position(at + length);
        }
        return out.toByteArray();
    }

    /** The ticks whose records hold one of {@code kind}. */
    private static List<Integer> ticksWith(List<byte[]> records, int kind) {
        List<Integer> out = new ArrayList<>();
        for (int k = 0; k < records.size(); k++) {
            if (without(records.get(k), Set.of(kind)).length != records.get(k).length) {
                out.add(k);
            }
        }
        return out;
    }

    @org.junit.jupiter.params.ParameterizedTest
    @org.junit.jupiter.params.provider.EnumSource(SteppedWorld.Carrier.class)
    void a_seat_is_written_what_its_bot_cares_about_and_the_world_runs_the_same(SteppedWorld.Carrier carrier, @TempDir Path dir)
            throws Exception {
        Run all = run(dir.resolve("all"), HostedGenerator.ALL, -1, carrier);
        Run none = run(dir.resolve("none"), 0, -1, carrier);
        Run widened = run(dir.resolve("widened"), 0, HostedGenerator.CHAT, carrier);
        for (Run r : List.of(none, widened)) {
            assertEquals(all.ticks().size(), r.ticks().size());
            for (int k = 0; k < all.ticks().size(); k++) {
                assertEquals(SteppedWorld.digestOf(all.ticks().get(k).digest()), SteppedWorld.digestOf(r.ticks().get(k).digest()),
                        "tick " + all.ticks().get(k).tick() + "'s digest");
            }
            assertEquals(all.bytes(), r.bytes(), "the sockets' bytes");
        }
        List<Integer> heard = ticksWith(all.records(), HostedGenerator.PRIVATE_MESSAGE);
        assertEquals(2, heard.size(), "Pal's two messages to a seat that cares about everything");
        assertEquals(2, ticksWith(all.records(), HostedGenerator.PRIVATE_MESSAGE_SENT).size(), "and its own two");
        for (int k = 0; k < all.records().size(); k++) {
            assertEquals(java.util.HexFormat.of().formatHex(without(all.records().get(k), GATED)),
                    java.util.HexFormat.of().formatHex(none.records().get(k)), "tick " + k + "'s records, but the gated");
        }
        assertEquals(List.of(heard.getLast()), ticksWith(widened.records(), HostedGenerator.PRIVATE_MESSAGE),
                "the message after the INTEREST alone");
        assertTrue(heard.getFirst() < heard.getLast());
    }
}
