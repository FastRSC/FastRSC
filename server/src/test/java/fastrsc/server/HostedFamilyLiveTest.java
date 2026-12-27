package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.embeddedpg.HeldPort;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.EngineFrames;
import fastrsc.server.net.HostedFamily;
import fastrsc.server.net.HostedWire;
import fastrsc.server.net.TestBotLink;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.protocol.HostedView;
import fastrsc.testing.TestInputs;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.time.Duration;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.TestInstance;
import org.junit.jupiter.api.io.TempDir;

/**
 * The hosted family on the launcher link (docs/self-hosted-bots.md §3): a channel of version 20001 plays its user's
 * character as a hosted seat, by a client's rules, and the link takes none of the trusted extension (§3.8): neither
 * granted at its WELCOME, nor any of its messages in a channel or of the link's own.
 * A deliberate deviation (design §2, D-hosted-family).
 */
class HostedFamilyLiveTest {

    private static final Duration WAIT = Duration.ofSeconds(15);

    /** A SEAT's header: its tick, flags, index and tile, and how many bytes of records follow. */
    private record Seat(long tick, int flags, int index, int x, int y, int records) {
        static Seat of(TestBotLink.GameFrame f) {
            ByteBuffer b = ByteBuffer.wrap(f.payload());
            return new Seat(b.getInt() & 0xFFFFFFFFL, b.get() & 0xFF, b.getShort() & 0xFFFF, b.getShort() & 0xFFFF, b.getShort() & 0xFFFF,
                    b.remaining());
        }

        boolean in() {
            return (flags & EngineFrames.IN_WORLD) != 0;
        }
    }

    @Test
    void a_hosted_family_channel_plays_its_users_character_as_a_seat_by_a_clients_rules(@TempDir Path dir) throws Exception {
        try (World w = World.boot(dir)) {
            w.server.call(() -> {
                w.server.world().inbound = new fastrsc.server.ops.InboundLog(1 << 20, null);
                return null;
            }, WAIT.toMillis());
            TestBotLink l = w.link();
            l.openHosted(0, w.number, "Alice", 0xFF);
            TestBotLink.Opened alice = l.opened(0, WAIT);
            assertEquals(BotWire.OK, alice.status(), "the session opens its user's character: " + alice);
            assertEquals(0x40, alice.code() & 0x40, "with the custom login's success code");
            TestBotLink.GameFrame rules = l.frame(0, WAIT);
            assertNotNull(rules, "a message after the OPENED");
            assertEquals(HostedFamily.RULES, rules.opcode(), "the channel's RULES first");
            assertEquals(w.server.config().game().idleTimer(), java.nio.ByteBuffer.wrap(rules.payload()).getInt(), "the world's idle_timer");
            Seat first = inWorld(l, 0);
            assertEquals(120, first.x());
            assertEquals(648, first.y());
            int records = first.records();
            Seat next = Seat.of(l.await(0, HostedFamily.SEAT, WAIT));
            for (int i = 0; i < 3; i++) {
                assertEquals(first.tick() + 1 + i, next.tick(), "a SEAT a tick, in the world's batch");
                records += next.records();
                next = Seat.of(l.await(0, HostedFamily.SEAT, WAIT));
            }
            assertTrue(records > 0, "its records, the login state's among them");

            l.message(0, HostedFamily.COMMAND, (byte) HostedDecoder.WALK, (byte) 0, (byte) 123, (byte) (648 >> 8), (byte) 648, (byte) 0);
            Seat walked = null;
            for (int i = 0; i < 40 && (walked == null || walked.x() != 123); i++) {
                walked = Seat.of(l.await(0, HostedFamily.SEAT, WAIT));
            }
            assertEquals(123, walked.x(), "its command walks its player, as a client's packet would");
            byte[] ring = w.server.call(() -> w.server.world().inbound.ringBytes(), WAIT.toMillis());
            java.util.List<fastrsc.server.ops.InboundRecords.Packet> logged = new java.util.ArrayList<>();
            fastrsc.server.ops.InboundRecords.read(new java.io.ByteArrayInputStream(ring), r -> {
                if (r instanceof fastrsc.server.ops.InboundRecords.Packet p) {
                    logged.add(p);
                }
            });
            assertTrue(logged.stream().anyMatch(p -> p.opcode() == HostedDecoder.WALK && (p.flags() & fastrsc.server.ops.InboundLog.HOSTED) != 0),
                    "the inbound log keeps its command as a hosted command, which a replay reads with the hosted decoder: " + logged);

            l.openHosted(1, w.number, "Stranger", 0xFF);
            assertEquals(BotWire.NOT_YOURS, l.opened(1, WAIT).status(), "another user's character");

            l.message(0, HostedFamily.COMMAND, (byte) HostedDecoder.LOGOUT);
            TestBotLink.GameFrame control = l.await(0, HostedFamily.CONTROL, WAIT);
            assertNotNull(control, "a CONTROL before the channel closes");
            assertEquals(EngineFrames.CLOSED, control.payload()[0] & 0xFF, "the seat closed");
            assertEquals(EngineFrames.closedCode(fastrsc.server.persist.LoginHistory.End.LOGOUT), control.payload()[1] & 0xFF,
                    "for its logout, as a trusted seat's engine is told");
            assertEquals(new TestBotLink.Closed(0, BotWire.BY_SERVER), l.closed(0, WAIT));
            assertTrue(!l.ended(), "the link plays on");
        }
    }

    @Test
    void the_launcher_link_takes_no_trusted_extension(@TempDir Path dir) throws Exception {
        try (World w = World.boot(dir)) {
            // Each type of a message no seat sends, the trusted extension's among them, in a hosted-family channel.
            int[] types = {0, 3, EngineFrames.SNAPSHOT, EngineFrames.CHECK_VIEWS, EngineFrames.DETACH, EngineFrames.MEMORY,
                EngineFrames.STATUS, EngineFrames.CPU, EngineFrames.VARS, EngineFrames.HEARD, EngineFrames.NOTES, 255};
            for (int type : types) {
                TestBotLink l = w.link();
                l.openHosted(0, w.number, "Bob", 0xFF);
                assertEquals(BotWire.OK, l.opened(0, WAIT).status());
                inWorld(l, 0);
                l.message(0, type, new byte[] {0, 0, 0, 1});
                TestBotLink.Error e = l.error(WAIT);
                assertNotNull(e, "type " + type + " is the link's protocol error");
                assertEquals(BotWire.PROTOCOL_ERROR, e.code(), "type " + type + ": " + e);
            }
            // An OPEN with a trusted seat's fields, its hosted token and address, in the limits' place.
            TestBotLink l = w.link();
            byte[] token = "a-hosted-token".getBytes(java.nio.charset.StandardCharsets.UTF_8);
            ByteBuffer trusted = ByteBuffer.allocate(4 + token.length + 2);
            trusted.putShort((short) token.length).put(token).putShort((short) 0).putShort((short) 0xFF);
            l.openWith(0, w.number, HostedFamily.VERSION, "Carol", trusted.array());
            TestBotLink.Error e = l.error(WAIT);
            assertNotNull(e, "an OPEN with the trusted fields is the link's protocol error");
            assertEquals(BotWire.PROTOCOL_ERROR, e.code());
            assertEquals(0, w.server.call(() -> w.server.online("carol") == null ? 0 : 1, 5000), "no login");

            // A HELLO that asks for the extension: never granted on the launcher link.
            TestBotLink asking = TestBotLink.tcpAsking(w.botPort(), "127.0.0.1", w.session(), HostedWire.EXTENSION);
            TestBotLink.Welcome welcome = asking.welcome(WAIT);
            assertNotNull(welcome, "the link welcomed");
            assertEquals(0, welcome.capabilities() & HostedWire.EXTENSION, "no extension granted");
            asking.close();
            // Each of the extension's frames of the link's own, a seat open beside it.
            for (int type = HostedWire.TICK; type <= HostedWire.MEMORY_ANSWER; type++) {
                TestBotLink x = w.link();
                x.openHosted(0, w.number, "Bob", 0xFF);
                assertEquals(BotWire.OK, x.opened(0, WAIT).status());
                inWorld(x, 0);
                x.control(type, new byte[] {1, 1, 0});
                TestBotLink.Error xe = x.error(WAIT);
                assertNotNull(xe, "frame " + type + " is the link's protocol error");
                assertEquals(BotWire.PROTOCOL_ERROR, xe.code(), "frame " + type + ": " + xe);
            }
            // A COMMANDS batch letting the seat go, as the internal socket's wire takes it: refused before an entry.
            HostedWire.EngineEnd engine = new HostedWire.EngineEnd();
            engine.write(EngineFrames.frame(EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL).toByteArray()));
            byte[] detach = engine.write(EngineFrames.frame(EngineFrames.COMMANDS, new EngineFrames.Out().u16(w.number).u32(1).u32(1)
                    .u8(EngineFrames.DETACH).u32(0).u16(0).toByteArray()));
            TestBotLink d = w.link();
            d.openHosted(0, w.number, "Bob", 0xFF);
            assertEquals(BotWire.OK, d.opened(0, WAIT).status());
            inWorld(d, 0);
            d.bytes(detach);
            TestBotLink.Error de = d.error(WAIT);
            assertNotNull(de, "the internal socket's COMMANDS is the link's protocol error");
            assertEquals(BotWire.PROTOCOL_ERROR, de.code(), "" + de);

            // A malformed command closes its channel alone.
            TestBotLink m = w.link();
            m.openHosted(0, w.number, "Dave", 0xFF);
            m.openHosted(1, w.number, "Erin", 0xFF);
            assertEquals(BotWire.OK, m.opened(0, WAIT).status());
            assertEquals(BotWire.OK, m.opened(1, WAIT).status());
            inWorld(m, 0);
            inWorld(m, 1);
            m.message(0, HostedFamily.COMMAND, (byte) HostedDecoder.WALK, (byte) 0);
            assertNotNull(m.closed(0, WAIT), "the malformed command's channel closed");
            m.drain(1);
            assertNotNull(m.await(1, HostedFamily.SEAT, WAIT), "the other plays on");
            assertTrue(!m.ended(), "the link up");
        }
    }

    @Test
    void a_hosted_family_channels_commands_are_held_to_the_packet_filter(@TempDir Path dir) throws Exception {
        try (World w = World.boot(dir)) {
            TestBotLink l = w.link();
            l.openHosted(0, w.number, "Frank", 0xFF);
            assertEquals(BotWire.OK, l.opened(0, WAIT).status());
            inWorld(l, 0);
            // Past max_packets_per_second (100) in one second.
            java.io.ByteArrayOutputStream burst = new java.io.ByteArrayOutputStream();
            for (int i = 0; i < 150; i++) {
                burst.writeBytes(EngineFrames.frame(HostedFamily.COMMAND, new byte[] {(byte) HostedDecoder.HEARTBEAT}));
            }
            l.raw(0, burst.toByteArray());
            TestBotLink.GameFrame control = l.await(0, HostedFamily.CONTROL, WAIT);
            assertNotNull(control, "the channel closed by the filter");
            assertEquals(EngineFrames.CLOSED, control.payload()[0] & 0xFF);
            assertEquals(EngineFrames.CLOSED_FLOOD, control.payload()[1] & 0xFF, "for its flood, as a client's channel is");
            assertNotNull(l.closed(0, WAIT));
        }
    }

    /**
     * The view on the launcher link (§3.3): the server keeps the channel's player's view as a socket's and writes it to
     * the seat as VIEW records, its custom client's updates and no more; a bot with no players interest is written no
     * players list and, of the player updates, its own alone.
     */
    @Test
    void a_hosted_family_channel_is_written_its_players_view_as_records(@TempDir Path dir) throws Exception {
        try (World w = World.boot(dir)) {
            TestBotLink l = w.link();
            l.openHosted(0, w.number, "Alice", HostedGenerator.ALL);
            assertEquals(BotWire.OK, l.opened(0, WAIT).status());
            l.openHosted(1, w.number, "Bob", HostedGenerator.ALL & ~HostedGenerator.PLAYERS);
            assertEquals(BotWire.OK, l.opened(1, WAIT).status());
            View alices = view(l, 0, 20);
            View bobs = view(l, 1, 20);
            int bob = bobs.index();
            java.util.List<Record> seen = alices.records();

            assertTrue(seen.stream().anyMatch(r -> r.kind() == HostedView.PLAYERS && added(r).contains(bob)),
                    "Bob added to Alice's view, as her client's players list adds him");
            assertTrue(seen.stream().anyMatch(r -> r.kind() == HostedView.PLAYER_UPDATES && appearances(r).contains("Bob")),
                    "Bob's appearance, as her client is sent it");
            assertTrue(seen.stream().anyMatch(r -> r.kind() == HostedView.SCENERY), "the scenery in view");

            assertTrue(bobs.records().stream().noneMatch(r -> r.kind() == HostedView.PLAYERS),
                    "no players list for a bot with no players interest");
            java.util.Set<Integer> named = new java.util.HashSet<>();
            bobs.records().stream().filter(r -> r.kind() == HostedView.PLAYER_UPDATES).forEach(r -> named.addAll(updated(r)));
            assertEquals(java.util.Set.of(bob), named, "of the player updates, its own alone");
            assertTrue(alices.index() != bob);
        }
    }

    /** A record of a SEAT: its kind and body. */
    private record Record(int kind, byte[] body) {}

    /** A channel's records over its SEATs, and its player's index as the last of them in the world gave it. */
    private record View(int index, java.util.List<Record> records) {}

    /** The records of the channel's first {@code n} SEATs, from its open on. */
    private static View view(TestBotLink l, int channel, int n) throws InterruptedException {
        java.util.List<Record> out = new java.util.ArrayList<>();
        int index = -1;
        for (int i = 0; i < n; i++) {
            TestBotLink.GameFrame f = l.await(channel, HostedFamily.SEAT, WAIT);
            assertNotNull(f, "a SEAT");
            Seat seat = Seat.of(f);
            if (seat.in()) {
                index = seat.index();
            }
            ByteBuffer b = ByteBuffer.wrap(f.payload());
            b.position(11);
            while (b.hasRemaining()) {
                int size = b.getShort() & 0xFFFF;
                int kind = b.get() & 0xFF;
                byte[] body = new byte[size - 3];
                b.get(body);
                out.add(new Record(kind, body));
            }
        }
        assertTrue(index >= 0, "channel " + channel + " in the world");
        return new View(index, out);
    }

    /** A PLAYERS record's added players' indices. */
    private static java.util.List<Integer> added(Record r) {
        ByteBuffer b = ByteBuffer.wrap(r.body());
        b.position(5);
        int known = b.get() & 0xFF;
        java.util.List<Integer> out = new java.util.ArrayList<>();
        for (int i = 0; i < known; i++) {
            int op = b.get() & 0xFF;
            if (op == HostedView.MOVED || op == HostedView.TURNED) {
                b.get();
            }
        }
        while (b.hasRemaining()) {
            assertEquals(HostedView.ADDED, b.get() & 0xFF);
            out.add(b.getShort() & 0xFFFF);
            b.position(b.position() + 3);
        }
        return out;
    }

    /** A PLAYER_UPDATES record's entries: each player's index, and an appearance's name. */
    private static java.util.List<Object[]> entries(Record r) {
        ByteBuffer b = ByteBuffer.wrap(r.body());
        b.getShort();
        java.util.List<Object[]> out = new java.util.ArrayList<>();
        while (b.hasRemaining()) {
            int index = b.getShort() & 0xFFFF;
            int type = b.get() & 0xFF;
            String name = null;
            switch (type) {
                case 0 -> b.getShort();
                case 1 -> {
                    b.getInt();
                    string(b);
                }
                case 6 -> string(b);
                case 7 -> {
                    b.getInt();
                    b.getShort();
                    string(b);
                }
                case 2 -> b.position(b.position() + 3);
                case 3, 4 -> b.getInt();
                case 5 -> {
                    name = string(b);
                    int worn = b.get() & 0xFF;
                    b.position(b.position() + 2 * worn + 6);
                    if (b.get() == 1) {
                        string(b);
                    }
                    b.position(b.position() + 7);
                }
                case 9 -> b.getShort();
                default -> throw new AssertionError("a player update of type " + type);
            }
            out.add(new Object[] {index, name});
        }
        return out;
    }

    private static java.util.List<String> appearances(Record r) {
        return entries(r).stream().filter(e -> e[1] != null).map(e -> (String) e[1]).toList();
    }

    private static java.util.List<Integer> updated(Record r) {
        return entries(r).stream().map(e -> (Integer) e[0]).toList();
    }

    private static String string(ByteBuffer b) {
        byte[] s = new byte[b.getShort() & 0xFFFF];
        b.get(s);
        return new String(s, java.nio.charset.StandardCharsets.UTF_8);
    }

    /** The channel's SEATs until one has its player in the world. */
    private static Seat inWorld(TestBotLink l, int channel) throws InterruptedException {
        for (int i = 0; i < 100; i++) {
            TestBotLink.GameFrame f = l.await(channel, HostedFamily.SEAT, WAIT);
            assertNotNull(f, "a SEAT on channel " + channel);
            Seat s = Seat.of(f);
            if (s.in()) {
                return s;
            }
        }
        throw new AssertionError("channel " + channel + " never in the world");
    }

    /**
     * §3.8 over the WebSocket, the path a user's engine takes: a HELLO asking for the extension is not granted it, and
     * each of the extension's messages in a hosted-family channel, each of its frames of the link's own, the internal
     * socket's COMMANDS and an OPEN with a trusted seat's fields, is the link's protocol error with nothing applied: no
     * seat of another link let go, no memory or bot row written, no login. One case each, so a decoder that takes any
     * of them fails that case. A deliberate deviation (design §2, D-hosted-family).
     */
    @TestInstance(TestInstance.Lifecycle.PER_CLASS)
    static class OverTheWebSocket {

        private World w;
        /** A link of the same user's, its channel 0 Alice's seat, open through every case. */
        private TestBotLink watcher;
        private String before;

        @BeforeAll
        void boot(@TempDir Path dir) throws Exception {
            w = World.boot(dir);
            watcher = w.webSocket(0);
            watcher.openHosted(0, w.number, "Alice", 0xFF);
            assertEquals(BotWire.OK, watcher.opened(0, WAIT).status());
            inWorld(watcher, 0);
            before = w.state();
        }

        @AfterAll
        void close() throws Exception {
            if (watcher != null) {
                watcher.close();
            }
            if (w != null) {
                w.close();
            }
        }

        /** The extension's messages a seat could send, each with a body its trusted reader takes, and types of none. */
        static java.util.stream.Stream<org.junit.jupiter.params.provider.Arguments> seatMessages() {
            EngineFrames.Out status = new EngineFrames.Out().u64(1).u8(EngineFrames.STATE_STOPPED).u8(EngineFrames.END_DETACHED).u8(0)
                    .str("taken").u16(0);
            EngineFrames.Out memory = new EngineFrames.Out().u8(EngineFrames.STORE_BOT).u8(EngineFrames.PART_BASE).u8(1).u64(3)
                    .bytes(new byte[] {1, 2, 3}, 0, 3);
            return java.util.stream.Stream.of(
                    org.junit.jupiter.params.provider.Arguments.of(0, new byte[0]),
                    org.junit.jupiter.params.provider.Arguments.of(3, new byte[] {(byte) HostedDecoder.HEARTBEAT}),
                    org.junit.jupiter.params.provider.Arguments.of(EngineFrames.SNAPSHOT, new byte[0]),
                    org.junit.jupiter.params.provider.Arguments.of(EngineFrames.CHECK_VIEWS, new byte[0]),
                    org.junit.jupiter.params.provider.Arguments.of(EngineFrames.DETACH, new byte[0]),
                    org.junit.jupiter.params.provider.Arguments.of(EngineFrames.MEMORY, memory.toByteArray()),
                    org.junit.jupiter.params.provider.Arguments.of(EngineFrames.STATUS, status.toByteArray()),
                    org.junit.jupiter.params.provider.Arguments.of(EngineFrames.CPU, new EngineFrames.Out().u8(1).u32(5).u32(5).toByteArray()),
                    org.junit.jupiter.params.provider.Arguments.of(EngineFrames.VARS, new EngineFrames.Out().str("{}").toByteArray()),
                    org.junit.jupiter.params.provider.Arguments.of(EngineFrames.HEARD, new EngineFrames.Out().u8(1).str("Bob").str("hi").toByteArray()),
                    org.junit.jupiter.params.provider.Arguments.of(EngineFrames.NOTES, new EngineFrames.Out().u8(EngineFrames.NOTES_STATUS).u16(0).u8(0).toByteArray()),
                    org.junit.jupiter.params.provider.Arguments.of(255, new byte[] {1}));
        }

        @org.junit.jupiter.params.ParameterizedTest(name = "a seat message of type {0}")
        @org.junit.jupiter.params.provider.MethodSource("seatMessages")
        void each_extension_message_in_a_channel_is_refused_and_applies_nothing(int type, byte[] body) throws Exception {
            TestBotLink l = bob();
            l.message(0, type, body);
            refused(l, "a message of type " + type);
        }

        static java.util.stream.IntStream linkFrames() {
            return java.util.stream.IntStream.rangeClosed(HostedWire.TICK, HostedWire.MEMORY_ANSWER);
        }

        @org.junit.jupiter.params.ParameterizedTest(name = "extension frame {0}")
        @org.junit.jupiter.params.provider.MethodSource("linkFrames")
        void each_extension_frame_of_the_links_own_is_refused_and_applies_nothing(int type) throws Exception {
            TestBotLink l = bob();
            // A COMMANDS of the world's first join letting seats 0 to 2 go, the rest a world's number and a seat's.
            EngineFrames.Out body = new EngineFrames.Out().u16(w.number).u32(1).u32(3);
            for (int seat = 0; seat < 3; seat++) {
                body.u8(EngineFrames.DETACH).u32(seat).u16(0);
            }
            byte[] b = body.toByteArray();
            l.control(type, type == HostedWire.COMMANDS ? b : new byte[] {(byte) w.number, 1, 0});
            refused(l, "frame " + type);
        }

        @Test
        void the_internal_sockets_commands_batch_is_refused_and_applies_nothing() throws Exception {
            HostedWire.EngineEnd engine = new HostedWire.EngineEnd();
            engine.write(EngineFrames.frame(EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL).toByteArray()));
            EngineFrames.Out entries = new EngineFrames.Out().u16(w.number).u32(1).u32(2).u8(EngineFrames.DETACH).u32(0).u16(0)
                    .u8(EngineFrames.DETACH).u32(1).u16(0);
            TestBotLink l = bob();
            l.bytes(engine.write(EngineFrames.frame(EngineFrames.COMMANDS, entries.toByteArray())));
            refused(l, "the internal socket's COMMANDS");
        }

        @Test
        void an_open_with_a_trusted_seats_fields_is_refused_and_logs_nothing_in() throws Exception {
            TestBotLink l = w.webSocket(0);
            byte[] token = SteppedWorld.token("Carol").getBytes(java.nio.charset.StandardCharsets.UTF_8);
            ByteBuffer trusted = ByteBuffer.allocate(4 + token.length + 2);
            trusted.putShort((short) token.length).put(token).putShort((short) 0).putShort((short) 0xFF);
            l.openWith(0, w.number, HostedFamily.VERSION, "Carol", trusted.array());
            refused(l, "an OPEN with the trusted fields");
        }

        @Test
        void a_hello_asking_for_the_extension_is_not_granted_it() throws Exception {
            TestBotLink asking = w.webSocket(HostedWire.EXTENSION);
            TestBotLink.Welcome welcome = asking.welcome(WAIT);
            assertNotNull(welcome, "the link welcomed");
            assertEquals(0, welcome.capabilities() & HostedWire.EXTENSION, "no extension granted");
            asking.close();
        }

        /** A link whose channel 0 is Bob's seat, in the world: his player taken up again where an earlier case left it held. */
        private TestBotLink bob() throws Exception {
            TestBotLink l = w.webSocket(0);
            l.openHosted(0, w.number, "Bob", 0xFF);
            assertEquals(BotWire.OK, l.opened(0, WAIT).status());
            inWorld(l, 0);
            return l;
        }

        /**
         * {@code l}'s protocol error, and nothing applied: Alice's seat plays on, the store's rows as they were, Alice in
         * the world and Carol not.
         */
        private void refused(TestBotLink l, String what) throws Exception {
            try {
                TestBotLink.Error e = l.error(WAIT);
                assertNotNull(e, what + " is the link's protocol error");
                assertEquals(BotWire.PROTOCOL_ERROR, e.code(), what + ": " + e);
                watcher.drain(0);
                TestBotLink.GameFrame seat = watcher.await(0, HostedFamily.SEAT, WAIT);
                assertNotNull(seat, what + ": Alice's seat, on another link, still written its SEATs");
                assertTrue(Seat.of(seat).in(), what + ": Alice's player still in the world");
                assertTrue(!watcher.ended(), what + ": her link up");
                assertEquals(before, w.state(), what + ": no memory, bot row or login written");
            } finally {
                l.close();
            }
        }
    }

    /** A world of the live test's accounts, its session's links opened over TCP or its WebSocket endpoint. */
    private record World(GameServer server, int botPort, int wsPort, String session, int number, Database.Config database)
            implements AutoCloseable {
        static World boot(Path dir) throws Exception {
            Path dataRoot = TestInputs.dataRoot();
            Database.Config database = TestPostgres.scratch("hosted");
            String session = BotTransportLiveTest.accounts(dataRoot, database);
            int botPort = HeldPort.forTheJvm();
            int wsPort = HeldPort.forTheJvm();
            GameServer server = BotTransportLiveTest.boot(dir, dataRoot, database, botPort, wsPort,
                    java.util.Map.of("bot_transport_max_players_per_ip", "20", "bot_transport_max_links_per_ip", "40",
                            "max_packets_per_second", "100"));
            server.startLiveTicks();
            TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.1", session);
            TestBotLink.Welcome welcome = l.welcome(WAIT);
            assertNotNull(welcome);
            l.close();
            return new World(server, botPort, wsPort, session, welcome.worlds().getFirst(), database);
        }

        TestBotLink link() throws Exception {
            TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.1", session);
            assertNotNull(l.welcome(WAIT));
            return l;
        }

        /** A link over the WebSocket endpoint, its HELLO asking for {@code capabilities}; welcomed unless it asked for any. */
        TestBotLink webSocket(int capabilities) throws Exception {
            TestBotLink l = TestBotLink.webSocketAsking(wsPort, BotTransportLiveTest.ENDPOINT, session, capabilities);
            if (capabilities == 0) {
                assertNotNull(l.welcome(WAIT));
            }
            return l;
        }

        /** The hosted bots' rows and their memory's, and the characters in the world, as one text. */
        String state() throws Exception {
            StringBuilder s = new StringBuilder();
            try (java.sql.Connection c = java.sql.DriverManager.getConnection(database.url(), database.user(), database.password())) {
                for (String table : java.util.List.of("hosted_bots", "hosted_memory", "hosted_world_memory", "hosted_user_memory")) {
                    try (java.sql.ResultSet r = c.createStatement().executeQuery("SELECT count(*), coalesce(md5(string_agg(t::text, '|' ORDER BY"
                            + " t::text)), '') FROM " + table + " t")) {
                        r.next();
                        s.append(table).append(' ').append(r.getLong(1)).append(' ').append(r.getString(2)).append('\n');
                    }
                }
            }
            for (String name : java.util.List.of("alice", "carol")) {
                s.append(name).append(' ').append(server.call(() -> server.online(name) != null, 5000)).append('\n');
            }
            return s.toString();
        }

        @Override
        public void close() {
            server.close();
        }
    }
}
